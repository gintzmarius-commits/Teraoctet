//! La capture d'écran : une zone qu'on trace, tout l'écran, ou une fenêtre. L'image va dans Images, et dans le presse-papiers.
//! La même zone peut devenir une vidéo (partage.rs).
use std::{
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use resvg::tiny_skia::{IntRect, IntSize, Pixmap};
use smithay::{
    backend::renderer::gles::GlesRenderer,
    input::keyboard::{keysyms, Keysym},
    reexports::calloop::{channel, LoopHandle},
    utils::{Logical, Point},
    wayland::selection::data_device::set_data_device_selection,
};

use crate::{
    anim::{Ressort, ACCUEIL},
    bus::{Annonce, Demande},
    dessin::{Dessin, Morceau, Pinceau, Tuile},
    dock::c,
    etat::Bureau,
    reglages::{cadre, dit, hex, Cadre, BLEU},
};

pub const PHOTO: u32 = u32::MAX - 2;
/// Le bandeau, puis ses boutons depuis son coin.
const BANDEAU: (f64, f64) = (574.0, 56.0);
const BOUTONS: [(f64, f64, &str); 4] = [(10.0, 76.0, "Photo"), (86.0, 76.0, "Vidéo"), (334.0, 128.0, "Tout l’écran"), (470.0, 92.0, "Annuler")];

#[derive(Clone, Copy, PartialEq)]
pub enum Quoi {
    /// On choisit, sur l'écran figé.
    Choix,
    Tout,
    Fenetre,
}

/// Ce que rend le fil qui enregistre.
pub enum Retour {
    /// Vrai : une appli l'attend.
    Photo(Result<(PathBuf, Vec<u8>), String>, bool),
    Film(Result<PathBuf, String>),
}

struct Figee {
    dessin: Dessin,
    /// Rouge, vert, bleu, opacité, ligne par ligne.
    octets: Vec<u8>,
}

pub struct Photo {
    /// Elle se prend à la prochaine image. Vrai : une fois nos menus partis.
    voulue: Option<(Quoi, bool)>,
    figee: Option<Figee>,
    vue: Ressort,
    /// D'où part la zone qu'on trace, et où elle en est.
    depart: Option<Point<f64, Logical>>,
    ou: Point<f64, Logical>,
    appui: Option<usize>,
    /// On veut une vidéo, et la zone choisie : elle commence quand l'écran figé est parti.
    video: bool,
    a_filmer: Option<Cadre>,
    /// Une appli attend la réponse (bus.rs).
    pour_une_appli: bool,
    eclair: Ressort,
    bandeau: Option<Dessin>,
    retour: channel::Sender<Retour>,
    /// La dernière : son fichier, et ce qu'on colle.
    fichier: PathBuf,
    pub copie: Arc<Vec<u8>>,
}

/// Le rectangle entre deux coins, dans l'écran et sur des pixels entiers.
fn zone(a: Point<f64, Logical>, b: Point<f64, Logical>, ecran: (f64, f64), e: f64) -> Cadre {
    let axe = |a: f64, b: f64, max: f64| {
        let px = |v: f64| (v.clamp(0.0, max) * e).round() / e;
        (px(a.min(b)), px(a.max(b)) - px(a.min(b)))
    };
    let ((x, l), (y, h)) = (axe(a.x, b.x, ecran.0), axe(a.y, b.y, ecran.1));
    cadre(x, y, l, h)
}

/// Un nom pas encore pris, avec le jour et l'heure, dans un dossier de l'utilisateur.
pub fn nom_libre(chez: &str, dossier: &str, debut: &str, fin: &str) -> std::io::Result<PathBuf> {
    let dossier = PathBuf::from(dit("xdg-user-dir", &[chez]).trim()).join(dossier);
    fs::create_dir_all(&dossier)?;
    let t = crate::maintenant();
    let nom = format!("{debut} du {}-{:02}-{:02} {:02}-{:02}-{:02}", t.tm_year + 1900, t.tm_mon + 1, t.tm_mday, t.tm_hour, t.tm_min, t.tm_sec);
    let noms = std::iter::once(format!("{nom}.{fin}")).chain((2..).map(|i| format!("{nom} ({i}).{fin}")));
    Ok(noms.map(|n| dossier.join(n)).find(|f| !f.exists()).unwrap_or_default())
}

/// Découpe, compresse et enregistre : cela prend un moment, un fil à part s'en charge.
fn range(octets: Vec<u8>, (l, h): (u32, u32), z: (i32, i32, u32, u32)) -> Result<(PathBuf, Vec<u8>), String> {
    let image = IntSize::from_wh(l, h).and_then(|t| Pixmap::from_vec(octets, t)).ok_or("image illisible")?;
    let png = IntRect::from_xywh(z.0, z.1, z.2, z.3).and_then(|z| image.clone_rect(z)).ok_or("zone vide")?.encode_png().map_err(|e| e.to_string())?;
    let fichier = nom_libre("PICTURES", "Captures d’écran", "Capture", "png").and_then(|f| fs::write(&f, &png).map(|()| f));
    Ok((fichier.map_err(|e| e.to_string())?, png))
}

impl Photo {
    pub fn new(boucle: &LoopHandle<'static, Bureau>) -> Self {
        let (retour, retours) = channel::channel();
        boucle
            .insert_source(retours, |evenement, _, bureau: &mut Bureau| {
                if let channel::Event::Msg(r) = evenement {
                    bureau.photo_rangee(r);
                }
            })
            .expect("captures d'écran");
        Self {
            voulue: None,
            figee: None,
            vue: Ressort::new(0.0),
            depart: None,
            ou: Point::default(),
            appui: None,
            video: false,
            a_filmer: None,
            pour_une_appli: false,
            eclair: Ressort::new(0.0),
            bandeau: None,
            retour,
            fichier: PathBuf::new(),
            copie: Arc::default(),
        }
    }

    pub fn ouverte(&self) -> bool {
        self.vue.but == 1.0
    }

    pub fn retour(&self) -> channel::Sender<Retour> {
        self.retour.clone()
    }

    pub fn oublie(&mut self) {
        self.bandeau = None;
    }
}

impl Bureau {
    pub fn photo_demande(&mut self, quoi: Quoi, apres_menu: bool) {
        if !self.photo.ouverte() {
            self.photo.voulue = Some((quoi, apres_menu));
            self.sale = true;
        }
    }

    /// Elle ne prend rien elle-même : c'est toi qui choisis ce qu'elle verra, ou qui refuses.
    pub fn photo_pour_une_appli(&mut self) {
        if self.verrouille() || self.photo.ouverte() || self.photo.voulue.is_some() {
            return self.photo_repond(None);
        }
        self.photo.pour_une_appli = true;
        self.photo_demande(Quoi::Choix, false);
    }

    fn photo_repond(&mut self, fichier: Option<&Path>) {
        self.photo.pour_une_appli = false;
        if let Some(b) = &self.rapides.notifs.bus {
            b.capture_rendue(fichier);
        }
    }

    /// Le moment est venu de la prendre (main.rs).
    pub fn photo_prete(&mut self) -> Option<Quoi> {
        let (quoi, _) = self.photo.voulue.filter(|(_, attend)| !attend || !self.menus.visible())?;
        (self.photo.voulue, self.photo.figee) = (None, None);
        Some(quoi)
    }

    pub fn photo_prise(&mut self, quoi: Quoi, dessin: Dessin, octets: Vec<u8>) {
        self.photo.figee = Some(Figee { dessin, octets });
        (self.photo.video, self.photo.bandeau) = (false, None);
        let tout = Cadre::from_size(self.ecran.to_f64());
        match quoi {
            Quoi::Choix => {
                (self.photo.depart, self.photo.appui) = (None, None);
                self.photo.vue = Ressort::new(0.0);
                self.photo.vue.va(1.0, ACCUEIL);
            }
            Quoi::Tout => self.photo_garde(tout),
            Quoi::Fenetre => {
                let z = self.dessus().and_then(|i| {
                    let w = &self.fens[i].window;
                    let coin = self.space.element_location(w)?.to_f64();
                    Some(zone(coin, coin + w.geometry().size.to_f64().to_point(), (tout.size.w, tout.size.h), self.agrandi))
                });
                self.photo_garde(z.unwrap_or(tout));
            }
        }
        self.sale = true;
    }

    fn photo_garde(&mut self, z: Cadre) {
        if self.photo.video {
            self.photo.a_filmer = Some(z);
            return self.photo_ferme();
        }
        let Some(f) = &mut self.photo.figee else { return };
        let (octets, t, e) = (std::mem::take(&mut f.octets), f.dessin.taille, self.agrandi);
        let px = |v: f64| (v * e).round() as i32;
        let (l, h, x, y) = (px(t.w), px(t.h), px(z.loc.x), px(z.loc.y));
        let (taille, z) = ((l as u32, h as u32), (x, y, px(z.size.w).min(l - x) as u32, px(z.size.h).min(h - y) as u32));
        let retour = self.photo.retour.clone();
        let pour_une_appli = std::mem::take(&mut self.photo.pour_une_appli);
        std::thread::spawn(move || retour.send(Retour::Photo(range(octets, taille, z), pour_une_appli)));
        self.photo.eclair = Ressort::new(0.7);
        self.photo.eclair.va(0.0, (0.5, 1.0));
        self.photo_ferme();
    }

    pub fn photo_ferme(&mut self) {
        if self.photo.pour_une_appli {
            self.photo_repond(None);
        }
        (self.photo.voulue, self.photo.depart) = (None, None);
        self.photo.vue.va(0.0, ACCUEIL);
        self.sale = true;
    }

    pub fn photo_rangee(&mut self, r: Retour) {
        let (r, titre, corps) = match r {
            Retour::Photo(r, pour_une_appli) => {
                if pour_une_appli {
                    self.photo_repond(r.as_ref().ok().map(|(fichier, _)| fichier.as_path()));
                }
                let r = r.map(|(fichier, png)| {
                    (self.photo.copie, self.copie) = (Arc::new(png), None);
                    set_data_device_selection(&self.display_handle, &self.seat, vec!["image/png".into()], ());
                    fichier
                });
                (r, "Capture enregistrée", "Dans Images, et prête à coller")
            }
            Retour::Film(r) => {
                self.film_fini();
                (r, "Vidéo enregistrée", "Dans Vidéos")
            }
        };
        let mut a = Annonce { id: PHOTO, nom: "Capture d’écran".into(), titre: titre.into(), corps: corps.into(), ..Default::default() };
        match r {
            Ok(fichier) => {
                println!("capture : {}", fichier.display());
                if fichier.extension().is_some_and(|e| e == "png") {
                    a.image = fichier.to_string_lossy().into_owned();
                }
                self.photo.fichier = fichier;
            }
            Err(e) => {
                eprintln!("capture : {e}");
                self.photo.fichier = PathBuf::new();
                (a.titre, a.corps) = ("L’enregistrement n’a pas marché".into(), e);
            }
        }
        self.notifie(Demande::Montre(a));
        self.sale = true;
    }

    /// On a touché la notification : l'image s'ouvre.
    pub fn photo_montre(&mut self) {
        self.rapides.notifs.retire(PHOTO, 2);
        self.rapides.oublie_panneau();
        let f = self.photo.fichier.to_string_lossy().replace('\'', r"'\''");
        if !f.is_empty() {
            self.lance(&format!("gio open '{f}'"));
        }
        self.sale = true;
    }

    // --- Choisir la zone ---

    fn photo_bandeau(&self) -> Cadre {
        let (l, h) = BANDEAU;
        cadre(((self.ecran.w as f64 - l) / 2.0).round(), self.ecran.h as f64 - h - 28.0, l, h)
    }

    fn photo_bouton(&self, pos: Point<f64, Logical>) -> Option<usize> {
        let z = self.photo_bandeau();
        BOUTONS.iter().position(|(x, l, _)| cadre(z.loc.x + x, z.loc.y, *l, z.size.h).contains(pos))
    }

    pub fn photo_appuie(&mut self, pos: Point<f64, Logical>) {
        self.photo.ou = pos;
        if self.photo_bandeau().contains(pos) {
            self.photo.appui = self.photo_bouton(pos);
        } else {
            self.photo.depart = Some(pos);
        }
        self.sale = true;
    }

    pub fn photo_glisse(&mut self, pos: Point<f64, Logical>) {
        self.photo.ou = pos;
        self.sale = true;
    }

    /// Une zone minuscule : le doigt a glissé, on recommence. Dit si l'appui était à nous.
    pub fn photo_relache(&mut self) -> bool {
        let pos = self.photo.ou;
        self.sale = true;
        if let Some(d) = self.photo.depart.take() {
            let z = zone(d, pos, (self.ecran.w as f64, self.ecran.h as f64), self.agrandi);
            if z.size.w >= 8.0 && z.size.h >= 8.0 {
                self.photo_garde(z);
            }
        } else if let Some(b) = self.photo.appui.take().filter(|b| self.photo_bouton(pos) == Some(*b)) {
            match b {
                // Une seule vidéo à la fois.
                0 | 1 => (self.photo.video, self.photo.bandeau) = (b == 1 && !self.partage.filme(), None),
                2 => self.photo_garde(Cadre::from_size(self.ecran.to_f64())),
                _ => self.photo_ferme(),
            }
        } else {
            return false;
        }
        true
    }

    pub fn photo_tape(&mut self, sym: Keysym) {
        match sym.raw() {
            keysyms::KEY_Escape => self.photo_ferme(),
            keysyms::KEY_Return | keysyms::KEY_KP_Enter | keysyms::KEY_Print => self.photo_garde(Cadre::from_size(self.ecran.to_f64())),
            _ => {}
        }
    }

    // --- À chaque image ---

    pub fn photo_avance(&mut self, dt: f64) -> bool {
        let f = &mut self.photo;
        let bouge = f.vue.avance(dt, 0.004) | f.eclair.avance(dt, 0.01);
        if f.vue.but == 0.0 && f.vue.v < 0.01 {
            f.figee = None;
            if let Some(z) = f.a_filmer.take() {
                self.film_demarre(z);
            }
        }
        bouge
    }

    pub fn photo_prepare(&mut self, p: &Pinceau, r: &mut GlesRenderer) {
        if self.photo.bandeau.is_some() || !self.photo.ouverte() {
            return;
        }
        let (k, (l, h)) = (self.rapides.couleurs(), BANDEAU);
        let mut s = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{l}" height="{h}"><rect x="10" y="10" width="152" height="36" rx="18" fill="{}"/><text x="178" y="33" font-size="15" font-weight="500" fill="{}">Trace une zone, ou</text>"#, hex(k.creux2), hex(k.encre));
        for (i, (x, l, mots)) in BOUTONS.iter().enumerate() {
            let (fond, encre) = match i {
                0 | 1 if (i == 1) == self.photo.video => (k.blanc, k.encre),
                0 | 1 | 3 => (k.creux2, k.encre),
                _ => (BLEU, 0xffffff),
            };
            // Ce qui est choisi flotte dans son creux.
            let air = if i < 2 { 3.0 } else { 0.0 };
            let _ = write!(s, r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="{}"/><text x="{}" y="33" text-anchor="middle" font-size="14" font-weight="600" fill="{}">{mots}</text>"#, x + air, 10.0 + air, l - 2.0 * air, 36.0 - 2.0 * air, 18.0 - air, hex(fond), x + l / 2.0, hex(encre));
        }
        self.photo.bandeau = p.svg(r, (s + "</svg>").as_bytes(), (l as u32, h as u32));
    }

    /// Dit si l'écran figé cache tout le reste.
    pub fn photo_morceaux(&self, p: &Pinceau, m: &mut Vec<Morceau>) -> bool {
        let (f, ecran) = (&self.photo, Cadre::from_size(self.ecran.to_f64()));
        if f.eclair.v > 0.01 {
            m.push(p.tuile(ecran, &Tuile::unie([1.0; 4], 0.0), f.eclair.v));
        }
        let Some(i) = &f.figee else { return false };
        let (v, voile) = (f.vue.v.clamp(0.0, 1.0), Tuile::unie([0.031, 0.063, 0.157, 1.0], 0.0));
        let (l, h) = (ecran.size.w, ecran.size.h);
        let trace = f.depart.map(|d| zone(d, f.ou, (l, h), self.agrandi)).filter(|z| z.size.w > 0.0 && z.size.h > 0.0);
        if let Some(z) = trace {
            let (g, t, d, b) = (z.loc.x, z.loc.y, z.loc.x + z.size.w, z.loc.y + z.size.h);
            let trait_ = Tuile::unie([1.0; 4], 0.0);
            for q in [cadre(g - 2.0, t - 2.0, d - g + 4.0, 2.0), cadre(g - 2.0, b, d - g + 4.0, 2.0), cadre(g - 2.0, t, 2.0, b - t), cadre(d, t, 2.0, b - t)] {
                m.push(p.tuile(q, &trait_, 1.0));
            }
            for q in [cadre(0.0, 0.0, l, t), cadre(0.0, b, l, h - b), cadre(0.0, t, g, b - t), cadre(d, t, l - d, b - t)].into_iter().filter(|q| q.size.w > 0.0 && q.size.h > 0.0) {
                m.push(p.tuile(q, &voile, 0.5 * v));
            }
        } else {
            if let Some(d) = &f.bandeau {
                let (z, blanc) = (self.photo_bandeau(), c(self.rapides.couleurs().blanc));
                m.push(p.image(d, z.loc, z.size, v));
                m.push(p.tuile(z, &Tuile { haut: blanc, bas: blanc, rayon: 28.0, marge: 30.0, ombre: 0.22, lisere: 0.0 }, v));
            }
            m.push(p.tuile(ecran, &voile, 0.5 * v));
        }
        m.push(p.image(&i.dessin, (0.0, 0.0).into(), ecran.size, 1.0));
        true
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn la_zone_reste_dans_l_ecran_et_sur_les_pixels() {
        let z = zone((700.0, 88.0).into(), (-50.0, 30.3).into(), (1536.0, 960.0), 1.25);
        assert_eq!([z.loc.x, z.loc.y, z.size.w, z.size.h].map(|v| (v * 1250.0).round()), [0.0, 38_000.0, 875_000.0, 72_000.0]);
    }

    #[test]
    fn on_decoupe_la_bonne_image() {
        // Quatre points : rouge, vert, bleu, blanc.
        let points = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255], [255, 255, 255, 255u8]].concat();
        let image = Pixmap::from_vec(points, IntSize::from_wh(2, 2).unwrap()).unwrap();
        let bas = image.clone_rect(IntRect::from_xywh(0, 1, 2, 1).unwrap()).unwrap().encode_png().unwrap();
        let lue = Pixmap::decode_png(&bas).unwrap();
        assert_eq!((lue.width(), lue.height(), lue.data()), (2, 1, &[0, 0, 255, 255, 255, 255, 255, 255][..]));
    }
}
