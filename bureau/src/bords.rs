//! Une fenêtre tirée contre un bord de l'écran : à gauche ou à droite, elle en prend la moitié ; en haut, elle s'agrandit.
//! Les mêmes gestes au clavier, comme avant : Super et les flèches, Super+H, Super+D, Alt+F4.
use smithay::{
    desktop::Window,
    input::keyboard::{keysyms, Keysym},
    utils::{Logical, Point, Rectangle},
    wayland::{compositor::with_states, shell::xdg::SurfaceCachedState},
};

use crate::{
    anim::UI,
    dessin::{Morceau, Pinceau, Tuile},
    dock::c,
    etat::{Bureau, Etat, Vol},
    reglages::BLEU,
};

/// La main touche le bord, à quelques points près.
const PRES: f64 = 6.0;
/// L'air autour d'une moitié d'écran.
const AIR: i32 = 8;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bord {
    Haut,
    Gauche,
    Droite,
}

/// Où la fenêtre ira si on la lâche maintenant.
#[derive(Default)]
pub struct Apercu {
    bord: Option<Bord>,
    vol: Option<Vol>,
}

impl Apercu {
    pub fn avance(&mut self, dt: f64) -> bool {
        let Some(v) = &mut self.vol else { return false };
        let bouge = v.avance(dt);
        if !bouge && v.rentre() {
            self.vol = None;
        }
        bouge
    }
}

fn touche(p: Point<f64, Logical>, z: Rectangle<i32, Logical>) -> Option<Bord> {
    let z = z.to_f64();
    if p.y < z.loc.y + PRES {
        Some(Bord::Haut)
    } else if p.x < z.loc.x + PRES {
        Some(Bord::Gauche)
    } else if p.x > z.loc.x + z.size.w - PRES {
        Some(Bord::Droite)
    } else {
        None
    }
}

/// La moitié d'un écran. Une appli qui ne sait pas être si étroite prend un peu plus, sans sortir.
fn moitie(libre: Rectangle<i32, Logical>, droite: bool, mini: i32) -> Rectangle<i32, Logical> {
    let l = ((libre.size.w - 3 * AIR) / 2).max(mini).min(libre.size.w - 2 * AIR);
    let x = libre.loc.x + if droite { libre.size.w - l - AIR } else { AIR };
    Rectangle::new((x, libre.loc.y + AIR).into(), (l, libre.size.h - 2 * AIR).into())
}

impl Bureau {
    /// Contre ce bord de l'écran `z`.
    fn au_bord(&self, i: usize, z: Rectangle<i32, Logical>, b: Bord) -> Rectangle<i32, Logical> {
        if b == Bord::Haut {
            return self.libre(z);
        }
        let mini = self.fens[i].window.toplevel().map_or(0, |t| with_states(t.wl_surface(), |s| s.cached_state.get::<SurfaceCachedState>().current().min_size.w));
        moitie(self.libre(z), b == Bord::Droite, mini)
    }

    /// La place d'une fenêtre qui remplit l'écran `z`, ou sa moitié. `None` : elle a sa taille à elle.
    pub fn etendue(&self, i: usize, z: Rectangle<i32, Logical>) -> Option<Rectangle<i32, Logical>> {
        let f = &self.fens[i];
        if f.plein { Some(z) } else { f.cote.or(f.agrandie.then_some(Bord::Haut)).map(|b| self.au_bord(i, z, b)) }
    }

    /// On tire la fenêtre : près d'un bord, sa future place apparaît.
    pub fn tire_au_bord(&mut self, window: &Window, main: Point<f64, Logical>) {
        let z = self.zone_en(main);
        let bord = touche(main, z);
        let Some(i) = self.de(window).filter(|_| bord != self.apercu.bord) else { return };
        self.apercu.bord = bord;
        let ici = self.but(i);
        let but = bord.map(|b| self.au_bord(i, z, b).to_f64());
        self.apercu.vol.get_or_insert_with(|| Vol::new(ici, 0.0)).va(but.unwrap_or(ici), but.is_some() as u8 as f64, UI);
        self.sale = true;
    }

    /// On la lâche. `avant` : le coin où elle était, pour qu'elle y revienne un jour.
    pub fn lache_au_bord(&mut self, window: &Window, main: Point<f64, Logical>, avant: Point<i32, Logical>) {
        self.apercu.vol = None;
        let Some((b, i)) = self.apercu.bord.take().zip(self.de(window)) else { return };
        // La taille demandée : une fenêtre qu'on vient de décrocher ne l'a peut-être pas encore prise.
        let taille = window.toplevel().and_then(|t| t.with_pending_state(|s| s.size)).unwrap_or_else(|| window.geometry().size);
        self.etend(i, self.zone_en(main), b == Bord::Haut, false, (b != Bord::Haut).then_some(b));
        self.fens[i].avant = Some(Rectangle::new(avant, taille));
    }

    /// `ecran` : le coin de l'écran qu'on dessine.
    pub fn apercu_morceau(&self, p: &Pinceau, ecran: Point<f64, Logical>, m: &mut Vec<Morceau>) {
        let Some(v) = &self.apercu.vol else { return };
        let (cadre, bleu) = (v.cadre(), c(BLEU));
        m.push(p.tuile(Rectangle::new(cadre.loc - ecran, cadre.size), &Tuile { haut: bleu, bas: bleu, rayon: 22.0, marge: 0.0, ombre: 0.0, lisere: 1.0 }, 0.3 * v.t.v.clamp(0.0, 1.0)));
    }

    pub fn fenetre_touche(&mut self, sym: Keysym) {
        if matches!(sym.raw(), keysyms::KEY_d | keysyms::KEY_D) {
            return self.montre_bureau();
        }
        let Some(i) = self.dessus().filter(|&i| self.fens[i].etat == Etat::Posee) else { return };
        let (f, z) = (&self.fens[i], self.zone_de(i));
        let (plein, remplit, cote) = (f.plein, f.remplit(), f.cote);
        match sym.raw() {
            keysyms::KEY_F4 => self.demande_fermer(i),
            keysyms::KEY_h | keysyms::KEY_H => self.reduit(i),
            // En plein écran, l'appli est maîtresse chez elle.
            _ if plein => {}
            keysyms::KEY_Up => self.etend(i, z, true, false, None),
            keysyms::KEY_Down if remplit => self.etend(i, z, false, false, None),
            keysyms::KEY_Down => self.reduit(i),
            brut => {
                let c = if brut == keysyms::KEY_Left { Bord::Gauche } else { Bord::Droite };
                self.etend(i, z, false, false, (cote != Some(c)).then_some(c));
            }
        }
    }

    /// Super+D : toutes les fenêtres s'écartent, et reviennent.
    fn montre_bureau(&mut self) {
        let posees: Vec<usize> = self.par_ordre().into_iter().filter(|&i| self.fens[i].etat == Etat::Posee && !self.fens[i].vol.as_ref().is_some_and(Vol::rentre)).collect();
        if posees.is_empty() {
            for w in std::mem::take(&mut self.ecartees) {
                if let Some(i) = self.de(&w).filter(|&i| self.fens[i].etat == Etat::Cachee) {
                    self.ressort(i);
                }
            }
            return;
        }
        self.ecartees = posees.iter().map(|&i| self.fens[i].window.clone()).collect();
        for i in posees {
            self.reduit(i);
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn chaque_bord_a_sa_place() {
        let z = Rectangle::new((1536, 0).into(), (1920, 1080).into());
        assert_eq!(touche((1540.0, 500.0).into(), z), Some(Bord::Gauche));
        assert_eq!(touche((3455.0, 500.0).into(), z), Some(Bord::Droite));
        assert_eq!(touche((3455.0, 2.0).into(), z), Some(Bord::Haut));
        assert_eq!(touche((2000.0, 1079.0).into(), z), None);
    }

    #[test]
    fn deux_moities_ne_se_touchent_pas_et_ne_sortent_pas() {
        let libre = Rectangle::new((0, 34).into(), (1536, 926).into());
        let (g, d) = (moitie(libre, false, 0), moitie(libre, true, 0));
        assert_eq!((g.loc.x, g.size.w, d.loc.x - g.size.w - g.loc.x, d.loc.x + d.size.w), (8, 756, 8, 1528));
        let large = moitie(libre, true, 860);
        assert_eq!((large.size.w, large.loc.x + large.size.w), (860, 1528));
    }
}
