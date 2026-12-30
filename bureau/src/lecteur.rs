//! Le lecteur d'écran (Orca) dit tout haut ce qui est à l'écran. Il a besoin du clavier : il annonce les touches, et les siennes (Inser + une lettre)
//! ne vont pas à l'appli. Contrat : org.freedesktop.a11y.KeyboardMonitor. Lui seul y a droit, et jamais quand on tape un mot de passe chez nous.
use std::{
    ffi::{c_char, c_int, c_void, CStr, CString},
    ptr::{null, null_mut},
};

use smithay::input::keyboard::Keycode;

use crate::{bus::*, etat::Bureau};

const NOM: &CStr = c"org.freedesktop.a11y.Manager";
const CHEMIN: &CStr = c"/org/freedesktop/a11y/Manager";
const TOUCHES: &CStr = c"org.freedesktop.a11y.KeyboardMonitor";
/// Le nom que prend Orca pour prouver que c'est lui : une appli isolée ne peut pas le prendre.
const ORCA: &CStr = c"org.gnome.Orca.KeyboardMonitor";

#[derive(Default)]
struct Etat {
    /// Son adresse, et un « suivi », vide dès qu'il s'en va.
    qui: Option<(CString, *mut c_void)>,
    regles: Regles,
}

struct Touche {
    code: u32,
    sym: u32,
    lettre: u32,
    /// Maj, Ctrl… comme le clavier les compte.
    etat: u32,
    appui: bool,
    temps: u32,
    /// Pour compter double.
    delai: u32,
}

#[derive(Default)]
struct Regles {
    prend_tout: bool,
    ecoute: bool,
    /// Ses touches à lui (Inser, Verr. maj) : tant que l'une est enfoncée, tout ce qu'on tape est pour lui.
    siennes: Vec<u32>,
    /// D'autres touches : laquelle, et avec Maj, Ctrl…
    raccourcis: Vec<(u32, u32)>,
    /// Celles qu'il a prises, encore enfoncées ; et si c'est l'une des siennes.
    prises: Vec<(u32, bool)>,
    /// La dernière des siennes, et quand : deux fois de suite, elle reprend son rôle normal.
    derniere: Option<(u32, u32)>,
}

impl Regles {
    /// Une touche bouge : faut-il la lui dire, et faut-il la garder pour lui ?
    fn juge(&mut self, &Touche { code, sym, etat, appui, temps, delai, .. }: &Touche) -> (bool, bool) {
        let garde = if !appui {
            let i = self.prises.iter().position(|p| p.0 == code);
            i.map(|i| self.prises.swap_remove(i)).is_some()
        } else if self.siennes.contains(&sym) {
            let encore = self.derniere.take().is_some_and(|(s, t)| s == sym && temps.wrapping_sub(t) <= delai);
            if !encore {
                self.derniere = Some((sym, temps));
            }
            !encore || self.prend_tout
        } else {
            self.derniere = None;
            self.prend_tout || self.prises.iter().any(|p| p.1) || self.raccourcis.contains(&(sym, etat))
        };
        if garde && appui {
            self.prises.push((code, self.siennes.contains(&sym)));
        }
        (garde || self.ecoute, garde)
    }
}

impl Etat {
    /// SAFETY : le bus de ce suivi est encore ouvert.
    unsafe fn oublie(&mut self) {
        if let Some((_, suivi)) = self.qui.take() {
            sd_bus_track_unref(suivi);
        }
        self.regles = Regles::default();
    }
}

pub struct Lecteur {
    bus: *mut c_void,
    etat: *mut Etat,
}

impl Lecteur {
    /// SAFETY : `bus` est ouvert, et `vide` sera appelé avant de le fermer.
    pub unsafe fn branche(bus: *mut c_void) -> std::io::Result<Self> {
        let l = Self { bus, etat: Box::into_raw(Box::default()) };
        ok(sd_bus_add_object(bus, null_mut(), CHEMIN.as_ptr(), demande, l.etat.cast()))?;
        // Dans une fenêtre d'un autre bureau, c'est lui qui s'en occupe.
        if let Err(e) = ok(sd_bus_request_name(bus, NOM.as_ptr(), 1)) {
            eprintln!("{} : {e}", NOM.to_string_lossy());
        }
        Ok(l)
    }

    /// SAFETY : le bus est encore ouvert.
    pub unsafe fn vide(&mut self) {
        (*self.etat).oublie();
    }

    /// Il tourne, et il a demandé quelque chose.
    fn la(&mut self) -> Option<&mut Etat> {
        // SAFETY : les fonctions du bus ont fini de se servir de l'état quand il rend la main.
        unsafe {
            let e = &mut *self.etat;
            if e.qui.as_ref().is_some_and(|q| sd_bus_track_count(q.1) == 0) {
                e.oublie();
            }
            e.qui.is_some().then_some(e)
        }
    }

    /// Une touche bouge. Dit si elle est pour lui, et pour lui seul. `secret` : on tape un mot de passe.
    fn touche(&mut self, t: Touche, secret: bool) -> bool {
        let bus = self.bus;
        let Some(e) = self.la() else { return false };
        let (dis, garde) = e.regles.juge(&t);
        if let Some((qui, _)) = e.qui.as_ref().filter(|_| dis && !secret) {
            // SAFETY : les arguments suivent les types « buuuq ».
            unsafe {
                sd_bus_emit_signal_to(bus, qui.as_ptr(), CHEMIN.as_ptr(), TOUCHES.as_ptr(), c"KeyEvent".as_ptr(), c"buuuq".as_ptr(), !t.appui as c_int, t.etat, t.sym, t.lettre, t.code as c_int);
                sd_bus_flush(bus);
            }
        }
        garde
    }
}

impl Drop for Lecteur {
    fn drop(&mut self) {
        // SAFETY : le bus est fermé (Bus::drop), plus personne ne lira l'état.
        unsafe { drop(Box::from_raw(self.etat)) }
    }
}

/// Celui qui parle est-il Orca ?
unsafe fn est_orca(m: *mut c_void) -> bool {
    let (mut r, mut nom): (_, Texte) = (null_mut(), null());
    let dbus = c"org.freedesktop.DBus";
    let vu = sd_bus_call_method(sd_bus_message_get_bus(m), dbus.as_ptr(), c"/org/freedesktop/DBus".as_ptr(), dbus.as_ptr(), c"GetNameOwner".as_ptr(), null_mut(), &mut r, c"s".as_ptr(), ORCA.as_ptr()) >= 0
        && sd_bus_message_read(r, c"s".as_ptr(), &mut nom as *mut Texte) > 0
        && mots(nom, 260) == mots(sd_bus_message_get_sender(m), 260);
    sd_bus_message_unref(r);
    vu
}

/// aua(uu) : ses touches à lui, puis ses raccourcis.
unsafe fn raccourcis(m: *mut c_void) -> Result<(Vec<u32>, Vec<(u32, u32)>), c_int> {
    let (mut siennes, mut autres, mut a, mut b) = (Vec::new(), Vec::new(), 0u32, 0u32);
    bien(sd_bus_message_enter_container(m, b'a' as c_char, c"u".as_ptr()))?;
    while bien(sd_bus_message_read(m, c"u".as_ptr(), &mut a as *mut u32))? > 0 && siennes.len() < 1000 {
        siennes.push(a);
    }
    bien(sd_bus_message_exit_container(m))?;
    bien(sd_bus_message_enter_container(m, b'a' as c_char, c"(uu)".as_ptr()))?;
    while bien(sd_bus_message_read(m, c"(uu)".as_ptr(), &mut a as *mut u32, &mut b as *mut u32))? > 0 && autres.len() < 5000 {
        autres.push((a, b));
    }
    bien(sd_bus_message_exit_container(m))?;
    Ok((siennes, autres))
}

unsafe extern "C" fn demande(m: *mut c_void, lecteur: *mut c_void, _: *mut c_void) -> c_int {
    let est = |nom: &CStr| sd_bus_message_is_method_call(m, TOUCHES.as_ptr(), nom.as_ptr()) > 0;
    let quoi = [c"GrabKeyboard", c"UngrabKeyboard", c"WatchKeyboard", c"UnwatchKeyboard", c"SetKeyGrabs"].into_iter().position(est);
    let Some(quoi) = quoi else { return 0 };
    if !est_orca(m) {
        return sd_bus_reply_method_errorf(m, c"org.freedesktop.DBus.Error.AccessDenied".as_ptr(), c"Seul le lecteur d'ecran peut ecouter le clavier".as_ptr());
    }
    // « est_orca » a attendu une réponse, mais rien d'autre n'a pu être traité entre-temps.
    let l = &mut *lecteur.cast::<Etat>();
    let nom = CString::from(CStr::from_ptr(sd_bus_message_get_sender(m)));
    if l.qui.as_ref().is_none_or(|q| q.0 != nom) {
        l.oublie();
        let mut suivi = null_mut();
        let r = sd_bus_track_new(sd_bus_message_get_bus(m), &mut suivi, None, null_mut());
        if r < 0 {
            return r;
        }
        l.qui = Some((nom, suivi));
        let r = sd_bus_track_add_sender(suivi, m);
        if r < 0 {
            l.oublie();
            return r;
        }
    }
    match quoi {
        0 | 1 => l.regles.prend_tout = quoi == 0,
        2 | 3 => l.regles.ecoute = quoi == 2,
        _ => match raccourcis(m) {
            Ok((siennes, autres)) => (l.regles.siennes, l.regles.raccourcis) = (siennes, autres),
            Err(e) => return e,
        },
    }
    sd_bus_reply_method_return(m, null())
}

impl Bureau {
    /// Une touche bouge. Dit si elle est pour le lecteur d'écran, et pour lui seul.
    pub fn lecteur_touche(&mut self, touche: Keycode, appui: bool, temps: u32) -> bool {
        if self.rapides.notifs.bus.as_mut().is_none_or(|b| b.lecteur.la().is_none()) {
            return false;
        }
        // Un mot de passe : il n'entend rien. Une touche qu'il avait prise, elle, se relâche.
        let secret = self.verrouille() || self.admin.ouvert();
        if secret && appui {
            return false;
        }
        let clavier = self.seat.get_keyboard().expect("clavier");
        let m = clavier.modifier_state().serialized;
        let (sym, lettre) = clavier.with_xkb_state(self, |c| {
            let x = c.xkb().lock().unwrap();
            // SAFETY : on ne garde rien de l'état du clavier.
            let e = unsafe { x.state() };
            (e.key_get_one_sym(touche).raw(), e.key_get_utf32(touche))
        });
        let delai = self.rapides.pointeurs().repete.map_or(500, |r| r.0) as u32;
        let t = Touche { code: touche.raw(), sym, lettre, etat: m.depressed | m.latched | m.locked, appui, temps, delai };
        self.rapides.notifs.bus.as_mut().is_some_and(|b| b.lecteur.touche(t, secret))
    }
}

#[cfg(test)]
mod essais {
    use super::{Regles, Touche};

    const INSER: u32 = 0xff63;

    fn regles() -> Regles {
        Regles { ecoute: true, siennes: vec![INSER], raccourcis: vec![(0x68, 4)], ..Regles::default() }
    }

    fn juge(r: &mut Regles, code: u32, sym: u32, etat: u32, appui: bool, temps: u32) -> (bool, bool) {
        r.juge(&Touche { code, sym, lettre: 0, etat, appui, temps, delai: 500 })
    }

    #[test]
    fn ce_qu_on_tape_va_a_l_appli() {
        let mut r = regles();
        assert_eq!(juge(&mut r, 38, 0x61, 0, true, 0), (true, false));
        assert_eq!(juge(&mut r, 38, 0x61, 0, false, 50), (true, false));
        r.ecoute = false;
        assert_eq!(juge(&mut r, 38, 0x61, 0, true, 100), (false, false));
    }

    #[test]
    fn avec_sa_touche_tout_est_pour_lui() {
        let mut r = regles();
        r.ecoute = false;
        assert_eq!(juge(&mut r, 118, INSER, 0, true, 0), (true, true));
        assert_eq!(juge(&mut r, 43, 0x68, 0, true, 100), (true, true));
        assert_eq!(juge(&mut r, 118, INSER, 0, false, 150), (true, true));
        // Relâchée après : elle reste à lui, sinon l'appli verrait une touche se lever sans l'avoir vue se poser.
        assert_eq!(juge(&mut r, 43, 0x68, 0, false, 200), (true, true));
        assert_eq!(juge(&mut r, 43, 0x68, 0, true, 300), (false, false));
    }

    #[test]
    fn deux_fois_de_suite_elle_reprend_son_role() {
        let mut r = regles();
        assert!(juge(&mut r, 118, INSER, 0, true, 0).1);
        assert!(juge(&mut r, 118, INSER, 0, false, 50).1);
        assert!(!juge(&mut r, 118, INSER, 0, true, 200).1);
        assert!(!juge(&mut r, 118, INSER, 0, false, 250).1);
        assert!(juge(&mut r, 118, INSER, 0, true, 400).1);
        assert!(juge(&mut r, 118, INSER, 0, false, 450).1);
        // Trop tard pour compter double.
        assert!(juge(&mut r, 118, INSER, 0, true, 2000).1);
    }

    #[test]
    fn un_raccourci_avec_les_bonnes_touches_seulement() {
        let mut r = regles();
        assert!(!juge(&mut r, 43, 0x68, 0, true, 0).1);
        juge(&mut r, 43, 0x68, 0, false, 10);
        assert!(juge(&mut r, 43, 0x68, 4, true, 20).1);
    }
}
