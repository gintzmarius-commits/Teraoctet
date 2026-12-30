//! arc : l'outil des applis natives de Teraoctet. Le format est decrit dans FORMAT.md.
//! Fabriquer et signer marche aussi sous Windows : la cle secrete reste sur le PC de l'auteur.

#[cfg(target_os = "linux")]
mod enclos;
#[cfg(target_os = "linux")]
mod installe;
mod paquet;
#[cfg(target_os = "linux")]
mod pause;
#[cfg(target_os = "linux")]
#[path = "../../applis/commun/src/reveils.rs"]
#[allow(dead_code)] // le cote de l'appli
mod quand;
#[cfg(target_os = "linux")]
mod reveils;
#[cfg(target_os = "linux")]
#[path = "../../applis/commun/src/temps.rs"]
mod temps;

use minisign::{KeyAlgorithm, KeyPair, SecretKey, SecretKeyBox};
use paquet::{Arc, Fiche, R, cree, dit, phrase, signe};
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};

const AIDE: &str = "arc, l'outil des applis Teraoctet

Pour créer :
  arc cle [DOSSIER]              crée ta clé secrète, une seule fois
  arc cree DOSSIER FICHIER.arc   fabrique une appli
  arc signe FICHIER.arc [CLE]    la signe avec ta clé secrète
  arc verifie FICHIER.arc        dit si elle est intacte et ce qu'elle demande

Sur Teraoctet :
  arc installe FICHIER.arc
  arc met-a-jour FICHIER.arc
  arc desinstalle IDENTIFIANT
  arc ouvre IDENTIFIANT
  arc liste";

fn ligne(question: &str) -> String {
    print!("{question}");
    let _ = std::io::stdout().flush();
    let mut l = String::new();
    let _ = std::io::stdin().lock().read_line(&mut l);
    l.trim_end_matches(['\r', '\n']).to_string()
}

/// Rien ne s'affiche pendant qu'on le tape.
fn mot_de_passe(question: &str) -> R<String> {
    if !std::io::stdin().is_terminal() {
        return Ok(ligne(question));
    }
    print!("{question}"); // pas prompt_password : il abime les accents sous Windows
    let _ = std::io::stdout().flush();
    rpassword::read_password().map_err(dit("Mot de passe"))
}

/// Hors des dossiers que Windows envoie dans le nuage (Bureau, Documents).
fn dossier_cle() -> R<PathBuf> {
    let chez = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).ok_or("Le dossier personnel est introuvable.")?;
    Ok(Path::new(&chez).join("Cle-Teraoctet"))
}

fn nouvelle_cle(dossier: &Path) -> R<()> {
    let (secrete, publique) = (dossier.join("cle-secrete.txt"), dossier.join("cle-publique.txt"));
    if secrete.exists() {
        return Err(format!("Tu as déjà une clé ici : {}\nJe n'y touche pas : sans elle, tu ne pourrais plus mettre tes applis à jour.", secrete.display()));
    }
    println!("Choisis un mot de passe pour protéger ta clé : au moins 12 lettres, par exemple quatre mots au hasard.\nRien ne s'affiche pendant que tu le tapes, c'est normal.");
    let mot = mot_de_passe("Mot de passe : ")?;
    if mot.chars().count() < 12 {
        return Err("Ce mot de passe est trop court : il en faut au moins 12 lettres.".into());
    }
    if mot_de_passe("Le même, encore une fois : ")? != mot {
        return Err("Les deux mots de passe sont différents. Rien n'a été créé.".into());
    }
    let paire = KeyPair::generate_encrypted_keypair(KeyAlgorithm::Ed25519, Some(mot.clone())).map_err(dit("Clé"))?;
    let texte = paire.sk.to_box(Some("Teraoctet : cle SECRETE. Ne la donne a personne.")).map_err(dit("Clé"))?.into_string();
    std::fs::create_dir_all(dossier).map_err(dit(dossier.display()))?;
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(&secrete).and_then(|mut f| f.write_all(texte.as_bytes()).and_then(|()| f.sync_all())).map_err(dit(secrete.display()))?;
    std::fs::write(&publique, format!("{}\n", paire.pk.to_base64())).map_err(dit(publique.display()))?;
    // La cle relue doit s'ouvrir avec le mot de passe : sinon, autant le savoir tout de suite.
    lis_cle(&secrete, Some(mot))?;
    println!("\nC'est fait.\nClé SECRÈTE  : {}\nClé publique : {}\n\nCopie la clé secrète sur une clé USB, et range-la. Ne l'envoie jamais, à personne.\nSans elle, ou sans son mot de passe, tu ne pourras plus mettre tes applis à jour.", secrete.display(), publique.display());
    Ok(())
}

fn lis_cle(chemin: &Path, mot: Option<String>) -> R<SecretKey> {
    let t = std::fs::read_to_string(chemin)
        .map_err(|_| format!("Je ne trouve pas ta clé secrète ici : {}\nSi tu n'en as pas encore, crée-la d'abord. Sinon, remets-la à cet endroit depuis ta clé USB.", chemin.display()))?;
    let mot = mot.map_or_else(|| mot_de_passe("Mot de passe de ta clé : "), Ok)?;
    SecretKeyBox::from_string(&t).and_then(|b| b.into_secret_key(Some(mot))).map_err(|_| "Mauvais mot de passe, ou clé abîmée.".into())
}

fn signe_avec(fichier: &Path, cle: Option<&String>) -> R<()> {
    let cle = cle.map_or_else(|| dossier_cle().map(|d| d.join("cle-secrete.txt")), |c| Ok(c.into()))?;
    let f = signe(fichier, &lis_cle(&cle, None)?)?;
    println!("{} {} est signée.", f.nom, f.version);
    Ok(())
}

fn montre(f: &Fiche) {
    println!("{} {}\n{}\nIdentifiant : {}\nTeraoctet {} ou plus récent", f.nom, f.version, f.resume, f.identifiant, f.teraoctet_minimum);
    for p in &f.permissions {
        println!("Demande : {}", phrase(p).unwrap_or_default());
    }
}

fn verifie(fichier: &Path) -> R<()> {
    let a = Arc::verifie(fichier)?;
    montre(&a.fiche(None)?);
    println!("Signature : bonne, le fichier est intact\nClé de l'auteur : {}", a.cle);
    #[cfg(target_os = "linux")]
    println!("Auteur : {}", installe::auteur(&a.cle)?.unwrap_or("inconnu de Teraoctet".into()));
    Ok(())
}

fn commande(a: &[String]) -> R<()> {
    let mots: Vec<&str> = a.iter().map(String::as_str).collect();
    match mots[..] {
        ["cle"] => nouvelle_cle(&dossier_cle()?),
        ["cle", d] => nouvelle_cle(Path::new(d)),
        ["cree", d, f] => cree(Path::new(d), Path::new(f)).map(|f| {
            montre(&f);
            println!("Pas encore signée : elle ne s'installera pas avant.");
        }),
        ["signe", f] | ["signe", f, _] => signe_avec(Path::new(f), a.get(2)),
        ["verifie", f] => verifie(Path::new(f)),
        #[cfg(target_os = "linux")]
        ["installe", f] => installe::installe(Path::new(f), false, None),
        #[cfg(target_os = "linux")]
        ["met-a-jour", f] => installe::installe(Path::new(f), true, None),
        #[cfg(target_os = "linux")]
        ["desinstalle", i] => installe::desinstalle(i),
        #[cfg(target_os = "linux")]
        ["ouvre", i] => enclos::ouvre(i),
        #[cfg(target_os = "linux")]
        ["liste"] => installe::liste(),
        // Pour la Boutique et le bureau (voir FORMAT.md).
        #[cfg(target_os = "linux")]
        ["examine", f] => installe::examine(Path::new(f)),
        #[cfg(target_os = "linux")]
        ["installe", f, "--accord", sceau, ref permissions @ ..] => installe::installe(Path::new(f), false, Some((sceau, permissions))),
        #[cfg(target_os = "linux")]
        ["installees"] => installe::installees(),
        #[cfg(target_os = "linux")]
        ["pause", numero] => pause::pause(numero),
        #[cfg(target_os = "linux")]
        ["reveils"] => reveils::reveils(),
        #[cfg(target_os = "linux")]
        ["sonne", i, heure, titre] => reveils::sonne(i, heure, titre),
        #[cfg(target_os = "linux")]
        ["manquee", i, heure, titre] => reveils::manquee(i, heure, titre),
        _ => Err(AIDE.into()),
    }
}

/// Sous Windows, a la souris : un double-clic sur arc.exe pour creer la cle, ou des .arc deposes dessus pour les signer.
#[cfg(windows)]
fn souris(a: &[String]) -> bool {
    let arcs = !a.is_empty() && a.iter().all(|f| f.to_lowercase().ends_with(".arc") && Path::new(f).is_file());
    if !a.is_empty() && !arcs {
        return false;
    }
    let mut r = Ok(());
    if arcs {
        println!("Signer avec ta clé secrète :");
        for f in a {
            println!("  {f}");
            r = r.and_then(|()| signe_avec(Path::new(f), None));
        }
    } else if dossier_cle().is_ok_and(|d| d.join("cle-secrete.txt").exists()) {
        println!("Ta clé secrète existe déjà.\nPour signer une appli, fais glisser son fichier .arc sur arc.exe.");
    } else if ligne("Créer ta clé secrète Teraoctet ? Tape oui, puis Entrée : ").trim().eq_ignore_ascii_case("oui") {
        r = dossier_cle().and_then(|d| nouvelle_cle(&d));
        if r.is_ok() {
            let _ = dossier_cle().map(|d| std::process::Command::new("explorer").arg(d).spawn());
        }
    }
    if let Err(e) = r {
        println!("\n{e}");
    }
    ligne("\nAppuie sur Entrée pour fermer.");
    true
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    #[cfg(windows)]
    if souris(&a) {
        return;
    }
    if let Err(e) = commande(&a) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
