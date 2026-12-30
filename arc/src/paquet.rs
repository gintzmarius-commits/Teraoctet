//! Le fichier .arc : un petit en-tete lisible (cle de l'auteur, signature), puis une archive tar compressee avec zstd.
//! La signature couvre toute l'archive : rien n'est decompresse avant qu'elle soit verifiee.

use minisign::{PublicKey, SecretKey, SignatureBox};
use serde::Deserialize;
use std::fs::{self, File};
use std::io::{BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Component, Path};

pub type R<T> = Result<T, String>;

pub fn dit<E: std::fmt::Display>(quoi: impl std::fmt::Display) -> impl FnOnce(E) -> String {
    move |e| format!("{quoi} : {e}")
}

const MAGIE: &str = "TERAOCTET-ARC 1";
const MODIFIE: &str = "Ce fichier a été modifié ou abîmé après sa signature. Il est refusé.";

/// Les dossiers qu'une appli peut demander : nom dans la fiche, nom pour le systeme, nom pour toi.
pub const DOSSIERS: [(&str, &str, &str); 6] = [
    ("bureau", "DESKTOP", "ton Bureau"),
    ("documents", "DOCUMENTS", "tes Documents"),
    ("telechargements", "DOWNLOAD", "tes Téléchargements"),
    ("musique", "MUSIC", "ta Musique"),
    ("images", "PICTURES", "tes Images"),
    ("videos", "VIDEOS", "tes Vidéos"),
];

/// "images:lecture" -> ("images", vrai).
pub fn dossier(permission: &str) -> (&str, bool) {
    permission.strip_suffix(":lecture").map_or((permission, false), |d| (d, true))
}

/// Ce que la permission permet, dit simplement. Rien si elle n'existe pas.
pub fn phrase(permission: &str) -> Option<String> {
    Some(match permission {
        "internet" => "Aller sur Internet".into(),
        "camera" => "Utiliser la caméra".into(),
        "micro" => "Utiliser le micro, et entendre le son du PC".into(),
        "alarmes" => "Faire sonner ce PC à une heure choisie, même fermée".into(),
        "carte-graphique" => "Se servir de la carte graphique".into(),
        _ => {
            let (d, lecture) = dossier(permission);
            let nom = DOSSIERS.iter().find(|x| x.0 == d)?.2;
            if lecture { format!("Voir {nom}, sans rien changer") } else { format!("Voir, changer et supprimer dans {nom}") }
        }
    })
}

/// "1.2" -> [1, 2, 0, 0], pour comparer deux versions.
pub fn version(v: &str) -> R<[u32; 4]> {
    let mut r = [0; 4];
    for (i, x) in v.split('.').enumerate() {
        if i == 4 || x.is_empty() || x.len() > 9 || !x.bytes().all(|b| b.is_ascii_digit()) {
            return Err(format!("« {v} » n'est pas un numéro de version : il faut des chiffres et des points, comme 1.2."));
        }
        r[i] = x.parse().map_err(dit("Version"))?;
    }
    Ok(r)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Fiche {
    pub nom: String,
    pub identifiant: String,
    pub version: String,
    pub teraoctet_minimum: String,
    /// Le fichier a lancer, dans le dossier « contenu ».
    pub programme: String,
    #[serde(default)]
    pub resume: String,
    #[serde(default)]
    pub permissions: Vec<String>,
}

impl Fiche {
    /// `systeme` : la version de ce Teraoctet, quand il s'agit d'installer.
    pub fn lis(texte: &str, systeme: Option<&str>) -> R<Fiche> {
        let t: toml::Table = texte.parse().map_err(dit("La fiche est illisible"))?;
        // En premier : une fiche faite pour un Teraoctet plus recent peut contenir des lignes inconnues ici.
        if let (Some(ici), Some(min)) = (systeme, t.get("teraoctet-minimum").and_then(|m| m.as_str())) {
            // « 5.0-essai » est deja une 5.0.
            if version(min)? > version(ici.split('-').next().unwrap_or(ici))? {
                return Err(format!("Cette appli demande Teraoctet {min} ou plus récent. Ce PC a la {ici}."));
            }
        }
        let f: Fiche = t.try_into().map_err(dit("La fiche est incorrecte"))?;
        // Ni caractere cache, ni ecriture a l'envers : le nom affiche doit etre le vrai.
        let propre = |s: &str, max: usize| {
            s.trim() == s && s.chars().count() <= max
                && !s.chars().any(|c| c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'))
        };
        if f.nom.is_empty() || !propre(&f.nom, 40) || !propre(&f.resume, 120) {
            return Err("Le nom (40 lettres au plus) ou le résumé (120 au plus) est incorrect.".into());
        }
        let m: Vec<&str> = f.identifiant.split('.').collect();
        let mot = |x: &&str| x.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') && !x.starts_with(|c: char| c.is_ascii_digit()) && !x.is_empty();
        if !(3..=6).contains(&m.len()) || f.identifiant.len() > 100 || !m.iter().all(mot) {
            return Err(format!("« {} » n'est pas un identifiant : il en faut un comme fr.exemple.Carnet.", f.identifiant));
        }
        version(&f.version)?;
        version(&f.teraoctet_minimum)?;
        if f.programme.is_empty() || f.programme.contains(['\\', '\0']) || !Path::new(&f.programme).components().all(|c| matches!(c, Component::Normal(_))) {
            return Err("Le chemin du programme est incorrect.".into());
        }
        for (i, p) in f.permissions.iter().enumerate() {
            if phrase(p).is_none() {
                return Err(format!("La permission « {p} » n'existe pas."));
            }
            if f.permissions[..i].iter().any(|q| dossier(q).0 == dossier(p).0) {
                return Err(format!("La permission « {p} » est écrite deux fois."));
            }
        }
        Ok(f)
    }
}

fn verifie_icone(i: &[u8]) -> R<()> {
    let cote = |d: usize| i.get(d..d + 4).map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]));
    match (i.starts_with(b"\x89PNG\r\n\x1a\n"), cote(16), cote(20)) {
        (true, Some(l), Some(h)) if l == h && (128..=1024).contains(&l) => Ok(()),
        _ => Err("L'icône doit être une image PNG carrée, de 128 à 1024 points de côté.".into()),
    }
}

// --- Fabriquer ---

type Archive = tar::Builder<zstd::Encoder<'static, File>>;

fn ajoute(t: &mut Archive, nom: &str, lit: impl Read, taille: u64, lancable: bool) -> R<()> {
    let mut h = tar::Header::new_gnu();
    h.set_size(taille);
    h.set_mode(if lancable { 0o755 } else { 0o644 });
    h.set_mtime(0); // le meme contenu donne toujours le meme fichier
    t.append_data(&mut h, nom, lit).map_err(dit(nom))
}

fn range(t: &mut Archive, ici: &Path, nom: &str, programme: &str) -> R<()> {
    let mut l = fs::read_dir(ici).and_then(|d| d.map(|e| e.map(|e| e.file_name())).collect::<Result<Vec<_>, _>>()).map_err(dit(ici.display()))?;
    l.sort();
    for n in l {
        let p = ici.join(&n);
        let nom = format!("{nom}/{}", n.to_str().ok_or_else(|| format!("Nom de fichier illisible : {}", p.display()))?);
        let m = fs::metadata(&p).map_err(dit(p.display()))?; // un raccourci est remplace par ce qu'il montre
        if m.is_dir() {
            let mut h = tar::Header::new_gnu();
            h.set_entry_type(tar::EntryType::Directory);
            h.set_size(0);
            h.set_mode(0o755);
            h.set_mtime(0);
            t.append_data(&mut h, format!("{nom}/"), std::io::empty()).map_err(dit(&nom))?;
            range(t, &p, &nom, programme)?;
        } else {
            #[cfg(unix)]
            let x = std::os::unix::fs::PermissionsExt::mode(&m.permissions()) & 0o111 != 0;
            #[cfg(not(unix))]
            let x = false;
            ajoute(t, &nom, File::open(&p).map_err(dit(p.display()))?, m.len(), x || nom == programme)?;
        }
    }
    Ok(())
}

/// Un dossier avec fiche.toml, icone.png et contenu/ devient un .arc, pas encore signe.
pub fn cree(dossier: &Path, sortie: &Path) -> R<Fiche> {
    let lit = |n: &str| fs::read(dossier.join(n)).map_err(dit(n));
    let (texte, icone) = (lit("fiche.toml")?, lit("icone.png")?);
    let fiche = Fiche::lis(std::str::from_utf8(&texte).map_err(dit("La fiche est illisible"))?, None)?;
    verifie_icone(&icone)?;
    if !dossier.join("contenu").join(&fiche.programme).is_file() {
        return Err(format!("Le programme « {} » n'est pas dans le dossier « contenu ».", fiche.programme));
    }
    let brouillon = sortie.with_extension("arc-brouillon");
    let mut f = File::create(&brouillon).map_err(dit(brouillon.display()))?;
    f.write_all(format!("{MAGIE}\n-\n\n").as_bytes()).map_err(dit("Écriture"))?;
    let mut t = tar::Builder::new(zstd::Encoder::new(f, 19).map_err(dit("Compression"))?);
    ajoute(&mut t, "fiche.toml", &texte[..], texte.len() as u64, false)?;
    ajoute(&mut t, "icone.png", &icone[..], icone.len() as u64, false)?;
    range(&mut t, &dossier.join("contenu"), "contenu", &format!("contenu/{}", fiche.programme))?;
    t.into_inner().and_then(|z| z.finish()).map_err(dit("Compression"))?;
    fs::rename(&brouillon, sortie).map_err(dit(sortie.display()))?;
    Ok(fiche)
}

/// Signe un .arc, et remplace sa signature s'il en avait une.
pub fn signe(chemin: &Path, cle: &SecretKey) -> R<Fiche> {
    let (mut f, debut, _) = entete(chemin)?;
    let fiche = Arc { f: f.try_clone().map_err(dit("Lecture"))?, debut, cle: String::new(), sceau: String::new() }.fiche(None)?;
    let publique = PublicKey::from_secret_key(cle).map_err(dit("Clé"))?;
    f.seek(SeekFrom::Start(debut)).map_err(dit("Lecture"))?;
    let sceau = minisign::sign(Some(&publique), cle, &mut f, Some("arc"), Some("signature")).map_err(dit("Signature"))?;
    let brouillon = chemin.with_extension("arc-brouillon");
    let mut n = File::create(&brouillon).map_err(dit(brouillon.display()))?;
    f.seek(SeekFrom::Start(debut)).map_err(dit("Lecture"))?;
    write!(n, "{MAGIE}\n{}\n{}\n\n", publique.to_base64(), sceau.to_string().trim_end()).and_then(|()| std::io::copy(&mut f, &mut n)).map_err(dit("Écriture"))?;
    drop((f, n)); // Windows ne remplace pas un fichier encore ouvert
    fs::rename(&brouillon, chemin).map_err(dit(chemin.display()))?;
    Ok(fiche)
}

// --- Lire ---

/// Le fichier, l'endroit ou commence l'archive, et les lignes de l'en-tete.
fn entete(chemin: &Path) -> R<(File, u64, Vec<String>)> {
    let f = File::open(chemin).map_err(dit(chemin.display()))?;
    let mut t = vec![];
    (&f).take(4096).read_to_end(&mut t).map_err(dit("Lecture"))?;
    if !t.starts_with(b"TERAOCTET-ARC ") {
        return Err("Ce fichier n'est pas une appli .arc.".into());
    }
    let fin = t.windows(2).position(|x| x == b"\n\n").ok_or(MODIFIE)?;
    let l: Vec<String> = std::str::from_utf8(&t[..fin]).map_err(|_| MODIFIE)?.split('\n').map(String::from).collect();
    if l[0] != MAGIE {
        return Err("Cette appli est faite pour un Teraoctet plus récent. Mets d'abord ton PC à jour.".into());
    }
    Ok((f, fin as u64 + 2, l))
}

pub struct Arc {
    f: File,
    debut: u64,
    /// La cle publique de celui qui a signe.
    pub cle: String,
    /// Sa signature : deux fichiers differents n'ont jamais la meme.
    pub sceau: String,
}

impl Arc {
    /// Ouvre un .arc seulement si sa signature est bonne.
    pub fn verifie(chemin: &Path) -> R<Arc> {
        let (mut f, debut, l) = entete(chemin)?;
        if l.len() == 2 && l[1] == "-" {
            return Err("Cette appli n'est pas signée : on ne peut pas savoir qui l'a faite. Elle est refusée.".into());
        }
        if l.len() != 6 {
            return Err(MODIFIE.into());
        }
        let cle = PublicKey::from_base64(&l[1]).map_err(|_| MODIFIE)?;
        let sceau = SignatureBox::from_string(&l[2..].join("\n")).map_err(|_| MODIFIE)?;
        f.seek(SeekFrom::Start(debut)).map_err(dit("Lecture"))?;
        minisign::verify(&cle, &sceau, &mut f, true, false, false).map_err(|_| MODIFIE)?;
        Ok(Arc { f, debut, cle: cle.to_base64(), sceau: l[3].clone() })
    }

    fn archive(&self) -> R<tar::Archive<zstd::Decoder<'static, BufReader<File>>>> {
        let mut f = self.f.try_clone().map_err(dit("Lecture"))?;
        f.seek(SeekFrom::Start(self.debut)).map_err(dit("Lecture"))?;
        Ok(tar::Archive::new(zstd::Decoder::new(f).map_err(dit("Décompression"))?))
    }

    pub fn fiche(&self, systeme: Option<&str>) -> R<Fiche> {
        self.fiche_et_icone(systeme).map(|x| x.0)
    }

    pub fn fiche_et_icone(&self, systeme: Option<&str>) -> R<(Fiche, Vec<u8>)> {
        let mut a = self.archive()?;
        let mut e = a.entries().map_err(dit("Archive"))?;
        let texte = petit(e.next(), "fiche.toml", 64 << 10)?;
        let icone = petit(e.next(), "icone.png", 4 << 20)?;
        verifie_icone(&icone)?;
        Ok((Fiche::lis(std::str::from_utf8(&texte).map_err(dit("La fiche est illisible"))?, systeme)?, icone))
    }

    /// Sort tout dans un dossier vide. Seulement de vrais fichiers et dossiers : pas de raccourci, qui pourrait mener ailleurs.
    #[cfg(target_os = "linux")]
    pub fn deplie(&self, vers: &Path) -> R<()> {
        let mut a = self.archive()?;
        for (i, e) in a.entries().map_err(dit("Archive"))?.enumerate() {
            let mut e = e.map_err(dit("Archive"))?;
            let nom = e.path().map_err(dit("Archive"))?.into_owned();
            let bon = match i {
                0 => nom == Path::new("fiche.toml"),
                1 => nom == Path::new("icone.png"),
                _ => nom.starts_with("contenu") && nom.components().all(|c| matches!(c, Component::Normal(_))),
            };
            let (genre, ou) = (e.header().entry_type(), vers.join(&nom));
            if !bon || !(genre.is_file() || genre.is_dir()) {
                return Err(format!("Cette appli contient un fichier interdit : {}", nom.display()));
            }
            if genre.is_dir() {
                fs::create_dir_all(&ou).map_err(dit(nom.display()))?;
                continue;
            }
            fs::create_dir_all(ou.parent().unwrap_or(vers)).map_err(dit(nom.display()))?;
            let mut s = File::create_new(&ou).map_err(dit(nom.display()))?;
            std::io::copy(&mut e, &mut s).map_err(dit(nom.display()))?;
            if e.header().mode().unwrap_or(0) & 0o111 != 0 {
                s.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o755)).map_err(dit(nom.display()))?;
            }
        }
        Ok(())
    }
}

fn petit<X: Read>(e: Option<std::io::Result<tar::Entry<X>>>, nom: &str, max: u64) -> R<Vec<u8>> {
    let e = e.ok_or_else(|| format!("Il manque {nom}."))?.map_err(dit("Archive"))?;
    if !e.header().entry_type().is_file() || e.path().map_err(dit("Archive"))? != Path::new(nom) || e.size() > max {
        return Err(format!("{nom} est absent ou trop gros."));
    }
    let mut t = vec![];
    e.take(max).read_to_end(&mut t).map_err(dit(nom))?;
    Ok(t)
}
