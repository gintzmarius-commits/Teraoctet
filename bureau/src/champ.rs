//! Les champs de texte (text-input-v3) : une appli dit quand on écrit dans l'un d'eux, et reçoit les lettres du clavier à l'écran (clavier.rs).
use std::sync::Mutex;

use smithay::reexports::{
    wayland_protocols::wp::text_input::zv3::server::{
        zwp_text_input_manager_v3::{self, ZwpTextInputManagerV3},
        zwp_text_input_v3::{self, ZwpTextInputV3},
    },
    wayland_server::{backend::ClientId, protocol::wl_surface::WlSurface, Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource},
};

use crate::etat::Bureau;

/// Ce qu'une appli dit de son champ : rien ne compte avant son « commit ».
#[derive(Default)]
pub struct Saisie {
    actif: Option<bool>,
    /// Le haut et la hauteur du curseur, dans la surface.
    ligne: Option<(i32, i32)>,
    /// Le nombre de « commit » reçus : il accompagne chaque lettre rendue.
    fois: u32,
}

#[derive(Default)]
pub struct Champs {
    tous: Vec<ZwpTextInputV3>,
    /// La surface qui a le clavier.
    surface: Option<WlSurface>,
    /// Celui où l'on écrit, et sa ligne.
    actif: Option<ZwpTextInputV3>,
    pub ligne: Option<(i32, i32)>,
}

impl Champs {
    pub fn new(dh: &DisplayHandle) -> Self {
        dh.create_global::<Bureau, ZwpTextInputManagerV3, _>(1, ());
        Self::default()
    }

    /// Les siens, parmi tous.
    fn de<'a>(&'a self, s: &'a WlSurface) -> impl Iterator<Item = &'a ZwpTextInputV3> {
        self.tous.iter().filter(|t| t.is_alive() && t.id().same_client_as(&s.id()))
    }

    /// Le texte va droit dans le champ. Faux : aucun ne l'attend.
    pub fn ecris(&self, mots: &str) -> bool {
        let Some(t) = self.actif.as_ref().filter(|t| t.is_alive()) else { return false };
        t.commit_string(Some(mots.into()));
        t.done(t.data::<Mutex<Saisie>>().map_or(0, |s| s.lock().unwrap().fois));
        true
    }
}

impl Bureau {
    /// Une autre surface a le clavier.
    pub fn champ_change(&mut self, surface: Option<&WlSurface>) {
        if self.champs.surface.as_ref() == surface {
            return;
        }
        if let Some(s) = self.champs.surface.take().filter(Resource::is_alive) {
            self.champs.de(&s).for_each(|t| t.leave(&s));
        }
        if let Some(s) = surface {
            self.champs.de(s).for_each(|t| t.enter(s));
        }
        self.champs.surface = surface.cloned();
        self.champ_quitte();
    }

    fn champ_quitte(&mut self) {
        self.champs.ligne = None;
        if self.champs.actif.take().is_some() {
            self.clavier_ouvre(false);
        }
    }
}

impl GlobalDispatch<ZwpTextInputManagerV3, ()> for Bureau {
    fn bind(_: &mut Self, _: &DisplayHandle, _: &Client, gerant: New<ZwpTextInputManagerV3>, _: &(), init: &mut DataInit<'_, Self>) {
        init.init(gerant, ());
    }
}

impl Dispatch<ZwpTextInputManagerV3, ()> for Bureau {
    fn request(bureau: &mut Self, _: &Client, _: &ZwpTextInputManagerV3, demande: zwp_text_input_manager_v3::Request, _: &(), _: &DisplayHandle, init: &mut DataInit<'_, Self>) {
        if let zwp_text_input_manager_v3::Request::GetTextInput { id, .. } = demande {
            let t = init.init(id, Mutex::new(Saisie::default()));
            if let Some(s) = bureau.champs.surface.as_ref().filter(|s| s.is_alive() && s.id().same_client_as(&t.id())) {
                t.enter(s);
            }
            bureau.champs.tous.push(t);
        }
    }
}

impl Dispatch<ZwpTextInputV3, Mutex<Saisie>> for Bureau {
    fn request(bureau: &mut Self, _: &Client, t: &ZwpTextInputV3, demande: zwp_text_input_v3::Request, saisie: &Mutex<Saisie>, _: &DisplayHandle, _: &mut DataInit<'_, Self>) {
        use zwp_text_input_v3::Request;
        let mut s = saisie.lock().unwrap();
        match demande {
            Request::Enable => (s.actif, s.ligne) = (Some(true), None),
            Request::Disable => (s.actif, s.ligne) = (Some(false), None),
            Request::SetCursorRectangle { y, height, .. } => s.ligne = Some((y, height)),
            Request::Commit => {
                s.fois = s.fois.wrapping_add(1);
                let (actif, ligne) = (s.actif.take(), s.ligne.take());
                drop(s);
                let sien = bureau.champs.surface.as_ref().is_some_and(|s| s.id().same_client_as(&t.id()));
                match actif {
                    Some(true) if sien => {
                        (bureau.champs.actif, bureau.champs.ligne) = (Some(t.clone()), None);
                        // Un doigt ou le stylet vient de toucher ce champ : le clavier monte. À la souris, il y a de vraies touches.
                        if bureau.au_doigt || bureau.stylet.is_some() {
                            bureau.clavier_ouvre(true);
                        }
                    }
                    Some(false) if bureau.champs.actif.as_ref() == Some(t) => bureau.champ_quitte(),
                    _ => {}
                }
                if ligne.is_some() && bureau.champs.actif.as_ref() == Some(t) {
                    bureau.champs.ligne = ligne;
                    bureau.sale = true;
                }
            }
            _ => {}
        }
    }

    fn destroyed(bureau: &mut Self, _: ClientId, t: &ZwpTextInputV3, _: &Mutex<Saisie>) {
        bureau.champs.tous.retain(|x| x != t);
        if bureau.champs.actif.as_ref() == Some(t) {
            bureau.champ_quitte();
        }
    }
}
