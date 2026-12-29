//! La souris et le clavier. Repris de smallvil, l'exemple de Smithay (licence MIT, LICENCE-SMITHAY.txt).
use smithay::{
    backend::input::{AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event, InputBackend, InputEvent, KeyboardKeyEvent, PointerAxisEvent, PointerButtonEvent},
    input::{
        keyboard::FilterResult,
        pointer::{AxisFrame, ButtonEvent, MotionEvent},
    },
    utils::SERIAL_COUNTER,
};

use crate::etat::Bureau;

impl Bureau {
    pub fn evenement<I: InputBackend>(&mut self, evenement: InputEvent<I>) {
        let serial = SERIAL_COUNTER.next_serial();
        match evenement {
            InputEvent::Keyboard { event } => {
                let clavier = self.seat.get_keyboard().unwrap();
                clavier.input::<(), _>(self, event.key_code(), event.state(), serial, event.time_msec(), |_, _, _| FilterResult::Forward);
            }
            InputEvent::PointerMotionAbsolute { event } => {
                let pos = event.position_transformed(self.ecran);
                let dock = self.dock.sous(pos, self.ecran).is_some();
                // Le bas de l'écran rappelle le dock ; il repart quand la souris le quitte.
                let rappele = pos.y >= self.ecran.h as f64 - 2.0 || self.dock.rappele && dock;
                if rappele != self.dock.rappele {
                    self.dock.rappele = rappele;
                    self.sale = true;
                }
                let sous = if dock { None } else { self.sous(pos) };
                let souris = self.seat.get_pointer().unwrap();
                souris.motion(self, sous, &MotionEvent { location: pos, serial, time: event.time_msec() });
                souris.frame(self);
            }
            InputEvent::PointerButton { event } => {
                let souris = self.seat.get_pointer().unwrap();
                let pos = souris.current_location();
                if event.state() == ButtonState::Pressed && !souris.is_grabbed() {
                    if let Some(place) = self.dock.sous(pos, self.ecran) {
                        self.dock.appuyee = place;
                        if let Some(k) = place {
                            self.dock.applis[k].appui.va(0.86, crate::anim::ACCUEIL);
                            self.sale = true;
                        }
                        return;
                    }
                    let i = self.space.element_under(pos).map(|(w, _)| w.clone()).and_then(|w| self.fens.iter().position(|f| f.window == w));
                    self.donne_la_main(i);
                } else if let Some(k) = self.dock.appuyee.take().filter(|_| event.state() == ButtonState::Released) {
                    if self.dock.sous(pos, self.ecran) == Some(Some(k)) {
                        self.clic_dock(k);
                    } else {
                        self.dock.applis[k].appui.va(1.0, crate::anim::UI);
                        self.sale = true;
                    }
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
            _ => {}
        }
    }
}
