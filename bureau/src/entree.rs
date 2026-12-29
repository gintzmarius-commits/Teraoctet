//! La souris et le clavier. Repris de smallvil, l'exemple de Smithay (licence MIT, LICENCE-SMITHAY.txt).
use smithay::{
    backend::{
        input::{AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event, InputBackend, InputEvent, KeyState, KeyboardKeyEvent, PointerAxisEvent, PointerButtonEvent, PointerMotionEvent, TouchEvent},
        session::Session,
    },
    input::{
        keyboard::{keysyms, FilterResult},
        pointer::{AxisFrame, ButtonEvent, MotionEvent},
    },
    utils::{Logical, Point, SERIAL_COUNTER},
};

use crate::{etat::Bureau, reglages::Quoi};

/// Les touches qui ne vont jamais à l'appli.
enum Raccourci {
    /// Ctrl+Alt+F1 à F12 : une autre session.
    Session(i32),
    /// Ctrl+Alt+Suppr : retour à l'écran de connexion.
    Quitte,
    /// Super+L
    Verrouille,
    /// Le volume ou la luminosité, d'un cran, et tant que la touche est tenue.
    Pas(Quoi, f64),
    Muet,
    Lache,
    /// Échap, quand les réglages rapides ou le menu « Éteindre » sont ouverts.
    Referme,
    /// Le bouton du PC.
    Bouton,
}

impl Bureau {
    fn souris_va(&mut self, pos: Point<f64, Logical>, time: u32) {
        let dock = self.dock.sous(pos, self.ecran).is_some();
        // Le bas de l'écran rappelle le dock ; il repart quand la souris le quitte.
        let rappele = pos.y >= self.ecran.h as f64 - 2.0 || self.dock.rappele && dock;
        if rappele != self.dock.rappele {
            self.dock.rappele = rappele;
            self.sale = true;
        }
        self.sale |= self.fleche.is_some();
        self.au_doigt = false;
        self.rapides_glisse(pos);
        let sous = if dock || self.repos.menu_ouvert() || self.rapides_sous(pos) { None } else { self.sous(pos) };
        let souris = self.seat.get_pointer().unwrap();
        if sous.is_none() && !souris.is_grabbed() {
            self.curseur = smithay::input::pointer::CursorImageStatus::default_named();
        }
        souris.motion(self, sous, &MotionEvent { location: pos, serial: SERIAL_COUNTER.next_serial(), time });
        souris.frame(self);
    }

    /// Un clic ou un doigt se pose. Dit si c'est sur le bureau lui-même ; sinon, l'appli dessous passe devant.
    pub fn appuie(&mut self, pos: Point<f64, Logical>) -> bool {
        self.sale = true;
        if self.menu_appuie(pos) || self.rapides_appuie(pos) {
            return true;
        }
        if self.zone_sortie().is_some_and(|z| z.contains(pos)) {
            self.sortie_appuyee = true;
            return true;
        }
        if let Some(place) = self.dock.sous(pos, self.ecran) {
            self.dock.appuyee = place;
            if let Some(k) = place {
                self.dock.applis[k].appui.va(0.86, crate::anim::ACCUEIL);
            }
            return true;
        }
        let i = self.space.element_under(pos).map(|(w, _)| w.clone()).and_then(|w| self.fens.iter().position(|f| f.window == w));
        self.donne_la_main(i);
        false
    }

    /// Le clic ou le doigt se lève. Dit si le bureau l'attendait.
    pub fn relache(&mut self, pos: Point<f64, Logical>) -> bool {
        self.sale = true;
        if self.menu_relache(pos) || self.rapides_relache(pos) {
            return true;
        }
        if std::mem::take(&mut self.sortie_appuyee) {
            if self.zone_sortie().is_some_and(|z| z.contains(pos)) {
                self.loop_signal.stop();
            }
            return true;
        }
        let Some(k) = self.dock.appuyee.take() else { return false };
        if self.dock.sous(pos, self.ecran) == Some(Some(k)) {
            self.clic_dock(k);
        } else {
            self.dock.applis[k].appui.va(1.0, crate::anim::UI);
        }
        true
    }

    pub fn evenement<I: InputBackend>(&mut self, evenement: InputEvent<I>) {
        if self.quelqu_un(&evenement) {
            return;
        }
        if self.verrouille() {
            return self.verrou_evenement(evenement);
        }
        let serial = SERIAL_COUNTER.next_serial();
        match evenement {
            InputEvent::Keyboard { event } => {
                let clavier = self.seat.get_keyboard().unwrap();
                let (seul, appui) = (self.session.is_some(), event.state() == KeyState::Pressed);
                let raccourci = clavier.input(self, event.key_code(), event.state(), serial, event.time_msec(), |bureau, touches, touche| {
                    let sym = touche.modified_sym().raw();
                    let a_nous = match sym {
                        keysyms::KEY_XF86AudioRaiseVolume => Some(Raccourci::Pas(Quoi::Son, 0.05)),
                        keysyms::KEY_XF86AudioLowerVolume => Some(Raccourci::Pas(Quoi::Son, -0.05)),
                        keysyms::KEY_XF86AudioMute => Some(Raccourci::Muet),
                        keysyms::KEY_XF86MonBrightnessUp => Some(Raccourci::Pas(Quoi::Lumiere, 0.05)),
                        keysyms::KEY_XF86MonBrightnessDown => Some(Raccourci::Pas(Quoi::Lumiere, -0.05)),
                        keysyms::KEY_XF86PowerOff if seul => Some(Raccourci::Bouton),
                        keysyms::KEY_Escape if bureau.rapides.ouvert() || bureau.repos.menu_ouvert() => Some(Raccourci::Referme),
                        // Le menu « Éteindre » est devant : l'appli ne reçoit rien.
                        _ if bureau.repos.menu_ouvert() => Some(Raccourci::Lache),
                        _ => None,
                    };
                    if let Some(r) = a_nous {
                        return FilterResult::Intercept(if appui { r } else { Raccourci::Lache });
                    }
                    match sym {
                        keysyms::KEY_XF86Switch_VT_1..=keysyms::KEY_XF86Switch_VT_12 if seul && appui => FilterResult::Intercept(Raccourci::Session((sym - keysyms::KEY_XF86Switch_VT_1 + 1) as i32)),
                        keysyms::KEY_Delete if seul && appui && touches.ctrl && touches.alt => FilterResult::Intercept(Raccourci::Quitte),
                        keysyms::KEY_l | keysyms::KEY_L if appui && touches.logo && bureau.rapides.cle() => FilterResult::Intercept(Raccourci::Verrouille),
                        _ => FilterResult::Forward,
                    }
                });
                self.sale |= raccourci.is_some();
                match raccourci {
                    Some(Raccourci::Pas(quoi, pas)) => self.rapides.touche(quoi, pas),
                    Some(Raccourci::Muet) => self.rapides.coupe(),
                    Some(Raccourci::Lache) => self.rapides.lache(),
                    Some(Raccourci::Referme) if self.repos.menu_ouvert() => self.menu_eteindre(false),
                    Some(Raccourci::Referme) => self.rapides.ouvre(false),
                    Some(Raccourci::Bouton) => self.bouton_du_pc(),
                    Some(Raccourci::Session(n)) => {
                        if let Err(e) = self.session.as_mut().unwrap().change_vt(n) {
                            eprintln!("session {n} : {e}");
                        }
                    }
                    Some(Raccourci::Quitte) => self.loop_signal.stop(),
                    Some(Raccourci::Verrouille) => self.ferme_a_cle(false),
                    None => {}
                }
            }
            InputEvent::PointerMotion { event } => {
                let p = self.seat.get_pointer().unwrap().current_location() + event.delta();
                let pos = (p.x.clamp(0.0, self.ecran.w as f64 - 1.0), p.y.clamp(0.0, self.ecran.h as f64 - 1.0));
                self.souris_va(pos.into(), event.time_msec());
            }
            InputEvent::PointerMotionAbsolute { event } => self.souris_va(event.position_transformed(self.ecran), event.time_msec()),
            InputEvent::PointerButton { event } => {
                let souris = self.seat.get_pointer().unwrap();
                let pos = souris.current_location();
                let pour_nous = match event.state() {
                    ButtonState::Pressed => !souris.is_grabbed() && self.appuie(pos),
                    ButtonState::Released => self.relache(pos),
                };
                if pour_nous {
                    return;
                }
                souris.button(self, &ButtonEvent { button: event.button_code(), state: event.state(), serial, time: event.time_msec() });
                souris.frame(self);
            }
            InputEvent::PointerAxis { event } => {
                let source = event.source();
                let mut trame = AxisFrame::new(event.time_msec()).source(source);
                for axe in [Axis::Horizontal, Axis::Vertical] {
                    let v120 = event.amount_v120(axe);
                    let v = event.amount(axe).unwrap_or_else(|| v120.unwrap_or(0.0) * 15.0 / 120.0);
                    if v != 0.0 {
                        trame = trame.value(axe, v);
                        if let Some(d) = v120 {
                            trame = trame.v120(axe, d as i32);
                        }
                    } else if source == AxisSource::Finger && event.amount(axe) == Some(0.0) {
                        trame = trame.stop(axe);
                    }
                }
                let souris = self.seat.get_pointer().unwrap();
                souris.axis(self, trame);
                souris.frame(self);
            }
            InputEvent::TouchDown { event } => self.doigt_pose(event.slot(), event.position_transformed(self.ecran), event.time_msec()),
            InputEvent::TouchMotion { event } => self.doigt_glisse(event.slot(), event.position_transformed(self.ecran), event.time_msec()),
            InputEvent::TouchUp { event } => self.doigt_leve(event.slot(), event.time_msec()),
            InputEvent::TouchFrame { .. } => {
                if let Some(ecran) = self.seat.get_touch() {
                    ecran.frame(self);
                }
            }
            InputEvent::TouchCancel { .. } => {
                if self.doigt.take().is_some() {
                    self.relache((-1.0, -1.0).into()); // Hors de tout : rien ne s'ouvre.
                }
                if let Some(ecran) = self.seat.get_touch() {
                    ecran.cancel(self);
                }
            }
            _ => {}
        }
    }
}
