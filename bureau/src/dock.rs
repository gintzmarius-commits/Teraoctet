//! Le dock : les applis que tu gardes, celles qui sont ouvertes, puis le panneau des applis et la corbeille.
use smithay::{
    backend::renderer::gles::GlesRenderer,
    utils::{Logical, Point, Size},
};

use crate::{
    anim::{Ressort, ACCUEIL, UI},
    applis::{self, avec_ombre, icone, Aspect, Fiche, Image, Nouvelles, Temoin, SPECIALES},
    dessin::{largeur, xml, Dessin, Morceau, Pinceau, Tuile},
    reglages::{cadre, hex, Cadre, Couleurs},
};

// Les mêmes mesures que le dock actuel (dock.js).
const IC: f64 = 54.0;
const ECART: f64 = 11.0;
const HAUT: f64 = 11.0;
const COTE: f64 = 13.0;
const BAS: f64 = 17.0;
const MARGE: f64 = 12.0;
const SEP: f64 = 5.5;
pub const FUITE: f64 = 116.0;
/// La souris soulève l'icône.
const LEVE: f64 = 4.0;
/// Une appli qui n'ouvre rien au bout de ce temps n'ouvrira rien.
const PATIENCE: f64 = 10.0;
const BATTEMENT: f64 = 0.38;

// Les premières de la liste ne sont pas des applis (applis.rs, SPECIALES).
pub const APPLIS: usize = 0;
pub const CORBEILLE: usize = 1;
/// Remplace celle d'une appli qui n'en a pas.
const ORDINAIRE: usize = 2;

pub struct Appli {
    pub fiche: Fiche,
    pub couleurs: ([f32; 4], [f32; 4]),
    image: Option<Dessin>,
    pub noms: [Option<Dessin>; 2],
    /// 1 = une fenêtre ouverte, 0 = aucune.
    pub temoin: Ressort,
    /// L'icône est partie avec sa fenêtre : sa place reste vide.
    pub presente: Ressort,
    pub appui: Ressort,
    /// Sa place depuis le bord gauche du dock, et si elle y est : de 0 à 1.
    x: Ressort,
    en: Ressort,
    survol: Ressort,
    /// Elle s'ouvre : les secondes qu'on lui laisse encore.
    attend: f64,
    /// Elle n'est pas dans le panneau, mais elle a une fenêtre : son icône reste à dessiner.
    a_dessiner: bool,
}

impl Appli {
    fn new(fiche: Fiche) -> Self {
        Self {
            fiche,
            couleurs: ([1.0; 4], [1.0; 4]),
            image: None,
            noms: [None, None],
            temoin: Ressort::new(0.0),
            presente: Ressort::new(1.0),
            appui: Ressort::new(1.0),
            x: Ressort::new(0.0),
            en: Ressort::new(0.0),
            survol: Ressort::new(0.0),
            attend: 0.0,
            a_dessiner: false,
        }
    }
}

/// Ce qui montre qu'une appli est ouverte. Son ombre : le dock est transparent, et derrière lui il peut y avoir une fenêtre blanche.
const TEMOIN: Tuile = Tuile { haut: [1.0; 4], bas: [1.0; 4], rayon: 3.0, marge: 7.0, ombre: 0.38, lisere: 0.0 };

pub const fn c(v: u32) -> [f32; 4] {
    [(v >> 16 & 255) as f32 / 255.0, (v >> 8 & 255) as f32 / 255.0, (v & 255) as f32 / 255.0, 1.0]
}

pub struct Dock {
    /// Toutes les applis connues. Une appli garde son numéro pour toujours : les fenêtres s'en servent.
    pub applis: Vec<Appli>,
    favoris: Vec<usize>,
    /// Celles qu'on voit, de gauche à droite.
    ordre: Vec<usize>,
    /// La liste des applis est arrivée. Avant, il reste caché.
    pub pret: bool,
    theme: String,
    ecran: Size<i32, Logical>,
    /// La taille choisie dans Paramètres, puis celle qu'il a vraiment.
    aspect: Aspect,
    u: f64,
    large: Ressort,
    /// 0 = sorti, FUITE = caché sous l'écran.
    pub y: Ressort,
    /// La barre sous l'appli qu'on utilise : sa place depuis le bord gauche du dock, et si on la voit.
    pub barre: (Ressort, Ressort),
    /// Secondes pendant lesquelles il attend encore, après avoir reçu une fenêtre.
    pub reste: f64,
    pub appuyee: Option<usize>,
    /// D'où part la souris qui la tient, l'écart entre elle et l'icône, et si on la déplace déjà.
    tenue: Option<(f64, f64, bool)>,
    /// La souris l'a rappelé depuis le bas de l'écran.
    pub rappele: bool,
    /// L'icône sous la souris, et son nom au-dessus.
    survolee: Option<usize>,
    bulle: (usize, Ressort, Option<Dessin>),
    a_monter: Vec<(String, Image)>,
}

impl Dock {
    pub fn new() -> Self {
        Self {
            applis: SPECIALES.iter().map(|s| Appli::new(Fiche { id: s.0.into(), nom: s.1.into(), ..Default::default() })).collect(),
            favoris: Vec::new(),
            ordre: Vec::new(),
            pret: false,
            theme: "Teraoctet".into(),
            ecran: (0, 0).into(),
            aspect: Aspect::default(),
            u: 0.0,
            large: Ressort::new(0.0),
            y: Ressort::new(FUITE),
            barre: (Ressort::new(0.0), Ressort::new(0.0)),
            reste: 0.0,
            appuyee: None,
            tenue: None,
            rappele: false,
            survolee: None,
            bulle: (0, Ressort::new(0.0), None),
            a_monter: Vec::new(),
        }
    }

    // --- Les applis ---

    pub fn recoit(&mut self, n: Nouvelles) {
        self.a_monter.extend(n.images);
        let Some(l) = n.liste else { return };
        for a in &mut self.applis {
            a.fiche.montree = false;
        }
        for f in l.fiches {
            match self.applis.iter().position(|a| a.fiche.id == f.id) {
                Some(k) => self.applis[k].fiche = f,
                None => self.applis.push(Appli::new(f)),
            }
        }
        self.favoris = l.favoris.iter().filter_map(|id| self.applis.iter().position(|a| &a.fiche.id == id)).collect();
        (self.theme, self.aspect, self.pret) = (l.theme, l.aspect, true);
    }

    /// L'appli qui se présente sous ce nom.
    pub fn trouve(&self, id: &str) -> Option<usize> {
        let cherche = |nom: fn(&Fiche) -> &str| self.applis.iter().position(|a| !id.is_empty() && nom(&a.fiche).eq_ignore_ascii_case(id));
        cherche(|f| &f.id).or_else(|| cherche(|f| &f.classe))
    }

    /// Celle d'une fenêtre. Inconnue, elle reçoit une icône ordinaire : réduite, il faut pouvoir la retrouver.
    pub fn pour(&mut self, id: &str) -> usize {
        let id = if id.is_empty() { "Appli" } else { id };
        let k = self.trouve(id).unwrap_or_else(|| {
            self.applis.push(Appli::new(Fiche { id: id.into(), nom: id.into(), ..Default::default() }));
            self.applis.len() - 1
        });
        let a = &mut self.applis[k];
        a.a_dessiner = !a.fiche.montree && a.image.is_none() && !a.fiche.icone.is_empty();
        a.attend = 0.0;
        a.appui.va(1.0, UI);
        k
    }

    /// Super+1 à 9 : les applis du dock, de gauche à droite.
    pub fn rang(&self, n: usize) -> Option<usize> {
        self.ordre[..self.ordre.len().saturating_sub(2)].get(n).copied()
    }

    /// Elle reste dans le dock, même fermée.
    pub fn gardee(&self, k: usize) -> bool {
        self.favoris.contains(&k)
    }

    pub fn garde(&mut self, k: usize, oui: bool) {
        self.favoris.retain(|f| *f != k);
        if oui {
            self.favoris.push(k);
        }
    }

    /// La souris ou le doigt se pose sur une icône : de là, on peut la déplacer.
    pub fn prend(&mut self, k: usize, x: f64) {
        self.appuyee = Some(k);
        self.applis[k].appui.va(0.86, ACCUEIL);
        self.tenue = (k > ORDINAIRE).then(|| (x, self.applis[k].x.v - x, false));
    }

    /// L'icône qu'on est en train de déplacer.
    pub fn tiree(&self) -> Option<usize> {
        self.appuyee.filter(|_| self.tenue.is_some_and(|t| t.2))
    }

    /// Elle suit la souris, et les autres lui font de la place.
    pub fn tire(&mut self, x: f64) {
        let (Some(k), Some((depart, ecart, tiree))) = (self.appuyee, self.tenue) else { return };
        if !tiree {
            if (x - depart).abs() < 9.0 {
                return;
            }
            self.tenue = Some((depart, ecart, true));
            self.applis[k].appui.va(1.0, UI);
            self.tais();
        }
        let Some(ici) = self.ordre.iter().position(|o| *o == k) else { return };
        let (n, u) = (self.ordre.len(), self.u);
        let (premiere, derniere, bord) = (self.abscisse(0, n), self.abscisse(n - 3, n), COTE * u / 2.0);
        let x = (x + ecart).clamp(premiere - bord, derniere + bord);
        self.applis[k].x = Ressort::new(x);
        let vers = ((x - premiere) / ((IC + ECART) * u)).round().max(0.0) as usize;
        if ici == vers {
            return;
        }
        self.ordre.remove(ici);
        self.ordre.insert(vers, k);
        for (i, o) in self.ordre[..n - 2].iter().copied().enumerate().filter(|(_, o)| *o != k) {
            let x = self.abscisse(i, n);
            self.applis[o].x.va(x, UI);
        }
    }

    /// On la lâche sans l'ouvrir. Dit si les applis qu'on garde ont changé : mise parmi elles, on la garde aussi.
    pub fn lache(&mut self, k: usize) -> bool {
        self.applis[k].appui.va(1.0, UI);
        let tiree = self.tenue.take().is_some_and(|t| t.2);
        let Some(i) = self.ordre.iter().position(|o| *o == k).filter(|_| tiree) else { return false };
        let x = self.abscisse(i, self.ordre.len());
        self.applis[k].x.va(x, UI);
        let (avant, rang) = (self.favoris.clone(), self.ordre[..i].iter().filter(|o| self.favoris.contains(o)).count());
        if self.gardee(k) || rang < self.favoris.len() {
            self.favoris.retain(|f| *f != k);
            self.favoris.insert(rang, k);
        }
        avant != self.favoris
    }

    /// Écrit ce choix là où le bureau actuel le lit aussi.
    pub fn retiens(&self) {
        let id = |k: usize| self.applis[k].fiche.id.clone();
        applis::garde(self.favoris.iter().copied().map(id).collect(), (0..self.applis.len()).map(id).collect());
    }

    /// Elle s'ouvre : son icône vient dans le dock et bat doucement.
    pub fn attend(&mut self, k: usize) {
        self.applis[k].attend = PATIENCE;
    }

    /// La dernière qu'on a lancée, tant qu'elle n'a pas de fenêtre.
    pub fn lancee(&self) -> Option<usize> {
        self.ordre.iter().copied().filter(|&k| self.applis[k].attend > 0.0).max_by(|&a, &b| self.applis[a].attend.total_cmp(&self.applis[b].attend))
    }

    /// Met les nouvelles icônes sur la carte graphique.
    pub fn prepare(&mut self, p: &Pinceau, r: &mut GlesRenderer, k: &Couleurs) {
        for (id, i) in std::mem::take(&mut self.a_monter) {
            if let Some(a) = self.applis.iter_mut().find(|a| a.fiche.id == id) {
                (a.image, a.couleurs) = (p.monte(r, &i.dessin), i.couleurs);
                a.noms = i.noms.map(|n| n.and_then(|n| p.monte(r, &n)));
            }
        }
        for a in self.applis.iter_mut().filter(|a| a.a_dessiner) {
            a.a_dessiner = false;
            if let Some((d, couleurs)) = icone(&self.theme, &a.fiche.icone, p.e, &p.options) {
                (a.image, a.couleurs) = (p.monte(r, &d), couleurs);
            }
        }
        if self.survolee.is_some() && self.bulle.2.is_none() {
            let nom = &self.applis[self.bulle.0].fiche.nom;
            let l = largeur(&p.options, nom, 14, 500).ceil() as u32 + 26;
            let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{l}" height="30"><text x="{}" y="20" text-anchor="middle" font-size="14" font-weight="500" fill="{}">{}</text></svg>"#, l as f64 / 2.0, hex(k.encre), xml(nom));
            self.bulle.2 = p.svg(r, svg.as_bytes(), (l, 30));
        }
    }

    // --- Les places ---

    pub fn mesure(&mut self, ecran: Size<i32, Logical>) {
        (self.ecran, self.u, self.tenue) = (ecran, 0.0, None);
    }

    /// La place de la i-ème icône sur n, depuis le bord gauche du dock.
    fn abscisse(&self, i: usize, n: usize) -> f64 {
        (COTE + i as f64 * (IC + ECART) + if i + 2 >= n { SEP + ECART } else { 0.0 }) * self.u
    }

    /// Qui est dans le dock, et où. Les applis ouvertes restent dans l'ordre où elles sont arrivées.
    pub fn range(&mut self, ouvertes: &[usize]) {
        if !self.pret || self.tiree().is_some() {
            return;
        }
        let autre = |k: &usize| !self.favoris.contains(k) && *k > ORDINAIRE && (ouvertes.contains(k) || self.applis[*k].attend > 0.0);
        let mut ordre = self.favoris.clone();
        ordre.extend(self.ordre.iter().copied().filter(autre));
        let nouvelles: Vec<usize> = (0..self.applis.len()).filter(|k| autre(k) && !ordre.contains(k)).collect();
        ordre.extend(nouvelles.into_iter().chain([APPLIS, CORBEILLE]));

        let n = ordre.len();
        let long = 2.0 * COTE + n as f64 * (IC + ECART) + SEP;
        // Sur un petit écran, il rétrécit plus vite que l'écran ; et il ne dépasse jamais. Même calcul que `range` dans dock.js.
        let voulue = (1.0 - 1.5 * (1.0 - self.ecran.w.min(self.ecran.h) as f64 / 1080.0)).clamp(0.72, 1.0) * self.aspect.taille;
        let u = voulue.min((self.ecran.w as f64 - 2.0 * MARGE) / long);
        let neuf = u != self.u;
        if !neuf && ordre == self.ordre {
            return;
        }
        let premier = self.ordre.is_empty();
        self.u = u;
        self.large.va(long * u, UI);
        if neuf {
            self.large = Ressort::new(long * u);
        }
        for a in self.applis.iter_mut().filter(|a| a.en.but == 1.0) {
            a.en.va(0.0, ACCUEIL);
        }
        for (i, &k) in ordre.iter().enumerate() {
            let x = self.abscisse(i, n);
            let a = &mut self.applis[k];
            if neuf || a.en.v < 0.01 {
                a.x = Ressort::new(x);
            }
            a.x.va(x, UI);
            a.en.va(1.0, UI);
            if premier {
                a.en = Ressort::new(1.0);
            }
        }
        self.ordre = ordre;
    }

    /// Le côté d'une icône.
    pub fn ic(&self) -> f64 {
        IC * self.u
    }

    /// Le haut du dock quand il est sorti.
    pub fn haut(&self) -> f64 {
        self.ecran.h as f64 - MARGE - (HAUT + IC + BAS) * self.u
    }

    fn icone_en(&self, large: f64, x: f64, y: f64) -> Cadre {
        cadre((self.ecran.w as f64 - large) / 2.0 + x, self.haut() + HAUT * self.u + y, self.ic(), self.ic())
    }

    /// La place de l'icône quand le dock est sorti : c'est là que vont les fenêtres, même s'il est encore en route.
    pub fn place(&self, k: usize) -> Cadre {
        self.icone_en(self.large.but, self.applis[k].x.but, -LEVE * self.applis[k].survol.but)
    }

    /// Une fenêtre vient de se poser ici : l'icône prend sa suite au même endroit, sans saut.
    pub fn repose(&mut self, k: usize, y: f64) {
        let sol = self.haut() + HAUT * self.u;
        let a = &mut self.applis[k];
        a.presente = Ressort::new(1.0);
        a.survol.v = (sol - y) / LEVE;
    }

    /// Ce qu'il y a sous la souris ou le doigt : rien, le dock, ou une de ses icônes.
    pub fn sous(&self, p: Point<f64, Logical>) -> Option<Option<usize>> {
        let z = cadre((self.ecran.w as f64 - self.large.but) / 2.0, self.haut() + self.y.v, self.large.but, self.ecran.h as f64);
        let bord = ECART / 2.0 * self.u;
        (self.pret && z.contains(p)).then(|| self.ordre.iter().copied().find(|&k| (self.place(k).loc.x - bord..self.place(k).loc.x + self.ic() + bord).contains(&p.x)))
    }

    /// La souris passe sur une icône : elle se soulève et dit son nom.
    pub fn survole(&mut self, k: Option<usize>) -> bool {
        if k == self.survolee {
            return false;
        }
        for (j, a) in self.applis.iter_mut().enumerate() {
            a.survol.va((Some(j) == k) as u8 as f64, UI);
        }
        self.survolee = k;
        self.bulle.1.va(k.is_some() as u8 as f64, ACCUEIL);
        if let Some(k) = k {
            (self.bulle.0, self.bulle.2) = (k, None);
        }
        true
    }

    /// On a cliqué : son nom ne sert plus.
    pub fn tais(&mut self) {
        self.bulle.1.va(0.0, ACCUEIL);
    }

    // --- À chaque image ---

    /// `active` : l'appli qu'on utilise. `ouverte` et `en_vol` : si elle a une fenêtre, et si cette fenêtre a pris la place de l'icône.
    pub fn avance(&mut self, dt: f64, active: Option<usize>, ouverte: impl Fn(usize) -> bool, en_vol: impl Fn(usize) -> bool) -> bool {
        if let Some(k) = active {
            let x = self.applis[k].x.but + self.ic() / 2.0;
            if self.barre.1.but == 0.0 {
                self.barre.0 = Ressort::new(x);
            }
            self.barre.0.va(x, UI);
        }
        self.barre.1.va((active.is_some() && self.aspect.temoin != Temoin::Point) as u8 as f64, UI);
        let temoin = self.aspect.temoin;
        let mut bouge = self.barre.0.avance(dt, 0.3) | self.barre.1.avance(dt, 0.004) | self.large.avance(dt, 0.3) | self.bulle.1.avance(dt, 0.004);
        for (k, a) in self.applis.iter_mut().enumerate().filter(|(_, a)| a.en.v != 0.0 || a.en.but != 0.0) {
            let (ouverte, en_vol) = (ouverte(k), en_vol(k));
            // Au départ, l'icône qui vole recouvre celle du dock : elle s'efface d'un coup.
            if en_vol && a.presente.but == 1.0 {
                a.presente = Ressort::new(0.0);
            }
            if a.attend > 0.0 {
                a.attend = if ouverte { 0.0 } else { (a.attend - dt).max(0.0) };
                let creux = a.attend > 0.0 && ((PATIENCE - a.attend) / BATTEMENT) as u32 % 2 == 1;
                let but = if creux { 0.86 } else { 1.0 };
                if a.appui.but != but {
                    a.appui.va(but, (0.5, 1.0));
                }
                bouge = true;
            }
            let point = match temoin {
                _ if !ouverte && a.attend == 0.0 => 0.0,
                Temoin::Barre => (active != Some(k)) as u8 as f64,
                Temoin::Point => if active == Some(k) { 1.4 } else { 0.8 },
                Temoin::Socle => 1.0,
            };
            for (r, but) in [(&mut a.temoin, point), (&mut a.presente, !en_vol as u8 as f64)] {
                if r.but != but {
                    r.va(but, UI);
                }
                bouge |= r.avance(dt, 0.004);
            }
            bouge |= a.appui.avance(dt, 0.002) | a.x.avance(dt, 0.3) | a.en.avance(dt, 0.004) | a.survol.avance(dt, 0.02);
        }
        bouge
    }

    /// L'icône d'une appli dans ce cadre. `vue` : ce qui en dépasse ne se voit pas.
    pub fn icone(&self, p: &Pinceau, k: usize, z: Cadre, vue: Option<Cadre>, alpha: f64) -> Option<Morceau> {
        let (i, z) = (self.applis[k].image.as_ref().or(self.applis[ORDINAIRE].image.as_ref())?, avec_ombre(z));
        match vue {
            Some(v) => p.image_dans(v, i, z.loc, z.size, alpha),
            None => Some(p.image(i, z.loc, z.size, alpha)),
        }
    }

    pub fn morceaux(&self, p: &Pinceau, blanc: [f32; 4], m: &mut Vec<Morceau>) {
        if !self.pret || self.y.v >= FUITE - 1.0 {
            return;
        }
        let (u, ic, l) = (self.u, self.ic(), self.large.v);
        let z = cadre((self.ecran.w as f64 - l) / 2.0, self.haut() + self.y.v, l, (HAUT + IC + BAS) * u);
        let vue = self.bulle.1.v.clamp(0.0, 1.0);
        if let Some(d) = self.bulle.2.as_ref().filter(|_| vue > 0.01) {
            let i = self.icone_en(l, self.applis[self.bulle.0].x.v, self.y.v);
            let x = (i.loc.x + (ic - d.taille.w) / 2.0).clamp(6.0, (self.ecran.w as f64 - d.taille.w - 6.0).max(6.0));
            let b = cadre(x, i.loc.y - 54.0, d.taille.w, d.taille.h);
            m.push(p.image(d, b.loc, b.size, vue));
            m.push(p.tuile(b, &Tuile { haut: blanc, bas: blanc, rayon: 15.0, marge: 24.0, ombre: 0.2, lisere: 0.0 }, vue));
        }
        let (x, vue) = (&self.barre.0, self.barre.1.v.clamp(0.0, 1.0));
        if vue > 0.01 && self.aspect.temoin == Temoin::Barre {
            let l = (20.0 + (x.vitesse.abs() * 0.035).min(34.0)) * vue * u;
            m.push(p.tuile(cadre(z.loc.x + x.v - l / 2.0, z.loc.y + 70.0 * u, l, 6.0 * u), &TEMOIN, vue));
        }
        // Celle qu'on déplace passe devant les autres.
        let tiree = self.tiree();
        for (k, a) in tiree.into_iter().chain((0..self.applis.len()).filter(|k| Some(*k) != tiree)).map(|k| (k, &self.applis[k])).filter(|(_, a)| a.en.v > 0.01) {
            let i = self.icone_en(l, a.x.v, self.y.v);
            if a.temoin.v > 0.01 {
                let d = 6.0 * u * a.temoin.v.min(1.4) * a.en.v.min(1.0);
                m.push(p.tuile(cadre(i.loc.x + (ic - d) / 2.0, i.loc.y + ic + 8.0 * u - d / 2.0, d, d), &TEMOIN, a.temoin.v.min(1.0)));
            }
            if a.presente.v > 0.01 {
                let cote = ic * a.appui.v * a.en.v;
                let d = (ic - cote) / 2.0;
                m.extend(self.icone(p, k, cadre(i.loc.x + d, i.loc.y + d - LEVE * a.survol.v, cote, cote), None, a.presente.v.clamp(0.0, 1.0)));
            }
        }
        if vue > 0.01 && self.aspect.temoin == Temoin::Socle {
            let l = 66.0 * u * vue;
            m.push(p.tuile(cadre(z.loc.x + x.v - l / 2.0, z.loc.y + 5.0 * u, l, 66.0 * u), &Tuile { lisere: 0.36, ..Tuile::unie([1.0, 1.0, 1.0, 0.32], (23.0 * u) as f32) }, vue));
        }
        // Le trait qui sépare les applis du reste.
        let x = z.loc.x + self.applis[APPLIS].x.v - (SEP + ECART - 2.0) * u;
        m.push(p.tuile(cadre(x, z.loc.y + (HAUT + 6.0) * u, (1.5 * u).max(1.0), (IC - 12.0) * u), &Tuile::unie([1.0; 4], 0.0), 0.42));
        let verre = self.aspect.verre;
        m.push(p.tuile(z, &Tuile { haut: [1.0, 1.0, 1.0, verre + 0.09], bas: [1.0, 1.0, 1.0, verre], rayon: 30.0 * u as f32, marge: 38.0, ombre: 0.22, lisere: 0.45 }, 1.0));
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::applis::Liste;

    fn liste(ids: &[&str], favoris: &[&str]) -> Nouvelles {
        let fiches = ids.iter().map(|id| Fiche { id: id.to_string(), nom: id.to_string(), montree: true, ..Default::default() }).collect();
        Nouvelles { liste: Some(Liste { fiches, favoris: favoris.iter().map(|f| f.to_string()).collect(), theme: "Teraoctet".into(), aspect: Aspect::default() }), images: Vec::new() }
    }

    #[test]
    fn il_a_les_memes_places_que_le_dock_actuel() {
        let mut d = Dock::new();
        d.mesure((1920, 1080).into());
        let ids: Vec<String> = (0..9).map(|i| format!("a{i}")).collect();
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        d.recoit(liste(&ids, &ids));
        d.range(&[]);
        assert_eq!(d.sous((1230.0, 1020.0).into()), None, "il est encore caché");
        d.y = Ressort::new(0.0);
        let milieu = |k| d.place(k).loc.x + d.ic() / 2.0;
        assert_eq!((milieu(3), milieu(APPLIS), milieu(CORBEILLE)), (626.75, 1228.25, 1293.25));
        assert_eq!(d.sous((1230.0, 1020.0).into()), Some(Some(APPLIS)));
        assert_eq!(d.sous((300.0, 1020.0).into()), None);
    }

    #[test]
    fn on_deplace_une_icone() {
        let mut d = Dock::new();
        d.mesure((1920, 1080).into());
        d.recoit(liste(&["a", "b", "c", "d"], &["a", "b", "c"]));
        d.range(&[6]);
        assert_eq!(d.ordre, [3, 4, 5, 6, APPLIS, CORBEILLE]);
        d.prend(5, 800.0);
        d.tire(805.0);
        assert!(d.tiree().is_none() && !d.lache(5), "un clic qui tremble reste un clic");
        d.prend(5, 800.0);
        d.tire(740.0);
        assert_eq!((d.tiree(), &d.ordre[..4]), (Some(5), &[3, 5, 4, 6][..]));
        d.range(&[]);
        assert_eq!(d.ordre.len(), 6, "rien ne bouge tant qu'on la tient");
        d.appuyee = None;
        assert!(d.lache(5));
        assert_eq!((&d.favoris[..], d.applis[5].x.but), (&[3, 5, 4][..], d.abscisse(1, 6)));
        // Une appli ouverte posée tout à gauche : on la garde.
        d.prend(6, 800.0);
        d.tire(-900.0);
        assert!(d.lache(6) && d.favoris == [6, 3, 5, 4]);
        // Le panneau des applis et la corbeille ne bougent pas.
        d.prend(APPLIS, 800.0);
        d.tire(500.0);
        assert!(d.tiree().is_none());
    }

    #[test]
    fn une_appli_ouverte_y_vient_puis_s_en_va() {
        let mut d = Dock::new();
        d.mesure((1536, 960).into());
        d.recoit(liste(&["b", "a"], &["a"]));
        d.range(&[]);
        let k = d.pour("B");
        assert_eq!(d.applis[k].fiche.id, "b");
        let inconnue = d.pour("jamais vue");
        d.range(&[inconnue, k]);
        d.range(&[k, inconnue]);
        assert_eq!(d.ordre, [4, 3, inconnue, APPLIS, CORBEILLE]);
        d.range(&[inconnue]);
        assert_eq!(d.ordre, [4, inconnue, APPLIS, CORBEILLE]);
        // Désinstallée : les fenêtres ouvertes gardent leur numéro.
        d.recoit(liste(&["a"], &["a"]));
        assert!(!d.applis[k].fiche.montree && d.applis[4].fiche.id == "a");
    }
}
