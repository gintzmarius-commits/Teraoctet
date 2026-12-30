//! La souris et le clavier. Repris de smallvil, l'exemple de Smithay (licence MIT, LICENCE-SMITHAY.txt).
use std::time::Duration;

use smithay::{
    backend::{
        input::{Axis, AxisSource, ButtonState, Event, InputBackend, InputEvent, KeyState, KeyboardKeyEvent, PointerAxisEvent, PointerButtonEvent, PointerMotionEvent, Switch, SwitchState, SwitchToggleEvent, TouchEvent},
        session::Session,
    },
    input::{
        keyboard::{keysyms, FilterResult, Keysym},
        pointer::{AxisFrame, ButtonEvent, Focus, GrabStartData, MotionEvent},
    },
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Clock, Logical, Monotonic, Point, Rectangle, Serial, SERIAL_COUNTER},
};

use crate::{
    etat::Bureau,
    photo,
    reglages::Quoi,
    taille::{ResizeEdge, ResizeSurfaceGrab},
};

// Les boutons de la souris (BTN_LEFT, BTN_RIGHT, BTN_MIDDLE).
pub const GAUCHE: u32 = 0x110;
pub const DROIT: u32 = 0x111;
pub const MILIEU: u32 = 0x112;

/// Les touches qui ne vont jamais à l'appli.
enum Raccourci {
    /// Ctrl+Alt+F1 à F12 : une autre session.
    Session(i32),
    /// Ctrl+Alt+Suppr : le menu « Éteindre ».
    CtrlAltSuppr,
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
    /// On cherche une appli. Vrai : avec Ctrl, Alt ou Super.
    Tape(Keysym, bool),
    /// Pour le menu ouvert, ou pour la vue des fenêtres.
    Menu(Keysym),
    Fenetres(Keysym),
    /// Une capture d'écran, puis une touche pendant qu'on la choisit.
    Photo(photo::Quoi),
    Choisit(Keysym),
    /// Super+Alt+8, puis + et -.
    Loupe(i32),
    /// Super+Alt+S
    Lecteur,
    /// Super+S : les réglages rapides, puis une touche pendant qu'ils sont ouverts.
    Rapides,
    Regle(Keysym),
    /// Une touche dans le menu « Éteindre ».
    Eteindre(Keysym),
    /// Super+1 à 9 : une appli du dock.
    Dock(usize),
    /// Super et une flèche, Super+H, Super+D, Alt+F4 (bords.rs).
    Fenetre(Keysym),
    /// Alt+Tab. Avec Maj, dans l'autre sens : -1.
    AltTab(isize),
}

impl Bureau {
    /// Cet endroit est au bureau : l'appli dessous ne voit ni la souris ni le doigt.
    pub fn a_nous(&self, pos: Point<f64, Logical>) -> bool {
        self.repos.menu_ouvert() || self.admin.ouvert() || self.menus.ouvert() || self.photo.ouverte() || self.recents.ouvert() || self.tiroir.ouvert() || self.barre_sous(pos) || self.dock.sous(pos).is_some() || self.rapides_sous(pos)
    }

    pub fn souris_va(&mut self, pos: Point<f64, Logical>, time: u32) {
        if self.photo.ouverte() {
            self.photo_glisse(pos);
            (self.au_doigt, self.etire, self.curseur) = (false, None, smithay::input::pointer::CursorImageStatus::default_named());
            return self.souris_dit(None, pos, time);
        }
        let dock = self.dock.sous(pos);
        // Le bas de l'écran rappelle le dock ; il repart quand la souris le quitte.
        let rappele = pos.y >= self.ecran.h as f64 - 2.0 && pos.x < self.ecran.w as f64 || self.dock.rappele && (dock.is_some() || self.dock.tiree().is_some());
        if rappele != self.dock.rappele {
            self.dock.rappele = rappele;
            self.sale = true;
        }
        self.sale |= self.fleche.is_some();
        self.au_doigt = false;
        self.rapides_glisse(pos);
        self.clavier_glisse(None, pos);
        self.dock.tire(pos.x);
        self.sale |= self.dock.tiree().is_some();
        self.menus_survole(pos);
        self.recents_survole(pos);
        let (souris, a_nous) = (self.seat.get_pointer().unwrap(), self.a_nous(pos));
        let menu = self.repos.menu_ouvert() || self.admin.ouvert() || self.menus.ouvert();
        if !menu {
            self.tiroir_survole(pos);
        }
        // Une fenêtre qu'on déplace passe au-dessus du dock sans rien soulever.
        let sur = self.dock.tiree().or(dock.flatten().filter(|_| !menu && !souris.is_grabbed()));
        self.sale |= self.dock.survole(sur);
        if !souris.is_grabbed() {
            let bords = if a_nous { None } else { self.bord(pos) };
            self.etire = bords.map(|(_, b)| match (b.intersects(ResizeEdge::LEFT | ResizeEdge::RIGHT), b.intersects(ResizeEdge::TOP | ResizeEdge::BOTTOM)) {
                (true, false) => 0,
                (false, true) => 2,
                _ if b == ResizeEdge::TOP_LEFT || b == ResizeEdge::BOTTOM_RIGHT => 1,
                _ => 3,
            });
        }
        self.souris_dit(self.vise(pos), pos, time);
    }

    /// L'appli sous la souris, et où elle commence. Rien si cet endroit est au bureau.
    fn vise(&self, pos: Point<f64, Logical>) -> Option<(WlSurface, Point<f64, Logical>)> {
        if self.stylet_direct() || self.a_nous(pos) { None } else { self.sous(pos) }
    }

    fn souris_dit(&mut self, sous: Option<(WlSurface, Point<f64, Logical>)>, pos: Point<f64, Logical>, time: u32) {
        let souris = self.seat.get_pointer().unwrap();
        if sous.is_none() && !souris.is_grabbed() {
            self.curseur = smithay::input::pointer::CursorImageStatus::default_named();
        }
        // Un bouton tenu garde la souris à l'appli où il a été pressé : on lui redira tout quand il se lèvera.
        self.visee = sous.clone().filter(|_| !souris.is_grabbed());
        souris.motion(self, sous, &MotionEvent { location: pos, serial: SERIAL_COUNTER.next_serial(), time });
        souris.frame(self);
    }

    /// Une fenêtre vient de s'ouvrir, de partir ou de bouger sous la souris immobile : sans cela, le clic suivant serait perdu.
    pub fn souris_revoit(&mut self) {
        let souris = self.seat.get_pointer().unwrap();
        if self.au_doigt || self.stylet.is_some() || self.verrouille() || self.photo.ouverte() || souris.is_grabbed() {
            return;
        }
        let pos = souris.current_location();
        let sous = self.vise(pos);
        if sous != self.visee {
            self.souris_dit(sous, pos, Duration::from(Clock::<Monotonic>::new().now()).as_millis() as u32);
        }
    }

    /// Un clic ou un doigt se pose. Dit si c'est sur le bureau lui-même ; sinon, l'appli dessous passe devant.
    pub fn appuie(&mut self, pos: Point<f64, Logical>) -> bool {
        self.sale = true;
        if self.menu_appuie(pos) || self.admin_appuie(pos) || self.menus_appuie(pos) {
            return true;
        }
        if self.rapides_appuie(pos) {
            if self.rapides.ouvert() {
                self.tiroir_ouvre(false);
                self.recents_ferme(None);
            }
            return true;
        }
        if self.barre_appuie(pos) || self.recents_appuie(pos) || self.tiroir_appuie(pos) {
            return true;
        }
        if let Some(place) = self.dock.sous(pos) {
            if let Some(k) = place {
                self.dock.prend(k, pos.x);
            }
            return true;
        }
        let dessous = self.space.element_under(self.chez_fenetres(pos)).and_then(|(w, _)| self.fens.iter().position(|f| &f.window == w));
        let i = self.bord(pos).map(|b| b.0).or(dessous);
        self.donne_la_main(i);
        false
    }

    /// Le clic ou le doigt se lève. Dit si le bureau l'attendait.
    pub fn relache(&mut self, pos: Point<f64, Logical>) -> bool {
        self.sale = true;
        if self.menu_relache(pos) || self.admin_relache(pos) || self.menus_relache(pos) || self.rapides_relache(pos) || self.recents_relache(pos) || self.tiroir_relache(pos) {
            return true;
        }
        if let Some(n) = self.signet_tenu.take() {
            if self.signet_sous(pos) == Some(n) {
                self.signet_clic(pos, false);
            }
            return true;
        }
        let tiree = self.dock.tiree().is_some();
        let Some(k) = self.dock.appuyee.take() else { return false };
        if !tiree && self.dock.sous(pos) == Some(Some(k)) {
            self.clic_dock(k);
        } else if self.dock.lache(k) {
            self.dock.retiens();
        }
        true
    }

    /// Un bouton de la souris, ou ce qui en joue le rôle. Dit si c'était pour le bureau.
    pub fn clic(&mut self, bouton: u32, etat: ButtonState, serial: Serial, time: u32) -> bool {
        self.super_seul = false;
        if self.photo.ouverte() {
            match etat {
                ButtonState::Released if self.photo_relache() => return true,
                ButtonState::Released => {}
                ButtonState::Pressed => {
                    if bouton == GAUCHE {
                        self.photo_appuie(self.seat.get_pointer().unwrap().current_location());
                    } else {
                        self.photo_ferme();
                    }
                    return true;
                }
            }
        }
        let souris = self.seat.get_pointer().unwrap();
        let pos = souris.current_location();
        let pour_nous = match etat {
            ButtonState::Pressed if !souris.is_grabbed() && self.hors_du_menu(pos) => {
                self.clic_avale = true;
                true
            }
            ButtonState::Released if std::mem::take(&mut self.clic_avale) => true,
            ButtonState::Pressed if !souris.is_grabbed() && self.clavier_pose(None, pos) => true,
            ButtonState::Released if self.clavier_leve(None) => true,
            ButtonState::Pressed if !souris.is_grabbed() && matches!(bouton, DROIT | MILIEU) && !self.menus.ouvert() && self.autre_clic(bouton == DROIT, pos) => true,
            ButtonState::Pressed => !souris.is_grabbed() && self.appuie(pos),
            ButtonState::Released => self.relache(pos),
        };
        if pour_nous {
            return true;
        }
        if let Some((i, bords)) = self.bord(pos).filter(|_| etat == ButtonState::Pressed && !souris.is_grabbed() && bouton == GAUCHE) {
            let window = self.fens[i].window.clone();
            let zone = Rectangle::new(self.space.element_location(&window).unwrap_or_default(), window.geometry().size);
            let debut = GrabStartData { focus: None, button: GAUCHE, location: pos };
            souris.set_grab(self, ResizeSurfaceGrab::start(debut, window, bords, zone), serial, Focus::Clear);
        }
        souris.button(self, &ButtonEvent { button: bouton, state: etat, serial, time });
        souris.frame(self);
        false
    }

    pub fn evenement<I: InputBackend>(&mut self, evenement: InputEvent<I>) {
        if self.quelqu_un(&evenement) {
            return;
        }
        if let InputEvent::SwitchToggle { event } = &evenement {
            if event.switch() == Some(Switch::TabletMode) {
                self.en_tablette(event.state() == SwitchState::On);
            }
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
                let (mut panneau, mut lache) = (false, false);
                self.frappe_cesse(event.key_code(), appui);
                if self.lecteur_touche(event.key_code(), appui, event.time_msec()) {
                    self.super_seul = false;
                    return;
                }
                let raccourci = clavier.input(self, event.key_code(), event.state(), serial, event.time_msec(), |bureau, touches, touche| {
                    let sym = touche.modified_sym().raw();
                    // Super, pressée puis relâchée seule : toutes les applis. L'appli la voit passer aussi, sinon elle la croirait encore enfoncée.
                    let logo = matches!(sym, keysyms::KEY_Super_L | keysyms::KEY_Super_R);
                    if appui {
                        bureau.super_seul = logo;
                    } else if logo {
                        panneau = std::mem::take(&mut bureau.super_seul);
                    }
                    // Alt+Tab : on a lâché Alt.
                    lache = !appui && bureau.recents.tenu && !touches.alt && !touches.logo;
                    let a_nous = match sym {
                        keysyms::KEY_XF86AudioRaiseVolume => Some(Raccourci::Pas(Quoi::Son, 0.05)),
                        keysyms::KEY_XF86AudioLowerVolume => Some(Raccourci::Pas(Quoi::Son, -0.05)),
                        keysyms::KEY_XF86AudioMute => Some(Raccourci::Muet),
                        keysyms::KEY_XF86MonBrightnessUp => Some(Raccourci::Pas(Quoi::Lumiere, 0.05)),
                        keysyms::KEY_XF86MonBrightnessDown => Some(Raccourci::Pas(Quoi::Lumiere, -0.05)),
                        keysyms::KEY_Print | keysyms::KEY_Sys_Req if !bureau.photo.ouverte() => Some(Raccourci::Photo(match (touches.shift, touches.alt) {
                            (true, _) => photo::Quoi::Tout,
                            (_, true) => photo::Quoi::Fenetre,
                            _ => photo::Quoi::Choix,
                        })),
                        keysyms::KEY_XF86PowerOff if seul => Some(Raccourci::Bouton),
                        keysyms::KEY_Escape if bureau.rapides.ouvert() || bureau.repos.menu_ouvert() => Some(Raccourci::Referme),
                        // Le menu « Éteindre » est devant : l'appli ne reçoit rien.
                        _ if bureau.repos.menu_ouvert() => Some(Raccourci::Eteindre(touche.modified_sym())),
                        _ => None,
                    };
                    if let Some(r) = a_nous {
                        return FilterResult::Intercept(if appui { r } else { Raccourci::Lache });
                    }
                    // La touche du 8, quel que soit le clavier : en français, il lui faut Maj.
                    let loupe = match sym {
                        _ if !(appui && touches.logo && touches.alt) => None,
                        _ if touche.modified_sym().raw() == keysyms::KEY_8 || touche.raw_code().raw() == 17 => Some(0),
                        keysyms::KEY_plus | keysyms::KEY_equal | keysyms::KEY_KP_Add => Some(1),
                        keysyms::KEY_minus | keysyms::KEY_KP_Subtract => Some(-1),
                        _ => None,
                    };
                    if let Some(cran) = loupe {
                        return FilterResult::Intercept(Raccourci::Loupe(cran));
                    }
                    match sym {
                        keysyms::KEY_s | keysyms::KEY_S if appui && touches.logo && touches.alt => FilterResult::Intercept(Raccourci::Lecteur),
                        keysyms::KEY_XF86Switch_VT_1..=keysyms::KEY_XF86Switch_VT_12 if seul && appui => FilterResult::Intercept(Raccourci::Session((sym - keysyms::KEY_XF86Switch_VT_1 + 1) as i32)),
                        keysyms::KEY_Delete if seul && appui && touches.ctrl && touches.alt => FilterResult::Intercept(Raccourci::CtrlAltSuppr),
                        keysyms::KEY_l | keysyms::KEY_L if appui && touches.logo && bureau.rapides.cle() => FilterResult::Intercept(Raccourci::Verrouille),
                        _ if appui && !logo && bureau.photo.ouverte() => FilterResult::Intercept(Raccourci::Choisit(touche.modified_sym())),
                        keysyms::KEY_S if appui && touches.logo => FilterResult::Intercept(Raccourci::Photo(photo::Quoi::Choix)),
                        _ if appui && !logo && bureau.admin.ouvert() => FilterResult::Intercept(Raccourci::Tape(touche.modified_sym(), touches.ctrl || touches.alt || touches.logo)),
                        _ if appui && !logo && bureau.menus.ouvert() => FilterResult::Intercept(Raccourci::Menu(touche.modified_sym())),
                        _ if appui && !logo && bureau.recents.ouvert() => FilterResult::Intercept(Raccourci::Fenetres(touche.modified_sym())),
                        keysyms::KEY_Tab | keysyms::KEY_ISO_Left_Tab if appui && (touches.alt || touches.logo) && !touches.ctrl => FilterResult::Intercept(Raccourci::AltTab(if sym == keysyms::KEY_Tab { 1 } else { -1 })),
                        _ if appui && !logo && !touches.logo && bureau.rapides.ouvert() => FilterResult::Intercept(Raccourci::Regle(touche.modified_sym())),
                        keysyms::KEY_s if appui && touches.logo && !touches.ctrl => FilterResult::Intercept(Raccourci::Rapides),
                        // La rangée des chiffres, quel que soit le clavier.
                        _ if appui && touches.logo && !touches.ctrl && !touches.alt && !touches.shift && (10..=18).contains(&touche.raw_code().raw()) => FilterResult::Intercept(Raccourci::Dock(touche.raw_code().raw() as usize - 10)),
                        _ if appui && !logo && bureau.tiroir.ouvert() => FilterResult::Intercept(Raccourci::Tape(touche.modified_sym(), touches.ctrl || touches.alt || touches.logo)),
                        keysyms::KEY_F4 if appui && touches.alt && !touches.ctrl => FilterResult::Intercept(Raccourci::Fenetre(touche.modified_sym())),
                        keysyms::KEY_Up | keysyms::KEY_Down | keysyms::KEY_Left | keysyms::KEY_Right | keysyms::KEY_h | keysyms::KEY_H | keysyms::KEY_d | keysyms::KEY_D if appui && touches.logo && !touches.ctrl && !touches.alt && !touches.shift => {
                            FilterResult::Intercept(Raccourci::Fenetre(touche.modified_sym()))
                        }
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
                    Some(Raccourci::Rapides) => self.rapides.ouvre_au_clavier(),
                    Some(Raccourci::Regle(sym)) => self.rapides_tape(sym),
                    Some(Raccourci::Eteindre(sym)) => self.menu_tape(sym),
                    Some(Raccourci::Dock(n)) => {
                        if let Some(k) = self.dock.rang(n) {
                            self.clic_dock(k);
                        }
                    }
                    Some(Raccourci::Bouton) => self.bouton_du_pc(),
                    Some(Raccourci::Session(n)) => {
                        if let Err(e) = self.session.as_mut().unwrap().change_vt(n) {
                            eprintln!("session {n} : {e}");
                        }
                    }
                    Some(Raccourci::CtrlAltSuppr) => self.menu_eteindre(true),
                    Some(Raccourci::Verrouille) => self.ferme_a_cle(false),
                    Some(Raccourci::Tape(sym, tenue)) => self.frappe(event.key_code(), sym, tenue),
                    Some(Raccourci::Menu(sym)) => self.menus_tape(sym),
                    Some(Raccourci::Fenetres(sym)) => self.recents_tape(sym),
                    Some(Raccourci::Loupe(cran)) => {
                        self.rapides.loupe_touche(cran);
                        self.loupe_suit();
                    }
                    Some(Raccourci::Lecteur) => self.rapides.lecteur_touche(),
                    Some(Raccourci::Fenetre(sym)) => self.fenetre_touche(sym),
                    Some(Raccourci::Photo(quoi)) => self.photo_demande(quoi, false),
                    Some(Raccourci::Choisit(sym)) => self.photo_tape(sym),
                    Some(Raccourci::AltTab(sens)) => self.alt_tab(sens),
                    None => {}
                }
                if lache {
                    self.alt_lache();
                }
                if panneau && !self.repos.menu_ouvert() {
                    self.tiroir_ouvre(!self.tiroir.ouvert());
                }
            }
            InputEvent::PointerMotion { event } => {
                let p = self.seat.get_pointer().unwrap().current_location() + event.delta();
                self.souris_va(self.dans_les_ecrans(p), event.time_msec());
            }
            InputEvent::PointerMotionAbsolute { event } => self.souris_va(self.sur_ecran(&event), event.time_msec()),
            InputEvent::PointerButton { event } => {
                self.clic(event.button_code(), event.state(), serial, event.time_msec());
            }
            InputEvent::PointerAxis { event } => {
                self.super_seul = false;
                if self.admin.ouvert() || self.menus.ouvert() || self.recents.ouvert() || self.photo.ouverte() {
                    return;
                }
                let source = event.source();
                if self.tiroir.ouvert() {
                    let (doigts, v) = (source == AxisSource::Finger, event.amount(Axis::Vertical));
                    match v.or_else(|| event.amount_v120(Axis::Vertical).map(|v| v * 15.0 / 120.0)) {
                        Some(0.0) if doigts => self.tiroir_roule(None, true),
                        Some(v) if v != 0.0 => self.tiroir_roule(Some(v), doigts),
                        _ => {}
                    }
                    return;
                }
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
            InputEvent::TouchDown { event } => self.doigt_pose(event.slot(), self.sous_la_loupe(self.sur_la_dalle(&event)), event.time_msec()),
            InputEvent::TouchMotion { event } => self.doigt_glisse(event.slot(), self.sous_la_loupe(self.sur_la_dalle(&event)), event.time_msec()),
            InputEvent::TouchUp { event } => self.doigt_leve(event.slot(), event.time_msec()),
            InputEvent::TouchFrame { .. } => {
                if let Some(ecran) = self.seat.get_touch() {
                    ecran.frame(self);
                }
            }
            InputEvent::TouchCancel { .. } => {
                self.clavier_lache();
                if self.doigt.take().is_some() {
                    self.relache((-1.0, -1.0).into()); // Hors de tout : rien ne s'ouvre.
                }
                if let Some(ecran) = self.seat.get_touch() {
                    ecran.cancel(self);
                }
            }
            e @ (InputEvent::TabletToolAxis { .. } | InputEvent::TabletToolProximity { .. } | InputEvent::TabletToolTip { .. } | InputEvent::TabletToolButton { .. }) => self.stylet_evenement(e),
            autre if !self.photo.ouverte() => self.geste(autre),
            _ => {}
        }
    }
}
