//! Le bureau de Teraoctet 5.0, étape A : il tourne dans une fenêtre d'un autre bureau, pour le mesurer avant d'aller plus loin.
mod anim;
mod deplace;
mod dessin;
mod dock;
mod entree;
mod etat;
mod protocole;
mod taille;

use std::{cell::RefCell, path::Path, rc::Rc, time::{Duration, Instant}};

use smithay::{
    backend::{
        renderer::{damage::OutputDamageTracker, gles::GlesRenderer},
        winit::{self, WinitEvent},
    },
    output::{Mode, Output, PhysicalProperties, Subpixel},
    reexports::{
        calloop::{
            timer::{TimeoutAction, Timer},
            EventLoop,
        },
        wayland_server::Display,
        winit::window::Fullscreen,
    },
    utils::{Rectangle, Transform},
};

use etat::Bureau;

const ICONES: &str = "/usr/share/icons/Teraoctet/scalable/apps";
const FOND: &str = "/usr/share/backgrounds/teraoctet/midi.jpg";

fn heure() -> (String, u64) {
    // SAFETY : localtime_r n'écrit que dans la structure qu'on lui donne.
    let t = unsafe {
        let mut t: libc::tm = std::mem::zeroed();
        let s = libc::time(std::ptr::null_mut());
        libc::localtime_r(&s, &mut t);
        t
    };
    (format!("{:02}:{:02}", t.tm_hour, t.tm_min), 60 - (t.tm_sec as u64).min(59))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut boucle: EventLoop<Bureau> = EventLoop::try_new()?;
    let mut bureau = Bureau::new(&mut boucle, Display::new()?);

    let (mut ecran, evenements) = winit::init::<GlesRenderer>()?;
    if std::env::args().any(|a| a == "--plein-ecran") {
        ecran.window().set_fullscreen(Some(Fullscreen::Borderless(None)));
    }
    let pinceau = Rc::new(dessin::Pinceau::new(ecran.renderer())?);
    for a in &mut bureau.dock.applis {
        a.image = pinceau.icone(ecran.renderer(), &Path::new(ICONES).join(format!("{}.svg", a.id)), 108);
    }

    let mode = |size| Mode { size, refresh: 60_000 };
    let sortie = Output::new("fenetre".into(), PhysicalProperties { size: (0, 0).into(), subpixel: Subpixel::Unknown, make: "Teraoctet".into(), model: "Essai".into() });
    sortie.create_global::<Bureau>(&bureau.display_handle);
    sortie.change_current_state(Some(mode(ecran.window_size())), Some(Transform::Flipped180), None, Some((0, 0).into()));
    sortie.set_preferred(mode(ecran.window_size()));
    bureau.space.map_output(&sortie, (0, 0));
    let mut degats = OutputDamageTracker::from_output(&sortie);

    let ecran = Rc::new(RefCell::new(ecran));
    boucle.handle().insert_source(Timer::immediate(), {
        let (ecran, pinceau) = (ecran.clone(), pinceau.clone());
        move |_, _, bureau| {
            let (mots, reste) = heure();
            bureau.heure = pinceau.texte(ecran.borrow_mut().renderer(), &mots, 15);
            bureau.sale = true;
            TimeoutAction::ToDuration(Duration::from_secs(reste))
        }
    })?;

    let mut avant: Option<Instant> = None;
    let vue = ecran.clone();
    boucle.handle().insert_source(evenements, move |evenement, _, bureau| match evenement {
        WinitEvent::Resized { size, .. } => {
            sortie.change_current_state(Some(mode(size)), None, None, None);
            bureau.sale = true;
        }
        WinitEvent::Input(e) => bureau.evenement(e),
        WinitEvent::Redraw => {
            let maintenant = Instant::now();
            // Après un repos, la première image repart de zéro : pas de saut.
            let dt = avant.map_or(1.0 / 60.0, |a| (maintenant - a).as_secs_f64().min(0.034));
            let mut vue = vue.borrow_mut();
            let taille = vue.window_size();
            if bureau.fond.is_none() || bureau.ecran != taille.to_logical(1) {
                bureau.ecran = taille.to_logical(1);
                bureau.fond = pinceau.fond(vue.renderer(), FOND, (taille.w.max(1) as u32, taille.h.max(1) as u32));
            }
            bureau.sale = false;
            let bouge = bureau.avance(dt);
            avant = bouge.then_some(maintenant);
            let morceaux = bureau.morceaux(vue.renderer(), &pinceau);
            let rendu = vue.bind().map_err(|e| e.to_string()).and_then(|(carte, mut image)| {
                degats.render_output(carte, &mut image, 0, &morceaux, [0.05, 0.1, 0.25, 1.0]).map(|_| ()).map_err(|e| e.to_string())
            });
            if let Err(e) = rendu.and_then(|()| vue.submit(Some(&[Rectangle::from_size(taille)])).map_err(|e| e.to_string())) {
                eprintln!("image perdue : {e}");
            }
            for w in bureau.space.elements() {
                w.send_frame(&sortie, bureau.depart.elapsed(), Some(Duration::ZERO), |_, _| Some(sortie.clone()));
            }
            bureau.space.refresh();
            bureau.popups.cleanup();
            bureau.sale |= bouge;
        }
        WinitEvent::CloseRequested => bureau.loop_signal.stop(),
        WinitEvent::Focus(_) => {}
    })?;

    println!("BUREAU {}", bureau.prise.to_string_lossy());
    for commande in std::env::args().skip(1).filter(|a| !a.starts_with("--")) {
        bureau.lance(&commande);
    }
    boucle.run(None, &mut bureau, move |bureau| {
        let _ = bureau.display_handle.flush_clients();
        if bureau.sale {
            ecran.borrow().window().request_redraw();
        }
    })?;
    Ok(())
}
