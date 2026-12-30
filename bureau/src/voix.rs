//! Le lecteur d'écran (Orca) lit les applis, mais pas ce que le bureau dessine lui-même : ses menus, ses panneaux, l'écran verrouillé.
//! Quand il est allumé, nous le disons nous-mêmes, avec la même voix que lui. Jamais un mot de passe.
use std::{process::Command, sync::mpsc};

use crate::etat::Bureau;

#[derive(Default)]
pub struct Voix {
    dit: Option<String>,
    fil: Option<mpsc::Sender<String>>,
}

/// Coupe la phrase d'avant, puis dit celle-ci.
fn parle(mots: &str) {
    let langue = std::env::var("LANG").unwrap_or_default();
    let langue = langue.get(..2).filter(|l| l.bytes().all(|b| b.is_ascii_lowercase())).unwrap_or("fr");
    if let Err(e) = Command::new("spd-say").args(["-C", "-l", langue, "--", mots]).status() {
        eprintln!("voix : {e}");
    }
}

fn fil() -> mpsc::Sender<String> {
    let (dis, ecoute) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        while let Ok(mots) = ecoute.recv() {
            // On a changé plusieurs fois entre-temps : la dernière suffit.
            parle(&ecoute.try_iter().last().unwrap_or(mots));
        }
    });
    dis
}

impl Bureau {
    /// Ce que le clavier a choisi chez nous, sinon la notification qui passe. Rien : on est dans une appli.
    fn a_dire(&self) -> Option<String> {
        if self.verrouille() {
            return self.verrou.as_ref()?.dit();
        }
        if self.photo.ouverte() {
            return Some("Capture d'écran".into());
        }
        let annonce = || {
            let n = &self.rapides.notifs;
            let id = n.banniere.as_ref()?.id;
            n.liste.iter().find(|a| a.id == id).map(|a| a.mots())
        };
        let nous = self.repos.dit().or_else(|| self.admin.dit()).or_else(|| self.menus.dit()).or_else(|| self.recents_dit());
        nous.or_else(|| self.rapides.dit(self.ecran)).or_else(|| self.tiroir.dit(&self.dock)).or_else(annonce)
    }

    pub fn voix_avance(&mut self) {
        let mots = if self.rapides.lecteur() { self.a_dire() } else { None };
        if mots == self.voix.dit {
            return;
        }
        if let Some(m) = &mots {
            let _ = self.voix.fil.get_or_insert_with(fil).send(m.clone());
        }
        self.voix.dit = mots;
    }
}
