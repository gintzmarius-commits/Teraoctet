//! Une appli .arc qu'on ne voit plus est mise en pause. « arc pause » vérifie d'abord qu'elle ne fait rien d'utile (arc/src/pause.rs) ;
//! fermer son entrée réveille l'appli aussitôt. Si nous plantons, l'entrée se ferme toute seule.
use std::{
    collections::HashSet,
    process::{Command, Stdio},
};

use smithay::{
    reexports::wayland_server::Resource,
    utils::{Logical, Rectangle},
};

use crate::etat::{Bureau, Etat, Fen};

impl Bureau {
    /// Le numéro du processus d'une fenêtre d'appli .arc. « arc ouvre » lui a donné un groupe à elle.
    pub fn arc(&self, f: &Fen) -> Option<i32> {
        let pid = f.window.toplevel()?.wl_surface().client()?.get_credentials(&self.display_handle).ok()?.pid;
        let groupe = std::fs::read_to_string(format!("/proc/{pid}/cgroup")).ok()?;
        groupe.trim_end().rsplit('/').next().is_some_and(|g| g.starts_with("app-arc-") && g.ends_with(".scope")).then_some(pid)
    }

    pub fn pauses(&mut self) {
        if self.pauses.is_empty() && self.fens.iter().all(|f| f.arc.is_none()) {
            return;
        }
        // Du dessus vers le dessous : derrière une fenêtre agrandie, on ne voit plus rien.
        let mut vues: HashSet<i32> = self.fens.iter().filter(|f| f.etat == Etat::Attend).filter_map(|f| f.arc).chain(self.copie).collect();
        let mut couverts = Vec::new();
        for i in self.par_ordre().into_iter().rev() {
            let (f, z) = (&self.fens[i], self.but(i).to_i32_round());
            if couverts.iter().any(|c: &Rectangle<i32, Logical>| c.contains_rect(z)) {
                continue;
            }
            vues.extend(f.arc);
            if (f.agrandie || f.plein) && f.vol.is_none() {
                couverts.push(z);
            }
        }
        let cachees: HashSet<i32> = self.fens.iter().filter_map(|f| f.arc).filter(|p| !vues.contains(p)).collect();
        let revenues: Vec<i32> = self.pauses.keys().copied().filter(|p| !cachees.contains(p)).collect();
        for mut arc in revenues.iter().filter_map(|p| self.pauses.remove(p)) {
            drop(arc.stdin.take());
            std::thread::spawn(move || arc.wait()); // il finit de la réveiller, sans nous faire attendre
        }
        for p in cachees {
            if !self.pauses.contains_key(&p) {
                match Command::new("/usr/bin/arc").args(["pause", &p.to_string()]).stdin(Stdio::piped()).spawn() {
                    Ok(arc) => {
                        self.pauses.insert(p, arc);
                    }
                    Err(e) => eprintln!("arc pause : {e}"),
                }
            }
        }
    }
}
