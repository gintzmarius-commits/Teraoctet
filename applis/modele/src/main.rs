//! Le modele : une fenetre, un champ, un bouton, et un reglage qui reste apres la fermeture. Voir applis/GUIDE.md.
use slint::{ComponentHandle, Global};

slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    if !commun::commence() {
        return Ok(()); // elle est deja ouverte
    }
    let f = Principale::new()?;
    Langue::get(&f).set_francais(commun::francais());
    let nom = commun::relit("nom");
    f.set_nom(nom.as_str().into());
    f.set_garde(nom.as_str().into());

    let faible = f.as_weak();
    f.on_enregistre(move || {
        let Some(f) = faible.upgrade() else { return };
        let nom = f.get_nom();
        match commun::garde("nom", &nom) {
            Ok(()) => f.set_garde(nom),
            Err(e) => eprintln!("reglage : {e}"),
        }
    });
    f.run()
}
