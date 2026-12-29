//! Les applis X11, dont celles de Windows. Leur serveur (xwayland-satellite) ne démarre que quand la première arrive : sans elles, il ne prend rien.
use std::{
    fs,
    io::{self, Write},
    os::{
        fd::AsRawFd,
        unix::{net::UnixListener, process::CommandExt},
    },
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

use smithay::reexports::calloop::{
    channel::{self, Event},
    generic::Generic,
    Interest, Mode, PostAction, RegistrationToken,
};

use crate::etat::Bureau;

const SERVEUR: &str = "/usr/libexec/xwayland-satellite";

/// Le numéro d'écran est à nous tant que ce fichier porte le numéro de notre processus.
fn reserve(n: u32) -> io::Result<()> {
    let verrou = format!("/tmp/.X{n}-lock");
    if let Ok(t) = fs::read_to_string(&verrou) {
        // Celui d'un serveur mort ne vaut plus rien.
        if t.trim().parse::<u32>().is_ok_and(|p| Path::new(&format!("/proc/{p}")).exists()) {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        fs::remove_file(&verrou)?;
    }
    fs::OpenOptions::new().write(true).create_new(true).open(&verrou)?.write_all(format!("{:>10}\n", std::process::id()).as_bytes())
}

fn prise() -> Option<(u32, UnixListener)> {
    (0..32).find_map(|n| {
        reserve(n).ok()?;
        let chemin = format!("/tmp/.X11-unix/X{n}");
        let _ = fs::remove_file(&chemin);
        UnixListener::bind(&chemin).map(|p| (n, p)).map_err(|e| eprintln!("{chemin} : {e}")).ok()
    })
}

impl Bureau {
    /// Attend la première appli X11.
    pub fn attends_x11(&mut self) {
        if !Path::new(SERVEUR).exists() {
            return;
        }
        let Some((n, prise)) = prise() else { return eprintln!("applis X11 : aucun numéro d'écran libre") };
        let (dis, entend) = channel::channel::<(RegistrationToken, bool)>();
        let ecran = format!(":{n}");
        let nom = ecran.clone();
        let source = self.boucle.insert_source(Generic::new(prise, Interest::READ, Mode::Level), move |_, prise, bureau: &mut Bureau| {
            let fd = prise.as_raw_fd();
            let mut serveur = Command::new(SERVEUR);
            serveur.args([&nom, "-listenfd", &fd.to_string()]).env("WAYLAND_DISPLAY", &bureau.prise);
            // SAFETY : fcntl est permis entre fork et exec. Le serveur garde cette prise ouverte.
            unsafe {
                serveur.pre_exec(move || if libc::fcntl(fd, libc::F_SETFD, 0) < 0 { Err(io::Error::last_os_error()) } else { Ok(()) });
            }
            let depart = Instant::now();
            match serveur.spawn() {
                Ok(mut s) => {
                    println!("applis X11 : le serveur démarre");
                    let (dis, jeton) = (dis.clone(), bureau.jeton_x11.unwrap());
                    std::thread::spawn(move || {
                        let fin = s.wait();
                        eprintln!("applis X11 : le serveur s'est arrêté ({fin:?})");
                        // S'il tombe dès le départ, le relancer ne servirait à rien.
                        let _ = dis.send((jeton, depart.elapsed() > Duration::from_secs(5)));
                    });
                }
                Err(e) => eprintln!("{SERVEUR} : {e}"),
            }
            Ok(PostAction::Disable)
        });
        match source {
            Ok(jeton) => (self.jeton_x11, self.x11) = (Some(jeton), Some(ecran)),
            Err(e) => return eprintln!("applis X11 : {e}"),
        }
        let _ = self.boucle.insert_source(entend, |recu, _, bureau: &mut Bureau| {
            if let Event::Msg((jeton, true)) = recu {
                let _ = bureau.boucle.enable(&jeton);
            }
        });
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn un_numero_d_ecran_ne_sert_qu_une_fois() {
        let n = 4_000 + std::process::id() % 1_000;
        let verrou = format!("/tmp/.X{n}-lock");
        fs::write(&verrou, "4194999\n").unwrap();
        assert!(reserve(n).is_ok(), "le serveur d'avant est mort");
        assert!(reserve(n).is_err(), "le nôtre est vivant");
        fs::remove_file(verrou).unwrap();
    }
}
