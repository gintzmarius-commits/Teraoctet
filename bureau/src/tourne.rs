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
    voulu: Transform,
    /// Ce que l'écran montre (seul.rs).
    pub fait: Transform,
    voile: Ressort,
    reste: f64,
}

impl Tourne {
    pub fn new() -> Self {
        Self { voulu: Transform::Normal, fait: Transform::Normal, voile: Ressort::new(0.0), reste: 0.0 }
    }

    pub fn avance(&mut self, dt: f64) -> bool {
        if self.voulu != self.fait {
            self.voile.va(1.0, (0.18, 1.0));
        }
        let bouge = self.voile.avance(dt, 0.004);
        if self.voulu != self.fait && self.voile.v > 0.98 {
            (self.fait, self.reste) = (self.voulu, POSE);
        } else if self.reste > 0.0 {
            self.reste -= dt;
        } else if self.voulu == self.fait {
            self.voile.va(0.0, ACCUEIL);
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
    let axe = |p: i32, t: i32, avant: i32, ecran: i32, haut: i32| ((p + t / 2) * ecran / avant.max(1) - t / 2).min(ecran - t).max(haut);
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
        if !oui {
            self.clavier_ouvre(false);
            self.tourne.voulu = Transform::Normal;
        }
        if let Some(s) = &self.systeme {
            s.capteur(oui);
        }
        self.sale = true;
    }

    /// Ce que dit le capteur.
    pub fn penche(&mut self, mots: &str) {
        if let Some(t) = sens(mots).filter(|t| self.clavier.tablette && *t != self.tourne.voulu) {
            println!("écran tourné : {mots}");
            self.tourne.voulu = t;
            self.sale = true;
        }
    }

    /// Un point de la dalle, là où il est sur l'écran tourné.
    pub fn sur_ecran<B: InputBackend>(&self, e: &impl AbsolutePositionEvent<B>) -> Point<f64, Logical> {
        let t = self.tourne.fait;
        let dalle = t.invert().transform_size(self.ecran);
        t.transform_point_in(e.position_transformed(dalle), &dalle.to_f64())
    }

    /// L'écran a une nouvelle taille.
    pub fn change_ecran(&mut self, ecran: Size<i32, Logical>) {
        let avant = std::mem::replace(&mut self.ecran, ecran);
        self.dock.mesure(ecran);
        self.rapides.oublie_panneau();
        self.clavier.oublie();
        let libre = self.libre();
        for f in &mut self.fens {
            f.bouge(|p, t| place(p, t, avant, ecran));
        }
        // Dans l'ordre : celle du dessus reste dessus.
        let ordre: Vec<usize> = self.space.elements().filter_map(|w| self.de(w)).collect();
        for i in ordre {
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
            if z.size != taille {
                if let Some(t) = window.toplevel() {
                    t.with_pending_state(|s| s.size = Some(z.size));
                    if t.is_initial_configure_sent() {
                        t.send_pending_configure();
                    }
                }
            }
            self.space.map_element(window, z.loc, false);
            if let Some(v) = self.fens[i].vol.as_mut().filter(|v| !v.rentre()) {
                v.vise(z.to_f64());
            }
        }
        self.sale = true;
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
