//! Les ressorts du bureau actuel (ressorts.js) : chaque valeur garde sa vitesse, donc tout peut changer de direction en route.

/// Réponse en secondes, amortissement. Le caractère « fluide ».
pub type Regle = (f64, f64);
pub const OUVRE: Regle = (0.42, 0.88);
pub const FERME: Regle = (0.44, 0.94);
pub const UI: Regle = (0.38, 0.86);
/// Le dock sort pour accueillir une fenêtre : il doit être là avant elle.
pub const ACCUEIL: Regle = (0.26, 1.0);

#[derive(Clone, Copy, Debug)]
pub struct Ressort {
    pub v: f64,
    pub but: f64,
    pub vitesse: f64,
    k: f64,
    c: f64,
}

impl Ressort {
    pub fn new(v: f64) -> Self {
        let mut r = Self { v, but: v, vitesse: 0.0, k: 0.0, c: 0.0 };
        r.regle(UI);
        r
    }

    fn regle(&mut self, (t, z): Regle) {
        let w = std::f64::consts::TAU / t;
        self.k = w * w;
        self.c = 2.0 * z * w;
    }

    pub fn va(&mut self, but: f64, regle: Regle) {
        self.but = but;
        self.regle(regle);
    }

    /// Avance de `dt` secondes ; dit s'il bouge encore. `fin` : en dessous de cet écart, il est arrivé.
    pub fn avance(&mut self, dt: f64, fin: f64) -> bool {
        let n = (dt / 0.004).ceil().max(1.0);
        let h = dt / n;
        for _ in 0..n as u32 {
            self.vitesse += (-self.k * (self.v - self.but) - self.c * self.vitesse) * h;
            self.v += self.vitesse * h;
        }
        if (self.v - self.but).abs() < fin && self.vitesse.abs() < fin * 20.0 {
            self.v = self.but;
            self.vitesse = 0.0;
            return false;
        }
        true
    }
}

pub fn lisse(v: f64, a: f64, b: f64) -> f64 {
    let v = ((v - a) / (b - a)).clamp(0.0, 1.0);
    v * v * (3.0 - 2.0 * v)
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn un_ressort_arrive_et_s_arrete() {
        let mut r = Ressort::new(0.0);
        r.va(100.0, OUVRE);
        let mut pas = 0;
        while r.avance(1.0 / 60.0, 0.1) {
            pas += 1;
            assert!(pas < 120, "toujours en mouvement après 2 s : {r:?}");
        }
        assert_eq!(r.v, 100.0);
        assert!(pas > 15, "trop brusque : {pas} images");
    }

    #[test]
    fn il_change_de_direction_sans_saut() {
        let mut r = Ressort::new(0.0);
        r.va(100.0, OUVRE);
        for _ in 0..8 {
            r.avance(1.0 / 60.0, 0.1);
        }
        let avant = r.v;
        r.va(0.0, FERME);
        r.avance(1.0 / 240.0, 0.1);
        assert!((r.v - avant).abs() < 4.0, "saut de {avant} à {}", r.v);
    }
}
