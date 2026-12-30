//! Les réglages rapides : la capsule en haut à droite, le panneau qui en sort, et l'indicateur des touches de volume et de luminosité.
//! Un seul fil parle au système. Il dort tant qu'on ne lui demande rien et que le noyau n'annonce rien.
use std::{
    ffi::CString,
    fmt::Write as _,
    io::Write as _,
    os::{
        fd::{AsFd, AsRawFd, FromRawFd, OwnedFd},
        unix::ffi::OsStringExt,
    },
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc::{self, RecvTimeoutError},
    time::Duration,
};

use smithay::{
    backend::renderer::gles::GlesRenderer,
    input::keyboard::{keysyms, Keysym},
    reexports::calloop::{channel, generic::{Generic, NoIoDrop}, Interest, LoopHandle, Mode, PostAction},
    utils::{Logical, Point, Rectangle, Size},
};

use crate::{
    anim::{lisse, Ressort, ACCUEIL, OUVRE, UI},
    dessin::{xml, Dessin, Morceau, Pinceau, Tuile},
    dock::c,
    etat::Bureau,
    loupe::curseur,
    notifs::{icone, tient, Notifs},
    pointeurs::Pointeurs,
    repos::{dans, nombre, Delais, MARCHE},
};

pub type Cadre = Rectangle<f64, Logical>;

// Les mêmes mesures que le panneau actuel (feuille.css).
pub const LARGE: f64 = 372.0;
const BORD: f64 = 18.0;
const TUILE: f64 = 60.0;
const ECART: f64 = 10.0;
const BARRE: f64 = 44.0;
/// L'icône d'un curseur, et l'espace qui la suit.
const SIGNE: f64 = 32.0;
pub const BLEU: u32 = 0x1b66f5;
const TOURNE: &str = "org.gnome.settings-daemon.peripherals.touchscreen";
/// En dessous, l'écran serait noir.
const LUEUR: f64 = 0.05;

// Les traits de icones.py, sur 24 de côté.
const WIFI: &str = "M3 9.5a13 13 0 0 1 18 0M6.2 13a8.5 8.5 0 0 1 11.6 0M9.5 16.5a4 4 0 0 1 5 0";
const FIL: &str = "M12 3.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17zM3.5 12h17M12 3.5c5 5 5 12 0 17M12 3.5c-5 5-5 12 0 17";
const BLUETOOTH: &str = "M7 8l10 8-5 4V4l5 4L7 16";
const REGLAGES: &str = "M4 7.500h9M17.500 7.500H20M4 16.500h2.500M11 16.500h9M15.250 5.250a2.250 2.250 0 1 0 0 4.500 2.250 2.250 0 0 0 0-4.500zM8.750 14.250a2.250 2.250 0 1 0 0 4.500 2.250 2.250 0 0 0 0-4.500z";
const SILENCE: &str = "M6 16.500V11a6 6 0 0 1 12 0v5.500l1.500 1.500h-15zM10 20.500h4M4 4l16 16";
const CADENAS: &str = "M6.500 11h11a1.500 1.500 0 0 1 1.500 1.500v6a1.500 1.500 0 0 1-1.500 1.500h-11A1.500 1.500 0 0 1 5 18.500v-6A1.500 1.500 0 0 1 6.500 11zM8 11V8a4 4 0 0 1 8 0v3";
const LUNE: &str = "M19.500 14.500A8 8 0 0 1 9.500 4.500a8 8 0 1 0 10 10z";
const ROTATION: &str = "M5 9.500A7.500 7.500 0 0 1 18.500 8M19 4v4.500h-4.500M19 14.500A7.500 7.500 0 0 1 5.500 16M5 20v-4.500h4.500";
const SOLEIL: &str = "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 3v1.500M12 19.500V21M3 12h1.500M19.500 12H21M5.600 5.600l1 1M17.400 17.400l1 1M18.400 5.600l-1 1M6.600 17.400l-1 1";
const SON: &str = "M4 9.500v5h3.500L12 18.500v-13L7.500 9.500zM15.500 9a4.500 4.500 0 0 1 0 6M18 6.500a8 8 0 0 1 0 11";
const MUET: &str = "M4 9.500v5h3.500L12 18.500v-13L7.500 9.500zM16 9.500l5 5M21 9.500l-5 5";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Quoi {
    Son,
    Lumiere,
}

/// « Confort des yeux » : des couleurs plus chaudes, de telle heure à telle heure.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct Nuit {
    voulue: bool,
    kelvins: f64,
    de: f64,
    a: f64,
}

/// La lumière du jour, en kelvins : l'écran comme il est.
const JOUR: f64 = 6500.0;

impl Nuit {
    /// La couleur de l'écran à cette heure. Elle change pendant une heure avant chaque bord, comme sous GNOME.
    fn kelvins(&self, heure: f64) -> f64 {
        let (depuis, longue) = ((heure - self.de).rem_euclid(24.0), (self.a - self.de).rem_euclid(24.0));
        let part = if depuis < longue { (longue - depuis).min(1.0) } else { (depuis - 23.0).max(0.0) };
        JOUR + (self.kelvins - JOUR) * if self.voulue { part } else { 0.0 }
    }
}

/// Ce qu'il reste du rouge, du vert et du bleu à cette température. D'après la courbe de Tanner Helland.
pub fn teinte(kelvins: u32) -> [f64; 3] {
    let brut = |k: f64| (99.470_802_586_1 * (k / 100.0).ln() - 161.119_568_166_1, 138.517_731_223_1 * (k / 100.0 - 10.0).ln() - 305.044_792_730_7);
    let ((v, b), (v0, b0)) = (brut((kelvins as f64).max(1500.0)), brut(JOUR));
    [1.0, (v / v0).clamp(0.0, 1.0), (b / b0).clamp(0.0, 1.0)]
}

/// Ce que le fil sait du PC. `None` : ce PC n'en a pas.
#[derive(Clone, PartialEq, Debug, Default)]
struct Valeurs {
    wifi: Option<bool>,
    /// Relié par le Wi-Fi, par un câble, et le nom du réseau.
    sans_fil: bool,
    fil: bool,
    nom: String,
    bluetooth: Option<bool>,
    son: Option<f64>,
    muet: bool,
    lumiere: Option<f64>,
    /// Le pourcentage, et si le PC est branché.
    batterie: Option<(u8, bool)>,
    sombre: bool,
    /// « Silence » : les notifications vont dans la liste sans s'afficher.
    silence: bool,
    nuit: Nuit,
    /// La tablette ne tourne plus avec la main.
    fixe: bool,
    /// On a le droit de verrouiller.
    cle: bool,
    sans_mot_de_passe: bool,
    /// La disposition choisie dans Paramètres : « fr » ou « fr+oss ». Vide : celle de l'installation.
    clavier: String,
    delais: Delais,
    /// Combien de fois la loupe grossit, si elle est allumée, et la taille de la flèche.
    loupe: (bool, f64),
    /// Le lecteur d'écran (lecteur.rs) est voulu.
    lecteur: bool,
    fleche: f64,
    pointeurs: Pointeurs,
    /// Ce que fait le bouton du PC : « suspend », « interactive » ou « nothing ».
    bouton: String,
}

enum Ordre {
    /// Le noyau annonce un changement.
    Lis,
    /// Un réglage a changé.
    Relis,
    Ouvert(bool),
    Wifi(bool),
    Bluetooth(bool),
    Regle(Quoi, f64),
    Pas(Quoi, f64),
    Muet,
    Silence(bool),
    Nuit(bool),
    Fixe(bool),
    Loupe(bool, f64),
    Lecteur(bool),
}

impl Ordre {
    /// Un curseur envoie une valeur par mouvement : seule la dernière compte.
    fn remplace(&self, autre: &Self) -> bool {
        matches!((self, autre), (Ordre::Lis, Ordre::Lis)) || matches!((self, autre), (Ordre::Regle(a, _), Ordre::Regle(b, _)) if a == b)
    }
}

// --- Le fil ---

fn lu(chemin: impl AsRef<Path>) -> String {
    std::fs::read_to_string(chemin).unwrap_or_default().trim().to_string()
}

fn dossiers(chemin: &str) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(chemin).into_iter().flatten().flatten().map(|d| d.path())
}

pub fn dit(commande: &str, mots: &[&str]) -> String {
    match Command::new(commande).args(mots).env("LC_ALL", "C").output() {
        Ok(r) => String::from_utf8_lossy(&r.stdout).into_owned(),
        Err(e) => {
            eprintln!("{commande} : {e}");
            String::new()
        }
    }
}

/// L'écran peut se verrouiller : nous sommes seuls à l'écran, et rien ne l'interdit (la clé USB d'essai, elle, l'interdit).
pub fn verrou_permis() -> bool {
    std::env::args().any(|a| a == "--seul") && dit("gsettings", &["get", "org.gnome.desktop.lockdown", "disable-lock-screen"]).trim() == "false"
}

/// Une clé USB s'ouvre toute seule, sauf si on l'a refusé.
pub fn monte_seul() -> bool {
    dit("gsettings", &["get", "org.gnome.desktop.media-handling", "automount"]).trim() != "false"
}

/// Le réglage « Verrouiller l'écran » de Paramètres.
pub fn verrou_en_veille() -> bool {
    verrou_permis() && dit("gsettings", &["get", "org.gnome.desktop.screensaver", "lock-enabled"]).trim() == "true"
}

/// Le nom du Wi-Fi relié, dans la réponse de nmcli : « wifi:connected:Ma\:Box ».
fn reseau(texte: &str) -> String {
    texte
        .lines()
        .filter_map(|l| {
            let mut m = l.splitn(3, ':');
            let (genre, etat, nom) = (m.next()?, m.next()?, m.next()?);
            (genre == "wifi" && etat.starts_with("connected")).then(|| nom.replace("\\:", ":").replace("\\\\", "\\"))
        })
        .next()
        .unwrap_or_default()
}

/// La première disposition de « [('xkb', 'fr+oss'), ('ibus', 'mozc')] ».
fn disposition(texte: &str) -> String {
    texte.split("('xkb', '").nth(1).and_then(|t| t.split('\'').next()).unwrap_or_default().to_string()
}

/// « Volume: 0.40 [MUTED] »
fn volume(texte: &str) -> (Option<f64>, bool) {
    (texte.split_whitespace().nth(1).and_then(|v| v.parse().ok()), texte.contains("[MUTED]"))
}

/// L'éclairage de l'écran : son nom, sa valeur et son maximum.
fn eclairage() -> Option<(String, f64, f64)> {
    let d = dossiers("/sys/class/backlight").next()?;
    let max = lu(d.join("max_brightness")).parse().ok().filter(|m| *m > 0.0)?;
    Some((d.file_name()?.to_str()?.to_string(), lu(d.join("brightness")).parse().ok()?, max))
}

impl Valeurs {
    /// Ce que le noyau sait : quelques petits fichiers à lire.
    fn noyau(&mut self) {
        let ondes = |genre: &str| dossiers("/sys/class/rfkill").filter(|d| lu(d.join("type")) == genre).map(|d| lu(d.join("soft")) == "0" && lu(d.join("hard")) == "0").reduce(|a, b| a || b);
        self.wifi = ondes("wlan");
        self.bluetooth = ondes("bluetooth");
        let relie = |ondes: bool| dossiers("/sys/class/net").any(|d| d.join("device").exists() && d.join("phy80211").exists() == ondes && lu(d.join("operstate")) == "up");
        self.sans_fil = relie(true);
        self.fil = relie(false);
        self.lumiere = eclairage().map(|(_, v, max)| v / max);
        self.batterie = dossiers("/sys/class/power_supply")
            .find(|d| lu(d.join("type")) == "Battery" && lu(d.join("scope")) != "Device")
            .and_then(|d| Some((lu(d.join("capacity")).parse().ok()?, lu(d.join("status")) != "Discharging")));
    }

    fn services(&mut self) {
        self.nom = reseau(&dit("nmcli", &["-t", "-f", "TYPE,STATE,CONNECTION", "device"]));
        self.silence = dit("gsettings", &["get", "org.gnome.desktop.notifications", "show-banners"]).contains("false");
        self.clavier = disposition(&dit("gsettings", &["get", "org.gnome.desktop.input-sources", "sources"]));
        self.cle = verrou_permis();
        self.sans_mot_de_passe = dit("passwd", &["-S"]).split_whitespace().nth(1) == Some("NP");
        self.sombre = dit("gsettings", &["get", "org.gnome.desktop.interface", "color-scheme"]).contains("dark");
        let couleur = dit("gsettings", &["list-recursively", "org.gnome.settings-daemon.plugins.color"]);
        let heure = |cle: &str, sinon: f64| dans(&couleur, cle).parse().unwrap_or(sinon);
        self.nuit = Nuit {
            voulue: dans(&couleur, "night-light-enabled") == "true",
            kelvins: (nombre(dans(&couleur, "night-light-temperature")) as f64).clamp(1700.0, 4700.0),
            de: heure("night-light-schedule-from", 20.0),
            a: heure("night-light-schedule-to", 6.0),
        };
        self.fixe = dit("gsettings", &["get", TOURNE, "orientation-lock"]).trim() == "true";
        let aides = dit("gsettings", &["list-recursively", "org.gnome.desktop.a11y.applications"]);
        self.lecteur = dans(&aides, "screen-reader-enabled") == "true";
        let loupe = dans(&aides, "screen-magnifier-enabled") == "true";
        self.loupe = (loupe, dit("gsettings", &["get", "org.gnome.desktop.a11y.magnifier", "mag-factor"]).trim().parse().unwrap_or(2.0_f64).clamp(1.0, 10.0));
        self.fleche = curseur(nombre(&dit("gsettings", &["get", "org.gnome.desktop.interface", "cursor-size"])));
        let [souris, pave, touches] = ["mouse", "touchpad", "keyboard"].map(|quoi| dit("gsettings", &["list-recursively", &format!("org.gnome.desktop.peripherals.{quoi}")]));
        self.pointeurs = Pointeurs::lis(&souris, &pave, &touches);
        let energie = dit("gsettings", &["list-recursively", "org.gnome.settings-daemon.plugins.power"]);
        let ecran = dit("gsettings", &["list-recursively", "org.gnome.desktop.screensaver"]);
        let veille = |quand: &str| if dans(&energie, &format!("sleep-inactive-{quand}-type")) == "'suspend'" { nombre(dans(&energie, &format!("sleep-inactive-{quand}-timeout"))) } else { 0 };
        self.delais = Delais {
            ecran: nombre(&dit("gsettings", &["get", "org.gnome.desktop.session", "idle-delay"])),
            verrou: (self.cle && dans(&ecran, "lock-enabled") == "true").then(|| nombre(dans(&ecran, "lock-delay"))),
            veille_batterie: veille("battery"),
            veille_secteur: veille("ac"),
        };
        self.bouton = dans(&energie, "power-button-action").trim_matches('\'').into();
        self.ecoute();
    }

    fn ecoute(&mut self) {
        (self.son, self.muet) = volume(&dit("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]));
    }

    fn regle(&mut self, quoi: Quoi, v: f64) {
        match quoi {
            Quoi::Son => {
                if self.muet {
                    dit("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "0"]);
                }
                dit("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{:.3}", v.clamp(0.0, 1.0))]);
                self.ecoute();
            }
            Quoi::Lumiere => {
                let Some((nom, _, max)) = eclairage() else { return };
                let v = (v.clamp(LUEUR, 1.0) * max).round();
                dit("busctl", &["call", "org.freedesktop.login1", "/org/freedesktop/login1/session/auto", "org.freedesktop.login1.Session", "SetBrightness", "ssu", "backlight", &nom, &format!("{v}")]);
                self.lumiere = eclairage().map(|(_, v, max)| v / max);
            }
        }
    }
}

fn travaille(ordres: mpsc::Receiver<Ordre>, retour: channel::Sender<Valeurs>) {
    let (mut v, mut ouvert, mut attentes) = (Valeurs::default(), false, 0);
    v.noyau();
    v.services();
    while retour.send(v.clone()).is_ok() {
        // Panneau ouvert, le nom du réseau et le volume peuvent changer sous nos yeux.
        // À l'ouverture de la session, le son arrive après nous : on le redemande, sinon sa barre surgirait dans le panneau.
        let premier = if ouvert || v.son.is_none() && attentes < 15 { ordres.recv_timeout(Duration::from_secs(2)) } else { ordres.recv().map_err(|_| RecvTimeoutError::Disconnected) };
        let premier = match premier {
            Ok(o) => o,
            Err(RecvTimeoutError::Timeout) if ouvert => Ordre::Ouvert(true),
            Err(RecvTimeoutError::Timeout) => {
                attentes += 1;
                Ordre::Relis
            }
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let file: Vec<Ordre> = std::iter::once(premier).chain(ordres.try_iter()).collect();
        for (i, o) in file.iter().enumerate() {
            if file[i + 1..].iter().any(|n| n.remplace(o)) {
                continue;
            }
            match *o {
                Ordre::Lis => v.noyau(),
                Ordre::Relis => v.services(),
                Ordre::Ouvert(oui) => {
                    ouvert = oui;
                    if oui {
                        v.noyau();
                        v.services();
                    }
                }
                Ordre::Wifi(oui) => {
                    dit("nmcli", &["radio", "wifi", if oui { "on" } else { "off" }]);
                    v.noyau();
                }
                Ordre::Bluetooth(oui) => {
                    // struct rfkill_event : toutes les puces (op 3) Bluetooth (type 2), coupées ou non.
                    if let Err(e) = std::fs::OpenOptions::new().write(true).open("/dev/rfkill").and_then(|mut f| f.write_all(&[0, 0, 0, 0, 2, 3, !oui as u8, 0])) {
                        eprintln!("Bluetooth : {e}");
                    }
                    v.noyau();
                }
                Ordre::Regle(quoi, x) => v.regle(quoi, x),
                Ordre::Pas(quoi, pas) => {
                    if quoi == Quoi::Son {
                        v.ecoute();
                    }
                    if let Some(x) = match quoi { Quoi::Son => v.son, Quoi::Lumiere => v.lumiere } {
                        v.regle(quoi, x + pas);
                    }
                }
                Ordre::Silence(oui) => {
                    dit("gsettings", &["set", "org.gnome.desktop.notifications", "show-banners", if oui { "false" } else { "true" }]);
                    v.silence = oui;
                }
                Ordre::Nuit(oui) => {
                    dit("gsettings", &["set", "org.gnome.settings-daemon.plugins.color", "night-light-enabled", if oui { "true" } else { "false" }]);
                    v.nuit.voulue = oui;
                }
                Ordre::Fixe(oui) => {
                    dit("gsettings", &["set", TOURNE, "orientation-lock", if oui { "true" } else { "false" }]);
                    v.fixe = oui;
                }
                Ordre::Loupe(oui, fois) => {
                    dit("gsettings", &["set", "org.gnome.desktop.a11y.magnifier", "mag-factor", &fois.to_string()]);
                    dit("gsettings", &["set", "org.gnome.desktop.a11y.applications", "screen-magnifier-enabled", if oui { "true" } else { "false" }]);
                    v.loupe = (oui, fois);
                }
                Ordre::Lecteur(oui) => {
                    dit("gsettings", &["set", "org.gnome.desktop.a11y.applications", "screen-reader-enabled", if oui { "true" } else { "false" }]);
                    v.lecteur = oui;
                }
                Ordre::Muet => {
                    dit("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"]);
                    v.ecoute();
                }
            }
        }
    }
}

/// dconf remplace son fichier à chaque réglage changé, dans Paramètres ou ailleurs.
pub fn dossier_dconf() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")).join("dconf")
}

fn dconf() -> std::io::Result<OwnedFd> {
    let dossier = dossier_dconf();
    let _ = std::fs::create_dir_all(&dossier);
    let dossier = CString::new(dossier.into_os_string().into_vec())?;
    // SAFETY : un descripteur tout neuf, à nous seuls ; le chemin vit pendant l'appel.
    unsafe {
        let fd = libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC);
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let fd = OwnedFd::from_raw_fd(fd);
        if libc::inotify_add_watch(fd.as_raw_fd(), dossier.as_ptr(), libc::IN_MOVED_TO | libc::IN_CLOSE_WRITE) < 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(fd)
    }
}

/// Le noyau prévient quand un câble, le Wi-Fi, la batterie ou la luminosité changent.
fn annonces(famille: i32, groupes: u32) -> std::io::Result<OwnedFd> {
    // SAFETY : un descripteur tout neuf, à nous seuls, et une adresse de la bonne taille.
    unsafe {
        let fd = libc::socket(libc::AF_NETLINK, libc::SOCK_RAW | libc::SOCK_CLOEXEC | libc::SOCK_NONBLOCK, famille);
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let fd = OwnedFd::from_raw_fd(fd);
        let mut a: libc::sockaddr_nl = std::mem::zeroed();
        a.nl_family = libc::AF_NETLINK as u16;
        a.nl_groups = groupes;
        if libc::bind(fd.as_raw_fd(), std::ptr::from_ref(&a).cast(), std::mem::size_of::<libc::sockaddr_nl>() as u32) < 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(fd)
    }
}

// --- Ce qu'on voit ---

#[derive(Clone, Copy, PartialEq, Debug)]
enum Genre {
    Reseau,
    Bluetooth,
    Nuit,
    Silence,
    Rotation,
    Verrou,
    Parametres,
    Eteindre,
}

/// Là où le clavier s'arrête dans le panneau.
struct Arret {
    z: Cadre,
    rayon: f64,
    /// L'endroit qu'« Entrée » touche.
    ou: Point<f64, Logical>,
    /// Ce qu'en dit le lecteur d'écran.
    mots: String,
    curseur: Option<Quoi>,
}

/// Ce que la souris ou le doigt tient.
#[derive(Clone, PartialEq)]
enum Appui {
    Rien,
    Muet,
    Curseur(Quoi),
    /// Une tuile, et si c'est son rond : lui allume ou éteint, le reste ouvre la page.
    Tuile(Genre, bool),
    /// Une notification de la liste, ou toutes.
    Rangee(u32),
    Efface,
    /// La bannière : d'où le doigt est parti, et ce qu'il fera s'il ne glisse pas.
    Banniere(Point<f64, Logical>, u32, String),
}

struct Plan {
    panneau: Cadre,
    tuiles: Vec<(Genre, Cadre)>,
    /// L'icône et la barre, ensemble.
    curseurs: Vec<(Quoi, Cadre)>,
    /// La ligne « Notifications », puis les rangées.
    entete: Cadre,
    rangees: Vec<(u32, Cadre)>,
}

pub struct Couleurs {
    pub blanc: u32,
    pub encre: u32,
    pub encre2: u32,
    pub creux: u32,
    pub creux2: u32,
    pub puce: u32,
}

pub struct Rapides {
    pub notifs: Notifs,
    /// Sans autre bureau dessous : éteindre le PC est notre travail.
    seul: bool,
    v: Valeurs,
    ordres: mpsc::Sender<Ordre>,
    ouvre: Ressort,
    appui: Option<Appui>,
    /// L'arrêt où est le clavier.
    choix: Option<usize>,
    /// L'indicateur : ce qu'il montre, s'il est là, et les secondes qu'il lui reste.
    montre: Quoi,
    vu: Ressort,
    reste: f64,
    /// La touche tenue : ce qu'elle règle, de combien, et le temps avant le prochain cran.
    tenue: Option<(Quoi, f64, f64)>,
    /// La couleur de l'écran en ce moment, et si une carte graphique sait la changer.
    chaud: Ressort,
    pub chauffable: bool,
    /// Le PC est replié : on peut bloquer la rotation.
    pub tablette: bool,
    signes: Option<Dessin>,
    /// La barre est blanche, au-dessus d'une fenêtre agrandie (barre.rs).
    pub claire: bool,
    panneau: Option<Dessin>,
    soleil: Option<Dessin>,
    son: Option<Dessin>,
}

pub fn cadre(x: f64, y: f64, l: f64, h: f64) -> Cadre {
    Rectangle::new((x, y).into(), (l, h).into())
}

pub fn hex(c: u32) -> String {
    format!("#{c:06x}")
}

pub fn trait_(d: &str, x: f64, y: f64, cote: f64, couleur: &str, opacite: f64) -> String {
    format!(r#"<path transform="translate({x} {y}) scale({})" d="{d}" fill="none" stroke="{couleur}" stroke-opacity="{opacite}" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#, cote / 24.0)
}

/// Un panneau qui sort de la capsule : où va chaque morceau, l'échelle et la transparence.
fn sort(z: Cadre, v: f64) -> (impl Fn(Cadre) -> Cadre, f64, f64) {
    let (e, x, y) = (0.7 + 0.3 * v, z.loc.x + z.size.w * 0.88, z.loc.y);
    (move |q: Cadre| cadre(x + (q.loc.x - x) * e, y + (q.loc.y - y) * e - 26.0 * (1.0 - v), q.size.w * e, q.size.h * e), e, lisse(v, 0.0, 0.55))
}

/// Le tour bleu de ce que le clavier a choisi.
pub fn anneau(z: Cadre, rayon: f64) -> String {
    format!(r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="none" stroke="{}" stroke-width="2.500"/>"#, z.loc.x - 3.5, z.loc.y - 3.5, z.size.w + 7.0, z.size.h + 7.0, rayon + 3.5, hex(BLEU))
}

/// L'arrêt suivant dans cette direction : le plus proche, d'abord en face.
fn voisin(z: &[Cadre], ici: usize, (dx, dy): (f64, f64)) -> usize {
    let milieu = |c: &Cadre| (c.loc.x + c.size.w / 2.0, c.loc.y + c.size.h / 2.0);
    let (x, y) = milieu(&z[ici]);
    let loin = |c: &Cadre| {
        let (a, b) = (milieu(c).0 - x, milieu(c).1 - y);
        let devant = a * dx + b * dy;
        (devant > 4.0).then(|| devant + 2.0 * (a * dy + b * dx).abs())
    };
    z.iter().enumerate().filter_map(|(i, c)| Some((i, loin(c)?))).min_by(|a, b| a.1.total_cmp(&b.1)).map_or(ici, |(i, _)| i)
}

fn coupe(mots: &str, n: usize) -> String {
    if mots.chars().count() > n { mots.chars().take(n - 1).chain(['…']).collect() } else { mots.into() }
}

impl Rapides {
    pub fn new(boucle: &LoopHandle<'static, Bureau>) -> Self {
        let (ordres, recus) = mpsc::channel();
        let (retour, retours) = channel::channel();
        std::thread::spawn(move || travaille(recus, retour));
        boucle
            .insert_source(retours, |evenement, _, bureau| {
                if let channel::Event::Msg(v) = evenement {
                    bureau.clavier(&v.clavier);
                    let (delais, sombre, lecteur) = (bureau.rapides.v.delais, bureau.rapides.v.sombre, bureau.rapides.v.lecteur);
                    if bureau.rapides.recois(v) {
                        bureau.suit_le_capteur();
                        bureau.loupe_suit();
                        bureau.accorde();
                        if bureau.rapides.v.delais != delais {
                            bureau.surveille();
                        }
                        if bureau.rapides.v.lecteur != lecteur {
                            // Le nom du programme est « orca » : c'est un script.
                            bureau.lance(if lecteur { "pkill -u $(id -u) -x orca" } else { "orca --replace" });
                        }
                        if bureau.rapides.v.sombre != sombre {
                            bureau.oublie_barre();
                            bureau.menus.oublie();
                        }
                        bureau.oublie_menu();
                        bureau.tiroir.oublie();
                        bureau.clavier.oublie();
                        bureau.sale = true;
                    }
                }
            })
            .expect("réglages rapides");
        // Les adresses et les câbles (RTMGRP_LINK), tous les appareils, puis ce qui change dans Paramètres.
        for (prise, reglages) in [(annonces(libc::NETLINK_ROUTE, 1), false), (annonces(libc::NETLINK_KOBJECT_UEVENT, 1), false), (dconf(), true)] {
            let source = prise.map_err(|e| e.to_string()).and_then(|fd| {
                let recoit = move |_, fd: &mut NoIoDrop<OwnedFd>, bureau: &mut Bureau| {
                    let mut t = [0u8; 8192];
                    // SAFETY : read n'écrit que dans ce tampon, dont on donne la taille.
                    while unsafe { libc::read(fd.as_fd().as_raw_fd(), t.as_mut_ptr().cast(), t.len()) } > 0 {}
                    bureau.rapides.dis(if reglages { Ordre::Relis } else { Ordre::Lis });
                    Ok(PostAction::Continue)
                };
                boucle.insert_source(Generic::new(fd, Interest::READ, Mode::Level), recoit).map_err(|e| e.to_string())
            });
            if let Err(e) = source {
                eprintln!("annonces : {e}");
            }
        }
        Self {
            notifs: Notifs::new(boucle),
            seul: std::env::args().any(|a| a == "--seul"),
            v: Valeurs::default(),
            ordres,
            ouvre: Ressort::new(0.0),
            appui: None,
            choix: None,
            montre: Quoi::Son,
            vu: Ressort::new(0.0),
            reste: 0.0,
            tenue: None,
            chaud: Ressort::new(JOUR),
            chauffable: false,
            tablette: false,
            signes: None,
            claire: false,
            panneau: None,
            soleil: None,
            son: None,
        }
    }

    pub fn pointeurs(&self) -> Pointeurs {
        self.v.pointeurs
    }

    /// Combien de fois l'écran est grossi.
    pub fn loupe(&self) -> f64 {
        if self.v.loupe.0 { self.v.loupe.1 } else { 1.0 }
    }

    pub fn fleche(&self) -> f64 {
        self.v.fleche.max(1.0)
    }

    /// Au clavier. 0 : allumée ou éteinte. Sinon, un cran plus fort ou plus faible.
    pub fn loupe_touche(&mut self, cran: i32) {
        let (oui, fois) = self.v.loupe;
        self.v.loupe = match cran {
            0 => (!oui, if fois < 1.25 { 2.0 } else { fois }),
            _ if !oui => return,
            c => (true, (fois + 0.5 * c as f64).clamp(1.0, 10.0)),
        };
        self.dis(Ordre::Loupe(self.v.loupe.0, self.v.loupe.1));
    }

    pub fn lecteur(&self) -> bool {
        self.v.lecteur
    }

    pub fn lecteur_touche(&mut self) {
        self.dis(Ordre::Lecteur(!self.v.lecteur));
    }

    fn dis(&self, o: Ordre) {
        let _ = self.ordres.send(o);
    }

    fn recois(&mut self, mut v: Valeurs) -> bool {
        // Pendant qu'on tient un curseur, c'est le doigt qui a raison.
        match &self.appui {
            Some(Appui::Curseur(Quoi::Son)) => (v.son, v.muet) = (self.v.son, self.v.muet),
            Some(Appui::Curseur(Quoi::Lumiere)) => v.lumiere = self.v.lumiere,
            _ => {}
        }
        if v == self.v {
            return false;
        }
        self.v = v;
        self.suit_l_heure();
        self.oublie();
        true
    }

    /// Le soir, les couleurs se réchauffent.
    pub fn suit_l_heure(&mut self) {
        let t = crate::maintenant();
        let but = self.v.nuit.kelvins(t.tm_hour as f64 + t.tm_min as f64 / 60.0).round();
        if (but - self.chaud.but).abs() > 200.0 {
            println!("couleur de l'écran : {but} K");
        }
        if but != self.chaud.but {
            self.chaud.va(but, (1.2, 1.0));
        }
    }

    /// En kelvins, par pas qu'on ne voit pas.
    pub fn chaleur(&self) -> u32 {
        (self.chaud.v / 50.0).round() as u32 * 50
    }

    pub fn fixe(&self) -> bool {
        self.v.fixe
    }

    pub fn oublie(&mut self) {
        (self.signes, self.panneau, self.soleil, self.son) = (None, None, None, None);
        if let Some(b) = &mut self.notifs.banniere {
            b.dessin = None;
        }
    }

    pub fn oublie_signes(&mut self) {
        self.signes = None;
    }

    /// La couleur de ce qui s'écrit dans la barre du haut.
    pub fn encre_barre(&self) -> u32 {
        if self.claire { self.couleurs().encre } else { 0xffffff }
    }

    pub fn oublie_panneau(&mut self) {
        self.panneau = None;
    }

    pub fn sans_mot_de_passe(&self) -> bool {
        self.v.sans_mot_de_passe
    }

    pub fn sombre(&self) -> bool {
        self.v.sombre
    }

    pub fn cle(&self) -> bool {
        self.v.cle
    }

    /// Les délais de Paramètres, et si le PC est branché.
    pub fn delais(&self) -> (Delais, bool) {
        (self.v.delais, self.v.batterie.is_none_or(|b| b.1))
    }

    pub fn bouton(&self) -> &str {
        &self.v.bouton
    }

    pub fn silence(&self) -> bool {
        self.v.silence
    }

    pub fn tient_banniere(&self) -> bool {
        matches!(self.appui, Some(Appui::Banniere(..)))
    }

    pub fn ouvert(&self) -> bool {
        self.ouvre.but == 1.0
    }

    pub fn ouvre(&mut self, oui: bool) {
        self.ouvre.va(oui as u8 as f64, if oui { OUVRE } else { ACCUEIL });
        self.dis(Ordre::Ouvert(oui));
        self.reste = 0.0;
        (self.choix, self.panneau) = (None, None);
        self.notifs.range();
    }

    /// Super+S.
    pub fn ouvre_au_clavier(&mut self) {
        let oui = !self.ouvert();
        self.ouvre(oui);
        self.choix = oui.then_some(0);
    }

    fn valeur(&self, quoi: Quoi) -> Option<f64> {
        match quoi {
            Quoi::Son => self.v.son,
            Quoi::Lumiere => self.v.lumiere,
        }
    }

    /// Une touche de volume ou de luminosité est enfoncée.
    pub fn touche(&mut self, quoi: Quoi, pas: f64) {
        self.tenue = Some((quoi, pas, 0.45));
        self.dis(Ordre::Pas(quoi, pas));
        self.indique(quoi);
    }

    pub fn coupe(&mut self) {
        self.dis(Ordre::Muet);
        self.indique(Quoi::Son);
    }

    pub fn lache(&mut self) {
        self.tenue = None;
    }

    fn indique(&mut self, quoi: Quoi) {
        if self.valeur(quoi).is_some() && !self.ouvert() {
            self.montre = quoi;
            self.reste = 1.4;
        }
    }

    pub fn avance(&mut self, dt: f64) -> bool {
        if let Some((quoi, pas, reste)) = self.tenue.as_mut() {
            *reste -= dt;
            if *reste <= 0.0 {
                *reste = 0.07;
                let (quoi, pas) = (*quoi, *pas);
                self.dis(Ordre::Pas(quoi, pas));
                self.indique(quoi);
            }
        }
        let vu = self.reste > 0.0;
        self.reste -= dt;
        if self.vu.but != vu as u8 as f64 {
            self.vu.va(vu as u8 as f64, UI);
        }
        self.tenue.is_some() | vu | self.vu.avance(dt, 0.004) | self.chaud.avance(dt, 5.0) | self.ouvre.avance(dt, 0.002) | self.notifs.avance(dt)
    }

    pub fn couleurs(&self) -> Couleurs {
        // Les mêmes que preparer.sh.
        if self.v.sombre {
            Couleurs { blanc: 0x1d1d20, encre: 0xf2f4f8, encre2: 0xa3abba, creux: 0x29292e, creux2: 0x36363c, puce: 0x3d3d45 }
        } else {
            Couleurs { blanc: 0xffffff, encre: 0x10182a, encre2: 0x566178, creux: 0xf3f5f9, creux2: 0xe7ebf3, puce: 0xdde3ee }
        }
    }

    fn plan(&self, ecran: Size<i32, Logical>) -> Plan {
        let (x, y, dedans) = (ecran.w as f64 - 10.0 - LARGE, 42.0, LARGE - 2.0 * BORD);
        let v = &self.v;
        let genres: Vec<Genre> = [(Genre::Reseau, v.wifi.is_some() || v.fil), (Genre::Bluetooth, v.bluetooth.is_some()), (Genre::Nuit, self.chauffable), (Genre::Silence, true), (Genre::Rotation, self.tablette), (Genre::Verrou, v.cle), (Genre::Parametres, true), (Genre::Eteindre, self.seul)].into_iter().filter(|g| g.1).map(|g| g.0).collect();
        let n = genres.len();
        let demi = (dedans - ECART) / 2.0;
        let place = |(i, g): (usize, Genre)| {
            // La dernière, seule sur sa ligne, la prend toute.
            let l = if i + 1 == n && n % 2 == 1 { dedans } else { demi };
            (g, cadre(x + BORD + (i % 2) as f64 * (demi + ECART), y + BORD + (i / 2) as f64 * (TUILE + ECART), l, TUILE))
        };
        let tuiles: Vec<_> = genres.into_iter().enumerate().map(place).collect();
        let mut bas = y + BORD + n.div_ceil(2) as f64 * (TUILE + ECART) - ECART;
        let mut curseurs = Vec::new();
        for quoi in [Quoi::Lumiere, Quoi::Son] {
            if self.valeur(quoi).is_some() {
                curseurs.push((quoi, cadre(x + BORD, bas + 14.0, dedans, BARRE)));
                bas += 14.0 + BARRE;
            }
        }
        let entete = cadre(x + BORD, bas + 14.0, dedans, 36.0);
        bas += 50.0;
        // Les dernières, autant que l'écran en montre.
        let combien = ((ecran.h as f64 - 130.0 - bas) / 68.0).clamp(1.0, 4.0) as usize;
        let mut rangees = Vec::new();
        for a in self.notifs.liste.iter().rev().take(combien) {
            rangees.push((a.id, cadre(x + BORD, bas + 4.0, dedans, 60.0)));
            bas += 68.0;
        }
        Plan { panneau: cadre(x, y, LARGE, bas + if rangees.is_empty() { 6.0 } else { BORD - 4.0 } - y), tuiles, curseurs, entete, rangees }
    }

    fn svg_signes(&self) -> (String, u32) {
        let (mut s, mut x) = (String::new(), 0.0);
        let (v, encre) = (&self.v, hex(self.encre_barre()));
        let encre = encre.as_str();
        // Sur du blanc, le vert et le rouge pâles ne se liraient pas.
        let (vert, rouge) = if self.claire && !v.sombre { ("#17914a", "#d8342b") } else { ("#8dffb0", "#ff8a80") };
        if v.wifi.is_some() || v.fil {
            let relie = v.sans_fil || v.fil;
            s += &trait_(if v.fil && !v.sans_fil { FIL } else { WIFI }, x, 3.0, 18.0, encre, if relie { 1.0 } else { 0.45 });
            x += 26.0;
        }
        if v.muet {
            s += &trait_(MUET, x, 3.0, 18.0, encre, 1.0);
            x += 26.0;
        }
        if let Some((plein, branche)) = v.batterie {
            let couleur = if branche { vert } else if plein <= 15 { rouge } else { encre };
            let contour = if branche || plein > 15 { encre } else { couleur };
            let mots = format!("{plein} %");
            let _ = write!(
                s,
                r##"<g transform="translate({x} 5.500)"><rect x=".9" y="1.400" width="19" height="10.200" rx="3.400" fill="none" stroke="{contour}" stroke-width="1.500"/><path d="M22.400 5v3" stroke="{contour}" stroke-width="1.700" stroke-linecap="round"/><rect x="3" y="3.500" width="{:.1}" height="6" rx="1.600" fill="{couleur}"/></g><text x="{}" y="16.700" font-size="13" font-weight="600" fill="{encre}">{mots}</text>"##,
                14.8 * (plein.min(100) as f64 / 100.0).max(0.12),
                x + 28.0,
            );
            x += 28.0 + 7.8 * (mots.len() - 2) as f64 + 15.0 + 8.0;
        }
        let l = x.ceil() as u32;
        (format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{l}" height="24">{s}</svg>"#), l)
    }

    /// L'icône d'une tuile, son nom, un détail, et si elle est allumée.
    fn tuile(&self, genre: Genre) -> (&'static str, &'static str, String, bool) {
        let v = &self.v;
        match genre {
            Genre::Reseau if v.wifi.is_none() => (FIL, "Filaire", "Connecté".into(), true),
            Genre::Reseau => {
                let detail = if v.wifi == Some(false) {
                    "Désactivé".into()
                } else if v.sans_fil && !v.nom.is_empty() {
                    v.nom.clone()
                } else {
                    "Non connecté".into()
                };
                (WIFI, "Wi-Fi", detail, v.wifi == Some(true))
            }
            Genre::Bluetooth => (BLUETOOTH, "Bluetooth", if v.bluetooth == Some(true) { "Activé" } else { "Désactivé" }.into(), v.bluetooth == Some(true)),
            Genre::Silence => (SILENCE, "Silence", String::new(), v.silence),
            Genre::Nuit => (LUNE, "Confort", "des yeux".into(), v.nuit.voulue),
            Genre::Rotation => (ROTATION, "Rotation", if v.fixe { "Bloquée" } else { "Automatique" }.into(), !v.fixe),
            Genre::Verrou => (CADENAS, "Verrouiller", String::new(), false),
            Genre::Parametres => (REGLAGES, "Paramètres", String::new(), false),
            Genre::Eteindre => (MARCHE, "Éteindre", String::new(), false),
        }
    }

    /// De haut en bas. Le Wi-Fi et le Bluetooth en ont deux : le rond, puis la page.
    fn arrets(&self, plan: &Plan) -> Vec<Arret> {
        let mut tous = Vec::new();
        for &(genre, z) in &plan.tuiles {
            let (_, titre, detail, actif) = self.tuile(genre);
            let (etat, milieu) = (if actif { "activé" } else { "désactivé" }, z.loc.y + TUILE / 2.0);
            let a_un_rond = genre == Genre::Bluetooth || genre == Genre::Reseau && self.v.wifi.is_some();
            if a_un_rond {
                tous.push(Arret { z: cadre(z.loc.x + 9.0, milieu - 21.0, 42.0, 42.0), rayon: 21.0, ou: (z.loc.x + 30.0, milieu).into(), mots: format!("{titre}, {etat}"), curseur: None });
            }
            let mots = match genre {
                _ if a_un_rond => format!("Page {titre}, {detail}"),
                Genre::Silence => format!("{titre}, {etat}"),
                Genre::Nuit => format!("{titre} {detail}, {etat}"),
                _ if detail.is_empty() => titre.into(),
                _ => format!("{titre}, {detail}"),
            };
            tous.push(Arret { z, rayon: 30.0, ou: (z.loc.x + z.size.w - 20.0, milieu).into(), mots, curseur: None });
        }
        for &(quoi, z) in &plan.curseurs {
            let (nom, muet) = if quoi == Quoi::Son { ("Volume", self.v.muet) } else { ("Luminosité", false) };
            let mots = format!("{nom}, {} %{}", (self.valeur(quoi).unwrap_or(0.0) * 100.0).round(), if muet { ", coupé" } else { "" });
            tous.push(Arret { z, rayon: 22.0, ou: (z.loc.x + 8.0, z.loc.y + BARRE / 2.0).into(), mots, curseur: Some(quoi) });
        }
        if !plan.rangees.is_empty() {
            let e = plan.entete;
            let z = cadre(e.loc.x + e.size.w - 92.0, e.loc.y + 6.0, 92.0, 28.0);
            tous.push(Arret { z, rayon: 14.0, ou: (z.loc.x + 40.0, z.loc.y + 14.0).into(), mots: "Tout effacer".into(), curseur: None });
        }
        for (id, z) in &plan.rangees {
            let mots = self.notifs.liste.iter().find(|a| a.id == *id).map(|a| a.mots()).unwrap_or_default();
            tous.push(Arret { z: *z, rayon: 22.0, ou: (z.loc.x + 100.0, z.loc.y + 30.0).into(), mots, curseur: None });
        }
        tous
    }

    /// Ce que le clavier a choisi, pour le lecteur d'écran.
    pub fn dit(&self, ecran: Size<i32, Logical>) -> Option<String> {
        if !self.ouvert() {
            return None;
        }
        Some(self.choix.and_then(|i| self.arrets(&self.plan(ecran)).into_iter().nth(i)).map_or("Réglages rapides".into(), |a| a.mots))
    }

    fn svg_panneau(&self, p: &Pinceau, plan: &Plan) -> String {
        let k = self.couleurs();
        let mut s = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}">"#, plan.panneau.size.w, plan.panneau.size.h);
        for (genre, z) in &plan.tuiles {
            let coin = z.loc - plan.panneau.loc;
            let (icone, titre, detail, actif) = self.tuile(*genre);
            let appuyee = matches!(&self.appui, Some(Appui::Tuile(g, _)) if g == genre);
            let _ = write!(
                s,
                r#"<rect x="{}" y="{}" width="{}" height="{TUILE}" rx="30" fill="{}"/><circle cx="{}" cy="{}" r="21" fill="{}"/>"#,
                coin.x,
                coin.y,
                z.size.w,
                hex(if appuyee { k.creux2 } else { k.creux }),
                coin.x + 30.0,
                coin.y + 30.0,
                hex(if actif { BLEU } else { k.puce }),
            );
            let encre = hex(if actif { 0xffffff } else { k.encre });
            s += &trait_(icone, coin.x + 20.0, coin.y + 20.0, 20.0, &encre, 1.0);
            let ligne = |s: &mut String, y: f64, corps: u32, graisse: u32, couleur: u32, mots: &str| {
                let _ = write!(s, r#"<text x="{}" y="{}" font-size="{corps}" font-weight="{graisse}" fill="{}">{}</text>"#, coin.x + 62.0, coin.y + y, hex(couleur), xml(mots));
            };
            ligne(&mut s, if detail.is_empty() { 35.0 } else { 27.0 }, 15, 600, k.encre, titre);
            if !detail.is_empty() {
                ligne(&mut s, 43.0, 12, 400, k.encre2, &coupe(&detail, if z.size.w > 200.0 { 40 } else { 15 }));
            }
        }
        let e = plan.entete.loc - plan.panneau.loc;
        let _ = write!(s, r#"<path d="M{} {}h{}" stroke="{}"/>"#, e.x, e.y + 0.5, plan.entete.size.w, hex(k.creux2));
        let vide = plan.rangees.is_empty();
        let _ = write!(s, r#"<text x="{}" y="{}" font-size="13" font-weight="600" fill="{}">{}</text>"#, e.x + 4.0, e.y + 25.0, hex(k.encre2), if vide { "Aucune notification" } else { "Notifications" });
        if !vide {
            let _ = write!(s, r#"<text x="{}" y="{}" text-anchor="end" font-size="13" font-weight="600" fill="{}">Tout effacer</text>"#, e.x + plan.entete.size.w - 4.0, e.y + 25.0, if self.v.sombre { "#7fb0ff".into() } else { hex(BLEU) });
        }
        for (id, z) in &plan.rangees {
            let Some(a) = self.notifs.liste.iter().find(|a| a.id == *id) else { continue };
            let q = z.loc - plan.panneau.loc;
            let fond = if matches!(self.appui, Some(Appui::Rangee(i)) if i == *id) { k.creux2 } else { k.creux };
            let large = z.size.w - 80.0;
            let corps = tient(&p.options, &a.corps, 12, 400, large);
            let _ = write!(s, r#"<rect x="{}" y="{}" width="{}" height="60" rx="22" fill="{}"/>"#, q.x, q.y, z.size.w, hex(fond));
            s += &icone(a, q.x + 12.0, q.y + 11.0, 38.0, &k);
            let _ = write!(
                s,
                r#"<text x="{0}" y="{1}" font-size="14" font-weight="600" fill="{2}">{3}</text><text x="{0}" y="{4}" font-size="12" fill="{5}">{6}</text>"#,
                q.x + 62.0,
                q.y + if corps.is_empty() { 35.0 } else { 27.0 },
                hex(k.encre),
                xml(&tient(&p.options, &a.titre, 14, 600, large)),
                q.y + 43.0,
                hex(k.encre2),
                xml(&corps),
            );
        }
        if let Some(a) = self.choix.and_then(|i| self.arrets(plan).into_iter().nth(i)) {
            s += &anneau(Rectangle::new(a.z.loc - plan.panneau.loc, a.z.size), a.rayon);
        }
        s + "</svg>"
    }

    /// Redessine ce qui a changé, juste avant l'image.
    pub fn prepare(&mut self, p: &Pinceau, r: &mut GlesRenderer, ecran: Size<i32, Logical>) {
        if self.signes.is_none() {
            let (svg, l) = self.svg_signes();
            self.signes = if l > 0 { p.svg(r, svg.as_bytes(), (l, 24)) } else { None };
        }
        if (self.ouvre.v > 0.0 || self.ouvert()) && self.panneau.is_none() {
            let plan = self.plan(ecran);
            self.panneau = p.svg(r, self.svg_panneau(p, &plan).as_bytes(), (plan.panneau.size.w as u32, plan.panneau.size.h as u32));
        }
        let k = self.couleurs();
        self.notifs.prepare(&k, p, r);
        if self.son.is_none() {
            let encre = hex(k.encre2);
            let icone = |d| format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20">{}</svg>"#, trait_(d, 0.0, 0.0, 20.0, &encre, 1.0));
            self.soleil = p.svg(r, icone(SOLEIL).as_bytes(), (20, 20));
            self.son = p.svg(r, icone(if self.v.muet { MUET } else { SON }).as_bytes(), (20, 20));
        }
    }

    /// Un curseur, dans son cadre. `t` pose chaque morceau à sa place dans l'animation, à l'échelle `e`.
    fn curseur(&self, p: &Pinceau, quoi: Quoi, z: Cadre, t: &dyn Fn(Cadre) -> Cadre, e: f64, alpha: f64, m: &mut Vec<Morceau>) {
        let k = self.couleurs();
        let l = z.size.w - SIGNE;
        let plein = BARRE + (l - BARRE) * self.valeur(quoi).unwrap_or(0.0).clamp(0.0, 1.0);
        let x = z.loc.x + SIGNE;
        let couleur = if quoi == Quoi::Son && self.v.muet { 0x8d99ad } else { BLEU };
        for (c_, r, place) in [(0xffffff, 14.0, cadre(x + plein - 36.0, z.loc.y + 8.0, 28.0, 28.0)), (couleur, 22.0, cadre(x, z.loc.y, plein, BARRE)), (k.puce, 22.0, cadre(x, z.loc.y, l, BARRE))] {
            m.push(p.tuile(t(place), &Tuile::unie(c(c_), (r * e) as f32), alpha));
        }
        if let Some(i) = if quoi == Quoi::Son { &self.son } else { &self.soleil } {
            let place = t(cadre(z.loc.x, z.loc.y + 12.0, 20.0, 20.0));
            m.push(p.image(i, place.loc, place.size, alpha));
        }
    }

    fn fond(&self, p: &Pinceau, z: Cadre, rayon: f64, alpha: f64, m: &mut Vec<Morceau>) {
        let blanc = c(self.couleurs().blanc);
        m.push(p.tuile(z, &Tuile { haut: blanc, bas: blanc, rayon: rayon as f32, marge: 50.0, ombre: 0.26, lisere: 0.0 }, alpha));
    }
}

impl Bureau {
    /// La capsule : les signes, puis l'heure. Cachée sous une appli en plein écran.
    pub fn capsule(&self) -> Option<Cadre> {
        let heure = self.heure.as_ref()?.taille.w;
        let signes = self.rapides.signes.as_ref().map_or(0.0, |s| s.taille.w);
        let l = 12.0 + signes + heure + 12.0;
        (!self.en_plein_ecran()).then(|| cadre(self.ecran.w as f64 - 8.0 - l, 4.0, l, 26.0))
    }

    /// L'endroit est à nous : l'appli dessous ne voit pas la souris.
    pub fn rapides_sous(&self, pos: Point<f64, Logical>) -> bool {
        self.rapides.appui.is_some() || self.clavier_sous(pos) || self.zone_banniere().is_some_and(|z| z.contains(pos)) || self.capsule().is_some_and(|z| z.contains(pos)) || self.rapides.ouvert() && self.rapides.plan(self.ecran).panneau.contains(pos)
    }

    pub fn rapides_appuie(&mut self, pos: Point<f64, Logical>) -> bool {
        if let Some((id, cle)) = self.action_banniere(pos) {
            self.rapides.appui = Some(Appui::Banniere(pos, id, cle));
            return true;
        }
        let (dessus, ouvert) = (self.capsule().is_some_and(|z| z.contains(pos)), self.rapides.ouvert());
        if !dessus && !ouvert {
            return false;
        }
        if self.rapides.choix.take().is_some() {
            self.rapides.panneau = None;
        }
        let plan = self.rapides.plan(self.ecran);
        let mut appui = Appui::Rien;
        if dessus || !plan.panneau.contains(pos) {
            self.rapides.ouvre(!ouvert);
        } else if let Some((quoi, z)) = plan.curseurs.iter().find(|(_, z)| z.contains(pos)) {
            appui = if pos.x > z.loc.x + SIGNE - 6.0 { Appui::Curseur(*quoi) } else if *quoi == Quoi::Son { Appui::Muet } else { Appui::Rien };
        } else if let Some((genre, z)) = plan.tuiles.iter().find(|(_, z)| z.contains(pos)) {
            appui = Appui::Tuile(*genre, pos.x < z.loc.x + 56.0);
            self.rapides.panneau = None;
        } else if let Some((id, _)) = plan.rangees.iter().find(|(_, z)| z.contains(pos)) {
            appui = Appui::Rangee(*id);
            self.rapides.panneau = None;
        } else if !plan.rangees.is_empty() && plan.entete.contains(pos) && pos.x > plan.entete.loc.x + plan.entete.size.w - 110.0 {
            appui = Appui::Efface;
        }
        self.rapides.appui = Some(appui);
        self.rapides_glisse(pos);
        true
    }

    /// Une touche, pendant que le panneau est ouvert.
    pub fn rapides_tape(&mut self, sym: Keysym) {
        let tous = self.rapides.arrets(&self.rapides.plan(self.ecran));
        let (n, ici) = (tous.len(), self.rapides.choix.filter(|&i| i < tous.len()));
        let cadres: Vec<Cadre> = tous.iter().map(|a| a.z).collect();
        let va = |d| ici.map_or(0, |i| voisin(&cadres, i, d));
        let choix = match (sym.raw(), ici) {
            (keysyms::KEY_Tab, _) => ici.map_or(0, |i| (i + 1) % n),
            (keysyms::KEY_ISO_Left_Tab, _) => ici.map_or(n - 1, |i| (i + n - 1) % n),
            (keysyms::KEY_Up, _) => va((0.0, -1.0)),
            (keysyms::KEY_Down, _) => va((0.0, 1.0)),
            (cote @ (keysyms::KEY_Left | keysyms::KEY_Right), _) => {
                let sens = if cote == keysyms::KEY_Left { -1.0 } else { 1.0 };
                match ici.and_then(|i| Some((i, tous[i].curseur?))) {
                    Some((i, quoi)) => {
                        self.rapides.dis(Ordre::Pas(quoi, 0.05 * sens));
                        i
                    }
                    None => va((sens, 0.0)),
                }
            }
            (keysyms::KEY_Return | keysyms::KEY_KP_Enter | keysyms::KEY_space, Some(i)) => {
                self.rapides_appuie(tous[i].ou);
                self.rapides_relache(tous[i].ou);
                if !self.rapides.ouvert() {
                    return;
                }
                i
            }
            _ => return,
        };
        (self.rapides.choix, self.rapides.panneau, self.sale) = (Some(choix), None, true);
    }

    /// Le curseur suit la souris ou le doigt.
    pub fn rapides_glisse(&mut self, pos: Point<f64, Logical>) {
        if let Some(Appui::Banniere(depart, ..)) = &self.rapides.appui {
            let dx = (pos.x - depart.x).max(0.0);
            if let Some(b) = &mut self.rapides.notifs.banniere {
                b.x.v = dx;
                self.sale = true;
            }
            return;
        }
        let Some(Appui::Curseur(quoi)) = self.rapides.appui else { return };
        let Some((_, z)) = self.rapides.plan(self.ecran).curseurs.into_iter().find(|(q, _)| *q == quoi) else { return };
        let v = ((pos.x - z.loc.x - SIGNE - BARRE / 2.0) / (z.size.w - SIGNE - BARRE)).clamp(0.0, 1.0);
        match quoi {
            Quoi::Son => {
                (self.rapides.v.son, self.rapides.v.muet) = (Some(v), false);
                self.rapides.dis(Ordre::Regle(quoi, v));
            }
            Quoi::Lumiere => {
                self.rapides.v.lumiere = Some(v.max(LUEUR));
                self.rapides.dis(Ordre::Regle(quoi, v));
            }
        }
        self.sale = true;
    }

    pub fn rapides_relache(&mut self, pos: Point<f64, Logical>) -> bool {
        let Some(appui) = self.rapides.appui.take() else { return false };
        let r = &mut self.rapides;
        match appui {
            Appui::Rien | Appui::Curseur(_) => {}
            Appui::Muet => r.dis(Ordre::Muet),
            Appui::Rangee(id) => {
                r.panneau = None;
                if r.plan(self.ecran).rangees.iter().any(|(i, z)| *i == id && z.contains(pos)) {
                    r.ouvre(false);
                    self.repond(id, "default");
                }
            }
            Appui::Efface => {
                r.panneau = None;
                let toutes: Vec<u32> = r.notifs.liste.iter().map(|a| a.id).collect();
                toutes.into_iter().for_each(|id| r.notifs.retire(id, 2));
            }
            Appui::Banniere(depart, id, cle) => {
                let d = pos - depart;
                if let Some(b) = r.notifs.banniere.as_mut().filter(|_| d.x.abs() + d.y.abs() > 12.0) {
                    // Poussée vers la droite, elle part ; vers le haut, elle rentre dans la capsule ; sinon elle revient.
                    if d.x > 80.0 {
                        b.x.va(LARGE + 60.0, UI);
                    } else {
                        b.x.va(0.0, UI);
                        if d.y < -24.0 {
                            r.notifs.range();
                        }
                    }
                } else {
                    self.repond(id, &cle);
                }
            }
            Appui::Tuile(genre, rond) => {
                r.panneau = None;
                if !r.plan(self.ecran).tuiles.iter().any(|(g, z)| *g == genre && z.contains(pos)) {
                    return true;
                }
                // Le rond change de couleur tout de suite ; le fil corrigera si la puce refuse.
                match (genre, r.v.wifi, r.v.bluetooth) {
                    (Genre::Reseau, Some(oui), _) if rond => {
                        r.v.wifi = Some(!oui);
                        r.dis(Ordre::Wifi(!oui));
                    }
                    (Genre::Bluetooth, _, Some(oui)) if rond => {
                        r.v.bluetooth = Some(!oui);
                        r.dis(Ordre::Bluetooth(!oui));
                    }
                    (Genre::Silence, ..) => {
                        r.v.silence = !r.v.silence;
                        r.dis(Ordre::Silence(r.v.silence));
                    }
                    (Genre::Nuit, ..) => {
                        r.v.nuit.voulue = !r.v.nuit.voulue;
                        r.dis(Ordre::Nuit(r.v.nuit.voulue));
                        r.suit_l_heure();
                    }
                    (Genre::Rotation, ..) => {
                        r.v.fixe = !r.v.fixe;
                        r.dis(Ordre::Fixe(r.v.fixe));
                        self.suit_le_capteur();
                    }
                    _ => {
                        r.ouvre(false);
                        match genre {
                            Genre::Silence | Genre::Nuit | Genre::Rotation => {}
                            Genre::Verrou => self.ferme_a_cle(false),
                            Genre::Reseau => self.parametres("reseau"),
                            Genre::Bluetooth => self.lance("gnome-control-center bluetooth"),
                            Genre::Parametres => self.parametres(""),
                            Genre::Eteindre => self.menu_eteindre(true),
                        }
                    }
                }
            }
        }
        true
    }

    /// L'indicateur, le panneau, puis la capsule : tout passe devant les fenêtres.
    pub fn rapides_morceaux(&self, p: &Pinceau, m: &mut Vec<Morceau>) {
        let r = &self.rapides;
        if r.vu.v > 0.01 {
            let v = r.vu.v;
            let z = cadre((self.ecran.w as f64 - 320.0) / 2.0, 46.0 - 20.0 * (1.0 - v), 320.0, 60.0);
            let alpha = v.clamp(0.0, 1.0);
            r.curseur(p, r.montre, cadre(z.loc.x + 20.0, z.loc.y + 8.0, 292.0, BARRE), &|c| c, 1.0, alpha, m);
            r.fond(p, z, 30.0, alpha, m);
        }
        if let Some((b, i)) = r.notifs.banniere.as_ref().and_then(|b| Some((b, b.dessin.as_ref()?))).filter(|(b, _)| b.vue.v > 0.004) {
            let (v, z) = (b.vue.v, cadre(self.ecran.w as f64 - 10.0 - LARGE, 42.0, b.taille.w, b.taille.h));
            let (t, e, alpha) = sort(z, v);
            let mut q = t(z);
            q.loc.x += b.x.v;
            m.push(p.image(i, q.loc, q.size, alpha));
            r.fond(p, q, 26.0 * e, alpha, m);
        }
        if let Some(i) = r.panneau.as_ref().filter(|_| r.ouvre.v > 0.004) {
            // Il sort de la capsule, et il y retourne.
            let (plan, v) = (r.plan(self.ecran), r.ouvre.v);
            let z = plan.panneau;
            let (t, e, alpha) = sort(z, v);
            for (quoi, q) in &plan.curseurs {
                r.curseur(p, *quoi, *q, &t, e, alpha, m);
            }
            m.push(p.image(i, t(z).loc, t(z).size, alpha));
            r.fond(p, t(z), 32.0 * e, alpha, m);
        }
        if let (Some(z), Some(h)) = (self.capsule(), &self.heure) {
            if let Some(s) = &r.signes {
                m.push(p.image(s, (z.loc.x + 12.0, z.loc.y + 1.0).into(), s.taille, 1.0));
            }
            self.clavier_bouton_morceau(p, m);
            m.push(p.image(h, (z.loc.x + z.size.w - 12.0 - h.taille.w, z.loc.y + (z.size.h - h.taille.h) / 2.0).into(), h.taille, 1.0));
            if r.ouvre.v > 0.01 {
                m.push(self.voile_barre(p, z, r.ouvre.v));
            }
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn les_couleurs_suivent_l_heure() {
        let n = Nuit { voulue: true, kelvins: 2500.0, de: 20.0, a: 6.0 };
        assert_eq!([12.0, 19.0, 19.5, 20.0, 1.0, 5.0, 5.5, 6.0].map(|h| n.kelvins(h)), [6500.0, 6500.0, 4500.0, 2500.0, 2500.0, 2500.0, 4500.0, 6500.0]);
        assert_eq!(Nuit { voulue: false, ..n }.kelvins(23.0), JOUR);
        assert_eq!(teinte(6500), [1.0; 3]);
        let [r, v, b] = teinte(2700);
        assert!(r == 1.0 && (0.6..0.7).contains(&v) && (0.3..0.4).contains(&b));
    }

    #[test]
    fn les_fleches_vont_en_face() {
        // Deux tuiles côte à côte (la première avec son rond), un curseur dessous, puis une rangée.
        let z = [cadre(9.0, 9.0, 42.0, 42.0), cadre(0.0, 0.0, 160.0, 60.0), cadre(170.0, 0.0, 160.0, 60.0), cadre(0.0, 74.0, 330.0, 44.0), cadre(0.0, 130.0, 330.0, 60.0)];
        assert_eq!((voisin(&z, 0, (1.0, 0.0)), voisin(&z, 1, (1.0, 0.0)), voisin(&z, 2, (1.0, 0.0))), (1, 2, 2));
        assert_eq!((voisin(&z, 2, (-1.0, 0.0)), voisin(&z, 1, (-1.0, 0.0))), (1, 0));
        assert_eq!((voisin(&z, 2, (0.0, 1.0)), voisin(&z, 3, (0.0, 1.0)), voisin(&z, 4, (0.0, -1.0))), (3, 4, 3));
    }

    #[test]
    fn on_lit_le_clavier_choisi() {
        assert_eq!(disposition("[('xkb', 'fr+oss'), ('xkb', 'us')]\n"), "fr+oss");
        assert_eq!(disposition("[('ibus', 'mozc'), ('xkb', 'us')]"), "us");
        assert_eq!(disposition("@a(ss) []"), "");
    }

    #[test]
    fn on_lit_nmcli_et_wpctl() {
        assert_eq!(reseau("ethernet:connected:Filaire\nwifi:disconnected:\nwifi:connected:Ma\\:Box\n"), "Ma:Box");
        assert_eq!(reseau("wifi:unavailable:\n"), "");
        assert_eq!(volume("Volume: 0.40 [MUTED]\n"), (Some(0.4), true));
        assert_eq!(volume(""), (None, false));
    }

    #[test]
    fn seule_la_derniere_valeur_d_un_curseur_compte() {
        assert!(Ordre::Regle(Quoi::Son, 0.2).remplace(&Ordre::Regle(Quoi::Son, 0.1)));
        assert!(!Ordre::Regle(Quoi::Son, 0.2).remplace(&Ordre::Regle(Quoi::Lumiere, 0.1)));
        assert!(!Ordre::Pas(Quoi::Son, 0.05).remplace(&Ordre::Pas(Quoi::Son, 0.05)));
        assert_eq!(coupe("un réseau au nom très long", 9), "un résea…");
    }
}
