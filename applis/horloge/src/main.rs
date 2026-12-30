//! L'Horloge de Teraoctet : l'heure, les alarmes, un minuteur, un chronometre.
mod etat;

use commun::{francais, reveils, temps};
use etat::{Alarme as Regle, Chrono, Etat, Minuteur, duree, precis};
use slint::{ComponentHandle, Global, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::{cell::RefCell, rc::Rc, time::Duration};

slint::include_modules!();

const FICHIER: &str = "horloge";

fn t(fr: &'static str, en: &'static str) -> &'static str {
    if francais() { fr } else { en }
}

fn signes(t: &str) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from_iter(t.chars().map(SharedString::from)))
}

fn date(m: &temps::Moment) -> String {
    let (j, mois) = (m.semaine as usize, m.mois as usize);
    if francais() {
        let n = if m.jour == 1 { "1er".into() } else { m.jour.to_string() };
        format!("{} {n} {}", ["Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi", "Dimanche"][j], ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"][mois])
    } else {
        format!("{}, {} {}", ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"][j], ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"][mois], m.jour)
    }
}

fn jours(j: u8) -> String {
    match j {
        0 => t("Une fois", "Once").into(),
        127 => t("Tous les jours", "Every day").into(),
        0b0011111 => t("Du lundi au vendredi", "Weekdays").into(),
        0b1100000 => t("Le week-end", "Weekends").into(),
        _ => {
            let noms = if francais() { ["lun.", "mar.", "mer.", "jeu.", "ven.", "sam.", "dim."] } else { ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"] };
            (0..7).filter(|i| j >> i & 1 == 1).map(|i| noms[i]).collect::<Vec<_>>().join(" ")
        }
    }
}

struct Appli {
    fenetre: slint::Weak<Principale>,
    e: Etat,
    /// Ce qui est a l'ecran : rien n'est redessine pour rien.
    seconde: i64,
    minuteur: String,
    /// Le minuteur est arrive au bout pendant que l'appli etait ouverte.
    fini: bool,
    bat: Timer,
}

type Commune = Rc<RefCell<Appli>>;

impl Appli {
    fn garde(&mut self) {
        let maintenant = temps::maintenant() as i64;
        if let Err(e) = commun::garde(FICHIER, &self.e.ecrit()) {
            eprintln!("reglages : {e}");
        }
        if let Err(e) = reveils::confie(&self.e.reveils(maintenant, t("Minuteur terminé", "Timer finished"))) {
            eprintln!("alarmes : {e}");
        }
    }

    fn liste(&self, h: &Horloge) {
        let l = self.e.alarmes.iter().map(|a| {
            let quand = jours(a.jours);
            Alarme { id: a.id as i32, heure: format!("{:02}:{:02}", a.heure, a.minute).into(), detail: if a.titre.is_empty() { quand } else { format!("{} · {quand}", a.titre) }.into(), active: a.active }
        });
        h.set_alarmes(ModelRc::new(VecModel::from_iter(l)));
    }

    fn prochaine(&self, maintenant: i64) -> String {
        let Some((q, a)) = self.e.alarmes.iter().filter_map(|a| Some((a.prochaine(maintenant)?, a))).min_by_key(|x| x.0) else { return String::new() };
        let (ici, m) = (temps::moment(maintenant), temps::moment(q));
        let heure = format!("{:02}:{:02}", a.heure, a.minute);
        let demain = temps::moment(temps::prochain(maintenant, 12, 0, 1 << ((ici.semaine + 1) % 7)));
        if (m.jour, m.mois) == (ici.jour, ici.mois) {
            format!("{} {heure}", t("Alarme aujourd'hui à", "Alarm today at"))
        } else if (m.jour, m.mois) == (demain.jour, demain.mois) {
            format!("{} {heure}", t("Alarme demain à", "Alarm tomorrow at"))
        } else {
            let jour = date(&m);
            format!("{} {} {heure}", t("Alarme", "Alarm"), if francais() { jour.to_lowercase() } else { jour })
        }
    }

    fn montre_chrono(&self, h: &Horloge) {
        let c = &self.e.chrono;
        h.set_chrono(if c.depart.is_some() { Marche::Tourne } else if c.cumul > 0.0 { Marche::Pause } else { Marche::Arret });
        h.set_temps(signes(&precis(c.total(temps::maintenant()), francais())));
        let mut avant = 0.0;
        let mut l: Vec<Tour> = c.tours.iter().enumerate().map(|(i, x)| {
            let r = Tour { nom: format!("{} {}", t("Tour", "Lap"), i + 1).into(), temps: precis(*x, francais()).into(), ecart: precis(x - avant, francais()).into() };
            avant = *x;
            r
        }).collect();
        l.reverse();
        h.set_tours(ModelRc::new(VecModel::from(l)));
    }

    /// Appele souvent : ne touche que ce qui a change.
    fn bat(&mut self, tout: bool) {
        let Some(f) = self.fenetre.upgrade() else { return };
        let h = Horloge::get(&f);
        let ici = temps::maintenant();
        let s = ici as i64;
        // Deux secondes apres : le systeme est peut-etre en train de lire ce fichier pour la faire sonner.
        if self.e.passe(s - 2) {
            self.garde();
            self.liste(&h);
        }
        if tout || s != self.seconde {
            self.seconde = s;
            let m = temps::moment(s);
            h.set_heure(signes(&format!("{:02}:{:02}", m.heure, m.minute)));
            h.set_date(date(&m).into());
            h.set_prochaine(self.prochaine(s).into());
            h.set_trotteuse(m.seconde as f32 * 6.0);
            h.set_grande(m.minute as f32 * 6.0 + m.seconde as f32 * 0.1);
            h.set_petite((m.heure % 12) as f32 * 30.0 + m.minute as f32 * 0.5);
        }
        if let Minuteur::Tourne { fin, .. } = self.e.minuteur
            && fin <= ici
        {
            // Le systeme sonne au meme instant : il a encore besoin de sa ligne, « garde » attendra.
            (self.e.minuteur, self.fini) = (Minuteur::Arret, true);
            let _ = commun::garde(FICHIER, &self.e.ecrit());
        }
        let (marche, reste, part, fin) = match self.e.minuteur {
            Minuteur::Tourne { fin, duree } => {
                let m = temps::moment(fin.ceil() as i64);
                (Marche::Tourne, (fin - ici).max(0.0), (fin - ici) / duree, format!("{} {:02}:{:02}", t("Fin à", "Ends at"), m.heure, m.minute))
            }
            Minuteur::Pause { reste, duree } => (Marche::Pause, reste, reste / duree, t("En pause", "Paused").into()),
            Minuteur::Arret if self.fini => (Marche::Fini, 0.0, 0.0, t("C'est l'heure", "Time is up").into()),
            Minuteur::Arret => (Marche::Arret, 0.0, 0.0, String::new()),
        };
        let mots = duree(reste.ceil());
        if tout || mots != self.minuteur || marche != h.get_minuteur() {
            h.set_minuteur(marche);
            h.set_part(part as f32);
            h.set_fin(fin.into());
            h.set_reste(signes(&mots));
            self.minuteur = mots;
        }
        if tout {
            self.montre_chrono(&h);
        } else if self.e.chrono.depart.is_some() && h.get_page() == 3 {
            h.set_temps(signes(&precis(self.e.chrono.total(ici), francais())));
        }
    }
}

/// Trente fois par seconde devant un chronometre qui tourne ; sinon, au debut de chaque seconde.
fn cadence(a: &Commune) {
    let suite = {
        let mut x = a.borrow_mut();
        x.bat(false);
        let vite = x.e.chrono.depart.is_some() && x.fenetre.upgrade().is_some_and(|f| Horloge::get(&f).get_page() == 3);
        if vite { 0.033 } else { 1.002 - temps::maintenant().fract() }
    };
    let b = a.clone();
    a.borrow().bat.start(TimerMode::SingleShot, Duration::from_secs_f64(suite), move || cadence(&b));
}

fn main() -> Result<(), slint::PlatformError> {
    if !commun::commence() {
        return Ok(());
    }
    let f = Principale::new()?;
    Langue::get(&f).set_francais(francais());
    let h = Horloge::get(&f);
    h.set_permises(reveils::permis());
    let a: Commune = Rc::new(RefCell::new(Appli { fenetre: f.as_weak(), e: Etat::lis(&commun::relit(FICHIER)), seconde: 0, minuteur: String::new(), fini: false, bat: Timer::default() }));
    {
        let mut x = a.borrow_mut();
        x.e.passe(temps::maintenant() as i64);
        x.liste(&h);
        x.bat(true);
        if x.e.minuteur != Minuteur::Arret {
            h.set_page(2);
        } else if x.e.chrono.depart.is_some() {
            h.set_page(3);
        }
    }

    // Chaque bouton change l'etat, puis tout est range et remontre.
    let agit = |quoi: fn(&mut Appli, &Horloge)| {
        let a = a.clone();
        move || {
            let f = a.borrow().fenetre.upgrade();
            let Some(f) = f else { return };
            let h = Horloge::get(&f);
            {
                let mut x = a.borrow_mut();
                quoi(&mut x, &h);
                x.garde();
                x.liste(&h);
                x.bat(true);
            }
            cadence(&a);
        }
    };

    h.on_regle({
        let a = a.clone();
        move |id| {
            let x = a.borrow();
            let Some(f) = x.fenetre.upgrade() else { return };
            let h = Horloge::get(&f);
            let m = temps::moment(temps::maintenant() as i64);
            let neuve = Regle { id: 0, heure: (m.heure + 1) % 24, minute: 0, jours: 0, active: true, le: 0, titre: String::new() };
            let r = x.e.alarmes.iter().find(|a| a.id as i32 == id).unwrap_or(&neuve);
            h.set_h(r.heure as i32);
            h.set_m(r.minute as i32);
            h.set_jours(ModelRc::new(VecModel::from_iter((0..7).map(|i| r.jours >> i & 1 == 1))));
            h.set_titre(r.titre.as_str().into());
            h.set_reglee(r.id as i32);
        }
    });
    h.on_enregistre(agit(|x, h| {
        let id = h.get_reglee().max(0) as u32;
        let id = if id > 0 { id } else { x.e.alarmes.iter().map(|a| a.id).max().unwrap_or(0) + 1 };
        let jours = h.get_jours().iter().enumerate().fold(0, |j, (i, oui)| j | (oui as u8) << i);
        let mut r = Regle { id, heure: h.get_h() as u32, minute: h.get_m() as u32, jours, active: true, le: 0, titre: h.get_titre().trim().chars().take(60).collect() };
        r.arme(temps::maintenant() as i64);
        x.e.alarmes.retain(|a| a.id != id);
        x.e.alarmes.push(r);
        x.e.trie();
        h.set_reglee(-1);
    }));
    h.on_supprime(agit(|x, h| {
        let id = h.get_reglee();
        x.e.alarmes.retain(|a| a.id as i32 != id);
        h.set_reglee(-1);
    }));
    h.on_bascule({
        let a = a.clone();
        let suite = agit(|_, _| {});
        move |id| {
            if let Some(r) = a.borrow_mut().e.alarmes.iter_mut().find(|r| r.id as i32 == id) {
                if r.active { r.active = false } else { r.arme(temps::maintenant() as i64) }
            }
            suite();
        }
    });

    h.on_lance(agit(|x, h| {
        let s = (h.get_mh() * 3600 + h.get_mm() * 60 + h.get_ms()) as f64;
        if s > 0.0 {
            (x.e.minuteur, x.fini) = (Minuteur::Tourne { fin: temps::maintenant() + s, duree: s }, false);
        }
    }));
    h.on_suspend(agit(|x, _| {
        let ici = temps::maintenant();
        x.e.minuteur = match x.e.minuteur {
            Minuteur::Tourne { fin, duree } => Minuteur::Pause { reste: (fin - ici).max(0.0), duree },
            Minuteur::Pause { reste, duree } => Minuteur::Tourne { fin: ici + reste, duree },
            m => m,
        };
    }));
    h.on_arrete(agit(|x, _| (x.e.minuteur, x.fini) = (Minuteur::Arret, false)));

    h.on_chrono_lance(agit(|x, _| {
        let (ici, c) = (temps::maintenant(), &mut x.e.chrono);
        if c.depart.is_some() {
            (c.cumul, c.depart) = (c.total(ici), None);
        } else {
            c.depart = Some(ici);
        }
    }));
    h.on_chrono_tour(agit(|x, _| {
        let total = x.e.chrono.total(temps::maintenant());
        x.e.chrono.tours.push(total);
    }));
    h.on_chrono_zero(agit(|x, _| x.e.chrono = Chrono::default()));

    cadence(&a);
    f.run()
}
