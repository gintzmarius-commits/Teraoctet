//! Une clé USB qu'on branche est prête tout de suite, et la bannière propose de l'ouvrir ou de la retirer.
use std::process::Command;

use smithay::reexports::calloop::channel::{self, Event as Recu};

use crate::{
    bus::{Annonce, Demande},
    etat::Bureau,
};

pub const DISQUE: u32 = u32::MAX - 3;
/// Le dessin de sa place dans le thème : notre dossier.
const DESSIN: &str = "org.gnome.Nautilus";

impl Bureau {
    /// `ou` : son dossier. Le nom de la clé vient d'elle, il peut contenir n'importe quoi : il ne passe jamais dans une commande écrite.
    pub fn disque_dit(&mut self, ou: &str, corps: &str, boutons: &[(&str, &str)]) {
        self.notifie(Demande::Montre(Annonce {
            id: DISQUE,
            titre: ou.rsplit('/').next().unwrap_or(ou).into(),
            corps: corps.into(),
            icone: DESSIN.into(),
            actions: boutons.iter().map(|(cle, dit)| (format!("{cle}{ou}"), dit.to_string())).collect(),
            passagere: boutons.is_empty(),
            ..Default::default()
        }));
    }

    pub fn disque_repond(&mut self, cle: &str) {
        let Some(a) = self.rapides.notifs.liste.iter().find(|a| a.id == DISQUE) else { return };
        // La bannière elle-même ouvre la clé.
        let cle = if cle == "default" { a.actions.first().map_or(String::new(), |a| a.0.clone()) } else { cle.to_string() };
        self.rapides.notifs.retire(DISQUE, 2);
        self.rapides.oublie_panneau();
        self.sale = true;
        let Some(i) = cle.find('/') else { return };
        let (quoi, ou) = (cle[..i].to_string(), cle[i..].to_string());
        if quoi == "ouvre" {
            return self.lance_avec("nautilus \"$1\"", &ou);
        }
        let (dis, entend) = channel::channel();
        let dossier = ou.clone();
        let entendu = self.boucle.insert_source(entend, move |recu, _, bureau: &mut Bureau| match recu {
            Recu::Msg(true) => bureau.disque_dit(&ou, "Tu peux la retirer.", &[]),
            Recu::Msg(false) => bureau.disque_dit(&ou, "Une appli s'en sert encore. Ferme-la, puis réessaie.", &[("retire", "Réessayer")]),
            Recu::Closed => {}
        });
        if let Err(e) = entendu {
            eprintln!("disques : {e}");
        }
        // Écrire ce qui reste peut prendre du temps.
        std::thread::spawn(move || dis.send(Command::new("sh").args(["-c", "gio mount -e \"$1\" || gio mount -u \"$1\"", "sh", &dossier]).status().is_ok_and(|s| s.success())));
    }
}
