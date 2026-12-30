//! Les alarmes. L'appli les confie au systeme, qui les fait sonner meme si elle est en pause ou fermee (arc/src/reveils.rs).
//! Une ligne par alarme : « numero <tab> quand <tab> titre ». Quand : des secondes depuis 1970, ou « 07:30 12345 » (lundi a vendredi).
use crate::temps;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Quand {
    Le(i64),
    /// Un bit par jour, lundi en premier.
    Chaque { heure: u32, minute: u32, jours: u8 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reveil {
    pub id: String,
    pub quand: Quand,
    pub titre: String,
}

impl Quand {
    /// La premiere fois apres `t`.
    pub fn apres(&self, t: i64) -> Option<i64> {
        match *self {
            Quand::Le(q) => (q > t).then_some(q),
            Quand::Chaque { heure, minute, jours } => Some(temps::prochain(t, heure, minute, jours)),
        }
    }

    fn lis(t: &str) -> Option<Quand> {
        let Some((h, j)) = t.split_once(' ') else { return t.parse().ok().map(Quand::Le) };
        let (h, m) = h.split_once(':')?;
        let (heure, minute) = (h.parse().ok().filter(|h| *h < 24)?, m.parse().ok().filter(|m| *m < 60)?);
        let mut jours = 0;
        for c in j.chars() {
            jours |= 1 << c.to_digit(8).filter(|d| (1..=7).contains(d))? - 1;
        }
        (jours != 0).then_some(Quand::Chaque { heure, minute, jours })
    }
}

/// Une ligne abimee est ignoree : elle ne fait pas perdre les autres.
pub fn lis(texte: &str) -> Vec<Reveil> {
    texte
        .lines()
        .filter_map(|l| {
            let mut m = l.splitn(3, '\t');
            Some(Reveil { id: m.next()?.into(), quand: Quand::lis(m.next()?)?, titre: m.next().unwrap_or("").into() })
        })
        .collect()
}

pub fn texte(l: &[Reveil]) -> String {
    let propre = |t: &str| t.replace(|c: char| c.is_control(), " ");
    l.iter()
        .map(|r| {
            let quand = match r.quand {
                Quand::Le(q) => q.to_string(),
                Quand::Chaque { heure, minute, jours } => format!("{heure:02}:{minute:02} {}", (0..7).filter(|j| jours >> j & 1 == 1).map(|j| char::from(b'1' + j)).collect::<String>()),
            };
            format!("{}\t{quand}\t{}\n", propre(&r.id), propre(&r.titre))
        })
        .collect()
}

/// La permission « alarmes » a ete refusee, ou l'appli tourne hors de son enclos.
pub fn permis() -> bool {
    std::env::var_os("ARC_REVEILS").is_some()
}

/// Remplace toutes les alarmes de l'appli.
pub fn confie(l: &[Reveil]) -> std::io::Result<()> {
    let Some(f) = std::env::var_os("ARC_REVEILS") else { return Ok(()) };
    std::fs::write(f, texte(l))
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn aller_retour() {
        let l = vec![
            Reveil { id: "1".into(), quand: Quand::Le(1_767_100_000), titre: "Pâtes".into() },
            Reveil { id: "2".into(), quand: Quand::Chaque { heure: 7, minute: 30, jours: 0b0011111 }, titre: String::new() },
        ];
        assert_eq!(texte(&l), "1\t1767100000\tPâtes\n2\t07:30 12345\t\n");
        assert_eq!(lis(&texte(&l)), l);
        assert_eq!(lis("abime\n3\t25:00 1\tx\n4\t07:00 9\tx\n5\t07:00 \tx\n6\t12\tbon"), vec![Reveil { id: "6".into(), quand: Quand::Le(12), titre: "bon".into() }]);
        assert_eq!(texte(&[Reveil { id: "7".into(), quand: Quand::Le(1), titre: "deux\nlignes\tici".into() }]), "7\t1\tdeux lignes ici\n");
        assert_eq!(Quand::Le(10).apres(10), None);
    }
}
