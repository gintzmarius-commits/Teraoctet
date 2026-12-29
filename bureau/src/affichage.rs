//! Ce qu'on choisit pour ses écrans dans Paramètres : la taille de l'interface, la résolution, les images par seconde, qui est à côté de
//! qui. Le fichier est celui de GNOME (~/.config/monitors.xml) : un choix fait sur un bureau vaut pour l'autre.
use std::{fs, path::PathBuf};

use smithay::utils::Transform;

use crate::{dessin::xml, ecrans::cran};

/// Largeur, hauteur, images par seconde.
pub type Mode = (i32, i32, f64);

/// Un écran branché.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dalle {
    /// Sa prise, avec les noms de GNOME : « eDP-1 », « HDMI-1 »…
    pub nom: String,
    pub marque: String,
    pub modele: String,
    pub numero: String,
    pub interne: bool,
    pub modes: Vec<Mode>,
    pub prefere: usize,
    pub mm: (u32, u32),
}

/// Une image du bureau, et les écrans qui la montrent : deux, quand l'un recopie l'autre.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub dalles: Vec<(String, Mode)>,
    pub coin: (i32, i32),
    pub echelle: f64,
    /// Le numéro de Wayland : 1, 2, 3 pour un, deux, trois quarts de tour.
    pub sens: u32,
    /// Il a la barre et le dock.
    pub premier: bool,
}

/// Le tour que ce numéro veut dire.
pub fn tour(sens: u32) -> Transform {
    [Transform::Normal, Transform::_90, Transform::_180, Transform::_270][sens as usize % 4]
}

pub fn numero_de_mode((l, h, hz): Mode) -> String {
    format!("{l}x{h}@{hz:.3}")
}

/// L'agrandissement le plus proche de `e` qui tombe sur une taille entière : GNOME n'en veut pas d'autre.
fn entiere((l, h): (i32, i32), e: f64) -> Option<f64> {
    let n = (l as f64 / e) as i32;
    (n - 60..=n + 60).filter(|n| *n > 0 && h as i64 * *n as i64 % l as i64 == 0).map(|n| l as f64 / n as f64).min_by(|a, b| (a - e).abs().total_cmp(&(b - e).abs()))
}

/// Les agrandissements proposés pour cette image : de 100 à 300 %, tant que l'interface y tient.
pub fn echelles((l, h, _): Mode) -> Vec<f64> {
    (4..13).filter_map(|n| entiere((l, h), n as f64 / 4.0)).filter(|e| *e >= 1.0 && l as f64 * h as f64 / (e * e) >= 800.0 * 480.0).collect()
}

pub fn mode_de(mots: &str) -> Option<Mode> {
    let (taille, hz) = mots.split_once('@')?;
    let (l, h) = taille.split_once('x')?;
    Some((l.parse().ok()?, h.parse().ok()?, hz.parse().ok()?))
}

impl Dalle {
    /// Le mode de ce nom, ou le même à un dixième d'image près.
    fn mode(&self, (l, h, hz): Mode) -> Option<Mode> {
        self.modes.iter().copied().filter(|m| (m.0, m.1) == (l, h) && (m.2 - hz).abs() < 0.1).min_by(|a, b| (a.2 - hz).abs().total_cmp(&(b.2 - hz).abs()))
    }

    pub fn pouces(&self) -> f64 {
        (self.mm.0 as f64).hypot(self.mm.1 as f64) / 25.4
    }

    /// Sans rien demander : ce que teraoctet-ecran a calculé au démarrage, s'il n'y avait que lui, sinon le même calcul.
    pub fn echelle(&self, (l, h, _): Mode, seule: bool) -> f64 {
        let demarrage = || fs::read_to_string("/run/teraoctet/agrandissement").ok()?.trim().parse().ok().filter(|e| (1.0..=4.0).contains(e));
        let calcul = || {
            let e = cran((l as f64, h as f64), (self.mm.0 as f64, self.mm.1 as f64));
            entiere((l, h), e).unwrap_or(e)
        };
        demarrage().filter(|_| seule).unwrap_or_else(calcul)
    }

    /// Le nom qu'on lit dans Paramètres.
    pub fn titre(&self) -> String {
        let pouces = match self.pouces() {
            p if p < 5.0 => String::new(),
            p => format!(" {p:.0}″"),
        };
        let nom = if self.interne {
            "Écran du PC"
        } else if self.modele.starts_with("0x") || self.modele == "unknown" {
            "Écran"
        } else {
            &self.modele
        };
        format!("{nom}{pouces}")
    }

    fn carte(&self) -> String {
        let l = |nom, mots| format!("          <{nom}>{}</{nom}>\n", xml(mots));
        format!("        <monitorspec>\n{}{}{}{}        </monitorspec>\n", l("connector", &self.nom), l("vendor", &self.marque), l("product", &self.modele), l("serial", &self.numero))
    }
}

impl Place {
    /// Sa taille en points.
    pub fn taille(&self) -> (i32, i32) {
        let (l, h, _) = self.dalles[0].1;
        let (l, h) = if self.sens % 2 == 1 { (h, l) } else { (l, h) };
        ((l as f64 / self.echelle).round() as i32, (h as f64 / self.echelle).round() as i32)
    }
}

/// Marque, modèle et numéro, tels que GNOME les tire de ce que l'écran dit de lui (EDID).
pub fn identite(e: &[u8]) -> (String, String, String) {
    if e.len() < 128 {
        return ("unknown".into(), "unknown".into(), "unknown".into());
    }
    let marque = (e[8] as u16) << 8 | e[9] as u16;
    let mot = |genre: u8| {
        let o = [54, 72, 90, 108].into_iter().rev().find(|&o| e[o..o + 3] == [0, 0, 0] && e[o + 3] == genre)?;
        let fin = e[o + 5..o + 18].iter().position(|c| *c == b'\n' || *c == 0).unwrap_or(13);
        Some(e[o + 5..o + 5 + fin].iter().map(|c| if c.is_ascii_graphic() || *c == b' ' { *c as char } else { '?' }).collect::<String>())
    };
    (
        [10, 5, 0].map(|n| char::from(64 + (marque >> n & 31) as u8)).iter().collect(),
        mot(0xfc).unwrap_or_else(|| format!("0x{:04x}", u16::from_le_bytes([e[10], e[11]]))),
        mot(0xff).unwrap_or_else(|| format!("0x{:08x}", u32::from_le_bytes([e[12], e[13], e[14], e[15]]))),
    )
}

/// Ce choix est-il possible avec ces écrans ? Un seul premier, chacun une fois, aucun par-dessus un autre, et la même image pour une copie.
pub fn valide(places: &[Place], dalles: &[Dalle]) -> bool {
    let noms: Vec<&str> = places.iter().flat_map(|p| p.dalles.iter().map(|d| d.0.as_str())).collect();
    let connus = places.iter().all(|p| !p.dalles.is_empty() && p.dalles.iter().all(|(nom, m)| dalles.iter().any(|d| d.nom == *nom && d.mode(*m).is_some())));
    let uniques = noms.iter().enumerate().all(|(i, n)| !noms[..i].contains(n));
    let pareils = places.iter().all(|p| p.dalles.iter().all(|(_, m)| (m.0, m.1) == (p.dalles[0].1 .0, p.dalles[0].1 .1)));
    let sages = pareils && places.iter().all(|p| (1.0..=4.0).contains(&p.echelle) && p.sens < 4 && p.coin.0.abs() < 40_000 && p.coin.1.abs() < 40_000);
    let dessus = |a: &Place, b: &Place| {
        let ((l, h), (m, n)) = (a.taille(), b.taille());
        a.coin.0 < b.coin.0 + m && b.coin.0 < a.coin.0 + l && a.coin.1 < b.coin.1 + n && b.coin.1 < a.coin.1 + h
    };
    connus && uniques && sages && places.iter().filter(|p| p.premier).count() == 1 && places.iter().enumerate().all(|(i, a)| places[..i].iter().all(|b| !dessus(a, b)))
}

/// Sans choix : chacun à sa meilleure image, à la suite, le premier à gauche. Brancher un écran ne change pas la taille de l'autre.
fn defaut(dalles: &[Dalle], avant: &[Place]) -> Vec<Place> {
    let mut x = 0;
    let place = |(i, d): (usize, &Dalle)| {
        let mode = d.modes[d.prefere];
        let deja = avant.iter().find(|p| p.dalles[0] == (d.nom.clone(), mode)).map(|p| p.echelle);
        let p = Place { dalles: vec![(d.nom.clone(), mode)], coin: (x, 0), echelle: deja.unwrap_or_else(|| d.echelle(mode, dalles.len() == 1)), sens: 0, premier: i == 0 };
        x += p.taille().0;
        p
    };
    dalles.iter().enumerate().map(place).collect()
}

// --- Le fichier ---

fn balises<'a>(texte: &'a str, nom: &str) -> Vec<&'a str> {
    let (debut, fin) = (format!("<{nom}>"), format!("</{nom}>"));
    texte.split(debut.as_str()).skip(1).filter_map(|t| t.split_once(fin.as_str()).map(|(dedans, _)| dedans)).collect()
}

fn balise<'a>(texte: &'a str, nom: &str) -> Option<&'a str> {
    balises(texte, nom).first().map(|t| t.trim())
}

/// Cette configuration parle-t-elle exactement de ces écrans ?
fn la_leur(configuration: &str, dalles: &[Dalle]) -> bool {
    let cartes = balises(configuration, "monitorspec");
    let elle = |carte: &str, d: &Dalle| {
        balise(carte, "connector") == Some(xml(&d.nom).as_str()) && [("vendor", &d.marque), ("product", &d.modele), ("serial", &d.numero)].iter().all(|(n, v)| balise(carte, n) == Some(xml(v).as_str()))
    };
    cartes.len() == dalles.len() && dalles.iter().all(|d| cartes.iter().any(|c| elle(c, d)))
}

const SENS: [&str; 4] = ["normal", "left", "upside_down", "right"];

fn lis(fichier: &str, dalles: &[Dalle]) -> Option<Vec<Place>> {
    let place = |l: &str| -> Option<Place> {
        let ecran = |m: &str| -> Option<(String, Mode)> {
            let d = dalles.iter().find(|d| balise(m, "connector") == Some(xml(&d.nom).as_str()))?;
            let mode = balise(m, "mode")?;
            Some((d.nom.clone(), d.mode((balise(mode, "width")?.parse().ok()?, balise(mode, "height")?.parse().ok()?, balise(mode, "rate")?.parse().ok()?))?))
        };
        Some(Place {
            dalles: balises(l, "monitor").into_iter().map(ecran).collect::<Option<_>>()?,
            coin: (balise(l, "x")?.parse().ok()?, balise(l, "y")?.parse().ok()?),
            echelle: balise(l, "scale").map_or(Some(1.0), |e| e.parse().ok())?,
            sens: SENS.iter().position(|s| Some(*s) == balise(l, "rotation")).unwrap_or(0) as u32,
            premier: balise(l, "primary") == Some("yes"),
        })
    };
    let c = balises(fichier, "configuration").into_iter().find(|c| la_leur(c, dalles))?;
    let places: Vec<Place> = balises(c, "logicalmonitor").into_iter().map(place).collect::<Option<_>>()?;
    valide(&places, dalles).then_some(places)
}

/// Le fichier avec ce choix en plus. Ceux faits pour d'autres écrans y restent.
fn ecris(fichier: &str, dalles: &[Dalle], places: &[Place]) -> String {
    let mut s = String::from("<monitors version=\"2\">\n");
    for c in balises(fichier, "configuration").into_iter().filter(|c| !la_leur(c, dalles)) {
        s += &format!("  <configuration>{c}</configuration>\n");
    }
    s += "  <configuration>\n    <layoutmode>logical</layoutmode>\n";
    for p in places {
        s += &format!("    <logicalmonitor>\n      <x>{}</x>\n      <y>{}</y>\n      <scale>{}</scale>\n", p.coin.0, p.coin.1, p.echelle);
        if p.premier {
            s += "      <primary>yes</primary>\n";
        }
        if p.sens > 0 {
            s += &format!("      <transform>\n        <rotation>{}</rotation>\n        <flipped>no</flipped>\n      </transform>\n", SENS[p.sens as usize]);
        }
        for (nom, (l, h, hz)) in &p.dalles {
            let carte = dalles.iter().find(|d| d.nom == *nom).map(Dalle::carte).unwrap_or_default();
            s += &format!("      <monitor>\n{carte}        <mode>\n          <width>{l}</width>\n          <height>{h}</height>\n          <rate>{hz:.3}</rate>\n        </mode>\n      </monitor>\n");
        }
        s += "    </logicalmonitor>\n";
    }
    for d in dalles.iter().filter(|d| places.iter().all(|p| p.dalles.iter().all(|(nom, _)| *nom != d.nom))) {
        s += &format!("    <disabled>\n{}    </disabled>\n", d.carte());
    }
    s + "  </configuration>\n</monitors>\n"
}

fn chemin() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("HOME")?).join(".config/monitors.xml"))
}

/// Ce qui est branché, ce qu'on montre, et ce qu'on essaie.
#[derive(Default)]
pub struct Affichage {
    pub dalles: Vec<Dalle>,
    /// Ce que les écrans montrent, le premier d'abord.
    pub places: Vec<Place>,
    /// Demandé dans Paramètres, pas encore gardé.
    pub voulues: Option<Vec<Place>>,
    /// Ce qui revient si personne ne dit « Garder ».
    pub avant: Option<Vec<Place>>,
    pub tour: u32,
    /// seul.rs a quelque chose à changer.
    pub revoir: bool,
}

impl Affichage {
    /// Ce qu'il faut montrer sur ces écrans-là : ce qu'on essaie, ce qu'on a gardé, ou ce qui va bien tout seul.
    pub fn choisit(&mut self, dalles: Vec<Dalle>) -> Vec<Place> {
        let noms = |d: &[Dalle]| d.iter().map(|d| d.nom.clone()).collect::<Vec<_>>();
        if noms(&self.dalles) != noms(&dalles) {
            (self.voulues, self.avant) = (None, None);
        }
        self.dalles = dalles;
        let garde = || lis(&fs::read_to_string(chemin()?).ok()?, &self.dalles);
        let mut places = self.voulues.clone().filter(|p| valide(p, &self.dalles)).or_else(garde).unwrap_or_else(|| defaut(&self.dalles, &self.places));
        places.sort_by_key(|p| !p.premier);
        places
    }

    /// Le choix en cours devient le bon.
    pub fn garde(&self) {
        let Some((chemin, places)) = chemin().zip(self.voulues.as_ref()) else { return };
        let neuf = chemin.with_extension("neuf");
        let texte = ecris(&fs::read_to_string(&chemin).unwrap_or_default(), &self.dalles, places);
        let r = fs::create_dir_all(chemin.parent().unwrap()).and_then(|()| fs::write(&neuf, texte)).and_then(|()| fs::rename(&neuf, &chemin));
        if let Err(e) = r {
            eprintln!("monitors.xml : {e}");
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    fn deux() -> Vec<Dalle> {
        let d = |nom: &str, modele: &str, interne, modes: &[Mode], mm| Dalle { nom: nom.into(), marque: "TRO".into(), modele: modele.into(), numero: "0x00000001".into(), interne, modes: modes.to_vec(), prefere: 0, mm };
        vec![d("eDP-1", "Petit & fin", true, &[(1920, 1200, 60.0)], (263, 164)), d("HDMI-A-1", "Grand", false, &[(1920, 1080, 60.0), (1920, 1080, 143.98)], (527, 296))]
    }

    #[test]
    fn sans_choix_ils_se_suivent() {
        let p = defaut(&deux(), &[]);
        assert_eq!((p[0].coin, p[0].echelle, p[0].premier), ((0, 0), 1.25, true));
        assert_eq!((p[1].coin, p[1].echelle, p[1].premier), ((1536, 0), 1.0, false));
        assert!(valide(&p, &deux()));
        let seul = [Place { echelle: 1.5, ..p[0].clone() }];
        assert_eq!(defaut(&deux(), &seul)[1].coin, (1280, 0));
    }

    #[test]
    fn un_choix_impossible_est_refuse() {
        let (d, bon) = (deux(), defaut(&deux(), &[]));
        let avec = |f: &dyn Fn(&mut Vec<Place>)| {
            let mut p = bon.clone();
            f(&mut p);
            valide(&p, &d)
        };
        assert!(!avec(&|p| p.clear()));
        assert!(!avec(&|p| p[1].coin = (1000, 0)), "l'un sur l'autre");
        assert!(!avec(&|p| p[1].premier = true), "deux premiers");
        assert!(!avec(&|p| p[1].dalles[0].0 = "eDP-1".into()), "deux fois le même");
        assert!(!avec(&|p| p[1].dalles[0].1 = (1024, 768, 60.0)), "une image inconnue");
        assert!(!avec(&|p| p[0].echelle = 0.0));
        assert!(!avec(&|p| {
            let copie = p.pop().unwrap().dalles;
            p[0].dalles.extend(copie);
        }), "une copie d'une autre taille");
        assert!(avec(&|p| p[1].coin = (-1920, 0)), "à gauche");
        assert!(avec(&|p| p.truncate(1)), "un seul allumé");
    }

    #[test]
    fn le_fichier_se_relit_et_garde_les_autres_choix() {
        let d = deux();
        let mut p = defaut(&d, &[]);
        p[1].dalles[0].1 .2 = 143.98;
        (p[1].coin, p[1].sens) = ((-1080, 0), 1);
        let ailleurs = ecris("", &d[1..], &[Place { premier: true, coin: (0, 0), sens: 0, ..p[1].clone() }]);
        let f = ecris(&ailleurs, &d, &p);
        assert_eq!(lis(&f, &d), Some(p.clone()));
        assert_eq!(balises(&f, "configuration").len(), 2);
        // Un nouveau choix pour les mêmes écrans remplace l'ancien.
        p[0].echelle = 1.5;
        p[1].sens = 0;
        p[1].coin = (1280, 0);
        let f = ecris(&f, &d, &p);
        assert_eq!((lis(&f, &d), balises(&f, "configuration").len()), (Some(p.clone()), 2));
        // Un écran éteint reste connu.
        let f = ecris(&f, &d, &p[..1]);
        assert_eq!(lis(&f, &d), Some(p[..1].to_vec()));
        assert_eq!(lis(&f, &d[..1]), None);
    }

    #[test]
    fn les_tailles_tombent_juste() {
        assert_eq!(echelles((1920, 1200, 60.0)), [1.0, 1.25, 1.5, 1920.0 / 1096.0, 2.0, 1920.0 / 856.0]);
        let entier = |x: f64| (x - x.round()).abs() < 1e-6;
        assert!(echelles((3840, 2160, 60.0)).iter().all(|e| entier(3840.0 / e) && entier(2160.0 / e)));
        assert_eq!(echelles((1366, 768, 60.0)), [1.0]);
        assert_eq!(mode_de(&numero_de_mode((1920, 1080, 143.981))), Some((1920, 1080, 143.981)));
        assert_eq!(mode_de("1920x1080"), None);
    }

    #[test]
    fn ce_que_dit_un_ecran() {
        let mut e = [0u8; 128];
        (e[8], e[9], e[10], e[11], e[12]) = (0x10, 0xac, 0x34, 0x12, 7); // DEL
        e[72 + 3] = 0xfc;
        e[77..90].copy_from_slice(b"DELL U2720Q\n ");
        assert_eq!(identite(&e), ("DEL".into(), "DELL U2720Q".into(), "0x00000007".into()));
    }
}
