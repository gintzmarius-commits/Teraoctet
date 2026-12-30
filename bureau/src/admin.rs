//! Une appli veut changer le système : Debian (polkit) demande si c'est bien toi. On montre qui demande quoi, on prend le mot de passe,
//! et c'est le programme de Debian qui le vérifie. On ne garde rien. https://polkit.pages.freedesktop.org/polkit/
use std::{
    ffi::{c_char, CStr},
    fmt::Write as _,
    io::{BufRead, BufReader, Error, Write as _},
    process::{Command, Stdio},
};

use smithay::{
    backend::renderer::gles::GlesRenderer,
    input::keyboard::{keysyms, Keysym},
    reexports::calloop::channel::{self, Event as Recu},
    utils::{Logical, Point},
};

use crate::{
    anim::{Ressort, ACCUEIL, OUVRE},
    bus::Question,
    dessin::{xml, Dessin, Morceau, Pinceau, Tuile},
    etat::Bureau,
    notifs::lignes,
    reglages::{cadre, hex, trait_, Cadre, BLEU},
};

const AIDE: &str = "/usr/lib/polkit-1/polkit-agent-helper-1";
const LARGE: f64 = 400.0;
const BORD: f64 = 24.0;
const CADENAS: &str = "M7 10.500V8a5 5 0 0 1 10 0v2.500M5.500 10.500h13v9h-13z";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Bouton {
    Champ,
    Annule,
    Autorise,
}

pub struct Admin {
    /// La première est à l'écran, les autres attendent leur tour.
    questions: Vec<Question>,
    /// Une vieille réponse ne vaut pas pour la question suivante.
    numero: u32,
    mots: String,
    verifie: bool,
    message: String,
    vue: Ressort,
    secoue: Ressort,
    appui: Option<Option<Bouton>>,
    pub dessin: Option<Dessin>,
    haut: f64,
}

impl Admin {
    pub fn new() -> Self {
        Self { questions: Vec::new(), numero: 0, mots: String::new(), verifie: false, message: String::new(), vue: Ressort::new(0.0), secoue: Ressort::new(0.0), appui: None, dessin: None, haut: 300.0 }
    }

    pub fn ouvert(&self) -> bool {
        !self.questions.is_empty()
    }

    /// Pour le lecteur d'écran. Jamais ce qu'on tape.
    pub fn dit(&self) -> Option<String> {
        let q = self.questions.first()?;
        Some(if self.message.is_empty() { format!("Mot de passe demandé. {}", q.pourquoi) } else { self.message.clone() })
    }

    fn vide(&mut self) {
        (self.mots, self.verifie, self.message, self.dessin) = (String::new(), false, String::new(), None);
    }
}

/// polkit n'a pas de traduction française pour cette phrase-là.
pub fn en_francais(phrase: String) -> String {
    match phrase.strip_prefix("Authentication is needed to run `").and_then(|p| p.strip_suffix("' as the super user")) {
        Some(commande) => format!("Un programme veut lancer « {commande} » avec tous les droits."),
        None => phrase,
    }
}

/// Soi-même si on a le droit, sinon le premier qui l'a : son nom de compte, et celui qu'on montre.
fn compte(comptes: &[u32]) -> Option<(String, String)> {
    // SAFETY : la fiche rendue par getpwuid est copiée tout de suite.
    unsafe {
        let moi = libc::getuid();
        let p = libc::getpwuid(if comptes.contains(&moi) { moi } else { *comptes.first()? });
        if p.is_null() {
            return None;
        }
        let dit = |t: *const c_char| if t.is_null() { String::new() } else { CStr::from_ptr(t).to_string_lossy().into_owned() };
        let (compte, nom) = (dit((*p).pw_name), dit((*p).pw_gecos));
        let nom = nom.split(',').next().map(str::trim).filter(|n| !n.is_empty()).unwrap_or(&compte).to_string();
        Some((compte, nom))
    }
}

/// Vrai : c'est le bon, et polkit le sait déjà. Faux : non. Bloque deux secondes quand c'est non.
fn bon(compte: &str, jeton: &str, mots: String) -> Result<bool, Error> {
    let mut octets = mots.into_bytes();
    octets.push(b'\n');
    let mut aide = Command::new(AIDE).arg(compte).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
    let (mut entree, sortie) = (aide.stdin.take().expect("stdin"), aide.stdout.take().expect("stdout"));
    let parle = || -> Result<bool, Error> {
        writeln!(entree, "{jeton}")?;
        for ligne in BufReader::new(sortie).lines() {
            match ligne?.split(' ').next() {
                Some("PAM_PROMPT_ECHO_OFF" | "PAM_PROMPT_ECHO_ON") => entree.write_all(&octets)?,
                Some("SUCCESS") => return Ok(true),
                Some("FAILURE") => return Ok(false),
                _ => {}
            }
        }
        Err(Error::other("polkit n'a pas répondu"))
    };
    let r = parle();
    // Le mot de passe ne reste pas dans la mémoire.
    for b in &mut octets {
        // SAFETY : l'octet est à nous.
        unsafe { std::ptr::write_volatile(b, 0) };
    }
    drop(entree);
    let _ = aide.wait();
    r
}

fn places(haut: f64) -> [(Bouton, Cadre); 3] {
    let l = (LARGE - 2.0 * BORD - 12.0) / 2.0;
    let bas = haut - BORD - 44.0;
    [(Bouton::Champ, cadre(BORD, bas - 78.0, LARGE - 2.0 * BORD, 44.0)), (Bouton::Annule, cadre(BORD, bas, l, 44.0)), (Bouton::Autorise, cadre(BORD + l + 12.0, bas, l, 44.0))]
}

impl Bureau {
    /// Verrouillé, personne ne peut répondre : c'est non.
    pub fn admin_demande(&mut self, q: Question) {
        if self.verrouille() || compte(&q.comptes).is_none() {
            return q.rends(false);
        }
        println!("mot de passe administrateur demandé");
        self.admin.questions.push(q);
        if self.admin.questions.len() == 1 {
            self.admin_montre();
        }
    }

    fn admin_montre(&mut self) {
        // Rien d'autre ne reste ouvert dessous.
        self.tiroir_ouvre(false);
        self.photo_ferme();
        self.menu_eteindre(false);
        self.rapides.ouvre(false);
        self.rapides.lache();
        if self.menu.is_some() {
            self.lache_menu();
            let dessus = self.dessus();
            self.donne_la_main(dessus);
        }
        self.admin.vide();
        self.admin.vue.va(1.0, OUVRE);
        if self.au_doigt {
            self.clavier_ouvre(true);
        }
        self.sale = true;
    }

    fn admin_suivante(&mut self) {
        self.admin.numero = self.admin.numero.wrapping_add(1);
        if self.admin.ouvert() {
            return self.admin_montre();
        }
        self.admin.mots = String::new();
        self.admin.vue.va(0.0, ACCUEIL);
        self.clavier_ouvre(false);
        self.sale = true;
    }

    fn admin_finit(&mut self, oui: bool) {
        if !self.admin.ouvert() {
            return;
        }
        println!("mot de passe administrateur : {}", if oui { "accepté" } else { "annulé" });
        self.admin.questions.remove(0).rends(oui);
        self.admin_suivante();
    }

    /// L'appli n'attend plus la réponse.
    pub fn admin_oublie(&mut self, jeton: &str) {
        let Some(i) = self.admin.questions.iter().position(|q| q.jeton == jeton) else { return };
        self.admin.questions.remove(i).rends(false);
        if i == 0 {
            self.admin_suivante();
        }
    }

    pub fn admin_refuse_tout(&mut self) {
        while self.admin.ouvert() {
            self.admin_finit(false);
        }
    }

    fn admin_verifie(&mut self) {
        let a = &mut self.admin;
        let Some(q) = a.questions.first().filter(|_| !a.verifie && !a.mots.is_empty()) else { return };
        let (jeton, Some((qui, _)), numero) = (q.jeton.clone(), compte(&q.comptes), a.numero) else { return };
        let mots = std::mem::take(&mut a.mots);
        (a.verifie, a.message, a.dessin) = (true, String::new(), None);
        let (dis, entend) = channel::channel();
        let entendu = self.boucle.insert_source(entend, move |recu, _, bureau: &mut Bureau| {
            if let Recu::Msg(r) = recu {
                bureau.admin_reponse(numero, r);
            }
        });
        if let Err(e) = entendu {
            eprintln!("administrateur : {e}");
        }
        std::thread::spawn(move || dis.send(bon(&qui, &jeton, mots)));
    }

    fn admin_reponse(&mut self, numero: u32, r: Result<bool, Error>) {
        if self.admin.numero != numero || !self.admin.verifie {
            return;
        }
        self.sale = true;
        let message = match r {
            Ok(true) => return self.admin_finit(true),
            Ok(false) => "Ce n'est pas le bon mot de passe".into(),
            Err(e) => format!("Impossible de vérifier : {e}"),
        };
        self.admin.vide();
        self.admin.message = message;
        self.admin.secoue.v = 14.0;
        self.admin.secoue.va(0.0, (0.22, 0.18));
    }

    // --- Le clavier, la souris, les doigts ---

    pub fn admin_touche(&mut self, sym: Keysym, tenue: bool) {
        self.sale = true;
        let a = &mut self.admin;
        match sym.raw() {
            keysyms::KEY_Escape => return self.admin_finit(false),
            keysyms::KEY_Return | keysyms::KEY_KP_Enter => return self.admin_verifie(),
            _ if a.verifie => return,
            keysyms::KEY_BackSpace => {
                a.mots.pop();
            }
            _ => match sym.key_char().filter(|c| !c.is_control() && !tenue && a.mots.len() < 512) {
                Some(c) => a.mots.push(c),
                None => return,
            },
        }
        (a.message, a.dessin) = (String::new(), None);
    }

    /// Toujours au-dessus du clavier à l'écran.
    fn admin_zone(&self) -> Cadre {
        let haut = self.admin.haut;
        cadre(((self.ecran.w as f64 - LARGE) / 2.0).round(), ((self.clavier_haut() - haut) / 2.0).max(8.0).round(), LARGE, haut)
    }

    fn admin_sous(&self, pos: Point<f64, Logical>) -> Option<Bouton> {
        let z = self.admin_zone();
        places(z.size.h).into_iter().find(|(_, c)| c.contains(pos - z.loc)).map(|c| c.0)
    }

    /// Elle est devant tout le reste : elle prend tous les clics. Un clic à côté ne la ferme pas.
    pub fn admin_appuie(&mut self, pos: Point<f64, Logical>) -> bool {
        if !self.admin.ouvert() {
            return false;
        }
        (self.admin.appui, self.admin.dessin, self.sale) = (Some(self.admin_sous(pos)), None, true);
        true
    }

    pub fn admin_relache(&mut self, pos: Point<f64, Logical>) -> bool {
        let Some(appui) = self.admin.appui.take() else { return false };
        if self.admin.ouvert() {
            self.admin.dessin = None;
        }
        match appui.filter(|b| self.admin_sous(pos) == Some(*b)) {
            Some(Bouton::Annule) => self.admin_finit(false),
            Some(Bouton::Autorise) => self.admin_verifie(),
            Some(Bouton::Champ) if self.au_doigt => self.clavier_ouvre(true),
            _ => {}
        }
        true
    }

    // --- À l'écran ---

    pub fn admin_avance(&mut self, dt: f64) -> bool {
        self.admin.vue.avance(dt, 0.002) | self.admin.secoue.avance(dt, 0.2)
    }

    pub fn admin_prepare(&mut self, p: &Pinceau, r: &mut GlesRenderer) {
        let k = self.rapides.couleurs();
        let a = &mut self.admin;
        let Some(q) = a.questions.first().filter(|_| a.dessin.is_none()) else { return };
        let (milieu, pourquoi) = (LARGE / 2.0, lignes(p, &q.pourquoi, 14, LARGE - 2.0 * BORD, 5));
        a.haut = 292.0 + 20.0 * pourquoi.len() as f64;
        let [(_, champ), (_, annule), (_, autorise)] = places(a.haut);
        let mut s = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{LARGE}" height="{}"><circle cx="{milieu}" cy="52" r="28" fill="{}"/>"#, a.haut, hex(k.creux2));
        s += &trait_(CADENAS, milieu - 13.0, 39.0, 26.0, &hex(k.encre), 1.0);
        let mut mots = |x: f64, y: f64, corps: u32, graisse: u32, ancre: &str, encre: u32, t: &str| {
            let _ = write!(s, r#"<text x="{x}" y="{y}" text-anchor="{ancre}" font-size="{corps}" font-weight="{graisse}" fill="{}">{}</text>"#, hex(encre), xml(t));
        };
        mots(milieu, 109.0, 18, 600, "middle", k.encre, "Mot de passe demandé");
        for (i, l) in pourquoi.iter().enumerate() {
            mots(milieu, 134.0 + 20.0 * i as f64, 14, 400, "middle", k.encre2, l);
        }
        mots(milieu, champ.loc.y + 64.0, 13, 600, "middle", k.encre, &a.message);
        let mut fond = |z: Cadre, couleur: u32| {
            let _ = write!(s, r#"<rect x="{}" y="{}" width="{}" height="{}" rx="22" fill="{}"/>"#, z.loc.x, z.loc.y, z.size.w, z.size.h, hex(couleur));
        };
        let (pret, tenu) = (!a.mots.is_empty(), a.appui.flatten());
        fond(champ, k.creux);
        fond(annule, if tenu == Some(Bouton::Annule) { k.creux2 } else { k.creux });
        fond(autorise, if !pret { k.creux } else if tenu == Some(Bouton::Autorise) { 0x1450c4 } else { BLEU });
        for i in 0..a.mots.chars().count().min(22) {
            let _ = write!(s, r#"<circle cx="{}" cy="{}" r="4" fill="{}"/>"#, champ.loc.x + 24.0 + 13.5 * i as f64, champ.loc.y + 22.0, hex(k.encre));
        }
        let mut mots = |x: f64, y: f64, ancre: &str, graisse: u32, encre: &str, t: &str| {
            let _ = write!(s, r#"<text x="{x}" y="{y}" text-anchor="{ancre}" font-size="15" font-weight="{graisse}" fill="{encre}">{}</text>"#, xml(t));
        };
        if !pret {
            let nom = compte(&q.comptes).map_or(String::new(), |c| c.1);
            mots(champ.loc.x + 20.0, champ.loc.y + 27.5, "start", 400, &hex(k.encre2), &if a.verifie { "Vérification…".into() } else { format!("Mot de passe de {nom}") });
        }
        mots(annule.loc.x + annule.size.w / 2.0, annule.loc.y + 27.5, "middle", 600, &hex(k.encre), "Annuler");
        mots(autorise.loc.x + autorise.size.w / 2.0, autorise.loc.y + 27.5, "middle", 600, if pret { "#fff" } else { "#8a94a6" }, "Autoriser");
        s += "</svg>";
        a.dessin = p.svg(r, s.as_bytes(), (LARGE as u32, a.haut as u32));
    }

    pub fn admin_morceaux(&self, p: &Pinceau, m: &mut Vec<Morceau>) {
        let v = self.admin.vue.v;
        let Some(d) = self.admin.dessin.as_ref().filter(|_| v > 0.004) else { return };
        let z = self.admin_zone();
        let (e, alpha) = (0.9 + 0.1 * v, v.clamp(0.0, 1.0));
        let q = cadre(z.loc.x + z.size.w * (1.0 - e) / 2.0 + self.admin.secoue.v, z.loc.y + z.size.h * (1.0 - e) / 2.0, z.size.w * e, z.size.h * e);
        let blanc = crate::dock::c(self.rapides.couleurs().blanc);
        m.push(p.image(d, q.loc, q.size, alpha));
        m.push(p.tuile(q, &Tuile { haut: blanc, bas: blanc, rayon: (28.0 * e) as f32, marge: 50.0, ombre: 0.3, lisere: 0.0 }, alpha));
        m.push(p.tuile(Cadre::from_size(self.ecran.to_f64()), &Tuile::unie([0.02, 0.05, 0.12, 1.0], 0.0), 0.36 * alpha));
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn tout_tient_dans_la_fenetre() {
        for lignes in [1.0, 5.0] {
            let haut = 292.0 + 20.0 * lignes;
            let p = places(haut);
            assert!(p.iter().all(|(_, z)| cadre(0.0, 0.0, LARGE, haut).contains_rect(*z)));
            assert!(p[0].1.loc.y > 134.0 + 20.0 * (lignes - 1.0) && p[1].1.loc.y > p[0].1.loc.y + 70.0 && !p[1].1.overlaps(p[2].1));
        }
    }

    #[test]
    fn la_phrase_de_polkit_est_en_francais() {
        assert_eq!(en_francais("Authentication is needed to run `/usr/bin/id -u' as the super user".into()), "Un programme veut lancer « /usr/bin/id -u » avec tous les droits.");
        assert_eq!(en_francais("Monter la clé".into()), "Monter la clé");
    }

    #[test]
    fn un_compte_a_un_nom() {
        assert_eq!(compte(&[0]).map(|c| c.0).as_deref(), Some("root"));
        assert_eq!(compte(&[]), None);
    }
}
