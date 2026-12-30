//! Le bureau de Teraoctet 5.0. Étape A : dans une fenêtre d'un autre bureau, pour l'essayer et le mesurer. Étape B : seul (`--seul`, voir seul.rs).
mod admin;
mod affichage;
mod anim;
mod applis;
mod barre;
mod bords;
mod bus;
mod champ;
mod clavier;
mod deplace;
mod disques;
mod dessin;
mod dock;
mod doigt;
mod ecrans;
mod entree;
mod etat;
mod frappe;
mod gestes;
mod lecteur;
mod loupe;
mod memoire;
mod menus;
mod notifs;
mod pam;
mod partage;
mod pause;
mod photo;
mod pointeurs;
mod protocole;
mod recents;
mod reglages;
mod repos;
mod seul;
mod signets;
mod stylet;
mod taille;
mod tiroir;
mod tourne;
mod verrou;
mod voix;
mod x11;

use std::{cell::RefCell, rc::Rc, time::{Duration, Instant}};

use smithay::{
    backend::{
        renderer::{damage::OutputDamageTracker, gles::GlesRenderer},
        winit::{self, WinitEvent},
    },
    desktop::utils::send_frames_surface_tree,
    output::{Mode, Output, PhysicalProperties, Subpixel},
    reexports::{
        calloop::{
            timer::{TimeoutAction, Timer},
            EventLoop, LoopHandle, RegistrationToken,
        },
        wayland_server::Display,
        winit::window::Fullscreen,
    },
    utils::{Physical, Rectangle, Size, Transform},
};

use etat::Bureau;

/// Notre fond d'écran, quand on n'en a pas choisi d'autre.
const FOND: &str = "/usr/share/backgrounds/teraoctet/aube.jpg";

fn maintenant() -> libc::tm {
    // SAFETY : localtime_r n'écrit que dans la structure qu'on lui donne.
    unsafe {
        let mut t: libc::tm = std::mem::zeroed();
        let s = libc::time(std::ptr::null_mut());
        libc::localtime_r(&s, &mut t);
        t
    }
}

fn heure() -> (String, u64) {
    let t = maintenant();
    (format!("{:02}:{:02}", t.tm_hour, t.tm_min), 60 - (t.tm_sec as u64).min(59))
}

/// Compose chaque image, de la même façon dans une fenêtre et seul à l'écran.
pub struct Peintre {
    pub pinceau: dessin::Pinceau,
    avant: Option<Instant>,
    /// Le fil des applis est parti (applis.rs) : là où il écrit.
    applis: Option<RegistrationToken>,
}

impl Peintre {
    pub fn new(bureau: &mut Bureau, carte: &mut GlesRenderer) -> Result<Self, Box<dyn std::error::Error>> {
        Ok(Self { pinceau: dessin::Pinceau::new(carte, bureau.agrandi)?, avant: None, applis: None })
    }

    /// Une autre taille d'interface : tout est redessiné, les icônes aussi.
    pub fn agrandit(&mut self, bureau: &mut Bureau, e: f64) {
        self.pinceau = self.pinceau.pour(e);
        bureau.agrandi = e;
        bureau.oublie_dessins();
        if let Some(fil) = self.applis.take() {
            bureau.boucle.remove(fil);
        }
    }

    /// Avance les animations, et dit s'il faudra une image de plus.
    pub fn image(&mut self, bureau: &mut Bureau, carte: &mut GlesRenderer, taille: Size<i32, Physical>) -> (Vec<dessin::Morceau>, bool) {
        let maintenant = Instant::now();
        // Après un repos, la première image repart de zéro : pas de saut.
        let dt = self.avant.map_or(1.0 / 60.0, |a| (maintenant - a).as_secs_f64().min(0.034));
        let ecran = taille.to_f64().to_logical(bureau.agrandi).to_i32_round();
        if bureau.ecran != ecran {
            bureau.change_ecran(ecran);
            bureau.fond = None;
        }
        if bureau.fond.is_none() {
            bureau.fond = self.pinceau.fond(carte, &bureau.image, (ecran.w.max(1) as u32, ecran.h.max(1) as u32));
        }
        if self.applis.is_none() {
            let (corps, large) = tiroir::nom(ecran);
            self.applis = applis::ecoute(&bureau.boucle, self.pinceau.options.fontdb.clone(), self.pinceau.e, corps, large);
        }
        bureau.range_filles();
        bureau.souris_revoit();
        bureau.sale = false;
        let bouge = bureau.avance(dt);
        if bureau.heure.is_none() {
            bureau.heure = self.pinceau.texte(carte, &heure().0, 15, bureau.rapides.encre_barre());
        }
        bureau.barre_prepare(&self.pinceau, carte);
        bureau.pastilles_prepare(&self.pinceau, carte);
        bureau.signets_prepare(&self.pinceau, carte);
        bureau.menus_prepare(&self.pinceau, carte);
        bureau.recents_prepare(&self.pinceau, carte);
        bureau.dock.prepare(&self.pinceau, carte, &bureau.rapides.couleurs());
        bureau.tiroir_prepare(&self.pinceau, carte);
        bureau.rapides.prepare(&self.pinceau, carte, ecran);
        bureau.repos_prepare(&self.pinceau, carte);
        bureau.admin_prepare(&self.pinceau, carte);
        bureau.clavier_prepare(&self.pinceau, carte);
        bureau.verrou_prepare(&self.pinceau, carte, &crate::maintenant());
        if let Some(quoi) = bureau.photo_prete() {
            // La souris n'est pas sur la photo.
            let fleche = bureau.fleche.take();
            let tout = bureau.morceaux(carte, &self.pinceau);
            bureau.fleche = fleche;
            match dessin::photographie(carte, &tout, taille, self.pinceau.e, true) {
                Ok((dessin, octets)) => bureau.photo_prise(quoi, dessin, octets),
                Err(e) => eprintln!("capture : {e}"),
            }
        }
        bureau.photo_prepare(&self.pinceau, carte);
        self.avant = bouge.then_some(maintenant);
        let tout = bureau.morceaux(carte, &self.pinceau);
        (bureau.loupe_grossit(carte, &self.pinceau, taille, tout), bouge)
    }

    /// Prévient les applis que leur image a été montrée.
    pub fn prochaine(bureau: &mut Bureau, sortie: &Output, bouge: bool) {
        // Écran verrouillé : personne ne les voit, elles n'ont rien à dessiner.
        for w in bureau.space.elements().filter(|_| !bureau.verrouille()) {
            w.send_frame(sortie, bureau.depart.elapsed(), Some(Duration::ZERO), |_, _| Some(sortie.clone()));
        }
        if let Some(g) = &bureau.glissee {
            send_frames_surface_tree(&g.surface, sortie, bureau.depart.elapsed(), Some(Duration::ZERO), |_, _| Some(sortie.clone()));
        }
        bureau.space.refresh();
        bureau.suit_les_ecrans();
        bureau.suit_menu();
        bureau.sale |= bouge;
    }
}

/// L'horloge, et les applis données en paramètres.
pub fn demarre(boucle: &LoopHandle<Bureau>, bureau: &Bureau) -> Result<(), Box<dyn std::error::Error>> {
    boucle.insert_source(Timer::from_duration(Duration::from_secs(heure().1)), |_, _, bureau| {
        bureau.change_heure();
        TimeoutAction::ToDuration(Duration::from_secs(heure().1))
    })?;
    println!("BUREAU {}", bureau.prise.to_string_lossy());
    for commande in std::env::args().skip(1).filter(|a| !a.starts_with("--")) {
        bureau.lance(&commande);
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().any(|a| a == "--seul") {
        return seul::lance();
    }
    let mut boucle: EventLoop<Bureau> = EventLoop::try_new()?;
    let mut bureau = Bureau::new(&mut boucle, Display::new()?);
    bureau.attends_x11();

    let (mut ecran, evenements) = winit::init::<GlesRenderer>()?;
    if std::env::args().any(|a| a == "--plein-ecran") {
        ecran.window().set_fullscreen(Some(Fullscreen::Borderless(None)));
    }
    let mut peintre = Peintre::new(&mut bureau, ecran.renderer())?;

    let mode = |size| Mode { size, refresh: 60_000 };
    let sortie = Output::new("fenetre".into(), PhysicalProperties { size: (0, 0).into(), subpixel: Subpixel::Unknown, make: "Teraoctet".into(), model: "Essai".into() });
    sortie.create_global::<Bureau>(&bureau.display_handle);
    sortie.change_current_state(Some(mode(ecran.window_size())), Some(Transform::Flipped180), None, Some((0, 0).into()));
    sortie.set_preferred(mode(ecran.window_size()));
    bureau.space.map_output(&sortie, (0, 0));
    let mut degats = OutputDamageTracker::from_output(&sortie);

    let ecran = Rc::new(RefCell::new(ecran));
    let vue = ecran.clone();
    boucle.handle().insert_source(evenements, move |evenement, _, bureau| match evenement {
        WinitEvent::Resized { size, .. } => {
            sortie.change_current_state(Some(mode(size)), None, None, None);
            bureau.sale = true;
        }
        WinitEvent::Input(e) => bureau.evenement(e),
        WinitEvent::Redraw => {
            let mut vue = vue.borrow_mut();
            let taille = vue.window_size();
            let (morceaux, bouge) = peintre.image(bureau, vue.renderer(), taille);
            let rendu = vue.bind().map_err(|e| e.to_string()).and_then(|(carte, mut image)| {
                degats.render_output(carte, &mut image, 0, &morceaux, [0.05, 0.1, 0.25, 1.0]).map(|_| ()).map_err(|e| e.to_string())
            });
            if let Err(e) = rendu.and_then(|()| vue.submit(Some(&[Rectangle::from_size(taille)])).map_err(|e| e.to_string())) {
                eprintln!("image perdue : {e}");
            }
            Peintre::prochaine(bureau, &sortie, bouge);
        }
        WinitEvent::CloseRequested => bureau.loop_signal.stop(),
        WinitEvent::Focus(_) => {}
    })?;

    demarre(&boucle.handle(), &bureau)?;
    boucle.run(None, &mut bureau, move |bureau| {
        let _ = bureau.display_handle.flush_clients();
        if bureau.sale {
            ecran.borrow().window().request_redraw();
        }
    })?;
    Ok(())
}
