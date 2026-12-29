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
        input::InputEvent,
        libinput::{LibinputInputBackend, LibinputSessionInterface},
        renderer::{gles::GlesRenderer, ImportDma},
        session::{libseat::LibSeatSession, Event as Session_, Session},
        udev,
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
        wayland_server::Display,
    },
    utils::{DeviceFd, Transform},
    wayland::dmabuf::DmabufFeedbackBuilder,
};

use crate::{etat::Bureau, Peintre};

type Erreur = Box<dyn std::error::Error>;
type Compo = DrmCompositor<GbmAllocator<DrmDeviceFd>, GbmFramebufferExporter<DrmDeviceFd>, (), DrmDeviceFd>;

/// Une flèche noire bordée de blanc, pointe en (2, 2).
const FLECHE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="28"><path d="M2 2v19l4.6-4.2 3 7 3.5-1.5-3-6.8h6.3z" fill="#111" stroke="#fff" stroke-width="1.6" stroke-linejoin="round"/></svg>"##;

struct Ecran {
    drm: DrmDevice,
    compo: Compo,
    carte: Rc<RefCell<GlesRenderer>>,
    peintre: Peintre,
    sortie: Output,
    /// Le sens dans lequel l'image est posée sur la dalle.
    sens: Transform,
    /// Une image vient de partir : la suivante attend que l'écran l'ait montrée.
    attend: bool,
    actif: bool,
}

impl Ecran {
    /// Dit si une image est vraiment partie vers l'écran.
    fn dessine(&mut self, bureau: &mut Bureau) -> bool {
        let dalle = self.sortie.current_mode().expect("mode").size;
        let sens = bureau.tourne.fait;
        if std::mem::replace(&mut self.sens, sens) != sens {
            self.compo.set_output_mode_source(OutputModeSource::Static { size: dalle, scale: 1.0.into(), transform: sens });
            self.sortie.change_current_state(None, Some(sens), None, None);
        }
        let taille = sens.transform_size(dalle);
        let mut carte = self.carte.borrow_mut();
        let (morceaux, bouge) = self.peintre.image(bureau, &mut carte, taille);
        let change = self.compo.render_frame(&mut *carte, &morceaux, [0.05, 0.1, 0.25, 1.0], FrameFlags::DEFAULT).map(|r| !r.is_empty).map_err(|e| e.to_string());
        let partie = change.and_then(|c| if c { self.compo.queue_frame(()).map(|()| true).map_err(|e| e.to_string()) } else { Ok(false) });
        Peintre::prochaine(bureau, &self.sortie, bouge);
        partie.unwrap_or_else(|e| {
            eprintln!("image perdue : {e}");
            false
        })
    }
}

/// Le premier écran branché, son mode préféré, et de quoi l'alimenter.
fn trouve(drm: &DrmDevice) -> Option<(connector::Info, crtc::Handle)> {
    let tout = drm.resource_handles().ok()?;
    tout.connectors().iter().filter_map(|c| drm.get_connector(*c, true).ok()).filter(|c| c.state() == connector::State::Connected && !c.modes().is_empty()).find_map(|c| {
        let crtc = c.encoders().iter().filter_map(|e| drm.get_encoder(*e).ok()).flat_map(|e| tout.filter_crtcs(e.possible_crtcs())).next()?;
        Some((c, crtc))
    })
}

/// L'agrandissement : celui choisi dans Paramètres pour cet écran, sinon celui que teraoctet-ecran a calculé au démarrage.
fn agrandissement(ecran: &str) -> f64 {
    let lit = |f: String| std::fs::read_to_string(f).unwrap_or_default();
    let choix = lit(format!("{}/.config/monitors.xml", std::env::var("HOME").unwrap_or_default()));
    let choisi = choix.split("<configuration>").filter(|c| c.matches("<logicalmonitor>").count() == 1 && c.contains(&format!("<connector>{ecran}</connector>"))).find_map(|c| c.split_once("<scale>")?.1.split_once("</scale>")?.0.parse().ok());
    choisi.or_else(|| lit("/run/teraoctet/agrandissement".into()).trim().parse().ok()).filter(|e| (1.0..=4.0).contains(e)).unwrap_or(1.0)
}

pub fn lance() -> Result<(), Erreur> {
    let mut boucle: EventLoop<Bureau> = EventLoop::try_new()?;
    let mut bureau = Bureau::new(&mut boucle, Display::new()?);
    let (mut session, signaux) = LibSeatSession::new()?;
    let siege = session.seat();

    let chemin = udev::primary_gpu(&siege)?.or(udev::all_gpus(&siege)?.into_iter().next()).ok_or("aucune carte graphique")?;
    println!("carte : {}", chemin.display());
    let fd = DrmDeviceFd::new(DeviceFd::from(session.open(&chemin, OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NONBLOCK)?));
    let (mut drm, images) = DrmDevice::new(fd.clone(), true)?;
    let gbm = GbmDevice::new(fd)?;
    // SAFETY : un seul contexte, utilisé par ce seul fil.
    let mut carte = unsafe { GlesRenderer::new(EGLContext::new(&EGLDisplay::new(gbm.clone())?)?)? };

    let (branche, crtc) = trouve(&drm).ok_or("aucun écran branché")?;
    let mode = *branche.modes().iter().find(|m| m.mode_type().contains(ModeTypeFlags::PREFERRED)).unwrap_or(&branche.modes()[0]);
    let nom = format!("{}-{}", branche.interface().as_str(), branche.interface_id());
    let e = agrandissement(&nom);
    println!("écran : {nom} {mode:?}, agrandi {e}");
    bureau.agrandi = e;
    let surface = drm.create_surface(crtc, mode, &[branche.handle()])?;

    let (l, h) = branche.size().unwrap_or((0, 0));
    let sortie = Output::new(nom, PhysicalProperties { size: (l as i32, h as i32).into(), subpixel: Subpixel::Unknown, make: "Teraoctet".into(), model: "Ecran".into() });
    sortie.create_global::<Bureau>(&bureau.display_handle);
    sortie.change_current_state(Some(Mode::from(mode)), Some(Transform::Normal), Some(Scale::Fractional(e)), Some((0, 0).into()));
    sortie.set_preferred(Mode::from(mode));
    bureau.space.map_output(&sortie, (0, 0));
    let (l, h) = mode.size();
    bureau.seat.get_pointer().expect("souris").set_location((l as f64 / 2.0 / e, h as f64 / 2.0 / e).into());

    // Les applis dessinent directement dans la mémoire de la carte graphique, si elle en est capable.
    let materiel = EGLDevice::device_for_display(carte.egl_context().display()).ok().filter(|d| !d.is_software());
    let noeud = materiel.and_then(|d| d.try_get_render_node().ok().flatten());
    println!("dessin par {}", if noeud.is_some() { "la carte graphique" } else { "le processeur" });
    if let Some(n) = noeud {
        let retour = DmabufFeedbackBuilder::new(n.dev_id(), carte.dmabuf_formats()).build()?;
        bureau.dmabuf_state.create_global_with_default_feedback::<Bureau>(&bureau.display_handle, &retour);
    }
    let formats = carte.egl_context().dmabuf_render_formats().clone();
    let compo = DrmCompositor::new(
        // Le pinceau a déjà tout converti en pixels.
        OutputModeSource::Static { size: Mode::from(mode).size, scale: 1.0.into(), transform: Transform::Normal },
        surface,
        None,
        GbmAllocator::new(gbm.clone(), GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT),
        GbmFramebufferExporter::new(gbm.clone(), noeud.or(DrmNode::from_dev_id(drm.device_id()).ok())),
        [Fourcc::Xrgb8888, Fourcc::Argb8888, Fourcc::Xbgr8888, Fourcc::Abgr8888],
        formats,
        drm.cursor_size(),
        Some(gbm),
    )
    .map_err(|e| e.to_string())?;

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
    let ecran = Rc::new(RefCell::new(Ecran { drm, compo, carte, peintre, sortie, sens: Transform::Normal, attend: false, actif: true }));

    let poignee: LoopHandle<Bureau> = boucle.handle();
    poignee.insert_source(images, {
        let ecran = ecran.clone();
        move |evenement, _, _| match evenement {
            DrmEvent::VBlank(_) => {
                let mut ecran = ecran.borrow_mut();
                if let Err(e) = ecran.compo.frame_submitted() {
                    eprintln!("image non montrée : {e}");
                }
                ecran.attend = false;
            }
            DrmEvent::Error(e) => eprintln!("écran : {e}"),
        }
    })?;

    let mut entrees = Libinput::new_with_udev::<LibinputSessionInterface<LibSeatSession>>(session.into());
    entrees.udev_assign_seat(&siege).map_err(|()| "souris et clavier introuvables")?;
    // Les claviers, les charnières qui disent « replié » et les écrans tactiles branchés.
    let vus = Rc::new(Cell::new([0i32; 3]));
    poignee.insert_source(LibinputInputBackend::new(entrees.clone()), move |mut evenement, _, bureau| {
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
        let ecran = ecran.clone();
        move |signal, _, bureau| {
            let mut ecran = ecran.borrow_mut();
            match signal {
                // On est parti sur une autre session, ou le PC s'endort.
                Session_::PauseSession => {
                    entrees.suspend();
                    ecran.drm.pause();
                    ecran.actif = false;
                }
                Session_::ActivateSession => {
                    let _ = entrees.resume();
                    if let Err(e) = ecran.drm.activate(true).and_then(|()| ecran.compo.reset_state()) {
                        eprintln!("l'écran ne revient pas : {e}");
                    }
                    ecran.compo.reset_buffers();
                    ecran.actif = true;
                    ecran.attend = false;
                    bureau.allume();
                    bureau.sale = true;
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
        let pret = { let e = ecran.borrow(); e.actif && !e.attend };
        if pret && !bureau.repos.eteint && bureau.repos.noir() {
            // La dernière image, toute noire, est montrée : l'écran s'éteint, jusqu'au prochain geste.
            if let Err(e) = ecran.borrow_mut().compo.clear() {
                eprintln!("l'écran ne s'éteint pas : {e}");
            }
            println!("écran éteint");
            bureau.repos.eteint = true;
        } else if bureau.sale && pret && !bureau.repos.eteint {
            let partie = ecran.borrow_mut().dessine(bureau);
            ecran.borrow_mut().attend = true;
            if !partie {
                // Rien n'a changé à l'écran : personne ne nous préviendra pour la suivante.
                let ecran = ecran.clone();
                let _ = poignee.insert_source(Timer::from_duration(Duration::from_millis(16)), move |_, _, _| {
                    ecran.borrow_mut().attend = false;
                    TimeoutAction::Drop
                });
            }
        }
        let _ = bureau.display_handle.flush_clients();
    })?;
    Ok(())
}
