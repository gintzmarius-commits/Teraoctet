//! Le stylet. Une appli qui sait s'en servir le reçoit tel quel, avec sa pression. Partout ailleurs, il joue la souris.
use smithay::{
    backend::input::{
        ButtonState, Event, InputBackend, InputEvent, ProximityState, TabletToolButtonEvent, TabletToolDescriptor, TabletToolEvent, TabletToolProximityEvent, TabletToolTipEvent, TabletToolTipState,
    },
    delegate_tablet_manager,
    input::{
        pointer::{CursorImageStatus, GrabStartData},
        Seat,
    },
    reexports::wayland_server::{protocol::wl_surface::WlSurface, Resource},
    utils::{Logical, Point, Serial, SERIAL_COUNTER},
    wayland::tablet_manager::{TabletDescriptor, TabletHandle, TabletSeatHandler, TabletSeatTrait, TabletToolHandle},
};

use crate::{
    entree::{DROIT, GAUCHE, MILIEU},
    etat::Bureau,
};

const PREMIER: u32 = 0x14b;
const DEUXIEME: u32 = 0x14c;

/// Pour les applis, le premier bouton est un clic du milieu, et le deuxième un clic droit. Beaucoup de stylets n'en ont qu'un, et on en attend
/// un clic droit, comme sous Windows : on échange les deux.
fn echange(bouton: u32) -> u32 {
    match bouton {
        PREMIER => DEUXIEME,
        DEUXIEME => PREMIER,
        autre => autre,
    }
}

/// Le stylet, tant qu'il est près de l'écran.
pub struct Stylet {
    outil: TabletToolHandle,
    tablette: TabletHandle,
    /// L'appli qui le reçoit tel quel, et où elle commence. Sans elle, il joue la souris.
    appli: Option<(WlSurface, Point<f64, Logical>)>,
    /// Il appuie.
    pose: Option<(Serial, Point<f64, Logical>)>,
    curseur: CursorImageStatus,
}

impl Bureau {
    /// Vrai : l'appli dessous reçoit le stylet, elle n'a pas besoin de la souris.
    pub fn stylet_direct(&self) -> bool {
        self.stylet.as_ref().is_some_and(|s| s.appli.is_some())
    }

    /// L'appli à cet endroit, si elle connaît les stylets.
    fn appli_a_stylet(&self, pos: Point<f64, Logical>) -> Option<(WlSurface, Point<f64, Logical>)> {
        let a_nous = self.a_nous(pos) || self.bord(pos).is_some() || pos.y >= self.ecran.h as f64 - 2.0;
        let dessous = self.sous(pos).filter(|_| !a_nous)?;
        let mut connait = false;
        let client = dessous.0.client()?.id();
        self.display_handle.backend_handle().with_all_objects_for(client, |o| connait |= o.interface().name == "zwp_tablet_seat_v2").ok()?;
        connait.then_some(dessous)
    }

    pub fn stylet_evenement<I: InputBackend>(&mut self, evenement: InputEvent<I>) {
        match evenement {
            InputEvent::TabletToolProximity { event } if event.state() == ProximityState::Out => self.stylet_part(event.time_msec()),
            InputEvent::TabletToolProximity { event } => self.stylet_va(&event),
            InputEvent::TabletToolAxis { event } => self.stylet_va(&event),
            InputEvent::TabletToolTip { event } => {
                self.stylet_va(&event);
                let (serial, time) = (SERIAL_COUNTER.next_serial(), event.time_msec());
                let pose = event.tip_state() == TabletToolTipState::Down;
                let a_nous = self.clic(GAUCHE, if pose { ButtonState::Pressed } else { ButtonState::Released }, serial, time);
                let ici = self.seat.get_pointer().unwrap().current_location();
                let Some(s) = &mut self.stylet else { return };
                s.pose = pose.then_some((serial, ici));
                if !pose {
                    s.outil.tip_up(time);
                } else if a_nous {
                    s.appli = None;
                } else if s.appli.is_some() {
                    s.outil.tip_down(serial, time);
                }
            }
            InputEvent::TabletToolButton { event } => {
                let (serial, time) = (SERIAL_COUNTER.next_serial(), event.time_msec());
                let a_nous = self.clic(if event.button() == DEUXIEME { MILIEU } else { DROIT }, event.button_state(), serial, time);
                if let Some(s) = self.stylet.as_ref().filter(|s| s.appli.is_some() && !a_nous) {
                    s.outil.button(echange(event.button()), event.button_state(), serial, time);
                }
            }
            _ => {}
        }
    }

    fn stylet_va<I: InputBackend>(&mut self, e: &impl TabletToolEvent<I>) {
        let (pos, time) = (self.sur_la_dalle(e), e.time_msec());
        if self.stylet.is_none() {
            let (siege, dh) = (self.seat.tablet_seat(), self.display_handle.clone());
            let tablette = siege.add_tablet::<Self>(&dh, &TabletDescriptor::from(&e.device()));
            let outil = siege.add_tool::<Self>(self, &dh, &e.tool());
            self.stylet = Some(Stylet { outil, tablette, appli: None, pose: None, curseur: CursorImageStatus::default_named() });
        }
        // Tant qu'il appuie, il reste à la même appli.
        let tenu = self.seat.get_pointer().unwrap().is_grabbed();
        let dessous = self.appli_a_stylet(pos);
        let Some(s) = &mut self.stylet else { return };
        if s.pose.is_none() && !tenu {
            s.appli = dessous;
        }
        self.souris_va(pos, time);
        let Some(s) = &self.stylet else { return };
        if s.appli.is_some() {
            self.curseur = s.curseur.clone();
        }
        if e.pressure_has_changed() {
            s.outil.pressure(e.pressure());
        }
        if e.distance_has_changed() {
            s.outil.distance(e.distance());
        }
        if e.tilt_has_changed() {
            s.outil.tilt(e.tilt());
        }
        if e.rotation_has_changed() {
            s.outil.rotation(e.rotation());
        }
        if e.slider_has_changed() {
            s.outil.slider_position(e.slider_position());
        }
        if e.wheel_has_changed() {
            s.outil.wheel(e.wheel_delta(), e.wheel_delta_discrete());
        }
        s.outil.motion(pos, s.appli.clone(), &s.tablette, SERIAL_COUNTER.next_serial(), time);
    }

    /// Dit s'il appuyait.
    pub fn stylet_lache(&mut self, time: u32) -> bool {
        self.stylet.take().is_some_and(|s| {
            s.outil.proximity_out(time);
            s.pose.is_some()
        })
    }

    /// Il s'éloigne : plus de flèche, comme après un doigt.
    fn stylet_part(&mut self, time: u32) {
        if self.stylet_lache(time) {
            self.clic(GAUCHE, ButtonState::Released, SERIAL_COUNTER.next_serial(), time);
        }
        self.dock.survole(None);
        self.au_doigt = true;
        self.sale = true;
    }

    /// L'appli l'a sur sa barre de titre, sur un bord, ou elle fait glisser quelque chose : elle le lâche, et il joue la souris jusqu'à ce qu'il se lève.
    pub fn prise_au_stylet(&mut self, surface: &WlSurface, serial: Serial) -> Option<(Seat<Bureau>, GrabStartData<Bureau>)> {
        let s = self.stylet.as_mut()?;
        let (_, location) = s.pose.filter(|(posee, _)| *posee == serial)?;
        s.appli.take_if(|(dessous, _)| dessous.id().same_client_as(&surface.id()))?;
        s.outil.proximity_out(0);
        Some((self.seat.clone(), GrabStartData { focus: None, button: GAUCHE, location }))
    }

    /// Ce que l'appli fait glisser suit le stylet comme il suivrait la souris.
    pub fn glisse_au_stylet(&mut self) {
        let Some(s) = self.stylet.as_mut().filter(|s| s.pose.is_some()) else { return };
        if s.appli.take().is_some() {
            s.outil.proximity_out(0);
        }
    }
}

impl TabletSeatHandler for Bureau {
    fn tablet_tool_image(&mut self, _: &TabletToolDescriptor, image: CursorImageStatus) {
        if let Some(s) = self.stylet.as_mut().filter(|s| s.appli.is_some()) {
            s.curseur = image.clone();
            self.curseur = image;
            self.sale = true;
        }
    }
}
delegate_tablet_manager!(Bureau);
