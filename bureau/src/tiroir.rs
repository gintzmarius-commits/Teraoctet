//! Toutes les applis : un panneau blanc qui sort de son icône dans le dock. On tape, il cherche.
use std::time::{Duration, Instant};

use smithay::{
    backend::renderer::gles::GlesRenderer,
    input::keyboard::{keysyms, Keysym},
    utils::{Logical, Point, Size, SERIAL_COUNTER},
};

use crate::{
    anim::{self, Ressort, ACCUEIL, OUVRE, UI},
    applis::{simple, Nouvelles},
    dessin::{largeur, xml, Dessin, Morceau, Pinceau, Tuile},
    dock::{c, Dock, APPLIS},
    etat::{Bureau, Etat},
    reglages::{cadre, hex, trait_, Cadre, BLEU},
};

// Les mêmes mesures que le panneau actuel (tiroir.js, feuille.css).
const COLS: usize = 6;
const LARGE: f64 = 830.0;
const BORD: (f64, f64) = (26.0, 20.0);
const CHAMP: (f64, f64) = (332.0, 42.0);
const LOUPE: &str = "M10.500 4.500a6 6 0 1 0 0 12 6 6 0 0 0 0-12zM15 15l5 5";
/// L'arrivée des icônes, l'une après l'autre.
const RETARD: f64 = 0.014;
const ARRIVEE: f64 = 0.42;
const EN_VUE: usize = 30;

pub struct Tiroir {
    vue: Ressort,
    /// Les secondes depuis l'ouverture.
    age: f64,
    mots: String,
    /// Les applis trouvées, par leur numéro dans le dock.
    montrees: Vec<usize>,
    defile: Ressort,
    /// La vitesse que le doigt a laissée, en points par seconde.
    elan: f64,
    vitesse: f64,
    quand: Instant,
    /// Celle que les flèches ont choisie. Sans elle, « Entrée » ouvre la première.
    choix: Option<usize>,
    leves: Vec<(usize, Ressort)>,
    appui: Option<Appui>,
    champ: Option<Dessin>,
    rien: Option<Dessin>,
}

struct Appui {
    case: Option<usize>,
    y: f64,
    glisse: bool,
}

struct Plan {
    z: Cadre,
    /// Plus petit sur un petit écran.
    k: f64,
    /// La partie qui défile.
    vue: Cadre,
}

fn echelle(ecran: Size<i32, Logical>) -> f64 {
    (ecran.w.min(ecran.h) as f64 / 1080.0).clamp(0.86, 1.0)
}

fn large(ecran: Size<i32, Logical>) -> f64 {
    (LARGE * echelle(ecran)).min(ecran.w as f64 - 40.0)
}

fn corps(ecran: Size<i32, Logical>) -> u32 {
    (14.6 * echelle(ecran)).round() as u32
}

/// La taille du nom sous une icône, et la place qu'il a.
pub fn nom(ecran: Size<i32, Logical>) -> (u32, f64) {
    (corps(ecran), (large(ecran) - 2.0 * BORD.0) / COLS as f64 - 8.0)
}

impl Plan {
    fn new(ecran: Size<i32, Logical>, dock: f64) -> Self {
        // Trois rangées ; les marges ne rétrécissent pas.
        let (k, l) = (echelle(ecran), large(ecran));
        let h = (200.0 + 270.0 * k).min(dock - 70.0);
        let z = cadre(((ecran.w as f64 - l) / 2.0).round(), (dock - 18.0 - h).round(), l, h);
        let haut = BORD.1 + CHAMP.1 + 12.0;
        Self { k, z, vue: cadre(z.loc.x + BORD.0, z.loc.y + haut, l - 2.0 * BORD.0, h - haut - BORD.1) }
    }

    fn champ(&self) -> Cadre {
        cadre(self.z.loc.x + (self.z.size.w - CHAMP.0) / 2.0, self.z.loc.y + BORD.1, CHAMP.0, CHAMP.1)
    }

    fn rang(&self) -> f64 {
        66.0 * self.k + 51.0
    }

    fn case(&self, i: usize, defile: f64) -> Cadre {
        let l = self.vue.size.w / COLS as f64;
        cadre(self.vue.loc.x + (i % COLS) as f64 * l, self.vue.loc.y + 4.0 + (i / COLS) as f64 * self.rang() - defile, l, self.rang() - 8.0)
    }

    fn icone(&self, case: Cadre) -> Cadre {
        let cote = 66.0 * self.k;
        cadre(case.loc.x + (case.size.w - cote) / 2.0, case.loc.y + 9.0, cote, cote)
    }

    /// Jusqu'où on peut défiler.
    fn max(&self, n: usize) -> f64 {
        (n.div_ceil(COLS) as f64 * self.rang() - self.vue.size.h).max(0.0)
    }

    fn sous(&self, p: Point<f64, Logical>, defile: f64, n: usize) -> Option<usize> {
        (0..n).find(|&i| self.vue.contains(p) && self.case(i, defile).contains(p))
    }
}

/// Les applis dont le nom, le genre ou les mots-clés contiennent `mots` : d'abord celles dont le nom commence par là.
fn trouvees(dock: &Dock, mots: &str) -> Vec<usize> {
    let q = simple(mots.trim());
    let rang = |nom: &str| if nom.starts_with(&q) { 0 } else { 1 + !nom.contains(&q) as u8 };
    let mut l: Vec<_> = dock.applis.iter().enumerate().filter(|(_, a)| a.fiche.montree && a.fiche.texte.contains(&q)).map(|(k, a)| (simple(&a.fiche.nom), k)).map(|(nom, k)| (rang(&nom), nom, k)).collect();
    l.sort();
    l.into_iter().map(|(_, _, k)| k).collect()
}

/// Où la flèche mène, depuis la case choisie. `None` : on revient au champ.
fn fleche(choix: Option<usize>, brut: u32, n: usize) -> Option<usize> {
    let dernier = n.checked_sub(1)?;
    match (brut, choix) {
        (keysyms::KEY_Down | keysyms::KEY_Right | keysyms::KEY_Tab, None) => Some(0),
        (keysyms::KEY_Down, Some(i)) => Some((i + COLS).min(dernier)),
        (keysyms::KEY_Right | keysyms::KEY_Tab, Some(i)) => Some((i + 1).min(dernier)),
        (keysyms::KEY_Up, Some(i)) => i.checked_sub(COLS),
        (_, Some(i)) => i.checked_sub(1),
        (_, None) => None,
    }
}

impl Tiroir {
    pub fn new() -> Self {
        Self {
            vue: Ressort::new(0.0),
            age: 0.0,
            mots: String::new(),
            montrees: Vec::new(),
            defile: Ressort::new(0.0),
            elan: 0.0,
            vitesse: 0.0,
            quand: Instant::now(),
            choix: None,
            leves: Vec::new(),
            appui: None,
            champ: None,
            rien: None,
        }
    }

    /// Pour le lecteur d'écran.
    pub fn dit(&self, dock: &Dock) -> Option<String> {
        let nom = |i: usize| self.montrees.get(i).map(|&k| dock.applis[k].fiche.nom.clone());
        let mots = || match self.choix {
            None if self.mots.is_empty() => "Applications".into(),
            choix => nom(choix.unwrap_or(0)).unwrap_or("Aucune appli".into()),
        };
        self.ouvert().then(mots)
    }

    pub fn ouvert(&self) -> bool {
        self.vue.but == 1.0
    }

    /// Le thème a changé.
    pub fn oublie(&mut self) {
        (self.champ, self.rien) = (None, None);
    }

    fn change(&mut self, dock: &Dock) {
        self.montrees = trouvees(dock, &self.mots);
        (self.defile, self.elan, self.choix, self.champ) = (Ressort::new(0.0), 0.0, None, None);
    }

    /// La liste suit le doigt, et résiste au bout.
    fn tire(&mut self, d: f64, max: f64) {
        let dehors = self.defile.v < 0.0 && d < 0.0 || self.defile.v > max && d > 0.0;
        self.defile = Ressort::new(self.defile.v + if dehors { d * 0.35 } else { d });
        let dt = self.quand.elapsed().as_secs_f64();
        (self.quand, self.elan) = (Instant::now(), 0.0);
        self.vitesse = if dt > 0.1 { 0.0 } else { 0.5 * self.vitesse + 0.5 * d / dt.max(0.004) };
    }

    fn lache(&mut self) {
        self.elan = if self.quand.elapsed() < Duration::from_millis(80) { self.vitesse } else { 0.0 };
        self.vitesse = 0.0;
    }
}

impl Bureau {
    /// Des applis installées, enlevées ou dessinées (applis.rs).
    pub fn nouvelles_applis(&mut self, n: Nouvelles) {
        // Les icônes du panneau attendent qu'on l'ouvre : rien à redessiner pour elles.
        self.sale |= n.liste.is_some() || self.tiroir.vue.v > 0.0;
        let liste = n.liste.is_some();
        if let Some(l) = &n.liste {
            anim::caractere(l.aspect.caractere);
            if l.aspect.fond != self.image {
                (self.image, self.fond, self.affichage.revoir) = (l.aspect.fond.clone(), None, true);
                self.autres.iter_mut().for_each(|a| a.echelle = 0.0); // À refaire aussi.
            }
        }
        self.dock.recoit(n);
        if liste && self.tiroir.ouvert() {
            self.tiroir.change(&self.dock);
        }
    }

    fn plan_tiroir(&self) -> Plan {
        Plan::new(self.ecran, self.dock.haut().min(self.clavier_haut()))
    }

    pub fn tiroir_ouvre(&mut self, oui: bool) {
        if oui == self.tiroir.ouvert() || !self.dock.pret || oui && self.admin.ouvert() {
            return;
        }
        self.sale = true;
        self.tiroir.vue.va(oui as u8 as f64, if oui { OUVRE } else { ACCUEIL });
        if !oui {
            self.clavier_ouvre(false);
            let dessus = self.dessus();
            return self.donne_la_main(dessus);
        }
        // L'appli lâche les touches qu'elle tenait : ce qu'on tape est pour le panneau.
        self.lache_menu();
        self.menus_ferme();
        self.recents_ferme(None);
        let clavier = self.seat.get_keyboard().unwrap();
        clavier.set_focus(self, None, SERIAL_COUNTER.next_serial());
        if self.rapides.ouvert() {
            self.rapides.ouvre(false);
        }
        self.dock.tais();
        self.tiroir.mots.clear();
        (self.tiroir.age, self.tiroir.leves) = (0.0, Vec::new());
        self.tiroir.change(&self.dock);
    }

    /// L'appli à cet endroit du panneau, et le cadre de son icône.
    pub fn tiroir_icone(&self, pos: Point<f64, Logical>) -> Option<(usize, Cadre)> {
        let (plan, t) = (self.plan_tiroir(), &self.tiroir);
        let i = plan.sous(pos, t.defile.v, t.montrees.len()).filter(|_| t.ouvert())?;
        Some((t.montrees[i], plan.icone(plan.case(i, t.defile.v))))
    }

    fn tiroir_lance(&mut self, k: usize) {
        self.tiroir_ouvre(false);
        match self.fens.iter().rposition(|f| f.icone == Some(k) && f.etat != Etat::Attend) {
            Some(i) => self.montre(i),
            None => self.ouvre_appli(k),
        }
    }

    /// Dit si le panneau garde ce clic pour lui. À côté, il se ferme ; sur une icône du dock, le clic compte aussi.
    pub fn tiroir_appuie(&mut self, pos: Point<f64, Logical>) -> bool {
        if !self.tiroir.ouvert() {
            return false;
        }
        let plan = self.plan_tiroir();
        if !plan.z.contains(pos) {
            self.tiroir_ouvre(false);
            if self.dock.sous(pos).flatten().is_some_and(|k| k != APPLIS) {
                return false;
            }
        }
        if self.au_doigt && plan.champ().contains(pos) {
            self.clavier_ouvre(true);
        }
        let case = plan.sous(pos, self.tiroir.defile.v, self.tiroir.montrees.len()).filter(|_| self.tiroir.ouvert());
        self.tiroir.appui = Some(Appui { case, y: pos.y, glisse: false });
        self.tiroir.elan = 0.0;
        true
    }

    pub fn tiroir_glisse(&mut self, pos: Point<f64, Logical>) {
        let (max, au_doigt, ouvert) = (self.plan_tiroir().max(self.tiroir.montrees.len()), self.au_doigt, self.tiroir.ouvert());
        let Some(a) = self.tiroir.appui.as_mut().filter(|_| au_doigt && ouvert) else { return };
        let d = a.y - pos.y;
        if a.glisse || d.abs() > 10.0 {
            // Au premier mouvement, la liste part de là où elle est, sans saut.
            let d = if a.glisse { d } else { 0.0 };
            (a.glisse, a.y) = (true, pos.y);
            self.tiroir.tire(d, max);
            self.sale = true;
        }
    }

    pub fn tiroir_relache(&mut self, pos: Point<f64, Logical>) -> bool {
        let Some(a) = self.tiroir.appui.take() else { return false };
        if a.glisse {
            self.tiroir.lache();
        } else if let Some(i) = a.case.filter(|&i| self.plan_tiroir().sous(pos, self.tiroir.defile.v, self.tiroir.montrees.len()) == Some(i)) {
            self.tiroir_lance(self.tiroir.montrees[i]);
        }
        true
    }

    /// La souris soulève l'icône qu'elle survole.
    pub fn tiroir_survole(&mut self, pos: Point<f64, Logical>) {
        let plan = self.plan_tiroir();
        let t = &mut self.tiroir;
        let dessus = if t.ouvert() { plan.sous(pos, t.defile.v, t.montrees.len()).map(|i| t.montrees[i]) } else { None };
        if let Some(k) = dessus.filter(|k| !t.leves.iter().any(|l| l.0 == *k)) {
            t.leves.push((k, Ressort::new(0.0)));
        }
        for (k, r) in &mut t.leves {
            r.va((dessus == Some(*k)) as u8 as f64, UI);
        }
        self.sale |= !t.leves.is_empty();
    }

    /// La molette, ou deux doigts sur le pavé tactile. `None` : les doigts se lèvent.
    pub fn tiroir_roule(&mut self, d: Option<f64>, doigts: bool) {
        let max = self.plan_tiroir().max(self.tiroir.montrees.len());
        let t = &mut self.tiroir;
        match d {
            Some(d) if doigts => t.tire(d, max),
            Some(d) => {
                t.elan = 0.0;
                t.defile.va((t.defile.but + 6.0 * d).clamp(0.0, max), UI);
            }
            None => t.lache(),
        }
        self.sale = true;
    }

    /// Une touche, pendant que le panneau est ouvert. `tenue` : avec Ctrl, Alt ou Super.
    pub fn tiroir_tape(&mut self, sym: Keysym, tenue: bool) {
        let n = self.tiroir.montrees.len();
        match sym.raw() {
            keysyms::KEY_Escape => self.tiroir_ouvre(false),
            keysyms::KEY_Return | keysyms::KEY_KP_Enter => {
                if let Some(&k) = self.tiroir.montrees.get(self.tiroir.choix.unwrap_or(0)) {
                    self.tiroir_lance(k);
                }
            }
            brut @ (keysyms::KEY_Up | keysyms::KEY_Down | keysyms::KEY_Left | keysyms::KEY_Right | keysyms::KEY_Tab | keysyms::KEY_ISO_Left_Tab) => {
                let plan = self.plan_tiroir();
                let t = &mut self.tiroir;
                t.choix = fleche(t.choix, brut, n);
                let haut = t.choix.map_or(0.0, |i| (i / COLS) as f64 * plan.rang());
                t.elan = 0.0;
                t.defile.va(t.defile.but.min(haut).max(haut + plan.rang() - plan.vue.size.h).clamp(0.0, plan.max(n)), UI);
            }
            keysyms::KEY_BackSpace => {
                self.tiroir.mots.pop();
                self.tiroir.change(&self.dock);
            }
            _ => {
                let Some(l) = sym.key_char().filter(|l| !l.is_control() && !tenue && self.tiroir.mots.len() < 200) else { return };
                self.tiroir.mots.push(l);
                self.tiroir.change(&self.dock);
            }
        }
        self.sale = true;
    }

    pub fn tiroir_avance(&mut self, dt: f64) -> bool {
        if self.tiroir.vue.v == 0.0 && self.tiroir.vue.but == 0.0 {
            return false;
        }
        let max = self.plan_tiroir().max(self.tiroir.montrees.len());
        let t = &mut self.tiroir;
        t.age += dt;
        let mut bouge = t.vue.avance(dt, 0.002) | (t.age < EN_VUE as f64 * RETARD + ARRIVEE);
        if t.elan.abs() > 12.0 {
            t.defile = Ressort::new(t.defile.v + t.elan * dt);
            t.elan *= (-dt / 0.325).exp();
            if t.defile.v < 0.0 || t.defile.v > max {
                // Au bout, l'élan finit dans le ressort qui ramène la liste.
                t.defile.vitesse = std::mem::take(&mut t.elan);
            }
            bouge = true;
        } else if !t.appui.as_ref().is_some_and(|a| a.glisse) {
            let but = t.defile.but.clamp(0.0, max);
            if but != t.defile.but {
                t.defile.va(but, UI);
            }
            bouge |= t.defile.avance(dt, 0.2);
        }
        for (_, r) in &mut t.leves {
            bouge |= r.avance(dt, 0.01);
        }
        t.leves.retain(|(_, r)| r.v != 0.0 || r.but != 0.0);
        bouge
    }

    pub fn tiroir_prepare(&mut self, p: &Pinceau, r: &mut GlesRenderer) {
        let (k, corps, t) = (self.rapides.couleurs(), corps(self.ecran), &mut self.tiroir);
        if !t.ouvert() {
            return;
        }
        if t.champ.is_none() {
            // Trop long : on voit la fin de ce qu'on tape.
            let mut mots = t.mots.as_str();
            while largeur(&p.options, mots, corps, 400) > 256.0 {
                mots = &mots[mots.chars().next().map_or(0, char::len_utf8)..];
            }
            // Le dessin s'arrête à la dernière lettre : une espace à la fin ne se verrait pas.
            let espaces = (t.mots.len() - t.mots.trim_end().len()) as f64 * corps as f64 * 0.25;
            let trait_x = 49.0 + if mots.is_empty() { 0.0 } else { largeur(&p.options, mots, corps, 400) + espaces + 1.0 };
            let (dit, encre) = if mots.is_empty() { ("Rechercher", k.encre2) } else { (mots, k.encre) };
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="328" height="38">{}<text x="50" y="{}" font-size="{corps}" fill="{}">{}</text><rect x="{trait_x}" y="10" width="1.500" height="18" fill="{}"/></svg>"#,
                trait_(LOUPE, 14.0, 10.0, 18.0, &hex(k.encre2), 1.0),
                19.0 + corps as f64 * 0.35,
                hex(encre),
                xml(dit),
                hex(BLEU)
            );
            t.champ = p.svg(r, svg.as_bytes(), (328, 38));
        }
        if t.rien.is_none() {
            let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="300" height="24"><text x="150" y="17" text-anchor="middle" font-size="{corps}" fill="{}">Aucune appli à ce nom.</text></svg>"#, hex(k.encre2));
            t.rien = p.svg(r, svg.as_bytes(), (300, 24));
        }
    }

    /// Sous le dock, au-dessus des fenêtres.
    pub fn tiroir_morceaux(&self, p: &Pinceau, m: &mut Vec<Morceau>) {
        let (t, k) = (&self.tiroir, self.rapides.couleurs());
        let v = t.vue.v;
        if v <= 0.004 {
            return;
        }
        // Il sort de son icône, et il y retourne.
        let (plan, nid) = (self.plan_tiroir(), self.dock.place(APPLIS));
        let (x, y) = (nid.loc.x + nid.size.w / 2.0, nid.loc.y + nid.size.h / 2.0);
        let (e, alpha) = ((0.12 + 0.88 * v).max(0.02), (2.4 * v).clamp(0.0, 1.0));
        let pose = |q: Cadre| cadre(x + (q.loc.x - x) * e, y + (q.loc.y - y) * e, q.size.w * e, q.size.h * e);

        let champ = plan.champ();
        let dedans = cadre(champ.loc.x + 2.0, champ.loc.y + 2.0, 328.0, 38.0);
        if let Some(d) = &t.champ {
            m.push(p.image(d, pose(dedans).loc, pose(dedans).size, alpha));
        }
        m.push(p.tuile(pose(dedans), &Tuile::unie(c(k.creux), (19.0 * e) as f32), alpha));
        m.push(p.tuile(pose(champ), &Tuile::unie(c(BLEU), (21.0 * e) as f32), alpha));

        let (n, vue, fenetre) = (t.montrees.len(), pose(plan.vue), plan.vue);
        let max = plan.max(n);
        if max > 0.0 {
            // Un petit repère à droite : il y a une suite.
            let h = fenetre.size.h * fenetre.size.h / (fenetre.size.h + max);
            let y = fenetre.loc.y + (fenetre.size.h - h) * (t.defile.v / max).clamp(0.0, 1.0);
            m.push(p.tuile(pose(cadre(plan.z.loc.x + plan.z.size.w - 14.0, y, 4.0, h)), &Tuile::unie(c(k.encre2), (2.0 * e) as f32), 0.35 * alpha));
        }
        for (i, &a) in t.montrees.iter().enumerate() {
            let case = plan.case(i, t.defile.v);
            if case.loc.y > fenetre.loc.y + fenetre.size.h || case.loc.y + case.size.h < fenetre.loc.y {
                continue;
            }
            let q = if i < EN_VUE { 1.0 - (1.0 - ((t.age - i as f64 * RETARD) / ARRIVEE).clamp(0.0, 1.0)).powi(5) } else { 1.0 };
            let (cx, cy, s) = (case.loc.x + case.size.w / 2.0, case.loc.y + case.size.h / 2.0, 0.9 + 0.1 * q);
            let arrive = |r: Cadre| pose(cadre(cx + (r.loc.x - cx) * s, cy + (r.loc.y - cy) * s + 40.0 * (1.0 - q), r.size.w * s, r.size.h * s));
            let mut icone = plan.icone(case);
            if let Some(d) = &self.dock.applis[a].noms[self.rapides.sombre() as usize] {
                let r = arrive(cadre(cx - d.taille.w / 2.0, icone.loc.y + icone.size.h + 7.0 * plan.k, d.taille.w, d.taille.h));
                m.extend(p.image_dans(vue, d, r.loc, r.size, alpha * q));
            }
            icone.loc.y -= 3.0 * t.leves.iter().find(|l| l.0 == a).map_or(0.0, |l| l.1.v);
            m.extend(self.dock.icone(p, a, arrive(icone), Some(vue), alpha * q));
            if t.choix == Some(i) {
                let (y, bas) = (case.loc.y.max(fenetre.loc.y), (case.loc.y + case.size.h).min(fenetre.loc.y + fenetre.size.h));
                m.push(p.tuile(pose(cadre(case.loc.x, y, case.size.w, bas - y)), &Tuile::unie(c(k.creux), (20.0 * e) as f32), alpha));
            }
        }
        if let Some(d) = t.rien.as_ref().filter(|_| n == 0) {
            let r = pose(cadre(plan.z.loc.x + (plan.z.size.w - 300.0) / 2.0, fenetre.loc.y + 120.0, 300.0, 24.0));
            m.push(p.image(d, r.loc, r.size, alpha));
        }
        let blanc = c(k.blanc);
        m.push(p.tuile(pose(plan.z), &Tuile { haut: blanc, bas: blanc, rayon: (34.0 * e) as f32, marge: 60.0, ombre: 0.3, lisere: 0.0 }, alpha));
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::applis::{Fiche, Liste};

    #[test]
    fn les_memes_places_que_le_panneau_actuel() {
        let p = Plan::new((1920, 1080).into(), 986.0);
        assert_eq!((p.z.loc.x, p.z.loc.y, p.z.size.h), (545.0, 498.0, 470.0));
        assert_eq!(p.icone(p.case(7, 0.0)).loc.y, 702.0);
        assert_eq!((p.max(18), p.max(19)), (0.0, 92.0));
        assert_eq!(p.sous((765.0, 735.0).into(), 0.0, 9), Some(7));
        assert_eq!(p.sous((765.0, 735.0).into(), 0.0, 7), None);
        // Le petit écran de 12 pouces : tout tient au-dessus du dock.
        let p = Plan::new((1536, 960).into(), 879.0);
        assert!(p.z.loc.y > 34.0 && p.z.loc.y + p.z.size.h < 879.0);
    }

    #[test]
    fn on_cherche_par_le_nom_d_abord() {
        let fiches = [("a", "Notes", "notes ecrire"), ("b", "Écran", "ecran image"), ("c", "Bloc-notes", "bloc-notes"), ("d", "Photos", "photos ecran")].map(|(id, nom, texte)| Fiche { id: id.into(), nom: nom.into(), texte: texte.into(), montree: true, ..Default::default() });
        let mut d = Dock::new();
        d.recoit(Nouvelles { liste: Some(Liste { fiches: fiches.into(), favoris: vec![], theme: "Teraoctet".into(), aspect: Default::default() }), images: vec![] });
        let noms = |q: &str| trouvees(&d, q).into_iter().map(|k| d.applis[k].fiche.nom.as_str()).collect::<Vec<_>>();
        assert_eq!(noms(" no"), ["Notes", "Bloc-notes"]);
        assert_eq!(noms("ÉCR"), ["Écran", "Notes", "Photos"]);
        assert_eq!(noms("").len(), 4);
        assert!(noms("zzz").is_empty());
    }

    #[test]
    fn les_fleches_restent_dans_la_liste() {
        assert_eq!(fleche(None, keysyms::KEY_Down, 8), Some(0));
        assert_eq!(fleche(Some(5), keysyms::KEY_Down, 8), Some(7));
        assert_eq!(fleche(Some(3), keysyms::KEY_Up, 8), None);
        assert_eq!(fleche(Some(7), keysyms::KEY_Right, 8), Some(7));
        assert_eq!(fleche(Some(2), keysyms::KEY_Tab, 0), None);
    }
}
