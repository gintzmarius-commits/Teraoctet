//! Ce que les applis demandent au bureau. Repris de smallvil, l'exemple de Smithay (licence MIT, LICENCE-SMITHAY.txt).
use std::{io::Write as _, os::fd::OwnedFd};

use smithay::{
    backend::{allocator::dmabuf::Dmabuf, renderer::utils::on_commit_buffer_handler},
    delegate_compositor, delegate_data_device, delegate_dmabuf, delegate_fractional_scale, delegate_output, delegate_seat, delegate_shm, delegate_viewporter, delegate_xdg_shell,
    desktop::{find_popup_root_surface, get_popup_toplevel_coords, PopupKeyboardGrab, PopupKind, Window},
    input::{
        pointer::{CursorImageStatus, Focus, GrabStartData},
        touch,
        Seat, SeatHandler, SeatState,
    },
    reexports::{
        wayland_protocols::xdg::shell::server::xdg_toplevel::{self, State},
        wayland_server::{
            protocol::{wl_buffer::WlBuffer, wl_data_source::WlDataSource, wl_output::WlOutput, wl_seat::WlSeat, wl_surface::WlSurface},
            Client, Resource,
        },
    },
    utils::{Logical, Point, Rectangle, Serial},
    wayland::{
        buffer::BufferHandler,
        compositor::{get_parent, is_sync_subsurface, with_states, CompositorClientState, CompositorHandler, CompositorState, SurfaceAttributes},
        dmabuf::{DmabufGlobal, DmabufHandler, DmabufState, ImportNotifier},
        fractional_scale::{with_fractional_scale, FractionalScaleHandler},
        output::OutputHandler,
        selection::{
            data_device::{set_data_device_focus, ClientDndGrabHandler, DataDeviceHandler, DataDeviceState, ServerDndGrabHandler},
            SelectionHandler, SelectionSource, SelectionTarget,
        },
        shell::xdg::{PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState},
        shm::{ShmHandler, ShmState},
    },
};

use crate::{
    deplace::MoveSurfaceGrab,
    doigt::Glisse,
    etat::{Bureau, ClientState, Fen},
    taille::{self, ResizeSurfaceGrab},
};

impl CompositorHandler for Bureau {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor_state
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        &client.get_data::<ClientState>().unwrap().compositor_state
    }

    fn commit(&mut self, surface: &WlSurface) {
        on_commit_buffer_handler::<Self>(surface);
        self.sale = true;
        if !is_sync_subsurface(surface) {
            let mut racine = surface.clone();
            while let Some(parent) = get_parent(&racine) {
                racine = parent;
            }
            if let Some(i) = self.position(&racine) {
                self.fens[i].window.on_commit();
                thread_local!(static VUE: std::cell::Cell<(i32, i32)> = const { std::cell::Cell::new((0, 0)) });
                let g = self.fens[i].window.geometry().size;
                if VUE.replace((g.w, g.h)) != (g.w, g.h) {
                    eprintln!("DIAG image de {}x{}, agrandie {}", g.w, g.h, self.fens[i].agrandie);
                }
            }
        }
        if let Some(i) = self.position(surface) {
            let t = self.fens[i].window.toplevel().unwrap().clone();
            if !t.is_initial_configure_sent() {
                t.send_configure();
            }
            self.insiste(i);
            self.nouvelle_image(surface);
        }
        if let Some(g) = self.glissee.as_mut().filter(|g| g.surface == *surface) {
            g.coin += with_states(surface, |e| e.cached_state.get::<SurfaceAttributes>().current().buffer_delta.take()).unwrap_or_default();
        }
        self.popups.commit(surface);
        if let Some(PopupKind::Xdg(p)) = self.popups.find_popup(surface) {
            if !p.is_initial_configure_sent() {
                let _ = p.send_configure();
            }
        }
        taille::handle_commit(&mut self.space, surface);
    }
}

impl BufferHandler for Bureau {
    fn buffer_destroyed(&mut self, _: &WlBuffer) {}
}

impl ShmHandler for Bureau {
    fn shm_state(&self) -> &ShmState {
        &self.shm_state
    }
}

impl DmabufHandler for Bureau {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.dmabuf_state
    }

    fn dmabuf_imported(&mut self, _: &DmabufGlobal, tampon: Dmabuf, reponse: ImportNotifier) {
        if self.importe.as_mut().is_some_and(|f| f(&tampon)) {
            let _ = reponse.successful::<Self>();
        } else {
            reponse.failed();
        }
    }
}

impl SeatHandler for Bureau {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.seat_state
    }

    fn cursor_image(&mut self, _: &Seat<Self>, curseur: CursorImageStatus) {
        self.curseur = curseur;
        self.sale = true;
    }

    fn focus_changed(&mut self, seat: &Seat<Self>, surface: Option<&WlSurface>) {
        let client = surface.and_then(|s| self.display_handle.get_client(s.id()).ok());
        set_data_device_focus(&self.display_handle, seat, client);
        self.champ_change(surface);
    }
}

impl SelectionHandler for Bureau {
    type SelectionUserData = ();

    fn new_selection(&mut self, quoi: SelectionTarget, _: Option<SelectionSource>, _: Seat<Self>) {
        if quoi == SelectionTarget::Clipboard {
            self.copie = self.dessus().and_then(|i| self.fens[i].arc);
            self.sale = true;
        }
    }

    /// On colle une capture d'écran : c'est nous qui l'avons.
    fn send_selection(&mut self, _: SelectionTarget, _: String, fd: OwnedFd, _: Seat<Self>, _: &()) {
        let png = self.photo.copie.clone();
        std::thread::spawn(move || std::fs::File::from(fd).write_all(&png));
    }
}

impl DataDeviceHandler for Bureau {
    fn data_device_state(&self) -> &DataDeviceState {
        &self.data_device_state
    }
}

/// Le dessin de ce qu'on fait glisser d'une appli à l'autre.
pub struct Glissee {
    pub surface: WlSurface,
    /// Son coin, depuis la souris.
    pub coin: Point<i32, Logical>,
    pub doigt: Option<Point<f64, Logical>>,
}

impl ClientDndGrabHandler for Bureau {
    fn started(&mut self, _: Option<WlDataSource>, dessin: Option<WlSurface>, _: Seat<Self>) {
        self.glisse_au_stylet();
        self.glissee = dessin.map(|surface| Glissee { surface, coin: Point::default(), doigt: None });
    }

    fn dropped(&mut self, _: Option<WlSurface>, _: bool, _: Seat<Self>) {
        (self.glissee, self.sale) = (None, true);
    }
}
impl ServerDndGrabHandler for Bureau {}
impl OutputHandler for Bureau {}

impl FractionalScaleHandler for Bureau {
    fn new_fractional_scale(&mut self, surface: WlSurface) {
        with_states(&surface, |e| with_fractional_scale(e, |f| f.set_preferred_scale(self.agrandi)));
    }
}

impl XdgShellHandler for Bureau {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell_state
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        let mut f = Fen::new(Window::new_wayland_window(surface));
        (f.arc, f.arc_nom) = self.arc(&f).unzip();
        self.fens.push(f);
    }

    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        self.ferme(surface.wl_surface());
    }

    fn new_popup(&mut self, surface: PopupSurface, _: PositionerState) {
        self.place_menu(&surface);
        let _ = self.popups.track_popup(PopupKind::Xdg(surface));
    }

    fn reposition_request(&mut self, surface: PopupSurface, positioner: PositionerState, token: u32) {
        surface.with_pending_state(|s| {
            s.geometry = positioner.get_geometry();
            s.positioner = positioner;
        });
        self.place_menu(&surface);
        surface.send_repositioned(token);
    }

    /// Un menu s'ouvre. Il prend le clavier, si l'appli l'avait déjà ; sinon il se referme.
    fn grab(&mut self, surface: PopupSurface, seat: WlSeat, serial: Serial) {
        let genre = PopupKind::Xdg(surface.clone());
        let Some(seat) = Seat::<Bureau>::from_resource(&seat) else { return };
        let Some(fenetre) = find_popup_root_surface(&genre).ok().filter(|s| self.position(s).is_some()) else { return };
        let clavier = seat.get_keyboard().expect("clavier");
        if !clavier.current_focus().is_some_and(|f| f.id().same_client_as(&fenetre.id())) {
            return surface.send_popup_done();
        }
        let Ok(menu) = self.popups.grab_popup(fenetre.clone(), genre, &seat, serial) else { return };
        clavier.set_focus(self, menu.current_grab(), serial);
        clavier.set_grab(self, PopupKeyboardGrab::new(&menu), serial);
        self.menu = Some((fenetre, menu));
    }

    fn minimize_request(&mut self, surface: ToplevelSurface) {
        if let Some(i) = self.position(surface.wl_surface()) {
            self.reduit(i);
        }
    }

    fn maximize_request(&mut self, surface: ToplevelSurface) {
        self.change(&surface, true, false);
    }

    fn unmaximize_request(&mut self, surface: ToplevelSurface) {
        eprintln!("DIAG recu unset_maximized");
        self.change(&surface, false, false);
    }

    fn fullscreen_request(&mut self, surface: ToplevelSurface, _: Option<WlOutput>) {
        self.plein_ecran(&surface, true);
    }

    fn unfullscreen_request(&mut self, surface: ToplevelSurface) {
        eprintln!("DIAG recu unset_fullscreen");
        self.plein_ecran(&surface, false);
    }

    fn move_request(&mut self, surface: ToplevelSurface, seat: WlSeat, serial: Serial) {
        let (doigt, souris) = (prise_au_doigt(&seat, surface.wl_surface(), serial), prise(&seat, surface.wl_surface(), serial).or_else(|| self.prise_au_stylet(surface.wl_surface(), serial)));
        let Some(main) = doigt.as_ref().map(|d| d.1.location).or(souris.as_ref().map(|s| s.1.location)) else { return };
        let Some(i) = self.position(surface.wl_surface()).filter(|&i| !self.fens[i].plein) else { return };
        eprintln!("DIAG recu move");
        self.decroche(i, main);
        let window = self.fens[i].window.clone();
        let Some(initial_window_location) = self.space.element_location(&window) else { return };
        if let Some((ecran, start_data)) = doigt {
            let mut ou = main;
            let suit = move |bureau: &mut Bureau, d: Option<Point<f64, Logical>>| match d {
                Some(d) => {
                    ou = main + d;
                    bureau.space.map_element(window.clone(), (initial_window_location.to_f64() + d).to_i32_round(), true);
                    bureau.tire_au_bord(&window, ou);
                }
                None => bureau.lache_au_bord(&window, ou, initial_window_location),
            };
            ecran.set_grab(self, Glisse { start_data, suit: Box::new(suit) }, serial);
            return;
        }
        let Some((seat, start_data)) = souris else { return };
        let grab = MoveSurfaceGrab { start_data, window, initial_window_location };
        seat.get_pointer().unwrap().set_grab(self, grab, serial, Focus::Clear);
    }

    fn resize_request(&mut self, surface: ToplevelSurface, seat: WlSeat, serial: Serial, bords: xdg_toplevel::ResizeEdge) {
        let (doigt, souris) = (prise_au_doigt(&seat, surface.wl_surface(), serial), prise(&seat, surface.wl_surface(), serial).or_else(|| self.prise_au_stylet(surface.wl_surface(), serial)));
        if doigt.is_none() && souris.is_none() {
            return;
        }
        let Some(i) = self.position(surface.wl_surface()) else { return };
        let window = self.fens[i].window.clone();
        let Some(coin) = self.space.element_location(&window) else { return };
        let taille = window.geometry().size;
        surface.with_pending_state(|s| s.states.set(State::Resizing));
        surface.send_pending_configure();
        if let Some((ecran, start_data)) = doigt {
            ecran.set_grab(self, ResizeSurfaceGrab::au_doigt(start_data, window, bords.into(), Rectangle::new(coin, taille)), serial);
            return;
        }
        let Some((seat, start_data)) = souris else { return };
        let grab = ResizeSurfaceGrab::start(start_data, window, bords.into(), Rectangle::new(coin, taille));
        seat.get_pointer().unwrap().set_grab(self, grab, serial, Focus::Clear);
    }
}

/// L'appli a-t-elle le droit de prendre la souris ? Seulement si le clic en cours est chez elle.
fn prise(seat: &WlSeat, surface: &WlSurface, serial: Serial) -> Option<(Seat<Bureau>, GrabStartData<Bureau>)> {
    let seat = Seat::<Bureau>::from_resource(seat)?;
    let souris = seat.get_pointer()?;
    if !souris.has_grab(serial) {
        return None;
    }
    let debut = souris.grab_start_data()?;
    let chez_elle = debut.focus.as_ref()?.0.id().same_client_as(&surface.id());
    chez_elle.then_some((seat, debut))
}

/// Pareil pour un doigt.
fn prise_au_doigt(seat: &WlSeat, surface: &WlSurface, serial: Serial) -> Option<(touch::TouchHandle<Bureau>, touch::GrabStartData<Bureau>)> {
    let ecran = Seat::<Bureau>::from_resource(seat)?.get_touch()?;
    if !ecran.has_grab(serial) {
        return None;
    }
    let debut = ecran.grab_start_data()?;
    let chez_elle = debut.focus.as_ref()?.0.id().same_client_as(&surface.id());
    chez_elle.then_some((ecran, debut))
}

impl Bureau {
    /// Un menu ne sort jamais de l'écran.
    fn place_menu(&self, menu: &PopupSurface) {
        let genre = PopupKind::Xdg(menu.clone());
        let Some(i) = find_popup_root_surface(&genre).ok().and_then(|r| self.position(&r)) else { return };
        let Some(coin) = self.space.element_location(&self.fens[i].window) else { return };
        let mut zone = self.zone_de(i);
        zone.loc -= get_popup_toplevel_coords(&genre);
        zone.loc -= coin;
        menu.with_pending_state(|s| s.geometry = s.positioner.get_unconstrained_geometry(zone));
    }
}

delegate_compositor!(Bureau);
delegate_shm!(Bureau);
delegate_dmabuf!(Bureau);
delegate_fractional_scale!(Bureau);
delegate_viewporter!(Bureau);
delegate_seat!(Bureau);
delegate_data_device!(Bureau);
delegate_output!(Bureau);
delegate_xdg_shell!(Bureau);
