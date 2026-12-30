//! Ouvrir une appli dans son enclos. bubblewrap isole, xdg-dbus-proxy filtre les messages, le noyau (Landlock, seccomp) ferme le reste.
//! Quand l'appli est ouverte, « arc » a laisse sa place a bubblewrap : il ne reste rien de lui en memoire.

use crate::installe::{lis_installee, place, racine, verrou};
use crate::paquet::{DOSSIERS, R, dit, dossier};
use crate::pause;
use landlock::{CompatLevel, Compatible, Ruleset, RulesetAttr, Scope};
use rustix::fs::{FlockOperation, MemfdFlags};
use rustix::io::FdFlags;
use seccompiler::{BpfProgram, SeccompAction, SeccompCmpArgLen, SeccompCmpOp, SeccompCondition, SeccompFilter, SeccompRule, TargetArch};
use std::collections::BTreeMap;
use std::env::var;
use std::fs::{self, File};
use std::io::{Read, Seek, Write};
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// Un petit texte garde en memoire, que bubblewrap recevra par son numero.
fn donnee(t: &[u8]) -> R<File> {
    let mut f = File::from(rustix::fs::memfd_create("arc", MemfdFlags::empty()).map_err(dit("Mémoire"))?);
    f.write_all(t).and_then(|()| f.rewind()).map_err(dit("Mémoire"))?;
    Ok(f)
}

/// Les fonctions du noyau dont une appli n'a pas besoin, d'apres la liste de Flatpak. --disable-userns s'occupe des montages.
fn noyau() -> R<Vec<u8>> {
    let interdits = [
        libc::SYS_add_key, libc::SYS_keyctl, libc::SYS_request_key, // le trousseau du noyau, commun a toute ta session
        libc::SYS_ptrace, libc::SYS_perf_event_open, libc::SYS_syslog, libc::SYS_acct, libc::SYS_quotactl, libc::SYS_uselib,
        libc::SYS_mbind, libc::SYS_move_pages, libc::SYS_migrate_pages, libc::SYS_get_mempolicy, libc::SYS_set_mempolicy,
        libc::SYS_io_uring_setup, libc::SYS_io_uring_enter, libc::SYS_io_uring_register, libc::SYS_userfaultfd,
    ];
    let mut regles: BTreeMap<i64, Vec<SeccompRule>> = interdits.into_iter().map(|n| (n, vec![])).collect();
    // Ecrire dans un terminal a la place de l'utilisateur.
    let si = |v| SeccompCondition::new(1, SeccompCmpArgLen::Dword, SeccompCmpOp::Eq, v).and_then(|c| SeccompRule::new(vec![c]));
    regles.insert(libc::SYS_ioctl, vec![si(libc::TIOCSTI).map_err(dit("Filtre"))?, si(libc::TIOCLINUX).map_err(dit("Filtre"))?]);
    let f = SeccompFilter::new(regles, SeccompAction::Allow, SeccompAction::Errno(libc::EPERM as u32), TargetArch::x86_64).map_err(dit("Filtre"))?;
    let p: BpfProgram = f.try_into().map_err(dit("Filtre"))?;
    Ok(p.iter().flat_map(|i| [&i.code.to_ne_bytes()[..], &[i.jt, i.jf], &i.k.to_ne_bytes()].concat()).collect())
}

/// Tes dossiers Images, Documents... : [(nom systeme, vrai chemin)].
fn dossiers(chez: &Path) -> Vec<(String, PathBuf)> {
    let t = fs::read_to_string(chez.join(".config/user-dirs.dirs")).unwrap_or_default();
    t.lines()
        .filter_map(|l| {
            let (k, v) = l.strip_prefix("XDG_")?.split_once("_DIR=\"")?;
            let v = v.strip_suffix('"')?;
            let p = v.strip_prefix("$HOME/").map_or_else(|| PathBuf::from(v), |r| chez.join(r));
            let p = p.canonicalize().ok()?;
            // Un dossier desactive y designe le dossier personnel lui-meme : jamais tout entier, ni ce qui le contient.
            let vrai = chez.canonicalize().ok()?;
            (p.is_dir() && !vrai.starts_with(&p)).then(|| (k.to_string(), p))
        })
        .collect()
}

/// L'identite de l'appli aupres des portails (choisir un fichier, camera...), au format qu'ils connaissent, celui de Flatpak.
/// Rend le dossier de cette ouverture. Ceux des applis fermees sont effaces au passage.
fn instance(marche: &Path, info: &dyn Fn(&str) -> String) -> R<(PathBuf, String)> {
    let base = marche.join(".flatpak");
    fs::create_dir_all(&base).map_err(dit(base.display()))?;
    for e in fs::read_dir(&base).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("arc-")) {
        let vieux = e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|d| d > Duration::from_secs(10)));
        if let (true, Ok(f)) = (vieux, File::options().read(true).write(true).open(e.path().join(".ref"))) {
            if rustix::fs::fcntl_lock(&f, FlockOperation::NonBlockingLockExclusive).is_ok() {
                let _ = fs::remove_dir_all(e.path());
            }
        }
    }
    let nom = format!("arc-{}", std::process::id());
    let d = base.join(&nom);
    let _ = fs::remove_dir_all(&d); // le meme numero, d'une appli fermee
    fs::create_dir(&d).and_then(|()| File::create(d.join(".ref"))).map_err(dit(d.display()))?;
    // Notre numero deviendra celui de l'enclos. Sans lui, le bureau croit l'appli encore ouverte apres sa fermeture.
    fs::write(d.join("pid"), std::process::id().to_string()).map_err(dit(d.display()))?;
    let t = info(&nom);
    fs::write(d.join("info"), &t).map_err(dit(d.display()))?;
    Ok((d, t))
}

fn args(l: &[&str]) -> Vec<String> {
    l.iter().map(|x| x.to_string()).collect()
}

/// Le systeme en lecture seule : l'appli s'en sert au lieu de tout apporter, et la memoire est partagee avec le reste.
fn fond() -> Vec<String> {
    args(&["--ro-bind", "/usr", "/usr", "--symlink", "usr/bin", "/bin", "--symlink", "usr/sbin", "/sbin", "--symlink", "usr/lib", "/lib", "--symlink", "usr/lib64", "/lib64",
        "--ro-bind-try", "/etc/ld.so.cache", "/etc/ld.so.cache", "--proc", "/proc", "--dev", "/dev"])
}

/// Demarre le filtre des messages. L'appli ne parle qu'aux services listes ici. Il s'arrete quand l'enclos ferme l'autre bout du fil rendu.
fn filtre(ident: &str, d: &Path, info: &str, marche: &str, camera: bool) -> R<OwnedFd> {
    let portail = "org.freedesktop.portal.Desktop";
    let ici = "/org/freedesktop/portal/desktop";
    let mut r = vec![format!("--own={ident}"), format!("--own={ident}.*"), format!("--own=org.mpris.MediaPlayer2.{ident}"), format!("--own=org.mpris.MediaPlayer2.{ident}.*")];
    for i in ["Settings", "OpenURI", "FileChooser", "Notification", "Inhibit"].into_iter().chain(camera.then_some("Camera")) {
        r.push(format!("--call={portail}=org.freedesktop.portal.{i}.*@{ici}"));
    }
    for i in ["Request", "Session"] {
        r.push(format!("--call={portail}=org.freedesktop.portal.{i}.*@{ici}/*"));
    }
    for i in ["Properties", "Introspectable"] {
        r.push(format!("--call={portail}=org.freedesktop.DBus.{i}.*@{ici}"));
    }
    r.extend([format!("--broadcast={portail}=*@{ici}"), format!("--broadcast={portail}=*@{ici}/*")]);

    let (lit, ecrit) = rustix::pipe::pipe_with(rustix::pipe::PipeFlags::CLOEXEC).map_err(dit("Messages"))?;
    let info = donnee(info.as_bytes())?;
    rustix::io::fcntl_setfd(&ecrit, FdFlags::empty()).map_err(dit("Messages"))?;
    let bus = var("DBUS_SESSION_BUS_ADDRESS").unwrap_or_else(|_| format!("unix:path={marche}/bus"));
    // Le filtre a lui aussi l'identite de l'appli : c'est lui que les portails voient.
    Command::new("bwrap")
        .args(fond())
        .args(["--bind", marche, marche, "--perms", "0600", "--file", &info.as_raw_fd().to_string(), "/.flatpak-info", "--"])
        .args(["xdg-dbus-proxy", &format!("--fd={}", ecrit.as_raw_fd()), &bus])
        .arg(d.join("bus"))
        .arg("--filter")
        .args(r)
        .process_group(0)
        .spawn()
        .map_err(dit("Messages"))?;
    drop(ecrit);
    let mut lit = File::from(lit);
    lit.read_exact(&mut [0]).map_err(dit("Messages"))?;
    rustix::io::fcntl_setfd(&lit, FdFlags::empty()).map_err(dit("Messages"))?;
    Ok(lit.into())
}

pub fn ouvre(ident: &str) -> R<()> {
    let r = racine()?;
    let place = place(ident)?;
    let (f, n) = lis_installee(&place)?;
    if f.identifiant != ident {
        return Err("Cette appli n'est pas installée.".into());
    }
    let _verrou = verrou(ident, false)?; // bubblewrap prend le relais avec --lock-file
    pause::range(ident);
    let oui = |p: &str| n.accordees.iter().any(|a| a == p);
    let marche = var("XDG_RUNTIME_DIR").map_err(|_| "Aucune session de bureau n'est ouverte.")?;
    let chez = PathBuf::from(var("HOME").map_err(dit("Dossier personnel"))?);
    let donnees = r.join("donnees").join(ident);
    fs::create_dir_all(donnees.join(".config")).map_err(dit(donnees.display()))?;

    // Le dossier par lequel passent les fichiers choisis dans la fenetre « Ouvrir ». Il apparait a la premiere demande de la session.
    let choisis = Path::new(&marche).join("doc/by-app");
    if !choisis.exists() {
        let _ = Command::new("gdbus").args(["call", "--session", "--timeout", "5", "--dest", "org.freedesktop.portal.Documents", "--object-path", "/org/freedesktop/portal/documents", "--method", "org.freedesktop.portal.Documents.GetMountPoint"]).output();
    }
    let (d, info) = instance(Path::new(&marche), &|id| {
        let reseau = if oui("internet") { "\n[Context]\nshared=network;\n" } else { "" };
        format!("[Application]\nname={ident}\n\n[Instance]\ninstance-id={id}\n{reseau}")
    })?;
    let fil = filtre(ident, &d, &info, &marche, oui("camera"))?;

    let mut c = args(&["--unshare-all", "--unshare-user", "--disable-userns", "--die-with-parent", "--new-session", "--hostname", "arc", "--clearenv"]);
    let mut met = |l: &[&str]| c.extend(args(l));
    met(&fond().iter().map(String::as_str).collect::<Vec<_>>());
    for x in ["/etc/fonts", "/etc/alternatives", "/etc/localtime", "/var/cache/fontconfig"] {
        met(&["--ro-bind-try", x, x]);
    }
    let (place, donnees, d) = (place.display().to_string(), donnees.display().to_string(), d.display().to_string());
    met(&["--tmpfs", "/tmp", "--ro-bind", &format!("{place}/contenu"), "/app", "--bind", &donnees, "/maison", "--perms", "0700", "--dir", &marche]);
    met(&["--ro-bind", &format!("{d}/bus"), &format!("{marche}/bus"), "--bind-try", &choisis.join(ident).display().to_string(), &format!("{marche}/doc")]);
    let ecran = var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-0".into());
    met(&["--ro-bind-try", &Path::new(&marche).join(ecran).display().to_string(), &format!("{marche}/wayland-0")]);
    // Le son : la porte « arc » ne sait pas enregistrer, « arc-micro » si. Jamais celle de tout le monde, qui charge des modules.
    met(&["--ro-bind-try", &format!("{marche}/pulse/{}", if oui("micro") { "arc-micro" } else { "arc" }), &format!("{marche}/pulse/native")]);
    if oui("internet") {
        // Un raccourci, pas une copie : l'adresse du serveur de noms change quand tu changes de reseau.
        met(&["--share-net", "--ro-bind-try", "/run/NetworkManager", "/run/NetworkManager", "--symlink", "/run/NetworkManager/resolv.conf", "/etc/resolv.conf"]);
        for x in ["/etc/ssl", "/etc/ca-certificates", "/etc/hosts", "/etc/nsswitch.conf", "/etc/gai.conf", "/etc/services", "/etc/protocols"] {
            met(&["--ro-bind-try", x, x]);
        }
    }
    let mut noms = String::new();
    let reels = dossiers(&chez);
    for p in &n.accordees {
        let (nom, lecture) = dossier(p);
        let Some((_, cle, _)) = DOSSIERS.iter().find(|x| x.0 == nom) else { continue };
        if let Some((_, vrai)) = reels.iter().find(|x| x.0 == *cle) {
            let b = vrai.file_name().unwrap_or_default().to_string_lossy();
            noms += &format!("XDG_{cle}_DIR=\"$HOME/{b}\"\n");
            met(&[if lecture { "--ro-bind" } else { "--bind" }, &vrai.display().to_string(), &format!("/maison/{b}")]);
        }
    }
    // Ses alarmes : un fichier qu'elle ecrit et que le systeme lit (reveils.rs). Rien d'autre ne passe par la.
    if oui("alarmes") {
        let f = r.join("reveils").join(ident);
        if !f.exists() {
            fs::create_dir_all(r.join("reveils")).and_then(|()| File::create(&f)).map_err(dit(f.display()))?;
        }
        met(&["--bind", &f.display().to_string(), "/run/arc/reveils", "--setenv", "ARC_REVEILS", "/run/arc/reveils"]);
    }
    // Sans elle, le processeur dessine : pour une appli simple, c'est plus leger. Un jeu ou une video en a besoin.
    if oui("carte-graphique") {
        met(&["--dev-bind-try", "/dev/dri", "/dev/dri", "--ro-bind-try", "/sys/dev/char", "/sys/dev/char", "--ro-bind-try", "/sys/devices", "/sys/devices", "--ro-bind-try", "/etc/vulkan", "/etc/vulkan"]);
    }
    let (noms, info, filtre_noyau) = (donnee(noms.as_bytes())?, donnee(info.as_bytes())?, donnee(&noyau()?)?);
    // Les boutons rouge, jaune et vert, et les coins ronds choisis dans Parametres.
    met(&["--ro-bind-try", &chez.join(".config/gtk-4.0").display().to_string(), "/maison/.config/gtk-4.0", "--ro-bind-try", "/run/teraoctet/interface.css", "/run/teraoctet/interface.css"]);
    met(&["--ro-bind-data", &noms.as_raw_fd().to_string(), "/maison/.config/user-dirs.dirs", "--ro-bind-data", &info.as_raw_fd().to_string(), "/.flatpak-info"]);

    // Tant qu'elle est ouverte : l'appli ne peut etre ni remplacee ni enlevee, et son identite reste valable.
    let verrou = r.join("verrous").join(ident).display().to_string();
    met(&["--ro-bind", &verrou, "/run/arc/appli", "--lock-file", "/run/arc/appli", "--ro-bind", &format!("{d}/.ref"), "/run/arc/instance", "--lock-file", "/run/arc/instance"]);
    let etat = File::create(format!("{d}/bwrapinfo.json")).map_err(dit("Identité"))?;
    rustix::io::fcntl_setfd(&etat, FdFlags::empty()).map_err(dit("Identité"))?;
    met(&["--info-fd", &etat.as_raw_fd().to_string(), "--sync-fd", &fil.as_raw_fd().to_string(), "--seccomp", &filtre_noyau.as_raw_fd().to_string()]);

    for k in ["LANG", "LANGUAGE", "XCURSOR_THEME", "XCURSOR_SIZE", "XDG_CURRENT_DESKTOP", "XDG_ACTIVATION_TOKEN", "DESKTOP_STARTUP_ID"] {
        if let Ok(v) = var(k) {
            met(&["--setenv", k, &v]);
        }
    }
    for (k, v) in [("HOME", "/maison"), ("PATH", "/app:/usr/bin:/bin"), ("ARC", ident), ("XDG_RUNTIME_DIR", &marche), ("XDG_SESSION_TYPE", "wayland"), ("WAYLAND_DISPLAY", "wayland-0"),
        ("DBUS_SESSION_BUS_ADDRESS", &format!("unix:path={marche}/bus")), ("PULSE_SERVER", &format!("unix:{marche}/pulse/native"))] {
        met(&["--setenv", k, v]);
    }
    met(&["--chdir", "/maison", "--", &format!("/app/{}", f.programme)]);

    // Avec Internet, l'enclos partage le reseau du PC, donc aussi ses prises « abstraites » : le noyau ferme celles qui sont hors de l'enclos.
    Ruleset::default()
        .set_compatibility(CompatLevel::HardRequirement)
        .scope(Scope::AbstractUnixSocket)
        .and_then(|r| r.create())
        .and_then(|r| r.restrict_self())
        .map_err(dit("Isolation"))?;
    Err(format!("bubblewrap : {}", Command::new("bwrap").args(c).exec()))
}
