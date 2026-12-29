//! Étape B : le bureau démarre seul, sans GNOME dessous. Il parle lui-même à l'écran (DRM), à la souris et au clavier (libinput),
//! avec les droits que lui prête la session (libseat). D'après anvil, l'exemple complet de Smithay (licence MIT, LICENCE-SMITHAY.txt).
use std::{cell::{Cell, RefCell}, rc::Rc, time::Duration};

use smithay::{
    backend::{
        allocator::{
            gbm::{GbmAllocator, GbmBufferFlags, GbmDevice},
            Fourcc,
        },
        drm::{
            compositor::{DrmCompositor, FrameFlags},
            exporter::gbm::GbmFramebufferExporter,
            DrmDevice, DrmDeviceFd, DrmEvent, DrmNode,
        },
        egl::{EGLContext, EGLDevice, EGLDisplay},
        input::{InputEvent, SwitchState, SwitchToggleEvent},
        libinput::{LibinputInputBackend, LibinputSessionInterface},
        renderer::{gles::GlesRenderer, ImportDma},
        session::{libseat::LibSeatSession, Event as Session_, Session},
        udev::{self, UdevBackend},
    },
    output::{Mode, Output, OutputModeSource, PhysicalProperties, Scale, Subpixel},
    reexports::{
        calloop::{
            generic::Generic,
            timer::{TimeoutAction, Timer},
            EventLoop, Interest, LoopHandle, Mode as Surveille, PostAction,
        },
        drm::control::{connector, crtc, Device, ModeTypeFlags},
        input::{event::switch::Switch, DeviceCapability, Libinput},
        rustix::fs::OFlags,
        wayland_server::{backend::GlobalId, Display},
    },
    utils::{DeviceFd, Transform},
    wayland::dmabuf::DmabufFeedbackBuilder,
};

use crate::{etat::Bureau, Peintre};

type Erreur = Box<dyn std::error::Error>;
type Compo = DrmCompositor<GbmAllocator<DrmDeviceFd>, GbmFramebufferExporter<DrmDeviceFd>, (), DrmDeviceFd>;

/// Une flèche noire bordée de blanc, pointe en (2, 2).
const FLECHE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="28"><path d="M2 2v19l4.6-4.2 3 7 3.5-1.5-3-6.8h6.3z" fill="#111" stroke="#fff" stroke-width="1.6" stroke-linejoin="round"/></svg>"##;

/// Un écran branché.
struct Ecran {
    compo: Compo,
    crtc: crtc::Handle,
    branche: connector::Handle,
    sortie: Output,
    global: GlobalId,
    /// Le sens dans lequel l'image est posée sur la dalle.
    sens: Transform,
    /// Une image vient de partir : la suivante attend que l'écran l'ait montrée.
    attend: bool,
    /// Un autre écran que le premier : il a quelque chose de nouveau à montrer.
    sale: bool,
}

struct Machine {
    drm: DrmDevice,
    gbm: GbmDevice<DrmDeviceFd>,
    noeud: Option<DrmNode>,
    carte: Rc<RefCell<GlesRenderer>>,
    peintre: Peintre,
    /// Le premier a la barre et le dock ; les autres sont dans l'ordre de `bureau.autres`.
    ecrans: Vec<Ecran>,
    actif: bool,
    /// Le capot du portable est fermé.
    capot: bool,
}

impl Machine {
    /// Dit si une image est vraiment partie vers l'écran.
    fn dessine(&mut self, k: usize, bureau: &mut Bureau) -> bool {
        let e = &mut self.ecrans[k];
        let mut carte = self.carte.borrow_mut();
        let (morceaux, bouge) = if k > 0 {
            (bureau.autre_morceaux(&mut carte, k - 1), false)
        } else {
            let dalle = e.sortie.current_mode().expect("mode").size;
            let sens = bureau.tourne.fait;
            if std::mem::replace(&mut e.sens, sens) != sens {
                e.compo.set_output_mode_source(OutputModeSource::Static { size: dalle, scale: 1.0.into(), transform: sens });
                e.sortie.change_current_state(None, Some(sens), None, None);
            }
            self.peintre.image(bureau, &mut carte, sens.transform_size(dalle))
        };
        let change = e.compo.render_frame(&mut *carte, &morceaux, [0.05, 0.1, 0.25, 1.0], FrameFlags::DEFAULT).map(|r| !r.is_empty).map_err(|e| e.to_string());
        let partie = change.and_then(|c| if c { e.compo.queue_frame(()).map(|()| true).map_err(|e| e.to_string()) } else { Ok(false) });
        if k == 0 {
            Peintre::prochaine(bureau, &e.sortie, bouge);
        }
        partie.unwrap_or_else(|e| {
            eprintln!("image perdue : {e}");
            false
        })
    }

    /// Allume un écran, à la suite des autres.
    fn allume(&mut self, bureau: &mut Bureau, c: &connector::Info, e: f64) -> Result<(), Erreur> {
        let tout = self.drm.resource_handles()?;
        let libre = |x: &crtc::Handle| self.ecrans.iter().all(|e| e.crtc != *x);
        let crtc = c.encoders().iter().filter_map(|e| self.drm.get_encoder(*e).ok()).flat_map(|e| tout.filter_crtcs(e.possible_crtcs())).find(libre).ok_or("la carte graphique n'a plus de place pour lui")?;
        let mode = *c.modes().iter().find(|m| m.mode_type().contains(ModeTypeFlags::PREFERRED)).unwrap_or(&c.modes()[0]);
        println!("écran : {} {mode:?}, agrandi {e}", nom(c));
        let surface = self.drm.create_surface(crtc, mode, &[c.handle()])?;
        let formats = self.carte.borrow().egl_context().dmabuf_render_formats().clone();
        let compo = DrmCompositor::new(
            // Le pinceau a déjà tout converti en pixels.
            OutputModeSource::Static { size: Mode::from(mode).size, scale: 1.0.into(), transform: Transform::Normal },
            surface,
            None,
            GbmAllocator::new(self.gbm.clone(), GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT),
            GbmFramebufferExporter::new(self.gbm.clone(), self.noeud.or(DrmNode::from_dev_id(self.drm.device_id()).ok())),
            [Fourcc::Xrgb8888, Fourcc::Argb8888, Fourcc::Xbgr8888, Fourcc::Abgr8888],
            formats,
            self.drm.cursor_size(),
            Some(self.gbm.clone()),
        )
        .map_err(|e| e.to_string())?;

        let (l, h) = c.size().unwrap_or((0, 0));
        let sortie = Output::new(nom(c), PhysicalProperties { size: (l as i32, h as i32).into(), subpixel: Subpixel::Unknown, make: "Teraoctet".into(), model: "Ecran".into() });
        let global = sortie.create_global::<Bureau>(&bureau.display_handle);
        sortie.change_current_state(Some(Mode::from(mode)), Some(Transform::Normal), Some(Scale::Fractional(e)), Some((0, 0).into()));
        sortie.set_preferred(Mode::from(mode));
        if self.ecrans.is_empty() {
            bureau.space.map_output(&sortie, (0, 0));
        } else {
            let taille = Mode::from(mode).size.to_f64().to_logical(e).to_i32_round();
            let pinceau = self.peintre.pinceau.pour(e);
            let fond = pinceau.fond(&mut self.carte.borrow_mut(), crate::FOND, (taille.w as u32, taille.h as u32));
            bureau.ajoute_ecran(sortie.clone(), taille, pinceau, fond);
        }
        self.ecrans.push(Ecran { compo, crtc, branche: c.handle(), sortie, global, sens: Transform::Normal, attend: false, sale: true });
        bureau.sale = true;
        Ok(())
    }

    fn eteint(&mut self, bureau: &mut Bureau, k: usize) {
        let e = self.ecrans.remove(k);
        println!("écran débranché : {}", e.sortie.name());
        if k == 0 {
            bureau.space.unmap_output(&e.sortie);
        } else {
            bureau.retire_ecran(&e.sortie);
        }
        // Une appli est peut-être en train de le regarder : il ne disparaît pour de bon que plus tard.
        bureau.display_handle.disable_global::<Bureau>(e.global.clone());
        let _ = bureau.boucle.insert_source(Timer::from_duration(Duration::from_secs(5)), move |_, _, bureau: &mut Bureau| {
            bureau.display_handle.remove_global::<Bureau>(e.global.clone());
            TimeoutAction::Drop
        });
    }

    /// Un écran vient d'être branché ou débranché, ou le capot a bougé.
    fn revoit(&mut self, bureau: &mut Bureau) {
        let voulus = branches(&self.drm, self.capot);
        // Plus rien de branché : on garde tout en place, pour quand il reviendra.
        let Some(premier) = voulus.first() else { return };
        if self.ecrans.first().is_none_or(|e| e.branche != premier.handle()) {
            (0..self.ecrans.len()).rev().for_each(|k| self.eteint(bureau, k));
            let e = agrandissement(premier, voulus.len() == 1);
            if e != bureau.agrandi {
                self.peintre.pinceau = self.peintre.pinceau.pour(e);
                bureau.agrandi = e;
                bureau.oublie_dessins();
            }
        }
        for k in (1..self.ecrans.len()).rev() {
            if voulus.iter().all(|c| c.handle() != self.ecrans[k].branche) {
                self.eteint(bureau, k);
            }
        }
        for c in &voulus {
            if self.ecrans.iter().all(|e| e.branche != c.handle()) {
                if let Err(e) = self.allume(bureau, c, agrandissement(c, voulus.len() == 1)) {
                    eprintln!("écran {} : {e}", nom(c));
                }
            }
        }
    }
}

/// Un câble bouge souvent plusieurs fois : on regarde quand c'est calme.
fn revoit_bientot(machine: &Rc<RefCell<Machine>>, bureau: &Bureau) {
    let machine = machine.clone();
    let _ = bureau.boucle.insert_source(Timer::from_duration(Duration::from_millis(400)), move |_, _, bureau: &mut Bureau| {
        let mut m = machine.borrow_mut();
        if m.actif {
            m.revoit(bureau);
        }
        TimeoutAction::Drop
    });
}

fn nom(c: &connector::Info) -> String {
    format!("{}-{}", c.interface().as_str(), c.interface_id())
}

/// Les écrans branchés, celui du portable d'abord. Capot fermé, on se passe de lui s'il y en a un autre.
fn branches(drm: &DrmDevice, capot: bool) -> Vec<connector::Info> {
    use connector::Interface::{EmbeddedDisplayPort, DSI, LVDS};
    let interne = |c: &connector::Info| matches!(c.interface(), EmbeddedDisplayPort | LVDS | DSI);
    let Ok(tout) = drm.resource_handles() else { return Vec::new() };
    let mut b: Vec<_> = tout.connectors().iter().filter_map(|c| drm.get_connector(*c, true).ok()).filter(|c| c.state() == connector::State::Connected && !c.modes().is_empty()).collect();
    b.sort_by_key(|c| !interne(c));
    if capot && b.iter().any(|c| !interne(c)) {
        b.retain(|c| !interne(c));
    }
    b
}

/// L'agrandissement : celui choisi dans Paramètres pour cet écran, sinon celui que teraoctet-ecran a calculé au démarrage, sinon le nôtre.
fn agrandissement(c: &connector::Info, seul: bool) -> f64 {
    let lit = |f: String| std::fs::read_to_string(f).unwrap_or_default();
    let choix = lit(format!("{}/.config/monitors.xml", std::env::var("HOME").unwrap_or_default()));
    let ecran = format!("<connector>{}</connector>", nom(c));
    let choisi = choix.split("<configuration>").filter(|c| c.matches("<logicalmonitor>").count() == 1 && c.contains(&ecran)).find_map(|c| c.split_once("<scale>")?.1.split_once("</scale>")?.0.parse().ok());
    let demarrage = || if seul { lit("/run/teraoctet/agrandissement".into()).trim().parse().ok() } else { None };
    choisi.or_else(demarrage).filter(|e| (1.0..=4.0).contains(e)).unwrap_or_else(|| {
        let ((l, h), (large, haut)) = (c.modes()[0].size(), c.size().unwrap_or_default());
        crate::ecrans::cran((l as f64, h as f64), (large as f64, haut as f64))
    })
}

pub fn lance() -> Result<(), Erreur> {
    let mut boucle: EventLoop<Bureau> = EventLoop::try_new()?;
    let mut bureau = Bureau::new(&mut boucle, Display::new()?);
    let (mut session, signaux) = LibSeatSession::new()?;
    let siege = session.seat();

    let chemin = udev::primary_gpu(&siege)?.or(udev::all_gpus(&siege)?.into_iter().next()).ok_or("aucune carte graphique")?;
    println!("carte : {}", chemin.display());
    let fd = DrmDeviceFd::new(DeviceFd::from(session.open(&chemin, OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NONBLOCK)?));
    let (drm, images) = DrmDevice::new(fd.clone(), true)?;
    let gbm = GbmDevice::new(fd)?;
    // SAFETY : un seul contexte, utilisé par ce seul fil.
    let mut carte = unsafe { GlesRenderer::new(EGLContext::new(&EGLDisplay::new(gbm.clone())?)?)? };

    let branches = branches(&drm, false);
    let e = agrandissement(branches.first().ok_or("aucun écran branché")?, branches.len() == 1);
    bureau.agrandi = e;

    // Les applis dessinent directement dans la mémoire de la carte graphique, si elle en est capable.
    let materiel = EGLDevice::device_for_display(carte.egl_context().display()).ok().filter(|d| !d.is_software());
    let noeud = materiel.and_then(|d| d.try_get_render_node().ok().flatten());
    println!("dessin par {}", if noeud.is_some() { "la carte graphique" } else { "le processeur" });
    if let Some(n) = noeud {
        let retour = DmabufFeedbackBuilder::new(n.dev_id(), carte.dmabuf_formats()).build()?;
        bureau.dmabuf_state.create_global_with_default_feedback::<Bureau>(&bureau.display_handle, &retour);
    }

    let peintre = Peintre::new(&mut bureau, &mut carte)?;
    bureau.fleche = peintre.pinceau.svg(&mut carte, FLECHE, (24, 28));
    let deux_bouts = |tour| format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"><g transform="rotate({tour} 12 12)" fill="none" stroke-linecap="round" stroke-linejoin="round"><path d="M4 12h16M8 8l-4 4l4 4M16 8l4 4l-4 4" stroke="#fff" stroke-width="4.500"/><path d="M4 12h16M8 8l-4 4l4 4M16 8l4 4l-4 4" stroke="#10182a" stroke-width="2"/></g></svg>"##);
    bureau.etireurs = [0, 45, 90, 135].into_iter().filter_map(|t| peintre.pinceau.svg(&mut carte, deux_bouts(t).as_bytes(), (24, 24))).collect();
    bureau.sortie = peintre.pinceau.texte(&mut carte, "Quitter l'essai", 13);
    let carte = Rc::new(RefCell::new(carte));
    bureau.importe = Some(Box::new({
        let carte = carte.clone();
        move |tampon| carte.borrow_mut().import_dmabuf(tampon, None).is_ok()
    }));
    bureau.session = Some(session.clone());
    let mut machine = Machine { drm, gbm, noeud, carte, peintre, ecrans: Vec::new(), actif: true, capot: false };
    machine.revoit(&mut bureau);
    let taille = machine.ecrans.first().ok_or("l'écran ne s'allume pas")?.sortie.current_mode().expect("mode").size.to_f64();
    bureau.seat.get_pointer().expect("souris").set_location((taille.w / 2.0 / e, taille.h / 2.0 / e).into());
    let machine = Rc::new(RefCell::new(machine));

    let poignee: LoopHandle<Bureau> = boucle.handle();
    poignee.insert_source(images, {
        let machine = machine.clone();
        move |evenement, _, _| match evenement {
            DrmEvent::VBlank(crtc) => {
                if let Some(e) = machine.borrow_mut().ecrans.iter_mut().find(|e| e.crtc == crtc) {
                    if let Err(e) = e.compo.frame_submitted() {
                        eprintln!("image non montrée : {e}");
                    }
                    e.attend = false;
                }
            }
            DrmEvent::Error(e) => eprintln!("écran : {e}"),
        }
    })?;
    // Un écran qu'on branche ou qu'on débranche.
    match UdevBackend::new(&siege) {
        Ok(cables) => {
            let machine = machine.clone();
            poignee.insert_source(cables, move |_, _, bureau| revoit_bientot(&machine, bureau))?;
        }
        Err(e) => eprintln!("branchements : {e}"),
    }

    let mut entrees = Libinput::new_with_udev::<LibinputSessionInterface<LibSeatSession>>(session.into());
    entrees.udev_assign_seat(&siege).map_err(|()| "souris et clavier introuvables")?;
    // Les claviers, les charnières qui disent « replié » et les écrans tactiles branchés.
    let vus = Rc::new(Cell::new([0i32; 3]));
    let capot = machine.clone();
    poignee.insert_source(LibinputInputBackend::new(entrees.clone()), move |mut evenement, _, bureau| {
        if let InputEvent::SwitchToggle { event } = &evenement {
            if matches!(event.switch(), Some(Switch::Lid)) {
                capot.borrow_mut().capot = event.state() == SwitchState::On;
                revoit_bientot(&capot, bureau);
            }
        }
        if let InputEvent::DeviceAdded { device } = &mut evenement {
            // Pavé tactile : toucher pour cliquer, et la page suit les doigts.
            if device.config_tap_finger_count() > 0 {
                let _ = device.config_tap_set_enabled(true);
                let _ = device.config_scroll_set_natural_scroll_enabled(true);
            }
            if device.has_capability(DeviceCapability::Touch) && bureau.seat.get_touch().is_none() {
                bureau.seat.add_touch();
            }
        }
        // Replié ou non ? Un PC qui se retourne le dit (entree.rs). Une vraie tablette : tactile, et sans clavier.
        let (compte, n) = match &evenement {
            InputEvent::DeviceAdded { device } => (Some(device), 1),
            InputEvent::DeviceRemoved { device } => (Some(device), -1),
            _ => (None, 0),
        };
        if let Some(d) = compte {
            let mut v = vus.get();
            // La lettre A : un bouton de volume n'est pas un clavier.
            v[0] += n * (d.has_capability(DeviceCapability::Keyboard) && d.keyboard_has_key(30) == Ok(true)) as i32;
            v[1] += n * (d.has_capability(DeviceCapability::Switch) && d.switch_has_switch(Switch::TabletMode) == Ok(true)) as i32;
            v[2] += n * d.has_capability(DeviceCapability::Touch) as i32;
            vus.set(v);
            // Au réveil, ils reviennent un par un : on attend d'avoir tout vu.
            let vus = vus.clone();
            let _ = bureau.boucle.insert_source(Timer::from_duration(Duration::from_secs(1)), move |_, _, bureau: &mut Bureau| {
                let [claviers, charnieres, tactiles] = vus.get();
                if charnieres == 0 {
                    bureau.en_tablette(claviers == 0 && tactiles > 0);
                }
                TimeoutAction::Drop
            });
        }
        bureau.evenement(evenement);
    })?;

    poignee.insert_source(signaux, {
        let machine = machine.clone();
        move |signal, _, bureau| {
            let mut m = machine.borrow_mut();
            match signal {
                // On est parti sur une autre session, ou le PC s'endort.
                Session_::PauseSession => {
                    entrees.suspend();
                    m.drm.pause();
                    m.actif = false;
                }
                Session_::ActivateSession => {
                    let _ = entrees.resume();
                    if let Err(e) = m.drm.activate(true) {
                        eprintln!("l'écran ne revient pas : {e}");
                    }
                    for e in &mut m.ecrans {
                        if let Err(e) = e.compo.reset_state() {
                            eprintln!("l'écran ne revient pas : {e}");
                        }
                        e.compo.reset_buffers();
                        (e.attend, e.sale) = (false, true);
                    }
                    m.actif = true;
                    bureau.allume();
                    bureau.sale = true;
                    // Un câble a pu bouger pendant ce temps.
                    revoit_bientot(&machine, bureau);
                }
            }
        }
    })?;

    // La mise en veille et le verrouillage, dits par logind.
    match crate::bus::Systeme::ouvre().and_then(|s| Ok((s.prise()?, s))) {
        Ok((prise, s)) => {
            bureau.systeme = Some(s);
            poignee.insert_source(Generic::new(prise, Interest::READ, Surveille::Level), |_, _, bureau| {
                match bureau.systeme.as_mut().map(crate::bus::Systeme::lis) {
                    Some(Ok(n)) => {
                        n.into_iter().for_each(|n| bureau.nouvelle(n));
                        Ok(PostAction::Continue)
                    }
                    fin => {
                        eprintln!("logind ne répond plus : {:?}", fin.map(|r| r.err()));
                        Ok(PostAction::Remove)
                    }
                }
            })?;
        }
        Err(e) => eprintln!("logind : {e}"),
    }

    // Le reste de la session (portails, mots de passe) doit savoir où afficher ses fenêtres.
    bureau.attends_x11();
    std::env::set_var("WAYLAND_DISPLAY", &bureau.prise);
    std::env::set_var("DISPLAY", bureau.x11.as_deref().unwrap_or_default());
    let _ = std::process::Command::new("dbus-update-activation-environment").args(["--systemd", "WAYLAND_DISPLAY", "DISPLAY", "XDG_CURRENT_DESKTOP", "XDG_SESSION_TYPE"]).status();
    let _ = std::process::Command::new("systemctl").args(["--user", "start", "teraoctet.target"]).status();

    bureau.surveille();
    crate::demarre(&poignee, &bureau)?;
    boucle.run(None, &mut bureau, move |bureau| {
        let mut guide = machine.borrow_mut();
        let m = &mut *guide;
        if m.actif && !m.ecrans.is_empty() && !bureau.repos.eteint {
            if bureau.repos.noir() && m.ecrans.iter().enumerate().all(|(k, e)| !e.attend && (k == 0 || !e.sale)) {
                // La dernière image, toute noire, est montrée partout : les écrans s'éteignent, jusqu'au prochain geste.
                for e in &mut m.ecrans {
                    if let Err(e) = e.compo.clear() {
                        eprintln!("l'écran ne s'éteint pas : {e}");
                    }
                }
                println!("écran éteint");
                bureau.repos.eteint = true;
            } else {
                if bureau.sale && !m.ecrans[0].attend {
                    let partie = m.dessine(0, bureau);
                    m.ecrans[0].attend = true;
                    m.ecrans.iter_mut().for_each(|e| e.sale = true);
                    if !partie {
                        // Rien n'a changé à l'écran : personne ne nous préviendra pour la suivante.
                        let (machine, crtc) = (machine.clone(), m.ecrans[0].crtc);
                        let _ = poignee.insert_source(Timer::from_duration(Duration::from_millis(16)), move |_, _, _| {
                            if let Some(e) = machine.borrow_mut().ecrans.iter_mut().find(|e| e.crtc == crtc) {
                                e.attend = false;
                            }
                            TimeoutAction::Drop
                        });
                    }
                }
                for k in 1..m.ecrans.len() {
                    if m.ecrans[k].sale && !m.ecrans[k].attend {
                        m.ecrans[k].sale = false;
                        m.ecrans[k].attend = m.dessine(k, bureau);
                    }
                }
            }
        }
        drop(guide);
        let _ = bureau.display_handle.flush_clients();
    })?;
    Ok(())
}
