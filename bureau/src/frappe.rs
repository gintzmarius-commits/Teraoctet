//! Ce qu'on tape chez nous (la recherche, le mot de passe) : « ^ » puis « e » fait « ê », et une touche gardée enfoncée se répète. Les applis, elles, le font déjà.
use std::{ffi::OsString, time::Duration};

use smithay::{
    input::keyboard::{
        keysyms,
        xkb::{self, FeedResult, Status},
        Keycode, Keysym,
    },
    reexports::calloop::{
        timer::{TimeoutAction, Timer},
        RegistrationToken,
    },
};

use crate::etat::Bureau;

pub struct Frappe {
    accents: Option<xkb::compose::State>,
    /// La touche qui se répète.
    tenue: Option<(Keycode, RegistrationToken)>,
}

impl Frappe {
    pub fn new() -> Self {
        let langue = ["LC_ALL", "LC_CTYPE", "LANG"].into_iter().find_map(|v| std::env::var_os(v).filter(|v| !v.is_empty())).unwrap_or_else(|| OsString::from("C"));
        let table = xkb::compose::Table::new_from_locale(&xkb::Context::new(xkb::CONTEXT_NO_FLAGS), &langue, xkb::compose::COMPILE_NO_FLAGS);
        if table.is_err() {
            eprintln!("accents : rien pour {langue:?}");
        }
        Self { accents: table.ok().map(|t| xkb::compose::State::new(&t, xkb::compose::STATE_NO_FLAGS)), tenue: None }
    }

    /// `None` : l'accent attend sa lettre.
    fn compose(&mut self, sym: Keysym) -> Option<Keysym> {
        let Some(c) = self.accents.as_mut() else { return Some(sym) };
        if c.feed(sym) == FeedResult::Ignored {
            return Some(sym);
        }
        match c.status() {
            Status::Composing => None,
            Status::Composed => c.utf8().and_then(|t| t.chars().next()).map(Keysym::from_char).or(Some(sym)),
            // « ^ » puis « x » : pas d'accent, mais la lettre n'est pas perdue.
            Status::Nothing | Status::Cancelled => Some(sym),
        }
    }
}

impl Bureau {
    pub fn frappe(&mut self, touche: Keycode, sym: Keysym, tenue: bool) {
        let Some(sym) = self.frappe.compose(sym) else { return };
        self.frappe_une(sym, tenue);
        let seule = matches!(sym.raw(), keysyms::KEY_Return | keysyms::KEY_KP_Enter | keysyms::KEY_Escape);
        let connue = matches!(sym.raw(), keysyms::KEY_BackSpace | keysyms::KEY_Up | keysyms::KEY_Down | keysyms::KEY_Left | keysyms::KEY_Right);
        if seule || !connue && sym.key_char().is_none() {
            return;
        }
        let Some((delai, puis)) = self.rapides.pointeurs().repete.map(|(d, p)| (Duration::from_millis(d as u64), Duration::from_millis(p as u64))) else { return };
        let encore = move |_, _: &mut (), bureau: &mut Bureau| if bureau.frappe_une(sym, tenue) { TimeoutAction::ToDuration(puis) } else { TimeoutAction::Drop };
        self.frappe.tenue = self.boucle.insert_source(Timer::from_duration(delai), encore).ok().map(|t| (touche, t));
    }

    fn frappe_une(&mut self, sym: Keysym, tenue: bool) -> bool {
        self.sale = true;
        if self.verrouille() {
            self.verrou_touche(sym, tenue);
        } else if self.admin.ouvert() {
            self.admin_touche(sym, tenue);
        } else if self.tiroir.ouvert() {
            self.tiroir_tape(sym, tenue);
        } else {
            return false;
        }
        true
    }

    /// Une autre touche, ou celle-ci relâchée : plus rien ne se répète.
    pub fn frappe_cesse(&mut self, touche: Keycode, appui: bool) {
        if let Some((_, t)) = self.frappe.tenue.take_if(|(t, _)| appui || *t == touche) {
            self.boucle.remove(t);
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn les_accents_se_composent() {
        let table = xkb::compose::Table::new_from_buffer(&xkb::Context::new(xkb::CONTEXT_NO_FLAGS), "<dead_circumflex> <e> : \"ê\" ecircumflex\n", "C.UTF-8", xkb::compose::FORMAT_TEXT_V1, xkb::compose::COMPILE_NO_FLAGS).unwrap();
        let mut f = Frappe { accents: Some(xkb::compose::State::new(&table, xkb::compose::STATE_NO_FLAGS)), tenue: None };
        let mut lettre = |sym| f.compose(Keysym::new(sym)).map(|s| s.key_char());
        assert_eq!(lettre(keysyms::KEY_a), Some(Some('a')));
        assert_eq!(lettre(keysyms::KEY_dead_circumflex), None);
        assert_eq!(lettre(keysyms::KEY_e), Some(Some('ê')));
        assert_eq!(lettre(keysyms::KEY_e), Some(Some('e')));
        assert_eq!(lettre(keysyms::KEY_dead_circumflex), None);
        assert_eq!(lettre(keysyms::KEY_x), Some(Some('x')));
    }
}
