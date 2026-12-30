//! Ce que partagent les applis .arc de Teraoctet. L'aspect (fenetre, boutons, couleurs) est dans teraoctet.slint.
use std::{env, fs, io, path::PathBuf};

pub mod reveils;
pub mod temps;

pub fn francais() -> bool {
    let l = env::var("LANGUAGE").ok().filter(|l| !l.is_empty()).or_else(|| env::var("LANG").ok()).unwrap_or_default();
    l.is_empty() || l.starts_with("fr")
}

/// Le dossier de l'appli. Aucune autre ne le voit.
fn dossier() -> PathBuf {
    PathBuf::from(env::var_os("HOME").unwrap_or_else(|| "/tmp".into())).join(".config")
}

/// Ecrit a cote, puis echange : une coupure laisse l'ancien texte ou le nouveau, jamais la moitie.
pub fn garde(nom: &str, texte: &str) -> io::Result<()> {
    let d = dossier();
    fs::create_dir_all(&d)?;
    let neuf = d.join(format!(".{nom}.neuf"));
    fs::write(&neuf, texte)?;
    fs::rename(neuf, d.join(nom))
}

pub fn relit(nom: &str) -> String {
    fs::read_to_string(dossier().join(nom)).unwrap_or_default()
}

/// A appeler en premier. Faux : l'appli est deja ouverte, celle-ci doit s'arreter la.
pub fn commence() -> bool {
    if let Some(ident) = env::var("ARC").ok().filter(|i| !i.is_empty()) {
        // Sans l'affichage choisi d'abord, le nom est refuse : le bureau montrerait une icone vide.
        if let Err(e) = slint::BackendSelector::new().select().and_then(|_| slint::set_xdg_app_id(ident)) {
            eprintln!("nom de l'appli : {e}");
        }
    }
    let _ = fs::create_dir_all(dossier());
    let Ok(f) = fs::File::create(dossier().join("ouverte")) else { return true };
    let seule = f.try_lock().is_ok();
    if seule {
        std::mem::forget(f); // tenu jusqu'a la fermeture
    }
    seule
}
