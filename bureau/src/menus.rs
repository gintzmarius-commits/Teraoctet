//! Les menus du bureau : celui du T, celui du fond d'écran, et celui de chaque icône.
use std::fmt::Write as _;

use smithay::{
    backend::renderer::gles::GlesRenderer,
    desktop::Window,
    input::keyboard::{keysyms, Keysym},
    utils::{Logical, Point},
};

use crate::{
    anim::{Ressort, ACCUEIL, OUVRE},
    dessin::{largeur, xml, Dessin, Morceau, Pinceau, Tuile},
    dock::{c, APPLIS, CORBEILLE},
    etat::{Bureau, BARRE},
    notifs::tient,
    photo::Quoi,
    reglages::{cadre, hex, trait_, Cadre},
    repos::Choix,
};

// Les mêmes mesures que les menus actuels (feuille.css).
const BORD: f64 = 8.0;
const DEDANS: f64 = 14.0;
const LIGNE: f64 = 38.0;
const TRAIT: f64 = 9.0;
const LARGE: f64 = 230.0;
const CORPS: u32 = 15;
const COCHE: &str = "M5 12.500l4.500 4.500L19 7.500";
/// Nautilus demande lui-même s'il faut vraiment tout effacer.
const VIDE: &str = "gdbus call --session --dest org.gnome.Nautilus --object-path /org/gnome/Nautilus/FileOperations2 --method org.gnome.Nautilus.FileOperations2.EmptyTrash true '{}'";

#[derive(Clone)]
pub enum Action {
    /// En gris : on ne peut pas la choisir.
    Rien,
    /// Un autre menu prend la place.
    Sous(Vec<Ligne>),
    /// Une ligne du menu d'une petite icône de la barre.
    Signet(u32, i32),
    Ouvre(usize),
    Lance(String),
    Montre(Window),
    Quitte(usize),
    /// Garder l'appli dans le dock, ou l'en retirer.
    Garde(usize, bool),
    /// Une page de Paramètres, ou de la Boutique.
    Page(&'static str),
    Boutique(String),
    Fenetres,
    Photo,
    Verrouille,
    Veille,
    Eteindre,
    Sort,
}

/// `None` : un trait.
pub type Ligne = Option<(String, Action)>;

#[derive(Clone, Copy)]
enum Ancre {
    /// Sous ce point, vers la droite.
    Dessous(Point<f64, Logical>),
    /// Au-dessus de ce point, au milieu.
    Dessus(Point<f64, Logical>),
}

pub struct Menus {
    lignes: Vec<Ligne>,
    ancre: Ancre,
    /// Il sort du T.
    du_t: bool,
    vue: Ressort,
    z: Cadre,
    dessin: Option<Dessin>,
    choix: Option<usize>,
    /// Là où on a appuyé pour l'ouvrir : relâcher au même endroit ne choisit rien.
    depart: Option<Point<f64, Logical>>,
}

fn dit(mots: &str, action: Action) -> Ligne {
    Some((mots.to_string(), action))
}

fn choisissable(l: &Ligne) -> bool {
    l.as_ref().is_some_and(|(_, a)| !matches!(a, Action::Rien))
}

/// Le haut et la hauteur de chaque ligne, puis la hauteur de tout.
fn rangees(lignes: impl Iterator<Item = bool>) -> (Vec<(f64, f64)>, f64) {
    let mut y = BORD;
    let r = lignes
        .map(|mots| {
            let h = if mots { LIGNE } else { TRAIT };
            y += h;
            (y - h, h)
        })
        .collect();
    (r, y + BORD)
}

/// Il reste dans l'écran : trop bas ou trop à droite, il s'ouvre de l'autre côté du point.
fn place(ancre: Ancre, (l, h): (f64, f64), ecran: (f64, f64)) -> Cadre {
    let (x, y) = match ancre {
        Ancre::Dessous(p) => (if p.x + l + BORD > ecran.0 { p.x - l } else { p.x }, if p.y + h + BORD > ecran.1 { p.y - h } else { p.y }),
        Ancre::Dessus(p) => (p.x - l / 2.0, p.y - h),
    };
    let borne = |v: f64, bas: f64, max: f64| v.min(max - BORD).max(bas).round();
    cadre(borne(x, BORD, ecran.0 - l), borne(y, BARRE as f64, ecran.1 - h), l, h)
}

impl Menus {
    pub fn new() -> Self {
        Self { lignes: Vec::new(), ancre: Ancre::Dessous((0.0, 0.0).into()), du_t: false, vue: Ressort::new(0.0), z: Cadre::default(), dessin: None, choix: None, depart: None }
    }

    pub fn ouvert(&self) -> bool {
        self.vue.but == 1.0
    }

    pub fn visible(&self) -> bool {
        self.vue.v > 0.01
    }

    /// Pour le lecteur d'écran.
    pub fn dit(&self) -> Option<String> {
        let ligne = |i: usize| self.lignes.get(i)?.as_ref().map(|(mots, _)| if let Some(m) = mots.strip_prefix('✓') { format!("{m}, choisi") } else { mots.clone() });
        self.ouvert().then(|| self.choix.and_then(ligne).unwrap_or("Menu".into()))
    }

    /// Ce qu'on voit du menu du T, de 0 à 1.
    pub fn vue_du_t(&self) -> f64 {
        if self.du_t { self.vue.v } else { 0.0 }
    }

    pub fn oublie(&mut self) {
        self.dessin = None;
    }

    fn rangees(&self) -> (Vec<(f64, f64)>, f64) {
        rangees(self.lignes.iter().map(Option::is_some))
    }

    /// La ligne sous ce point. Un trait n'en est pas une, une ligne grise non plus.
    fn sous(&self, pos: Point<f64, Logical>) -> Option<usize> {
        let y = pos.y - self.z.loc.y;
        let i = self.rangees().0.iter().position(|(haut, h)| (*haut..haut + h).contains(&y)).filter(|_| self.z.contains(pos))?;
        choisissable(&self.lignes[i]).then_some(i)
    }

    /// La ligne suivante, en sautant les traits.
    fn suivante(&self, sens: isize) -> Option<usize> {
        let n = self.lignes.len() as isize;
        let depart = self.choix.map_or(if sens > 0 { -1 } else { n }, |i| i as isize);
        (1..=n).map(|j| (depart + sens * j).rem_euclid(n) as usize).find(|&i| choisissable(&self.lignes[i]))
    }
}

impl Bureau {
    // --- Ce qu'ils proposent ---

    pub fn menu_du_t(&mut self, sous: Point<f64, Logical>, pos: Point<f64, Logical>) {
        let mut l = vec![dit("À propos de Teraoctet", Action::Page("infos")), dit("Paramètres", Action::Page("")), dit("Boutique", Action::Boutique(String::new())), None, dit("Capture d’écran", Action::Photo)];
        // Dans une fenêtre, le PC est au bureau d'en dessous.
        if self.session.is_some() {
            l.push(None);
            if self.rapides.cle() {
                l.push(dit("Verrouiller", Action::Verrouille));
            }
            // Les applis se ferment avec elle : on prévient d'abord.
            let sort = vec![dit("Enregistre d'abord ton travail", Action::Rien), None, dit("Fermer la session", Action::Sort)];
            l.extend([dit("Mettre en veille", Action::Veille), dit("Redémarrer ou éteindre…", Action::Eteindre), dit("Fermer la session…", Action::Sous(sort))]);
        }
        self.menus_ouvre(Ancre::Dessous(sous), l, pos);
        self.menus.du_t = true;
    }

    fn menu_du_fond(&mut self, pos: Point<f64, Logical>) {
        let l = vec![dit("Changer le fond d’écran", Action::Page("fond")), dit("Régler le dock", Action::Page("dock")), dit("Toutes les fenêtres", Action::Fenetres)];
        self.menus_ouvre(Ancre::Dessous(pos), l, pos);
    }

    /// Le menu d'une icône, dans le dock comme dans le panneau des applis.
    fn menu_icone(&mut self, k: usize, icone: Cadre, pos: Point<f64, Logical>) {
        let (f, siennes) = (&self.dock.applis[k].fiche, self.siennes(k));
        let mut l = if siennes.is_empty() { vec![dit("Ouvrir", Action::Ouvre(k))] } else { siennes.iter().rev().take(8).map(|&i| dit(&self.titre(i), Action::Montre(self.fens[i].window.clone()))).collect() };
        if k == CORBEILLE {
            l = vec![dit("Ouvrir", Action::Lance("nautilus trash:///".into())), dit("Vider la corbeille", Action::Lance(VIDE.into()))];
        }
        if !f.actions.is_empty() {
            l.push(None);
            l.extend(f.actions.iter().map(|(nom, commande)| dit(nom, Action::Lance(commande.clone()))));
        }
        let mut fin = Vec::new();
        if f.montree {
            let gardee = self.dock.gardee(k);
            fin.push(dit(if gardee { "Retirer du dock" } else { "Garder dans le dock" }, Action::Garde(k, !gardee)));
        }
        if !f.cle.is_empty() {
            fin.push(dit("Désinstaller", Action::Boutique(format!("enleve:{}", f.cle))));
        }
        if !siennes.is_empty() {
            fin.push(dit("Quitter", Action::Quitte(k)));
        }
        if !fin.is_empty() {
            l.push(None);
            l.extend(fin);
        }
        self.menus_ouvre(Ancre::Dessus((icone.loc.x + icone.size.w / 2.0, icone.loc.y - 12.0).into()), l, pos);
    }

    fn agit(&mut self, a: Action) {
        if !matches!(a, Action::Garde(..)) {
            self.tiroir_ouvre(false);
        }
        match a {
            Action::Rien => {}
            Action::Sous(lignes) => {
                let ancre = self.menus.ancre;
                self.menus_ouvre(ancre, lignes, (-1.0, -1.0).into());
            }
            Action::Signet(numero, id) => self.signet_choisi(numero, id),
            Action::Ouvre(k) => self.ouvre_appli(k),
            Action::Lance(commande) => self.lance(&commande),
            Action::Montre(w) => {
                if let Some(i) = self.de(&w) {
                    self.montre(i);
                }
            }
            Action::Quitte(k) => self.siennes(k).into_iter().for_each(|i| self.demande_fermer(i)),
            Action::Garde(k, oui) => {
                self.dock.garde(k, oui);
                self.dock.retiens();
            }
            Action::Page(page) => self.parametres(page),
            Action::Boutique(page) => {
                let page = if page.is_empty() { page } else { format!(" '{}'", page.replace('\'', r"'\''")) };
                self.ouvre_page("org.teraoctet.Boutique", &format!("teraoctet-boutique{page}"));
            }
            Action::Fenetres => self.recents_ouvre(),
            Action::Photo => self.photo_demande(Quoi::Choix, true),
            Action::Verrouille => self.ferme_a_cle(false),
            Action::Veille => self.ordonne(Choix::Veille),
            Action::Eteindre => self.menu_eteindre(true),
            Action::Sort => self.loop_signal.stop(),
        }
    }

    // --- Les ouvrir, les fermer ---

    /// Le menu d'une petite icône de la barre : il arrive quand l'appli a répondu.
    pub fn menu_sous(&mut self, coin: Point<f64, Logical>, lignes: Vec<Ligne>) {
        self.menus_ouvre(Ancre::Dessous(coin), lignes, (-1.0, -1.0).into());
    }

    fn menus_ouvre(&mut self, ancre: Ancre, lignes: Vec<Ligne>, pos: Point<f64, Logical>) {
        self.lache_menu();
        if self.rapides.ouvert() {
            self.rapides.ouvre(false);
        }
        self.dock.survole(None);
        self.dock.tais();
        self.menus = Menus { ancre, lignes, depart: Some(pos), ..Menus::new() };
        self.menus.vue.va(1.0, OUVRE);
        self.sale = true;
    }

    pub fn menus_ferme(&mut self) {
        if self.menus.ouvert() {
            self.menus.vue.va(0.0, ACCUEIL);
            self.menus.choix = None;
            self.sale = true;
        }
    }

    /// Rien d'autre que le fond d'écran à cet endroit.
    pub fn sur_le_fond(&self, pos: Point<f64, Logical>) -> bool {
        !self.a_nous(pos) && self.premier().to_f64().contains(pos) && self.sous(pos).is_none() && self.bord(pos).is_none()
    }

    /// Le bouton droit ou celui du milieu, ou un doigt qui reste posé. Dit si c'était pour le bureau.
    pub fn autre_clic(&mut self, droit: bool, pos: Point<f64, Logical>) -> bool {
        if self.repos.menu_ouvert() || self.admin.ouvert() {
            return true;
        }
        if droit && self.signet_clic(pos, true) {
            return true;
        }
        if self.recents.ouvert() {
            if !droit {
                self.recents_quitte(pos);
            }
            return true;
        }
        if self.tiroir.ouvert() {
            if let Some((k, z)) = self.tiroir_icone(pos) {
                if droit {
                    self.menu_icone(k, z, pos);
                } else {
                    self.tiroir_ouvre(false);
                    self.ouvre_appli(k);
                }
                return true;
            }
        }
        if let Some(k) = self.dock.sous(pos) {
            match k {
                None | Some(APPLIS) => {}
                Some(k) if droit => self.menu_icone(k, self.dock.place(k), pos),
                Some(CORBEILLE) => {}
                Some(k) => self.ouvre_appli(k),
            }
            return true;
        }
        if self.sur_le_fond(pos) && droit {
            self.menu_du_fond(pos);
            return true;
        }
        false
    }

    /// Un doigt reste posé : le menu de ce qu'il touche.
    pub fn doigt_insiste(&mut self, pos: Point<f64, Logical>) {
        let icone = self.dock.sous(pos).flatten().is_some_and(|k| k != APPLIS) || self.tiroir_icone(pos).is_some() || self.signet_sous(pos).is_some();
        if !self.menus.ouvert() && !self.recents.ouvert() && !self.repos.menu_ouvert() && !self.admin.ouvert() && (icone || self.sur_le_fond(pos)) {
            self.relache((-1.0, -1.0).into()); // Lever le doigt n'ouvrira plus rien.
            self.autre_clic(true, pos);
        }
    }

    /// Ouvert, il prend tous les clics. À côté, il se ferme.
    pub fn menus_appuie(&mut self, pos: Point<f64, Logical>) -> bool {
        if !self.menus.ouvert() {
            return false;
        }
        self.menus.choix = self.menus.sous(pos);
        if !self.menus.z.contains(pos) {
            self.menus_ferme();
        }
        true
    }

    pub fn menus_relache(&mut self, pos: Point<f64, Logical>) -> bool {
        if !self.menus.ouvert() {
            return false;
        }
        let sur_place = self.menus.depart.take().is_some_and(|d| (d.x - pos.x).hypot(d.y - pos.y) < 8.0);
        if let Some(i) = self.menus.sous(pos).filter(|_| !sur_place) {
            self.menus_choisit(i);
        }
        true
    }

    fn menus_choisit(&mut self, i: usize) {
        self.menus_ferme();
        if let Some((_, action)) = self.menus.lignes[i].clone() {
            self.agit(action);
        }
    }

    pub fn menus_survole(&mut self, pos: Point<f64, Logical>) {
        if self.menus.ouvert() {
            self.menus.choix = self.menus.sous(pos);
            self.sale = true;
        }
    }

    pub fn menus_tape(&mut self, sym: Keysym) {
        match sym.raw() {
            keysyms::KEY_Escape => self.menus_ferme(),
            keysyms::KEY_Down | keysyms::KEY_Tab => self.menus.choix = self.menus.suivante(1),
            keysyms::KEY_Up | keysyms::KEY_ISO_Left_Tab => self.menus.choix = self.menus.suivante(-1),
            keysyms::KEY_Return | keysyms::KEY_KP_Enter | keysyms::KEY_space => {
                if let Some(i) = self.menus.choix {
                    self.menus_choisit(i);
                }
            }
            _ => {}
        }
        self.sale = true;
    }

    // --- À l'écran ---

    pub fn menus_avance(&mut self, dt: f64) -> bool {
        self.menus.vue.avance(dt, 0.002)
    }

    pub fn menus_prepare(&mut self, p: &Pinceau, r: &mut GlesRenderer) {
        if !self.menus.ouvert() || self.menus.dessin.is_some() {
            return;
        }
        let k = self.rapides.couleurs();
        // Ses mots, leur couleur, et s'il y a une coche.
        let nom = |(mots, a): &(String, Action)| {
            let nu = mots.trim_start_matches('✓');
            (tient(&p.options, nu, CORPS, 400, 340.0), if matches!(a, Action::Rien) { k.encre2 } else { k.encre }, nu.len() < mots.len())
        };
        let noms: Vec<Option<(String, u32, bool)>> = self.menus.lignes.iter().map(|l| l.as_ref().map(nom)).collect();
        let l = noms.iter().flatten().map(|(n, _, coche)| largeur(&p.options, n, CORPS, 400) + if *coche { 28.0 } else { 0.0 }).fold(0.0, f64::max).ceil() + 2.0 * (BORD + DEDANS);
        let (l, (rangees, h)) = (l.max(LARGE), self.menus.rangees());
        self.menus.z = place(self.menus.ancre, (l, h), (self.ecran.w as f64, self.ecran.h as f64));
        let mut s = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{l}" height="{h}">"#);
        for (nom, (y, _)) in noms.iter().zip(rangees) {
            let _ = match nom {
                Some((n, encre, coche)) => {
                    if *coche {
                        s += &trait_(COCHE, l - BORD - DEDANS - 18.0, y + (LIGNE - 18.0) / 2.0, 18.0, &hex(*encre), 1.0);
                    }
                    write!(s, r#"<text x="{}" y="{}" font-size="{CORPS}" fill="{}">{}</text>"#, BORD + DEDANS, y + LIGNE / 2.0 + 5.2, hex(*encre), xml(n))
                }
                None => write!(s, r#"<rect x="{}" y="{}" width="{}" height="1" fill="{}"/>"#, BORD + DEDANS, y + 4.0, l - 2.0 * (BORD + DEDANS), hex(k.creux2)),
            };
        }
        self.menus.dessin = p.svg(r, (s + "</svg>").as_bytes(), (l as u32, h as u32));
    }

    pub fn menus_morceaux(&self, p: &Pinceau, m: &mut Vec<Morceau>) {
        let (n, k) = (&self.menus, self.rapides.couleurs());
        let v = n.vue.v;
        let Some(d) = n.dessin.as_ref().filter(|_| v > 0.004) else { return };
        // Il sort du point qu'on a touché, et il y retourne.
        let o = match n.ancre {
            Ancre::Dessous(o) | Ancre::Dessus(o) => o,
        };
        let (e, alpha) = (0.6 + 0.4 * v, (1.8 * v).clamp(0.0, 1.0));
        let pose = |q: Cadre| cadre(o.x + (q.loc.x - o.x) * e, o.y + (q.loc.y - o.y) * e, q.size.w * e, q.size.h * e);
        let z = pose(n.z);
        m.push(p.image(d, z.loc, z.size, alpha));
        if let Some((y, h)) = n.choix.and_then(|i| n.rangees().0.get(i).copied()) {
            let q = cadre(n.z.loc.x + BORD, n.z.loc.y + y, n.z.size.w - 2.0 * BORD, h);
            m.push(p.tuile(pose(q), &Tuile::unie(c(k.creux2), (15.0 * e) as f32), alpha));
        }
        let blanc = c(k.blanc);
        m.push(p.tuile(z, &Tuile { haut: blanc, bas: blanc, rayon: (22.0 * e) as f32, marge: 50.0, ombre: 0.28, lisere: 0.0 }, alpha));
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn il_reste_dans_l_ecran() {
        let (t, ecran) = ((240.0, 200.0), (1536.0, 960.0));
        let coin = |a| {
            let z = place(a, t, ecran);
            (z.loc.x, z.loc.y)
        };
        assert_eq!(coin(Ancre::Dessous((300.0, 300.0).into())), (300.0, 300.0));
        assert_eq!(coin(Ancre::Dessous((1500.0, 900.0).into())), (1260.0, 700.0));
        assert_eq!(coin(Ancre::Dessus((400.0, 860.0).into())), (280.0, 660.0));
        assert_eq!(coin(Ancre::Dessus((20.0, 100.0).into())), (8.0, 34.0));
    }

    #[test]
    fn les_fleches_sautent_les_traits() {
        let mut m = Menus { lignes: vec![dit("a", Action::Fenetres), None, dit("b", Action::Fenetres)], z: cadre(100.0, 100.0, 240.0, 101.0), ..Menus::new() };
        assert_eq!((m.suivante(1), m.suivante(-1)), (Some(0), Some(2)));
        m.choix = Some(0);
        assert_eq!((m.suivante(1), m.suivante(-1)), (Some(2), Some(2)));
        assert_eq!(m.sous((150.0, 120.0).into()), Some(0));
        assert_eq!((m.sous((150.0, 150.0).into()), m.sous((90.0, 120.0).into())), (None, None));
        assert_eq!(m.sous((150.0, 170.0).into()), Some(2));
    }
}
