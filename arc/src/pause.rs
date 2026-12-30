//! Mettre en pause une appli qu'on ne voit plus.
//!
//! Le bureau lance « arc pause NUMERO » quand toutes ses fenetres sont cachees, et ferme l'entree de cette commande des qu'une fenetre
//! revient : l'appli repart aussitot. Si le bureau s'arrete, son bout de l'entree se ferme aussi : jamais d'appli oubliee en pause.

use crate::paquet::{R, dit};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

/// Le dossier du groupe de processus fait par « arc ouvre ». Rien si ce n'est pas une appli .arc.
pub fn groupe(numero: &str) -> Option<PathBuf> {
    let t = fs::read_to_string(format!("/proc/{numero}/cgroup")).ok()?;
    let g = t.lines().find_map(|l| l.strip_prefix("0::/"))?;
    let nom = g.rsplit('/').next()?;
    (nom.starts_with("app-arc-") && nom.ends_with(".scope")).then(|| Path::new("/sys/fs/cgroup").join(g))
}

/// Range l'appli qui s'ouvre dans un groupe a elle. S'il ne se fait pas, elle s'ouvre quand meme, et n'est jamais mise en pause.
pub fn range(ident: &str) {
    let moi = std::process::id().to_string();
    let nom = format!("app-arc-{ident}-{moi}.scope");
    let fait = Command::new("busctl")
        .args(["--user", "--quiet", "call", "org.freedesktop.systemd1", "/org/freedesktop/systemd1", "org.freedesktop.systemd1.Manager", "StartTransientUnit", "ssa(sv)a(sa(sv))"])
        .args([&nom, "fail", "4", "PIDs", "au", "1", &moi, "Slice", "s", "app.slice", "CollectMode", "s", "inactive-or-failed", "Description", "s", ident, "0"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if !fait {
        return;
    }
    for _ in 0..200 {
        if let Some(g) = groupe("self").filter(|g| g.ends_with(&nom)) {
            // Deja ouverte, et en pause : c'est elle qui va repondre a cette nouvelle ouverture.
            for e in fs::read_dir(g.parent().unwrap_or(&g)).into_iter().flatten().flatten() {
                if e.file_name().to_string_lossy().starts_with(&format!("app-arc-{ident}-")) {
                    let _ = fs::write(e.path().join("cgroup.freeze"), "0");
                }
            }
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

fn reponse(prog: &str, a: &[&str]) -> String {
    Command::new(prog).args(a).env("LC_ALL", "C").stdin(Stdio::null()).stderr(Stdio::null()).output().map(|s| String::from_utf8_lossy(&s.stdout).into_owned()).unwrap_or_default()
}

/// Ce que l'appli a consomme depuis son ouverture.
struct Mesure {
    quand: Instant,
    /// Millioniemes de seconde de calcul.
    calcul: u64,
    /// Octets ecrits dans des fichiers.
    ecrit: u64,
    /// Octets passes par ses connexions Internet.
    reseau: u64,
}

fn mesure(g: &Path) -> Mesure {
    let lis = |p: &str| fs::read_to_string(p).unwrap_or_default();
    let valeur = |t: &str, k: &str| t.split_whitespace().skip_while(|m| *m != k).nth(1).and_then(|v| v.parse().ok()).unwrap_or(0u64);
    let mut prises = HashSet::new();
    let mut ecrit = 0;
    for p in fs::read_to_string(g.join("cgroup.procs")).unwrap_or_default().lines() {
        ecrit += valeur(&lis(&format!("/proc/{p}/io")), "wchar:");
        for f in fs::read_dir(format!("/proc/{p}/fd")).into_iter().flatten().flatten() {
            if let Some(n) = fs::read_link(f.path()).ok().as_ref().and_then(|l| l.to_str()?.strip_prefix("socket:[")?.strip_suffix(']')) {
                prises.insert(n.to_string());
            }
        }
    }
    let mut reseau = 0;
    for l in reponse("ss", &["-tineHO"]).lines() {
        let val = |k: &str| l.split_whitespace().find_map(|m| m.strip_prefix(k));
        if val("ino:").is_some_and(|i| prises.contains(i)) {
            reseau += ["bytes_received:", "bytes_sent:"].iter().filter_map(|k| val(k)?.parse::<u64>().ok()).sum::<u64>();
        }
    }
    Mesure { quand: Instant::now(), calcul: valeur(&fs::read_to_string(g.join("cpu.stat")).unwrap_or_default(), "usage_usec"), ecrit, reseau }
}

/// Ce qu'elle faisait entre deux mesures, si elle travaillait. Au-dessous de ces seuils, elle ne fait que patienter :
/// un dixieme de processeur, 2 Ko ecrits ou echanges par seconde.
fn travail(avant: &Mesure, ici: &Mesure) -> Option<&'static str> {
    let s = (ici.quand - avant.quand).as_secs_f64().max(0.1);
    let par_seconde = |a: u64, b: u64| b.saturating_sub(a) as f64 / s;
    if par_seconde(avant.reseau, ici.reseau) > 2000.0 {
        Some("télécharge")
    } else if par_seconde(avant.calcul, ici.calcul) > 100_000.0 || par_seconde(avant.ecrit, ici.ecrit) > 2000.0 {
        Some("travaille")
    } else {
        None
    }
}

/// Un son qui joue, un micro ou une camera ouverts : pw-cli dit quel client porte l'identifiant de l'appli, et ce qui tourne.
fn son(ident: &str) -> bool {
    let t = reponse("pw-cli", &["info", "all"]);
    let val = |objet: &str, k: &str| objet.lines().find_map(|l| Some(l.trim_start_matches(['*', ' ', '\t']).strip_prefix(k)?.trim_matches('"').to_string()));
    let objets: Vec<(&str, &str)> = t.split("\tid: ").skip(1).filter_map(|o| o.split_once('\n')).collect();
    let a_elle: HashSet<&str> = objets.iter().filter(|(_, o)| val(o, "pipewire.access.portal.app_id = ").as_deref() == Some(ident)).map(|(n, _)| n.trim()).collect();
    objets.iter().any(|(n, o)| val(o, "state: ").as_deref() == Some("running") && (a_elle.contains(n.trim()) || val(o, "client.id = ").is_some_and(|c| a_elle.contains(c.as_str()))))
}

/// Les raisons de la laisser tourner meme quand elle ne fait rien.
fn attendue(ident: &str) -> Option<&'static str> {
    let bus = |a: &[&str]| reponse("busctl", &[&["--user", "call"], a].concat());
    if son(ident) {
        return Some("joue du son, ou se sert du micro ou de la caméra");
    }
    // Un lecteur de musique arrete : la touche « lecture » du clavier doit marcher.
    if bus(&["org.freedesktop.DBus", "/", "org.freedesktop.DBus", "ListNames"]).contains(&format!("\"org.mpris.MediaPlayer2.{ident}")) {
        return Some("attend la touche lecture");
    }
    // Elle a demande au bureau, par le portail Inhibit, de ne pas etre interrompue.
    let gnome = "org.gnome.SessionManager";
    let demandes = bus(&[gnome, "/org/gnome/SessionManager", gnome, "GetInhibitors"]);
    let chez_gnome = demandes.split('"').skip(1).step_by(2).any(|d| bus(&[gnome, d, "org.gnome.SessionManager.Inhibitor", "GetAppId"]).contains(&format!("\"{ident}\"")));
    // Notre bureau repond : s "org.exemple.Une org.exemple.Autre".
    let ici = bus(&["org.freedesktop.impl.portal.desktop.teraoctet", "/org/freedesktop/portal/desktop", "org.teraoctet.Bureau", "Occupees"]);
    (chez_gnome || ici.split(['"', ' ', '\n']).any(|a| a == ident)).then_some("a demandé à continuer")
}

/// Attend au plus ce nombre de secondes (toujours, si rien). Vrai : le bureau a ferme notre entree, l'appli doit tourner.
fn rappelee(secondes: Option<i32>) -> bool {
    let mut p = libc::pollfd { fd: 0, events: libc::POLLIN, revents: 0 };
    // SAFETY : « p » vit pendant tout l'appel, et il n'y en a qu'un.
    unsafe { libc::poll(&mut p, 1, secondes.map_or(-1, |s| s * 1000)) != 0 }
}

pub fn pause(numero: &str) -> R<()> {
    let g = groupe(numero).ok_or("Ce n'est pas une appli .arc ouverte.")?;
    let nom = g.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let ident = nom.trim_start_matches("app-arc-").rsplit_once('-').map_or("", |x| x.0);
    // Tues par un signal, nous laisserions l'appli en pause. La fin du bureau ferme notre entree : elle suffit pour nous arreter.
    for s in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
        // SAFETY : ignorer un signal n'appelle aucun code a nous.
        unsafe { libc::signal(s, libc::SIG_IGN) };
    }
    let (mut avant, mut attente, mut dite) = (mesure(&g), 10, "");
    loop {
        if rappelee(Some(attente)) || !g.exists() {
            return Ok(());
        }
        let ici = mesure(&g);
        match travail(&avant, &ici).or_else(|| attendue(ident)) {
            Some(raison) if raison == dite => {}
            Some(raison) => {
                println!("{ident} {raison}");
                dite = raison;
            }
            None if rappelee(Some(0)) => return Ok(()),
            None => break,
        }
        // Occupee pour longtemps, comme une musique : on regarde de moins en moins souvent.
        (avant, attente) = (mesure(&g), (attente * 2).min(60));
    }
    let gele = g.join("cgroup.freeze");
    fs::write(&gele, "1").map_err(dit("Pause"))?;
    println!("{ident} est en pause");
    rappelee(None);
    let _ = fs::write(&gele, "0"); // fermee pendant sa pause : il n'y a plus rien a reveiller
    Ok(())
}
