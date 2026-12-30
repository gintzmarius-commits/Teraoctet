//! Toutes les fenêtres, côte à côte sur le fond assombri : le bouton de la barre, trois doigts vers le haut, ou Alt+Tab.
use smithay::{
    backend::renderer::gles::GlesRenderer,
    desktop::Window,
    input::keyboard::{keysyms, Keysym},
    utils::{Logical, Point, SERIAL_COUNTER},
};

use crate::{
    anim::{Regle, Ressort, FERME, OUVRE, UI},
    dessin::{largeur, xml, Dessin, Morceau, Pinceau, Tuile},
    etat::{Bureau, Etat, Vol},
    notifs::tient,
    reglages::{cadre, Cadre},
};

// Les mêmes mesures que la vue actuelle (recents.js).
const ECART: f64 = 44.0;
const MARGE: f64 = 70.0;
/// L'icône et le nom, au-dessus de chaque fenêtre.
const NOM: f64 = 46.0;
const ICONE: f64 = 32.0;
/// L'arrivée des noms, l'un après l'autre.
const ATTENTE: f64 = 0.06;
const RETARD: f64 = 0.03;
const ARRIVEE: f64 = 0.32;

struct Vue {
    window: Window,
    vol: Vol,
    place: Cadre,
    icone: Option<usize>,
    /// Le nom de l'appli. `None` dedans : la fenêtre est trop petite pour l'écrire.
    nom: Option<Option<Dessin>>,
}

pub struct Recents {
    ouvert: bool,
    /// Ouverte par Alt+Tab : lâcher Alt choisit.
    pub tenu: bool,
    voile: Ressort,
    age: f64,
    /// De la plus récente à la plus ancienne ; les réduites à la fin.
    vues: Vec<Vue>,
    choix: Option<usize>,
    appui: Option<Option<usize>>,
    vide: Option<Dessin>,
}

/// Où va chaque fenêtre. Sur une seule ligne, tant qu'elles n'y deviennent pas minuscules.
fn places((l, h): (f64, f64), tailles: &[(f64, f64)]) -> Vec<Cadre> {
    let essaie = |rangs: usize| {
        let place = if rangs == 1 { h * 0.5 } else { (h * 0.76 - 60.0 * (rangs - 1) as f64) / rangs as f64 };
        let (mut cadres, mut pire) = (Vec::new(), f64::MAX);
        for (i, rang) in tailles.chunks(tailles.len().div_ceil(rangs).max(1)).enumerate() {
            let k = |t: &(f64, f64)| (place / t.1).min(0.6);
            let (vides, tout) = (ECART * (rang.len() - 1) as f64, rang.iter().map(|t| t.0 * k(t)).sum::<f64>());
            let z = ((l - 2.0 * MARGE - vides) / tout).min(1.0);
            let mut x = (l - tout * z - vides) / 2.0;
            let milieu = (h - 60.0) / 2.0 + 10.0 + (i as f64 - (rangs - 1) as f64 / 2.0) * (place + 60.0);
            for t in rang {
                let (tl, th) = (t.0 * k(t) * z, t.1 * k(t) * z);
                cadres.push(cadre(x, milieu - th / 2.0, tl, th));
                pire = pire.min(k(t) * z);
                x += tl + ECART;
            }
        }
        (pire, cadres)
    };
    // À égalité, le moins de rangées.
    (1..=5).map(essaie).reduce(|a, b| if b.0 > a.0 * 1.15 { b } else { a }).map_or(Vec::new(), |(_, c)| c)
}

impl Recents {
    pub fn new() -> Self {
        Self { ouvert: false, tenu: false, voile: Ressort::new(0.0), age: 0.0, vues: Vec::new(), choix: None, appui: None, vide: None }
    }

    pub fn ouvert(&self) -> bool {
        self.ouvert
    }

    /// Cette fenêtre est dans la vue : elle n'est plus à sa place.
    pub fn a(&self, w: &Window) -> bool {
        self.vues.iter().any(|v| &v.window == w)
    }

    /// Une fenêtre réduite de cette appli sort de son icône.
    pub fn sort_de(&self, k: usize) -> bool {
        self.vues.iter().any(|v| v.icone == Some(k) && v.vol.t.v < 0.6)
    }

    pub fn oublie(&mut self) {
        self.vide = None;
        for v in &mut self.vues {
            v.nom = None;
        }
    }

    fn sous(&self, pos: Point<f64, Logical>) -> Option<usize> {
        self.vues.iter().position(|v| v.place.contains(pos))
    }
}

impl Bureau {
    pub fn recents_ouvre(&mut self) {
        if self.recents.ouvert || !self.dock.pret || self.verrouille() || self.repos.menu_ouvert() || self.admin.ouvert() {
            return;
        }
        self.lache_menu();
        self.menus_ferme();
        self.tiroir_ouvre(false);
        if self.rapides.ouvert() {
            self.rapides.ouvre(false);
        }
        self.clavier_ouvre(false);
        self.dock.survole(None);
        for i in 0..self.fens.len() {
            if self.fens[i].vol.as_ref().is_some_and(Vol::rentre) {
                self.cache(i);
            }
        }
        let reduites = (0..self.fens.len()).filter(|&i| self.fens[i].etat == Etat::Cachee);
        let ordre: Vec<usize> = self.par_ordre().into_iter().rev().chain(reduites).collect();
        let mut vues = Vec::new();
        for i in ordre {
            let depart = if self.fens[i].etat == Etat::Cachee { Vol::new(self.nid(i), 0.0) } else { Vol::new(self.but(i), 1.0) };
            let f = &mut self.fens[i];
            vues.push(Vue { window: f.window.clone(), vol: f.vol.take().unwrap_or(depart), place: Cadre::default(), icone: f.icone, nom: None });
        }
        self.recents = Recents { ouvert: true, vues, voile: self.recents.voile, vide: self.recents.vide.take(), ..Recents::new() };
        self.recents.voile.va(1.0, UI);
        self.recents_range(OUVRE);
        // L'appli lâche les touches qu'elle tenait.
        let clavier = self.seat.get_keyboard().unwrap();
        clavier.set_focus(self, None, SERIAL_COUNTER.next_serial());
        self.sale = true;
    }

    fn recents_range(&mut self, regle: Regle) {
        let vues = &mut self.recents.vues;
        let tailles: Vec<_> = vues.iter().map(|v| v.window.geometry().size).map(|t| (t.w.max(1) as f64, t.h.max(1) as f64)).collect();
        for (v, z) in vues.iter_mut().zip(places((self.ecran.w as f64, self.ecran.h as f64), &tailles)) {
            v.place = z;
            v.vol.va(z, 1.0, regle);
        }
    }

    /// Chacune retourne à sa place, et celle qu'on a choisie passe devant.
    pub fn recents_ferme(&mut self, choix: Option<usize>) {
        if !self.recents.ouvert {
            return;
        }
        let choisie = choix.and_then(|i| self.recents.vues.get(i)).map(|v| v.window.clone());
        self.recents.voile.va(0.0, UI);
        (self.recents.ouvert, self.recents.tenu, self.recents.choix, self.recents.appui) = (false, false, None, None);
        for v in std::mem::take(&mut self.recents.vues).into_iter().rev() {
            let (Some(i), mut vol) = (self.de(&v.window), v.vol) else { continue };
            let reduite = self.fens[i].etat == Etat::Cachee;
            if reduite {
                let coin = self.fens[i].avant_cachee.take().unwrap_or_default();
                self.space.map_element(v.window.clone(), coin, false);
                self.fens[i].etat = Etat::Posee;
            }
            if reduite && choisie.as_ref() != Some(&v.window) {
                vol.va(self.nid(i), 0.0, FERME);
            } else {
                vol.va(self.but(i), 1.0, OUVRE);
            }
            self.fens[i].vol = Some(vol);
        }
        let devant = choisie.and_then(|w| self.de(&w)).or_else(|| self.dessus());
        self.donne_la_main(devant);
    }

    /// Une fenêtre s'est fermée : les autres prennent sa place.
    pub fn recents_perd(&mut self, w: &Window) {
        if self.recents.a(w) {
            self.recents.vues.retain(|v| &v.window != w);
            (self.recents.choix, self.recents.appui) = (None, None);
            self.recents_range(UI);
        }
    }

    // --- La souris et le doigt ---

    /// À côté, la vue se ferme ; sur une icône du dock, le clic compte aussi.
    pub fn recents_appuie(&mut self, pos: Point<f64, Logical>) -> bool {
        if !self.recents.ouvert {
            return false;
        }
        if self.dock.sous(pos).flatten().is_some() {
            self.recents_ferme(None);
            return false;
        }
        self.recents.choix = self.recents.sous(pos);
        self.recents.appui = Some(self.recents.choix);
        true
    }

    pub fn recents_relache(&mut self, pos: Point<f64, Logical>) -> bool {
        let Some(appui) = self.recents.appui.take() else { return false };
        if appui == self.recents.sous(pos) {
            self.recents_ferme(appui);
        }
        true
    }

    pub fn recents_survole(&mut self, pos: Point<f64, Logical>) {
        let choix = self.recents.sous(pos);
        // Avec Alt+Tab, une souris posée à côté ne change pas le choix.
        if self.recents.ouvert && choix != self.recents.choix && (choix.is_some() || !self.recents.tenu) {
            self.recents.choix = choix;
            self.sale = true;
        }
    }

    /// Le bouton du milieu ferme la fenêtre qu'il touche.
    pub fn recents_quitte(&mut self, pos: Point<f64, Logical>) {
        if let Some(i) = self.recents.sous(pos).and_then(|i| self.de(&self.recents.vues[i].window)) {
            self.demande_fermer(i);
        }
    }

    // --- Le clavier ---

    fn recents_avance_de(&mut self, sens: isize) {
        let n = self.recents.vues.len() as isize;
        if n > 0 {
            let depart = self.recents.choix.map_or(if sens > 0 { -1 } else { 0 }, |i| i as isize);
            self.recents.choix = Some((depart + sens).rem_euclid(n) as usize);
        }
    }

    /// Pour le lecteur d'écran.
    pub fn recents_dit(&self) -> Option<String> {
        let r = &self.recents;
        let titre = |i: usize| self.fens.iter().position(|f| f.window == r.vues[i].window).map(|f| self.titre(f));
        let mots = || match r.choix {
            _ if r.vues.is_empty() => "Aucune fenêtre ouverte".into(),
            choix => choix.filter(|&i| i < r.vues.len()).and_then(titre).unwrap_or("Fenêtres ouvertes".into()),
        };
        r.ouvert.then(mots)
    }

    pub fn recents_tape(&mut self, sym: Keysym) {
        match sym.raw() {
            keysyms::KEY_Escape => self.recents_ferme(None),
            keysyms::KEY_Right | keysyms::KEY_Down | keysyms::KEY_Tab => self.recents_avance_de(1),
            keysyms::KEY_Left | keysyms::KEY_Up | keysyms::KEY_ISO_Left_Tab => self.recents_avance_de(-1),
            keysyms::KEY_Return | keysyms::KEY_KP_Enter | keysyms::KEY_space => self.recents_ferme(self.recents.choix),
            _ => {}
        }
        self.sale = true;
    }

    /// Alt+Tab : la fenêtre d'avant est choisie tout de suite.
    pub fn alt_tab(&mut self, sens: isize) {
        let devant = self.dessus().is_some();
        self.recents_ouvre();
        self.recents.tenu = self.recents.ouvert;
        if sens > 0 && devant && self.recents.vues.len() > 1 {
            self.recents.choix = Some(0);
        }
        self.recents_avance_de(sens);
    }

    pub fn alt_lache(&mut self) {
        self.recents_ferme(self.recents.choix);
    }

    // --- À l'écran ---

    pub fn recents_avance(&mut self, dt: f64) -> bool {
        let r = &mut self.recents;
        let mut bouge = r.voile.avance(dt, 0.004);
        if r.ouvert {
            r.age += dt;
            bouge |= r.age < ATTENTE + ARRIVEE + RETARD * r.vues.len() as f64;
            for v in &mut r.vues {
                bouge |= v.vol.avance(dt);
            }
        }
        bouge
    }

    pub fn recents_prepare(&mut self, p: &Pinceau, r: &mut GlesRenderer) {
        if !self.recents.ouvert {
            return;
        }
        let mot = |r: &mut GlesRenderer, mots: &str, corps: u32| {
            let l = largeur(&p.options, mots, corps, 600).ceil() as u32 + 4;
            let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="{l}" height="{}"><text x="2" y="{corps}" font-size="{corps}" font-weight="600" fill="#fff">{}</text></svg>"##, corps * 3 / 2, xml(mots));
            p.svg(r, svg.as_bytes(), (l, corps * 3 / 2))
        };
        for v in self.recents.vues.iter_mut().filter(|v| v.nom.is_none()) {
            let nom = v.icone.map(|k| &self.dock.applis[k].fiche.nom).filter(|_| v.place.size.w > 170.0);
            v.nom = Some(nom.and_then(|n| mot(r, &tient(&p.options, n, 16, 600, v.place.size.w - ICONE - 9.0), 16)));
        }
        if self.recents.vide.is_none() && self.recents.vues.is_empty() {
            self.recents.vide = mot(r, "Aucune fenêtre ouverte", 20);
        }
    }

    /// `coin` : celui de l'écran qu'on dessine. Les noms ne sont que sur le premier.
    pub fn recents_morceaux(&self, r: &mut GlesRenderer, p: &Pinceau, coin: Point<f64, Logical>, m: &mut Vec<Morceau>) {
        let (s, voile, premier) = (&self.recents, self.recents.voile.v.clamp(0.0, 1.0), coin == Point::default());
        for (i, v) in s.vues.iter().enumerate().filter(|_| premier) {
            let q = 1.0 - (1.0 - ((s.age - ATTENTE - RETARD * i as f64) / ARRIVEE).clamp(0.0, 1.0)).powi(5);
            let nom = v.nom.as_ref().and_then(Option::as_ref);
            let l = ICONE + nom.map_or(0.0, |n| 9.0 + n.taille.w);
            let (x, y) = (v.place.loc.x + (v.place.size.w - l) / 2.0, v.place.loc.y - NOM + 14.0 * (1.0 - q));
            m.extend(v.icone.and_then(|k| self.dock.icone(p, k, cadre(x, y, ICONE, ICONE), None, q)));
            if let Some(n) = nom {
                m.push(p.image(n, (x + ICONE + 9.0, y + (ICONE - n.taille.h) / 2.0 + 1.0).into(), n.taille, q));
            }
        }
        for (i, v) in s.vues.iter().enumerate() {
            let Some(f) = self.de(&v.window).map(|i| &self.fens[i]) else { continue };
            let z = v.vol.cadre();
            let z = cadre(z.loc.x - coin.x, z.loc.y - coin.y, z.size.w, z.size.h);
            if v.vol.t.v < 0.999 {
                self.vol(r, p, f, &v.vol, coin, m);
                continue;
            }
            self.posee(r, p, f, z, m);
            if s.choix == Some(i) {
                // Un anneau clair autour de celle qu'on va choisir.
                let (d, k) = (5.0, z.size.w / f.window.geometry().size.w.max(1) as f64);
                m.push(p.tuile(cadre(z.loc.x - d, z.loc.y - d, z.size.w + 2.0 * d, z.size.h + 2.0 * d), &Tuile::unie([1.0; 4], (22.0 * k + d) as f32), 0.75 * voile));
            }
        }
        if let Some(d) = s.vide.as_ref().filter(|_| premier && s.vues.is_empty() && s.ouvert) {
            m.push(p.image(d, ((self.ecran.w as f64 - d.taille.w) / 2.0, self.ecran.h as f64 * 0.42).into(), d.taille, voile));
        }
    }

    /// Le fond assombri, derrière toutes les fenêtres : celles qui reviennent à leur place aussi.
    pub fn recents_voile(&self, p: &Pinceau, m: &mut Vec<Morceau>) {
        let voile = self.recents.voile.v.clamp(0.0, 1.0);
        if voile > 0.004 {
            m.push(p.tuile(Cadre::from_size(self.ecran.to_f64()), &Tuile::unie([0.031, 0.063, 0.157, 1.0], 0.0), 0.5 * voile));
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn les_memes_places_que_la_vue_actuelle() {
        let c = places((1920.0, 1080.0), &[(1000.0, 700.0), (800.0, 600.0)]);
        assert_eq!((c[0].size.w, c[0].size.h, c[1].size.w), (600.0, 420.0, 480.0));
        assert_eq!((c[0].loc.x, c[0].loc.y), (398.0, 310.0));
        assert_eq!(c[1].loc.x, 398.0 + 600.0 + ECART);
    }

    #[test]
    fn toutes_se_voient_quel_que_soit_leur_nombre() {
        for ecran in [(1536.0, 960.0), (960.0, 1536.0), (1920.0, 1080.0)] {
            for n in 1..30 {
                let t: Vec<_> = (0..n).map(|i| if i % 3 == 0 { (ecran.0, ecran.1 - 34.0) } else { (700.0, 560.0) }).collect();
                let c = places(ecran, &t);
                assert_eq!(c.len(), n);
                for (i, a) in c.iter().enumerate() {
                    assert!(a.size.w > 40.0 && a.size.h > 30.0, "{n} fenêtres sur {ecran:?} : {a:?}");
                    assert!(a.loc.x >= 20.0 && a.loc.x + a.size.w <= ecran.0 - 20.0 && a.loc.y - NOM >= 34.0 && a.loc.y + a.size.h <= ecran.1 - 80.0, "{n} fenêtres sur {ecran:?} : {a:?}");
                    assert!(c[i + 1..].iter().all(|b| !a.overlaps(*b)));
                }
            }
        }
    }
}
