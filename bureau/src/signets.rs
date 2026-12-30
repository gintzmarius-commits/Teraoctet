//! Les petites icônes que des applis gardent dans la barre, même sans fenêtre : Discord, Steam, un nuage…
//! Le contrat : https://www.freedesktop.org/wiki/Specifications/StatusNotifierItem/, et com.canonical.dbusmenu pour leurs menus.
//! On n'attend jamais une appli : chaque question part, et la réponse arrive quand elle peut.
use std::{
    ffi::{c_char, c_int, c_void, CStr, CString},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};

use smithay::{
    backend::renderer::gles::GlesRenderer,
    utils::{Logical, Point},
};

use crate::{
    applis::{cherche, lisible},
    bus::*,
    dessin::{dessine, xml, Dessin, Morceau, Pinceau, Pixels},
    etat::Bureau,
    menus::{Action, Ligne},
    reglages::{cadre, hex, Cadre},
};

const VEILLEUR: &CStr = c"org.kde.StatusNotifierWatcher";
const CHEMIN: &CStr = c"/StatusNotifierWatcher";
const ICONE: &CStr = c"org.kde.StatusNotifierItem";
const MENU: &CStr = c"com.canonical.dbusmenu";
/// Qt lit cette description avant de croire qu'on est là.
const DESCRIPTION: &CStr = c"<!DOCTYPE node PUBLIC \"-//freedesktop//DTD D-BUS Object Introspection 1.0//EN\" \"http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd\">
<node><interface name=\"org.kde.StatusNotifierWatcher\">
<method name=\"RegisterStatusNotifierItem\"><arg type=\"s\" direction=\"in\"/></method>
<method name=\"RegisterStatusNotifierHost\"><arg type=\"s\" direction=\"in\"/></method>
<property name=\"RegisteredStatusNotifierItems\" type=\"as\" access=\"read\"/>
<property name=\"IsStatusNotifierHostRegistered\" type=\"b\" access=\"read\"/>
<property name=\"ProtocolVersion\" type=\"i\" access=\"read\"/>
<signal name=\"StatusNotifierItemRegistered\"><arg type=\"s\"/></signal>
<signal name=\"StatusNotifierItemUnregistered\"><arg type=\"s\"/></signal>
<signal name=\"StatusNotifierHostRegistered\"/>
</interface></node>";

/// Une appli bavarde ne remplit ni la barre, ni la mémoire.
const MAX: usize = 12;
const LIGNES: usize = 60;
/// En points : le dessin, et la place qu'il prend.
const COTE: u32 = 18;
const PAS: f64 = 30.0;
/// La hauteur d'image qui suffit, même sur un écran agrandi.
const VOULUE: usize = 36;

/// Une image : largeur, hauteur, puis rouge, vert, bleu, opacité.
type Image = (usize, usize, Vec<u8>);

/// Ce que l'appli dit de son icône.
#[derive(Clone, Default, PartialEq)]
pub struct Fiche {
    titre: String,
    icone: String,
    /// Le dossier où l'appli range ses icônes.
    dossier: String,
    image: Option<Image>,
    cachee: bool,
    menu: CString,
    /// Elle n'a qu'un menu.
    menu_seul: bool,
}

/// Une ligne de son menu.
pub struct Entree {
    id: i32,
    mots: String,
    trait_: bool,
    grise: bool,
    cochee: bool,
    sous: Vec<Entree>,
}

struct Signet {
    numero: u32,
    nom: CString,
    chemin: CString,
    /// Celui qui parle pour elle sur le bus.
    qui: String,
    suivi: *mut c_void,
    /// Elle a changé pendant qu'on la lisait.
    encore: bool,
    fiche: Fiche,
}

#[derive(Clone, Copy, PartialEq)]
enum Quoi {
    Fiche,
    Active,
    Menu,
    Rien,
}

pub struct Etat {
    bus: *mut c_void,
    dernier: u32,
    signets: Vec<Signet>,
    /// Le numéro de la question, à qui, et laquelle.
    attentes: Vec<(u64, u32, Quoi)>,
    demandes: Vec<Demande>,
}

unsafe fn texte(m: *mut c_void) -> Result<String, c_int> {
    let mut t: Texte = null();
    bien(sd_bus_message_read(m, c"s".as_ptr(), &mut t as *mut Texte))?;
    Ok(mots(t, 400))
}

unsafe fn oui(m: *mut c_void) -> Result<bool, c_int> {
    let mut b: c_int = 0;
    bien(sd_bus_message_read(m, c"b".as_ptr(), &mut b as *mut c_int))?;
    Ok(b != 0)
}

/// Lit un a{sv}. `f` reçoit le nom et le type de chaque valeur, et la lit ; ce qu'elle ne lit pas est sauté.
unsafe fn valeurs(m: *mut c_void, mut f: impl FnMut(&str, &str) -> Result<bool, c_int>) -> Result<(), c_int> {
    bien(sd_bus_message_enter_container(m, b'a' as c_char, c"{sv}".as_ptr()))?;
    while bien(sd_bus_message_enter_container(m, b'e' as c_char, c"sv".as_ptr()))? > 0 {
        let cle = texte(m)?;
        let mut contenu: Texte = null();
        bien(sd_bus_message_peek_type(m, null_mut(), &mut contenu))?;
        bien(sd_bus_message_enter_container(m, b'v' as c_char, contenu))?;
        let genre = mots(contenu, 40);
        if !f(&cle, &genre)? {
            bien(sd_bus_message_skip(m, contenu))?;
        }
        bien(sd_bus_message_exit_container(m))?;
        bien(sd_bus_message_exit_container(m))?;
    }
    bien(sd_bus_message_exit_container(m)).map(|_| ())
}

/// a(iiay) : plusieurs tailles. La plus petite qui suffit, sinon la plus grande.
unsafe fn image(m: *mut c_void) -> Result<Option<Image>, c_int> {
    let mut choisie: Option<Image> = None;
    bien(sd_bus_message_enter_container(m, b'a' as c_char, c"(iiay)".as_ptr()))?;
    while bien(sd_bus_message_enter_container(m, b'r' as c_char, c"iiay".as_ptr()))? > 0 {
        let (mut l, mut h, mut octets, mut n) = (0i32, 0i32, null::<c_void>(), 0usize);
        bien(sd_bus_message_read(m, c"ii".as_ptr(), &mut l as *mut i32, &mut h as *mut i32))?;
        bien(sd_bus_message_read_array(m, b'y' as c_char, &mut octets, &mut n))?;
        bien(sd_bus_message_exit_container(m))?;
        let (l, h) = (l.clamp(0, 1024) as usize, h.clamp(0, 1024) as usize);
        let mieux = choisie.as_ref().is_none_or(|(_, avant, _)| if *avant < VOULUE { h > *avant } else { h >= VOULUE && h < *avant });
        if l * h > 0 && n == l * h * 4 && mieux {
            choisie = Some((l, h, couleurs(std::slice::from_raw_parts(octets.cast::<u8>(), n))));
        }
    }
    bien(sd_bus_message_exit_container(m))?;
    Ok(choisie)
}

/// Opacité, rouge, vert, bleu : ce que l'appli envoie. La carte graphique veut l'opacité à la fin, et déjà comptée.
fn couleurs(octets: &[u8]) -> Vec<u8> {
    octets.chunks_exact(4).flat_map(|p| [1, 2, 3].map(|i| (p[i] as u32 * p[0] as u32 / 255) as u8).into_iter().chain([p[0]])).collect()
}

unsafe fn fiche(m: *mut c_void) -> Result<Fiche, c_int> {
    let (mut f, mut alerte, mut presse) = (Fiche::default(), Fiche::default(), false);
    valeurs(m, |cle, genre| {
        match (cle, genre) {
            ("Title", "s") => f.titre = texte(m)?,
            ("Status", "s") => {
                let t = texte(m)?;
                (f.cachee, presse) = (t == "Passive", t == "NeedsAttention");
            }
            ("IconName", "s") => f.icone = texte(m)?,
            ("AttentionIconName", "s") => alerte.icone = texte(m)?,
            ("IconThemePath", "s") => f.dossier = texte(m)?,
            ("IconPixmap", "a(iiay)") => f.image = image(m)?,
            ("AttentionIconPixmap", "a(iiay)") => alerte.image = image(m)?,
            ("ItemIsMenu", "b") => f.menu_seul = oui(m)?,
            ("Menu", "o") => {
                let mut t: Texte = null();
                bien(sd_bus_message_read(m, c"o".as_ptr(), &mut t as *mut Texte))?;
                f.menu = CStr::from_ptr(t).to_owned();
            }
            _ => return Ok(false),
        }
        Ok(true)
    })?;
    if presse && (!alerte.icone.is_empty() || alerte.image.is_some()) {
        (f.icone, f.image) = (alerte.icone, alerte.image);
    }
    Ok(f)
}

/// « _Quitter » : le trait dit quelle lettre souligner. Deux traits n'en font qu'un vrai.
fn sans_trait(t: &str) -> String {
    t.replace("__", "\u{1}").replace('_', "").replace('\u{1}', "_")
}

/// (ia{sv}av) : une ligne, et celles qu'elle ouvre.
unsafe fn entree(m: *mut c_void, fond: usize, reste: &mut usize) -> Result<Option<Entree>, c_int> {
    let mut e = Entree { id: 0, mots: String::new(), trait_: false, grise: false, cochee: false, sous: Vec::new() };
    let mut vue = true;
    bien(sd_bus_message_enter_container(m, b'r' as c_char, c"ia{sv}av".as_ptr()))?;
    bien(sd_bus_message_read(m, c"i".as_ptr(), &mut e.id as *mut i32))?;
    valeurs(m, |cle, genre| {
        match (cle, genre) {
            ("label", "s") => e.mots = sans_trait(&texte(m)?),
            ("type", "s") => e.trait_ = texte(m)? == "separator",
            ("visible", "b") => vue = oui(m)?,
            ("enabled", "b") => e.grise = !oui(m)?,
            ("toggle-state", "i") => {
                let mut n = 0i32;
                bien(sd_bus_message_read(m, c"i".as_ptr(), &mut n as *mut i32))?;
                e.cochee = n == 1;
            }
            _ => return Ok(false),
        }
        Ok(true)
    })?;
    bien(sd_bus_message_enter_container(m, b'a' as c_char, c"v".as_ptr()))?;
    while bien(sd_bus_message_at_end(m, 0))? == 0 {
        if fond == 0 || *reste == 0 {
            bien(sd_bus_message_skip(m, c"v".as_ptr()))?;
            continue;
        }
        *reste -= 1;
        bien(sd_bus_message_enter_container(m, b'v' as c_char, c"(ia{sv}av)".as_ptr()))?;
        e.sous.extend(entree(m, fond - 1, reste)?);
        bien(sd_bus_message_exit_container(m))?;
    }
    bien(sd_bus_message_exit_container(m))?;
    bien(sd_bus_message_exit_container(m))?;
    Ok((vue && (e.trait_ || !e.mots.is_empty() || !e.sous.is_empty())).then_some(e))
}

/// « org.kde.StatusNotifierItem-12-1 », « /org/ayatana/NotificationItem/x », ou les deux à la suite : qui, et où.
fn adresse(t: &str, qui: &str) -> (String, String) {
    let (nom, chemin) = t.split_at(t.find('/').unwrap_or(t.len()));
    let sinon = |t: &str, d: &str| if t.is_empty() { d.to_string() } else { t.to_string() };
    (sinon(nom, qui), sinon(chemin, "/StatusNotifierItem"))
}

impl Etat {
    /// Pose une question à une appli. `plus` ajoute ce qu'il faut au message.
    unsafe fn demande(&mut self, i: usize, chemin: &CStr, interface: &CStr, nom: &CStr, quoi: Quoi, plus: impl FnOnce(*mut c_void) -> c_int) {
        let (mut m, mut numero) = (null_mut(), 0u64);
        let s = &self.signets[i];
        let r = bien(sd_bus_message_new_method_call(self.bus, &mut m, s.nom.as_ptr(), chemin.as_ptr(), interface.as_ptr(), nom.as_ptr()))
            .and_then(|_| bien(plus(m)))
            .and_then(|_| bien(sd_bus_call_async(self.bus, null_mut(), m, repond, (self as *mut Etat).cast(), 5_000_000)))
            .and_then(|_| bien(sd_bus_message_get_cookie(m, &mut numero)));
        match r {
            Ok(_) => self.attentes.push((numero, self.signets[i].numero, quoi)),
            Err(e) => eprintln!("icône de la barre : {}", std::io::Error::from_raw_os_error(-e)),
        }
        sd_bus_message_unref(m);
    }

    unsafe fn relis(&mut self, i: usize) {
        let numero = self.signets[i].numero;
        self.signets[i].encore = self.attentes.iter().any(|a| a.1 == numero && a.2 == Quoi::Fiche);
        if !self.signets[i].encore {
            let chemin = self.signets[i].chemin.clone();
            self.demande(i, &chemin, PROPRIETES, c"GetAll", Quoi::Fiche, |m| sd_bus_message_append(m, c"s".as_ptr(), ICONE.as_ptr()));
        }
    }

    unsafe fn lis_menu(&mut self, i: usize) {
        let chemin = self.signets[i].fiche.menu.clone();
        if chemin.as_bytes().len() > 1 {
            // Certaines ne remplissent leur menu qu'à ce moment-là.
            self.demande(i, &chemin, MENU, c"AboutToShow", Quoi::Rien, |m| sd_bus_message_append(m, c"i".as_ptr(), 0 as c_int));
            self.demande(i, &chemin, MENU, c"GetLayout", Quoi::Menu, |m| sd_bus_message_append(m, c"iias".as_ptr(), 0 as c_int, -1 as c_int, 0 as c_int));
        }
    }

    /// SAFETY : le bus de ces suivis est encore ouvert.
    unsafe fn retire(&mut self, lesquels: impl Fn(&Signet) -> bool) {
        let bus = self.bus;
        self.signets.retain(|s| {
            let part = lesquels(s);
            if part {
                let nom = CString::new(format!("{}{}", s.nom.to_string_lossy(), s.chemin.to_string_lossy())).unwrap_or_default();
                sd_bus_emit_signal(bus, CHEMIN.as_ptr(), VEILLEUR.as_ptr(), c"StatusNotifierItemUnregistered".as_ptr(), c"s".as_ptr(), nom.as_ptr());
                sd_bus_track_unref(s.suivi);
            }
            !part
        });
    }

    unsafe fn accueille(&mut self, m: *mut c_void) -> c_int {
        let qui = mots(sd_bus_message_get_sender(m), 260);
        let (nom, chemin) = match texte(m) {
            Ok(t) => adresse(&t, &qui),
            Err(e) => return e,
        };
        let (Ok(nom), Ok(chemin)) = (CString::new(nom), CString::new(chemin)) else { return -libc::EINVAL };
        if let Some(i) = self.signets.iter().position(|s| s.nom == nom && s.chemin == chemin) {
            self.relis(i);
            return sd_bus_reply_method_return(m, null());
        }
        if self.signets.len() >= MAX {
            return -libc::ENOBUFS;
        }
        let mut suivi = null_mut();
        let r = sd_bus_track_new(self.bus, &mut suivi, Some(partie), (self as *mut Etat).cast());
        if r < 0 {
            return r;
        }
        let r = sd_bus_track_add_name(suivi, nom.as_ptr());
        if r < 0 {
            sd_bus_track_unref(suivi);
            return r;
        }
        self.dernier += 1;
        let service = CString::new(format!("{}{}", nom.to_string_lossy(), chemin.to_string_lossy())).unwrap_or_default();
        self.signets.push(Signet { numero: self.dernier, nom, chemin, qui, suivi, encore: false, fiche: Fiche { cachee: true, ..Fiche::default() } });
        self.relis(self.signets.len() - 1);
        sd_bus_emit_signal(self.bus, CHEMIN.as_ptr(), VEILLEUR.as_ptr(), c"StatusNotifierItemRegistered".as_ptr(), c"s".as_ptr(), service.as_ptr());
        sd_bus_reply_method_return(m, null())
    }

    unsafe fn valeur(&self, m: *mut c_void, nom: &CStr) -> Result<(), c_int> {
        let ouvre = |genre: u8, contenu: &CStr| bien(sd_bus_message_open_container(m, genre as c_char, contenu.as_ptr()));
        let ferme = || bien(sd_bus_message_close_container(m));
        if nom == c"RegisteredStatusNotifierItems" {
            ouvre(b'v', c"as")?;
            ouvre(b'a', c"s")?;
            for s in &self.signets {
                let t = CString::new(format!("{}{}", s.nom.to_string_lossy(), s.chemin.to_string_lossy())).unwrap_or_default();
                bien(sd_bus_message_append(m, c"s".as_ptr(), t.as_ptr()))?;
            }
            ferme()?;
            ferme()?;
            return Ok(());
        }
        let (genre, v) = if nom == c"ProtocolVersion" { (c"i", 0) } else { (c"b", 1) };
        bien(sd_bus_message_append(m, c"v".as_ptr(), genre.as_ptr(), v as c_int)).map(|_| ())
    }

    unsafe fn dis(&self, m: *mut c_void, tout: bool) -> Result<(), c_int> {
        const NOMS: [&CStr; 3] = [c"RegisteredStatusNotifierItems", c"IsStatusNotifierHostRegistered", c"ProtocolVersion"];
        let (mut interface, mut nom): (Texte, Texte) = (null(), null());
        if !tout {
            bien(sd_bus_message_read(m, c"ss".as_ptr(), &mut interface as *mut Texte, &mut nom as *mut Texte))?;
            nom = NOMS.iter().find(|n| CStr::from_ptr(nom) == **n).ok_or(-libc::ENOENT)?.as_ptr();
        }
        let mut r = null_mut();
        bien(sd_bus_message_new_method_return(m, &mut r))?;
        let ecrit = || {
            if !tout {
                return self.valeur(r, CStr::from_ptr(nom));
            }
            bien(sd_bus_message_open_container(r, b'a' as c_char, c"{sv}".as_ptr()))?;
            for n in NOMS {
                bien(sd_bus_message_open_container(r, b'e' as c_char, c"sv".as_ptr()))?;
                bien(sd_bus_message_append(r, c"s".as_ptr(), n.as_ptr()))?;
                self.valeur(r, n)?;
                bien(sd_bus_message_close_container(r))?;
            }
            bien(sd_bus_message_close_container(r)).map(|_| ())
        };
        let fin = ecrit().and_then(|()| bien(sd_bus_send(null_mut(), r, null_mut())));
        sd_bus_message_unref(r);
        fin.map(|_| ())
    }
}

/// Une appli nous parle.
unsafe extern "C" fn recoit(m: *mut c_void, etat: *mut c_void, _: *mut c_void) -> c_int {
    let etat = &mut *etat.cast::<Etat>();
    let est = |interface: &CStr, nom: &CStr| sd_bus_message_is_method_call(m, interface.as_ptr(), nom.as_ptr()) > 0;
    if est(VEILLEUR, c"RegisterStatusNotifierItem") {
        return etat.accueille(m);
    }
    if est(VEILLEUR, c"RegisterStatusNotifierHost") {
        return sd_bus_reply_method_return(m, null());
    }
    if est(c"org.freedesktop.DBus.Introspectable", c"Introspect") {
        return sd_bus_reply_method_return(m, c"s".as_ptr(), DESCRIPTION.as_ptr());
    }
    let tout = est(PROPRIETES, c"GetAll");
    if tout || est(PROPRIETES, c"Get") {
        return etat.dis(m, tout).map_or_else(|e| e, |()| 1);
    }
    0
}

/// Son icône ou son état a changé.
unsafe extern "C" fn bouge(m: *mut c_void, etat: *mut c_void, _: *mut c_void) -> c_int {
    let etat = &mut *etat.cast::<Etat>();
    let (qui, chemin) = (mots(sd_bus_message_get_sender(m), 260), sd_bus_message_get_path(m));
    if let Some(i) = etat.signets.iter().position(|s| s.qui == qui && !chemin.is_null() && *s.chemin == *CStr::from_ptr(chemin)) {
        etat.relis(i);
    }
    0
}

/// Une appli s'en est allée. On rend 1 : après un 0, le bus nous rappelle aussitôt, sans fin.
unsafe extern "C" fn partie(_: *mut c_void, etat: *mut c_void) -> c_int {
    (*etat.cast::<Etat>()).demandes.push(Demande::Signets);
    1
}

/// La réponse à une de nos questions.
unsafe extern "C" fn repond(m: *mut c_void, etat: *mut c_void, _: *mut c_void) -> c_int {
    let etat = &mut *etat.cast::<Etat>();
    let mut n = 0u64;
    if sd_bus_message_get_reply_cookie(m, &mut n) < 0 {
        return 0;
    }
    let Some(a) = etat.attentes.iter().position(|a| a.0 == n) else { return 0 };
    let (_, numero, quoi) = etat.attentes.swap_remove(a);
    let Some(i) = etat.signets.iter().position(|s| s.numero == numero) else { return 0 };
    let rate = sd_bus_message_is_method_error(m, null()) > 0;
    match quoi {
        Quoi::Fiche => {
            if let Ok(f) = fiche(m) {
                etat.signets[i].qui = mots(sd_bus_message_get_sender(m), 260);
                if etat.signets[i].fiche != f {
                    etat.signets[i].fiche = f;
                    etat.demandes.push(Demande::Signets);
                }
            }
            if etat.signets[i].encore {
                etat.relis(i);
            }
        }
        // Elle ne sait pas s'ouvrir d'un clic : son menu, alors. Pas si elle n'a rien répondu : il s'ouvrirait trop tard.
        Quoi::Active if rate && sd_bus_message_is_method_error(m, c"org.freedesktop.DBus.Error.NoReply".as_ptr()) <= 0 => etat.lis_menu(i),
        Quoi::Menu if !rate => {
            let mut serie = 0u32;
            let lu = bien(sd_bus_message_read(m, c"u".as_ptr(), &mut serie as *mut u32)).and_then(|_| entree(m, 3, &mut { LIGNES }));
            // La racine n'a pas de mots : ce sont ses lignes qu'on veut.
            if let Ok(Some(e)) = lu {
                etat.demandes.push(Demande::MenuSignet(numero, e.sous));
            }
        }
        _ => {}
    }
    0
}

pub struct Signets(*mut Etat);

impl Signets {
    /// SAFETY : `bus` est ouvert, et `vide` sera appelé avant de le fermer.
    pub unsafe fn branche(bus: *mut c_void) -> std::io::Result<Self> {
        let s = Self(Box::into_raw(Box::new(Etat { bus, dernier: 0, signets: Vec::new(), attentes: Vec::new(), demandes: Vec::new() })));
        ok(sd_bus_add_object(bus, null_mut(), CHEMIN.as_ptr(), recoit, s.0.cast()))?;
        ok(sd_bus_match_signal(bus, null_mut(), null(), null(), ICONE.as_ptr(), null(), bouge, s.0.cast()))?;
        // Dans une fenêtre d'un autre bureau, c'est lui qui s'en occupe.
        match ok(sd_bus_request_name(bus, VEILLEUR.as_ptr(), 1)) {
            Ok(_) => {
                sd_bus_emit_signal(bus, CHEMIN.as_ptr(), VEILLEUR.as_ptr(), c"StatusNotifierHostRegistered".as_ptr(), null());
            }
            Err(e) => eprintln!("{} : {e}", VEILLEUR.to_string_lossy()),
        }
        Ok(s)
    }

    pub fn demandes(&mut self) -> Vec<Demande> {
        // SAFETY : les fonctions du bus ont fini de se servir de l'état quand il rend la main.
        unsafe { std::mem::take(&mut (*self.0).demandes) }
    }

    /// Celles qu'on montre.
    fn visibles(&mut self) -> Vec<(u32, Fiche)> {
        // SAFETY : pareil. Le suivi d'une appli partie est à zéro.
        unsafe {
            (*self.0).retire(|s| sd_bus_track_count(s.suivi) == 0);
            (*self.0).signets.iter().filter(|s| !s.fiche.cachee).map(|s| (s.numero, s.fiche.clone())).collect()
        }
    }

    /// Un clic. `droit` : son menu, sinon l'appli elle-même.
    fn clic(&mut self, numero: u32, droit: bool, pos: Point<f64, Logical>) {
        // SAFETY : pareil ; les arguments suivent les types « ii ».
        unsafe {
            let etat = &mut *self.0;
            let Some(i) = etat.signets.iter().position(|s| s.numero == numero) else { return };
            if droit || etat.signets[i].fiche.menu_seul {
                etat.lis_menu(i);
            } else {
                let chemin = etat.signets[i].chemin.clone();
                etat.demande(i, &chemin, ICONE, c"Activate", Quoi::Active, |m| sd_bus_message_append(m, c"ii".as_ptr(), pos.x as c_int, pos.y as c_int));
            }
            sd_bus_flush(etat.bus);
        }
    }

    /// On a choisi une ligne de son menu.
    fn choisit(&mut self, numero: u32, id: i32) {
        // SAFETY : pareil ; les arguments suivent les types « isvu ».
        unsafe {
            let etat = &mut *self.0;
            let Some(i) = etat.signets.iter().position(|s| s.numero == numero) else { return };
            let chemin = etat.signets[i].fiche.menu.clone();
            etat.demande(i, &chemin, MENU, c"Event", Quoi::Rien, |m| sd_bus_message_append(m, c"isvu".as_ptr(), id, c"clicked".as_ptr(), c"i".as_ptr(), 0 as c_int, 0u32));
            sd_bus_flush(etat.bus);
        }
    }

    /// SAFETY : le bus est encore ouvert.
    pub unsafe fn vide(&mut self) {
        (*self.0).retire(|_| true);
    }
}

impl Drop for Signets {
    fn drop(&mut self) {
        // SAFETY : le bus est fermé (Bus::drop), plus personne ne lira l'état.
        unsafe { drop(Box::from_raw(self.0)) }
    }
}

/// Une icône dans la barre.
pub struct Petite {
    numero: u32,
    fiche: Fiche,
    dessin: Option<Dessin>,
}

/// Le fichier de son icône : dans son dossier à elle, puis dans ceux du PC.
fn fichier(f: &Fiche) -> Option<PathBuf> {
    if f.icone.starts_with('/') || f.icone.is_empty() {
        return cherche("Teraoctet", &f.icone);
    }
    if f.icone.contains('/') {
        return None;
    }
    let tailles = ["scalable", "symbolic", "48x48", "32x32", "24x24", "22x22", "16x16"];
    let range = |d: PathBuf| tailles.iter().flat_map(move |t| ["status", "apps", "panel"].map(|g| d.join(t).join(g))).collect::<Vec<_>>();
    let mut places = Vec::new();
    if f.dossier.starts_with('/') {
        places.push(PathBuf::from(&f.dossier));
        places.extend(range(Path::new(&f.dossier).join("hicolor")));
    }
    places.extend(range("/usr/share/icons/hicolor".into()));
    places.extend(range("/usr/share/icons/Adwaita".into()));
    places.into_iter().flat_map(|d| ["svg", "png"].map(|e| d.join(format!("{}.{e}", f.icone)))).find_map(lisible).or_else(|| cherche("Teraoctet", &f.icone))
}

/// Une image ramenée à un carré de `cote` pixels : chaque point est la moyenne de ceux qu'il remplace.
fn moyenne((l, h, octets): &Image, cote: usize) -> Vec<u8> {
    let grand = (*l).max(*h);
    let (vide_x, vide_y) = ((grand - l) / 2, (grand - h) / 2);
    let bornes = |i: usize| (i * grand / cote, ((i + 1) * grand / cote).max(i * grand / cote + 1));
    let mut sortie = Vec::with_capacity(cote * cote * 4);
    for (y0, y1) in (0..cote).map(bornes) {
        for (x0, x1) in (0..cote).map(bornes) {
            let mut somme = [0usize; 4];
            for y in y0.max(vide_y)..y1.min(vide_y + h) {
                for x in x0.max(vide_x)..x1.min(vide_x + l) {
                    let p = ((y - vide_y) * l + x - vide_x) * 4;
                    (0..4).for_each(|c| somme[c] += octets[p + c] as usize);
                }
            }
            sortie.extend(somme.map(|s| (s / ((y1 - y0) * (x1 - x0))) as u8));
        }
    }
    sortie
}

impl Petite {
    fn dessine(&self, p: &Pinceau, encre: u32) -> Option<Pixels> {
        let cote = ((COTE as f64 * p.e).round() as usize).max(1);
        let svg = |dedans: String| dessine(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{COTE}" height="{COTE}">{dedans}</svg>"#).as_bytes(), (COTE, COTE), p.e, &p.options);
        let f = &self.fiche;
        if let Some(chemin) = fichier(f) {
            let mut d = svg(format!(r#"<image href="{}" width="{COTE}" height="{COTE}"/>"#, xml(&chemin.to_string_lossy())))?;
            // Une icône d'une seule couleur prend celle de la barre.
            if chemin.file_stem().is_some_and(|n| n.to_string_lossy().ends_with("-symbolic")) {
                d.teinte(encre);
            }
            return Some(d);
        }
        if let Some(i) = &f.image {
            return Some(Pixels::prets(moyenne(i, cote), (cote as u32, cote as u32), p.e));
        }
        // Rien à montrer : la première lettre de son nom.
        let lettre = f.titre.chars().find(|c| c.is_alphanumeric()).unwrap_or('•').to_uppercase().to_string();
        svg(format!(r#"<text x="9" y="14" text-anchor="middle" font-size="15" font-weight="700" fill="{}">{}</text>"#, hex(encre), xml(&lettre)))
    }
}

/// Le menu d'une appli, dans nos menus à nous.
fn lignes(numero: u32, sous: Vec<Entree>) -> Vec<Ligne> {
    let mut l: Vec<Ligne> = Vec::new();
    for e in sous {
        l.push(match e {
            e if e.trait_ => None,
            e if e.grise => Some((e.mots, Action::Rien)),
            e if !e.sous.is_empty() => Some((e.mots + " ›", Action::Sous(lignes(numero, e.sous)))),
            e => Some((if e.cochee { format!("✓{}", e.mots) } else { e.mots }, Action::Signet(numero, e.id))),
        });
    }
    // Deux traits de suite, ou au bord : l'appli a caché ce qu'il y avait entre eux.
    l.dedup_by(|a, b| a.is_none() && b.is_none());
    while l.last().is_some_and(Option::is_none) {
        l.pop();
    }
    if l.first().is_some_and(Option::is_none) {
        l.remove(0);
    }
    l
}

impl Bureau {
    /// Une appli est arrivée, partie, ou a changé d'icône.
    pub fn signets_suit(&mut self) {
        let Some(b) = &mut self.rapides.notifs.bus else { return };
        let mut avant = std::mem::take(&mut self.signets);
        self.signets = b
            .signets
            .visibles()
            .into_iter()
            .map(|(numero, fiche)| match avant.iter().position(|p| p.numero == numero && p.fiche == fiche) {
                Some(i) => avant.swap_remove(i),
                None => Petite { numero, fiche, dessin: None },
            })
            .collect();
    }

    pub fn signet_menu(&mut self, numero: u32, sous: Vec<Entree>) {
        let l = lignes(numero, sous);
        let place = self.signets_places().find(|(n, _)| *n == numero).map(|(_, z)| z);
        let Some(z) = place.filter(|_| !l.is_empty() && !self.verrouille()) else { return };
        self.tiroir_ouvre(false);
        self.recents_ferme(None);
        self.menu_sous((z.loc.x, z.loc.y + z.size.h + 8.0).into(), l);
    }

    pub fn signet_choisi(&mut self, numero: u32, id: i32) {
        if let Some(b) = &mut self.rapides.notifs.bus {
            b.signets.choisit(numero, id);
        }
    }

    /// Chacune à sa place, avant la capsule.
    fn signets_places(&self) -> impl Iterator<Item = (u32, Cadre)> + '_ {
        let bout = self.clavier_bouton().or_else(|| self.capsule()).map(|z| z.loc.x - 6.0 - PAS * self.signets.len() as f64);
        self.signets.iter().enumerate().filter_map(move |(i, p)| Some((p.numero, cadre(bout? + PAS * i as f64, 4.0, PAS, 26.0))))
    }

    pub fn signet_sous(&self, pos: Point<f64, Logical>) -> Option<u32> {
        self.signets_places().find(|(_, z)| z.contains(pos)).map(|(n, _)| n)
    }

    pub fn signet_clic(&mut self, pos: Point<f64, Logical>, droit: bool) -> bool {
        let Some(n) = self.signet_sous(pos) else { return false };
        if let Some(b) = &mut self.rapides.notifs.bus {
            b.signets.clic(n, droit, pos);
        }
        true
    }

    pub fn signets_oublie(&mut self) {
        self.signets.iter_mut().for_each(|p| p.dessin = None);
    }

    pub fn signets_prepare(&mut self, p: &Pinceau, r: &mut GlesRenderer) {
        let encre = self.rapides.encre_barre();
        for s in self.signets.iter_mut().filter(|s| s.dessin.is_none()) {
            s.dessin = s.dessine(p, encre).and_then(|d| p.monte(r, &d));
        }
    }

    pub fn signets_morceaux(&self, p: &Pinceau, m: &mut Vec<Morceau>) {
        let air = ((PAS - COTE as f64) / 2.0, (26.0 - COTE as f64) / 2.0);
        for (s, (_, z)) in self.signets.iter().zip(self.signets_places()) {
            if let Some(d) = &s.dessin {
                m.push(p.image(d, (z.loc.x + air.0, z.loc.y + air.1).into(), d.taille, 1.0));
            }
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn les_trois_facons_de_se_presenter() {
        let a = |t| adresse(t, ":1.7");
        assert_eq!(a("org.kde.StatusNotifierItem-12-1"), ("org.kde.StatusNotifierItem-12-1".into(), "/StatusNotifierItem".into()));
        assert_eq!(a("/org/ayatana/x"), (":1.7".into(), "/org/ayatana/x".into()));
        assert_eq!(a(":1.9/StatusNotifierItem"), (":1.9".into(), "/StatusNotifierItem".into()));
    }

    #[test]
    fn une_image_reduite_garde_sa_couleur() {
        // Opaque et rouge à gauche, invisible à droite.
        let recu: Vec<u8> = (0..16).flat_map(|i| if i % 4 < 2 { [255, 200, 0, 0] } else { [0, 200, 0, 0] }).collect();
        let i = (4, 4, couleurs(&recu));
        assert_eq!(moyenne(&i, 2), [[200, 0, 0, 255], [0; 4], [200, 0, 0, 255], [0; 4]].concat());
        // Plus large que haute : rien au-dessus ni au-dessous.
        assert_eq!(moyenne(&(4, 2, vec![255; 32]), 4), [vec![0; 16], vec![255; 32], vec![0; 16]].concat());
    }

    #[test]
    fn un_menu_sans_traits_perdus() {
        let e = |mots: &str, trait_, sous| Entree { id: 1, mots: mots.into(), trait_, grise: false, cochee: false, sous };
        let l = lignes(1, vec![e("", true, vec![]), e("a", false, vec![]), e("", true, vec![]), e("", true, vec![]), e("b", false, vec![e("c", false, vec![])]), e("", true, vec![])]);
        assert_eq!(l.iter().map(|l| l.as_ref().map(|(m, _)| m.as_str())).collect::<Vec<_>>(), [Some("a"), None, Some("b ›")]);
        assert_eq!(sans_trait("_Quitter le_bon__nom"), "Quitter lebon_nom");
    }
}
