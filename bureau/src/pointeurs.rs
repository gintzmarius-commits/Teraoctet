//! La souris et le pavé tactile, comme choisis dans Paramètres : vitesse, sens du défilement, main gauche, toucher pour cliquer.
use smithay::reexports::input::{AccelProfile, ClickMethod, Device, DeviceCapability, ScrollMethod};

use crate::{etat::Bureau, repos::dans};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct Pointeur {
    vitesse: f64,
    naturel: bool,
    gaucher: bool,
    /// Le pointeur avance d'autant que la main, sans accélérer.
    plat: bool,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Pointeurs {
    souris: Pointeur,
    pave: Pointeur,
    /// Toucher pour cliquer.
    tape: bool,
    /// On écrit : la paume ne bouge plus la flèche.
    paume: bool,
    defile: Option<ScrollMethod>,
    clic: Option<ClickMethod>,
}

impl Pointeurs {
    /// Les réponses de « gsettings list-recursively », pour la souris puis pour le pavé tactile.
    pub fn lis(souris: &str, pave: &str) -> Self {
        let oui = |tout, cle| dans(tout, cle) == "true";
        let un = |tout, gaucher| Pointeur { vitesse: dans(tout, "speed").parse::<f64>().unwrap_or(0.0).clamp(-1.0, 1.0), naturel: oui(tout, "natural-scroll"), gaucher, plat: dans(tout, "accel-profile") == "'flat'" };
        let main = oui(souris, "left-handed");
        Self {
            souris: un(souris, main),
            pave: un(pave, if dans(pave, "left-handed") == "'mouse'" { main } else { dans(pave, "left-handed") == "'left'" }),
            tape: oui(pave, "tap-to-click"),
            paume: oui(pave, "disable-while-typing"),
            defile: match (oui(pave, "two-finger-scrolling-enabled"), oui(pave, "edge-scrolling-enabled")) {
                (true, _) => Some(ScrollMethod::TwoFinger),
                (false, true) => Some(ScrollMethod::Edge),
                (false, false) => Some(ScrollMethod::NoScroll),
            },
            clic: match dans(pave, "click-method") {
                "'areas'" => Some(ClickMethod::ButtonAreas),
                "'fingers'" => Some(ClickMethod::Clickfinger),
                _ => None,
            },
        }
    }

    /// Ce qu'un appareil refuse, il ne sait pas le faire : il garde sa façon à lui.
    fn accorde(&self, d: &mut Device) {
        if !d.has_capability(DeviceCapability::Pointer) {
            return;
        }
        let pave = d.config_tap_finger_count() > 0;
        let p = if pave { &self.pave } else { &self.souris };
        let _ = d.config_accel_set_profile(if p.plat { AccelProfile::Flat } else { AccelProfile::Adaptive });
        let _ = d.config_accel_set_speed(p.vitesse);
        let _ = d.config_scroll_set_natural_scroll_enabled(p.naturel);
        let _ = d.config_left_handed_set(p.gaucher);
        if pave {
            let _ = d.config_tap_set_enabled(self.tape);
            let _ = d.config_dwt_set_enabled(self.paume);
            if let Some(m) = self.defile {
                let _ = d.config_scroll_set_method(m);
            }
            if let Some(m) = self.clic.or(d.config_click_default_method()) {
                let _ = d.config_click_set_method(m);
            }
        }
    }
}

impl Bureau {
    pub fn appareil(&mut self, mut d: Device, la: bool) {
        self.appareils.retain(|a| *a != d);
        if la {
            self.rapides.pointeurs().accorde(&mut d);
            self.appareils.push(d);
        }
    }

    /// Un réglage a pu changer.
    pub fn accorde(&mut self) {
        let p = self.rapides.pointeurs();
        for d in &mut self.appareils {
            p.accorde(d);
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn les_reglages_de_gnome_se_lisent() {
        let souris = "org.gnome.desktop.peripherals.mouse left-handed true\norg.gnome.desktop.peripherals.mouse speed 0.25\norg.gnome.desktop.peripherals.mouse accel-profile 'flat'\n";
        let pave = "org.gnome.desktop.peripherals.touchpad left-handed 'mouse'\norg.gnome.desktop.peripherals.touchpad tap-to-click true\norg.gnome.desktop.peripherals.touchpad edge-scrolling-enabled true\norg.gnome.desktop.peripherals.touchpad click-method 'fingers'\n";
        let p = Pointeurs::lis(souris, pave);
        assert_eq!(p.souris, Pointeur { vitesse: 0.25, naturel: false, gaucher: true, plat: true });
        assert!(p.pave.gaucher && p.tape && !p.paume);
        assert_eq!((p.defile, p.clic), (Some(ScrollMethod::Edge), Some(ClickMethod::Clickfinger)));
    }
}
