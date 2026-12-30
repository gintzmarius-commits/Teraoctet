//! Les alarmes des applis. L'appli ecrit ses heures dans son fichier (applis/commun/src/reveils.rs), puis peut se fermer : le systeme les garde.
//!
//! Rien ne tourne en attendant. systemd relance « arc reveils » quand un de ces fichiers change, a l'ouverture de la session, et a l'heure
//! de la prochaine alarme. « arc sonne » ne vit que le temps de sonner.

use crate::installe::{lis_installee, place, racine};
use crate::paquet::{R, dit};
use crate::quand::{Quand, lis};
use crate::temps::{maintenant, moment};
use std::fs::{self, File};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, UNIX_EPOCH};

/// Au-dela, une alarme ne sonne plus : elle est annoncee comme manquee.
const RETARD: i64 = 120;
const DUREE: Duration = Duration::from_secs(300);
const ENCORE: i64 = 300;
/// Une appli ne peut pas en demander des milliers.
const MAX: usize = 100;
const SON: &str = "/usr/share/sounds/teraoctet/alarme.wav";
const MINUTERIE: &str = "teraoctet-reveil";

fn systemctl(a: &[&str]) {
    let _ = Command::new("systemctl").args(["--user", "--quiet"]).args(a).stdout(Stdio::null()).stderr(Stdio::null()).status();
}

/// Dans un service a lui : « arc reveils » se termine tout de suite. Les mots de l'appli y sont des mots, jamais une commande.
fn service(options: &[String], commande: &[&str]) -> bool {
    Command::new("systemd-run")
        .args(["--user", "--quiet", "--collect", "--expand-environment=no"])
        .args(options)
        .arg("--")
        .args(commande)
        .stdout(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

struct Une {
    ident: String,
    quand: Quand,
    titre: String,
    /// Avant cet instant, elle n'existait pas : une alarme de 7 h creee a 10 h n'est pas en retard.
    depuis: i64,
}

fn demandees() -> R<Vec<Une>> {
    let d = racine()?.join("reveils");
    let mut l = vec![];
    for e in fs::read_dir(&d).into_iter().flatten().flatten() {
        let ident = e.file_name().to_string_lossy().into_owned();
        // Seulement une appli installee, et a qui tu as accorde cette permission.
        let permis = place(&ident).ok().and_then(|p| lis_installee(&p).ok()).is_some_and(|(_, n)| n.accordees.iter().any(|a| a == "alarmes"));
        let Some(t) = fs::read_to_string(e.path()).ok().filter(|_| permis) else { continue };
        let ecrit = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64);
        l.extend(lis(&t).into_iter().take(MAX).map(|r| Une { ident: ident.clone(), quand: r.quand, titre: r.titre, depuis: ecrit - 5 }));
    }
    Ok(l)
}

/// Ce que l'etat retient entre deux passages : l'heure du dernier, puis les « encore 5 minutes ».
fn etat() -> R<(i64, Vec<Une>)> {
    let t = fs::read_to_string(racine()?.join("reveils-etat")).unwrap_or_default();
    let mut l = t.lines();
    let ici = maintenant() as i64;
    // Une horloge remise a l'heure en arriere ne doit pas faire taire les suivantes.
    let vu = l.next().and_then(|x| x.parse().ok()).unwrap_or(ici).min(ici);
    let encore = l
        .filter_map(|x| {
            let (ident, r) = x.split_once('\t')?;
            let r = lis(r).pop()?;
            Some(Une { ident: ident.into(), quand: r.quand, titre: r.titre, depuis: 0 })
        })
        .collect();
    Ok((vu, encore))
}

fn range(vu: i64, encore: &[Une]) -> R<()> {
    let mut t = format!("{vu}\n");
    for u in encore {
        if let Quand::Le(q) = u.quand {
            t += &format!("{}\tencore\t{q}\t{}\n", u.ident, u.titre);
        }
    }
    let f = racine()?.join("reveils-etat");
    fs::write(&f, t).map_err(dit(f.display()))
}

/// Un seul a la fois touche a l'etat.
fn tour() -> R<File> {
    let d = racine()?;
    fs::create_dir_all(d.join("reveils")).map_err(dit(d.display()))?;
    let f = File::create(d.join("reveils-tour")).map_err(dit("Alarmes"))?;
    rustix::fs::flock(&f, rustix::fs::FlockOperation::LockExclusive).map_err(dit("Alarmes"))?;
    Ok(f)
}

/// Fait sonner ce qui est arrive a l'heure, puis prevoit la suite.
pub fn reveils() -> R<()> {
    let _tour = tour()?;
    let ici = maintenant() as i64;
    let (vu, encore) = etat()?;
    let demandees = demandees()?;
    for u in demandees.iter().chain(&encore) {
        let Some(q) = u.quand.apres(vu.max(u.depuis)).filter(|q| *q <= ici) else { continue };
        let m = moment(q);
        let heure = format!("{:02}:{:02}", m.heure, m.minute);
        let quoi = if ici - q > RETARD { "manquee" } else { "sonne" };
        if !service(&[], &["/usr/bin/arc", quoi, &u.ident, &heure, &u.titre]) {
            eprintln!("L'alarme de {heure} n'a pas pu sonner.");
        }
    }
    let encore: Vec<Une> = encore.into_iter().filter(|u| u.quand.apres(ici).is_some()).collect();
    range(ici, &encore)?;

    systemctl(&["stop", &format!("{MINUTERIE}-*.timer")]);
    if let Some(q) = demandees.iter().chain(&encore).filter_map(|u| u.quand.apres(ici)).min() {
        // Le PC en veille se reveille pour elle, s'il sait le faire.
        let prevoit = |veille: bool| {
            let mut o = vec![format!("--unit={MINUTERIE}-{q}-{}", std::process::id()), format!("--on-calendar=@{q}"), "--timer-property=AccuracySec=100ms".into(), "--timer-property=RemainAfterElapse=no".into()];
            if veille {
                o.push("--timer-property=WakeSystem=yes".into());
            }
            service(&o, &["/usr/bin/systemctl", "--user", "--no-block", "start", "teraoctet-reveils.service"])
        };
        if !prevoit(true) && !prevoit(false) {
            return Err("La prochaine alarme n'a pas pu être prévue.".into());
        }
    }
    Ok(())
}

fn annonce(ident: &str, titre: &str, corps: &str, plus: &[&str]) -> R<Child> {
    let (f, _) = lis_installee(&place(ident)?)?;
    let titre = if titre.trim().is_empty() { &f.nom } else { titre };
    let simple = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    Command::new("notify-send")
        .args([&format!("--app-name={}", f.nom), &format!("--hint=string:desktop-entry:{ident}")])
        .args(plus)
        .args(["--", titre, &simple(corps)])
        .stdout(Stdio::piped())
        .spawn()
        .map_err(dit("Notification"))
}

pub fn manquee(ident: &str, heure: &str, titre: &str) -> R<()> {
    annonce(ident, titre, &format!("Alarme manquée à {heure}"), &[])?.wait().map_err(dit("Notification"))?;
    Ok(())
}

/// Sonne jusqu'a ta reponse, cinq minutes au plus.
pub fn sonne(ident: &str, heure: &str, titre: &str) -> R<()> {
    let fini = Arc::new(AtomicBool::new(false));
    let son = {
        let fini = fini.clone();
        std::thread::spawn(move || {
            while !fini.load(Ordering::Relaxed) {
                let debut = Instant::now();
                let Ok(mut p) = Command::new("pw-play").arg(SON).spawn() else { return };
                while !fini.load(Ordering::Relaxed) && matches!(p.try_wait(), Ok(None)) {
                    std::thread::sleep(Duration::from_millis(50));
                }
                let _ = p.kill();
                let _ = p.wait();
                if debut.elapsed() < Duration::from_secs(1) {
                    std::thread::sleep(Duration::from_secs(1)); // pas de haut-parleur : inutile d'insister
                }
            }
        })
    };
    // Le bureau reconnait une alarme a cet indice : un toucher l'arrete meme sur l'ecran verrouille.
    let a = annonce(ident, titre, heure, &["--urgency=critical", "--hint=boolean:x-teraoctet-reveil:true", "--action=stop=Arrêter", "--action=encore=Encore 5 min", "--wait"]);
    let mut a = a.inspect_err(|_| fini.store(true, Ordering::Relaxed))?;
    let debut = Instant::now();
    while matches!(a.try_wait(), Ok(None)) && debut.elapsed() < DUREE {
        std::thread::sleep(Duration::from_millis(50));
    }
    let seule = matches!(a.try_wait(), Ok(None));
    if seule {
        // SAFETY : un signal a notre propre enfant, encore la. A celui-ci, notify-send retire la notification.
        unsafe { libc::kill(a.id() as i32, libc::SIGINT) };
    }
    fini.store(true, Ordering::Relaxed);
    let _ = son.join();
    let reponse = a.wait_with_output().map(|s| String::from_utf8_lossy(&s.stdout).trim().to_string()).unwrap_or_default();
    if seule {
        return manquee(ident, heure, titre);
    }
    if reponse == "encore" {
        {
            let _tour = tour()?;
            let (vu, mut l) = etat()?;
            l.push(Une { ident: ident.into(), quand: Quand::Le(maintenant() as i64 + ENCORE), titre: titre.into(), depuis: 0 });
            range(vu, &l)?;
        }
        return reveils();
    }
    Ok(())
}
