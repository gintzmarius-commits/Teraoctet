//! Les notifications : une bannière qui sort de la capsule, puis une rangée dans les réglages rapides (reglages.rs).
use std::{
    fmt::Write as _,
    os::fd::OwnedFd,
    path::PathBuf,
    time::Duration,
};

use resvg::usvg;
use smithay::{
    backend::renderer::gles::GlesRenderer,
    reexports::calloop::{generic::{Generic, NoIoDrop}, timer::{TimeoutAction, Timer}, Interest, LoopHandle, Mode, PostAction},
    utils::{Logical, Point, Rectangle, Size},
};

use crate::{
    anim::{Ressort, ACCUEIL, OUVRE},
    applis::cherche,
    bus::{Annonce, Bus, Demande},
    dessin::{largeur, xml, Dessin, Pinceau},
    disques::DISQUE,
    ecrans::GARDER,
    etat::Bureau,
    photo::PHOTO,
    reglages::{cadre, hex, trait_, verrou_permis, Cadre, Couleurs, LARGE},
};

const CLOCHE: &str = "M6 16.500V11a6 6 0 0 1 12 0v5.500l1.500 1.500h-15zM10 20.500h4";
/// Combien de temps la bannière reste.
const DUREE: Duration = Duration::from_secs(5);
/// On ne garde que les dernières.
const MAX: usize = 30;
const TEXTE: f64 = 68.0;

pub struct Notifs {
    pub bus: Option<Bus>,
    /// La plus récente en dernier.
    pub liste: Vec<Annonce>,
    pub banniere: Option<Banniere>,
    /// Change à chaque bannière : un vieux compte à rebours ne ferme pas la suivante.
    tour: u32,
}

pub struct Banniere {
    pub id: u32,
    pub vue: Ressort,
    /// Le doigt la pousse vers la droite.
    pub x: Ressort,
    pub dessin: Option<Dessin>,
    pub taille: Size<f64, Logical>,
    /// Depuis le coin de la bannière, avec la clé de l'action.
    pub boutons: Vec<(String, Cadre)>,
}

/// Une appli sans icône, ou une image trop lourde : la cloche la remplace.
fn image(a: &Annonce) -> Option<PathBuf> {
    let fichier = |t: &str| Some(PathBuf::from(t.strip_prefix("file://").unwrap_or(t))).filter(|p| p.is_absolute() && std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() < 2_000_000));
    let theme = |nom: &str| cherche("Teraoctet", nom);
    fichier(&a.image).or_else(|| theme(&a.appli)).or_else(|| fichier(&a.icone)).or_else(|| theme(&a.icone)).or_else(|| theme(&a.image))
}

pub fn icone(a: &Annonce, x: f64, y: f64, cote: f64, k: &Couleurs) -> String {
    match image(a) {
        Some(p) => format!(r#"<image href="{}" x="{x}" y="{y}" width="{cote}" height="{cote}"/>"#, xml(&p.to_string_lossy())),
        None => {
            let (r, d) = (cote / 2.0, cote * 0.48);
            format!(r#"<circle cx="{}" cy="{}" r="{r}" fill="{}"/>"#, x + r, y + r, hex(k.puce)) + &trait_(CLOCHE, x + (cote - d) / 2.0, y + (cote - d) / 2.0, d, &hex(k.encre), 1.0)
        }
    }
}

/// Coupe ce qui dépasse.
pub fn tient(p: &usvg::Options, mots: &str, corps: u32, graisse: u32, large: f64) -> String {
    let mots = mots.split_whitespace().collect::<Vec<_>>().join(" ");
    let (l, n) = (largeur(p, &mots, corps, graisse), mots.chars().count());
    if l <= large { mots } else { mots.chars().take(((n as f64 * large / l) as usize).saturating_sub(2)).chain(['…']).collect() }
}

pub fn lignes(p: &Pinceau, mots: &str, corps: u32, large: f64, max: usize) -> Vec<String> {
    let mut l = vec![String::new()];
    for mot in mots.split_whitespace() {
        let n = l.len();
        let derniere = l.last_mut().unwrap();
        let essai = if derniere.is_empty() { mot.to_string() } else { format!("{derniere} {mot}") };
        if derniere.is_empty() || largeur(&p.options, &essai, corps, 400) <= large {
            *derniere = essai;
        } else if n == max {
            derniere.push('…');
            break;
        } else {
            l.push(mot.to_string());
        }
    }
    l.into_iter().filter(|l| !l.is_empty()).map(|l| tient(&p.options, &l, corps, 400, large + 12.0)).collect()
}

impl Banniere {
    fn dessine(&mut self, a: &Annonce, k: &Couleurs, p: &Pinceau, r: &mut GlesRenderer) {
        let large = LARGE - TEXTE - 18.0;
        let corps = lignes(p, &a.corps, 13, large, 3);
        let mots = 20.0 + 18.0 * corps.len() as f64;
        let haut = (42.0 - mots).max(0.0) / 2.0 + 14.0;
        let mut s = icone(a, 14.0, 14.0, 42.0, k);
        let _ = write!(s, r#"<text x="{TEXTE}" y="{}" font-size="15" font-weight="600" fill="{}">{}</text>"#, haut + 15.0, hex(k.encre), xml(&tient(&p.options, &a.titre, 15, 600, large)));
        for (i, l) in corps.iter().enumerate() {
            let _ = write!(s, r#"<text x="{TEXTE}" y="{}" font-size="13" font-weight="400" fill="{}">{}</text>"#, haut + 34.0 + 18.0 * i as f64, hex(k.encre2), xml(l));
        }
        let mut h = 14.0 + mots.max(42.0) + 14.0;
        let actions: Vec<_> = a.actions.iter().filter(|(cle, _)| cle != "default").take(3).collect();
        self.boutons.clear();
        let l = (large - 8.0 * (actions.len().max(1) - 1) as f64) / actions.len().max(1) as f64;
        for (i, (cle, dit)) in actions.iter().enumerate() {
            let z = cadre(TEXTE + i as f64 * (l + 8.0), h - 4.0, l, 34.0);
            let _ = write!(
                s,
                r#"<rect x="{}" y="{}" width="{l}" height="34" rx="17" fill="{}"/><text x="{}" y="{}" text-anchor="middle" font-size="13" font-weight="600" fill="{}">{}</text>"#,
                z.loc.x,
                z.loc.y,
                hex(k.creux2),
                z.loc.x + l / 2.0,
                z.loc.y + 21.5,
                hex(k.encre),
                xml(&tient(&p.options, dit, 13, 600, l - 16.0)),
            );
            self.boutons.push((cle.clone(), z));
        }
        if !actions.is_empty() {
            h += 44.0;
        }
        self.taille = (LARGE, h.round()).into();
        self.dessin = p.svg(r, format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{LARGE}" height="{}">{s}</svg>"#, self.taille.h).as_bytes(), (LARGE as u32, self.taille.h as u32));
    }
}

impl Notifs {
    pub fn new(boucle: &LoopHandle<'static, Bureau>) -> Self {
        let bus = Bus::ouvre().and_then(|bus| {
            let recoit = |_, _: &mut NoIoDrop<OwnedFd>, bureau: &mut Bureau| {
                let demandes = bureau.rapides.notifs.bus.as_mut().map(Bus::lis);
                match demandes {
                    Some(Ok(d)) => {
                        d.into_iter().for_each(|d| bureau.notifie(d));
                        Ok(PostAction::Continue)
                    }
                    Some(Err(e)) => {
                        eprintln!("notifications : {e}");
                        Ok(PostAction::Remove)
                    }
                    None => Ok(PostAction::Remove),
                }
            };
            boucle.insert_source(Generic::new(bus.prise()?, Interest::READ, Mode::Level), recoit).map_err(|e| std::io::Error::other(e.to_string()))?;
            Ok(bus)
        });
        let mut bus = bus.map_err(|e| eprintln!("notifications : {e}")).ok();
        // Ce qui est arrivé pendant qu'on prenait la place : la prise ne préviendra plus pour ça.
        if let Some(Ok(d)) = bus.as_mut().map(Bus::lis) {
            boucle.insert_idle(move |bureau| d.into_iter().for_each(|d| bureau.notifie(d)));
        }
        Self { bus, liste: Vec::new(), banniere: None, tour: 0 }
    }

    pub fn avance(&mut self, dt: f64) -> bool {
        let Some(b) = &mut self.banniere else { return false };
        let bouge = b.vue.avance(dt, 0.004) | b.x.avance(dt, 0.4);
        if !bouge && (b.vue.but == 0.0 || b.x.but > 0.0) {
            self.banniere = None;
        }
        bouge
    }

    pub fn prepare(&mut self, k: &Couleurs, p: &Pinceau, r: &mut GlesRenderer) {
        if let Some(b) = self.banniere.as_mut().filter(|b| b.dessin.is_none()) {
            if let Some(a) = self.liste.iter().find(|a| a.id == b.id) {
                b.dessine(a, k, p, r);
            }
        }
    }

    /// Elle retourne dans la capsule ; la liste, elle, la garde.
    pub fn range(&mut self) {
        if let Some(b) = &mut self.banniere {
            b.vue.va(0.0, ACCUEIL);
        }
    }

    /// L'alarme qui sonne.
    pub fn reveil(&self) -> Option<&Annonce> {
        self.liste.iter().rev().find(|a| a.reveil)
    }

    pub fn retire(&mut self, id: u32, raison: u32) {
        let n = self.liste.len();
        self.liste.retain(|a| a.id != id);
        if self.liste.len() < n {
            if let Some(b) = &self.bus {
                b.fermee(id, raison);
            }
        }
        if self.banniere.as_ref().is_some_and(|b| b.id == id) {
            self.range();
        }
    }
}

impl Bureau {
    pub fn notifie(&mut self, d: Demande) {
        self.sale = true;
        self.rapides.oublie_panneau();
        let a = match d {
            Demande::Retire(id) => return self.rapides.notifs.retire(id, 3),
            Demande::Montre(a) => a,
            Demande::Verrouille if verrou_permis() => return self.ferme_a_cle(false),
            Demande::Verrouille => return,
            Demande::Ecrans(places, a_garder) => return self.essaie_ecrans(places, a_garder),
            Demande::Capture => return self.photo_pour_une_appli(),
            Demande::Signets => return self.signets_suit(),
            Demande::MenuSignet(numero, lignes) => return self.signet_menu(numero, lignes),
            Demande::Present => {
                self.allume();
                return;
            }
        };
        if a.reveil {
            self.allume();
        }
        let cachee = (self.rapides.silence() || self.en_plein_ecran()) && !a.urgente || self.rapides.ouvert();
        let (id, urgente) = (a.id, a.urgente);
        let n = &mut self.rapides.notifs;
        n.liste.retain(|b| b.id != id);
        n.liste.push(a);
        if n.liste.len() > MAX {
            let vieille = n.liste[0].id;
            n.retire(vieille, 1);
        }
        if cachee {
            return;
        }
        n.tour = n.tour.wrapping_add(1);
        // Une bannière déjà là change de contenu sur place.
        let vue = n.banniere.take().map_or(Ressort::new(0.0), |b| b.vue);
        let b = n.banniere.insert(Banniere { id, vue, x: Ressort::new(0.0), dessin: None, taille: (LARGE, 70.0).into(), boutons: Vec::new() });
        b.vue.va(1.0, OUVRE);
        if urgente {
            return;
        }
        let tour = n.tour;
        let _ = self.boucle.insert_source(Timer::from_duration(DUREE), move |_, _, bureau| {
            // Tant qu'on la touche ou qu'on la lit, souris dessus, elle reste.
            let lue = !bureau.au_doigt && bureau.zone_banniere().is_some_and(|z| z.contains(bureau.seat.get_pointer().unwrap().current_location()));
            if bureau.rapides.notifs.tour != tour {
                return TimeoutAction::Drop;
            }
            if lue || bureau.rapides.tient_banniere() {
                return TimeoutAction::ToDuration(Duration::from_secs(1));
            }
            let passagere = bureau.rapides.notifs.liste.iter().any(|a| a.id == id && a.passagere);
            bureau.rapides.notifs.range();
            if passagere {
                bureau.rapides.notifs.retire(id, 1);
            }
            bureau.sale = true;
            TimeoutAction::Drop
        });
    }

    /// Où est la bannière, une fois arrivée.
    pub fn zone_banniere(&self) -> Option<Cadre> {
        let b = self.rapides.notifs.banniere.as_ref().filter(|b| b.vue.but == 1.0 && b.x.but == 0.0)?;
        Some(Rectangle::new((self.ecran.w as f64 - 10.0 - LARGE + b.x.v, 42.0).into(), b.taille))
    }

    /// Le bouton de la bannière, ou la bannière elle-même.
    pub fn action_banniere(&self, pos: Point<f64, Logical>) -> Option<(u32, String)> {
        let z = self.zone_banniere().filter(|z| z.contains(pos))?;
        let b = self.rapides.notifs.banniere.as_ref()?;
        let cle = b.boutons.iter().find(|(_, q)| q.contains(pos - z.loc)).map_or("default", |(cle, _)| cle);
        Some((b.id, cle.to_string()))
    }

    /// L'utilisateur a répondu : l'appli l'apprend, et passe devant.
    pub fn repond(&mut self, id: u32, cle: &str) {
        if id == GARDER {
            // À côté des boutons : pas encore de réponse.
            if cle != "default" {
                self.tranche(cle == "garde");
            }
            return;
        }
        if id == PHOTO {
            return self.photo_montre();
        }
        if id == DISQUE {
            return self.disque_repond(cle);
        }
        let n = &mut self.rapides.notifs;
        let Some(a) = n.liste.iter().find(|a| a.id == id) else { return };
        let (appli, connue) = (a.appli.clone(), a.actions.iter().any(|(c, _)| c == cle));
        if let Some(b) = n.bus.as_ref().filter(|_| connue) {
            b.choisi(id, cle);
        }
        n.retire(id, 2);
        self.rapides.oublie_panneau();
        self.reveille(&appli);
        // Un bouton agit sans rien ouvrir ; la bannière elle-même ouvre l'appli.
        if cle == "default" && !appli.is_empty() && !self.montre_appli(&appli) && !connue {
            self.lance(&format!("gtk-launch {appli}"));
        }
        self.sale = true;
    }
}
