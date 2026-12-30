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
        drm::control::{self, connector, crtc, Device, ModeFlags, ModeTypeFlags},
        input::{event::switch::Switch, DeviceCapability, Libinput},
        rustix::fs::OFlags,
        wayland_server::{backend::GlobalId, Display},
    },
    utils::{DeviceFd, Size, Transform},
    wayland::dmabuf::DmabufFeedbackBuilder,
};

use crate::{
    affichage::{self, Dalle, Place},
    dessin::{Morceau, Pinceau},
    etat::Bureau,
    reglages::teinte,
    Peintre,
};

type Erreur = Box<dyn std::error::Error>;
type Compo = DrmCompositor<GbmAllocator<DrmDeviceFd>, GbmFramebufferExporter<DrmDeviceFd>, (), DrmDeviceFd>;

/// Une flèche noire bordée de blanc, pointe en (2, 2).
const FLECHE: &str = r##"<path d="M2 2v19l4.6-4.2 3 7 3.5-1.5-3-6.8h6.3z" fill="#111" stroke="#fff" stroke-width="1.6" stroke-linejoin="round"/>"##;

/// Ce qu'un écran montre.
#[derive(Clone, Copy, PartialEq)]
enum Role {
    Rien,
    /// La barre et le dock.
    Premier,
    /// Un autre morceau du bureau, celui de `bureau.autres`.
    Autre,
    /// La même image qu'un autre écran.
    Copie,
}

/// Un écran branché.
struct Ecran {
    compo: Compo,
    crtc: crtc::Handle,
    sortie: Output,
    /// Les applis n'ont pas à connaître une copie.
    global: Option<GlobalId>,
    mode: control::Mode,
    role: Role,
    /// L'écran dont il montre l'image : lui-même, sauf pour une copie.
    montre: String,
    pinceau: Pinceau,
    /// Le sens dans lequel on veut l'image, et celui où elle est posée sur la dalle.
    voulu: Transform,
    sens: Transform,
    /// La température de ses couleurs, en kelvins. 0 : à lui dire.
    chaleur: u32,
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
    /// Le premier a la barre et le dock.
    ecrans: Vec<Ecran>,
    /// La dernière image du premier, quand un autre écran la recopie.
    vue: Vec<Morceau>,
    actif: bool,
    /// Le capot du portable est fermé.
    capot: bool,
}

impl Machine {
    /// Dit si une image est vraiment partie vers l'écran.
    fn dessine(&mut self, k: usize, bureau: &mut Bureau) -> bool {
        let premier = self.ecrans[0].montre.clone();
        let copie = self.ecrans.iter().any(|e| e.role == Role::Copie && e.montre == premier);
        let e = &mut self.ecrans[k];
        let mut carte = self.carte.borrow_mut();
        let dalle = Mode::from(e.mode).size;
        let sens = if e.montre == premier { bureau.tourne.sens() } else { e.voulu };
        if std::mem::replace(&mut e.sens, sens) != sens {
            e.compo.set_output_mode_source(OutputModeSource::Static { size: dalle, scale: 1.0.into(), transform: sens });
            e.sortie.change_current_state(None, Some(sens), None, None);
        }
        if k == 0 && bureau.fleche_fois != bureau.rapides.fleche() {
            habille(bureau, &self.peintre.pinceau, &mut carte);
        }
        let (morceaux, bouge) = if k == 0 {
            self.peintre.image(bureau, &mut carte, sens.transform_size(dalle))
        } else if e.montre == premier {
            (std::mem::take(&mut self.vue), false)
        } else {
            let autre = bureau.autres.iter().position(|a| a.sortie.name() == e.montre);
            (autre.map(|a| bureau.autre_morceaux(&mut carte, &e.pinceau, a)).unwrap_or_default(), false)
        };
        let change = e.compo.render_frame(&mut *carte, &morceaux, [0.05, 0.1, 0.25, 1.0], FrameFlags::DEFAULT).map(|r| !r.is_empty).map_err(|e| e.to_string());
        let partie = change.and_then(|c| if c { e.compo.queue_frame(()).map(|()| true).map_err(|e| e.to_string()) } else { Ok(false) });
        bureau.partage_sers(&mut carte, &e.sortie, dalle, sens, &morceaux, !matches!(partie, Ok(false)));
        if k == 0 {
            Peintre::prochaine(bureau, &e.sortie, bouge);
        }
        if copie && e.montre == premier {
            self.vue = morceaux;
        }
        partie.unwrap_or_else(|e| {
            eprintln!("image perdue : {e}");
            false
        })
    }

    /// Allume un écran, ou change son image. Rend le mode qu'il montre vraiment.
    fn allume(&mut self, bureau: &mut Bureau, c: &connector::Info, voulu: affichage::Mode) -> Result<affichage::Mode, Erreur> {
        let modes = modes(c);
        let mode = modes.iter().find(|(m, _)| *m == voulu).ok_or("il n'a pas cette image")?.1;
        if let Some(e) = self.ecrans.iter_mut().find(|e| e.sortie.name() == nom(c)) {
            if e.mode != mode {
                println!("écran : {} {mode:?}", nom(c));
                match e.compo.use_mode(mode) {
                    Ok(()) => {
                        (e.mode, e.sale) = (mode, true);
                        e.compo.set_output_mode_source(OutputModeSource::Static { size: Mode::from(mode).size, scale: 1.0.into(), transform: e.sens });
                    }
                    Err(e) => eprintln!("écran {} : {e}", nom(c)),
                }
            }
            return Ok(modes.iter().find(|(_, m)| *m == e.mode).map_or(voulu, |(m, _)| *m));
        }
        let tout = self.drm.resource_handles()?;
        let libre = |x: &crtc::Handle| self.ecrans.iter().all(|e| e.crtc != *x);
        let crtc = c.encoders().iter().filter_map(|e| self.drm.get_encoder(*e).ok()).flat_map(|e| tout.filter_crtcs(e.possible_crtcs())).find(libre).ok_or("la carte graphique n'a plus de place pour lui")?;
        println!("écran : {} {mode:?}", nom(c));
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
        let pinceau = self.peintre.pinceau.pour(1.0);
        self.ecrans.push(Ecran { compo, crtc, montre: nom(c), sortie, global: None, mode, role: Role::Rien, pinceau, voulu: Transform::Normal, sens: Transform::Normal, chaleur: 0, attend: false, sale: true });
        bureau.sale = true;
        Ok(voulu)
    }

    /// Ce que cet écran montre, et comment.
    fn place(&mut self, bureau: &mut Bureau, k: usize, role: Role, p: &Place) {
        let e = &mut self.ecrans[k];
        let (sens, taille) = (affichage::tour(p.sens), Size::from(p.taille()));
        (e.montre, e.voulu, e.sale) = (p.dalles[0].0.clone(), sens, true);
        e.sortie.change_current_state(Some(e.mode.into()), Some(sens), Some(Scale::Fractional(p.echelle)), None);
        e.sortie.set_preferred(e.mode.into());
        let avant = std::mem::replace(&mut e.role, role);
        if avant != role {
            quitte(bureau, &e.sortie, avant);
            match role {
                Role::Premier => bureau.space.map_output(&e.sortie, (0, 0)),
                Role::Autre => bureau.ajoute_ecran(e.sortie.clone()),
                Role::Copie | Role::Rien => {}
            }
        }
        if role == Role::Copie {
            oublie(bureau, e.global.take());
        } else if e.global.is_none() {
            e.global = Some(e.sortie.create_global::<Bureau>(&bureau.display_handle));
        }
        let mut carte = self.carte.borrow_mut();
        match role {
            Role::Premier => {
                bureau.tourne.base = sens;
                if p.echelle != bureau.agrandi {
                    self.peintre.agrandit(bureau, p.echelle);
                    habille(bureau, &self.peintre.pinceau, &mut carte);
                }
            }
            Role::Autre => {
                e.pinceau = self.peintre.pinceau.pour(p.echelle);
                if bureau.autres.iter().any(|a| a.sortie == e.sortie && (a.zone.size, a.echelle) != (taille, p.echelle)) {
                    let fond = e.pinceau.fond(&mut carte, &bureau.image, (taille.w as u32, taille.h as u32));
                    bureau.change_autre(&e.sortie, taille, p.echelle, fond);
                }
            }
            Role::Copie | Role::Rien => e.pinceau = self.peintre.pinceau.pour(p.echelle),
        }
    }

    fn eteint(&mut self, bureau: &mut Bureau, k: usize) {
        let e = self.ecrans.remove(k);
        println!("écran débranché : {}", e.sortie.name());
        quitte(bureau, &e.sortie, e.role);
        oublie(bureau, e.global);
    }

    /// Un écran vient d'être branché ou débranché, le capot a bougé, ou Paramètres demande autre chose.
    /// « Confort des yeux » : la carte graphique réchauffe l'image en l'envoyant, il n'y a rien à redessiner.
    fn chauffe(&mut self, bureau: &mut Bureau) {
        let kelvins = bureau.rapides.chaleur();
        for e in self.ecrans.iter_mut().filter(|e| e.chaleur != kelvins) {
            e.chaleur = kelvins;
            let n = self.drm.get_crtc(e.crtc).map_or(0, |c| c.gamma_length());
            if n < 2 {
                continue;
            }
            bureau.rapides.chauffable = true;
            let rampe = |k: f64| (0..n).map(|i| (65535.0 * k * i as f64 / (n - 1) as f64).round() as u16).collect::<Vec<_>>();
            let [r, v, b] = teinte(kelvins).map(rampe);
            if let Err(x) = self.drm.set_gamma(e.crtc, &r, &v, &b) {
                eprintln!("les couleurs de l'écran ne changent pas : {x}");
            }
        }
    }

    fn revoit(&mut self, bureau: &mut Bureau) {
        let branches = branches(&self.drm, self.capot);
        // Plus rien de branché : on garde tout en place, pour quand il reviendra.
        if branches.is_empty() {
            return;
        }
        let mut places = bureau.affichage.choisit(branches.iter().map(dalle).collect());
        for k in (0..self.ecrans.len()).rev() {
            let voulu = places.iter().flat_map(|p| &p.dalles).any(|(n, _)| *n == self.ecrans[k].sortie.name());
            if !voulu {
                self.eteint(bureau, k);
            }
        }
        places.retain_mut(|p| {
            p.dalles.retain_mut(|(n, mode)| {
                let Some(c) = branches.iter().find(|c| nom(c) == *n) else { return false };
                self.allume(bureau, c, *mode).map(|vrai| *mode = vrai).inspect_err(|e| eprintln!("écran {n} : {e}")).is_ok()
            });
            !p.dalles.is_empty()
        });
        let Some(premier) = places.first_mut() else { return };
        premier.premier = true;
        let mut ordre = Vec::new();
        for (i, p) in places.iter().enumerate() {
            for (j, (n, _)) in p.dalles.iter().enumerate() {
                let Some(k) = self.ecrans.iter().position(|e| e.sortie.name() == *n) else { continue };
                let role = if j > 0 { Role::Copie } else if i > 0 { Role::Autre } else { Role::Premier };
                self.place(bureau, k, role, p);
                ordre.push(n.clone());
            }
        }
        self.ecrans.sort_by_key(|e| ordre.iter().position(|n| *n == e.sortie.name()));
        self.vue.clear();
        let vus: Vec<_> = places.iter().map(|p| format!("{} en {:?} × {:.2}", p.dalles.iter().map(|(n, m)| format!("{n} {}", affichage::numero_de_mode(*m))).collect::<Vec<_>>().join(" = "), p.coin, p.echelle)).collect();
        println!("affichage : {}", vus.join(", "));
        bureau.montre_places(places);
    }
}

/// Le bureau n'est plus sur cet écran.
fn quitte(bureau: &mut Bureau, sortie: &Output, role: Role) {
    match role {
        Role::Premier => bureau.space.unmap_output(sortie),
        Role::Autre => bureau.retire_ecran(sortie),
        Role::Copie | Role::Rien => {}
    }
}

/// Une appli est peut-être en train de le regarder : il ne disparaît pour de bon que plus tard.
fn oublie(bureau: &mut Bureau, global: Option<GlobalId>) {
    let Some(global) = global else { return };
    bureau.display_handle.disable_global::<Bureau>(global.clone());
    let _ = bureau.boucle.insert_source(Timer::from_duration(Duration::from_secs(5)), move |_, _, bureau: &mut Bureau| {
        bureau.display_handle.remove_global::<Bureau>(global.clone());
        TimeoutAction::Drop
    });
}

/// La flèche et les autres curseurs, à la finesse du premier écran et à la taille choisie dans Paramètres.
fn habille(bureau: &mut Bureau, p: &Pinceau, carte: &mut GlesRenderer) {
    let fois = bureau.rapides.fleche();
    bureau.fleche_fois = fois;
    let mut grand = |dedans: &str, l: f64, h: f64| {
        let t = ((l * fois).round() as u32, (h * fois).round() as u32);
        p.svg(carte, format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {l} {h}">{dedans}</svg>"#, t.0, t.1).as_bytes(), t)
    };
    let deux_bouts = |tour| format!(r##"<g transform="rotate({tour} 12 12)" fill="none" stroke-linecap="round" stroke-linejoin="round"><path d="M4 12h16M8 8l-4 4l4 4M16 8l4 4l-4 4" stroke="#fff" stroke-width="4.500"/><path d="M4 12h16M8 8l-4 4l4 4M16 8l4 4l-4 4" stroke="#10182a" stroke-width="2"/></g>"##);
    bureau.fleche = grand(FLECHE, 24.0, 28.0);
    bureau.etireurs = [0, 45, 90, 135].into_iter().filter_map(|t| grand(&deux_bouts(t), 24.0, 24.0)).collect();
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

/// Sa prise, comme la nomme GNOME.
fn nom(c: &connector::Info) -> String {
    prise(c).replace("HDMI-A", "HDMI")
}

/// Comme la nomme Linux.
fn prise(c: &connector::Info) -> String {
    format!("{}-{}", c.interface().as_str(), c.interface_id())
}

fn interne(c: &connector::Info) -> bool {
    use connector::Interface::{EmbeddedDisplayPort, DSI, LVDS};
    matches!(c.interface(), EmbeddedDisplayPort | LVDS | DSI)
}

/// Ses images possibles, sans doublon. Les entrelacées, moins belles, à la fin.
fn modes(c: &connector::Info) -> Vec<(affichage::Mode, control::Mode)> {
    let mut l: Vec<(affichage::Mode, control::Mode)> = Vec::new();
    let mut tout = c.modes().to_vec();
    tout.sort_by_key(|m| m.flags().contains(ModeFlags::INTERLACE));
    for m in tout {
        let t = Mode::from(m);
        let t = (t.size.w, t.size.h, t.refresh as f64 / 1000.0);
        if l.iter().all(|(a, _)| *a != t) {
            l.push((t, m));
        }
    }
    l
}

/// Ce que Paramètres doit savoir de lui.
fn dalle(c: &connector::Info) -> Dalle {
    let fin = format!("-{}", prise(c));
    let dossiers = std::fs::read_dir("/sys/class/drm").into_iter().flatten().flatten();
    let edid = dossiers.filter(|d| d.file_name().to_string_lossy().ends_with(&fin)).find_map(|d| std::fs::read(d.path().join("edid")).ok());
    let (marque, modele, numero) = affichage::identite(&edid.unwrap_or_default());
    let modes = modes(c);
    let prefere = modes.iter().position(|(_, m)| m.mode_type().contains(ModeTypeFlags::PREFERRED)).unwrap_or(0);
    Dalle { nom: nom(c), marque, modele, numero, interne: interne(c), modes: modes.into_iter().map(|(m, _)| m).collect(), prefere, mm: c.size().unwrap_or_default() }
}

/// Les écrans branchés, celui du portable d'abord. Capot fermé, on se passe de lui s'il y en a un autre.
fn branches(drm: &DrmDevice, capot: bool) -> Vec<connector::Info> {
    let Ok(tout) = drm.resource_handles() else { return Vec::new() };
    let mut b: Vec<_> = tout.connectors().iter().filter_map(|c| drm.get_connector(*c, true).ok()).filter(|c| c.state() == connector::State::Connected && !c.modes().is_empty()).collect();
    b.sort_by_key(|c| !interne(c));
    if capot && b.iter().any(|c| !interne(c)) {
        b.retain(|c| !interne(c));
    }
    b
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

    // Les applis dessinent directement dans la mémoire de la carte graphique, si elle en est capable.
    let materiel = EGLDevice::device_for_display(carte.egl_context().display()).ok().filter(|d| !d.is_software());
    let noeud = materiel.and_then(|d| d.try_get_render_node().ok().flatten());
    println!("dessin par {}", if noeud.is_some() { "la carte graphique" } else { "le processeur" });
    if let Some(n) = noeud {
        let retour = DmabufFeedbackBuilder::new(n.dev_id(), carte.dmabuf_formats()).build()?;
        bureau.dmabuf_state.create_global_with_default_feedback::<Bureau>(&bureau.display_handle, &retour);
    }

    let peintre = Peintre::new(&mut bureau, &mut carte)?;
    habille(&mut bureau, &peintre.pinceau, &mut carte);
    let carte = Rc::new(RefCell::new(carte));
    bureau.importe = Some(Box::new({
        let carte = carte.clone();
        move |tampon| carte.borrow_mut().import_dmabuf(tampon, None).is_ok()
    }));
    bureau.session = Some(session.clone());
    let mut machine = Machine { drm, gbm, noeud, carte, peintre, ecrans: Vec::new(), vue: Vec::new(), actif: true, capot: false };
    machine.revoit(&mut bureau);
    let (l, h) = bureau.affichage.places.first().ok_or("l'écran ne s'allume pas")?.taille();
    bureau.seat.get_pointer().expect("souris").set_location((l as f64 / 2.0, h as f64 / 2.0).into());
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
                        (e.attend, e.sale, e.chaleur) = (false, true, 0);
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
        if m.actif && std::mem::take(&mut bureau.affichage.revoir) {
            m.revoit(bureau);
        }
        if m.actif {
            m.chauffe(bureau);
        }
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
