//! L'écran tactile. Un doigt posé sur une appli lui appartient ; posé sur le dock ou au bord du bas, il est au bureau.
use std::time::{Duration, Instant};

use smithay::{
    backend::input::TouchSlot,
    input::touch::{DownEvent, GrabStartData, MotionEvent, OrientationEvent, ShapeEvent, TouchGrab, TouchInnerHandle, UpEvent},
    reexports::{
        calloop::timer::{TimeoutAction, Timer},
        wayland_server::protocol::wl_surface::WlSurface,
    },
    utils::{Logical, Point, Serial, SERIAL_COUNTER},
};

use crate::etat::Bureau;

/// Depuis le bas de l'écran, sur cette hauteur : glisser vers le haut rappelle le dock.
const BORD: f64 = 16.0;
/// Posé sans bouger aussi longtemps, il ouvre un menu, comme le bouton droit.
const LONG: Duration = Duration::from_millis(550);

/// Le doigt que le bureau garde pour lui.
pub struct Doigt {
    slot: TouchSlot,
    depart: Point<f64, Logical>,
    ou: Point<f64, Logical>,
    pose: Instant,
}

impl Bureau {
    fn tiens_doigt(&mut self, slot: TouchSlot, pos: Point<f64, Logical>) {
        let pose = Instant::now();
        self.doigt = Some(Doigt { slot, depart: pos, ou: pos, pose });
        let _ = self.boucle.insert_source(Timer::from_duration(LONG), move |_, _, bureau: &mut Bureau| {
            if let Some(d) = bureau.doigt.as_ref().filter(|d| d.pose == pose && (d.ou.x - d.depart.x).hypot(d.ou.y - d.depart.y) < 10.0) {
                let ou = d.ou;
                bureau.doigt_insiste(ou);
            }
            TimeoutAction::Drop
        });
    }

    fn dock_cache(&self) -> bool {
        self.dock.y.but != 0.0
    }

    pub fn doigt_pose(&mut self, slot: TouchSlot, pos: Point<f64, Logical>, time: u32) {
        let Some(ecran) = self.seat.get_touch() else { return };
        self.au_doigt = true;
        self.sale = true;
        self.dock.survole(None);
        if self.photo.ouverte() {
            self.doigt = Some(Doigt { slot, depart: pos, ou: pos, pose: Instant::now() });
            return self.photo_appuie(pos);
        }
        if self.clavier_pose(Some(slot), pos) {
            return;
        }
        if self.doigt.is_none() && !ecran.is_grabbed() {
            if self.hors_du_menu(pos) {
                self.tiens_doigt(slot, pos);
                return;
            }
            if self.dock.sous(pos).is_none() {
                self.dock.rappele = false;
            }
            if self.dock_cache() && pos.y >= self.ecran.h as f64 - BORD || self.appuie(pos) || self.sur_le_fond(pos) {
                self.tiens_doigt(slot, pos);
                return;
            }
        }
        let sous = if self.a_nous(pos) { None } else { self.sous(pos) };
        ecran.down(self, sous, &DownEvent { slot, location: pos, serial: SERIAL_COUNTER.next_serial(), time });
    }

    pub fn doigt_glisse(&mut self, slot: TouchSlot, pos: Point<f64, Logical>, time: u32) {
        if self.clavier_glisse(Some(slot), pos) {
            return;
        }
        if self.photo.ouverte() {
            return self.photo_glisse(pos);
        }
        let cache = self.dock_cache();
        if let Some(d) = self.doigt.as_mut().filter(|d| d.slot == slot) {
            d.ou = pos;
            if cache && d.depart.y - pos.y > 24.0 {
                self.dock.rappele = true;
                self.sale = true;
            }
            self.menus_survole(pos);
            self.rapides_glisse(pos);
            self.tiroir_glisse(pos);
            self.dock.tire(pos.x);
            self.sale |= self.dock.tiree().is_some();
            return;
        }
        if let Some(g) = &mut self.glissee {
            (g.doigt, self.sale) = (Some(pos), true);
        }
        let Some(ecran) = self.seat.get_touch() else { return };
        let sous = self.sous(pos);
        ecran.motion(self, sous, &MotionEvent { slot, location: pos, time });
    }

    pub fn doigt_leve(&mut self, slot: TouchSlot, time: u32) {
        if self.clavier_leve(Some(slot)) {
            return;
        }
        if let Some(d) = self.doigt.take_if(|d| d.slot == slot) {
            if self.photo.ouverte() && self.photo_relache() {
                return;
            }
            self.relache(d.ou);
            return;
        }
        let Some(ecran) = self.seat.get_touch() else { return };
        ecran.up(self, &UpEvent { slot, serial: SERIAL_COUNTER.next_serial(), time });
    }
}

/// Une fenêtre qu'on déplace ou qu'on étire au doigt : l'appli ne voit plus rien jusqu'à ce qu'il se lève.
pub struct Glisse {
    pub start_data: GrabStartData<Bureau>,
    /// Reçoit le chemin parcouru depuis le départ, puis `None` quand le doigt se lève.
    pub suit: Box<dyn FnMut(&mut Bureau, Option<Point<f64, Logical>>) + Send>,
}

impl TouchGrab<Bureau> for Glisse {
    fn down(&mut self, _: &mut Bureau, _: &mut TouchInnerHandle<'_, Bureau>, _: Option<(WlSurface, Point<f64, Logical>)>, _: &DownEvent, _: Serial) {}

    fn up(&mut self, data: &mut Bureau, handle: &mut TouchInnerHandle<'_, Bureau>, event: &UpEvent, seq: Serial) {
        handle.up(data, event, seq);
        if event.slot == self.start_data.slot {
            handle.unset_grab(self, data);
        }
    }

    fn motion(&mut self, data: &mut Bureau, _: &mut TouchInnerHandle<'_, Bureau>, _: Option<(WlSurface, Point<f64, Logical>)>, event: &MotionEvent, _: Serial) {
        if event.slot == self.start_data.slot {
            (self.suit)(data, Some(event.location - self.start_data.location));
            data.sale = true;
        }
    }

    fn frame(&mut self, data: &mut Bureau, handle: &mut TouchInnerHandle<'_, Bureau>, seq: Serial) {
        handle.frame(data, seq);
    }

    fn cancel(&mut self, data: &mut Bureau, handle: &mut TouchInnerHandle<'_, Bureau>, seq: Serial) {
        handle.cancel(data, seq);
        handle.unset_grab(self, data);
    }

    fn shape(&mut self, _: &mut Bureau, _: &mut TouchInnerHandle<'_, Bureau>, _: &ShapeEvent, _: Serial) {}

    fn orientation(&mut self, _: &mut Bureau, _: &mut TouchInnerHandle<'_, Bureau>, _: &OrientationEvent, _: Serial) {}

    fn start_data(&self) -> &GrabStartData<Bureau> {
        &self.start_data
    }

    fn unset(&mut self, data: &mut Bureau) {
        (self.suit)(data, None);
    }
}
