//! Le pavé tactile. Trois doigts vers le haut montrent toutes les fenêtres ; les autres gestes sont pour l'appli : pincer pour agrandir, par exemple.
use smithay::{
    backend::input::{Event, GestureBeginEvent as _, GestureEndEvent as _, GesturePinchUpdateEvent as _, GestureSwipeUpdateEvent as _, InputBackend, InputEvent},
    delegate_pointer_gestures,
    input::pointer::{
        GestureHoldBeginEvent, GestureHoldEndEvent, GesturePinchBeginEvent, GesturePinchEndEvent, GesturePinchUpdateEvent, GestureSwipeBeginEvent, GestureSwipeEndEvent, GestureSwipeUpdateEvent,
    },
    utils::SERIAL_COUNTER,
};

use crate::etat::Bureau;

/// Le chemin des trois doigts avant que la vue s'ouvre ou se ferme.
const CHEMIN: f64 = 60.0;

impl Bureau {
    pub fn geste<I: InputBackend>(&mut self, e: InputEvent<I>) {
        let souris = self.seat.get_pointer().unwrap();
        let serial = SERIAL_COUNTER.next_serial();
        match e {
            InputEvent::GestureSwipeBegin { event } if event.fingers() == 3 => self.trois_doigts = Some(0.0),
            InputEvent::GestureSwipeBegin { event } => souris.gesture_swipe_begin(self, &GestureSwipeBeginEvent { serial, time: event.time_msec(), fingers: event.fingers() }),
            InputEvent::GestureSwipeUpdate { event } => {
                let Some(avant) = self.trois_doigts else {
                    return souris.gesture_swipe_update(self, &GestureSwipeUpdateEvent { time: event.time_msec(), delta: event.delta() });
                };
                let y = avant + event.delta_y();
                self.trois_doigts = Some(y);
                if avant > -CHEMIN && y <= -CHEMIN {
                    self.recents_ouvre();
                } else if avant < CHEMIN && y >= CHEMIN {
                    self.recents_ferme(None);
                }
            }
            InputEvent::GestureSwipeEnd { event } => {
                if self.trois_doigts.take().is_none() {
                    souris.gesture_swipe_end(self, &GestureSwipeEndEvent { serial, time: event.time_msec(), cancelled: event.cancelled() });
                }
            }
            InputEvent::GesturePinchBegin { event } => souris.gesture_pinch_begin(self, &GesturePinchBeginEvent { serial, time: event.time_msec(), fingers: event.fingers() }),
            InputEvent::GesturePinchUpdate { event } => {
                souris.gesture_pinch_update(self, &GesturePinchUpdateEvent { time: event.time_msec(), delta: event.delta(), scale: event.scale(), rotation: event.rotation() })
            }
            InputEvent::GesturePinchEnd { event } => souris.gesture_pinch_end(self, &GesturePinchEndEvent { serial, time: event.time_msec(), cancelled: event.cancelled() }),
            InputEvent::GestureHoldBegin { event } => souris.gesture_hold_begin(self, &GestureHoldBeginEvent { serial, time: event.time_msec(), fingers: event.fingers() }),
            InputEvent::GestureHoldEnd { event } => souris.gesture_hold_end(self, &GestureHoldEndEvent { serial, time: event.time_msec(), cancelled: event.cancelled() }),
            _ => {}
        }
    }
}

delegate_pointer_gestures!(Bureau);
