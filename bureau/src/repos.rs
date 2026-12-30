//! Plus personne ne touche au PC : l'écran fond au noir, s'éteint, se verrouille, puis le PC s'endort. Les délais sont ceux de Paramètres.
//! Un film, un appel ou une présentation retiennent tout ça. Et le menu « Éteindre », avec le bouton du PC.
use std::{
    fmt::Write as _,
    time::{Duration, Instant},
};

use smithay::{
    backend::{
        input::{ButtonState, InputBackend, InputEvent, KeyState, KeyboardKeyEvent, PointerButtonEvent, TabletToolTipEvent, TabletToolTipState},
        renderer::gles::GlesRenderer,
    },
    delegate_idle_inhibit,
    input::keyboard::{keysyms, Keysym},
    reexports::{
        calloop::{
            timer::{TimeoutAction, Timer},
            RegistrationToken,
        },
        wayland_server::protocol::wl_surface::WlSurface,
    },
    utils::{IsAlive, Logical, Point, Size},
    wayland::{compositor::get_parent, idle_inhibit::IdleInhibitHandler},
};

use crate::{
    anim::{Regle, Ressort, ACCUEIL, OUVRE},
    bus::{Annonce, Bus, Demande, Systeme},
    dessin::{Dessin, Morceau, Pinceau, Tuile},
    etat::{Bureau, Etat},
    reglages::{anneau, cadre, hex, trait_, Cadre, Couleurs, BLEU},
};

/// L'écran devient noir en une seconde : on a le temps de bouger la souris.
const FONDU: Regle = (1.4, 1.0);
/// Après l'extinction, le temps de dire « non, je suis là » sans avoir à taper son mot de passe.
const GRACE: u64 = 4;
/// L'écran verrouillé ne reste pas allumé longtemps.
const VERROUILLE: u64 = 30;
/// Un bouton qui vient de réveiller le PC ne le rendort pas.
const REVEIL: Duration = Duration::from_secs(3);

const MENU: (f64, f64) = (420.0, 232.0);
const LUNE: &str = "M19.500 14.300A8 8 0 0 1 9.700 4.500 8 8 0 1 0 19.500 14.300z";
const TOUR: &str = "M19 12a7 7 0 1 1-2.100-5M19 3.500V7.500h-4";
pub const MARCHE: &str = "M12 3.500V11.500M7.300 6.300a7.500 7.500 0 1 0 9.400 0";

/// En secondes. 0 : jamais.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Delais {
    pub ecran: u64,
    /// Entre l'extinction et le verrouillage. `None` : il ne se verrouille pas.
    pub verrou: Option<u64>,
    pub veille_batterie: u64,
    pub veille_secteur: u64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Choix {
    Veille,
    Redemarre,
    Eteint,
    Annule,
}

/// Dans l'ordre du menu.
const CHOIX: [(Choix, &str); 4] = [(Choix::Veille, "Veille"), (Choix::Redemarre, "Redémarrer"), (Choix::Eteint, "Éteindre"), (Choix::Annule, "Annuler")];

pub struct Repos {
    touche: Instant,
    reveil: Option<Instant>,
    /// 0 : tout se voit. 1 : noir.
    noir: Ressort,
    pub eteint: bool,
    /// Le clic ou la touche qui rallume l'écran ne fait rien d'autre.
    avale: bool,
    tenus: Vec<WlSurface>,
    compte: Option<RegistrationToken>,
    menu: Ressort,
    appui: Option<Option<Choix>>,
    /// Celui que le clavier a choisi.
    choix: Option<Choix>,
    dessin: Option<Dessin>,
}

impl Repos {
    pub fn new() -> Self {
        Self { touche: Instant::now(), reveil: None, noir: Ressort::new(0.0), eteint: false, avale: false, tenus: Vec::new(), compte: None, menu: Ressort::new(0.0), appui: None, choix: None, dessin: None }
    }

    pub fn menu_ouvert(&self) -> bool {
        self.menu.but == 1.0
    }

    /// Pour le lecteur d'écran.
    pub fn dit(&self) -> Option<String> {
        let nom = |c: Choix| CHOIX.iter().find(|q| q.0 == c).map(|q| q.1);
        self.menu_ouvert().then(|| self.choix.and_then(nom).unwrap_or("Menu Éteindre").into())
    }

    /// Le noir est complet : l'écran peut s'éteindre.
    pub fn noir(&self) -> bool {
        self.noir.but == 1.0 && self.noir.v == 1.0
    }
}

/// Les nombres de gsettings : « uint32 300 » ou « 900 ».
pub fn nombre(t: &str) -> u64 {
    t.split_whitespace().last().and_then(|n| n.parse().ok()).unwrap_or(0)
}

/// Un réglage dans la réponse de « gsettings list-recursively ».
pub fn dans<'a>(tout: &'a str, cle: &str) -> &'a str {
    tout.lines().find_map(|l| l.split_once(' ')?.1.strip_prefix(cle)?.strip_prefix(' ')).unwrap_or_default().trim()
}

fn places(ecran: (f64, f64)) -> (Cadre, Vec<(Choix, Cadre)>) {
    let z = cadre(((ecran.0 - MENU.0) / 2.0).round(), ((ecran.1 - MENU.1) / 2.0).round(), MENU.0, MENU.1);
    let rond = |i: usize| cadre(z.loc.x + 30.0 + 125.0 * i as f64, z.loc.y + 24.0, 110.0, 120.0);
    (z, vec![(Choix::Veille, rond(0)), (Choix::Redemarre, rond(1)), (Choix::Eteint, rond(2)), (Choix::Annule, cadre(z.loc.x + 24.0, z.loc.y + 166.0, MENU.0 - 48.0, 44.0))])
}

impl Bureau {
    // --- L'inactivité ---

    /// À l'ouverture, puis quand Paramètres change un délai. Dans une fenêtre, c'est l'autre bureau qui surveille.
    pub fn surveille(&mut self) {
        if let Some(vieux) = self.repos.compte.take() {
            self.boucle.remove(vieux);
        }
        if self.session.is_some() {
            let r = self.boucle.insert_source(Timer::from_duration(Duration::from_secs(1)), |_, _, bureau: &mut Bureau| TimeoutAction::ToDuration(bureau.regarde()));
            self.repos.compte = r.map_err(|e| eprintln!("repos : {e}")).ok();
        }
    }

    /// Une appli veut que l'écran reste allumé.
    fn retenu(&mut self) -> bool {
        self.repos.tenus.retain(IsAlive::alive);
        let visible = |s: &WlSurface| {
            let mut s = s.clone();
            while let Some(p) = get_parent(&s) {
                s = p;
            }
            self.position(&s).is_some_and(|i| self.fens[i].etat == Etat::Posee)
        };
        self.repos.tenus.iter().any(visible) || self.rapides.notifs.bus.as_ref().is_some_and(Bus::retenu) || self.systeme.as_ref().is_some_and(Systeme::retenu)
    }

    /// Fait ce que l'heure demande, et dit quand revenir : pile au prochain délai, au plus dans une minute.
    fn regarde(&mut self) -> Duration {
        let (d, branche) = self.rapides.delais();
        let depuis = self.repos.touche.elapsed().as_secs();
        let (ecran, veille) = (if self.verrouille() { VERROUILLE } else { d.ecran }, if branche { d.veille_secteur } else { d.veille_batterie });
        let du = |quand: u64| quand > 0 && depuis >= quand;
        let sonne = self.rapides.notifs.reveil().is_some();
        if (du(ecran) || du(veille)) && (sonne || !self.verrouille() && self.retenu()) {
            self.repos.touche = Instant::now();
            return Duration::from_secs(ecran.clamp(1, 60));
        }
        if du(ecran) && self.repos.noir.but == 0.0 {
            self.repos.noir.va(1.0, FONDU);
            self.sale = true;
        }
        let verrou = d.verrou.filter(|_| ecran > 0).map_or(0, |v| ecran + v.max(GRACE));
        if du(verrou) && self.repos.eteint && !self.verrouille() {
            self.ferme_a_cle(true);
        }
        if du(veille) && !self.rapides.notifs.bus.as_ref().is_some_and(Bus::occupe) {
            self.ordonne(Choix::Veille);
        }
        let prochain = [ecran, verrou, veille].into_iter().filter(|q| *q > depuis).map(|q| q - depuis).min();
        Duration::from_secs(prochain.unwrap_or(60).clamp(1, 60))
    }

    /// Quelqu'un est là. Dit si ce geste n'a servi qu'à rallumer l'écran.
    pub fn quelqu_un<I: InputBackend>(&mut self, e: &InputEvent<I>) -> bool {
        let (appuie, leve) = match e {
            InputEvent::Keyboard { event } => (event.state() == KeyState::Pressed, event.state() == KeyState::Released),
            InputEvent::PointerButton { event } => (event.state() == ButtonState::Pressed, event.state() == ButtonState::Released),
            InputEvent::TabletToolTip { event } => (event.tip_state() == TabletToolTipState::Down, event.tip_state() == TabletToolTipState::Up),
            InputEvent::TouchDown { .. } => (true, false),
            InputEvent::TouchUp { .. } | InputEvent::TouchCancel { .. } => (false, true),
            InputEvent::DeviceAdded { .. } | InputEvent::DeviceRemoved { .. } => return false,
            _ => (false, false),
        };
        let rallume = self.allume();
        self.repos.avale |= rallume && appuie;
        let avale = self.repos.avale;
        self.repos.avale &= !leve;
        avale
    }

    /// Rend l'image, tout de suite. Dit si l'écran était éteint.
    pub fn allume(&mut self) -> bool {
        self.repos.touche = Instant::now();
        if self.repos.noir.but == 1.0 {
            self.repos.noir.va(0.0, ACCUEIL);
            self.sale = true;
        }
        let eteint = std::mem::take(&mut self.repos.eteint);
        if eteint {
            println!("écran rallumé");
        }
        eteint
    }

    // --- Éteindre ---

    pub fn menu_eteindre(&mut self, oui: bool) {
        self.recents_ferme(None);
        self.menus_ferme();
        self.repos.menu.va(oui as u8 as f64, if oui { OUVRE } else { ACCUEIL });
        (self.repos.appui, self.repos.choix, self.repos.dessin) = (None, None, None);
        self.sale = true;
    }

    /// Une touche, pendant que le menu est ouvert. « Entrée » ne fait rien tant qu'on n'a rien choisi.
    pub fn menu_tape(&mut self, sym: Keysym) {
        let ici = CHOIX.iter().position(|(c, _)| Some(*c) == self.repos.choix);
        let n = CHOIX.len();
        let choix = match (sym.raw(), ici) {
            (keysyms::KEY_Right | keysyms::KEY_Down | keysyms::KEY_Tab, _) => ici.map_or(0, |i| (i + 1) % n),
            (keysyms::KEY_Left | keysyms::KEY_Up | keysyms::KEY_ISO_Left_Tab, _) => ici.map_or(n - 1, |i| (i + n - 1) % n),
            (keysyms::KEY_Return | keysyms::KEY_KP_Enter | keysyms::KEY_space, Some(i)) => {
                self.menu_eteindre(false);
                return self.ordonne(CHOIX[i].0);
            }
            _ => return,
        };
        (self.repos.choix, self.repos.dessin, self.sale) = (Some(CHOIX[choix].0), None, true);
    }

    /// Le PC vient de se réveiller.
    pub fn debout(&mut self) {
        self.repos.reveil = Some(Instant::now());
        self.allume();
    }

    /// Le bouton du PC : ce que Paramètres a choisi.
    pub fn bouton_du_pc(&mut self) {
        if self.repos.reveil.is_some_and(|r| r.elapsed() < REVEIL) {
            return;
        }
        match self.rapides.bouton() {
            "nothing" => {}
            "interactive" if !self.verrouille() => self.menu_eteindre(true),
            _ => self.ordonne(Choix::Veille),
        }
    }

    pub fn ordonne(&mut self, c: Choix) {
        let quoi = match c {
            Choix::Veille => c"Suspend",
            Choix::Redemarre => c"Reboot",
            Choix::Eteint => c"PowerOff",
            Choix::Annule => return,
        };
        let Some(r) = self.systeme.as_ref().map(|s| s.ordonne(quoi)) else { return };
        if let Err(e) = r {
            eprintln!("{c:?} : {e}");
            // Personne devant l'écran : rien à dire, on réessaiera.
            if self.repos.noir.but == 0.0 {
                self.notifie(Demande::Montre(Annonce {
                    id: u32::MAX,
                    titre: "Pas tout de suite".into(),
                    corps: "Une mise à jour ou une installation est en cours. Réessaie quand elle sera finie.".into(),
                    urgente: true,
                    passagere: true,
                    ..Default::default()
                }));
            }
        }
    }

    /// Le menu est devant tout le reste : il prend tous les clics.
    pub fn menu_appuie(&mut self, pos: Point<f64, Logical>) -> bool {
        if !self.repos.menu_ouvert() {
            return false;
        }
        let (z, choix) = places((self.ecran.w as f64, self.ecran.h as f64));
        let touche = choix.iter().find(|(_, c)| c.contains(pos)).map(|c| c.0);
        self.repos.appui = Some(if z.contains(pos) { touche } else { Some(Choix::Annule) });
        self.repos.dessin = None;
        true
    }

    pub fn menu_relache(&mut self, pos: Point<f64, Logical>) -> bool {
        let Some(appui) = self.repos.appui.take() else { return false };
        self.repos.dessin = None;
        let (z, choix) = places((self.ecran.w as f64, self.ecran.h as f64));
        if let Some(c) = appui.filter(|a| choix.iter().any(|(c, q)| c == a && q.contains(pos)) || *a == Choix::Annule && !z.contains(pos)) {
            self.menu_eteindre(false);
            self.ordonne(c);
        }
        true
    }

    // --- À l'écran ---

    pub fn repos_avance(&mut self, dt: f64) -> bool {
        self.repos.noir.avance(dt, 0.004) | self.repos.menu.avance(dt, 0.002)
    }

    pub fn repos_prepare(&mut self, p: &Pinceau, r: &mut GlesRenderer) {
        if !self.repos.menu_ouvert() || self.repos.dessin.is_some() {
            return;
        }
        let k = self.rapides.couleurs();
        self.repos.dessin = p.svg(r, svg(&k, self.repos.appui.flatten(), self.repos.choix).as_bytes(), (MENU.0 as u32, MENU.1 as u32));
    }

    pub fn oublie_menu(&mut self) {
        self.admin.dessin = None;
        self.repos.dessin = None;
    }

    pub fn noir_morceau(&self, p: &Pinceau, ecran: Size<f64, Logical>, m: &mut Vec<Morceau>) {
        if self.repos.noir.v > 0.002 {
            m.push(p.tuile(Cadre::from_size(ecran), &Tuile::unie([0.0, 0.0, 0.0, 1.0], 0.0), self.repos.noir.v.clamp(0.0, 1.0)));
        }
    }

    pub fn menu_morceaux(&self, p: &Pinceau, m: &mut Vec<Morceau>) {
        let v = self.repos.menu.v;
        let Some(d) = self.repos.dessin.as_ref().filter(|_| v > 0.004) else { return };
        let (z, _) = places((self.ecran.w as f64, self.ecran.h as f64));
        let (e, alpha) = (0.86 + 0.14 * v, v.clamp(0.0, 1.0));
        let q = cadre(z.loc.x + z.size.w * (1.0 - e) / 2.0, z.loc.y + z.size.h * (1.0 - e) / 2.0, z.size.w * e, z.size.h * e);
        let blanc = crate::dock::c(self.rapides.couleurs().blanc);
        m.push(p.image(d, q.loc, q.size, alpha));
        m.push(p.tuile(q, &Tuile { haut: blanc, bas: blanc, rayon: (32.0 * e) as f32, marge: 50.0, ombre: 0.3, lisere: 0.0 }, alpha));
        m.push(p.tuile(Cadre::from_size(self.ecran.to_f64()), &Tuile::unie([0.02, 0.05, 0.12, 1.0], 0.0), 0.36 * alpha));
    }
}

fn svg(k: &Couleurs, appui: Option<Choix>, choisi: Option<Choix>) -> String {
    let (_, choix) = places(MENU);
    let mut s = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}">"#, MENU.0, MENU.1);
    for (c, z) in choix {
        let tenu = appui == Some(c);
        let milieu = z.loc.x + z.size.w / 2.0;
        if choisi == Some(c) {
            s += &if c == Choix::Annule { anneau(z, 22.0) } else { anneau(cadre(milieu - 38.0, z.loc.y + 4.0, 76.0, 76.0), 38.0) };
        }
        let mut mots = |y: f64, t: &str| {
            let _ = write!(s, r#"<text x="{milieu}" y="{y}" text-anchor="middle" font-size="15" font-weight="600" fill="{}">{t}</text>"#, hex(k.encre));
        };
        let (trace, fond, nom) = match c {
            Choix::Veille => (LUNE, if tenu { k.puce } else { k.creux2 }, "Veille"),
            Choix::Redemarre => (TOUR, if tenu { k.puce } else { k.creux2 }, "Redémarrer"),
            Choix::Eteint => (MARCHE, if tenu { 0x1450c4 } else { BLEU }, "Éteindre"),
            Choix::Annule => {
                mots(z.loc.y + 27.5, "Annuler");
                let fond = format!(r#"<rect x="{}" y="{}" width="{}" height="{}" rx="22" fill="{}"/>"#, z.loc.x, z.loc.y, z.size.w, z.size.h, hex(if tenu { k.creux2 } else { k.creux }));
                // Le fond passe sous les mots.
                let debut = s.rfind("<text").unwrap_or(s.len());
                s.insert_str(debut, &fond);
                continue;
            }
        };
        mots(z.loc.y + 108.0, nom);
        let _ = write!(s, r#"<circle cx="{milieu}" cy="{}" r="38" fill="{}"/>"#, z.loc.y + 42.0, hex(fond));
        s += &trait_(trace, milieu - 15.0, z.loc.y + 27.0, 30.0, &hex(if c == Choix::Eteint { 0xffffff } else { k.encre }), 1.0);
    }
    s + "</svg>"
}

impl IdleInhibitHandler for Bureau {
    fn inhibit(&mut self, surface: WlSurface) {
        self.repos.tenus.push(surface);
    }

    fn uninhibit(&mut self, surface: WlSurface) {
        self.repos.tenus.retain(|s| *s != surface);
    }
}

delegate_idle_inhibit!(Bureau);

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn on_lit_les_delais() {
        assert_eq!((nombre("uint32 300\n"), nombre("900"), nombre("")), (300, 900, 0));
        let t = "org.gnome.x sleep-inactive-battery-timeout 900\norg.gnome.x sleep-inactive-battery-type 'suspend'\n";
        assert_eq!(dans(t, "sleep-inactive-battery-type"), "'suspend'");
        assert_eq!(nombre(dans(t, "sleep-inactive-battery-timeout")), 900);
        assert_eq!(dans(t, "sleep-inactive-ac-type"), "");
    }

    #[test]
    fn les_boutons_du_menu_tiennent_dedans() {
        let (z, choix) = places((1536.0, 960.0));
        for (i, (_, a)) in choix.iter().enumerate() {
            assert!(z.contains_rect(*a));
            assert!(choix[i + 1..].iter().all(|(_, b)| !a.overlaps(*b)));
        }
    }
}
