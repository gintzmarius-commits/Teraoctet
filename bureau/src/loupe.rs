//! La loupe : tout l'écran grandit autour de la souris, qui reste exactement où elle est. Les réglages sont ceux de Paramètres > Accessibilité.
use smithay::{
    backend::renderer::gles::GlesRenderer,
    utils::{Logical, Physical, Point, Size},
};

use crate::{
    anim::{Ressort, UI},
    dessin::{photographie, Morceau, Pinceau},
    etat::Bureau,
};

/// Autour de `p`, qui ne bouge pas.
fn grossi(x: Point<f64, Logical>, p: Point<f64, Logical>, fois: f64) -> Point<f64, Logical> {
    p + (x - p).upscale(fois)
}

impl Bureau {
    /// Allumée, éteinte, ou plus forte : l'écran y va.
    pub fn loupe_suit(&mut self) {
        self.loupe.va(self.rapides.loupe(), UI);
        self.sale = true;
    }

    // shortcut: seul le premier écran grandit, et un doigt ne déplace pas la vue. À faire si quelqu'un s'en sert sur deux écrans, ou au doigt.
    pub fn loupe_grossit(&mut self, carte: &mut GlesRenderer, p: &Pinceau, taille: Size<i32, Physical>, tout: Vec<Morceau>) -> Vec<Morceau> {
        let fois = self.loupe.v;
        if fois < 1.002 {
            return tout;
        }
        match photographie(carte, &tout, taille, p.e, false) {
            Ok((d, _)) => vec![p.image(&d, grossi((0.0, 0.0).into(), self.sous_la_souris(), fois), d.taille.upscale(fois), 1.0)],
            Err(e) => {
                eprintln!("loupe : {e}");
                tout
            }
        }
    }

    fn sous_la_souris(&self) -> Point<f64, Logical> {
        let p = self.seat.get_pointer().expect("souris").current_location();
        (p.x.clamp(0.0, self.ecran.w as f64), p.y.clamp(0.0, self.ecran.h as f64)).into()
    }

    /// Ce que le doigt touche vraiment, sous la loupe.
    pub fn sous_la_loupe(&self, doigt: Point<f64, Logical>) -> Point<f64, Logical> {
        grossi(doigt, self.sous_la_souris(), 1.0 / self.loupe.v.max(1.0))
    }
}

/// La flèche de GNOME fait 24 : la nôtre grandit avec elle.
pub fn curseur(points: u64) -> f64 {
    if points == 0 { 1.0 } else { (points as f64 / 24.0).clamp(1.0, 4.0) }
}

pub fn eteinte() -> Ressort {
    Ressort::new(1.0)
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn la_souris_ne_bouge_pas_et_le_doigt_retrouve_sa_place() {
        let (p, x) = (Point::from((300.0, 200.0)), Point::from((340.0, 180.0)));
        assert_eq!(grossi(p, p, 2.5), p);
        assert_eq!(grossi(x, p, 2.0), (380.0, 160.0).into());
        assert_eq!(grossi(grossi(x, p, 2.0), p, 0.5), x);
        assert_eq!((curseur(0), curseur(24), curseur(48)), (1.0, 1.0, 2.0));
    }
}
