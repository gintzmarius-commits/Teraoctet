//! Ce que l'Horloge retient : les alarmes, le minuteur, le chronometre. Rien n'est compte en route : tout se deduit de l'heure.
//! Fermee, en pause ou apres une veille, elle retombe donc toujours juste.
use commun::{reveils::{Quand, Reveil}, temps};

#[derive(Clone, Debug, PartialEq)]
pub struct Alarme {
    pub id: u32,
    pub heure: u32,
    pub minute: u32,
    /// Un bit par jour, lundi en premier. 0 : une seule fois.
    pub jours: u8,
    pub active: bool,
    /// Le jour choisi d'une alarme qui ne sonne qu'une fois.
    pub le: i64,
    pub titre: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Minuteur {
    #[default]
    Arret,
    Tourne { fin: f64, duree: f64 },
    Pause { reste: f64, duree: f64 },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chrono {
    pub cumul: f64,
    pub depart: Option<f64>,
    /// Le temps total a chaque tour.
    pub tours: Vec<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Etat {
    pub alarmes: Vec<Alarme>,
    pub minuteur: Minuteur,
    pub chrono: Chrono,
}

impl Alarme {
    pub fn arme(&mut self, maintenant: i64) {
        self.active = true;
        self.le = temps::prochain(maintenant, self.heure, self.minute, self.jours);
    }

    pub fn prochaine(&self, maintenant: i64) -> Option<i64> {
        match (self.active, self.jours) {
            (false, _) => None,
            (_, 0) => (self.le > maintenant).then_some(self.le),
            (_, j) => Some(temps::prochain(maintenant, self.heure, self.minute, j)),
        }
    }
}

impl Chrono {
    pub fn total(&self, maintenant: f64) -> f64 {
        self.cumul + self.depart.map_or(0.0, |d| (maintenant - d).max(0.0))
    }
}

impl Etat {
    pub fn trie(&mut self) {
        self.alarmes.sort_by_key(|a| (a.heure, a.minute, a.id));
    }

    /// Une alarme d'une seule fois s'eteint apres avoir sonne. Vrai si quelque chose a change.
    pub fn passe(&mut self, maintenant: i64) -> bool {
        let mut change = false;
        for a in self.alarmes.iter_mut().filter(|a| a.active && a.jours == 0 && a.le <= maintenant) {
            a.active = false;
            change = true;
        }
        change
    }

    /// Ce que le systeme doit faire sonner. Une heure tout juste passee y reste un peu : il est peut-etre en train de la lire.
    pub fn reveils(&self, maintenant: i64, minuteur: &str) -> Vec<Reveil> {
        let mut l: Vec<Reveil> = self
            .alarmes
            .iter()
            .filter(|a| a.active && a.jours != 0 || a.jours == 0 && a.le > maintenant - 60 && (a.active || a.le <= maintenant))
            .map(|a| {
                let quand = if a.jours == 0 { Quand::Le(a.le) } else { Quand::Chaque { heure: a.heure, minute: a.minute, jours: a.jours } };
                Reveil { id: a.id.to_string(), quand, titre: a.titre.clone() }
            })
            .collect();
        if let Minuteur::Tourne { fin, .. } = self.minuteur {
            l.push(Reveil { id: "minuteur".into(), quand: Quand::Le(fin.ceil() as i64), titre: minuteur.into() });
        }
        l
    }

    pub fn ecrit(&self) -> String {
        let mut t = String::new();
        for a in &self.alarmes {
            t += &format!("alarme\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", a.id, a.heure, a.minute, a.jours, a.active as u8, a.le, a.titre.replace(|c: char| c.is_control(), " "));
        }
        match self.minuteur {
            Minuteur::Arret => {}
            Minuteur::Tourne { fin, duree } => t += &format!("minuteur\ttourne\t{fin}\t{duree}\n"),
            Minuteur::Pause { reste, duree } => t += &format!("minuteur\tpause\t{reste}\t{duree}\n"),
        }
        let c = &self.chrono;
        if *c != Chrono::default() {
            let tours: Vec<String> = c.tours.iter().map(f64::to_string).collect();
            t += &format!("chrono\t{}\t{}\t{}\n", c.cumul, c.depart.map_or("-".into(), |d| d.to_string()), tours.join(","));
        }
        t
    }

    pub fn lis(texte: &str) -> Etat {
        let mut e = Etat::default();
        for l in texte.lines() {
            let m: Vec<&str> = l.split('\t').collect();
            let n = |i: usize| m.get(i).and_then(|x| x.parse::<f64>().ok()).filter(|x| x.is_finite());
            match m[0] {
                "alarme" => {
                    if let (Some(id), Some(heure), Some(minute), Some(jours), Some(active), Some(le)) = (n(1), n(2), n(3), n(4), n(5), n(6)) {
                        e.alarmes.push(Alarme { id: id as u32, heure: heure as u32 % 24, minute: minute as u32 % 60, jours: jours as u8 & 127, active: active == 1.0, le: le as i64, titre: m.get(7).unwrap_or(&"").to_string() });
                    }
                }
                "minuteur" => {
                    if let (Some(x), Some(duree)) = (n(2), n(3)) {
                        e.minuteur = if m[1] == "tourne" { Minuteur::Tourne { fin: x, duree } } else { Minuteur::Pause { reste: x, duree } };
                    }
                }
                "chrono" => {
                    if let Some(cumul) = n(1) {
                        e.chrono = Chrono { cumul, depart: n(2), tours: m.get(3).unwrap_or(&"").split(',').filter_map(|x| x.parse().ok()).collect() };
                    }
                }
                _ => {}
            }
        }
        e.trie();
        e
    }
}

/// 65 -> "1:05", 3725 -> "1:02:05".
pub fn duree(s: f64) -> String {
    let s = s.max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// Avec les centiemes, pour le chronometre.
pub fn precis(s: f64, francais: bool) -> String {
    let c = (s.max(0.0) * 100.0) as u64;
    let virgule = if francais { ',' } else { '.' };
    if c >= 360_000 { format!("{}:{:02}:{:02}{virgule}{:02}", c / 360_000, c / 6000 % 60, c / 100 % 60, c % 100) } else { format!("{:02}:{:02}{virgule}{:02}", c / 6000, c / 100 % 60, c % 100) }
}

#[cfg(test)]
mod essais {
    use super::*;

    fn alarme(id: u32, jours: u8, le: i64) -> Alarme {
        Alarme { id, heure: 7, minute: 30, jours, active: true, le, titre: "École".into() }
    }

    #[test]
    fn retient_tout() {
        let e = Etat {
            alarmes: vec![alarme(1, 0, 500), alarme(2, 31, 0)],
            minuteur: Minuteur::Tourne { fin: 1000.25, duree: 300.0 },
            chrono: Chrono { cumul: 12.5, depart: Some(900.75), tours: vec![5.25, 11.0] },
        };
        assert_eq!(Etat::lis(&e.ecrit()), e);
        assert_eq!(Etat::lis("n'importe quoi\nalarme\t1\nchrono\t\t\n"), Etat::default());
    }

    #[test]
    fn une_seule_fois() {
        let mut e = Etat { alarmes: vec![alarme(1, 0, 500), alarme(2, 31, 0)], ..Default::default() };
        assert!(!e.passe(499));
        assert_eq!(e.reveils(499, "").len(), 2);
        assert!(e.passe(500));
        assert_eq!(e.reveils(501, "").len(), 2, "le systeme la lit peut-etre encore");
        assert_eq!(e.reveils(600, "").len(), 1);
        assert_eq!(e.alarmes[0].prochaine(600), None);
    }

    #[test]
    fn eteinte_elle_ne_sonne_pas() {
        let mut e = Etat { alarmes: vec![alarme(1, 0, 500), alarme(2, 31, 0)], ..Default::default() };
        e.alarmes.iter_mut().for_each(|a| a.active = false);
        assert!(e.reveils(400, "").is_empty());
    }

    #[test]
    fn affichage() {
        assert_eq!((duree(65.9), duree(3725.0), duree(-1.0)), ("1:05".into(), "1:02:05".into(), "0:00".into()));
        assert_eq!((precis(61.239, true), precis(3661.5, false)), ("01:01,23".into(), "1:01:01.50".into()));
    }
}
