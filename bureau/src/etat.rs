//! Les fenêtres : où elles sont, ce qu'elles font, et leurs vols entre l'icône et l'écran.
use std::{collections::HashMap, ffi::OsString, process::Child, sync::Arc, time::Instant};

use smithay::{
    backend::{
        allocator::dmabuf::Dmabuf,
        renderer::{
            element::{surface::{render_elements_from_surface_tree, WaylandSurfaceRenderElement}, AsRenderElements, Kind},
            gles::GlesRenderer,
            utils::with_renderer_surface_state,
        },
        session::libseat::LibSeatSession,
    },
    desktop::{PopupGrab, PopupManager, PopupUngrabStrategy, Space, Window, WindowSurfaceType},
    input::{keyboard::XkbConfig, pointer::{CursorImageStatus, CursorImageSurfaceData}, Seat, SeatState},
    reexports::{
        calloop::{generic::Generic, EventLoop, Interest, LoopHandle, LoopSignal, Mode, PostAction, RegistrationToken},
        input::Device,
        wayland_protocols::xdg::shell::server::xdg_toplevel::State,
        wayland_server::{
            backend::{ClientData, ClientId, DisconnectReason},
            protocol::{wl_shm, wl_surface::WlSurface},
            Display, DisplayHandle, Resource,
        },
    },
    utils::{IsAlive, Logical, Point, Rectangle, Scale, Size, SERIAL_COUNTER},
    wayland::{
        compositor::{with_states, CompositorClientState, CompositorState},
        dmabuf::DmabufState,
        fractional_scale::FractionalScaleManagerState,
        idle_inhibit::IdleInhibitManagerState,
        output::OutputManagerState,
        pointer_gestures::PointerGesturesState,
        selection::data_device::DataDeviceState,
        shell::xdg::{ToplevelSurface, XdgShellState, XdgToplevelSurfaceData},
        shm::ShmState,
        socket::ListeningSocketSource,
        tablet_manager::TabletManagerState,
        viewporter::ViewporterState,
        xdg_foreign::XdgForeignState,
    },
};

use crate::{
    admin::Admin,
    affichage::Affichage,
    anim::{lisse, Regle, Ressort, ACCUEIL, FERME, OUVRE, UI},
    barre::Barre,
    bus::Systeme,
    champ::Champs,
    clavier::Clavier,
    dessin::{Dessin, Morceau, Pinceau, Tuile},
    dock::{c, Dock, APPLIS, CORBEILLE, FUITE},
    doigt::Doigt,
    bords::{Apercu, Bord},
    ecrans::Autre,
    frappe::Frappe,
    loupe,
    menus::Menus,
    partage::{est_le_portail, Partage},
    photo::Photo,
    protocole::Glissee,
    recents::Recents,
    reglages::Rapides,
    repos::Repos,
    signets::Petite,
    stylet::Stylet,
    taille::ResizeEdge,
    tiroir::Tiroir,
    tourne::Tourne,
    verrou::Verrou,
};

pub const BARRE: i32 = 34;
const RAYON: f64 = 22.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Etat {
    /// L'appli n'a encore rien dessiné.
    Attend,
    Posee,
    Cachee,
}

/// La bande, autour d'une fenêtre, qui sert à l'étirer.
const BANDE: f64 = 8.0;

/// Le cadre visible d'une fenêtre en mouvement. `t` : 0 = l'icône, 1 = la fenêtre.
pub struct Vol {
    x: Ressort,
    y: Ressort,
    l: Ressort,
    h: Ressort,
    /// 0 : dans son icône ; 1 : à sa place.
    pub t: Ressort,
}

impl Vol {
    pub fn new(r: Rectangle<f64, Logical>, t: f64) -> Self {
        Self { x: Ressort::new(r.loc.x), y: Ressort::new(r.loc.y), l: Ressort::new(r.size.w), h: Ressort::new(r.size.h), t: Ressort::new(t) }
    }

    pub fn va(&mut self, r: Rectangle<f64, Logical>, t: f64, regle: Regle) {
        self.x.va(r.loc.x, regle);
        self.y.va(r.loc.y, regle);
        self.l.va(r.size.w, regle);
        self.h.va(r.size.h, regle);
        self.t.va(t, regle);
    }

    pub fn avance(&mut self, dt: f64) -> bool {
        // Sans « || » : tous doivent avancer.
        self.x.avance(dt, 0.3) | self.y.avance(dt, 0.3) | self.l.avance(dt, 0.3) | self.h.avance(dt, 0.3) | self.t.avance(dt, 0.004)
    }

    /// Le même vol, vers un autre endroit.
    pub fn vise(&mut self, r: Rectangle<f64, Logical>) {
        (self.x.but, self.y.but, self.l.but, self.h.but) = (r.loc.x, r.loc.y, r.size.w, r.size.h);
    }

    pub fn cadre(&self) -> Rectangle<f64, Logical> {
        Rectangle::new((self.x.v, self.y.v).into(), (self.l.v.max(1.0), self.h.v.max(1.0)).into())
    }

    pub fn rentre(&self) -> bool {
        self.t.but == 0.0
    }
}

pub struct Fen {
    pub window: Window,
    pub etat: Etat,
    pub icone: Option<usize>,
    pub vol: Option<Vol>,
    /// Sa place avant d'être agrandie.
    pub avant: Option<Rectangle<i32, Logical>>,
    /// Sa place quand elle est réduite.
    pub avant_cachee: Option<Point<i32, Logical>>,
    /// Agrandie (sous la barre) ou en plein écran (par-dessus tout).
    pub agrandie: bool,
    pub plein: bool,
    /// Elle a pris une moitié de l'écran (bords.rs).
    pub cote: Option<Bord>,
    /// La taille de l'écran, qu'elle doit quitter, et combien de fois on peut encore le lui dire.
    pub trop: Option<(Size<i32, Logical>, u8)>,
    /// Le numéro de son processus, si c'est une appli .arc (pause.rs).
    pub arc: Option<i32>,
    pub arc_nom: Option<String>,
    /// Une appli Android (memoire.rs).
    pub android: bool,
    /// L'agrandissement pour lequel elle dessine.
    pub finesse: f64,
}

impl Fen {
    pub fn new(window: Window) -> Self {
        Self { window, etat: Etat::Attend, icone: None, vol: None, avant: None, avant_cachee: None, agrandie: false, plein: false, cote: None, trop: None, arc: None, arc_nom: None, android: false, finesse: 0.0 }
    }

    /// L'écran, ou sa moitié : ce n'est pas l'appli qui choisit sa taille.
    pub fn remplit(&self) -> bool {
        self.agrandie || self.plein || self.cote.is_some()
    }

    /// Elle ne dessine pas d'ombre autour d'elle : c'est une appli X11, le plus souvent.
    pub fn nue(&self) -> bool {
        !self.agrandie && !self.plein && self.window.bbox().size.w <= self.window.geometry().size.w + 4
    }

    /// Les places où elle reviendra changent avec l'écran.
    pub fn bouge(&mut self, place: impl Fn(Point<i32, Logical>, Size<i32, Logical>) -> Point<i32, Logical>) {
        let taille = self.window.geometry().size;
        if let Some(a) = &mut self.avant {
            a.loc = place(a.loc, a.size);
        }
        if let Some(c) = &mut self.avant_cachee {
            *c = place(*c, taille);
        }
    }
}

pub struct Bureau {
    pub depart: Instant,
    pub prise: OsString,
    pub display_handle: DisplayHandle,
    pub space: Space<Window>,
    pub loop_signal: LoopSignal,
    pub boucle: LoopHandle<'static, Bureau>,
    pub compositor_state: CompositorState,
    pub xdg_shell_state: XdgShellState,
    pub xdg_foreign_state: XdgForeignState,
    /// Celle qui a le clavier.
    pub main: Option<Window>,
    pub shm_state: ShmState,
    pub output_manager_state: OutputManagerState,
    pub seat_state: SeatState<Bureau>,
    pub data_device_state: DataDeviceState,
    pub popups: PopupManager,
    /// Le menu ouvert dans une appli, et sa fenêtre : il a le clavier.
    pub menu: Option<(WlSurface, PopupGrab<Bureau>)>,
    /// Un clic qui n'a servi qu'à le fermer.
    pub clic_avale: bool,
    pub seat: Seat<Self>,

    /// L'écran, en points. 1 point = `agrandi` pixels.
    pub ecran: Size<i32, Logical>,
    pub agrandi: f64,
    /// Les écrans branchés en plus (ecrans.rs), et ce qu'on a choisi pour eux (affichage.rs).
    pub autres: Vec<Autre>,
    pub affichage: Affichage,
    pub fens: Vec<Fen>,
    /// Les applis .arc cachées, et le « arc pause » qui s'occupe de chacune.
    pub pauses: HashMap<i32, Child>,
    pub voix: crate::voix::Voix,
    /// Celle qui tient le dernier « copier » : en pause, elle bloquerait le « coller » des autres.
    pub copie: Option<i32>,
    pub dock: Dock,
    pub tiroir: Tiroir,
    pub barre: Barre,
    pub menus: Menus,
    pub photo: Photo,
    /// Les petites icônes de la barre, et celle qu'on tient appuyée.
    pub signets: Vec<Petite>,
    pub signet_tenu: Option<u32>,
    pub partage: Partage,
    pub recents: Recents,
    /// Trois doigts glissent sur le pavé tactile : le chemin fait, vers le bas.
    pub trois_doigts: Option<f64>,
    /// L'écran des applis X11 (x11.rs), « :0 ».
    pub x11: Option<String>,
    pub jeton_x11: Option<RegistrationToken>,
    /// La touche Super est enfoncée, et rien d'autre depuis : la relâcher ouvre toutes les applis.
    pub super_seul: bool,
    /// Le fond d'écran : son fichier, et son dessin.
    pub image: String,
    pub fond: Option<Dessin>,
    pub heure: Option<Dessin>,
    pub rapides: Rapides,
    pub repos: Repos,
    /// Quelque chose a changé à l'écran. Sinon, on ne redessine rien.
    pub sale: bool,

    // Seul à l'écran (seul.rs). Dans une fenêtre, le bureau d'en dessous s'en charge.
    pub session: Option<LibSeatSession>,
    /// Notre flèche. Sans elle, c'est l'autre bureau qui dessine la souris.
    pub fleche: Option<Dessin>,
    /// Sa taille : 1, ou plus grande (loupe.rs).
    pub fleche_fois: f64,
    pub loupe: Ressort,
    /// La flèche à deux bouts, tournée tous les huitièmes de tour, et celle qu'on voit au bord d'une fenêtre.
    pub etireurs: Vec<Dessin>,
    pub etire: Option<usize>,
    /// Ce que la souris montrait quand on l'a dit à l'appli (entree.rs).
    pub visee: Option<(WlSurface, Point<f64, Logical>)>,
    /// Le doigt posé sur le bureau lui-même, et si le dernier geste vient d'un doigt : la flèche se cache.
    pub doigt: Option<Doigt>,
    pub au_doigt: bool,
    pub stylet: Option<Stylet>,
    pub curseur: CursorImageStatus,
    pub glissee: Option<Glissee>,
    pub dmabuf_state: DmabufState,
    pub verrou: Option<Verrou>,
    pub numero_verrou: u32,
    dispo: String,
    /// Celle qui sert vraiment : « fr », « us »…
    pub langue: String,
    /// Le clavier à l'écran, les champs de texte des applis, et le sens de l'écran.
    pub clavier: Clavier,
    pub frappe: Frappe,
    pub apercu: Apercu,
    /// Celles que Super+D a écartées.
    pub ecartees: Vec<Window>,
    /// Les souris, les pavés tactiles, et tout ce qui est branché.
    pub appareils: Vec<Device>,
    pub champs: Champs,
    pub tourne: Tourne,
    /// Ce que dit logind : la veille, le verrouillage. Seulement seul à l'écran.
    pub systeme: Option<Systeme>,
    /// La fenêtre du mot de passe administrateur (admin.rs).
    pub admin: Admin,
    pub importe: Option<Box<dyn FnMut(&Dmabuf) -> bool>>,
}

/// La disposition choisie à l'installation : XKBLAYOUT="fr" et XKBVARIANT="oss".
fn clavier_installe() -> (String, String) {
    let t = std::fs::read_to_string("/etc/default/keyboard").unwrap_or_default();
    let lit = |k: &str| t.lines().find_map(|l| l.trim().strip_prefix(k)).unwrap_or_default().trim_matches('"').to_string();
    let dispo = lit("XKBLAYOUT=");
    (if dispo.is_empty() { "fr".into() } else { dispo }, lit("XKBVARIANT="))
}

impl Bureau {
    pub fn new(boucle: &mut EventLoop<'static, Self>, display: Display<Self>) -> Self {
        let dh = display.handle();
        let mut seat_state = SeatState::new();
        let mut seat: Seat<Self> = seat_state.new_wl_seat(&dh, "bureau");
        let (dispo, variante) = clavier_installe();
        let choix = XkbConfig { layout: &dispo, variant: &variante, ..Default::default() };
        if seat.add_keyboard(choix, 500, 33).is_err() {
            seat.add_keyboard(XkbConfig { layout: "fr", ..Default::default() }, 500, 33).expect("clavier");
        }
        seat.add_pointer();
        // Les applis qui savent le faire dessinent pile à la bonne taille, même à 125 %.
        FractionalScaleManagerState::new::<Self>(&dh);
        ViewporterState::new::<Self>(&dh);
        IdleInhibitManagerState::new::<Self>(&dh);
        TabletManagerState::new::<Self>(&dh);
        PointerGesturesState::new::<Self>(&dh);
        let champs = Champs::new(&dh);
        let partage = Partage::new(&dh);
        Self {
            depart: Instant::now(),
            prise: Self::ecoute(display, boucle),
            space: Space::default(),
            loop_signal: boucle.get_signal(),
            boucle: boucle.handle(),
            compositor_state: CompositorState::new::<Self>(&dh),
            xdg_shell_state: XdgShellState::new::<Self>(&dh),
            xdg_foreign_state: XdgForeignState::new::<Self>(&dh),
            main: None,
            shm_state: ShmState::new::<Self>(&dh, vec![wl_shm::Format::Xbgr8888]),
            output_manager_state: OutputManagerState::new_with_xdg_output::<Self>(&dh),
            data_device_state: DataDeviceState::new::<Self>(&dh),
            popups: PopupManager::default(),
            menu: None,
            clic_avale: false,
            seat_state,
            seat,
            display_handle: dh,
            ecran: (1280, 720).into(),
            agrandi: 1.0,
            autres: Vec::new(),
            affichage: Affichage::default(),
            fens: Vec::new(),
            pauses: HashMap::new(),
            voix: Default::default(),
            copie: None,
            dock: Dock::new(),
            tiroir: Tiroir::new(),
            barre: Barre::new(),
            menus: Menus::new(),
            photo: Photo::new(&boucle.handle()),
            signets: Vec::new(),
            signet_tenu: None,
            partage,
            recents: Recents::new(),
            trois_doigts: None,
            x11: None,
            jeton_x11: None,
            super_seul: false,
            image: crate::applis::fond_choisi(),
            fond: None,
            heure: None,
            rapides: Rapides::new(&boucle.handle()),
            repos: Repos::new(),
            sale: true,
            session: None,
            fleche: None,
            fleche_fois: 1.0,
            loupe: loupe::eteinte(),
            etireurs: Vec::new(),
            etire: None,
            visee: None,
            doigt: None,
            au_doigt: false,
            stylet: None,
            curseur: CursorImageStatus::default_named(),
            glissee: None,
            dmabuf_state: DmabufState::new(),
            verrou: None,
            numero_verrou: 0,
            dispo: String::new(),
            langue: dispo,
            clavier: Clavier::new(),
            frappe: Frappe::new(),
            apercu: Apercu::default(),
            ecartees: Vec::new(),
            appareils: Vec::new(),
            champs,
            tourne: Tourne::new(),
            systeme: None,
            admin: Admin::new(),
            importe: None,
        }
    }

    fn ecoute(display: Display<Self>, boucle: &mut EventLoop<'static, Self>) -> OsString {
        let prise = ListeningSocketSource::new_auto().expect("aucune prise Wayland libre");
        let nom = prise.socket_name().to_os_string();
        let poignee = boucle.handle();
        poignee
            .insert_source(prise, |client, _, bureau| {
                let voit = est_le_portail(&client);
                if let Err(e) = bureau.display_handle.insert_client(client, Arc::new(ClientState { voit, ..Default::default() })) {
                    eprintln!("appli refusée : {e}");
                }
            })
            .expect("prise Wayland");
        poignee
            .insert_source(Generic::new(display, Interest::READ, Mode::Level), |_, display, bureau| {
                // Le « Display » n'est jamais détruit avant la boucle.
                unsafe { display.get_mut().dispatch_clients(bureau)? };
                Ok(PostAction::Continue)
            })
            .expect("boucle Wayland");
        nom
    }

    /// La disposition choisie dans Paramètres, « fr+oss ». Rien : celle de l'installation.
    pub fn clavier(&mut self, choix: &str) {
        if choix == self.dispo {
            return;
        }
        self.dispo = choix.to_string();
        let (l, v) = if choix.is_empty() { clavier_installe() } else { choix.split_once('+').map_or((choix.into(), String::new()), |(l, v)| (l.into(), v.into())) };
        self.clavier.oublie();
        let clavier = self.seat.get_keyboard().expect("clavier");
        if let Err(e) = clavier.set_xkb_config(self, XkbConfig { layout: &l, variant: &v, ..Default::default() }) {
            eprintln!("clavier {choix} : {e}");
        }
        self.langue = l;
    }

    // --- Retrouver une fenêtre ---

    pub fn position(&self, s: &WlSurface) -> Option<usize> {
        self.fens.iter().position(|f| f.window.toplevel().is_some_and(|t| t.wl_surface() == s))
    }

    pub fn de(&self, w: &Window) -> Option<usize> {
        self.fens.iter().position(|f| &f.window == w)
    }

    /// Celle qui a le clavier, ou celle du dessus, parmi celles qu'on voit.
    pub fn dessus(&self) -> Option<usize> {
        let main = self.main.as_ref().and_then(|w| self.de(w));
        self.visibles().find(|&i| Some(i) == main).or_else(|| self.visibles().next())
    }

    /// Une boîte de dialogue reste devant la fenêtre qui l'a ouverte.
    pub fn range_filles(&mut self) {
        for w in self.space.elements().cloned().collect::<Vec<_>>() {
            let Some(mere) = w.toplevel().and_then(|t| t.parent()).and_then(|s| self.position(&s)).map(|i| self.fens[i].window.clone()) else { continue };
            let place = |f: &Window| self.space.elements().position(|x| x == f);
            if place(&mere) > place(&w) {
                self.space.raise_element(&w, false);
            }
        }
    }

    /// Celles qu'on voit, de haut en bas.
    pub fn visibles(&self) -> impl Iterator<Item = usize> + '_ {
        self.space.elements().rev().filter_map(|w| self.de(w)).filter(|&i| !self.fens[i].vol.as_ref().is_some_and(Vol::rentre))
    }

    /// Le clavier à l'écran fait monter les fenêtres : où est ce point pour elles.
    pub fn chez_fenetres(&self, p: Point<f64, Logical>) -> Point<f64, Logical> {
        (p.x, p.y + self.clavier.leve.v).into()
    }

    pub fn sous(&self, p: Point<f64, Logical>) -> Option<(WlSurface, Point<f64, Logical>)> {
        let monte = Point::from((0.0, self.clavier.leve.v));
        let (w, coin) = self.space.element_under(p + monte)?;
        w.surface_under(p + monte - coin.to_f64(), WindowSurfaceType::ALL).map(|(s, q)| (s, (q + coin).to_f64() - monte))
    }

    /// Une appli sans ombre (X11, le plus souvent) n'a rien pour attraper ses bords : une bande autour d'elle est à nous.
    pub fn bord(&self, p: Point<f64, Logical>) -> Option<(usize, ResizeEdge)> {
        let p = self.chez_fenetres(p);
        let dessous = self.space.element_under(p).map(|(w, _)| w);
        for w in self.space.elements().rev().take_while(|w| Some(*w) != dessous) {
            let i = self.de(w)?;
            let (f, g) = (&self.fens[i], w.geometry());
            if f.vol.is_some() || !f.nue() {
                continue;
            }
            let bords = bords(p - self.space.element_location(w)?.to_f64(), g.size.to_f64());
            if !bords.is_empty() {
                return Some((i, bords));
            }
        }
        None
    }

    // --- Ouvrir, réduire, agrandir ---

    pub fn donne_la_main(&mut self, i: Option<usize>) {
        if self.menu.as_ref().is_some_and(|(s, _)| i.is_none() || self.position(s) != i) {
            self.lache_menu();
        }
        let window = i.map(|i| self.fens[i].window.clone());
        if let Some(w) = &window {
            self.space.raise_element(w, true);
        }
        self.main = window.clone();
        for f in &self.fens {
            f.window.set_activated(Some(&f.window) == window.as_ref());
            if let Some(t) = f.window.toplevel().filter(|t| t.is_initial_configure_sent()) {
                t.send_pending_configure();
            }
        }
        let surface = window.and_then(|w| w.toplevel().map(|t| t.wl_surface().clone()));
        let clavier = self.seat.get_keyboard().expect("clavier");
        clavier.set_focus(self, surface, SERIAL_COUNTER.next_serial());
        self.sale = true;
    }

    /// Le menu ouvert dans une appli se ferme.
    pub fn lache_menu(&mut self) {
        if let Some((_, mut menu)) = self.menu.take() {
            menu.ungrab(PopupUngrabStrategy::All);
            self.seat.get_keyboard().expect("clavier").unset_grab(self);
        }
    }

    /// Un clic ou un doigt hors de l'appli qui a un menu ouvert : il ferme le menu, et ne fait rien d'autre.
    pub fn hors_du_menu(&mut self, pos: Point<f64, Logical>) -> bool {
        let Some((fenetre, _)) = &self.menu else { return false };
        if !self.a_nous(pos) && self.sous(pos).is_some_and(|(s, _)| s.id().same_client_as(&fenetre.id())) {
            return false;
        }
        self.lache_menu();
        let dessus = self.dessus();
        self.donne_la_main(dessus);
        true
    }

    /// L'appli a fermé son menu : le clavier revient à la fenêtre du dessus.
    pub fn suit_menu(&mut self) {
        self.popups.cleanup();
        if self.menu.as_ref().is_some_and(|(_, m)| m.has_ended()) {
            self.lache_menu();
            if !self.verrouille() && !self.tiroir.ouvert() {
                let dessus = self.dessus();
                self.donne_la_main(dessus);
            }
        }
    }

    /// Le cadre où la fenêtre doit finir.
    pub fn but(&self, i: usize) -> Rectangle<f64, Logical> {
        let f = &self.fens[i];
        let taille = f.window.geometry().size;
        let coin = self.space.element_location(&f.window).unwrap_or_else(|| {
            let z = self.zone_ici();
            // Elle laisse sa place au dock.
            let (l, dock) = (self.libre(z), if z == self.premier() { 100 } else { 0 });
            (l.loc.x + (l.size.w - taille.w) / 2, l.loc.y + ((l.size.h - dock - taille.h) / 2).max(0)).into()
        });
        Rectangle::new(coin, taille).to_f64()
    }

    /// Le point d'où part une fenêtre, et où elle revient.
    pub fn nid(&self, i: usize) -> Rectangle<f64, Logical> {
        match self.fens[i].icone {
            Some(k) => self.dock.place(k),
            None => {
                let ic = self.dock.ic();
                Rectangle::new(((self.ecran.w as f64 - ic) / 2.0, self.ecran.h as f64 - 90.0).into(), (ic, ic).into())
            }
        }
    }

    /// Appelé à chaque nouvelle image d'une appli.
    pub fn nouvelle_image(&mut self, s: &WlSurface) {
        self.sale = true;
        let Some(i) = self.position(s) else { return };
        let f = &self.fens[i];
        let dessinee = with_renderer_surface_state(s, |e| e.buffer().is_some()).unwrap_or(false);
        if f.etat != Etat::Attend || !dessinee || f.window.geometry().size.w <= 0 {
            return;
        }
        let id = with_states(s, |e| e.data_map.get::<XdgToplevelSurfaceData>().and_then(|d| d.lock().unwrap().app_id.clone())).unwrap_or_default();
        // Une boîte de dialogue suit la fenêtre qui l'a ouverte.
        let mere = f.window.toplevel().and_then(|t| t.parent()).and_then(|p| self.position(&p));
        let icone = match mere {
            Some(j) => self.fens[j].icone,
            None if id.starts_with("xdg-desktop-portal") => None,
            None => Some(self.dock.pour(&id)),
        };
        (self.fens[i].icone, self.fens[i].etat) = (icone, Etat::Posee);
        // Le point compte : « Waydroid » tout court est une fenêtre d'essai, qu'Android ouvre et referme en démarrant.
        self.fens[i].android = id.to_lowercase().starts_with("waydroid.");
        self.range_dock();
        self.recents_ferme(None);
        let but = self.etendue(i, self.zone_de(i)).map_or_else(|| self.but(i), |b| b.to_f64());
        self.pose(i, but.to_i32_round());
        self.fens[i].vol = Some(Vol::new(self.nid(i), 0.0));
        self.fens[i].vol.as_mut().unwrap().va(but, 1.0, OUVRE);
        // Sa boîte de dialogue a pu arriver avant elle : c'est là qu'on écrit.
        let fille = self.fens.iter().position(|f| f.etat == Etat::Posee && f.window.toplevel().and_then(|t| t.parent()).as_ref() == Some(s));
        if let Some(j) = fille {
            self.fens[j].icone = icone;
        }
        self.donne_la_main(fille.or(Some(i)));
    }

    pub fn reduit(&mut self, i: usize) {
        if self.fens[i].etat != Etat::Posee {
            return;
        }
        let nid = self.nid(i);
        let but = self.but(i);
        self.fens[i].vol.get_or_insert_with(|| Vol::new(but, 1.0)).va(nid, 0.0, FERME);
        let suivante = self.dessus();
        self.donne_la_main(suivante);
    }

    pub fn ressort(&mut self, i: usize) {
        let nid = self.nid(i);
        let window = self.fens[i].window.clone();
        // Encore en route vers l'icône : elle n'a pas quitté sa place.
        let coin = self.fens[i].avant_cachee.take().or_else(|| self.space.element_location(&window)).unwrap_or_default();
        self.fens[i].etat = Etat::Posee;
        self.space.map_element(window, coin, true);
        let but = self.but(i);
        self.fens[i].vol.get_or_insert_with(|| Vol::new(nid, 0.0)).va(but, 1.0, OUVRE);
        self.donne_la_main(Some(i));
    }

    /// Agrandie, plein écran, ou de retour à sa taille.
    pub fn change(&mut self, t: &ToplevelSurface, agrandie: bool, plein: bool) {
        if let Some(i) = self.position(t.wl_surface()) {
            self.etend(i, self.zone_de(i), agrandie, plein, None);
        }
    }

    /// Après le plein écran, elle redevient ce qu'elle était : agrandie, sur une moitié, ou à sa taille.
    pub fn plein_ecran(&mut self, t: &ToplevelSurface, plein: bool) {
        let Some(i) = self.position(t.wl_surface()) else { return };
        let (deja, agrandie, cote) = (self.fens[i].plein, self.fens[i].agrandie, self.fens[i].cote);
        if deja != plein {
            self.etend(i, self.zone_de(i), agrandie, plein, cote);
        } else if t.is_initial_configure_sent() {
            // GTK le demande chaque fois qu'on tire une fenêtre par sa barre. Une réponse, rien de plus : sinon, elle perd sa taille en route.
            t.send_configure();
        }
    }

    /// Une appli GTK qu'on décroche garde parfois la taille de l'écran, alors qu'elle a bien reçu l'autre. On la lui redemande.
    pub fn insiste(&mut self, i: usize) {
        let f = &mut self.fens[i];
        let (Some((grande, reste)), Some(t)) = (f.trop, f.window.toplevel().cloned()) else { return };
        if reste == 0 || f.window.geometry().size != grande {
            f.trop = None;
        } else if with_states(t.wl_surface(), |e| {
            e.data_map.get::<XdgToplevelSurfaceData>().is_some_and(|d| {
                let d = d.lock().unwrap();
                d.pending_configures().is_empty() && d.current.size.is_some_and(|s| s != grande)
            })
        }) {
            f.trop = Some((grande, reste - 1));
            t.send_configure();
        }
    }

    /// Elle remplit l'écran `z`, ou sa moitié, ou reprend sa place d'avant.
    pub fn etend(&mut self, i: usize, z: Rectangle<i32, Logical>, agrandie: bool, plein: bool, cote: Option<Bord>) {
        let Some(t) = self.fens[i].window.toplevel().cloned() else { return };
        let (normale, depart) = (!self.fens[i].remplit(), self.but(i));
        let f = &mut self.fens[i];
        (f.agrandie, f.plein, f.cote) = (agrandie, plein, cote);
        if normale && f.remplit() && f.etat == Etat::Posee {
            f.avant = Some(depart.to_i32_round());
        }
        if !normale || f.remplit() {
            f.trop = (!f.remplit()).then(|| (f.window.geometry().size, 3));
        }
        let but = self.etendue(i, z).or_else(|| self.fens[i].avant.take());
        t.with_pending_state(|s| {
            for (etat, oui) in [(State::Maximized, agrandie), (State::Fullscreen, plein)] {
                if oui {
                    s.states.set(etat);
                } else {
                    s.states.unset(etat);
                }
            }
            // GTK demande encore à ne plus être agrandi pendant qu'on le décroche. Lui répondre sans taille lui ferait garder celle de l'écran.
            if but.is_some() || !normale {
                s.size = but.map(|b| b.size);
            }
        });
        if t.is_initial_configure_sent() {
            t.send_configure();
        }
        if let Some(b) = but.filter(|_| self.fens[i].etat == Etat::Posee) {
            let window = self.fens[i].window.clone();
            self.space.map_element(window, b.loc, true);
            self.fens[i].vol.get_or_insert_with(|| Vol::new(depart, 1.0)).va(b.to_f64(), 1.0, UI);
        }
        self.sale = true;
    }

    /// On tire une fenêtre par sa barre. Agrandie, elle reprend sa taille ; dans tous les cas, elle vient sous la souris ou le doigt.
    pub fn decroche(&mut self, i: usize, main: Point<f64, Logical>) {
        let (window, t) = (self.fens[i].window.clone(), self.fens[i].window.toplevel().unwrap().clone());
        if self.fens[i].remplit() {
            self.change(&t, false, false);
        }
        let Some(coin) = self.space.element_location(&window) else { return };
        // La taille demandée : l'appli n'a pas encore eu le temps de la prendre.
        let taille = t.with_pending_state(|s| s.size).unwrap_or_else(|| window.geometry().size);
        if !Rectangle::new(coin, taille).to_f64().contains(main) {
            let libre = self.libre(self.zone_en(main)).to_f64();
            let part = (main.x - libre.loc.x) / libre.size.w;
            let coin = Point::from((main.x - part * taille.w as f64, (main.y - 24.0).max(libre.loc.y)));
            self.space.map_element(window, coin.to_i32_round(), true);
        }
    }

    pub fn ferme(&mut self, s: &WlSurface) {
        let Some(i) = self.position(s) else { return };
        let f = self.fens.remove(i);
        self.space.unmap_elem(&f.window);
        self.recents_perd(&f.window);
        if f.android {
            self.android_ferme();
        }
        let suivante = self.dessus();
        self.donne_la_main(suivante);
    }

    /// Les applis épinglées, ouvertes ou en train de s'ouvrir.
    fn range_dock(&mut self) {
        let ouvertes: Vec<usize> = self.fens.iter().filter(|f| f.etat != Etat::Attend).filter_map(|f| f.icone).collect();
        self.dock.range(&ouvertes);
    }

    /// Son icône bat dans le dock en attendant sa fenêtre.
    pub fn ouvre_appli(&mut self, k: usize) {
        self.dock.attend(k);
        self.lance(&self.dock.applis[k].fiche.commande);
        self.sale = true;
    }

    /// Un clic sur une icône du dock : ouvrir, montrer ou réduire.
    pub fn clic_dock(&mut self, k: usize) {
        self.dock.applis[k].appui.v = 0.86;
        self.dock.applis[k].appui.va(1.0, OUVRE);
        self.dock.tais();
        self.sale = true;
        match k {
            APPLIS => return self.tiroir_ouvre(true),
            CORBEILLE => return self.lance("nautilus trash:///"),
            _ => {}
        }
        let dessus = self.dessus();
        let siennes = self.siennes(k);
        // En route vers l'icône : elle fait demi-tour.
        let rentrent: Vec<usize> = siennes.iter().copied().filter(|&i| self.fens[i].etat == Etat::Cachee || self.fens[i].vol.as_ref().is_some_and(Vol::rentre)).collect();
        if siennes.is_empty() {
            self.ouvre_appli(k);
        } else if let Some(&i) = rentrent.last() {
            self.ressort(i);
        } else if dessus.is_some_and(|d| siennes.contains(&d)) {
            siennes.into_iter().for_each(|i| self.reduit(i));
        } else {
            self.donne_la_main(siennes.last().copied());
        }
    }

    /// Les fenêtres d'une appli, de la plus ancienne à la plus récente.
    pub fn siennes(&self, k: usize) -> Vec<usize> {
        (0..self.fens.len()).filter(|&i| self.fens[i].icone == Some(k) && self.fens[i].etat != Etat::Attend).collect()
    }

    /// Le titre d'une fenêtre ; à défaut, le nom de son appli.
    pub fn titre(&self, i: usize) -> String {
        let f = &self.fens[i];
        let titre = f.window.toplevel().and_then(|t| with_states(t.wl_surface(), |e| e.data_map.get::<XdgToplevelSurfaceData>().and_then(|d| d.lock().unwrap().title.clone())));
        titre.filter(|t| !t.trim().is_empty()).unwrap_or_else(|| f.icone.map_or("Fenêtre".into(), |k| self.dock.applis[k].fiche.nom.clone()))
    }

    /// Le bouton rouge, demandé d'ailleurs que de la fenêtre.
    pub fn demande_fermer(&mut self, i: usize) {
        self.reveille_arc(i);
        if let Some(t) = self.fens[i].window.toplevel() {
            t.send_close();
        }
    }

    /// Ouvre une page d'une de nos applis. Déjà ouverte, sa fenêtre passe devant.
    pub fn ouvre_page(&mut self, id: &str, commande: &str) {
        self.lance(commande);
        let derniere = self.dock.trouve(id).and_then(|k| self.siennes(k).pop());
        if let Some(i) = derniere {
            self.montre(i);
        }
    }

    pub fn parametres(&mut self, page: &str) {
        self.ouvre_page("org.teraoctet.Parametres", &format!("teraoctet-parametres {page}"));
    }

    /// La dernière fenêtre de cette appli passe devant. Dit s'il y en a une.
    pub fn montre_appli(&mut self, id: &str) -> bool {
        self.fenetre(id).map(|i| self.montre(i)).is_some()
    }

    fn fenetre(&self, id: &str) -> Option<usize> {
        self.fens.iter().rposition(|f| {
            let nom = f.window.toplevel().and_then(|t| with_states(t.wl_surface(), |e| e.data_map.get::<XdgToplevelSurfaceData>().and_then(|d| d.lock().unwrap().app_id.clone())));
            f.etat != Etat::Attend && nom.as_deref() == Some(id)
        })
    }

    /// Une appli en pause ne peut pas répondre à un bouton : elle se réveille, puis se rendormira.
    pub fn reveille(&mut self, id: &str) {
        if let Some(i) = self.fenetre(id) {
            self.reveille_arc(i);
        }
    }

    fn reveille_arc(&mut self, i: usize) {
        if let Some(mut arc) = self.fens[i].arc.and_then(|p| self.pauses.remove(&p)) {
            drop(arc.stdin.take());
            std::thread::spawn(move || arc.wait());
        }
    }

    pub fn montre(&mut self, i: usize) {
        if self.fens[i].etat == Etat::Cachee || self.fens[i].vol.as_ref().is_some_and(Vol::rentre) {
            self.ressort(i);
        } else {
            self.donne_la_main(Some(i));
        }
    }

    pub fn lance(&self, commande: &str) {
        self.lance_avec(commande, "");
    }

    /// « $1 » dans la commande : ce mot-là, tel quel, sans que rien n'y soit une commande.
    pub fn lance_avec(&self, commande: &str, quoi: &str) {
        // « & » : c'est le système qui devient responsable de l'appli, pas nous.
        let r = std::process::Command::new("sh").arg("-c").arg(format!("{commande} &")).args(["sh", quoi]).env("WAYLAND_DISPLAY", &self.prise).env("DISPLAY", self.x11.as_deref().unwrap_or_default()).status();
        if let Err(e) = r {
            eprintln!("{commande} : {e}");
        }
    }

    /// Elle est rentrée dans son icône.
    pub fn cache(&mut self, i: usize) {
        let window = self.fens[i].window.clone();
        self.fens[i].avant_cachee = self.space.element_location(&window);
        self.fens[i].etat = Etat::Cachee;
        self.space.unmap_elem(&window);
    }

    // --- À chaque image ---

    /// Fait avancer tout ce qui bouge ; dit s'il faut une image de plus.
    pub fn avance(&mut self, dt: f64) -> bool {
        let mut bouge = false;
        self.range_dock();
        bouge |= self.tourne.avance(dt) | self.clavier_avance(dt) | self.loupe.avance(dt, 0.002) | self.apercu.avance(dt);
        for i in 0..self.fens.len() {
            // La fenêtre peut changer de taille ou de place pendant qu'elle vole : elle suit.
            if self.fens[i].vol.as_ref().is_some_and(|v| !v.rentre()) && !self.fens[i].remplit() {
                let but = self.but(i);
                self.fens[i].vol.as_mut().unwrap().vise(but);
            }
            let Some(v) = &mut self.fens[i].vol else { continue };
            if v.avance(dt) {
                bouge = true;
                continue;
            }
            if v.rentre() {
                self.cache(i);
                // L'icone du dock prend la suite de celle qui volait, au meme endroit : aucun fondu.
                if let (Some(k), Some(v)) = (self.fens[i].icone, &self.fens[i].vol) {
                    self.dock.repose(k, v.y.v);
                }
            }
            self.fens[i].vol = None;
        }
        let dessus = self.dessus();
        let plein = self.dessus_du_premier().is_some_and(|i| self.couvre(i));
        let accueille = self.fens.iter().any(|f| f.vol.as_ref().is_some_and(Vol::rentre));
        self.dock.reste = if accueille { 0.45 } else { self.dock.reste - dt };
        bouge |= plein && self.dock.reste > 0.0;
        let cache = plein && self.dock.reste <= 0.0 && !self.dock.rappele && !self.tiroir.ouvert() && !self.recents.ouvert();
        let but = if cache || !self.dock.pret { FUITE } else { 0.0 };
        if self.dock.y.but != but {
            self.dock.y.va(but, if accueille { ACCUEIL } else { UI });
        }
        bouge |= self.dock.y.avance(dt, 0.3);
        let active = self.dock.lancee().or_else(|| dessus.filter(|&i| self.fens[i].etat == Etat::Posee).and_then(|i| self.fens[i].icone));
        let (fens, recents) = (&self.fens, &self.recents);
        let siennes = move |k: usize| fens.iter().filter(move |f| f.icone == Some(k) && f.etat != Etat::Attend);
        let en_vol = |k: usize| siennes(k).any(|f| f.vol.as_ref().is_some_and(|v| v.t.v < 0.98 && (v.rentre() || v.t.v < 0.6))) || recents.sort_de(k);
        bouge |= self.dock.avance(dt, active, |k| siennes(k).next().is_some(), en_vol);
        self.pauses();
        let agrandie = !self.recents.ouvert() && self.dessus_du_premier().is_some_and(|i| self.fens[i].agrandie && !self.fens[i].plein && self.couvre(i));
        bouge |= self.barre_avance(dt, active, agrandie) | self.menus_avance(dt) | self.photo_avance(dt) | self.recents_avance(dt);
        self.voix_avance();
        bouge | self.tiroir_avance(dt) | self.rapides.avance(dt) | self.verrou_avance(dt) | self.repos_avance(dt) | self.admin_avance(dt)
    }

    /// Tout ce qu'il y a à l'écran, de haut en bas.
    pub fn morceaux(&self, r: &mut GlesRenderer, p: &Pinceau) -> Vec<Morceau> {
        let mut m = Vec::new();
        self.noir_morceau(p, self.ecran.to_f64(), &mut m);
        self.souris(r, p, Point::default(), &mut m);
        self.glissee_morceaux(r, p, Point::default(), &mut m);
        self.tourne_morceau(p, &mut m);
        if self.photo_morceaux(p, &mut m) {
            return m;
        }
        self.menu_morceaux(p, &mut m);
        self.clavier_morceaux(p, &mut m);
        if self.verrou_morceaux(p, &mut m) {
            return m;
        }
        self.admin_morceaux(p, &mut m);
        self.menus_morceaux(p, &mut m);
        self.rapides_morceaux(p, &mut m);
        self.barre_morceaux(p, &mut m);
        // Les fenêtres en vol passent devant le dock : elles entrent dans leur icône.
        let fens: Vec<&Fen> = self.space.elements().rev().filter_map(|w| self.de(w)).map(|i| &self.fens[i]).filter(|f| !self.recents.a(&f.window)).collect();
        for f in &fens {
            if let Some(v) = f.vol.as_ref().filter(|v| v.t.but == 0.0 || v.t.v < 0.999) {
                self.vol(r, p, f, v, Point::default(), &mut m);
            }
        }
        self.dock.morceaux(p, c(self.rapides.couleurs().blanc), &mut m);
        self.tiroir_morceaux(p, &mut m);
        self.recents_morceaux(r, p, Point::default(), &mut m);
        let monte = Point::from((0.0, self.clavier.leve.v));
        for (n, f) in fens.into_iter().enumerate() {
            // Juste sous la fenêtre qu'on tire.
            if n == 1 {
                self.apercu_morceau(p, Point::default(), &mut m);
            }
            match &f.vol {
                Some(v) if v.t.but == 0.0 || v.t.v < 0.999 => {}
                Some(v) => {
                    let c = v.cadre();
                    self.posee(r, p, f, Rectangle::new(c.loc - monte, c.size), &mut m);
                }
                None => {
                    let Some(coin) = self.space.element_location(&f.window) else { continue };
                    self.posee(r, p, f, Rectangle::new(coin.to_f64() - monte, f.window.geometry().size.to_f64()), &mut m);
                }
            }
        }
        if self.space.elements().count() < 2 {
            self.apercu_morceau(p, Point::default(), &mut m);
        }
        self.recents_voile(p, &mut m);
        if let Some(f) = &self.fond {
            m.push(p.image(f, (0.0, 0.0).into(), self.ecran.to_f64(), 1.0));
        }
        m
    }

    pub fn en_plein_ecran(&self) -> bool {
        self.dessus_du_premier().is_some_and(|i| self.fens[i].plein && self.fens[i].vol.is_none())
    }

    /// La souris : le dessin que l'appli demande, ou notre flèche. `ecran` : le coin de l'écran qu'on dessine.
    pub fn souris(&self, r: &mut GlesRenderer, pinceau: &Pinceau, ecran: Point<f64, Logical>, m: &mut Vec<Morceau>) {
        let Some(fleche) = self.fleche.as_ref().filter(|_| !self.au_doigt) else { return };
        let p = self.seat.get_pointer().expect("souris").current_location() - ecran;
        match &self.curseur {
            CursorImageStatus::Hidden => {}
            CursorImageStatus::Surface(s) if s.alive() => {
                let pointe = with_states(s, |e| e.data_map.get::<CursorImageSurfaceData>().map(|d| d.lock().unwrap().hotspot)).unwrap_or_default();
                let dessin = render_elements_from_surface_tree::<_, WaylandSurfaceRenderElement<GlesRenderer>>(r, s, (0, 0), 1.0, 1.0, Kind::Cursor);
                m.extend(dessin.into_iter().map(|e| pinceau.pose(e, p - pointe.to_f64(), Scale::from(1.0))));
            }
            _ if self.etire.is_some_and(|k| k < self.etireurs.len()) => {
                let e = &self.etireurs[self.etire.unwrap()];
                let milieu = 12.0 * self.fleche_fois;
                m.push(pinceau.image(e, (p.x.round() - milieu, p.y.round() - milieu).into(), e.taille, 1.0));
            }
            _ => {
                let pointe = 2.0 * self.fleche_fois;
                m.push(pinceau.image(fleche, (p.x.round() - pointe, p.y.round() - pointe).into(), fleche.taille, 1.0));
            }
        }
    }

    /// Ce qu'on fait glisser suit la souris, ou le doigt.
    pub fn glissee_morceaux(&self, r: &mut GlesRenderer, pinceau: &Pinceau, ecran: Point<f64, Logical>, m: &mut Vec<Morceau>) {
        let Some(g) = self.glissee.as_ref().filter(|g| g.surface.alive()) else { return };
        let souris = self.seat.get_pointer().expect("souris").current_location();
        let Some(ou) = (if self.au_doigt { g.doigt } else { Some(souris) }) else { return };
        let dessin = render_elements_from_surface_tree::<_, WaylandSurfaceRenderElement<GlesRenderer>>(r, &g.surface, (0, 0), 1.0, 1.0, Kind::Unspecified);
        m.extend(dessin.into_iter().map(|e| pinceau.pose(e, ou - ecran + g.coin.to_f64(), Scale::from(1.0))));
    }

    /// Une fenêtre à sa place. Sans ombre à elle, on lui en donne une.
    pub fn posee(&self, r: &mut GlesRenderer, p: &Pinceau, f: &Fen, cadre: Rectangle<f64, Logical>, m: &mut Vec<Morceau>) {
        self.contenu(r, p, f, cadre, 1.0, m);
        if f.nue() {
            // Rien que l'ombre : ses coins sont peut-être ronds, et du blanc dessous les remplirait.
            m.push(p.tuile(cadre, &Tuile { haut: [0.0; 4], bas: [0.0; 4], rayon: RAYON as f32, marge: 38.0, ombre: 0.24, lisere: 0.0 }, 1.0));
        }
    }

    /// Le contenu d'une fenêtre, étiré dans un cadre.
    fn contenu(&self, r: &mut GlesRenderer, p: &Pinceau, f: &Fen, cadre: Rectangle<f64, Logical>, alpha: f64, m: &mut Vec<Morceau>) {
        let g = f.window.geometry();
        let zoom = Scale::from((cadre.size.w / g.size.w.max(1) as f64, cadre.size.h / g.size.h.max(1) as f64));
        let coin = Point::from((-g.loc.x, -g.loc.y));
        let dessin = f.window.render_elements::<WaylandSurfaceRenderElement<GlesRenderer>>(r, coin, Scale::from(1.0), alpha as f32);
        m.extend(dessin.into_iter().map(|e| p.pose(e, cadre.loc, zoom)));
    }

    /// De l'icône à la fenêtre : la couleur de l'icône s'efface pendant que l'appli apparaît.
    pub fn vol(&self, r: &mut GlesRenderer, p: &Pinceau, f: &Fen, v: &Vol, ecran: Point<f64, Logical>, m: &mut Vec<Morceau>) {
        let (c, t) = (v.cadre(), v.t.v.clamp(0.0, 1.0));
        let cadre = Rectangle::new(c.loc - ecran, c.size);
        if let Some(k) = f.icone {
            let c = cadre.size.w.min(cadre.size.h);
            let coin = (cadre.loc.x + (cadre.size.w - c) / 2.0, cadre.loc.y + (cadre.size.h - c) / 2.0);
            m.extend(self.dock.icone(p, k, Rectangle::new(coin.into(), (c, c).into()), None, 1.0 - lisse(t, 0.0, 0.35)));
        }
        self.contenu(r, p, f, cadre, lisse(t, 0.2, 0.6), m);
        let (haut, bas) = f.icone.map_or(([1.0; 4], [1.0; 4]), |k| self.dock.applis[k].couleurs);
        let depart = self.dock.ic() * 0.3;
        let rayon = (depart + (RAYON - depart) * t) as f32;
        m.push(p.tuile(cadre, &Tuile { haut, bas, rayon, marge: 38.0, ombre: 0.24, lisere: 0.0 }, 1.0 - lisse(t, 0.55, 1.0)));
    }
}

/// Les bords qu'on attrape à ce point, compté depuis le coin de la fenêtre. Rien dedans, ni trop loin dehors.
fn bords(p: Point<f64, Logical>, t: Size<f64, Logical>) -> ResizeEdge {
    let (dx, dy) = (p.x < 0.0 || p.x > t.w, p.y < 0.0 || p.y > t.h);
    let mut b = ResizeEdge::empty();
    if (dx || dy) && p.x >= -BANDE && p.x <= t.w + BANDE && p.y >= -BANDE && p.y <= t.h + BANDE {
        // Près d'un coin, on tire les deux côtés.
        let (cx, cy) = (if dy { 16.0 } else { 0.0 }, if dx { 16.0 } else { 0.0 });
        b.set(ResizeEdge::LEFT, p.x < cx);
        b.set(ResizeEdge::RIGHT, p.x > t.w - cx);
        b.set(ResizeEdge::TOP, p.y < cy);
        b.set(ResizeEdge::BOTTOM, p.y > t.h - cy);
    }
    b
}

#[derive(Default)]
pub struct ClientState {
    pub compositor_state: CompositorClientState,
    /// Il a le droit de copier l'écran (partage.rs).
    pub voit: bool,
}

impl ClientData for ClientState {
    fn initialized(&self, _: ClientId) {}
    fn disconnected(&self, _: ClientId, _: DisconnectReason) {}
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn on_attrape_les_bords_et_les_coins() {
        let b = |x: f64, y: f64| bords((x, y).into(), (400.0, 300.0).into());
        assert_eq!((b(200.0, 150.0), b(-9.0, 150.0), b(200.0, 309.0)), (ResizeEdge::empty(), ResizeEdge::empty(), ResizeEdge::empty()));
        assert_eq!((b(-4.0, 150.0), b(404.0, 150.0)), (ResizeEdge::LEFT, ResizeEdge::RIGHT));
        assert_eq!((b(200.0, -4.0), b(200.0, 304.0)), (ResizeEdge::TOP, ResizeEdge::BOTTOM));
        assert_eq!((b(-4.0, 10.0), b(390.0, 304.0), b(404.0, 304.0)), (ResizeEdge::TOP_LEFT, ResizeEdge::BOTTOM_RIGHT, ResizeEdge::BOTTOM_RIGHT));
    }
}
