//! Le clavier à l'écran, quand le PC est replié en tablette. Il monte dès qu'un doigt touche un champ de texte (champ.rs), et ses lettres
//! vont au champ, au panneau des applis, à l'écran verrouillé, ou, pour les applis qui ne savent rien de tout ça, aux vraies touches.
use std::{
    fmt::Write as _,
    time::{Duration, Instant},
};

use smithay::{
    backend::{
        input::{KeyState, TouchSlot},
        renderer::gles::GlesRenderer,
    },
    input::keyboard::{FilterResult, Keysym},
    reexports::calloop::timer::{TimeoutAction, Timer},
    utils::{Clock, Logical, Monotonic, Point, Size, SERIAL_COUNTER},
};

use crate::{
    anim::{Ressort, ACCUEIL, UI},
    dessin::{xml, Dessin, Morceau, Pinceau, Tuile},
    dock::c,
    etat::Bureau,
    reglages::{cadre, hex, trait_, Cadre, Couleurs, BLEU},
};

/// Une touche sur les dix d'une main fait deux centimètres, comme sur un vrai clavier : pas plus large, même sur un grand écran.
const LARGE: f64 = 1180.0;
const MARGE: f64 = 10.0;
/// Rester appuyé : les accents, ou effacer sans s'arrêter.
const LONG: Duration = Duration::from_millis(380);
const EFFACE: Duration = Duration::from_millis(48);
/// Deux fois « Maj » : toutes en grand.
const DEUX_FOIS: Duration = Duration::from_millis(400);

const TOUCHES: &str = "M4.500 6.500h15a1.500 1.500 0 0 1 1.500 1.500v8a1.500 1.500 0 0 1-1.500 1.500h-15A1.500 1.500 0 0 1 3 16V8a1.500 1.500 0 0 1 1.500-1.500zM7 10h.01M10.300 10h.01M13.700 10h.01M17 10h.01M8 14h8";
const MAJ: &str = "M12 4.500L5 11.500h3.500v6.500h7v-6.500H19z";
const RETOUR: &str = "M9 6h10.500v12H9l-5.500-6zM12 9.500l4.500 5M16.500 9.500l-4.500 5";
const ENTREE: &str = "M19 6v6.500H5.500M10 8l-4.500 4.500L10 17";
const RANGER: &str = "M6 9.500l6 6 6-6";

// Onze touches par rangée. ⌫ efface, ⇧ passe en grand, № change de page, ⌄ range le clavier, ␣ est l'espace, ⏎ valide.
const BAS: &str = "№⌄,␣.⏎";
const AZERTY: [&str; 5] = ["1234567890⌫", "azertyuiopé", "qsdfghjklmè", "⇧wxcvbnàç'⇧", BAS];
const QWERTY: [&str; 5] = ["1234567890⌫", "qwertyuiop-", "asdfghjkl;'", "⇧zxcvbnm!?⇧", BAS];
const QWERTZ: [&str; 5] = ["1234567890⌫", "qwertzuiopü", "asdfghjklöä", "⇧yxcvbnmß'⇧", BAS];
const SIGNES: [&str; 5] = ["1234567890⌫", "@#€&_-+()/\\", "*\"':;!?«»=%", "~`|[]{}<>°^", BAS];

fn poids(t: char) -> f64 {
    match t {
        '␣' => 5.0,
        '№' | '⏎' => 1.5,
        _ => 1.0,
    }
}

/// Ce qu'on trouve en restant appuyé.
fn accents(t: char) -> &'static str {
    match t {
        'e' => "êëéè€",
        'a' => "âàäæ",
        'i' => "îï",
        'o' => "ôöœ",
        'u' => "ùûü",
        'y' => "ÿ",
        'c' => "ç",
        'n' => "ñ",
        's' => "ß",
        '.' => "…?!:;",
        ',' => ";:",
        '\'' => "\"«»",
        '€' => "$£",
        '-' => "–_",
        _ => "",
    }
}

fn grande(l: char) -> char {
    let mut g = l.to_uppercase();
    // « ß » deviendrait « SS » : il reste tel quel.
    match (g.next(), g.next()) {
        (Some(g), None) => g,
        _ => l,
    }
}

/// Les touches et leur place dans le clavier, d'une rangée à l'autre sans trou : un doigt un peu à côté compte.
fn places(rangees: &[&str; 5], ecran: Size<i32, Logical>) -> Vec<(char, Cadre)> {
    let l = (ecran.w as f64 - 2.0 * MARGE).min(LARGE);
    let (gauche, unite, rang) = ((ecran.w as f64 - l) / 2.0, l / 11.0, rang(ecran));
    let mut tout = Vec::new();
    for (j, r) in rangees.iter().enumerate() {
        let mut x = gauche;
        for t in r.chars() {
            tout.push((t, cadre(x, MARGE + j as f64 * rang, poids(t) * unite, rang)));
            x += poids(t) * unite;
        }
    }
    tout
}

fn rang(ecran: Size<i32, Logical>) -> f64 {
    (ecran.w.min(ecran.h) as f64 * 0.062).round().clamp(44.0, 60.0)
}

fn haut(ecran: Size<i32, Logical>) -> f64 {
    5.0 * rang(ecran) + 2.0 * MARGE
}

/// La touche elle-même, un peu plus petite que la place qu'elle prend.
fn face(z: Cadre) -> Cadre {
    cadre(z.loc.x + 3.0, z.loc.y + 3.0, z.size.w - 6.0, z.size.h - 6.0)
}

#[derive(Clone, Copy, PartialEq)]
enum Maj {
    Non,
    /// Pour la prochaine lettre seulement.
    Une,
    Toujours,
}

struct Appui {
    /// `None` : la souris.
    doigt: Option<TouchSlot>,
    touche: char,
    /// Une vieille minuterie ne doit rien à cet appui.
    numero: u64,
}

/// Les accents d'une lettre, au-dessus d'elle.
struct Choix {
    lettres: Vec<char>,
    z: Cadre,
    sur: usize,
    dessin: Option<Dessin>,
}

pub struct Clavier {
    pub tablette: bool,
    vue: Ressort,
    maj: Maj,
    maj_quand: Instant,
    signes: bool,
    /// En petit, en grand, bloqué en grand, et les signes.
    dessins: [Option<Dessin>; 4],
    appui: Option<Appui>,
    numero: u64,
    choix: Option<Choix>,
    /// Ce que l'appli monte pour que la ligne où l'on écrit reste visible.
    pub leve: Ressort,
    pub bouton: Option<Dessin>,
}

impl Clavier {
    pub fn new() -> Self {
        Self {
            tablette: false,
            vue: Ressort::new(0.0),
            maj: Maj::Non,
            maj_quand: Instant::now(),
            signes: false,
            dessins: Default::default(),
            appui: None,
            numero: 0,
            choix: None,
            leve: Ressort::new(0.0),
            bouton: None,
        }
    }

    pub fn ouvert(&self) -> bool {
        self.vue.but == 1.0
    }

    /// Le thème, la langue ou l'écran a changé.
    pub fn oublie(&mut self) {
        self.dessins = Default::default();
        self.choix = None;
    }

    fn page(&self) -> usize {
        if self.signes { 3 } else { self.maj as usize }
    }

    /// Ce que cette touche écrit.
    fn lettre(&self, t: char) -> char {
        if self.maj == Maj::Non || self.signes { t } else { grande(t) }
    }
}

/// Une page entière en une seule image.
fn svg(touches: &[(char, Cadre)], (l, h): (f64, f64), k: &Couleurs, sombre: bool, maj: Maj, signes: bool, langue: &str) -> String {
    let (fond, claire, autre) = if sombre { (k.blanc, k.creux2, k.creux) } else { (k.creux2, k.blanc, k.puce) };
    let (encre, encre2) = (hex(k.encre), hex(k.encre2));
    let mut s = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{l}" height="{h}"><rect width="{l}" height="{h}" fill="{}"/>"#, hex(fond));
    for &(t, z) in touches {
        let z = face(z);
        let (mx, my) = (z.loc.x + z.size.w / 2.0, z.loc.y + z.size.h / 2.0);
        let bloque = t == '⇧' && maj == Maj::Toujours;
        let couleur = match t {
            '⏎' => BLEU,
            _ if bloque => BLEU,
            '⌫' | '№' | '⌄' => autre,
            '⇧' if maj == Maj::Non => autre,
            _ => claire,
        };
        let _ = write!(s, r#"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" rx="10" fill="{}"/>"#, z.loc.x, z.loc.y, z.size.w, z.size.h, hex(couleur));
        let blanc = t == '⏎' || bloque;
        let icone = match t {
            '⇧' => MAJ,
            '⌫' => RETOUR,
            '⏎' => ENTREE,
            '⌄' => RANGER,
            _ => "",
        };
        if !icone.is_empty() {
            s += &trait_(icone, mx - 12.0, my - 12.0, 24.0, if blanc { "#fff" } else { &encre }, 1.0);
            continue;
        }
        let lettre = if maj == Maj::Non || signes { t } else { grande(t) }.to_string();
        let (mots, corps, graisse, teinte) = match t {
            '№' => (if signes { "ABC" } else { "?123" }, 16, 600, &encre),
            '␣' => (langue, 14, 500, &encre2),
            _ => (lettre.as_str(), 23, 500, &encre),
        };
        let _ = write!(s, r#"<text x="{mx:.2}" y="{:.2}" text-anchor="middle" font-size="{corps}" font-weight="{graisse}" fill="{teinte}">{}</text>"#, my + corps as f64 * 0.35, xml(mots));
    }
    s + "</svg>"
}

impl Bureau {
    fn rangees(&self) -> &'static [&'static str; 5] {
        if self.clavier.signes {
            return &SIGNES;
        }
        match self.langue.split(['+', '(', ',']).next().unwrap_or_default() {
            "fr" | "be" => &AZERTY,
            "de" | "at" | "ch" => &QWERTZ,
            _ => &QWERTY,
        }
    }

    /// Le haut du clavier, ou le bas de l'écran s'il n'est pas là.
    pub fn clavier_haut(&self) -> f64 {
        self.ecran.h as f64 - haut(self.ecran) * self.clavier.vue.v
    }

    fn clavier_zone(&self) -> Cadre {
        cadre(0.0, self.clavier_haut(), self.ecran.w as f64, haut(self.ecran))
    }

    /// L'endroit est au clavier : l'appli dessous ne voit pas la souris.
    pub fn clavier_sous(&self, pos: Point<f64, Logical>) -> bool {
        self.clavier.ouvert() && self.clavier_zone().contains(pos) || self.clavier_bouton().is_some_and(|z| z.contains(pos))
    }

    /// Le petit clavier de la barre du haut : pour les applis qui ne disent pas quand on écrit.
    pub fn clavier_bouton(&self) -> Option<Cadre> {
        let z = self.capsule().filter(|_| self.clavier.tablette)?;
        Some(cadre(z.loc.x - 52.0, z.loc.y, 44.0, z.size.h))
    }

    pub fn clavier_ouvre(&mut self, oui: bool) {
        if oui == self.clavier.ouvert() || oui && !self.clavier.tablette {
            return;
        }
        println!("clavier {}", if oui { "ouvert" } else { "rangé" });
        let k = &mut self.clavier;
        k.vue.va(oui as u8 as f64, if oui { UI } else { ACCUEIL });
        (k.appui, k.choix) = (None, None);
        if oui {
            (k.maj, k.signes) = (Maj::Non, false);
        }
        self.sale = true;
    }

    // --- Les doigts ---

    /// Dit si ce doigt, ou ce clic, est pour le clavier.
    pub fn clavier_pose(&mut self, doigt: Option<TouchSlot>, pos: Point<f64, Logical>) -> bool {
        if self.repos.menu_ouvert() {
            return false;
        }
        // L'écran verrouillé cache la barre du haut.
        if !self.verrouille() && self.clavier_bouton().is_some_and(|z| z.contains(pos)) {
            self.clavier_ouvre(!self.clavier.ouvert());
            return true;
        }
        let z = self.clavier_zone();
        if !self.clavier.ouvert() || !z.contains(pos) {
            return false;
        }
        // Le doigt suivant se pose souvent avant que l'autre se lève : la première lettre part tout de suite.
        self.clavier_valide();
        let Some((touche, _)) = places(self.rangees(), self.ecran).into_iter().find(|(_, q)| q.contains(pos - z.loc)) else { return true };
        self.clavier.numero += 1;
        let numero = self.clavier.numero;
        self.clavier.appui = Some(Appui { doigt, touche, numero });
        if touche == '⌫' {
            self.tape(Keysym::BackSpace);
        }
        if touche == '⌫' || !accents(touche).is_empty() {
            let _ = self.boucle.insert_source(Timer::from_duration(LONG), move |_, _, bureau: &mut Bureau| bureau.clavier_dure(numero));
        }
        self.sale = true;
        true
    }

    /// Le doigt est resté.
    fn clavier_dure(&mut self, numero: u64) -> TimeoutAction {
        let Some(touche) = self.clavier.appui.as_ref().filter(|a| a.numero == numero).map(|a| a.touche) else { return TimeoutAction::Drop };
        if touche == '⌫' {
            self.tape(Keysym::BackSpace);
            return TimeoutAction::ToDuration(EFFACE);
        }
        let Some((_, q)) = places(self.rangees(), self.ecran).into_iter().find(|(t, _)| *t == touche) else { return TimeoutAction::Drop };
        let lettres: Vec<char> = accents(touche).chars().map(|l| self.clavier.lettre(l)).collect();
        let (cote, l) = (54.0, 54.0 * lettres.len() as f64 + 12.0);
        let x = (q.loc.x + q.size.w / 2.0 - 6.0 - cote / 2.0).min(self.ecran.w as f64 - l - 8.0).max(8.0);
        let z = cadre(x, self.clavier_zone().loc.y + q.loc.y - cote - 18.0, l, cote + 12.0);
        // Le premier est déjà choisi : lever le doigt suffit. Au bord droit, c'est celui qui est au-dessus du doigt.
        let sur = (((q.loc.x + q.size.w / 2.0 - x - 6.0) / cote).max(0.0) as usize).min(lettres.len() - 1);
        self.clavier.choix = Some(Choix { lettres, z, sur, dessin: None });
        self.sale = true;
        TimeoutAction::Drop
    }

    pub fn clavier_glisse(&mut self, doigt: Option<TouchSlot>, pos: Point<f64, Logical>) -> bool {
        if self.clavier.appui.as_ref().is_none_or(|a| a.doigt != doigt) {
            return false;
        }
        if let Some(k) = &mut self.clavier.choix {
            let sur = (((pos.x - k.z.loc.x - 6.0) / 54.0).max(0.0) as usize).min(k.lettres.len() - 1);
            self.sale |= std::mem::replace(&mut k.sur, sur) != sur;
        }
        true
    }

    pub fn clavier_leve(&mut self, doigt: Option<TouchSlot>) -> bool {
        if self.clavier.appui.as_ref().is_none_or(|a| a.doigt != doigt) {
            return false;
        }
        self.clavier_valide();
        true
    }

    /// Le geste est annulé : rien ne s'écrit.
    pub fn clavier_lache(&mut self) {
        (self.clavier.appui, self.clavier.choix) = (None, None);
    }

    fn clavier_valide(&mut self) {
        let Some(a) = self.clavier.appui.take() else { return };
        self.sale = true;
        let accent = self.clavier.choix.take().map(|k| k.lettres[k.sur]);
        match a.touche {
            '⌫' => {}
            '⌄' => self.clavier_ouvre(false),
            '№' => self.clavier.signes = !self.clavier.signes,
            '⏎' => self.tape(Keysym::Return),
            '␣' => self.tape(Keysym::space),
            '⇧' => {
                let k = &mut self.clavier;
                k.maj = match k.maj {
                    Maj::Non => Maj::Une,
                    Maj::Une if k.maj_quand.elapsed() < DEUX_FOIS => Maj::Toujours,
                    _ => Maj::Non,
                };
                k.maj_quand = Instant::now();
            }
            t => {
                let lettre = accent.unwrap_or(self.clavier.lettre(t));
                if self.clavier.maj == Maj::Une {
                    self.clavier.maj = Maj::Non;
                }
                self.tape(Keysym::from_char(lettre));
            }
        }
    }

    // --- Où vont les lettres ---

    fn tape(&mut self, sym: Keysym) {
        if self.verrouille() {
            return self.verrou_touche(sym, false);
        }
        if self.admin.ouvert() {
            return self.admin_touche(sym, false);
        }
        if self.tiroir.ouvert() {
            return self.tiroir_tape(sym, false);
        }
        if sym.key_char().is_some_and(|l| !l.is_control() && self.champs.ecris(&l.to_string())) {
            return;
        }
        let clavier = self.seat.get_keyboard().unwrap();
        let trouvee = clavier.with_xkb_state(self, |x| {
            let x = x.xkb().lock().unwrap();
            let l = x.active_layout().0;
            // SAFETY : la carte des touches ne sort pas d'ici.
            let carte = unsafe { x.keymap() };
            let trouvee = (carte.min_keycode().raw()..=carte.max_keycode().raw()).find_map(|t| (0..4).find(|&n| carte.key_get_syms_by_level(t.into(), l, n).contains(&sym)).map(|n| (t, n)));
            trouvee
        });
        // Ce signe n'est pas sur ce clavier, et l'appli n'attend pas de texte.
        let Some((touche, niveau)) = trouvee else { return };
        // Les quatre niveaux d'une touche : seule, avec Maj, avec AltGr, avec les deux.
        let avec = [(1, 50), (2, 108)].into_iter().filter(|(n, _)| niveau & n != 0).map(|(_, t)| t);
        let suite: Vec<u32> = avec.chain([touche]).collect();
        let temps = Duration::from(Clock::<Monotonic>::new().now()).as_millis() as u32;
        let appuis = suite.iter().map(|t| (*t, KeyState::Pressed)).chain(suite.iter().rev().map(|t| (*t, KeyState::Released)));
        for (t, etat) in appuis {
            clavier.input::<(), _>(self, t.into(), etat, SERIAL_COUNTER.next_serial(), temps, |_, _, _| FilterResult::Forward);
        }
    }

    // --- À l'écran ---

    pub fn clavier_avance(&mut self, dt: f64) -> bool {
        // La ligne où l'on écrit, dans la fenêtre du dessus.
        let ligne = self.champs.ligne.filter(|_| self.clavier.ouvert() && !self.verrouille() && !self.tiroir.ouvert()).and_then(|(y, h)| {
            let w = &self.fens[self.dessus()?].window;
            Some((self.space.element_location(w)?.y - w.geometry().loc.y + y + h) as f64)
        });
        let but = ligne.map_or(0.0, |y| (y + 28.0 + haut(self.ecran) - self.ecran.h as f64).clamp(0.0, haut(self.ecran)));
        if self.clavier.leve.but != but {
            self.clavier.leve.va(but, UI);
        }
        self.clavier.vue.avance(dt, 0.002) | self.clavier.leve.avance(dt, 0.3)
    }

    pub fn clavier_prepare(&mut self, p: &Pinceau, r: &mut GlesRenderer) {
        if self.clavier.tablette && self.clavier.bouton.is_none() {
            let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20">{}</svg>"#, trait_(TOUCHES, 0.0, 0.0, 20.0, &hex(self.rapides.encre_barre()), 1.0));
            self.clavier.bouton = p.svg(r, svg.as_bytes(), (20, 20));
        }
        if !self.clavier.ouvert() {
            return;
        }
        let (k, sombre) = (self.rapides.couleurs(), self.rapides.sombre());
        let page = self.clavier.page();
        if self.clavier.dessins[page].is_none() {
            let (l, h) = (self.ecran.w as f64, haut(self.ecran));
            let langue = if self.langue.starts_with("fr") { "Français" } else { "" };
            let svg = svg(&places(self.rangees(), self.ecran), (l, h), &k, sombre, self.clavier.maj, self.clavier.signes, langue);
            self.clavier.dessins[page] = p.svg(r, svg.as_bytes(), (l as u32, h as u32));
        }
        if let Some(q) = self.clavier.choix.as_mut().filter(|q| q.dessin.is_none()) {
            let mut s = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}">"#, q.z.size.w, q.z.size.h);
            for (i, l) in q.lettres.iter().enumerate() {
                let _ = write!(s, r#"<text x="{}" y="41" text-anchor="middle" font-size="24" font-weight="500" fill="{}">{}</text>"#, 33 + 54 * i, hex(k.encre), xml(&l.to_string()));
            }
            q.dessin = p.svg(r, (s + "</svg>").as_bytes(), (q.z.size.w as u32, q.z.size.h as u32));
        }
    }

    pub fn clavier_morceaux(&self, p: &Pinceau, m: &mut Vec<Morceau>) {
        let k = &self.clavier;
        if k.vue.v <= 0.002 {
            return;
        }
        let couleurs = self.rapides.couleurs();
        if let Some(q) = &k.choix {
            m.extend(q.dessin.as_ref().map(|d| p.image(d, q.z.loc, q.z.size, 1.0)));
            m.push(p.tuile(cadre(q.z.loc.x + 6.0 + 54.0 * q.sur as f64, q.z.loc.y + 6.0, 54.0, 54.0), &Tuile::unie(c(BLEU), 12.0), 0.24));
            let blanc = c(couleurs.blanc);
            m.push(p.tuile(q.z, &Tuile { haut: blanc, bas: blanc, rayon: 16.0, marge: 34.0, ombre: 0.26, lisere: 0.0 }, 1.0));
        }
        let z = self.clavier_zone();
        if let Some(q) = k.appui.as_ref().and_then(|a| places(self.rangees(), self.ecran).into_iter().find(|(t, _)| *t == a.touche)) {
            let mut f = face(q.1);
            f.loc += z.loc;
            m.push(p.tuile(f, &Tuile::unie(c(couleurs.encre), 10.0), 0.14));
        }
        // Rangé en changeant de page, il garde celle qu'il montrait.
        let d = k.dessins[k.page()].as_ref().or_else(|| k.dessins.iter().flatten().next());
        m.extend(d.map(|d| p.image(d, z.loc, z.size, 1.0)));
    }

    pub fn clavier_bouton_morceau(&self, p: &Pinceau, m: &mut Vec<Morceau>) {
        let (Some(z), Some(d)) = (self.clavier_bouton(), &self.clavier.bouton) else { return };
        m.push(p.image(d, (z.loc.x + 12.0, z.loc.y + 3.0).into(), d.taille, 1.0));
        if self.clavier.ouvert() {
            m.push(self.voile_barre(p, z, 1.0));
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn chaque_rangee_remplit_le_clavier() {
        for ecran in [Size::from((1536, 960)), Size::from((960, 1536)), Size::from((1920, 1080))] {
            for page in [&AZERTY, &QWERTY, &QWERTZ, &SIGNES] {
                let t = places(page, ecran);
                for j in 0..5 {
                    let y = MARGE + (j as f64 + 0.5) * rang(ecran);
                    let l: f64 = t.iter().filter(|(_, z)| z.loc.y < y && z.loc.y + z.size.h > y).map(|(_, z)| z.size.w).sum();
                    assert!((l - (ecran.w as f64 - 2.0 * MARGE).min(LARGE)).abs() < 0.01, "{} : {l}", page[j]);
                }
            }
            assert!(haut(ecran) < ecran.h as f64 * 0.4);
        }
    }

    #[test]
    fn les_lettres_passent_en_grand() {
        assert_eq!(['é', 'œ', 'ß', '1'].map(grande), ['É', 'Œ', 'ß', '1']);
        assert!(accents('e').contains('ê') && accents('k').is_empty());
    }
}
