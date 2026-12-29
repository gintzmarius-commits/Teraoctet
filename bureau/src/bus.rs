//! Les bus de la session et du système, avec la bibliothèque de systemd, déjà chargée par tout le PC. Juste ce que demandent les
//! notifications (https://specifications.freedesktop.org/notification-spec/latest/), et ce que dit logind de la mise en veille.
use std::{
    ffi::{c_char, c_int, c_void, CStr, CString},
    os::fd::{BorrowedFd, OwnedFd, RawFd},
    ptr::{null, null_mut},
};

type Texte = *const c_char;
type Recoit = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> c_int;

#[link(name = "systemd")]
extern "C" {
    fn sd_bus_open_user(bus: *mut *mut c_void) -> c_int;
    fn sd_bus_open_system(bus: *mut *mut c_void) -> c_int;
    fn sd_bus_match_signal(bus: *mut c_void, slot: *mut *mut c_void, de: Texte, chemin: Texte, interface: Texte, nom: Texte, f: Recoit, a_nous: *mut c_void) -> c_int;
    fn sd_bus_call_method(bus: *mut c_void, a: Texte, chemin: Texte, interface: Texte, nom: Texte, erreur: *mut c_void, reponse: *mut *mut c_void, types: Texte, ...) -> c_int;
    fn sd_bus_message_is_signal(m: *mut c_void, interface: Texte, nom: Texte) -> c_int;
    fn sd_bus_message_unref(m: *mut c_void) -> *mut c_void;
    fn sd_bus_unref(bus: *mut c_void) -> *mut c_void;
    fn sd_bus_get_fd(bus: *mut c_void) -> c_int;
    fn sd_bus_process(bus: *mut c_void, m: *mut *mut c_void) -> c_int;
    fn sd_bus_flush(bus: *mut c_void) -> c_int;
    fn sd_bus_request_name(bus: *mut c_void, nom: Texte, options: u64) -> c_int;
    fn sd_bus_add_object(bus: *mut c_void, slot: *mut *mut c_void, chemin: Texte, f: Recoit, a_nous: *mut c_void) -> c_int;
    fn sd_bus_emit_signal(bus: *mut c_void, chemin: Texte, interface: Texte, nom: Texte, types: Texte, ...) -> c_int;
    fn sd_bus_reply_method_return(m: *mut c_void, types: Texte, ...) -> c_int;
    fn sd_bus_message_is_method_call(m: *mut c_void, interface: Texte, nom: Texte) -> c_int;
    fn sd_bus_message_read(m: *mut c_void, types: Texte, ...) -> c_int;
    fn sd_bus_message_skip(m: *mut c_void, types: Texte) -> c_int;
    fn sd_bus_message_enter_container(m: *mut c_void, genre: c_char, contenu: Texte) -> c_int;
    fn sd_bus_message_exit_container(m: *mut c_void) -> c_int;
    fn sd_bus_message_peek_type(m: *mut c_void, genre: *mut c_char, contenu: *mut Texte) -> c_int;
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
}

pub enum Demande {
    Montre(Annonce),
    Retire(u32),
}

#[derive(Default)]
struct Boite {
    dernier: u32,
    demandes: Vec<Demande>,
}

pub struct Bus {
    bus: *mut c_void,
    boite: *mut Boite,
}

/// Une appli peut envoyer n'importe quoi : on coupe.
unsafe fn mots(t: Texte, max: usize) -> String {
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

fn ok(r: c_int) -> std::io::Result<c_int> {
    if r < 0 { Err(std::io::Error::from_raw_os_error(-r)) } else { Ok(r) }
}

/// SAFETY : `bus` est ouvert, et ce qu'il prête à ses fonctions vit encore.
unsafe fn avale(bus: *mut c_void) -> std::io::Result<()> {
    while ok(sd_bus_process(bus, null_mut()))? > 0 {}
    Ok(())
}

/// Ce que dit logind.
pub enum Nouvelle {
    Endort,
    Reveille,
    Verrouille,
    Deverrouille,
}

const LOGIND: &CStr = c"org.freedesktop.login1";
const GERANT: &CStr = c"org.freedesktop.login1.Manager";
const SEANCE: &CStr = c"org.freedesktop.login1.Session";

pub struct Systeme {
    bus: *mut c_void,
    boite: *mut Vec<Nouvelle>,
    /// Tant qu'on le tient, le PC attend avant de s'endormir (cinq secondes au plus).
    retient: Option<OwnedFd>,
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
    }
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
            let mut s = Systeme { bus: null_mut(), boite: Box::into_raw(Box::default()), retient: None };
            ok(sd_bus_open_system(&mut s.bus))?;
            for (chemin, interface, nom) in [(c"/org/freedesktop/login1", GERANT, c"PrepareForSleep"), (&*seance, SEANCE, c"Lock"), (&*seance, SEANCE, c"Unlock")] {
                ok(sd_bus_match_signal(s.bus, null_mut(), LOGIND.as_ptr(), chemin.as_ptr(), interface.as_ptr(), nom.as_ptr(), nouvelle, s.boite.cast()))?;
            }
            s.retiens();
            Ok(s)
        }
    }

    /// Demande au PC d'attendre que l'écran soit caché avant de s'endormir.
    pub fn retiens(&mut self) {
        // SAFETY : les arguments suivent les types « ssss » ; le descripteur est à la réponse, on en garde une copie.
        let r = unsafe {
            let (mut m, mut fd): (*mut c_void, RawFd) = (null_mut(), -1);
            let mots = [c"sleep", c"Teraoctet", c"Cacher l'écran avant la veille", c"delay"].map(CStr::as_ptr);
            let r = ok(sd_bus_call_method(self.bus, LOGIND.as_ptr(), c"/org/freedesktop/login1".as_ptr(), GERANT.as_ptr(), c"Inhibit".as_ptr(), null_mut(), &mut m, c"ssss".as_ptr(), mots[0], mots[1], mots[2], mots[3]))
                .and_then(|_| ok(sd_bus_message_read(m, c"h".as_ptr(), &mut fd as *mut RawFd)))
                .and_then(|_| BorrowedFd::borrow_raw(fd).try_clone_to_owned());
            sd_bus_message_unref(m);
            r
        };
        self.retient = r.map_err(|e| eprintln!("veille : {e}")).ok();
    }

    pub fn laisse_dormir(&mut self) {
        self.retient = None;
    }

    pub fn prise(&self) -> std::io::Result<OwnedFd> {
        // SAFETY : le descripteur reste au bus ; on n'en garde qu'une copie.
        unsafe { BorrowedFd::borrow_raw(sd_bus_get_fd(self.bus)).try_clone_to_owned() }
    }

    pub fn lis(&mut self) -> std::io::Result<Vec<Nouvelle>> {
        // SAFETY : « nouvelle » a fini de se servir de « boite ».
        unsafe {
            avale(self.bus)?;
            Ok(std::mem::take(&mut *self.boite))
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
            let mut b = Bus { bus: null_mut(), boite: Box::into_raw(Box::default()) };
            ok(sd_bus_open_user(&mut b.bus))?;
            ok(sd_bus_add_object(b.bus, null_mut(), CHEMIN.as_ptr(), recoit, b.boite.cast()))?;
            ok(sd_bus_request_name(b.bus, NOM.as_ptr(), 1))?; // SD_BUS_NAME_REPLACE_EXISTING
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
            Ok(std::mem::take(&mut (*self.boite).demandes))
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
            sd_bus_unref(self.bus);
            drop(Box::from_raw(self.boite));
        }
    }
}

#[cfg(test)]
mod essais {
    use super::{chemin_seance, identifiant};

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
