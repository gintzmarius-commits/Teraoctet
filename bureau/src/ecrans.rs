//! Plusieurs écrans : la barre, le dock et les menus restent sur le premier. Les fenêtres vont de l'un à l'autre.
use std::time::Duration;

use smithay::{
    backend::renderer::gles::GlesRenderer,
    output::Output,
    reexports::calloop::timer::{TimeoutAction, Timer},
    utils::{Logical, Point, Rectangle, Size},
    wayland::fractional_scale::with_fractional_scale,
};

use crate::{
    affichage::Place,
    bus::{Annonce, Demande},
    dessin::{Dessin, Morceau, Pinceau, Tuile},
    etat::{Bureau, BARRE},
};

/// La question « Garder cet affichage ? » : un numéro que les applis n'auront pas.
pub const GARDER: u32 = u32::MAX - 1;

/// Un écran de plus.
pub struct Autre {
    pub sortie: Output,
    /// Où il est, le coin du premier étant à zéro. Et où l'on a choisi de le mettre, tant que le premier n'est pas tourné.
    pub zone: Rectangle<i32, Logical>,
    pub coin: Point<i32, Logical>,
    pub echelle: f64,
    pub fond: Option<Dessin>,
}

/// L'agrandissement qui rend l'interface lisible sur cette dalle : le même calcul que teraoctet-ecran. Sans taille connue, aucun.
pub fn cran((l, h): (f64, f64), (large, haut): (f64, f64)) -> f64 {
    let pouces = large.hypot(haut) / 25.4;
    if pouces < 5.0 {
        return 1.0;
    }
    let fin = l.hypot(h) / pouces;
    let crans: Vec<f64> = (4..13).map(|n| n as f64 / 4.0).filter(|c| l * h / (c * c) >= 800.0 * 480.0).collect();
    let voulu = if pouces < 20.0 { 135.0 } else { 110.0 };
    let ecart = |c: &f64| (fin / c - voulu).abs();
    let Some(mut i) = (0..crans.len()).min_by(|a, b| ecart(&crans[*a]).total_cmp(&ecart(&crans[*b]))) else { return 1.0 };
    while i > 0 && h / crans[i] < 900.0 && fin / crans[i - 1] <= 155.0 {
        i -= 1;
    }
    crans[i]
}

/// Le point de ces zones le plus proche de `p`.
fn proche(zones: impl Iterator<Item = Rectangle<i32, Logical>>, p: Point<f64, Logical>) -> (Point<f64, Logical>, Rectangle<i32, Logical>) {
    let loin = |q: Point<f64, Logical>| (q.x - p.x).hypot(q.y - p.y);
    zones
        .map(|z| {
            let f = z.to_f64();
            ((p.x.clamp(f.loc.x, f.loc.x + (f.size.w - 1.0).max(0.0)), p.y.clamp(f.loc.y, f.loc.y + (f.size.h - 1.0).max(0.0))).into(), z)
        })
        .min_by(|a: &(Point<f64, Logical>, _), b| loin(a.0).total_cmp(&loin(b.0)))
        .unwrap_or((p, Rectangle::default()))
}

/// La fenêtre passe d'une zone à l'autre : au milieu, sans dépasser.
fn au_milieu(t: Size<i32, Logical>, z: Rectangle<i32, Logical>) -> Rectangle<i32, Logical> {
    let t = Size::from((t.w.min(z.size.w), t.h.min(z.size.h)));
    Rectangle::new((z.loc.x + (z.size.w - t.w) / 2, z.loc.y + (z.size.h - t.h) / 2).into(), t)
}

impl Bureau {
    pub fn premier(&self) -> Rectangle<i32, Logical> {
        Rectangle::from_size(self.ecran)
    }

    fn zones(&self) -> impl Iterator<Item = Rectangle<i32, Logical>> + '_ {
        std::iter::once(self.premier()).chain(self.autres.iter().map(|a| a.zone))
    }

    /// La souris ne sort jamais des écrans.
    pub fn dans_les_ecrans(&self, p: Point<f64, Logical>) -> Point<f64, Logical> {
        proche(self.zones(), p).0
    }

    pub fn zone_en(&self, p: Point<f64, Logical>) -> Rectangle<i32, Logical> {
        proche(self.zones(), p).1
    }

    /// L'écran où l'on est : une nouvelle fenêtre s'y ouvre.
    pub fn zone_ici(&self) -> Rectangle<i32, Logical> {
        if self.au_doigt || self.autres.is_empty() {
            return self.premier();
        }
        self.zone_en(self.seat.get_pointer().expect("souris").current_location())
    }

    /// Le milieu d'une fenêtre, si elle est posée quelque part.
    fn milieu(&self, i: usize) -> Option<Point<i32, Logical>> {
        let w = &self.fens[i].window;
        let t = w.geometry().size;
        self.space.element_location(w).map(|coin| coin + Point::from((t.w / 2, t.h / 2)))
    }

    /// L'écran d'une fenêtre : celui où est son milieu. Pas encore ouverte, celui où l'on est.
    pub fn zone_de(&self, i: usize) -> Rectangle<i32, Logical> {
        self.milieu(i).map_or_else(|| self.zone_ici(), |m| self.zone_en(m.to_f64()))
    }

    /// Du dessous vers le dessus.
    pub fn par_ordre(&self) -> Vec<usize> {
        self.space.elements().filter_map(|w| self.de(w)).collect()
    }

    /// La place d'une fenêtre agrandie : sous la barre, là où il y en a une.
    pub fn libre(&self, z: Rectangle<i32, Logical>) -> Rectangle<i32, Logical> {
        let barre = if z.loc == Point::from((0, 0)) { BARRE } else { 0 };
        Rectangle::new((z.loc.x, z.loc.y + barre).into(), (z.size.w, z.size.h - barre).into())
    }

    /// Celle du dessus sur le premier écran : c'est elle qui cache le dock et la barre.
    pub fn dessus_du_premier(&self) -> Option<usize> {
        self.visibles().find(|&i| self.zone_de(i) == self.premier())
    }

    /// Un écran de plus. Loin de tout, tant que `range_ecrans` ne l'a pas mis à sa place.
    pub fn ajoute_ecran(&mut self, sortie: Output) {
        let loin = Point::from((-1_000_000, 0));
        self.autres.push(Autre { sortie, zone: Rectangle::new(loin, (0, 0).into()), coin: loin, echelle: 0.0, fond: None });
    }

    /// Une autre taille pour un écran, ou une autre finesse.
    pub fn change_autre(&mut self, sortie: &Output, taille: Size<i32, Logical>, echelle: f64, fond: Option<Dessin>) {
        if let Some(a) = self.autres.iter_mut().find(|a| &a.sortie == sortie) {
            (a.zone.size, a.echelle, a.fond) = (taille, echelle, fond);
        }
    }

    /// Ce que les écrans montrent maintenant.
    pub fn montre_places(&mut self, places: Vec<Place>) {
        if self.affichage.avant.is_none() {
            self.rapides.notifs.retire(GARDER, 2);
        }
        let zero = places[0].coin;
        for a in &mut self.autres {
            if let Some(p) = places.iter().find(|p| p.dalles[0].0 == a.sortie.name()) {
                a.coin = (p.coin.0 - zero.0, p.coin.1 - zero.1).into();
            }
        }
        self.affichage.places = places;
        self.range_ecrans();
        let a = &self.affichage;
        if let Some(b) = &mut self.rapides.notifs.bus {
            b.montre_ecrans(&a.dalles, &a.places);
        }
    }

    /// Paramètres demande un autre affichage. À garder, il faut dire oui : on ne voit peut-être plus rien.
    pub fn essaie_ecrans(&mut self, places: Vec<Place>, a_garder: bool) {
        let a = &mut self.affichage;
        let pareil = places == a.places;
        let avant = a.avant.take().unwrap_or_else(|| a.places.clone());
        (a.voulues, a.revoir) = (Some(places), true);
        if !a_garder {
            return;
        }
        if pareil {
            return a.garde();
        }
        (a.avant, a.tour) = (Some(avant), a.tour.wrapping_add(1));
        let tour = a.tour;
        self.notifie(Demande::Montre(Annonce {
            id: GARDER,
            titre: "Garder cet affichage ?".into(),
            corps: "Sans réponse, l'ancien revient dans 20 secondes.".into(),
            actions: vec![("garde".into(), "Garder".into()), ("rends".into(), "Revenir".into())],
            urgente: true,
            passagere: true,
            ..Default::default()
        }));
        let _ = self.boucle.insert_source(Timer::from_duration(Duration::from_secs(20)), move |_, _, bureau| {
            if bureau.affichage.tour == tour {
                bureau.tranche(false);
            }
            TimeoutAction::Drop
        });
    }

    pub fn tranche(&mut self, garde: bool) {
        let Some(avant) = self.affichage.avant.take() else { return };
        self.rapides.notifs.retire(GARDER, 2);
        self.rapides.oublie_panneau();
        if garde {
            self.affichage.garde();
        } else {
            (self.affichage.voulues, self.affichage.revoir) = (Some(avant), true);
        }
        println!("affichage {}", if garde { "gardé" } else { "rendu" });
        self.sale = true;
    }

    /// Un écran de moins : ses fenêtres reviennent sur le premier.
    pub fn retire_ecran(&mut self, sortie: &Output) {
        let Some(k) = self.autres.iter().position(|a| &a.sortie == sortie) else { return };
        self.recents_ferme(None);
        let parti = self.autres.remove(k).zone;
        self.space.unmap_output(sortie);
        let (premier, libre) = (self.premier(), self.libre(self.premier()));
        for f in &mut self.fens {
            f.bouge(|p, t| if parti.contains(p) { au_milieu(t, libre).loc } else { p });
        }
        for i in self.par_ordre() {
            if self.milieu(i).is_some_and(|m| parti.contains(m)) {
                let t = self.fens[i].window.geometry().size;
                let but = self.etendue(i, premier).unwrap_or_else(|| au_milieu(t, libre));
                self.pose(i, but);
            }
        }
        // La souris était peut-être là-bas.
        let souris = self.seat.get_pointer().expect("souris");
        souris.set_location(self.dans_les_ecrans(souris.current_location()));
    }

    /// Met une fenêtre à cette place, et le dit à l'appli si sa taille change.
    pub fn pose(&mut self, i: usize, but: Rectangle<i32, Logical>) {
        let window = self.fens[i].window.clone();
        if but.size != window.geometry().size {
            if let Some(t) = window.toplevel() {
                t.with_pending_state(|s| s.size = Some(but.size));
                if t.is_initial_configure_sent() {
                    t.send_pending_configure();
                }
            }
        }
        self.space.map_element(window, but.loc, false);
        if let Some(v) = self.fens[i].vol.as_mut().filter(|v| !v.rentre()) {
            v.vise(but.to_f64());
        }
    }

    /// Chaque écran à sa place. Leurs fenêtres bougent avec eux.
    pub fn range_ecrans(&mut self) {
        self.recents_ferme(None);
        // Le premier a peut-être tourné : ceux qui le touchent suivent son bord.
        let (l, h) = self.affichage.places.first().map_or((0, 0), Place::taille);
        for k in 0..self.autres.len() {
            let (avant, c) = (self.autres[k].zone, self.autres[k].coin);
            let coin = Point::from((if c.x >= l { c.x + self.ecran.w - l } else { c.x }, if c.y >= h { c.y + self.ecran.h - h } else { c.y }));
            if avant.loc != coin {
                for i in self.par_ordre().into_iter().filter(|&i| self.milieu(i).is_some_and(|m| avant.contains(m))).collect::<Vec<_>>() {
                    let window = &self.fens[i].window;
                    let z = Rectangle::new(self.space.element_location(window).unwrap_or_default() - avant.loc + coin, window.geometry().size);
                    self.pose(i, z);
                }
                for f in &mut self.fens {
                    f.bouge(|p, _| if avant.contains(p) { p - avant.loc + coin } else { p });
                }
            }
            let a = &mut self.autres[k];
            a.zone.loc = coin;
            a.sortie.change_current_state(None, None, None, Some(coin));
            self.space.map_output(&a.sortie, coin);
        }
        self.sale = true;
    }

    /// Le premier écran n'est plus le même : tout est à redessiner à sa finesse.
    pub fn oublie_dessins(&mut self) {
        self.oublie_menu();
        self.tiroir.oublie();
        self.clavier.oublie();
        self.rapides.oublie();
        self.menus.oublie();
        self.recents.oublie();
        self.photo.oublie();
        self.partage.oublie();
        self.oublie_barre();
        self.fond = None;
    }

    /// Chaque appli dessine à la finesse de l'écran où elle est.
    pub fn suit_les_ecrans(&mut self) {
        for i in 0..self.fens.len() {
            let z = self.zone_de(i);
            let e = self.autres.iter().find(|a| a.zone == z).map_or(self.agrandi, |a| a.echelle);
            if std::mem::replace(&mut self.fens[i].finesse, e) != e {
                self.fens[i].window.with_surfaces(|_, s| with_fractional_scale(s, |f| f.set_preferred_scale(e)));
            }
        }
    }

    /// Ce que montre un autre écran, de haut en bas.
    pub fn autre_morceaux(&self, r: &mut GlesRenderer, p: &Pinceau, k: usize) -> Vec<Morceau> {
        let (a, mut m) = (&self.autres[k], Vec::new());
        let tout = Rectangle::from_size(a.zone.size).to_f64();
        let coin = a.zone.loc.to_f64();
        let fond = |alpha| match &a.fond {
            Some(f) => p.image(f, (0.0, 0.0).into(), tout.size, alpha),
            None => p.tuile(tout, &Tuile::unie([0.05, 0.1, 0.25, 1.0], 0.0), alpha),
        };
        self.noir_morceau(p, tout.size, &mut m);
        self.souris(r, p, coin, &mut m);
        self.glissee_morceaux(r, p, coin, &mut m);
        // Verrouillé, il ne montre que le fond.
        let vue = self.verrou_vue();
        if vue > 0.0 {
            m.push(fond(vue));
            if self.verrouille() && vue >= 0.999 {
                return m;
            }
        }
        self.recents_morceaux(r, p, coin, &mut m);
        for (n, f) in self.par_ordre().into_iter().rev().map(|i| &self.fens[i]).filter(|f| !self.recents.a(&f.window)).enumerate() {
            if n == 1 {
                self.apercu_morceau(p, coin, &mut m);
            }
            match &f.vol {
                Some(v) if v.t.but == 0.0 || v.t.v < 0.999 => self.vol(r, p, f, v, coin, &mut m),
                Some(v) => {
                    let c = v.cadre();
                    self.posee(r, p, f, Rectangle::new(c.loc - coin, c.size), &mut m);
                }
                None => {
                    let Some(ou) = self.space.element_location(&f.window) else { continue };
                    self.posee(r, p, f, Rectangle::new(ou.to_f64() - coin, f.window.geometry().size.to_f64()), &mut m);
                }
            }
        }
        if self.space.elements().count() < 2 {
            self.apercu_morceau(p, coin, &mut m);
        }
        m.push(fond(1.0));
        m
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn la_souris_passe_d_un_ecran_a_l_autre_sans_sortir() {
        // Le portable, et à sa droite un écran plus haut que lui.
        let zones = [Rectangle::new((0, 0).into(), (1536, 960).into()), Rectangle::new((1536, 0).into(), (1920, 1080).into())];
        let va = |x: f64, y: f64| proche(zones.into_iter(), (x, y).into());
        assert_eq!(va(1600.0, 500.0), ((1600.0, 500.0).into(), zones[1]));
        assert_eq!(va(700.0, 1000.0), ((700.0, 959.0).into(), zones[0]));
        assert_eq!(va(-5.0, 1200.0), ((0.0, 959.0).into(), zones[0]));
        assert_eq!(va(9000.0, 1200.0), ((3455.0, 1079.0).into(), zones[1]));
    }

    #[test]
    fn une_fenetre_trop_grande_tient_dans_l_ecran_qui_reste() {
        let z = Rectangle::new((0, 34).into(), (1536, 926).into());
        assert_eq!(au_milieu((1800, 400).into(), z), Rectangle::new((0, 297).into(), (1536, 400).into()));
        assert_eq!(au_milieu((600, 400).into(), z), Rectangle::new((468, 297).into(), (600, 400).into()));
    }

    #[test]
    fn la_bonne_taille_pour_chaque_ecran() {
        assert_eq!(cran((1920.0, 1080.0), (527.0, 296.0)), 1.0); // 24 pouces
        assert_eq!(cran((1920.0, 1200.0), (263.0, 164.0)), 1.25); // le Lenovo
        assert_eq!(cran((3840.0, 2160.0), (597.0, 336.0)), 1.5); // 27 pouces 4K
        assert_eq!(cran((1920.0, 1080.0), (0.0, 0.0)), 1.0); // un projecteur
    }
}
