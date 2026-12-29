//! Le dock : les applis épinglées, leur témoin, et la place que chacune occupe.
use smithay::utils::{Logical, Point, Rectangle, Size};

use crate::{anim::Ressort, dessin::Dessin};

// Les mêmes mesures que le dock actuel (dock.js).
pub const IC: f64 = 54.0;
const ECART: f64 = 11.0;
const HAUT: f64 = 11.0;
const COTE: f64 = 13.0;
const BAS: f64 = 17.0;
const MARGE: f64 = 12.0;
pub const FUITE: f64 = 116.0;

pub struct Appli {
    /// Le nom que l'appli donne à ses fenêtres.
    pub id: &'static str,
    pub commande: &'static str,
    pub couleurs: ([f32; 4], [f32; 4]),
    pub image: Option<Dessin>,
    /// 1 = une fenêtre ouverte, 0 = aucune.
    pub temoin: Ressort,
    /// L'icône est partie avec sa fenêtre : sa place reste vide.
    pub presente: Ressort,
    pub appui: Ressort,
}

const fn c(v: u32) -> [f32; 4] {
    [(v >> 16 & 255) as f32 / 255.0, (v >> 8 & 255) as f32 / 255.0, (v & 255) as f32 / 255.0, 1.0]
}

const LISTE: [(&str, &str, u32, u32); 8] = [
    ("org.gnome.Nautilus", "nautilus --new-window", 0xffc02e, 0xff9d0a),
    ("firefox-esr", "firefox-esr", 0x28c3ff, 0x0b6cf4),
    ("org.teraoctet.Boutique", "teraoctet-boutique", 0x8a6bff, 0x5b34ee),
    ("org.teraoctet.Photos", "teraoctet-photos", 0xffffff, 0xeef3fa),
    ("org.gnome.TextEditor", "gnome-text-editor", 0xff8a4c, 0xf4511e),
    ("org.gnome.Calculator", "gnome-calculator", 0x3a4150, 0x1f242e),
    ("org.gnome.Console", "kgx", 0x2b3344, 0x0f131c),
    ("org.teraoctet.Parametres", "teraoctet-parametres", 0x8d99ad, 0x5b677b),
];

pub struct Dock {
    pub applis: Vec<Appli>,
    /// 0 = sorti, FUITE = caché sous l'écran.
    pub y: Ressort,
    /// La barre sous l'appli qu'on utilise : sa place dans le dock, et si on la voit.
    pub barre: (Ressort, Ressort),
    /// Secondes pendant lesquelles il attend encore, après avoir reçu une fenêtre.
    pub reste: f64,
    pub appuyee: Option<usize>,
    /// La souris l'a rappelé depuis le bas de l'écran.
    pub rappele: bool,
}

impl Dock {
    pub fn new() -> Self {
        let applis = LISTE
            .iter()
            .map(|&(id, commande, haut, bas)| Appli {
                id,
                commande,
                couleurs: (c(haut), c(bas)),
                image: None,
                temoin: Ressort::new(0.0),
                presente: Ressort::new(1.0),
                appui: Ressort::new(1.0),
            })
            .collect();
        Self { applis, y: Ressort::new(0.0), barre: (Ressort::new(0.0), Ressort::new(0.0)), reste: 0.0, appuyee: None, rappele: false }
    }

    pub fn trouve(&self, id: &str) -> Option<usize> {
        self.applis.iter().position(|a| a.id == id)
    }

    pub fn zone(&self, ecran: Size<i32, Logical>) -> Rectangle<f64, Logical> {
        let n = self.applis.len() as f64;
        let (l, h) = (2.0 * COTE + n * IC + (n - 1.0) * ECART, HAUT + IC + BAS);
        Rectangle::new(((ecran.w as f64 - l) / 2.0, ecran.h as f64 - MARGE - h + self.y.v).into(), (l, h).into())
    }

    /// La place de l'icône quand le dock est sorti : c'est là que vont les fenêtres, même s'il est encore en route.
    pub fn place(&self, i: usize, ecran: Size<i32, Logical>) -> Rectangle<f64, Logical> {
        let mut z = self.zone(ecran);
        z.loc.y -= self.y.v;
        Rectangle::new((z.loc.x + COTE + i as f64 * (IC + ECART), z.loc.y + HAUT).into(), (IC, IC).into())
    }

    pub fn sous(&self, p: Point<f64, Logical>, ecran: Size<i32, Logical>) -> Option<Option<usize>> {
        let mut z = self.zone(ecran);
        z.size.h += MARGE;
        z.contains(p).then(|| (0..self.applis.len()).find(|&i| {
            let r = self.place(i, ecran);
            p.x >= r.loc.x - ECART / 2.0 && p.x < r.loc.x + IC + ECART / 2.0
        }))
    }
}
