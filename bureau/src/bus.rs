//! Les bus de la session et du système, avec la bibliothèque de systemd, déjà chargée par tout le PC. Juste ce que demandent les
//! notifications (https://specifications.freedesktop.org/notification-spec/latest/), les films qui gardent l'écran allumé
//! (org.freedesktop.ScreenSaver) et la page « Écrans » de Paramètres, et ce que dit logind de la mise en veille.
use std::{
    ffi::{c_char, c_int, c_void, CStr, CString},
    os::{
        fd::{BorrowedFd, OwnedFd, RawFd},
        unix::ffi::OsStrExt,
    },
    path::Path,
    ptr::{null, null_mut},
};

use crate::{
    affichage::{echelles, mode_de, numero_de_mode, valide, Dalle, Place},
    lecteur::Lecteur,
    signets::{Entree, Signets},
};

pub type Texte = *const c_char;
pub type Recoit = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> c_int;

/// Appelée quand il n'y a plus personne dans un suivi.
pub type Partie = unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int;

#[link(name = "systemd")]
extern "C" {
    pub fn sd_bus_open_user(bus: *mut *mut c_void) -> c_int;
    pub fn sd_bus_open_system(bus: *mut *mut c_void) -> c_int;
    pub fn sd_bus_match_signal(bus: *mut c_void, slot: *mut *mut c_void, de: Texte, chemin: Texte, interface: Texte, nom: Texte, f: Recoit, a_nous: *mut c_void) -> c_int;
    pub fn sd_bus_call_method(bus: *mut c_void, a: Texte, chemin: Texte, interface: Texte, nom: Texte, erreur: *mut c_void, reponse: *mut *mut c_void, types: Texte, ...) -> c_int;
    pub fn sd_bus_call_method_async(bus: *mut c_void, slot: *mut *mut c_void, a: Texte, chemin: Texte, interface: Texte, nom: Texte, f: Recoit, a_nous: *mut c_void, types: Texte, ...) -> c_int;
    pub fn sd_bus_add_match(bus: *mut c_void, slot: *mut *mut c_void, regle: Texte, f: Recoit, a_nous: *mut c_void) -> c_int;
    pub fn sd_bus_reply_method_errorf(m: *mut c_void, nom: Texte, format: Texte, ...) -> c_int;
    pub fn sd_bus_message_is_signal(m: *mut c_void, interface: Texte, nom: Texte) -> c_int;
    pub fn sd_bus_get_property_string(bus: *mut c_void, a: Texte, chemin: Texte, interface: Texte, nom: Texte, erreur: *mut c_void, valeur: *mut *mut c_char) -> c_int;
    pub fn sd_bus_message_get_bus(m: *mut c_void) -> *mut c_void;
    pub fn sd_bus_track_new(bus: *mut c_void, suivi: *mut *mut c_void, f: Option<Partie>, a_nous: *mut c_void) -> c_int;
    pub fn sd_bus_track_add_sender(suivi: *mut c_void, m: *mut c_void) -> c_int;
    pub fn sd_bus_track_add_name(suivi: *mut c_void, nom: Texte) -> c_int;
    pub fn sd_bus_track_count(suivi: *mut c_void) -> u32;
    pub fn sd_bus_track_unref(suivi: *mut c_void) -> *mut c_void;
    pub fn sd_bus_message_new_method_call(bus: *mut c_void, m: *mut *mut c_void, a: Texte, chemin: Texte, interface: Texte, nom: Texte) -> c_int;
    pub fn sd_bus_call_async(bus: *mut c_void, slot: *mut *mut c_void, m: *mut c_void, f: Recoit, a_nous: *mut c_void, microsecondes: u64) -> c_int;
    pub fn sd_bus_message_get_cookie(m: *mut c_void, numero: *mut u64) -> c_int;
    pub fn sd_bus_message_get_reply_cookie(m: *mut c_void, numero: *mut u64) -> c_int;
    pub fn sd_bus_message_get_sender(m: *mut c_void) -> Texte;
    pub fn sd_bus_message_get_path(m: *mut c_void) -> Texte;
    pub fn sd_bus_message_is_method_error(m: *mut c_void, nom: Texte) -> c_int;
    pub fn sd_bus_message_read_array(m: *mut c_void, genre: c_char, octets: *mut *const c_void, taille: *mut usize) -> c_int;
    pub fn sd_bus_message_at_end(m: *mut c_void, tout: c_int) -> c_int;
    pub fn sd_bus_message_ref(m: *mut c_void) -> *mut c_void;
    pub fn sd_bus_message_unref(m: *mut c_void) -> *mut c_void;
    pub fn sd_bus_unref(bus: *mut c_void) -> *mut c_void;
    pub fn sd_bus_get_fd(bus: *mut c_void) -> c_int;
    pub fn sd_bus_process(bus: *mut c_void, m: *mut *mut c_void) -> c_int;
    pub fn sd_bus_flush(bus: *mut c_void) -> c_int;
    pub fn sd_bus_request_name(bus: *mut c_void, nom: Texte, options: u64) -> c_int;
    pub fn sd_bus_add_object(bus: *mut c_void, slot: *mut *mut c_void, chemin: Texte, f: Recoit, a_nous: *mut c_void) -> c_int;
    pub fn sd_bus_add_fallback(bus: *mut c_void, slot: *mut *mut c_void, debut: Texte, f: Recoit, a_nous: *mut c_void) -> c_int;
    pub fn sd_bus_emit_signal_to(bus: *mut c_void, a: Texte, chemin: Texte, interface: Texte, nom: Texte, types: Texte, ...) -> c_int;
    pub fn sd_bus_emit_signal(bus: *mut c_void, chemin: Texte, interface: Texte, nom: Texte, types: Texte, ...) -> c_int;
    pub fn sd_bus_reply_method_return(m: *mut c_void, types: Texte, ...) -> c_int;
    pub fn sd_bus_message_new_method_return(m: *mut c_void, reponse: *mut *mut c_void) -> c_int;
    pub fn sd_bus_message_append(m: *mut c_void, types: Texte, ...) -> c_int;
    pub fn sd_bus_message_copy(m: *mut c_void, de: *mut c_void, tout: c_int) -> c_int;
    pub fn sd_bus_message_get_error(m: *mut c_void) -> *const c_void;
    pub fn sd_bus_reply_method_error(m: *mut c_void, erreur: *const c_void) -> c_int;
    pub fn sd_bus_message_set_auto_start(m: *mut c_void, oui: c_int) -> c_int;
    pub fn sd_bus_message_open_container(m: *mut c_void, genre: c_char, contenu: Texte) -> c_int;
    pub fn sd_bus_message_close_container(m: *mut c_void) -> c_int;
    pub fn sd_bus_send(bus: *mut c_void, m: *mut c_void, numero: *mut u64) -> c_int;
    pub fn sd_bus_message_is_method_call(m: *mut c_void, interface: Texte, nom: Texte) -> c_int;
    pub fn sd_bus_message_read(m: *mut c_void, types: Texte, ...) -> c_int;
    pub fn sd_bus_message_skip(m: *mut c_void, types: Texte) -> c_int;
    pub fn sd_bus_message_enter_container(m: *mut c_void, genre: c_char, contenu: Texte) -> c_int;
    pub fn sd_bus_message_exit_container(m: *mut c_void) -> c_int;
    pub fn sd_bus_message_peek_type(m: *mut c_void, genre: *mut c_char, contenu: *mut Texte) -> c_int;
}

const CHEMIN: &CStr = c"/org/freedesktop/Notifications";
const NOM: &CStr = c"org.freedesktop.Notifications";

/// Ce qu'on sait faire, pour les programmes qui le demandent avant de parler.
const DESCRIPTION: &CStr = c"<!DOCTYPE node PUBLIC \"-//freedesktop//DTD D-BUS Object Introspection 1.0//EN\" \"http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd\">
<node><interface name=\"org.freedesktop.Notifications\">
<method name=\"Notify\"><arg type=\"s\" direction=\"in\"/><arg type=\"u\" direction=\"in\"/><arg type=\"s\" direction=\"in\"/><arg type=\"s\" direction=\"in\"/><arg type=\"s\" direction=\"in\"/><arg type=\"as\" direction=\"in\"/><arg type=\"a{sv}\" direction=\"in\"/><arg type=\"i\" direction=\"in\"/><arg type=\"u\" direction=\"out\"/></method>
<method name=\"CloseNotification\"><arg type=\"u\" direction=\"in\"/></method>
<method name=\"GetCapabilities\"><arg type=\"as\" direction=\"out\"/></method>
<method name=\"GetServerInformation\"><arg type=\"s\" direction=\"out\"/><arg type=\"s\" direction=\"out\"/><arg type=\"s\" direction=\"out\"/><arg type=\"s\" direction=\"out\"/></method>
<signal name=\"NotificationClosed\"><arg type=\"u\"/><arg type=\"u\"/></signal>
<signal name=\"ActionInvoked\"><arg type=\"u\"/><arg type=\"s\"/></signal>
</interface></node>";

/// Ce qu'une appli demande d'afficher.
#[derive(Default, Debug)]
pub struct Annonce {
    pub id: u32,
    pub nom: String,
    pub icone: String,
    pub titre: String,
    pub corps: String,
    /// La clé qu'on lui renvoie, et les mots du bouton.
    pub actions: Vec<(String, String)>,
    /// L'identifiant de l'appli, sans danger dans une commande. Vide : inconnue.
    pub appli: String,
    pub image: String,
    pub urgente: bool,
    /// À ne pas garder dans la liste.
    pub passagere: bool,
    /// Une alarme qui sonne (arc/src/reveils.rs).
    pub reveil: bool,
}

impl Annonce {
    pub fn mots(&self) -> String {
        [&*self.titre, &*self.corps].join(". ")
    }
}

pub enum Demande {
    Montre(Annonce),
    Retire(u32),
    Verrouille,
    /// Une appli dit que quelqu'un est là.
    Present,
    /// Paramètres change les écrans, pour garder ce choix ou juste pour voir.
    Ecrans(Vec<Place>, bool),
    /// Une appli veut une capture d'écran.
    Capture,
    /// Les petites icônes de la barre ont changé, ou l'une d'elles répond avec son menu (signets.rs).
    Signets,
    MenuSignet(u32, Vec<Entree>),
}

/// Une appli garde le PC éveillé.
struct Tenu {
    /// Ce qu'on lui a rendu, ou le chemin que le portail lui a donné, et son identifiant.
    numero: u32,
    chemin: String,
    appli: String,
    /// L'écran aussi reste allumé.
    ecran: bool,
    /// Vide dès que l'appli, ou le portail, s'en va.
    suivi: *mut c_void,
}

impl Tenu {
    /// SAFETY : le bus de ce suivi est encore ouvert.
    unsafe fn la(&self) -> bool {
        sd_bus_track_count(self.suivi) > 0
    }
}

#[derive(Default)]
struct Boite {
    dernier: u32,
    demandes: Vec<Demande>,
    tenus: Vec<Tenu>,
    /// Les écrans, tels que Paramètres les voit. Le numéro change avec eux.
    serie: u32,
    dalles: Vec<Dalle>,
    places: Vec<Place>,
    /// L'appli qui attend sa capture.
    capture: Option<*mut c_void>,
}

pub struct Bus {
    bus: *mut c_void,
    boite: *mut Boite,
    pub signets: Signets,
    pub lecteur: Lecteur,
}

/// Une appli peut envoyer n'importe quoi : on coupe.
pub unsafe fn mots(t: Texte, max: usize) -> String {
    if t.is_null() { String::new() } else { CStr::from_ptr(t).to_string_lossy().chars().filter(|c| !c.is_control() || c.is_whitespace()).take(max).collect() }
}

/// Un identifiant d'appli ne contient rien d'autre : il finira dans une commande.
fn identifiant(t: String) -> String {
    if t.starts_with(|c: char| c.is_ascii_alphanumeric()) && t.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) { t } else { String::new() }
}

/// Notify(nom, à remplacer, icône, titre, corps, [clé, mots, …], {options}, durée)
unsafe fn annonce(m: *mut c_void) -> Result<Annonce, c_int> {
    let ok = |r: c_int| if r < 0 { Err(r) } else { Ok(r) };
    let (mut nom, mut icone, mut titre, mut corps, mut id): (Texte, Texte, Texte, Texte, u32) = (null(), null(), null(), null(), 0);
    ok(sd_bus_message_read(m, c"susss".as_ptr(), &mut nom as *mut Texte, &mut id as *mut u32, &mut icone as *mut Texte, &mut titre as *mut Texte, &mut corps as *mut Texte))?;
    let mut a = Annonce { id, nom: mots(nom, 60), icone: mots(icone, 400), titre: mots(titre, 200), corps: mots(corps, 1000), ..Default::default() };
    ok(sd_bus_message_enter_container(m, b'a' as c_char, c"s".as_ptr()))?;
    loop {
        let (mut cle, mut dit): (Texte, Texte) = (null(), null());
        if ok(sd_bus_message_read(m, c"s".as_ptr(), &mut cle as *mut Texte))? == 0 || ok(sd_bus_message_read(m, c"s".as_ptr(), &mut dit as *mut Texte))? == 0 {
            break;
        }
        if a.actions.len() < 8 {
            a.actions.push((mots(cle, 200), mots(dit, 40)));
        }
    }
    ok(sd_bus_message_exit_container(m))?;
    ok(sd_bus_message_enter_container(m, b'a' as c_char, c"{sv}".as_ptr()))?;
    while ok(sd_bus_message_enter_container(m, b'e' as c_char, c"sv".as_ptr()))? > 0 {
        let (mut cle, mut contenu): (Texte, Texte) = (null(), null());
        ok(sd_bus_message_read(m, c"s".as_ptr(), &mut cle as *mut Texte))?;
        ok(sd_bus_message_peek_type(m, null_mut(), &mut contenu))?;
        let mot = || -> Result<String, c_int> {
            let mut t: Texte = null();
            ok(sd_bus_message_read(m, c"v".as_ptr(), c"s".as_ptr(), &mut t as *mut Texte))?;
            Ok(mots(t, 400))
        };
        match (mots(cle, 40).as_str(), mots(contenu, 4).as_str()) {
            ("desktop-entry", "s") => a.appli = identifiant(mot()?),
            ("image-path" | "image_path", "s") => a.image = mot()?,
            ("urgency", "y") => {
                let mut u = 1u8;
                ok(sd_bus_message_read(m, c"v".as_ptr(), c"y".as_ptr(), &mut u as *mut u8))?;
                a.urgente = u == 2;
            }
            ("transient", "b") => {
                let mut b: c_int = 0;
                ok(sd_bus_message_read(m, c"v".as_ptr(), c"b".as_ptr(), &mut b as *mut c_int))?;
                a.passagere = b != 0;
            }
            ("x-teraoctet-reveil", "b") => {
                let mut b: c_int = 0;
                ok(sd_bus_message_read(m, c"v".as_ptr(), c"b".as_ptr(), &mut b as *mut c_int))?;
                a.reveil = b != 0;
            }
            _ => {
                ok(sd_bus_message_skip(m, c"v".as_ptr()))?;
            }
        }
        ok(sd_bus_message_exit_container(m))?;
    }
    ok(sd_bus_message_exit_container(m))?;
    Ok(a)
}

unsafe extern "C" fn recoit(m: *mut c_void, boite: *mut c_void, _: *mut c_void) -> c_int {
    let boite = &mut *boite.cast::<Boite>();
    let est = |nom: &CStr| sd_bus_message_is_method_call(m, NOM.as_ptr(), nom.as_ptr()) > 0;
    if est(c"Notify") {
        let mut a = match annonce(m) {
            Ok(a) => a,
            Err(e) => return e,
        };
        if a.id == 0 {
            boite.dernier = boite.dernier.wrapping_add(1).max(1);
            a.id = boite.dernier;
        }
        let id = a.id;
        boite.demandes.push(Demande::Montre(a));
        return sd_bus_reply_method_return(m, c"u".as_ptr(), id);
    }
    if est(c"CloseNotification") {
        let mut id = 0u32;
        let r = sd_bus_message_read(m, c"u".as_ptr(), &mut id as *mut u32);
        if r < 0 {
            return r;
        }
        boite.demandes.push(Demande::Retire(id));
        return sd_bus_reply_method_return(m, null());
    }
    if est(c"GetCapabilities") {
        return sd_bus_reply_method_return(m, c"as".as_ptr(), 3 as c_int, c"body".as_ptr(), c"actions".as_ptr(), c"persistence".as_ptr());
    }
    if sd_bus_message_is_method_call(m, c"org.freedesktop.DBus.Introspectable".as_ptr(), c"Introspect".as_ptr()) > 0 {
        return sd_bus_reply_method_return(m, c"s".as_ptr(), DESCRIPTION.as_ptr());
    }
    if est(c"GetServerInformation") {
        return sd_bus_reply_method_return(m, c"ssss".as_ptr(), c"Teraoctet".as_ptr(), c"Teraoctet".as_ptr(), c"5.0".as_ptr(), c"1.2".as_ptr());
    }
    0
}

const ECRAN: &CStr = c"org.freedesktop.ScreenSaver";

unsafe extern "C" fn ecran(m: *mut c_void, boite: *mut c_void, _: *mut c_void) -> c_int {
    let boite = &mut *boite.cast::<Boite>();
    let est = |nom: &CStr| sd_bus_message_is_method_call(m, ECRAN.as_ptr(), nom.as_ptr()) > 0;
    if est(c"Inhibit") {
        return match boite.tiens(m, String::new(), String::new(), true) {
            Ok(n) => sd_bus_reply_method_return(m, c"u".as_ptr(), n),
            Err(e) => e,
        };
    }
    if est(c"UnInhibit") {
        let mut id = 0u32;
        let r = sd_bus_message_read(m, c"u".as_ptr(), &mut id as *mut u32);
        if r < 0 {
            return r;
        }
        boite.rends(|t| t.chemin.is_empty() && t.numero == id);
    } else if est(c"Lock") {
        boite.demandes.push(Demande::Verrouille);
    } else if est(c"SimulateUserActivity") {
        boite.demandes.push(Demande::Present);
    } else if est(c"GetActive") {
        return sd_bus_reply_method_return(m, c"b".as_ptr(), 0 as c_int);
    } else {
        return 0;
    }
    sd_bus_reply_method_return(m, null())
}

const AFFICHAGE: &CStr = c"org.gnome.Mutter.DisplayConfig";
const CHEMIN_AFFICHAGE: &CStr = c"/org/gnome/Mutter/DisplayConfig";

pub fn bien(r: c_int) -> Result<c_int, c_int> {
    if r < 0 { Err(r) } else { Ok(r) }
}

/// La page « Écrans » de Paramètres. Le contrat est celui de Mutter (data/dbus-interfaces/org.gnome.Mutter.DisplayConfig.xml).
unsafe extern "C" fn affichage(m: *mut c_void, boite: *mut c_void, _: *mut c_void) -> c_int {
    let boite = &mut *boite.cast::<Boite>();
    let est = |interface: &CStr, nom: &CStr| sd_bus_message_is_method_call(m, interface.as_ptr(), nom.as_ptr()) > 0;
    if est(AFFICHAGE, c"GetCurrentState") {
        let mut r = null_mut();
        let fin = bien(sd_bus_message_new_method_return(m, &mut r)).and_then(|_| dis_les_ecrans(r, boite)).and_then(|()| bien(sd_bus_send(null_mut(), r, null_mut())));
        sd_bus_message_unref(r);
        return fin.map_or_else(|e| e, |_| 1);
    }
    if est(AFFICHAGE, c"ApplyMonitorsConfig") {
        return match lis_les_ecrans(m, boite) {
            Ok((places, methode)) => {
                // 0 : « est-ce que ça irait ? »
                if methode > 0 {
                    boite.demandes.push(Demande::Ecrans(places, methode == 2));
                }
                sd_bus_reply_method_return(m, null())
            }
            Err(e) => e,
        };
    }
    let exterieur = boite.dalles.iter().any(|d| !d.interne) as c_int;
    if est(PROPRIETES, c"GetAll") {
        #[rustfmt::skip]
        return sd_bus_reply_method_return(m, c"a{sv}".as_ptr(), 5 as c_int,
            c"ApplyMonitorsConfigAllowed".as_ptr(), c"b".as_ptr(), 1 as c_int,
            c"NightLightSupported".as_ptr(), c"b".as_ptr(), 0 as c_int,
            c"PanelOrientationManaged".as_ptr(), c"b".as_ptr(), 0 as c_int,
            c"HasExternalMonitor".as_ptr(), c"b".as_ptr(), exterieur,
            c"PowerSaveMode".as_ptr(), c"i".as_ptr(), 0 as c_int);
    }
    if est(PROPRIETES, c"Get") {
        let (mut interface, mut nom): (Texte, Texte) = (null(), null());
        let r = sd_bus_message_read(m, c"ss".as_ptr(), &mut interface as *mut Texte, &mut nom as *mut Texte);
        if r < 0 {
            return r;
        }
        let (genre, v) = match mots(nom, 40).as_str() {
            "ApplyMonitorsConfigAllowed" => (c"b", 1),
            "NightLightSupported" | "PanelOrientationManaged" => (c"b", 0),
            "HasExternalMonitor" => (c"b", exterieur),
            "PowerSaveMode" => (c"i", 0),
            _ => return 0,
        };
        return sd_bus_reply_method_return(m, c"v".as_ptr(), genre.as_ptr(), v as c_int);
    }
    0
}

const PORTAIL: &CStr = c"org.freedesktop.impl.portal.desktop.teraoctet";

/// Ce que d'autres savent faire : la fenêtre de Fichiers pour « Ouvrir un fichier », et des morceaux de GNOME. Le portail les chargerait
/// tous dès la première appli ouverte, qui les attendrait ; en passant par ici, ils ne sont lancés que si on s'en sert.
const FICHIERS: &CStr = c"org.gnome.Nautilus";
const DE_GNOME: &CStr = c"org.freedesktop.impl.portal.desktop.gnome";
const AILLEURS: [(&CStr, &CStr, &CStr); 6] = [
    (FICHIERS, c"org.freedesktop.impl.portal.FileChooser", c"OpenFile"),
    (FICHIERS, c"org.freedesktop.impl.portal.FileChooser", c"SaveFile"),
    (FICHIERS, c"org.freedesktop.impl.portal.FileChooser", c"SaveFiles"),
    (DE_GNOME, c"org.freedesktop.impl.portal.Wallpaper", c"SetWallpaperURI"),
    (DE_GNOME, c"org.freedesktop.impl.portal.Background", c"EnableAutostart"),
    (DE_GNOME, c"org.freedesktop.impl.portal.Usb", c"AcquireDevices"),
];

/// SAFETY : `m` est une demande qu'on vient de recevoir, pas encore lue.
unsafe fn demande_ailleurs(m: *mut c_void, (qui, interface, nom): (&CStr, &CStr, &CStr)) -> Result<(), c_int> {
    let (bus, mut n) = (sd_bus_message_get_bus(m), null_mut());
    bien(sd_bus_message_new_method_call(bus, &mut n, qui.as_ptr(), sd_bus_message_get_path(m), interface.as_ptr(), nom.as_ptr()))?;
    // Aucune limite de temps : on peut chercher son fichier une heure.
    let r = bien(sd_bus_message_copy(n, m, 1)).and_then(|_| bien(sd_bus_call_async(bus, null_mut(), n, ailleurs_repond, m, u64::MAX)));
    sd_bus_message_unref(n);
    r?;
    sd_bus_message_ref(m);
    Ok(())
}

unsafe extern "C" fn ailleurs_repond(r: *mut c_void, m: *mut c_void, _: *mut c_void) -> c_int {
    if sd_bus_message_is_method_error(r, null()) > 0 {
        sd_bus_reply_method_error(m, sd_bus_message_get_error(r));
    } else {
        let mut n = null_mut();
        if sd_bus_message_new_method_return(m, &mut n) >= 0 && sd_bus_message_copy(n, r, 1) >= 0 {
            sd_bus_send(null_mut(), n, null_mut());
        }
        sd_bus_message_unref(n);
    }
    sd_bus_message_unref(m);
    0
}

/// Une appli demande une capture (org.freedesktop.impl.portal.Screenshot). On se dit en version 1 : le portail ne pose pas de
/// question, c'est notre écran de choix qui la pose. Réponse : 0 et l'image, 1 si on y renonce, 2 si on ne peut pas.
unsafe extern "C" fn portail(m: *mut c_void, boite: *mut c_void, _: *mut c_void) -> c_int {
    let boite = &mut *boite.cast::<Boite>();
    let est = |interface: &CStr, nom: &CStr| sd_bus_message_is_method_call(m, interface.as_ptr(), nom.as_ptr()) > 0;
    const CAPTURE: &CStr = c"org.freedesktop.impl.portal.Screenshot";
    if est(CAPTURE, c"Screenshot") && boite.capture.is_none() {
        boite.capture = Some(sd_bus_message_ref(m));
        boite.demandes.push(Demande::Capture);
        return 1;
    }
    if est(CAPTURE, c"Screenshot") || est(CAPTURE, c"PickColor") {
        return sd_bus_reply_method_return(m, c"ua{sv}".as_ptr(), 2u32, 0 as c_int);
    }
    // Une appli travaille (org.freedesktop.impl.portal.Inhibit). Le portail ferme la demande quand elle a fini, ou quand elle s'en va.
    const TIENT: &CStr = c"org.freedesktop.impl.portal.Inhibit";
    if est(TIENT, c"Inhibit") {
        let (mut chemin, mut appli, mut fenetre, mut quoi): (Texte, Texte, Texte, u32) = (null(), null(), null(), 0);
        let r = sd_bus_message_read(m, c"ossu".as_ptr(), &mut chemin as *mut Texte, &mut appli as *mut Texte, &mut fenetre as *mut Texte, &mut quoi as *mut u32);
        if r < 0 {
            return r;
        }
        // 4 : pas de veille ; 8 : pas d'écran noir. Changer de compte ou fermer la session (1 et 2), c'est à toi d'en décider.
        if quoi & 12 != 0 {
            if let Err(e) = boite.tiens(m, mots(chemin, 400), identifiant(mots(appli, 200)), quoi & 8 != 0) {
                return e;
            }
        }
        return sd_bus_reply_method_return(m, null());
    }
    if est(TIENT, c"CreateMonitor") {
        return sd_bus_reply_method_return(m, c"u".as_ptr(), 2u32);
    }
    if est(c"org.freedesktop.impl.portal.Request", c"Close") {
        let chemin = mots(sd_bus_message_get_path(m), 400);
        if boite.tenus.iter().any(|t| t.chemin == chemin) {
            boite.rends(|t| t.chemin == chemin);
        } else {
            // La fenêtre de Fichiers, si elle est encore là.
            let mut n = null_mut();
            if sd_bus_message_new_method_call(sd_bus_message_get_bus(m), &mut n, FICHIERS.as_ptr(), sd_bus_message_get_path(m), c"org.freedesktop.impl.portal.Request".as_ptr(), c"Close".as_ptr()) >= 0 {
                sd_bus_message_set_auto_start(n, 0);
                sd_bus_send(null_mut(), n, null_mut());
            }
            sd_bus_message_unref(n);
        }
        return sd_bus_reply_method_return(m, null());
    }
    for ailleurs in AILLEURS {
        if est(ailleurs.1, ailleurs.2) {
            return demande_ailleurs(m, ailleurs).map_or_else(|e| e, |()| 1);
        }
    }
    // Pour « arc pause » : les applis qui ont demandé à continuer.
    if est(c"org.teraoctet.Bureau", c"Occupees") {
        let noms: Vec<_> = boite.tenus.iter().filter(|t| t.la()).map(|t| t.appli.as_str()).collect();
        return sd_bus_reply_method_return(m, c"s".as_ptr(), CString::new(noms.join(" ")).unwrap_or_default().as_ptr());
    }
    if est(PROPRIETES, c"GetAll") {
        return sd_bus_reply_method_return(m, c"a{sv}".as_ptr(), 1 as c_int, c"version".as_ptr(), c"u".as_ptr(), 1u32);
    }
    0
}

/// L'adresse d'un fichier, comme les applis se la passent.
fn adresse(f: &Path) -> String {
    f.as_os_str().as_bytes().iter().fold(String::from("file://"), |t, b| if b.is_ascii_alphanumeric() || b"/-._~".contains(b) { t + &char::from(*b).to_string() } else { t + &format!("%{b:02X}") })
}

/// ua((ssss)a(siiddada{sv})a{sv})a(iiduba(ssss)a{sv})a{sv}
unsafe fn dis_les_ecrans(r: *mut c_void, b: &Boite) -> Result<(), c_int> {
    let ouvre = |genre: u8, contenu: &CStr| bien(sd_bus_message_open_container(r, genre as c_char, contenu.as_ptr()));
    let ferme = || bien(sd_bus_message_close_container(r));
    let c = |t: &str| CString::new(t).unwrap_or_default();
    let carte = |d: &Dalle| {
        let [prise, marque, modele, numero] = [&d.nom, &d.marque, &d.modele, &d.numero].map(|t| c(t));
        bien(sd_bus_message_append(r, c"(ssss)".as_ptr(), prise.as_ptr(), marque.as_ptr(), modele.as_ptr(), numero.as_ptr()))
    };
    bien(sd_bus_message_append(r, c"u".as_ptr(), b.serie))?;
    ouvre(b'a', c"((ssss)a(siiddada{sv})a{sv})")?;
    for d in &b.dalles {
        let montre = b.places.iter().flat_map(|p| &p.dalles).find(|(n, _)| *n == d.nom).map(|(_, m)| *m);
        ouvre(b'r', c"(ssss)a(siiddada{sv})a{sv}")?;
        carte(d)?;
        ouvre(b'a', c"(siiddada{sv})")?;
        for (i, mode) in d.modes.iter().enumerate() {
            ouvre(b'r', c"siiddada{sv}")?;
            bien(sd_bus_message_append(r, c"siidd".as_ptr(), c(&numero_de_mode(*mode)).as_ptr(), mode.0, mode.1, mode.2, d.echelle(*mode, false)))?;
            ouvre(b'a', c"d")?;
            for e in echelles(*mode) {
                bien(sd_bus_message_append(r, c"d".as_ptr(), e))?;
            }
            ferme()?;
            #[rustfmt::skip]
            bien(sd_bus_message_append(r, c"a{sv}".as_ptr(), 2 as c_int,
                c"is-current".as_ptr(), c"b".as_ptr(), (montre == Some(*mode)) as c_int,
                c"is-preferred".as_ptr(), c"b".as_ptr(), (i == d.prefere) as c_int))?;
            ferme()?;
        }
        ferme()?;
        #[rustfmt::skip]
        bien(sd_bus_message_append(r, c"a{sv}".as_ptr(), 4 as c_int,
            c"display-name".as_ptr(), c"s".as_ptr(), c(&d.titre()).as_ptr(),
            c"is-builtin".as_ptr(), c"b".as_ptr(), d.interne as c_int,
            c"width-mm".as_ptr(), c"i".as_ptr(), d.mm.0 as c_int,
            c"height-mm".as_ptr(), c"i".as_ptr(), d.mm.1 as c_int))?;
        ferme()?;
    }
    ferme()?;
    ouvre(b'a', c"(iiduba(ssss)a{sv})")?;
    for p in &b.places {
        ouvre(b'r', c"iiduba(ssss)a{sv}")?;
        bien(sd_bus_message_append(r, c"iidub".as_ptr(), p.coin.0, p.coin.1, p.echelle, p.sens, p.premier as c_int))?;
        ouvre(b'a', c"(ssss)")?;
        for (nom, _) in &p.dalles {
            if let Some(d) = b.dalles.iter().find(|d| d.nom == *nom) {
                carte(d)?;
            }
        }
        ferme()?;
        bien(sd_bus_message_append(r, c"a{sv}".as_ptr(), 0 as c_int))?;
        ferme()?;
    }
    ferme()?;
    // 1 : les places sont en points, pas en pixels.
    bien(sd_bus_message_append(r, c"a{sv}".as_ptr(), 2 as c_int, c"layout-mode".as_ptr(), c"u".as_ptr(), 1u32, c"supports-mirroring".as_ptr(), c"b".as_ptr(), 1 as c_int))?;
    Ok(())
}

/// uua(iiduba(ssa{sv}))a{sv} : le numéro qu'on avait dit, pour voir ou pour garder, et les places voulues.
unsafe fn lis_les_ecrans(m: *mut c_void, b: &Boite) -> Result<(Vec<Place>, u32), c_int> {
    let (mut serie, mut methode) = (0u32, 0u32);
    bien(sd_bus_message_read(m, c"uu".as_ptr(), &mut serie as *mut u32, &mut methode as *mut u32))?;
    if serie != b.serie || methode > 2 {
        return Err(-libc::ESTALE);
    }
    let mut places = Vec::new();
    bien(sd_bus_message_enter_container(m, b'a' as c_char, c"(iiduba(ssa{sv}))".as_ptr()))?;
    while bien(sd_bus_message_enter_container(m, b'r' as c_char, c"iiduba(ssa{sv})".as_ptr()))? > 0 {
        let (mut x, mut y, mut echelle, mut sens, mut premier) = (0i32, 0i32, 1f64, 0u32, 0 as c_int);
        bien(sd_bus_message_read(m, c"iidub".as_ptr(), &mut x as *mut i32, &mut y as *mut i32, &mut echelle as *mut f64, &mut sens as *mut u32, &mut premier as *mut c_int))?;
        let mut dalles = Vec::new();
        bien(sd_bus_message_enter_container(m, b'a' as c_char, c"(ssa{sv})".as_ptr()))?;
        while bien(sd_bus_message_enter_container(m, b'r' as c_char, c"ssa{sv}".as_ptr()))? > 0 {
            let (mut nom, mut mode): (Texte, Texte) = (null(), null());
            bien(sd_bus_message_read(m, c"ss".as_ptr(), &mut nom as *mut Texte, &mut mode as *mut Texte))?;
            dalles.push((mots(nom, 40), mode_de(&mots(mode, 40)).ok_or(-libc::EINVAL)?));
            bien(sd_bus_message_skip(m, c"a{sv}".as_ptr()))?;
            bien(sd_bus_message_exit_container(m))?;
        }
        bien(sd_bus_message_exit_container(m))?;
        bien(sd_bus_message_exit_container(m))?;
        places.push(Place { dalles, coin: (x, y), echelle, sens, premier: premier != 0 });
        if places.len() > 16 {
            return Err(-libc::EINVAL);
        }
    }
    bien(sd_bus_message_exit_container(m))?;
    if valide(&places, &b.dalles) { Ok((places, methode)) } else { Err(-libc::EINVAL) }
}

impl Boite {
    /// Garde le PC éveillé tant que l'expéditeur de `m` est là. Rend le numéro de la demande.
    unsafe fn tiens(&mut self, m: *mut c_void, chemin: String, appli: String, ecran: bool) -> Result<u32, c_int> {
        self.rends(|t| !t.la());
        if self.tenus.len() >= 100 {
            return Err(-libc::ENOBUFS);
        }
        let mut suivi = null_mut();
        bien(sd_bus_track_new(sd_bus_message_get_bus(m), &mut suivi, None, null_mut()))?;
        if let Err(e) = bien(sd_bus_track_add_sender(suivi, m)) {
            sd_bus_track_unref(suivi);
            return Err(e);
        }
        self.dernier = self.dernier.wrapping_add(1).max(1);
        self.tenus.push(Tenu { numero: self.dernier, chemin, appli, ecran, suivi });
        Ok(self.dernier)
    }

    /// SAFETY : le bus de ces suivis est encore ouvert.
    unsafe fn rends(&mut self, lesquels: impl Fn(&Tenu) -> bool) {
        self.tenus.retain(|t| {
            let part = lesquels(t);
            if part {
                sd_bus_track_unref(t.suivi);
            }
            !part
        });
    }
}

pub fn ok(r: c_int) -> std::io::Result<c_int> {
    if r < 0 { Err(std::io::Error::from_raw_os_error(-r)) } else { Ok(r) }
}

/// SAFETY : `bus` est ouvert, et ce qu'il prête à ses fonctions vit encore.
unsafe fn avale(bus: *mut c_void) -> std::io::Result<()> {
    while ok(sd_bus_process(bus, null_mut()))? > 0 {}
    Ok(())
}

/// Ce que disent logind et le capteur de position.
pub enum Nouvelle {
    Endort,
    Reveille,
    Verrouille,
    Deverrouille,
    /// Le capteur sent qu'on a tourné l'écran : « normal », « left-up »…
    Penche(String),
    /// Une appli demande les droits de l'administrateur, ou n'attend plus la réponse (admin.rs).
    Admin(Question),
    AdminFini(String),
    /// Une clé USB ou un disque : son chemin chez udisks, et si on vient de le brancher. Puis le dossier où il est ouvert (disques.rs).
    Disque(CString, bool),
    Monte(String),
    /// earlyoom a dû fermer un programme (memoire.rs).
    Memoire(String),
}

/// polkit attend de savoir si c'est bien quelqu'un qui en a le droit.
pub struct Question {
    m: *mut c_void,
    pub jeton: String,
    pub pourquoi: String,
    /// Les comptes qui ont le droit.
    pub comptes: Vec<u32>,
}

impl Question {
    /// `false` : on y a renoncé. Un « oui » ne donne aucun droit : c'est le programme de polkit qui lui a déjà dit que le mot de passe est bon.
    pub fn rends(self, oui: bool) {
        // SAFETY : la demande a été gardée avec sd_bus_message_ref.
        unsafe {
            if oui {
                sd_bus_reply_method_return(self.m, null());
            } else {
                sd_bus_reply_method_errorf(self.m, c"org.freedesktop.PolicyKit1.Error.Cancelled".as_ptr(), c"%s".as_ptr(), c"Annulé".as_ptr());
            }
            sd_bus_flush(sd_bus_message_get_bus(self.m));
            sd_bus_message_unref(self.m);
        }
    }
}

const LOGIND: &CStr = c"org.freedesktop.login1";
const CHEMIN_LOGIND: &CStr = c"/org/freedesktop/login1";
const GERANT: &CStr = c"org.freedesktop.login1.Manager";
const SEANCE: &CStr = c"org.freedesktop.login1.Session";
/// iio-sensor-proxy. Son interface porte le même nom que lui.
const CAPTEUR: &CStr = c"net.hadess.SensorProxy";
const CHEMIN_CAPTEUR: &CStr = c"/net/hadess/SensorProxy";
pub const PROPRIETES: &CStr = c"org.freedesktop.DBus.Properties";
/// earlyoom, quand la mémoire est pleine.
const FAIM: &CStr = c"net.nuetzlich.SystemNotifications";

pub struct Systeme {
    bus: *mut c_void,
    boite: *mut Vec<Nouvelle>,
    /// Tant qu'on le tient, le PC attend avant de s'endormir (cinq secondes au plus).
    retient: Option<OwnedFd>,
    /// Le bouton du PC est pour nous : sinon, logind éteindrait tout de suite.
    _bouton: Option<OwnedFd>,
}

unsafe extern "C" fn nouvelle(m: *mut c_void, boite: *mut c_void, _: *mut c_void) -> c_int {
    let est = |interface: &CStr, nom: &CStr| sd_bus_message_is_signal(m, interface.as_ptr(), nom.as_ptr()) > 0;
    let boite = &mut *boite.cast::<Vec<Nouvelle>>();
    if est(GERANT, c"PrepareForSleep") {
        let mut dort: c_int = 0;
        if sd_bus_message_read(m, c"b".as_ptr(), &mut dort as *mut c_int) > 0 {
            boite.push(if dort != 0 { Nouvelle::Endort } else { Nouvelle::Reveille });
        }
    } else if est(SEANCE, c"Lock") {
        boite.push(Nouvelle::Verrouille);
    } else if est(SEANCE, c"Unlock") {
        boite.push(Nouvelle::Deverrouille);
    } else if est(PROPRIETES, c"PropertiesChanged") {
        boite.push(Nouvelle::Penche(String::new()));
    } else if est(FAIM, c"Notify") {
        let (mut titre, mut corps): (Texte, Texte) = (null(), null());
        if sd_bus_message_read(m, c"ss".as_ptr(), &mut titre as *mut Texte, &mut corps as *mut Texte) > 0 {
            boite.push(Nouvelle::Memoire(mots(corps, 80)));
        }
    }
    0
}

/// Le capteur s'est mis au travail, ou il n'y en a pas : on lira le sens de toute façon.
unsafe extern "C" fn capteur_pret(_: *mut c_void, boite: *mut c_void, _: *mut c_void) -> c_int {
    (*boite.cast::<Vec<Nouvelle>>()).push(Nouvelle::Penche(String::new()));
    0
}

const POLKIT: &CStr = c"org.freedesktop.PolicyKit1";
const AGENT: &CStr = c"org.freedesktop.PolicyKit1.AuthenticationAgent";
const CHEMIN_AGENT: &CStr = c"/org/teraoctet/Admin";
const UDISKS: &CStr = c"org.freedesktop.UDisks2";
const CHEMIN_UDISKS: &CStr = c"/org/freedesktop/UDisks2";
const OBJETS: &CStr = c"org.freedesktop.DBus.ObjectManager";

/// BeginAuthentication(action, pourquoi, icône, {détails}, jeton, [(genre, {uid})])
unsafe fn question(m: *mut c_void) -> Result<Question, c_int> {
    let (mut action, mut pourquoi, mut icone, mut jeton): (Texte, Texte, Texte, Texte) = (null(), null(), null(), null());
    bien(sd_bus_message_read(m, c"sss".as_ptr(), &mut action as *mut Texte, &mut pourquoi as *mut Texte, &mut icone as *mut Texte))?;
    bien(sd_bus_message_skip(m, c"a{ss}".as_ptr()))?;
    bien(sd_bus_message_read(m, c"s".as_ptr(), &mut jeton as *mut Texte))?;
    let mut comptes = Vec::new();
    bien(sd_bus_message_enter_container(m, b'a' as c_char, c"(sa{sv})".as_ptr()))?;
    while bien(sd_bus_message_enter_container(m, b'r' as c_char, c"sa{sv}".as_ptr()))? > 0 {
        let mut genre: Texte = null();
        bien(sd_bus_message_read(m, c"s".as_ptr(), &mut genre as *mut Texte))?;
        bien(sd_bus_message_enter_container(m, b'a' as c_char, c"{sv}".as_ptr()))?;
        while bien(sd_bus_message_enter_container(m, b'e' as c_char, c"sv".as_ptr()))? > 0 {
            let mut cle: Texte = null();
            bien(sd_bus_message_read(m, c"s".as_ptr(), &mut cle as *mut Texte))?;
            if mots(genre, 40) == "unix-user" && mots(cle, 40) == "uid" {
                let mut uid = 0u32;
                bien(sd_bus_message_read(m, c"v".as_ptr(), c"u".as_ptr(), &mut uid as *mut u32))?;
                comptes.push(uid);
            } else {
                bien(sd_bus_message_skip(m, c"v".as_ptr()))?;
            }
            bien(sd_bus_message_exit_container(m))?;
        }
        bien(sd_bus_message_exit_container(m))?;
        bien(sd_bus_message_exit_container(m))?;
    }
    bien(sd_bus_message_exit_container(m))?;
    Ok(Question { m: sd_bus_message_ref(m), jeton: mots(jeton, 1000), pourquoi: crate::admin::en_francais(mots(pourquoi, 600)), comptes })
}

/// polkit nous parle. Le bus du système ne laisse personne d'autre que lui le faire.
unsafe extern "C" fn admin(m: *mut c_void, boite: *mut c_void, _: *mut c_void) -> c_int {
    let boite = &mut *boite.cast::<Vec<Nouvelle>>();
    let est = |nom: &CStr| sd_bus_message_is_method_call(m, AGENT.as_ptr(), nom.as_ptr()) > 0;
    if est(c"BeginAuthentication") {
        return question(m).map_or_else(|e| e, |q| {
            boite.push(Nouvelle::Admin(q));
            1
        });
    }
    if est(c"CancelAuthentication") {
        let mut jeton: Texte = null();
        let r = sd_bus_message_read(m, c"s".as_ptr(), &mut jeton as *mut Texte);
        if r < 0 {
            return r;
        }
        boite.push(Nouvelle::AdminFini(mots(jeton, 1000)));
        return sd_bus_reply_method_return(m, null());
    }
    0
}

/// Dit à polkit que, dans cette session, c'est nous qui demandons le mot de passe.
unsafe fn inscris(bus: *mut c_void) -> c_int {
    let var = |nom: &str| CString::new(std::env::var(nom).unwrap_or_default()).unwrap_or_default();
    let (seance, langue) = (var("XDG_SESSION_ID"), var("LANG"));
    sd_bus_call_method_async(
        bus,
        null_mut(),
        POLKIT.as_ptr(),
        c"/org/freedesktop/PolicyKit1/Authority".as_ptr(),
        c"org.freedesktop.PolicyKit1.Authority".as_ptr(),
        c"RegisterAuthenticationAgent".as_ptr(),
        inscrit,
        null_mut(),
        c"(sa{sv})ss".as_ptr(),
        c"unix-session".as_ptr(),
        1 as c_int,
        c"session-id".as_ptr(),
        c"s".as_ptr(),
        seance.as_ptr(),
        langue.as_ptr(),
        CHEMIN_AGENT.as_ptr(),
    )
}

unsafe extern "C" fn inscrit(m: *mut c_void, _: *mut c_void, _: *mut c_void) -> c_int {
    println!("mot de passe administrateur : {}", if sd_bus_message_is_method_error(m, null()) > 0 { "polkit a refusé" } else { "à nous" });
    0
}

/// polkit a redémarré, après une mise à jour par exemple : il ne nous connaît plus.
unsafe extern "C" fn polkit_change(m: *mut c_void, _: *mut c_void, _: *mut c_void) -> c_int {
    let (mut nom, mut avant, mut apres): (Texte, Texte, Texte) = (null(), null(), null());
    let r = sd_bus_message_read(m, c"sss".as_ptr(), &mut nom as *mut Texte, &mut avant as *mut Texte, &mut apres as *mut Texte);
    if r > 0 && !mots(apres, 10).is_empty() {
        inscris(sd_bus_message_get_bus(m));
    }
    0
}

/// Un objet de udisks : son chemin, si c'est un disque à ouvrir tout seul.
unsafe fn disque(m: *mut c_void) -> Result<Option<CString>, c_int> {
    let (mut chemin, mut fichiers, mut seul): (Texte, bool, bool) = (null(), false, false);
    bien(sd_bus_message_read(m, c"o".as_ptr(), &mut chemin as *mut Texte))?;
    bien(sd_bus_message_enter_container(m, b'a' as c_char, c"{sa{sv}}".as_ptr()))?;
    while bien(sd_bus_message_enter_container(m, b'e' as c_char, c"sa{sv}".as_ptr()))? > 0 {
        let mut interface: Texte = null();
        bien(sd_bus_message_read(m, c"s".as_ptr(), &mut interface as *mut Texte))?;
        fichiers |= mots(interface, 100) == "org.freedesktop.UDisks2.Filesystem";
        bien(sd_bus_message_enter_container(m, b'a' as c_char, c"{sv}".as_ptr()))?;
        while bien(sd_bus_message_enter_container(m, b'e' as c_char, c"sv".as_ptr()))? > 0 {
            let mut cle: Texte = null();
            bien(sd_bus_message_read(m, c"s".as_ptr(), &mut cle as *mut Texte))?;
            // « HintAuto » : udisks sait ce qui se branche, et ce qui fait partie du PC.
            if mots(cle, 40) == "HintAuto" {
                let mut oui: c_int = 0;
                bien(sd_bus_message_read(m, c"v".as_ptr(), c"b".as_ptr(), &mut oui as *mut c_int))?;
                seul |= oui != 0;
            } else {
                bien(sd_bus_message_skip(m, c"v".as_ptr()))?;
            }
            bien(sd_bus_message_exit_container(m))?;
        }
        bien(sd_bus_message_exit_container(m))?;
        bien(sd_bus_message_exit_container(m))?;
    }
    bien(sd_bus_message_exit_container(m))?;
    Ok((fichiers && seul).then(|| CStr::from_ptr(chemin).to_owned()))
}

unsafe extern "C" fn branche(m: *mut c_void, boite: *mut c_void, _: *mut c_void) -> c_int {
    if let Ok(Some(c)) = disque(m) {
        (*boite.cast::<Vec<Nouvelle>>()).push(Nouvelle::Disque(c, true));
    }
    0
}

/// Ceux qui étaient déjà branchés.
unsafe extern "C" fn branches(m: *mut c_void, boite: *mut c_void, _: *mut c_void) -> c_int {
    let boite = &mut *boite.cast::<Vec<Nouvelle>>();
    let mut lis = || -> Result<(), c_int> {
        bien(sd_bus_message_enter_container(m, b'a' as c_char, c"{oa{sa{sv}}}".as_ptr()))?;
        while bien(sd_bus_message_enter_container(m, b'e' as c_char, c"oa{sa{sv}}".as_ptr()))? > 0 {
            boite.extend(disque(m)?.map(|c| Nouvelle::Disque(c, false)));
            bien(sd_bus_message_exit_container(m))?;
        }
        Ok(())
    };
    if sd_bus_message_is_method_error(m, null()) > 0 || lis().is_err() {
        eprintln!("udisks : pas de liste des disques");
    }
    0
}

unsafe extern "C" fn monte(m: *mut c_void, boite: *mut c_void, _: *mut c_void) -> c_int {
    let mut ou: Texte = null();
    // Une erreur : quelqu'un l'a ouvert avant nous, ou ce format est inconnu. Fichiers le dira.
    if sd_bus_message_is_method_error(m, null()) <= 0 && sd_bus_message_read(m, c"s".as_ptr(), &mut ou as *mut Texte) > 0 {
        (*boite.cast::<Vec<Nouvelle>>()).push(Nouvelle::Monte(CStr::from_ptr(ou).to_string_lossy().into_owned()));
    }
    0
}

unsafe extern "C" fn rien(_: *mut c_void, _: *mut c_void, _: *mut c_void) -> c_int {
    0
}

/// « 2 » s'écrit « _32 » dans un chemin : il ne peut pas commencer par un chiffre.
fn chemin_seance(numero: &str) -> String {
    let mut c = numero.chars();
    let debut = c.next().map_or(String::new(), |p| if p.is_ascii_digit() { format!("_{:02x}", p as u32) } else { p.into() });
    format!("/org/freedesktop/login1/session/{debut}{}", c.as_str())
}

impl Systeme {
    pub fn ouvre() -> std::io::Result<Self> {
        let seance = CString::new(chemin_seance(&std::env::var("XDG_SESSION_ID").unwrap_or_default())).unwrap_or_default();
        // SAFETY : comme dans Bus::ouvre.
        unsafe {
            let mut s = Systeme { bus: null_mut(), boite: Box::into_raw(Box::default()), retient: None, _bouton: None };
            ok(sd_bus_open_system(&mut s.bus))?;
            let annonces = [(LOGIND, CHEMIN_LOGIND, GERANT, c"PrepareForSleep"), (LOGIND, &*seance, SEANCE, c"Lock"), (LOGIND, &*seance, SEANCE, c"Unlock"), (CAPTEUR, CHEMIN_CAPTEUR, PROPRIETES, c"PropertiesChanged")];
            for (de, chemin, interface, nom) in annonces {
                ok(sd_bus_match_signal(s.bus, null_mut(), de.as_ptr(), chemin.as_ptr(), interface.as_ptr(), nom.as_ptr(), nouvelle, s.boite.cast()))?;
            }
            ok(sd_bus_match_signal(s.bus, null_mut(), null(), c"/".as_ptr(), FAIM.as_ptr(), c"Notify".as_ptr(), nouvelle, s.boite.cast()))?;
            s.retiens();
            s._bouton = s.inhibe(c"handle-power-key", c"Le bouton suit Paramètres", c"block");
            ok(sd_bus_add_object(s.bus, null_mut(), CHEMIN_AGENT.as_ptr(), admin, s.boite.cast()))?;
            ok(sd_bus_add_match(s.bus, null_mut(), c"type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.freedesktop.PolicyKit1'".as_ptr(), polkit_change, null_mut()))?;
            ok(sd_bus_match_signal(s.bus, null_mut(), UDISKS.as_ptr(), CHEMIN_UDISKS.as_ptr(), OBJETS.as_ptr(), c"InterfacesAdded".as_ptr(), branche, s.boite.cast()))?;
            ok(inscris(s.bus))?;
            ok(sd_bus_call_method_async(s.bus, null_mut(), UDISKS.as_ptr(), CHEMIN_UDISKS.as_ptr(), OBJETS.as_ptr(), c"GetManagedObjects".as_ptr(), branches, s.boite.cast(), null()))?;
            Ok(s)
        }
    }

    fn inhibe(&self, quoi: &CStr, pourquoi: &CStr, comment: &CStr) -> Option<OwnedFd> {
        // SAFETY : les arguments suivent les types « ssss » ; le descripteur est à la réponse, on en garde une copie.
        let r = unsafe {
            let (mut m, mut fd): (*mut c_void, RawFd) = (null_mut(), -1);
            let mots = [quoi, c"Teraoctet", pourquoi, comment].map(CStr::as_ptr);
            let r = ok(sd_bus_call_method(self.bus, LOGIND.as_ptr(), CHEMIN_LOGIND.as_ptr(), GERANT.as_ptr(), c"Inhibit".as_ptr(), null_mut(), &mut m, c"ssss".as_ptr(), mots[0], mots[1], mots[2], mots[3]))
                .and_then(|_| ok(sd_bus_message_read(m, c"h".as_ptr(), &mut fd as *mut RawFd)))
                .and_then(|_| BorrowedFd::borrow_raw(fd).try_clone_to_owned());
            sd_bus_message_unref(m);
            r
        };
        r.map_err(|e| eprintln!("logind, {} : {e}", quoi.to_string_lossy())).ok()
    }

    /// « Suspend », « Reboot » ou « PowerOff ». Une erreur : quelqu'un l'interdit pour l'instant, une mise à jour par exemple.
    pub fn ordonne(&self, quoi: &CStr) -> std::io::Result<()> {
        // SAFETY : l'argument suit le type « b » : ne pas ouvrir de fenêtre de mot de passe.
        ok(unsafe { sd_bus_call_method(self.bus, LOGIND.as_ptr(), CHEMIN_LOGIND.as_ptr(), GERANT.as_ptr(), quoi.as_ptr(), null_mut(), null_mut(), c"b".as_ptr(), 0 as c_int) }).map(|_| ())
    }

    /// Un programme empêche le PC de se croire inactif.
    pub fn retenu(&self) -> bool {
        self.lu(LOGIND, CHEMIN_LOGIND, GERANT, c"BlockInhibited").split(':').any(|m| m == "idle")
    }

    /// Une de leurs valeurs. Vide : personne ne répond.
    fn lu(&self, de: &CStr, chemin: &CStr, interface: &CStr, nom: &CStr) -> String {
        // SAFETY : la réponse est un texte à nous, qu'on rend tout de suite.
        unsafe {
            let mut t: *mut c_char = null_mut();
            let r = sd_bus_get_property_string(self.bus, de.as_ptr(), chemin.as_ptr(), interface.as_ptr(), nom.as_ptr(), null_mut(), &mut t);
            let mots = if r < 0 { String::new() } else { mots(t, 1000) };
            libc::free(t.cast());
            mots
        }
    }

    /// Le capteur de position ne travaille que quand le PC est replié.
    pub fn capteur(&self, oui: bool) {
        let quoi = if oui { c"ClaimAccelerometer" } else { c"ReleaseAccelerometer" };
        // SAFETY : aucun argument ; « boite » vit aussi longtemps que le bus.
        let r = ok(unsafe { sd_bus_call_method_async(self.bus, null_mut(), CAPTEUR.as_ptr(), CHEMIN_CAPTEUR.as_ptr(), CAPTEUR.as_ptr(), quoi.as_ptr(), capteur_pret, self.boite.cast(), null()) });
        if let Err(e) = r {
            eprintln!("capteur : {e}");
        }
    }

    /// Ouvre un disque. `dis` : la réponse sera une nouvelle.
    pub fn monte(&self, chemin: &CStr, dis: bool) {
        let f: Recoit = if dis { monte } else { rien };
        // SAFETY : les arguments suivent les types « a{sv} » : aucune option ; « boite » vit aussi longtemps que le bus.
        let r = ok(unsafe { sd_bus_call_method_async(self.bus, null_mut(), UDISKS.as_ptr(), chemin.as_ptr(), c"org.freedesktop.UDisks2.Filesystem".as_ptr(), c"Mount".as_ptr(), f, self.boite.cast(), c"a{sv}".as_ptr(), 0 as c_int) });
        if let Err(e) = r {
            eprintln!("udisks : {e}");
        }
    }

    /// Demande au PC d'attendre que l'écran soit caché avant de s'endormir.
    pub fn retiens(&mut self) {
        self.retient = self.inhibe(c"sleep", c"Cacher l'écran avant la veille", c"delay");
    }

    pub fn laisse_dormir(&mut self) {
        self.retient = None;
    }

    pub fn prise(&self) -> std::io::Result<OwnedFd> {
        // SAFETY : le descripteur reste au bus ; on n'en garde qu'une copie.
        unsafe { BorrowedFd::borrow_raw(sd_bus_get_fd(self.bus)).try_clone_to_owned() }
    }

    pub fn lis(&mut self) -> std::io::Result<Vec<Nouvelle>> {
        let mut tout = Vec::new();
        loop {
            // SAFETY : « nouvelle » a fini de se servir de « boite ».
            let recu = unsafe {
                avale(self.bus)?;
                std::mem::take(&mut *self.boite)
            };
            let avant = recu.len();
            let mut reste: Vec<_> = recu.into_iter().filter(|n| !matches!(n, Nouvelle::Penche(_))).collect();
            let penche = reste.len() < avant;
            tout.append(&mut reste);
            if !penche {
                return Ok(tout);
            }
            // Pendant qu'on lit le sens, autre chose a pu arriver : encore un tour.
            tout.push(Nouvelle::Penche(self.lu(CAPTEUR, CHEMIN_CAPTEUR, CAPTEUR, c"AccelerometerOrientation")));
        }
    }
}

impl Drop for Systeme {
    fn drop(&mut self) {
        // SAFETY : le bus part en premier, plus personne ne lira « boite ».
        unsafe {
            sd_bus_unref(self.bus);
            drop(Box::from_raw(self.boite));
        }
    }
}

impl Bus {
    /// Prend la place de celui qui affiche les notifications. L'erreur est celle du système.
    pub fn ouvre() -> std::io::Result<Self> {
        // SAFETY : « boite » vit aussi longtemps que le bus, et un seul fil s'en sert. Une erreur ferme tout, dans Drop.
        unsafe {
            let mut bus = null_mut();
            ok(sd_bus_open_user(&mut bus))?;
            let b = Bus { bus, boite: Box::into_raw(Box::default()), signets: Signets::branche(bus)?, lecteur: Lecteur::branche(bus)? };
            ok(sd_bus_add_object(b.bus, null_mut(), CHEMIN.as_ptr(), recoit, b.boite.cast()))?;
            for chemin in [c"/org/freedesktop/ScreenSaver", c"/ScreenSaver"] {
                ok(sd_bus_add_object(b.bus, null_mut(), chemin.as_ptr(), ecran, b.boite.cast()))?;
            }
            ok(sd_bus_request_name(b.bus, NOM.as_ptr(), 1))?; // SD_BUS_NAME_REPLACE_EXISTING
            ok(sd_bus_add_object(b.bus, null_mut(), CHEMIN_AFFICHAGE.as_ptr(), affichage, b.boite.cast()))?;
            ok(sd_bus_add_fallback(b.bus, null_mut(), c"/org/freedesktop/portal/desktop".as_ptr(), portail, b.boite.cast()))?;
            // Dans une fenêtre d'un autre bureau, c'est lui qui s'en occupe.
            for nom in [ECRAN, AFFICHAGE, PORTAIL] {
                if let Err(e) = ok(sd_bus_request_name(b.bus, nom.as_ptr(), 1)) {
                    eprintln!("{} : {e}", nom.to_string_lossy());
                }
            }
            Ok(b)
        }
    }

    pub fn prise(&self) -> std::io::Result<OwnedFd> {
        // SAFETY : le descripteur reste au bus ; on n'en garde qu'une copie.
        unsafe { BorrowedFd::borrow_raw(sd_bus_get_fd(self.bus)).try_clone_to_owned() }
    }

    /// Lit tout ce qui est arrivé. Une erreur : le bus est fermé.
    pub fn lis(&mut self) -> std::io::Result<Vec<Demande>> {
        // SAFETY : « recoit » a fini de se servir de « boite » quand sd_bus_process rend la main.
        unsafe {
            avale(self.bus)?;
            let mut tout = std::mem::take(&mut (*self.boite).demandes);
            tout.append(&mut self.signets.demandes());
            Ok(tout)
        }
    }

    /// Paramètres montre toujours les écrans tels qu'ils sont.
    pub fn montre_ecrans(&self, dalles: &[Dalle], places: &[Place]) {
        // SAFETY : on ne garde rien de « boite » après l'appel.
        unsafe {
            let b = &mut *self.boite;
            if b.dalles == dalles && b.places == places {
                return;
            }
            (b.serie, b.dalles, b.places) = (b.serie.wrapping_add(1), dalles.to_vec(), places.to_vec());
            sd_bus_emit_signal(self.bus, CHEMIN_AFFICHAGE.as_ptr(), AFFICHAGE.as_ptr(), c"MonitorsChanged".as_ptr(), null());
            sd_bus_flush(self.bus);
        }
    }

    /// Une appli garde l'écran allumé.
    pub fn retenu(&self) -> bool {
        // SAFETY : les suivis vivent autant que « boite ».
        unsafe { (*self.boite).tenus.iter().any(|t| t.ecran && t.la()) }
    }

    /// Une appli travaille : l'écran peut s'éteindre, mais pas le PC.
    pub fn occupe(&self) -> bool {
        // SAFETY : les suivis vivent autant que « boite ».
        unsafe { (*self.boite).tenus.iter().any(|t| t.la()) }
    }

    /// La capture demandée par une appli. `None` : on y a renoncé.
    pub fn capture_rendue(&self, fichier: Option<&Path>) {
        // SAFETY : la demande a été gardée avec sd_bus_message_ref ; les arguments suivent les types « ua{sv} ».
        unsafe {
            let Some(m) = (*self.boite).capture.take() else { return };
            match fichier.and_then(|f| CString::new(adresse(f)).ok()) {
                Some(a) => sd_bus_reply_method_return(m, c"ua{sv}".as_ptr(), 0u32, 1 as c_int, c"uri".as_ptr(), c"s".as_ptr(), a.as_ptr()),
                None => sd_bus_reply_method_return(m, c"ua{sv}".as_ptr(), 1u32, 0 as c_int),
            };
            sd_bus_message_unref(m);
            sd_bus_flush(self.bus);
        }
    }

    /// L'utilisateur a choisi : l'appli l'apprend.
    pub fn choisi(&self, id: u32, cle: &str) {
        let Ok(cle) = CString::new(cle) else { return };
        // SAFETY : les arguments suivent les types « us ».
        unsafe { sd_bus_emit_signal(self.bus, CHEMIN.as_ptr(), NOM.as_ptr(), c"ActionInvoked".as_ptr(), c"us".as_ptr(), id, cle.as_ptr()) };
    }

    /// `raison` : 2 = l'utilisateur, 3 = l'appli.
    pub fn fermee(&self, id: u32, raison: u32) {
        // SAFETY : les arguments suivent les types « uu ».
        unsafe {
            sd_bus_emit_signal(self.bus, CHEMIN.as_ptr(), NOM.as_ptr(), c"NotificationClosed".as_ptr(), c"uu".as_ptr(), id, raison);
            sd_bus_flush(self.bus);
        }
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        // SAFETY : le bus part en premier, plus personne ne lira « boite ».
        unsafe {
            (*self.boite).rends(|_| true);
            self.signets.vide();
            self.lecteur.vide();
            if let Some(m) = (*self.boite).capture.take() {
                sd_bus_message_unref(m);
            }
            sd_bus_unref(self.bus);
            drop(Box::from_raw(self.boite));
        }
    }
}

#[cfg(test)]
mod essais {
    use super::{adresse, chemin_seance, identifiant};

    #[test]
    fn l_adresse_d_un_fichier() {
        assert_eq!(adresse("/home/léa/a b.png".as_ref()), "file:///home/l%C3%A9a/a%20b.png");
    }

    #[test]
    fn le_chemin_d_une_seance() {
        assert_eq!(chemin_seance("2"), "/org/freedesktop/login1/session/_32");
        assert_eq!(chemin_seance("12"), "/org/freedesktop/login1/session/_312");
        assert_eq!(chemin_seance("c1"), "/org/freedesktop/login1/session/c1");
    }

    #[test]
    fn un_identifiant_ne_peut_pas_cacher_une_commande() {
        assert_eq!(identifiant("org.teraoctet.Photos".into()), "org.teraoctet.Photos");
        for t in ["a; rm -rf ~", "$(x)", "--help", "../x", "a b", ""] {
            assert_eq!(identifiant(t.into()), "", "{t}");
        }
    }
}
