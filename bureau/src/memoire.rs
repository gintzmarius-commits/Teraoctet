//! La mémoire du PC. Android en prend beaucoup : il s'éteint après sa dernière fenêtre. Et quand elle est pleine, earlyoom ferme
//! l'appli la plus gourmande : on dit laquelle, sinon elle disparaîtrait sans explication.
use std::time::Duration;

use smithay::{
    desktop::utils::bbox_from_surface_tree,
    reexports::calloop::timer::{TimeoutAction, Timer},
    utils::{Logical, Rectangle},
    wayland::compositor::{get_children, with_states, SubsurfaceCachedState},
};

use crate::{
    applis::Fiche,
    bus::{Annonce, Demande},
    etat::Bureau,
};

const PLEINE: u32 = u32::MAX - 6;
/// Le dock et l'air autour de lui.
const DOCK: i32 = 96;

/// « Low memory! Killing process 4242 firefox » : le nom du programme, coupé à 15 lettres.
fn programme(mots: &str) -> Option<&str> {
    let (numero, nom) = mots.strip_prefix("Low memory! Killing process ")?.split_once(' ')?;
    (numero.parse::<u32>().is_ok() && !nom.is_empty()).then_some(nom)
}

/// L'appli qui va avec ce programme.
fn nomme<'a>(programme: &str, mut fiches: impl Iterator<Item = &'a Fiche>) -> String {
    let p = programme.to_lowercase();
    if ["isolated", "privileged", "web"].iter().any(|d| p.starts_with(d)) {
        return "Un onglet du navigateur".into();
    }
    let lance = |f: &Fiche| f.commande.split_whitespace().next().and_then(|c| c.rsplit('/').next()).is_some_and(|c| c.to_lowercase().starts_with(&p));
    fiches.find(|f| f.montree && (lance(f) || f.id.to_lowercase().contains(&p))).map_or_else(|| programme.into(), |f| f.nom.clone())
}

impl Bureau {
    pub fn memoire_pleine(&mut self, mots: &str) {
        let Some(p) = programme(mots) else { return };
        let nom = nomme(p, self.dock.applis.iter().map(|a| &a.fiche));
        self.notifie(Demande::Montre(Annonce { id: PLEINE, titre: format!("{nom} s'est fermé"), corps: "La mémoire était pleine. Tu peux le rouvrir.".into(), ..Default::default() }));
    }

    /// La fenêtre d'une appli Android est grande comme l'écran, transparente autour. Son vrai cadre est celui de ses morceaux.
    fn cadre_android(&self, i: usize) -> Option<Rectangle<i32, Logical>> {
        let t = self.fens[i].window.toplevel()?;
        let un = |s| bbox_from_surface_tree(&s, with_states(&s, |e| e.cached_state.get::<SubsurfaceCachedState>().current().location));
        get_children(t.wl_surface()).into_iter().map(un).filter(|r| r.size.h > 0).reduce(|a, b| a.merge(b))
    }

    /// Elle prend vraiment tout l'écran : le dock s'en va, la barre blanchit.
    pub fn couvre(&self, i: usize) -> bool {
        let f = &self.fens[i];
        f.remplit() && (!f.android || self.cadre_android(i).is_none_or(|c| c.size.h > self.libre(self.zone_de(i)).size.h - DOCK))
    }

    /// Une fenêtre Android vient de se fermer. Le délai laisse passer d'une fenêtre à l'autre.
    pub fn android_ferme(&mut self) {
        let _ = self.boucle.insert_source(Timer::from_duration(Duration::from_secs(10)), |_, _, bureau: &mut Bureau| {
            if !bureau.fens.iter().any(|f| f.android) {
                bureau.lance("/usr/bin/python3 -I /usr/share/teraoctet/applis/externe.py eteins");
            }
            TimeoutAction::Drop
        });
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn on_dit_quelle_appli_a_ete_fermee() {
        assert_eq!(programme("Low memory! Killing process 4242 gnome-text-edit"), Some("gnome-text-edit"));
        assert_eq!(programme("Low memory! Killing process x y"), None);
        let f = |id: &str, commande: &str, nom: &str| Fiche { id: id.into(), commande: commande.into(), nom: nom.into(), montree: true, ..Default::default() };
        let fiches = [f("org.gnome.TextEditor", "/usr/bin/gnome-text-editor %U", "Bloc-notes"), f("com.spotify.Client", "flatpak run com.spotify.Client", "Spotify")];
        assert_eq!(nomme("gnome-text-edit", fiches.iter()), "Bloc-notes");
        assert_eq!(nomme("spotify", fiches.iter()), "Spotify");
        assert_eq!(nomme("Web Content", fiches.iter()), "Un onglet du navigateur");
        assert_eq!(nomme("inconnu", fiches.iter()), "inconnu");
    }
}
