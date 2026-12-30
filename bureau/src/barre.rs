//! La barre du haut, à gauche : le T, l'appli en cours, et le bouton qui montre toutes les fenêtres.
use smithay::{
    backend::renderer::gles::GlesRenderer,
    utils::{Logical, Point},
};

use crate::{
    anim::{Ressort, UI},
    dessin::{largeur, xml, Dessin, Morceau, Pinceau, Tuile},
    dock::c,
    etat::{Bureau, BARRE},
    notifs::tient,
    reglages::{cadre, hex, trait_, Cadre},
};

const T: &str = "M3.200 2.200h9.600a1.500 1.500 0 0 1 0 3H9.500v7.300a1.500 1.500 0 0 1-3 0V5.200H3.200a1.500 1.500 0 0 1 0-3z";
const FENETRES: &str = "M4.500 8.500h9A1.500 1.500 0 0 1 15 10v8a1.500 1.500 0 0 1-1.500 1.500h-9A1.500 1.500 0 0 1 3 18v-8a1.500 1.500 0 0 1 1.500-1.500zM8.500 5h11A1.500 1.500 0 0 1 21 6.500V16";
/// Depuis le bord gauche, la largeur d'un bouton, et l'air autour du nom.
const COIN: Point<f64, Logical> = Point::new(8.0, 4.0);
const BOUTON: (f64, f64) = (36.0, 26.0);
const AIR: f64 = 6.0;

pub struct Barre {
    /// L'appli en cours, et la place que prend son nom.
    nom: String,
    large: f64,
    dessin: Option<Dessin>,
    /// Blanche au-dessus d'une fenêtre agrandie, transparente sinon.
    fond: Ressort,
}

impl Barre {
    pub fn new() -> Self {
        Self { nom: String::new(), large: 0.0, dessin: None, fond: Ressort::new(0.0) }
    }
}

/// Là où commencent les pastilles (partage.rs).
fn apres(b: &[Cadre; 2]) -> f64 {
    b[1].loc.x + BOUTON.0 + 10.0
}

impl Bureau {
    /// Le T, puis « toutes les fenêtres ». Rien sous une appli en plein écran.
    fn barre_boutons(&self) -> Option<[Cadre; 2]> {
        let bouton = |x: f64| cadre(x, COIN.y, BOUTON.0, BOUTON.1);
        (!self.en_plein_ecran()).then(|| [bouton(COIN.x), bouton(COIN.x + BOUTON.0 + 2.0 * AIR + self.barre.large)])
    }

    pub fn barre_sous(&self, pos: Point<f64, Logical>) -> bool {
        self.barre_boutons().is_some_and(|b| b.iter().any(|z| z.contains(pos)) || self.pastille_sous(&b, pos).is_some()) || self.signet_sous(pos).is_some()
    }

    fn pastille_sous(&self, b: &[Cadre; 2], pos: Point<f64, Logical>) -> Option<usize> {
        self.pastilles(apres(b)).iter().position(|z| z.contains(pos))
    }

    pub fn barre_appuie(&mut self, pos: Point<f64, Logical>) -> bool {
        let Some(b) = self.barre_boutons() else { return false };
        self.signet_tenu = self.signet_sous(pos);
        if self.signet_tenu.is_some() {
            return true;
        }
        if let Some(i) = self.pastille_sous(&b, pos) {
            self.pastille_appuie(i);
            return true;
        }
        let [t, fenetres] = b;
        if t.contains(pos) {
            self.recents_ferme(None);
            self.tiroir_ouvre(false);
            self.menu_du_t((t.loc.x, t.loc.y + BOUTON.1 + 8.0).into(), pos);
        } else if fenetres.contains(pos) {
            if self.recents.ouvert() {
                self.recents_ferme(None);
            } else {
                self.recents_ouvre();
            }
        }
        t.contains(pos) || fenetres.contains(pos)
    }

    /// Ce qui s'écrit dans la barre change de couleur avec elle.
    pub fn oublie_barre(&mut self) {
        (self.barre.dessin, self.heure, self.sortie, self.clavier.bouton) = (None, None, None, None);
        self.rapides.oublie_signes();
        self.signets_oublie();
    }

    /// `active` : l'appli en cours. `agrandie` : sa fenêtre touche la barre.
    pub fn barre_avance(&mut self, dt: f64, active: Option<usize>, agrandie: bool) -> bool {
        let nom = active.map_or("Bureau", |k| self.dock.applis[k].fiche.nom.as_str());
        if nom != self.barre.nom {
            self.barre.nom = nom.to_string();
            self.barre.dessin = None;
        }
        if agrandie != self.rapides.claire {
            self.rapides.claire = agrandie;
            self.barre.fond.va(agrandie as u8 as f64, UI);
            self.oublie_barre();
        }
        self.barre.fond.avance(dt, 0.004)
    }

    pub fn barre_prepare(&mut self, p: &Pinceau, r: &mut GlesRenderer) {
        let encre = self.rapides.encre_barre();
        if self.session.is_some() && self.sortie.is_none() {
            self.sortie = p.texte(r, "Quitter l'essai", 13, encre);
        }
        if self.barre.dessin.is_some() {
            return;
        }
        let (encre, nom) = (hex(encre), tient(&p.options, &self.barre.nom, 15, 600, 240.0));
        let (l, x) = (largeur(&p.options, &nom, 15, 600).ceil(), BOUTON.0 + AIR);
        let tout = x + l + AIR + BOUTON.0;
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{tout}" height="26"><path transform="translate(9 4) scale(1.125)" d="{T}" fill="{encre}"/><text x="{x}" y="17" font-size="15" font-weight="600" fill="{encre}">{}</text>{}</svg>"#,
            xml(&nom),
            trait_(FENETRES, tout - 27.0, 4.0, 18.0, &encre, 1.0)
        );
        self.barre.large = l;
        self.barre.dessin = p.svg(r, svg.as_bytes(), (tout as u32, 26));
    }

    /// Derrière un bouton de la barre dont le panneau est ouvert.
    pub fn voile_barre(&self, p: &Pinceau, z: Cadre, v: f64) -> Morceau {
        let v = v.clamp(0.0, 1.0);
        if self.rapides.claire {
            p.tuile(z, &Tuile::unie(c(self.rapides.couleurs().creux2), 13.0), v)
        } else {
            p.tuile(z, &Tuile::unie([1.0; 4], 13.0), 0.24 * v)
        }
    }

    pub fn barre_morceaux(&self, p: &Pinceau, m: &mut Vec<Morceau>) {
        let Some(b) = self.barre_boutons() else { return };
        self.pastilles_morceaux(p, apres(&b), m);
        self.signets_morceaux(p, m);
        let [t, fenetres] = b;
        if let Some(d) = &self.barre.dessin {
            m.push(p.image(d, COIN, d.taille, 1.0));
        }
        if let (Some(z), Some(s)) = (self.zone_sortie(), &self.sortie) {
            let (fond, v) = if self.rapides.claire { (c(self.rapides.couleurs().creux2), 1.0_f64) } else { ([1.0; 4], 0.22) };
            m.push(p.image(s, (z.loc.x + 12.0, z.loc.y + (z.size.h - s.taille.h) / 2.0).into(), s.taille, 1.0));
            m.push(p.tuile(z, &Tuile::unie(fond, 12.0), (if self.sortie_appuyee { 1.6 * v } else { v }).min(1.0)));
        }
        for (z, v) in [(t, self.menus.vue_du_t()), (fenetres, self.recents.ouvert() as u8 as f64)] {
            if v > 0.01 {
                m.push(self.voile_barre(p, z, v));
            }
        }
        if self.barre.fond.v > 0.004 {
            let blanc = c(self.rapides.couleurs().blanc);
            m.push(p.tuile(cadre(0.0, 0.0, self.ecran.w as f64, BARRE as f64), &Tuile::unie(blanc, 0.0), self.barre.fond.v.clamp(0.0, 1.0)));
        }
    }
}
