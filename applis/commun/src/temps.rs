//! L'heure qu'il est ici. L'outil « arc » se sert de ce meme fichier.
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    pub annee: i32,
    /// 0 : janvier.
    pub mois: u32,
    pub jour: u32,
    /// 0 : lundi.
    pub semaine: u32,
    pub heure: u32,
    pub minute: u32,
    pub seconde: u32,
}

/// En secondes depuis 1970.
pub fn maintenant() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

fn local(t: i64) -> libc::tm {
    // SAFETY : localtime_r remplit la structure qu'on lui donne, et rien d'autre.
    unsafe {
        let mut tm = std::mem::zeroed();
        libc::tzset(); // le fuseau a pu changer
        libc::localtime_r(&t, &mut tm);
        tm
    }
}

pub fn moment(t: i64) -> Moment {
    let m = local(t);
    Moment { annee: m.tm_year + 1900, mois: m.tm_mon as u32, jour: m.tm_mday as u32, semaine: (m.tm_wday as u32 + 6) % 7, heure: m.tm_hour as u32, minute: m.tm_min as u32, seconde: m.tm_sec as u32 }
}

/// La prochaine fois qu'il sera cette heure-la, apres `t`. `jours` : un bit par jour, lundi en premier ; 0 : n'importe lequel.
pub fn prochain(t: i64, heure: u32, minute: u32, jours: u8) -> i64 {
    for n in 0..=8 {
        let mut m = local(t);
        m.tm_mday += n;
        (m.tm_hour, m.tm_min, m.tm_sec, m.tm_isdst) = (heure as i32, minute as i32, 0, -1);
        // SAFETY : mktime lit et corrige la structure. Il compte lui-meme l'heure d'ete.
        let q = unsafe { libc::mktime(&mut m) };
        if q > t && (jours == 0 || jours >> ((m.tm_wday + 6) % 7) & 1 == 1) {
            return q;
        }
    }
    t + 86400
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn prochaine_heure() {
        let t = 1_767_100_000; // un mardi
        let m = moment(t);
        let q = prochain(t, m.heure, m.minute, 0);
        assert!(q > t && q <= t + 90_000, "la meme minute est deja passee : demain");
        for j in 0..7 {
            let q = moment(prochain(t, 7, 5, 1 << j));
            assert_eq!((q.semaine, q.heure, q.minute, q.seconde), (j, 7, 5, 0));
        }
        let q = prochain(t, 23, 59, 0b1111111);
        assert!(q - t <= 86400);
    }
}
