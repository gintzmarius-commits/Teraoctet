//! Le PC replié en tablette : l'image suit le sens dans lequel on le tient, et les fenêtres retrouvent leur place.
use smithay::{
    backend::input::{AbsolutePositionEvent, InputBackend},
    utils::{Logical, Point, Rectangle, Size, Transform},
};

use crate::{
    anim::{Ressort, ACCUEIL},
    dessin::{Morceau, Pinceau, Tuile},
    etat::{Bureau, BARRE},
    reglages::Cadre,
};

/// Le temps, voile baissé, que les applis se redessinent à leur nouvelle taille.
const POSE: f64 = 0.18;

pub struct Tourne {
    /// Comment on tient le PC, et comment l'image doit être.
    tenu: Transform,
    voulu: Transform,
    fait: Transform,
    /// Le sens choisi dans Paramètres, quand on ne tient pas le PC en tablette.
    pub base: Transform,
    voile: Ressort,
    reste: f64,
}

impl Tourne {
    pub fn new() -> Self {
        Self { tenu: Transform::Normal, voulu: Transform::Normal, fait: Transform::Normal, base: Transform::Normal, voile: Ressort::new(0.0), reste: 0.0 }
    }

    /// Ce que l'écran montre (seul.rs).
    pub fn sens(&self) -> Transform {
        if self.fait == Transform::Normal { self.base } else { self.fait }
    }

    pub fn avance(&mut self, dt: f64) -> bool {
        if self.voulu != self.fait {
            self.voile.va(1.0, (0.18, 1.0));
        }
        let bouge = self.voile.avance(dt, 0.004);
        if self.voulu == self.fait {
            self.reste -= dt;
            if self.reste <= 0.0 {
                self.voile.va(0.0, ACCUEIL);
            }
        } else if self.voile.v > 0.98 {
            (self.fait, self.reste) = (self.voulu, POSE);
        }
        bouge || self.reste > 0.0 || self.voulu != self.fait || self.voile.v != self.voile.but
    }
}

/// Les mots du capteur. Autre chose, « undefined » quand il est à plat : on ne bouge pas.
fn sens(mots: &str) -> Option<Transform> {
    Some(match mots {
        "normal" => Transform::Normal,
        "bottom-up" => Transform::_180,
        "left-up" => Transform::_90,
        "right-up" => Transform::_270,
        _ => return None,
    })
}

/// Le milieu d'une fenêtre reste au même endroit de l'écran, et elle tient dedans.
fn place(p: Point<i32, Logical>, t: Size<i32, Logical>, avant: Size<i32, Logical>, ecran: Size<i32, Logical>) -> Point<i32, Logical> {
    let axe = |p: i32, t: i32, avant: i32, ecran: i32, haut: i32| (((p + t / 2) as f64 * ecran as f64 / avant.max(1) as f64).round() as i32 - t / 2).min(ecran - t).max(haut);
    (axe(p.x, t.w, avant.w, ecran.w, 0), axe(p.y, t.h, avant.h, ecran.h, BARRE)).into()
}

impl Bureau {
    /// Replié, ou de nouveau ouvert.
    pub fn en_tablette(&mut self, oui: bool) {
        if oui == self.clavier.tablette {
            return;
        }
        println!("{}", if oui { "tablette" } else { "portable" });
        self.clavier.tablette = oui;
        self.rapides.tablette = oui;
        self.rapides.oublie_panneau();
        if !oui {
            self.clavier_ouvre(false);
            (self.tourne.tenu, self.tourne.voulu) = (Transform::Normal, Transform::Normal);
        }
        if let Some(s) = &self.systeme {
            s.capteur(oui);
        }
        self.sale = true;
    }

    /// Ce que dit le capteur.
    pub fn penche(&mut self, mots: &str) {
        if let Some(t) = sens(mots).filter(|_| self.clavier.tablette) {
            self.tourne.tenu = t;
            self.suit_le_capteur();
        }
    }

    /// L'image tourne avec la main, sauf si on l'a bloquée.
    pub fn suit_le_capteur(&mut self) {
        let t = self.tourne.tenu;
        if self.clavier.tablette && !self.rapides.fixe() && t != self.tourne.voulu {
            println!("écran tourné : {t:?}");
            self.tourne.voulu = t;
            self.sale = true;
        }
    }

    /// Un point de la dalle, là où il est sur l'écran tourné.
    pub fn sur_ecran<B: InputBackend>(&self, e: &impl AbsolutePositionEvent<B>) -> Point<f64, Logical> {
        let t = self.tourne.sens();
        let dalle = t.invert().transform_size(self.ecran);
        t.transform_point_in(e.position_transformed(dalle), &dalle.to_f64())
    }

    /// Pareil pour un doigt ou le stylet : la dalle du PC, même quand un autre écran est devenu le premier.
    pub fn sur_la_dalle<B: InputBackend>(&self, e: &impl AbsolutePositionEvent<B>) -> Point<f64, Logical> {
        let interne = self.affichage.dalles.iter().find(|d| d.interne).and_then(|d| self.autres.iter().find(|a| a.sortie.name() == d.nom));
        let Some(a) = interne else { return self.sur_ecran(e) };
        let t = a.sortie.current_transform();
        let dalle = t.invert().transform_size(a.zone.size);
        t.transform_point_in(e.position_transformed(dalle), &dalle.to_f64()) + a.zone.loc.to_f64()
    }

    /// L'écran a une nouvelle taille.
    pub fn change_ecran(&mut self, ecran: Size<i32, Logical>) {
        self.recents_ferme(None);
        self.menus_ferme();
        let siennes: Vec<usize> = self.par_ordre().into_iter().filter(|&i| self.zone_de(i) == self.premier()).collect();
        let avant = std::mem::replace(&mut self.ecran, ecran);
        self.dock.mesure(ecran);
        self.rapides.oublie_panneau();
        self.clavier.oublie();
        let libre = self.libre(self.premier());
        for f in &mut self.fens {
            f.bouge(|p, t| if Rectangle::from_size(avant).contains(p) { place(p, t, avant, ecran) } else { p });
        }
        for i in siennes {
            let (f, window) = (&self.fens[i], self.fens[i].window.clone());
            let taille = window.geometry().size;
            let coin = self.space.element_location(&window).unwrap_or_default();
            let z = if f.plein {
                Rectangle::from_size(ecran)
            } else if f.agrandie {
                libre
            } else {
                let t = Size::from((taille.w.min(libre.size.w), taille.h.min(libre.size.h)));
                Rectangle::new(place(coin, t, avant, ecran), t)
            };
            self.pose(i, z);
        }
        self.range_ecrans();
    }

    pub fn tourne_morceau(&self, p: &Pinceau, m: &mut Vec<Morceau>) {
        if self.tourne.voile.v > 0.004 {
            m.push(p.tuile(Cadre::from_size(self.ecran.to_f64()), &Tuile::unie([0.02, 0.05, 0.12, 1.0], 0.0), self.tourne.voile.v.clamp(0.0, 1.0)));
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn une_fenetre_reste_a_sa_place_et_dans_l_ecran() {
        let (large, haut) = (Size::from((1536, 960)), Size::from((960, 1536)));
        // Au milieu, elle y reste.
        assert_eq!(place((468, 330).into(), (600, 300).into(), large, haut), (180, 618).into());
        // Au bord, elle ne dépasse pas ; trop large, elle part du bord gauche.
        assert_eq!(place((1236, 34).into(), (300, 300).into(), large, haut), (660, 144).into());
        assert_eq!(place((100, 34).into(), (1200, 200).into(), large, haut).x, 0);
    }

    #[test]
    fn le_voile_se_baisse_tourne_et_se_leve() {
        let mut t = Tourne::new();
        assert!(!t.avance(0.016));
        t.voulu = Transform::_90;
        let mut n = 0;
        while t.avance(0.016) {
            n += 1;
            assert!(n < 200, "il s'arrête");
        }
        assert_eq!((t.fait, t.voile.v), (Transform::_90, 0.0));
    }
}
