//! L'écran verrouillé : la date et l'heure sur le fond, puis le mot de passe. Tant qu'il est là, aucune fenêtre n'est dessinée et aucune
//! appli ne reçoit une touche, un clic ou un doigt. Si le bureau s'arrête, la session se ferme : rien ne s'ouvre jamais par une panne.
use std::{fmt::Write as _, time::Duration};

use smithay::{
    backend::{
        input::{ButtonState, Event, InputBackend, InputEvent, KeyState, KeyboardKeyEvent, PointerButtonEvent, PointerMotionEvent, TabletToolTipEvent, TabletToolTipState, TouchEvent},
        renderer::gles::GlesRenderer,
        session::Session,
    },
    input::{
        keyboard::{keysyms, FilterResult, Keysym},
        pointer::{CursorImageStatus, MotionEvent},
    },
    reexports::calloop::{
        channel::{self, Event as Recu},
        timer::{TimeoutAction, Timer},
    },
    utils::{Logical, Point, Size, SERIAL_COUNTER},
};

use crate::{
    anim::{lisse, Ressort, ACCUEIL, OUVRE, UI},
    bus::{Annonce, Nouvelle},
    dessin::{xml, Dessin, Morceau, Pinceau, Tuile},
    etat::Bureau,
    notifs::tient,
    pam,
    reglages::{cadre, monte_seul, trait_, verrou_en_veille, verrou_permis, Cadre},
};

const CHAMP: (f64, f64) = (300.0, 48.0);
/// Une alarme qui sonne : son panneau sous l'heure, avec ses deux boutons.
const REVEIL: (f64, f64) = (340.0, 124.0);
const JOURS: [&str; 7] = ["dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi"];
const MOIS: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];

#[derive(Clone, Copy, PartialEq)]
enum Etat {
    /// L'heure, et rien d'autre.
    Repos,
    /// Le champ attend le mot de passe.
    Demande,
    Verifie,
    /// Déverrouillé : l'écran s'efface, le bureau est déjà à toi.
    Ouvert,
}

pub struct Verrou {
    /// Une vieille réponse ne peut pas ouvrir le verrou suivant.
    numero: u32,
    etat: Etat,
    mots: String,
    message: String,
    vue: Ressort,
    demande: Ressort,
    secoue: Ressort,
    appui: Option<Point<f64, Logical>>,
    horloge: Option<Dessin>,
    champ: Option<Dessin>,
    /// Avec le numéro de l'alarme qu'il montre.
    reveil: Option<(u32, Dessin)>,
}

fn zone_reveil(ecran: Size<i32, Logical>) -> Cadre {
    cadre(((ecran.w as f64 - REVEIL.0) / 2.0).round(), (ecran.h as f64 * 0.15 + 218.0).round(), REVEIL.0, REVEIL.1)
}

fn bouton_reveil(i: usize) -> Cadre {
    cadre(16.0 + 158.0 * i as f64, 68.0, 150.0, 40.0)
}

fn jour(t: &libc::tm) -> String {
    let n = if t.tm_mday == 1 { "1er".into() } else { t.tm_mday.to_string() };
    format!("{} {n} {}", JOURS[t.tm_wday.clamp(0, 6) as usize], MOIS[t.tm_mon.clamp(0, 11) as usize])
}

impl Verrou {
    /// Pour le lecteur d'écran. Jamais ce qu'on tape.
    pub fn dit(&self) -> Option<String> {
        match self.etat {
            Etat::Repos => Some("Écran verrouillé".into()),
            Etat::Demande if self.message.is_empty() => Some("Mot de passe".into()),
            Etat::Demande => Some(self.message.clone()),
            Etat::Verifie | Etat::Ouvert => None,
        }
    }

    /// Où est le champ, une fois arrivé : toujours au-dessus du clavier à l'écran.
    fn zone(&self, ecran: Size<i32, Logical>, clavier: f64) -> Cadre {
        cadre((ecran.w as f64 - CHAMP.0) / 2.0, (ecran.h as f64 * 0.64).min(clavier - 110.0).round(), CHAMP.0, CHAMP.1)
    }

    fn dessine(&mut self, p: &Pinceau, r: &mut GlesRenderer, t: &libc::tm, reveil: Option<&Annonce>) {
        if reveil.map(|a| a.id) != self.reveil.as_ref().map(|(n, _)| *n) {
            self.reveil = reveil.and_then(|a| {
                let (l, h) = REVEIL;
                let mut s = format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="{l}" height="{h}"><rect width="{l}" height="{h}" rx="24" fill="#fff"/><g text-anchor="middle"><text x="{x}" y="31" font-size="17" font-weight="600" fill="#10182a">{}</text><text x="{x}" y="53" font-size="14" fill="#566178">{}</text>"##,
                    xml(&tient(&p.options, &a.titre, 17, 600, l - 32.0)),
                    xml(&tient(&p.options, &a.corps, 14, 400, l - 32.0)),
                    x = l / 2.0,
                );
                for (i, (_, mots)) in a.actions.iter().take(2).enumerate() {
                    let (z, fond, encre) = (bouton_reveil(i), ["#1b66f5", "#e7ebf3"][i], ["#fff", "#10182a"][i]);
                    let _ = write!(s, r#"<rect x="{}" y="{}" width="{}" height="{}" rx="20" fill="{fond}"/><text x="{}" y="{}" font-size="15" font-weight="600" fill="{encre}">{}</text>"#, z.loc.x, z.loc.y, z.size.w, z.size.h, z.loc.x + z.size.w / 2.0, z.loc.y + 25.0, xml(mots));
                }
                Some((a.id, p.svg(r, (s + "</g></svg>").as_bytes(), (l as u32, h as u32))?))
            });
        }
        if self.horloge.is_none() {
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="560" height="210"><g fill="#fff" text-anchor="middle"><text x="280" y="26" font-size="23" font-weight="600">{}</text><text x="280" y="164" font-size="144" font-weight="600">{:02}:{:02}</text></g></svg>"##,
                jour(t),
                t.tm_hour,
                t.tm_min
            );
            self.horloge = p.svg(r, svg.as_bytes(), (560, 210));
        }
        if self.champ.is_none() {
            let mut s = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="84">"#, CHAMP.0);
            if self.mots.is_empty() {
                let _ = write!(s, r##"<text x="22" y="29.500" font-size="15" fill="#566178">{}</text>"##, if self.etat == Etat::Verifie { "Vérification…" } else { "Mot de passe" });
            }
            for i in 0..self.mots.chars().count().min(16) {
                let _ = write!(s, r##"<circle cx="{}" cy="24" r="4" fill="#10182a"/>"##, 26.0 + 13.5 * i as f64);
            }
            let (fond, encre) = if self.mots.is_empty() { ("#dde3ee", "#566178") } else { ("#1b66f5", "#fff") };
            let _ = write!(s, r#"<circle cx="{}" cy="24" r="18" fill="{fond}"/>"#, CHAMP.0 - 24.0);
            s += &trait_("M5 12h13M12.500 6.500L18 12l-5.500 5.500", CHAMP.0 - 34.0, 14.0, 20.0, encre, 1.0);
            let _ = write!(s, r##"<text x="{}" y="74" text-anchor="middle" font-size="14" font-weight="600" fill="#fff">{}</text></svg>"##, CHAMP.0 / 2.0, xml(&self.message));
            self.champ = p.svg(r, s.as_bytes(), (CHAMP.0 as u32, 84));
        }
    }
}

impl Bureau {
    pub fn verrouille(&self) -> bool {
        self.verrou.as_ref().is_some_and(|v| v.etat != Etat::Ouvert)
    }

    /// 0 : on voit le bureau ; 1 : on ne le voit plus.
    pub fn verrou_vue(&self) -> f64 {
        self.verrou.as_ref().map_or(0.0, |v| v.vue.v.clamp(0.0, 1.0))
    }

    /// `tout_de_suite` : le PC s'endort, l'écran doit être caché avant.
    pub fn ferme_a_cle(&mut self, tout_de_suite: bool) {
        self.sale = true;
        if self.verrouille() {
            return;
        }
        self.tiroir_ouvre(false);
        self.recents_ferme(None);
        self.menus_ferme();
        self.photo_ferme();
        self.admin_refuse_tout();
        self.clavier_ouvre(false);
        self.dock.survole(None);
        if let Some(k) = self.dock.appuyee.take() {
            self.dock.lache(k);
        }
        self.numero_verrou = self.numero_verrou.wrapping_add(1);
        let mut vue = Ressort::new(self.verrou.take().map_or(0.0, |v| v.vue.v));
        vue.va(1.0, ACCUEIL);
        if tout_de_suite {
            vue = Ressort::new(1.0);
        }
        self.verrou = Some(Verrou { numero: self.numero_verrou, etat: Etat::Repos, mots: String::new(), message: String::new(), vue, demande: Ressort::new(0.0), secoue: Ressort::new(0.0), appui: None, horloge: None, champ: None, reveil: None });
        println!("écran verrouillé");
        // Les applis lâchent tout ce qu'elles tenaient.
        self.stylet_lache(0);
        let serial = SERIAL_COUNTER.next_serial();
        let (clavier, souris) = (self.seat.get_keyboard().unwrap(), self.seat.get_pointer().unwrap());
        self.lache_menu();
        clavier.unset_grab(self);
        clavier.set_focus(self, None, serial);
        souris.unset_grab(self, serial, 0);
        self.visee = None;
        souris.motion(self, None, &MotionEvent { location: souris.current_location(), serial, time: 0 });
        souris.frame(self);
        if let Some(t) = self.seat.get_touch() {
            t.unset_grab(self);
            t.cancel(self);
        }
        self.doigt = None;
        self.relache((-1.0, -1.0).into());
        self.dock.rappele = false;
        self.menu_eteindre(false);
        self.rapides.ouvre(false);
        self.rapides.lache();
        self.curseur = CursorImageStatus::default_named();
    }

    pub fn ouvre_a_cle(&mut self) {
        let Some(v) = self.verrou.as_mut().filter(|v| v.etat != Etat::Ouvert) else { return };
        (v.etat, v.mots) = (Etat::Ouvert, String::new());
        v.vue.va(0.0, OUVRE);
        println!("écran ouvert");
        self.clavier_ouvre(false);
        let dessus = self.dessus();
        self.donne_la_main(dessus);
    }

    /// Le champ arrive. Un compte sans mot de passe s'ouvre aussitôt.
    fn demande(&mut self) {
        let Some(v) = self.verrou.as_mut().filter(|v| v.etat == Etat::Repos) else { return };
        if self.rapides.sans_mot_de_passe() {
            return self.ouvre_a_cle();
        }
        v.etat = Etat::Demande;
        v.demande.va(1.0, UI);
        if self.au_doigt {
            self.clavier_ouvre(true);
        }
    }

    fn verifie(&mut self) {
        let Some(v) = self.verrou.as_mut().filter(|v| v.etat == Etat::Demande && !v.mots.is_empty()) else { return };
        (v.etat, v.message, v.champ) = (Etat::Verifie, String::new(), None);
        let (mots, numero) = (std::mem::take(&mut v.mots), v.numero);
        let (dis, entend) = channel::channel();
        let entendu = self.boucle.insert_source(entend, move |recu, _, bureau: &mut Bureau| {
            if let Recu::Msg(r) = recu {
                bureau.reponse(numero, r);
            }
        });
        if let Err(e) = entendu {
            eprintln!("verrou : {e}");
        }
        std::thread::spawn(move || dis.send(pam::bon(mots)));
    }

    fn reponse(&mut self, numero: u32, r: Result<bool, String>) {
        self.sale = true;
        if r == Ok(true) && self.verrou.as_ref().is_some_and(|v| v.numero == numero && v.etat == Etat::Verifie) {
            return self.ouvre_a_cle();
        }
        let Some(v) = self.verrou.as_mut().filter(|v| v.numero == numero && v.etat == Etat::Verifie) else { return };
        v.message = r.map_or_else(|e| format!("Impossible de vérifier : {e}"), |_| "Ce n'est pas le bon mot de passe".into());
        (v.etat, v.champ, v.secoue.v) = (Etat::Demande, None, 14.0);
        v.secoue.va(0.0, (0.22, 0.18));
    }

    pub fn verrou_evenement<I: InputBackend>(&mut self, evenement: InputEvent<I>) {
        let souris = self.seat.get_pointer().unwrap();
        let bouge = |bureau: &mut Bureau, p: Point<f64, Logical>, time: u32| {
            let location = bureau.dans_les_ecrans(p);
            souris.motion(bureau, None, &MotionEvent { location, serial: SERIAL_COUNTER.next_serial(), time });
            souris.frame(bureau);
            bureau.au_doigt = false;
            bureau.clavier_glisse(None, location);
        };
        match evenement {
            InputEvent::Keyboard { event } => {
                let clavier = self.seat.get_keyboard().unwrap();
                let appui = event.state() == KeyState::Pressed;
                self.frappe_cesse(event.key_code(), appui);
                // Tout s'arrête ici, même les touches relâchées : les applis ne voient rien.
                let touche = clavier.input(self, event.key_code(), event.state(), SERIAL_COUNTER.next_serial(), event.time_msec(), |_, tenues, touche| {
                    FilterResult::Intercept((touche.modified_sym(), tenues.ctrl || tenues.alt || tenues.logo))
                });
                if let Some((sym, tenue)) = touche.filter(|_| appui) {
                    self.frappe(event.key_code(), sym, tenue);
                }
            }
            InputEvent::PointerMotion { event } => bouge(self, souris.current_location() + event.delta(), event.time_msec()),
            InputEvent::PointerMotionAbsolute { event } => bouge(self, self.sur_ecran(&event), event.time_msec()),
            InputEvent::PointerButton { event } => match event.state() {
                ButtonState::Pressed if self.clavier_pose(None, souris.current_location()) => {}
                ButtonState::Released if self.clavier_leve(None) => {}
                ButtonState::Pressed => self.verrou_pose(souris.current_location()),
                ButtonState::Released => self.verrou_leve(),
            },
            InputEvent::TabletToolAxis { event } => {
                let pos = self.sur_la_dalle(&event);
                self.clavier_glisse(None, pos);
            }
            InputEvent::TabletToolTip { event } => {
                self.au_doigt = true;
                let pos = self.sur_la_dalle(&event);
                match event.tip_state() {
                    TabletToolTipState::Down if self.clavier_pose(None, pos) => {}
                    TabletToolTipState::Up if self.clavier_leve(None) => {}
                    TabletToolTipState::Down => self.verrou_pose(pos),
                    TabletToolTipState::Up => self.verrou_leve(),
                }
            }
            InputEvent::TouchDown { event } => {
                self.au_doigt = true;
                let pos = self.sur_la_dalle(&event);
                if !self.clavier_pose(Some(event.slot()), pos) {
                    self.verrou_pose(pos);
                }
            }
            InputEvent::TouchMotion { event } => {
                let pos = self.sur_la_dalle(&event);
                self.clavier_glisse(Some(event.slot()), pos);
            }
            InputEvent::TouchUp { event } if self.clavier_leve(Some(event.slot())) => {}
            InputEvent::TouchUp { .. } => self.verrou_leve(),
            InputEvent::TouchCancel { .. } => self.clavier_lache(),
            _ => {}
        }
        self.sale = true;
    }

    pub fn verrou_touche(&mut self, sym: Keysym, tenue: bool) {
        let brut = sym.raw();
        if (keysyms::KEY_XF86Switch_VT_1..=keysyms::KEY_XF86Switch_VT_12).contains(&brut) {
            // Une autre personne peut ouvrir sa propre session.
            if let Some(Err(e)) = self.session.as_mut().map(|s| s.change_vt((brut - keysyms::KEY_XF86Switch_VT_1 + 1) as i32)) {
                eprintln!("session : {e}");
            }
            return;
        }
        if brut == keysyms::KEY_XF86PowerOff {
            return self.bouton_du_pc();
        }
        // Une touche seule, comme Maj ou Ctrl, ne réveille rien.
        let lettre = sym.key_char().filter(|c| !c.is_control() && !tenue);
        let connue = matches!(brut, keysyms::KEY_Return | keysyms::KEY_KP_Enter | keysyms::KEY_BackSpace | keysyms::KEY_Escape);
        if lettre.is_none() && !connue {
            return;
        }
        let repos = self.verrou.as_ref().is_some_and(|v| v.etat == Etat::Repos);
        // Les yeux fermés, une grande touche suffit.
        if repos && matches!(brut, keysyms::KEY_Return | keysyms::KEY_KP_Enter | keysyms::KEY_Escape | keysyms::KEY_space) && self.reveil_repond(0) {
            return;
        }
        if repos && brut != keysyms::KEY_Escape {
            self.demande();
        }
        let Some(v) = self.verrou.as_mut().filter(|v| v.etat == Etat::Demande) else { return };
        match brut {
            keysyms::KEY_Return | keysyms::KEY_KP_Enter => return self.verifie(),
            keysyms::KEY_BackSpace => {
                v.mots.pop();
            }
            keysyms::KEY_Escape => {
                (v.etat, v.mots) = (Etat::Repos, String::new());
                v.demande.va(0.0, UI);
            }
            // La première touche compte : on peut taper sans attendre le champ. Une espace seule ne fait que le montrer.
            _ if v.mots.len() < 512 && !(repos && lettre == Some(' ')) => v.mots.extend(lettre),
            _ => {}
        }
        (v.message, v.champ) = (String::new(), None);
    }

    fn verrou_pose(&mut self, pos: Point<f64, Logical>) {
        if let Some(v) = &mut self.verrou {
            v.appui = Some(pos);
        }
    }

    /// Le premier bouton de l'alarme l'arrête, le second la repousse.
    fn reveil_repond(&mut self, i: usize) -> bool {
        let Some((id, cle)) = self.rapides.notifs.reveil().and_then(|a| Some((a.id, a.actions.get(i)?.0.clone()))) else { return false };
        self.repond(id, &cle);
        true
    }

    /// Un clic, un doigt posé ou glissé vers le haut : tout fait venir le champ. Sur la flèche : on vérifie.
    fn verrou_leve(&mut self) {
        let (ecran, clavier) = (self.ecran, self.clavier_haut());
        let Some((pos, v)) = self.verrou.as_mut().and_then(|v| Some((v.appui.take()?, v))) else { return };
        let (z, r) = (v.zone(ecran, clavier), zone_reveil(ecran));
        if v.etat == Etat::Repos && v.reveil.is_some() && r.contains(pos) {
            if let Some(i) = (0..2).find(|&i| bouton_reveil(i).contains(pos - r.loc)) {
                self.reveil_repond(i);
            }
        } else if v.etat == Etat::Repos {
            self.demande();
        } else if z.contains(pos) && pos.x > z.loc.x + z.size.w - 48.0 {
            self.verifie();
        } else if z.contains(pos) && self.au_doigt {
            self.clavier_ouvre(true);
        }
    }

    /// Une minute de plus, ou le PC se réveille.
    pub fn change_heure(&mut self) {
        self.heure = None;
        self.rapides.suit_l_heure();
        if let Some(v) = &mut self.verrou {
            v.horloge = None;
        }
        self.sale = true;
    }

    /// Ce que dit logind.
    pub fn nouvelle(&mut self, n: Nouvelle) {
        match n {
            Nouvelle::Endort => {
                if verrou_en_veille() {
                    self.ferme_a_cle(true);
                }
                // Le temps que l'image soit à l'écran, le PC attend.
                let dors = Timer::from_duration(Duration::from_millis(300));
                let _ = self.boucle.insert_source(dors, |_, _, bureau| {
                    if let Some(s) = &mut bureau.systeme {
                        s.laisse_dormir();
                    }
                    TimeoutAction::Drop
                });
            }
            Nouvelle::Reveille => {
                if let Some(s) = &mut self.systeme {
                    s.retiens();
                }
                self.change_heure();
                self.debout();
            }
            Nouvelle::Verrouille if verrou_permis() => self.ferme_a_cle(false),
            Nouvelle::Verrouille => {}
            Nouvelle::Deverrouille => self.ouvre_a_cle(),
            Nouvelle::Penche(mots) => self.penche(&mots),
            Nouvelle::Admin(q) => self.admin_demande(q),
            Nouvelle::AdminFini(jeton) => self.admin_oublie(&jeton),
            // Écran verrouillé : on ne lit rien de ce qu'on nous branche.
            Nouvelle::Disque(chemin, neuf) => {
                if let Some(s) = self.systeme.as_ref().filter(|_| !self.verrouille() && monte_seul()) {
                    s.monte(&chemin, neuf);
                }
            }
            Nouvelle::Memoire(mots) => self.memoire_pleine(&mots),
            Nouvelle::Monte(ou) => self.disque_dit(&ou, "Prête à être utilisée.", &[("ouvre", "Ouvrir"), ("retire", "Retirer")]),
        }
        self.sale = true;
    }

    pub fn verrou_avance(&mut self, dt: f64) -> bool {
        let Some(v) = &mut self.verrou else { return false };
        let bouge = v.vue.avance(dt, 0.002) | v.demande.avance(dt, 0.002) | v.secoue.avance(dt, 0.2);
        if !bouge && v.etat == Etat::Ouvert {
            self.verrou = None;
        }
        bouge
    }

    pub fn verrou_prepare(&mut self, p: &Pinceau, r: &mut GlesRenderer, t: &libc::tm) {
        if let Some(v) = &mut self.verrou {
            v.dessine(p, r, t, self.rapides.notifs.reveil());
        }
    }

    /// Dit s'il cache tout : le bureau dessous n'est alors même pas dessiné.
    pub fn verrou_morceaux(&self, p: &Pinceau, m: &mut Vec<Morceau>) -> bool {
        let Some(v) = &self.verrou else { return false };
        let (vue, demande) = (v.vue.v.clamp(0.0, 1.0), v.demande.v.clamp(0.0, 1.0));
        let monte = (vue - 1.0) * 170.0;
        let alpha = lisse(vue, 0.2, 0.9);
        let milieu = self.ecran.w as f64 / 2.0;
        if let Some(h) = &v.horloge {
            m.push(p.image(h, (milieu - h.taille.w / 2.0, self.ecran.h as f64 * 0.15 + monte).into(), h.taille, alpha));
        }
        if let Some((_, r)) = v.reveil.as_ref().filter(|_| demande < 0.996) {
            let z = zone_reveil(self.ecran);
            m.push(p.image(r, (z.loc.x, z.loc.y + monte).into(), r.taille, alpha * (1.0 - demande)));
        }
        if let Some(c) = v.champ.as_ref().filter(|_| demande > 0.004) {
            let mut z = v.zone(self.ecran, self.clavier_haut());
            z.loc += Point::from((v.secoue.v, 24.0 * (1.0 - demande) + monte));
            m.push(p.image(c, z.loc, c.taille, alpha * demande));
            m.push(p.tuile(z, &Tuile { haut: [1.0; 4], bas: [1.0; 4], rayon: 24.0, marge: 38.0, ombre: 0.24, lisere: 0.0 }, alpha * demande));
        }
        m.push(p.tuile(Cadre::from_size(self.ecran.to_f64()), &Tuile::unie([0.02, 0.05, 0.12, 1.0], 0.0), 0.3 * demande * vue));
        if let Some(f) = &self.fond {
            m.push(p.image(f, (0.0, 0.0).into(), self.ecran.to_f64(), vue));
        }
        v.etat != Etat::Ouvert && v.vue.v >= 0.999
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn la_date_est_en_francais() {
        // SAFETY : une date faite de zéros est valable.
        let mut t: libc::tm = unsafe { std::mem::zeroed() };
        (t.tm_wday, t.tm_mday, t.tm_mon) = (2, 29, 11);
        assert_eq!(jour(&t), "mardi 29 décembre");
        (t.tm_wday, t.tm_mday, t.tm_mon) = (5, 1, 0);
        assert_eq!(jour(&t), "vendredi 1er janvier");
    }
}
