//! Installer, mettre a jour, enlever. Tout reste dans le dossier personnel : aucun mot de passe d'administrateur.
//!
//! ~/.local/share/teraoctet-arc/applis/<identifiant>/   l'appli, jamais modifiee sur place
//!                              donnees/<identifiant>/  ses reglages et ses fichiers a elle
//!                              verrous/<identifiant>   tenu tant qu'elle est ouverte

use crate::paquet::{Arc, Fiche, R, dit, phrase, version};
use rustix::fs::{CWD, FlockOperation, RenameFlags};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const AUTEURS: &str = "/usr/share/teraoctet/arc/auteurs.toml";
/// Les applis livrees avec Teraoctet (outils/applis.sh). Leur confiance vient du systeme, comme pour tout ce qui est dans /usr.
const SYSTEME: &str = "/usr/share/teraoctet/arc/applis";
/// Le seul auteur qui peut prendre un nom en « org.teraoctet. ».
const MAISON: &str = "Teraoctet";

/// Ce qui a ete decide a l'installation. L'appli ne voit pas ce fichier.
#[derive(Serialize, Deserialize, Default)]
pub struct Note {
    pub cle: String,
    pub demandees: Vec<String>,
    pub accordees: Vec<String>,
}

#[derive(Deserialize)]
struct Auteur {
    nom: String,
    cle: String,
    #[serde(default)]
    bloque: bool,
}

#[derive(Deserialize, Default)]
struct Auteurs {
    #[serde(default)]
    auteur: Vec<Auteur>,
}

pub fn partage() -> R<PathBuf> {
    match (std::env::var_os("XDG_DATA_HOME"), std::env::var_os("HOME")) {
        (Some(d), _) if Path::new(&d).is_absolute() => Ok(d.into()),
        (_, Some(h)) => Ok(Path::new(&h).join(".local/share")),
        _ => Err("Le dossier personnel est introuvable.".into()),
    }
}

pub fn racine() -> R<PathBuf> {
    Ok(partage()?.join("teraoctet-arc"))
}

/// Le dossier d'une appli : celle que tu as installee, sinon celle du systeme.
pub fn place(ident: &str) -> R<PathBuf> {
    if ident.is_empty() || ident.contains('/') || ident.starts_with('.') {
        return Err("Cette appli n'est pas installée.".into());
    }
    let ici = racine()?.join("applis").join(ident);
    Ok(if ici.exists() { ici } else { Path::new(SYSTEME).join(ident) })
}

fn systeme() -> R<String> {
    let t = fs::read_to_string("/etc/os-release").map_err(dit("Version du système"))?;
    let v = t.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=\"Teraoctet ")?.strip_suffix('"'));
    v.map(String::from).ok_or("Les applis .arc s'installent seulement sur Teraoctet.".into())
}

/// Le nom de l'auteur s'il est dans la liste livree avec Teraoctet.
pub fn auteur(cle: &str) -> R<Option<String>> {
    let l: Auteurs = match fs::read_to_string(AUTEURS) {
        Ok(t) => toml::from_str(&t).map_err(dit("Liste des auteurs"))?,
        Err(_) => Auteurs::default(),
    };
    match l.auteur.into_iter().find(|a| a.cle == cle) {
        Some(a) if a.bloque => Err(format!("La clé de « {} » a été bloquée par Teraoctet. Cette appli est refusée.", a.nom)),
        a => Ok(a.map(|a| a.nom)),
    }
}

pub fn lis_installee(d: &Path) -> R<(Fiche, Note)> {
    let f = Fiche::lis(&fs::read_to_string(d.join("fiche.toml")).map_err(|_| "Cette appli n'est pas installée.")?, None)?;
    let n = fs::read_to_string(d.join("installee.toml")).map_err(dit("Installation"))?;
    Ok((f, toml::from_str(&n).map_err(dit("Installation"))?))
}

/// L'appli garde ce verrou tant qu'elle est ouverte (« partage »). Il faut l'avoir seul pour la remplacer ou l'enlever.
pub fn verrou(ident: &str, seul: bool) -> R<File> {
    let d = racine()?.join("verrous");
    fs::create_dir_all(&d).map_err(dit(d.display()))?;
    let f = File::options().read(true).write(true).create(true).truncate(false).open(d.join(ident)).map_err(dit(ident))?;
    let (quoi, refus) = if seul {
        (FlockOperation::NonBlockingLockExclusive, "Cette appli est ouverte. Ferme-la d'abord.")
    } else {
        (FlockOperation::NonBlockingLockShared, "Cette appli est en train d'être mise à jour. Rouvre-la dans un instant.")
    };
    rustix::fs::fcntl_lock(&f, quoi).map_err(|_| refus)?;
    Ok(f)
}

/// Une installation a la fois. S'il reste un brouillon, c'est que la precedente a ete coupee : on le jette.
fn tour() -> R<(File, PathBuf)> {
    let applis = racine()?.join("applis");
    fs::create_dir_all(&applis).map_err(dit(applis.display()))?;
    let f = File::open(&applis).map_err(dit(applis.display()))?;
    rustix::fs::flock(&f, FlockOperation::NonBlockingLockExclusive).map_err(|_| "Une autre installation est en cours.")?;
    let neuf = applis.join(".neuf");
    if neuf.exists() {
        fs::remove_dir_all(&neuf).map_err(dit("Ménage"))?;
    }
    Ok((f, applis))
}

fn demande(question: &str) -> bool {
    print!("{question} [o/N] ");
    let _ = std::io::stdout().flush();
    let mut l = String::new();
    std::io::stdin().lock().read_line(&mut l).is_ok() && matches!(l.trim().to_lowercase().as_str(), "o" | "oui")
}

/// Une autre appli porte-t-elle deja ce nom ? La notre prendrait sa place dans le panneau et recevrait ses messages.
fn deja_pris(ident: &str) -> R<bool> {
    let ici = partage()?;
    let ailleurs = std::env::var("XDG_DATA_DIRS").unwrap_or_default();
    let mut d: Vec<PathBuf> = ailleurs.split(':').filter(|x| !x.is_empty()).map(PathBuf::from).collect();
    d.extend(["/usr/share", "/usr/local/share", "/var/lib/flatpak/exports/share"].map(PathBuf::from));
    d.extend([ici.join("flatpak/exports/share"), ici.clone()]);
    let notre = racine()?.join("applis").join(ident).join("lanceur.desktop");
    let pris = |p: PathBuf| p.symlink_metadata().is_ok() && fs::read_link(&p).ok().as_deref() != Some(&*notre);
    Ok(d.iter().any(|d| pris(d.join(format!("applications/{ident}.desktop"))) || pris(d.join(format!("dbus-1/services/{ident}.service")))))
}

/// `accord` : la signature du fichier montre par la Boutique, et les permissions acceptees dans sa fenetre. Sinon, les questions se posent ici.
pub fn installe(chemin: &Path, seulement_maj: bool, accord: Option<(&str, &[&str])>) -> R<()> {
    let (tour, applis) = tour()?;
    let neuf = applis.join(".neuf");
    let r = prepare(chemin, seulement_maj, accord, &applis, &neuf);
    if neuf.exists() {
        // L'ancienne version, ou le brouillon d'une installation refusee.
        fs::remove_dir_all(&neuf).map_err(dit("Ménage"))?;
    }
    drop(tour);
    println!("{}", r?);
    Ok(())
}

/// Un fichier dont tout est verifie, et la version deja installee.
struct Controle {
    arc: Arc,
    f: Fiche,
    icone: Vec<u8>,
    /// Rien : inconnu de Teraoctet.
    auteur: Option<String>,
    ancienne: Option<(Fiche, Note)>,
}

fn controle(chemin: &Path) -> R<Controle> {
    let arc = Arc::verifie(chemin)?;
    let (f, icone) = arc.fiche_et_icone(Some(&systeme()?))?;
    let auteur = auteur(&arc.cle)?;
    let ident = &f.identifiant;
    if auteur.as_deref() != Some(MAISON) && ident.to_lowercase().starts_with("org.teraoctet.") {
        return Err("Cette appli se fait passer pour une appli de Teraoctet. Elle est refusée.".into());
    }
    let place = racine()?.join("applis").join(ident);
    let ancienne = place.exists().then(|| lis_installee(&place)).transpose()?;
    match &ancienne {
        None if !Path::new(SYSTEME).join(ident).exists() && deja_pris(ident)? => return Err(format!("Une autre appli s'appelle déjà {ident}. Celle-ci est refusée.")),
        Some((_, n)) if n.cle != arc.cle => return Err("Cette mise à jour n'est pas signée par l'auteur de l'appli installée. Elle est refusée.".into()),
        Some((v, _)) if version(&f.version)? < version(&v.version)? => {
            return Err(format!("La version {} est déjà installée : celle-ci est plus ancienne ({}).", v.version, f.version));
        }
        _ => {}
    }
    Ok(Controle { arc, f, icone, auteur, ancienne })
}

fn prepare(chemin: &Path, seulement_maj: bool, accord: Option<(&str, &[&str])>, applis: &Path, neuf: &Path) -> R<String> {
    // Une copie a nous : le fichier d'origine pourrait changer entre la verification et l'installation.
    fs::create_dir(neuf).map_err(dit(neuf.display()))?;
    let copie = neuf.join("paquet");
    fs::copy(chemin, &copie).map_err(dit(chemin.display()))?;
    let Controle { arc, f, auteur, ancienne, .. } = controle(&copie)?;
    if accord.is_some_and(|(sceau, _)| sceau != arc.sceau) {
        return Err("Ce fichier a changé depuis que tu l'as ouvert. Ouvre-le à nouveau.".into());
    }
    let ident = &f.identifiant;
    let place = applis.join(ident);
    let maj = ancienne.is_some();
    if seulement_maj && !maj {
        return Err("Cette appli n'est pas installée : il n'y a rien à mettre à jour.".into());
    }
    let _verrou = maj.then(|| verrou(ident, true)).transpose()?;

    match &ancienne {
        Some((v, _)) => println!("{} {} → {}", f.nom, v.version, f.version),
        None => println!("{} {}\n{}", f.nom, f.version, f.resume),
    }
    match &auteur {
        Some(a) => println!("Auteur : {a} (vérifié)"),
        None => {
            println!("ATTENTION, auteur inconnu. Sa clé : {}", arc.cle);
            if accord.is_none() && !maj && !demande("Teraoctet ne connaît pas cet auteur. Installer quand même ?") {
                return Err("Installation annulée.".into());
            }
        }
    }
    let avant = ancienne.map(|(_, n)| n).unwrap_or_default();
    let mut n = Note { cle: arc.cle.clone(), demandees: f.permissions.clone(), accordees: vec![] };
    for p in &f.permissions {
        let oui = match accord {
            Some((_, permissions)) => permissions.contains(&p.as_str()),
            None if avant.demandees.contains(p) => avant.accordees.contains(p), // une permission deja demandee garde sa reponse
            None => demande(&format!("{}. Autoriser ?", phrase(p).unwrap_or_default())),
        };
        if oui {
            n.accordees.push(p.clone());
        }
    }

    arc.deplie(neuf)?;
    drop(arc);
    fs::remove_file(&copie).map_err(dit("Ménage"))?;
    if !neuf.join("contenu").join(&f.programme).is_file() {
        return Err("Il manque le programme dans cette appli.".into());
    }
    let ecris = |nom: &str, t: String| fs::write(neuf.join(nom), t).map_err(dit(nom));
    ecris("installee.toml", toml::to_string(&n).map_err(dit("Installation"))?)?;
    let texte = |t: &str| t.replace('\\', "\\\\");
    ecris("lanceur.desktop", format!(
        "[Desktop Entry]\nType=Application\nVersion=1.0\nName={}\nComment={}\nIcon={}\nExec=/usr/bin/arc ouvre {ident}\nTerminal=false\nStartupNotify=true\nX-Teraoctet-Arc={ident}\n",
        texte(&f.nom), texte(&f.resume), texte(&place.join("icone.png").display().to_string())))?;

    // Tout est ecrit sur le disque avant l'echange, et l'echange se fait d'un coup : une coupure laisse l'ancienne version ou la nouvelle, entiere.
    let d = File::open(neuf).map_err(dit("Écriture"))?;
    rustix::fs::syncfs(&d).map_err(dit("Écriture"))?;
    let comment = if place.exists() { RenameFlags::EXCHANGE } else { RenameFlags::NOREPLACE };
    rustix::fs::renameat_with(CWD, neuf, CWD, &place, comment).map_err(dit("Mise en place"))?;
    File::open(applis).and_then(|a| a.sync_all()).map_err(dit("Écriture"))?;

    icone(ident, true)?;
    if !maj {
        oublie(ident); // ce qu'une autre appli du meme nom aurait laisse
    }
    camera(ident, n.accordees.iter().any(|p| p == "camera"));
    Ok(format!("{} {} est installée.", f.nom, f.version))
}

/// L'icone du panneau des applis : un raccourci vers le lanceur range avec l'appli.
fn icone(ident: &str, pose: bool) -> R<()> {
    let d = partage()?.join("applications");
    let l = d.join(format!("{ident}.desktop"));
    if pose {
        fs::create_dir_all(&d).map_err(dit(d.display()))?;
        let neuf = d.join(format!(".{ident}.neuf"));
        let _ = fs::remove_file(&neuf);
        std::os::unix::fs::symlink(racine()?.join("applis").join(ident).join("lanceur.desktop"), &neuf).and_then(|()| fs::rename(&neuf, &l)).map_err(dit("Icône"))?;
    } else if l.is_symlink() {
        fs::remove_file(&l).map_err(dit("Icône"))?;
    }
    let _ = Command::new("update-desktop-database").arg("-q").arg(&d).status();
    Ok(())
}

/// La reponse d'une commande du bureau, ou rien : ces menages ne doivent jamais bloquer une installation.
fn reponse(prog: &str, a: &[&str]) -> String {
    Command::new(prog).args(a).stderr(Stdio::null()).output().map(|s| String::from_utf8_lossy(&s.stdout).into_owned()).unwrap_or_default()
}

/// Efface ce que le bureau retient d'une appli : les fichiers que tu lui as ouverts, ses permissions, ses notifications.
fn oublie(ident: &str) {
    let service = |nom: &str, objet: &str, methode: &str, a: &[&str]| {
        let m = format!("{nom}.{methode}");
        reponse("gdbus", &[&["call", "--session", "--timeout", "5", "--dest", nom, "--object-path", objet, "--method", &m], a].concat())
    };
    let mots = |t: &str| t.split('\'').skip(1).step_by(2).map(String::from).collect::<Vec<_>>();

    let fichiers = |methode: &str, a: &[&str]| service("org.freedesktop.portal.Documents", "/org/freedesktop/portal/documents", methode, a);
    for x in fichiers("List", &[ident]).split("': ").filter_map(|x| x.rsplit('\'').next()) {
        if !x.is_empty() && x.bytes().all(|b| b.is_ascii_hexdigit()) {
            fichiers("RevokePermissions", &[x, ident, "['read', 'write', 'grant-permissions', 'delete']"]);
            let i = fichiers("Info", &[x]);
            if i.starts_with('(') && !i.contains("': ['") {
                fichiers("Delete", &[x]); // plus aucune appli n'y a droit
            }
        }
    }
    let permissions = |methode: &str, a: &[&str]| service("org.freedesktop.impl.portal.PermissionStore", "/org/freedesktop/impl/portal/PermissionStore", methode, a);
    for table in ["devices", "notifications", "inhibit", "background", "desktop-used-apps"] {
        for x in mots(&permissions("List", &[table])) {
            permissions("DeletePermission", &[table, &x, ident]);
        }
    }
    // GNOME range les notifications d'une appli sous son nom en minuscules, avec des tirets.
    let mut nom: String = ident.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    while nom.contains("--") {
        nom = nom.replace("--", "-");
    }
    let ou = ["org.gnome.desktop.notifications", "application-children"];
    let mut l = mots(&reponse("gsettings", &["get", ou[0], ou[1]]));
    if l.contains(&nom) {
        l.retain(|x| *x != nom);
        reponse("gsettings", &["set", ou[0], ou[1], &format!("{l:?}")]);
    }
    for d in [format!("/org/gnome/desktop/notifications/application/{nom}/"), format!("/org/gnome/portal/filechooser/{ident}/")] {
        reponse("dconf", &["reset", "-f", &d]);
    }
}

/// Ta reponse sur la camera, la ou le bureau la cherche : il ne repose pas la question.
fn camera(ident: &str, oui: bool) {
    let methode = if oui { "SetPermission" } else { "DeletePermission" };
    let mut c = Command::new("gdbus");
    c.args(["call", "--session", "--timeout", "5", "--dest", "org.freedesktop.impl.portal.PermissionStore", "--object-path", "/org/freedesktop/impl/portal/PermissionStore"]);
    c.args(["--method", &format!("org.freedesktop.impl.portal.PermissionStore.{methode}"), "devices"]);
    if oui {
        c.args(["true", "camera", ident, "['yes']"]);
    } else {
        c.args(["camera", ident]);
    }
    let _ = c.stdout(Stdio::null()).stderr(Stdio::null()).status(); // rien a effacer : ce n'est pas une erreur
}

pub fn desinstalle(ident: &str) -> R<()> {
    let (_tour, applis) = tour()?;
    let place = applis.join(ident);
    // L'identifiant vient de la ligne de commande : il doit etre celui d'une appli installee, pas un chemin.
    if !place.exists() && Path::new(SYSTEME).join(ident).exists() {
        return Err("Cette appli fait partie de Teraoctet : elle ne se désinstalle pas.".into());
    }
    let (f, _) = lis_installee(&place)?;
    if f.identifiant != ident {
        return Err("Cette appli n'est pas installée.".into());
    }
    let _verrou = verrou(ident, true)?;
    // Les reglages d'abord, l'appli a la fin : si on est coupe, il suffit de recommencer.
    let r = racine()?;
    let donnees = r.join("donnees").join(ident);
    let mut fin = "";
    if donnees.exists() {
        if !Command::new("gio").arg("trash").arg(&donnees).status().is_ok_and(|s| s.success()) {
            return Err(format!("Ses réglages n'ont pas pu aller à la corbeille : {}\nRien n'a été désinstallé.", donnees.display()));
        }
        fin = " Ses réglages sont dans la corbeille.";
    }
    oublie(ident);
    icone(ident, false)?;
    let neuf = applis.join(".neuf");
    fs::rename(&place, &neuf).and_then(|()| fs::remove_dir_all(&neuf)).map_err(dit("Désinstallation"))?;
    let _ = fs::remove_file(r.join("verrous").join(ident));
    let _ = fs::remove_file(r.join("reveils").join(ident)); // ses alarmes : le systeme les oublie aussitot
    println!("{} est désinstallée.{fin}", f.nom);
    Ok(())
}

fn toutes(dossier: &Path) -> R<Vec<(PathBuf, Fiche, Note)>> {
    let Ok(d) = fs::read_dir(dossier) else { return Ok(vec![]) };
    let mut l: Vec<PathBuf> = d.filter_map(|e| Some(e.ok()?.path())).filter(|p| !p.ends_with(".neuf")).collect();
    l.sort();
    let lis = |p: PathBuf| match lis_installee(&p) {
        Ok((f, n)) => Some((p, f, n)),
        Err(e) => {
            eprintln!("{} : {e}", p.display());
            None
        }
    };
    Ok(l.into_iter().filter_map(lis).collect())
}

pub fn liste() -> R<()> {
    for (_, f, n) in toutes(&racine()?.join("applis"))? {
        println!("{}\t{}\t{}\t{}", f.identifiant, f.version, f.nom, n.accordees.join(","));
    }
    Ok(())
}

// --- Pour la Boutique, en TOML ---

#[derive(Serialize)]
struct Vue {
    identifiant: String,
    nom: String,
    version: String,
    resume: String,
    /// Vide : inconnu de Teraoctet.
    auteur: String,
    /// La version deja installee. Vide : aucune.
    installee: String,
    /// A redonner a « installe --accord » : l'accord ne vaut que pour ce fichier-la.
    sceau: String,
    /// Le chemin de l'image d'une appli installee ; celle d'un fichier, en hexadecimal.
    icone: String,
    /// Livree avec Teraoctet : elle ne se desinstalle pas.
    systeme: bool,
    permission: Vec<Permission>,
}

#[derive(Serialize)]
struct Permission {
    cle: String,
    phrase: String,
    accordee: bool,
    /// Pas encore demandee par la version installee.
    nouvelle: bool,
}

#[derive(Serialize)]
struct Vues {
    appli: Vec<Vue>,
}

fn vue(f: Fiche, n: &Note, auteur: Option<String>, installee: String, sceau: String, icone: String) -> Vue {
    let permission = f.permissions.into_iter().map(|p| Permission { phrase: phrase(&p).unwrap_or_default(), accordee: n.accordees.contains(&p), nouvelle: !n.demandees.contains(&p), cle: p }).collect();
    Vue { identifiant: f.identifiant, nom: f.nom, version: f.version, resume: f.resume, auteur: auteur.unwrap_or_default(), installee, sceau, icone, systeme: false, permission }
}

/// Un fichier .arc avant de l'installer : tout est deja verifie, une appli refusee l'est ici.
pub fn examine(chemin: &Path) -> R<()> {
    let c = controle(chemin)?;
    let (avant, note) = c.ancienne.map(|(v, n)| (v.version, n)).unwrap_or_default();
    let icone = c.icone.iter().map(|o| format!("{o:02x}")).collect();
    print!("{}", toml::to_string(&vue(c.f, &note, c.auteur, avant, c.arc.sceau.clone(), icone)).map_err(dit("Fiche"))?);
    Ok(())
}

pub fn installees() -> R<()> {
    let mut appli = vec![];
    let ici = toutes(&racine()?.join("applis"))?;
    // Une mise a jour que tu as installee passe devant celle du systeme.
    let systeme: Vec<_> = toutes(Path::new(SYSTEME))?.into_iter().filter(|(_, f, _)| !ici.iter().any(|(_, g, _)| g.identifiant == f.identifiant)).collect();
    for (p, f, n) in ici.into_iter().chain(systeme) {
        let (icone, v) = (p.join("icone.png").display().to_string(), f.version.clone());
        let systeme = p.starts_with(SYSTEME);
        let qui = if systeme { Some(MAISON.into()) } else { auteur(&n.cle).ok().flatten() };
        appli.push(Vue { systeme, ..vue(f, &n, qui, v, String::new(), icone) });
    }
    print!("{}", toml::to_string(&Vues { appli }).map_err(dit("Liste"))?);
    Ok(())
}
