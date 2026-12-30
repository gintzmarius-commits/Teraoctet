//! Les applis installées : leurs fiches, leurs icônes, et celles que tu gardes dans le dock. Un fil à part lit et dessine tout ; il dort
//! tant que rien n'est installé, enlevé ou réglé.
use std::{
    collections::{HashMap, HashSet},
    env,
    ffi::CString,
    fs,
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::ffi::{OsStrExt, OsStringExt},
    },
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};

use resvg::usvg::{fontdb, Options};
use smithay::reexports::calloop::{
    channel::{self, Event, Sender},
    LoopHandle, RegistrationToken,
};

use crate::{
    anim,
    dessin::{dessine, largeur, options, xml, Pixels},
    dock::c,
    etat::Bureau,
    notifs::tient,
    reglages::{cadre, dit, dossier_dconf, Cadre},
    FOND,
};

const ICONES: &str = "/usr/share/icons";
/// Les icônes que le dock montre toujours, avant celles des applis (dock.rs) : leur identifiant est aussi le nom de leur dessin.
pub const SPECIALES: [(&str, &str); 3] = [("teraoctet-applis", "Toutes les applis"), ("user-trash", "Corbeille"), ("application-x-executable", "")];
/// Une icône est dessinée à cette taille, avec son ombre autour, puis réduite.
const COTE: u32 = 84;
const OMBRE: u32 = 14;
const BLANC: ([f32; 4], [f32; 4]) = (c(0xffffff), c(0xedf1f8));

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Fiche {
    pub id: String,
    pub nom: String,
    pub commande: String,
    /// Son nom, son genre et ses mots-clés, sans accents : le panneau cherche là-dedans.
    pub texte: String,
    /// Le nom que l'appli donne à ses fenêtres, quand ce n'est pas son identifiant.
    pub classe: String,
    pub icone: String,
    /// Elle a sa place dans le panneau.
    pub montree: bool,
    /// Le nom sous lequel la Boutique la désinstalle. Vide : elle fait partie du système.
    pub cle: String,
    /// Ce que son menu propose en plus : « Nouvelle fenêtre », et sa commande.
    pub actions: Vec<(String, String)>,
}

pub struct Image {
    pub dessin: Pixels,
    pub couleurs: ([f32; 4], [f32; 4]),
    /// Son nom, pour le thème clair puis pour le sombre.
    pub noms: [Option<Pixels>; 2],
}

#[derive(Clone, PartialEq)]
pub struct Liste {
    pub fiches: Vec<Fiche>,
    pub favoris: Vec<String>,
    /// La forme des icônes.
    pub theme: String,
    pub aspect: Aspect,
}

/// Ce qui montre l'appli en cours, et celles qui sont ouvertes.
#[derive(Clone, Copy, PartialEq)]
pub enum Temoin {
    /// Une barre glisse sous l'appli en cours, un point sous les autres.
    Barre,
    Point,
    /// Une plaque derrière l'appli en cours.
    Socle,
}

/// Ce qu'on choisit dans Paramètres pour le fond d'écran, le dock et les mouvements.
#[derive(Clone, PartialEq)]
pub struct Aspect {
    pub fond: String,
    pub taille: f64,
    /// Ce que le dock ajoute de blanc à ce qu'il y a derrière lui.
    pub verre: f32,
    pub temoin: Temoin,
    pub caractere: u8,
}

impl Default for Aspect {
    fn default() -> Self {
        Self { fond: FOND.into(), taille: 1.0, verre: 0.11, temoin: Temoin::Barre, caractere: anim::FLUIDE }
    }
}

impl Aspect {
    /// `regles` : la réponse de « gsettings list-recursively org.teraoctet ».
    fn lis(regles: &str, fond: String, anime: bool) -> Self {
        let lu = |cle: &str| regles.lines().filter_map(|l| l.trim().split_once(' ')?.1.split_once(' ')).find(|(c, _)| *c == cle).map_or("", |(_, v)| v.trim_matches('\''));
        Self {
            fond,
            taille: match lu("dock") {
                "petit" => 0.85,
                "grand" => 1.2,
                _ => 1.0,
            },
            verre: match lu("verre") {
                "verre" => 0.2,
                "givre" => 0.45,
                _ => 0.11,
            },
            temoin: match lu("temoin") {
                "point" => Temoin::Point,
                "socle" => Temoin::Socle,
                _ => Temoin::Barre,
            },
            caractere: match lu("caractere") {
                _ if !anime => anim::COUPE,
                "calme" => anim::CALME,
                "rebond" => anim::REBOND,
                _ => anim::FLUIDE,
            },
        }
    }
}

/// « 'file:///home/toi/Images/La%20mer.jpg' » : le chemin du fichier.
fn chemin(uri: &str) -> Option<PathBuf> {
    let mut reste = uri.trim().trim_matches('\'').strip_prefix("file://")?.bytes();
    let mut lu = Vec::new();
    while let Some(o) = reste.next() {
        let code = |r: &mut std::str::Bytes| u8::from_str_radix(&format!("{}{}", r.next()? as char, r.next()? as char), 16).ok();
        lu.push(if o == b'%' { code(&mut reste)? } else { o });
    }
    Some(PathBuf::from(std::ffi::OsString::from_vec(lu)))
}

/// Le fond d'écran choisi, clair ou sombre. Une image partie, sur une clé USB par exemple : le nôtre.
pub fn fond_choisi() -> String {
    let sombre = dit("gsettings", &["get", "org.gnome.desktop.interface", "color-scheme"]).contains("dark");
    let uri = dit("gsettings", &["get", "org.gnome.desktop.background", if sombre { "picture-uri-dark" } else { "picture-uri" }]);
    chemin(&uri).filter(|c| c.is_file()).and_then(|c| c.into_os_string().into_string().ok()).unwrap_or_else(|| FOND.into())
}

#[derive(Default)]
pub struct Nouvelles {
    pub liste: Option<Liste>,
    pub images: Vec<(String, Image)>,
}

/// En minuscules et sans accents.
pub fn simple(mots: &str) -> String {
    let mut s = String::with_capacity(mots.len());
    for l in mots.chars().flat_map(char::to_lowercase) {
        match l {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => s.push('a'),
            'ç' => s.push('c'),
            'è' | 'é' | 'ê' | 'ë' => s.push('e'),
            'ì' | 'í' | 'î' | 'ï' => s.push('i'),
            'ñ' => s.push('n'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => s.push('o'),
            'ù' | 'ú' | 'û' | 'ü' => s.push('u'),
            'ý' | 'ÿ' => s.push('y'),
            'œ' => s.push_str("oe"),
            'æ' => s.push_str("ae"),
            l => s.push(l),
        }
    }
    s
}

// --- Les fiches (.desktop) ---

/// Une valeur de fiche : « \\ » y vaut « \ », et « \s » une espace.
fn valeur(v: &str) -> String {
    let (mut s, mut l) = (String::with_capacity(v.len()), v.chars());
    while let Some(x) = l.next() {
        match (x, if x == '\\' { l.next() } else { None }) {
            ('\\', Some('s')) => s.push(' '),
            ('\\', Some('n')) => s.push('\n'),
            ('\\', Some('t')) => s.push('\t'),
            ('\\', Some('\\')) => s.push('\\'),
            ('\\', Some(y)) => s.extend(['\\', y]),
            _ => s.push(x),
        }
    }
    s
}

/// La commande sans ses « %U » : on ouvre l'appli sans fichier.
fn commande(exec: &str) -> String {
    let (mut s, mut l) = (String::with_capacity(exec.len()), exec.chars());
    while let Some(x) = l.next() {
        if x != '%' {
            s.push(x);
        } else if l.next() == Some('%') {
            s.push('%');
        }
    }
    s.trim().to_string()
}

fn programme(exec: &str) -> &str {
    match exec.trim_start().strip_prefix('"') {
        Some(reste) => reste.split('"').next().unwrap_or_default(),
        None => exec.split_whitespace().next().unwrap_or_default(),
    }
}

fn existe(prog: &str) -> bool {
    if prog.starts_with('/') {
        return Path::new(prog).exists();
    }
    !prog.is_empty() && env::split_paths(&env::var_os("PATH").unwrap_or_default()).any(|d| d.join(prog).exists())
}

/// Ce qui suit « [Desktop Entry] » dans la fiche, ou le titre d'une de ses actions.
fn partie<'a>(texte: &'a str, titre: &str) -> HashMap<&'a str, &'a str> {
    let mut v = HashMap::new();
    for l in texte.lines().map(str::trim).skip_while(|l| *l != titre).skip(1).take_while(|l| !l.starts_with('[')) {
        if let Some((cle, x)) = l.split_once('=') {
            v.entry(cle.trim_end()).or_insert(x.trim_start());
        }
    }
    v
}

/// `bureaux` : « Teraoctet:GNOME ». `None` : ce n'est pas une appli, ou elle est masquée.
fn fiche(id: &str, texte: &str, langue: &str, bureaux: &str) -> Option<Fiche> {
    let v = partie(texte, "[Desktop Entry]");
    let lu = |cle: &str| v.get(cle).copied().unwrap_or_default();
    let traduis = |v: &HashMap<&str, &str>, cle: &str| valeur(v.get(format!("{cle}[{langue}]").as_str()).or_else(|| v.get(cle)).copied().unwrap_or_default());
    let traduit = |cle: &str| traduis(&v, cle);
    if lu("Type") != "Application" || lu("Hidden") == "true" {
        return None;
    }
    let ici = |liste: &str| liste.split(';').any(|b| !b.is_empty() && bureaux.split(':').any(|c| c == b));
    let (exec, nom) = (valeur(lu("Exec")), traduit("Name"));
    let entiere = |exec: &str| {
        let mut c = commande(exec);
        if lu("Terminal") == "true" {
            c = format!("kgx -- {c}");
        }
        if !lu("Path").is_empty() {
            c = format!("cd '{}' && {c}", valeur(lu("Path")).replace('\'', r"'\''"));
        }
        c
    };
    let actions = lu("Actions").split(';').filter_map(|a| {
        let a = partie(texte, &format!("[Desktop Action {a}]"));
        a.get("Exec").map(|e| (traduis(&a, "Name"), entiere(&valeur(e))))
    });
    let cle = match lu("X-Teraoctet-Arc") {
        "" => [lu("X-Teraoctet-Externe"), lu("X-Flatpak")].into_iter().find(|c| !c.is_empty()).unwrap_or_default().to_string(),
        arc => format!("arc:{arc}"),
    };
    let montree = lu("NoDisplay") != "true"
        && (lu("OnlyShowIn").is_empty() || ici(lu("OnlyShowIn")))
        && !ici(lu("NotShowIn"))
        && (lu("TryExec").is_empty() || existe(lu("TryExec")))
        && (exec.is_empty() || existe(programme(&exec)));
    Some(Fiche {
        id: id.into(),
        texte: simple(&format!("{nom} {} {} {}", traduit("GenericName"), traduit("Keywords").replace(';', " "), id.rsplit('.').next().unwrap_or_default())),
        nom,
        commande: if exec.is_empty() { format!("gtk-launch {id}") } else { entiere(&exec) },
        actions: actions.collect(),
        cle,
        classe: lu("StartupWMClass").into(),
        icone: valeur(lu("Icon")),
        montree,
    })
}

/// Où les applis posent leurs fiches et leurs icônes. Le premier dossier l'emporte.
fn dossiers() -> Vec<PathBuf> {
    let chez = env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()).map_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/share"), PathBuf::from);
    let tous = env::var_os("XDG_DATA_DIRS").filter(|v| !v.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let flatpak = [chez.join("flatpak/exports/share"), "/var/lib/flatpak/exports/share".into()];
    let mut vus = HashSet::new();
    [chez].into_iter().chain(env::split_paths(&tous)).chain(flatpak).filter(|d| vus.insert(d.clone())).collect()
}

fn lis() -> Vec<Fiche> {
    let langue = env::var("LANG").unwrap_or_default();
    let langue = langue.split(['_', '.']).next().unwrap_or_default();
    let bureaux = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let dedans = |d: &Path| fs::read_dir(d).into_iter().flatten().flatten().map(|f| (f.file_name().to_string_lossy().into_owned(), f.path())).collect::<Vec<_>>();
    let (mut vues, mut fiches) = (HashSet::new(), Vec::new());
    for d in dossiers() {
        for (nom, chemin) in dedans(&d.join("applications")) {
            // Un sous-dossier fait partie du nom : « kde/kate.desktop » s'appelle « kde-kate ».
            let sous = if chemin.is_dir() { dedans(&chemin).into_iter().map(|(n, p)| (format!("{nom}-{n}"), p)).collect() } else { vec![(nom, chemin)] };
            for (nom, chemin) in sous {
                let Some(id) = nom.strip_suffix(".desktop").filter(|id| !vues.contains(*id)) else { continue };
                let Ok(texte) = fs::read(&chemin) else { continue };
                vues.insert(id.to_string());
                fiches.extend(fiche(id, &String::from_utf8_lossy(&texte), langue, &bureaux));
            }
        }
    }
    fiches.sort_by(|a, b| a.id.cmp(&b.id));
    fiches
}

// --- Les icônes ---

/// Un vrai fichier, et pas trop lourd pour une icône.
pub fn lisible(p: PathBuf) -> Option<PathBuf> {
    fs::metadata(&p).is_ok_and(|m| m.is_file() && m.len() < 2_000_000).then_some(p)
}

/// Le fichier d'une icône, par son nom ou par son chemin.
pub fn cherche(theme: &str, nom: &str) -> Option<PathBuf> {
    if nom.starts_with('/') {
        return lisible(nom.into());
    }
    if nom.is_empty() || nom.contains('/') {
        return None;
    }
    let nom = nom.strip_suffix(".png").or(nom.strip_suffix(".svg")).unwrap_or(nom);
    let mut places = vec![PathBuf::from(format!("{ICONES}/{theme}/scalable/apps"))];
    for d in dossiers() {
        places.extend(["scalable", "512x512", "256x256", "128x128", "96x96", "64x64", "48x48", "32x32"].map(|t| d.join(format!("icons/hicolor/{t}/apps"))));
    }
    places.push("/usr/share/pixmaps".into());
    places.push(format!("{ICONES}/Teraoctet/scalable/mimetypes").into());
    places.into_iter().flat_map(|d| ["svg", "png"].map(|e| d.join(format!("{nom}.{e}")))).find_map(lisible)
}

/// Les deux couleurs de nos icônes : leur dégradé « g » (icones.py).
fn degrade(svg: &str) -> Option<([f32; 4], [f32; 4])> {
    let mut stops = svg.split_once(r#"id="g""#)?.1.split(r##"stop-color="#"##).skip(1).map(|s| {
        let h = s.split('"').next()?;
        let h = if h.len() == 3 { h.chars().flat_map(|x| [x, x]).collect() } else { h.to_string() };
        u32::from_str_radix(&h, 16).ok().map(c)
    });
    Some((stops.next()??, stops.next()??))
}

/// L'icône d'une appli dans la forme de Teraoctet, avec son ombre : la nôtre, ou la sienne posée sur un carreau blanc.
pub fn icone(theme: &str, nom: &str, e: f64, o: &Options) -> Option<(Pixels, ([f32; 4], [f32; 4]))> {
    let nos = Path::new(ICONES).join(theme).join("scalable/apps");
    let chemin = cherche(theme, nom).or_else(|| cherche(theme, SPECIALES[2].0))?;
    let pose = |p: &Path, part: f64| {
        let (cote, tout) = (COTE as f64 * part, (COTE + 2 * OMBRE) as f64);
        format!(r#"<image href="{}" x="{1}" y="{1}" width="{cote}" height="{cote}"/>"#, xml(&p.to_string_lossy()), (tout - cote) / 2.0)
    };
    let (dedans, couleurs) = if chemin.starts_with(&nos) {
        (pose(&chemin, 1.0), fs::read_to_string(&chemin).ok().and_then(|s| degrade(&s)).unwrap_or(BLANC))
    } else {
        (pose(&nos.join("teraoctet-carreau.svg"), 1.0) + &pose(&chemin, 0.66), BLANC)
    };
    let l = COTE + 2 * OMBRE;
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{l}" height="{l}"><filter id="o" filterUnits="userSpaceOnUse" x="0" y="0" width="{l}" height="{l}"><feDropShadow dx="0" dy="4.200" stdDeviation="3.500" flood-color="#061640" flood-opacity=".29"/></filter><g filter="url(#o)">{dedans}</g></svg>"##
    );
    Some((dessine(svg.as_bytes(), (l, l), e, o)?, couleurs))
}

/// La place du dessin quand l'icône occupe ce cadre : l'ombre déborde.
pub fn avec_ombre(z: Cadre) -> Cadre {
    let d = z.size.w * OMBRE as f64 / COTE as f64;
    cadre(z.loc.x - d, z.loc.y - d, z.size.w + 2.0 * d, z.size.h + 2.0 * d)
}

fn etiquette(nom: &str, corps: u32, large: f64, encre: &str, e: f64, o: &Options) -> Option<Pixels> {
    let nom = tient(o, nom, corps, 400, large);
    let l = largeur(o, &nom, corps, 400).ceil() as u32 + 4;
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{l}" height="{}"><text x="{}" y="{corps}" text-anchor="middle" font-size="{corps}" fill="{encre}">{}</text></svg>"#, corps * 3 / 2, l as f64 / 2.0, xml(&nom));
    dessine(svg.as_bytes(), (l, corps * 3 / 2), e, o)
}

// --- Le fil ---

/// Les applis du dock, la forme des icônes et l'aspect du bureau, choisis dans Paramètres.
fn regle() -> (Vec<String>, String, Aspect) {
    let lu = |s, cle| dit("gsettings", &["get", s, cle]);
    let favoris = lu("org.gnome.shell", "favorite-apps").split('\'').skip(1).step_by(2).filter_map(|f| f.strip_suffix(".desktop")).map(String::from).collect();
    let mut theme = lu("org.gnome.desktop.interface", "icon-theme").trim().trim_matches('\'').to_string();
    if !Path::new(ICONES).join(&theme).join("scalable/apps/teraoctet-carreau.svg").exists() {
        theme = "Teraoctet".into();
    }
    let anime = lu("org.gnome.desktop.interface", "enable-animations").trim() != "false";
    (favoris, theme, Aspect::lis(&dit("gsettings", &["list-recursively", "org.teraoctet"]), fond_choisi(), anime))
}

/// « ['a.desktop', 'b.desktop'] » : celles qu'on garde, puis celles d'avant qu'on ne connaît pas (une clé USB retirée, par exemple).
fn favoris(avant: &str, ids: &[String], connues: &HashSet<String>) -> String {
    let inconnues = avant.split('\'').skip(1).step_by(2).filter(|f| !connues.contains(f.strip_suffix(".desktop").unwrap_or(f))).map(String::from);
    let tous: Vec<String> = ids.iter().map(|f| format!("{f}.desktop")).chain(inconnues).map(|f| format!("'{f}'")).collect();
    format!("[{}]", tous.join(", "))
}

/// Retient les applis du dock.
pub fn garde(ids: Vec<String>, connues: HashSet<String>) {
    static CHACUN_SON_TOUR: Mutex<()> = Mutex::new(());
    std::thread::spawn(move || {
        let _tour = CHACUN_SON_TOUR.lock();
        let avant = dit("gsettings", &["get", "org.gnome.shell", "favorite-apps"]);
        dit("gsettings", &["set", "org.gnome.shell", "favorite-apps", &favoris(&avant, &ids, &connues)]);
    });
}

/// Installer, enlever ou régler quelque chose change un de ces dossiers.
fn regarde(guet: &OwnedFd) {
    let dossiers: Vec<_> = dossiers().into_iter().map(|d| d.join("applications")).chain([dossier_dconf()]).collect();
    let _ = fs::create_dir_all(&dossiers[0]);
    let quoi = libc::IN_CREATE | libc::IN_DELETE | libc::IN_MOVED_TO | libc::IN_MOVED_FROM | libc::IN_CLOSE_WRITE;
    for d in dossiers {
        // Pas encore créé : on regarde celui qui le contiendra.
        // SAFETY : le chemin vit pendant l'appel.
        d.ancestors().any(|a| CString::new(a.as_os_str().as_bytes()).is_ok_and(|a| unsafe { libc::inotify_add_watch(guet.as_raw_fd(), a.as_ptr(), quoi) } >= 0));
    }
}

/// Dort jusqu'au prochain changement. Une installation touche plusieurs fichiers : on attend qu'elle ait fini, trois secondes au plus.
fn attends(guet: &OwnedFd) -> bool {
    let mut t = [0u8; 4096];
    // SAFETY : read n'écrit que dans ce tampon, dont on donne la taille.
    let mut lit = || unsafe { libc::read(guet.as_raw_fd(), t.as_mut_ptr().cast(), t.len()) } > 0;
    if !lit() {
        return false;
    }
    for _ in 0..10 {
        std::thread::sleep(Duration::from_millis(300));
        let mut p = libc::pollfd { fd: guet.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        // SAFETY : un seul descripteur, à nous.
        if unsafe { libc::poll(&mut p, 1, 0) } <= 0 {
            break;
        }
        lit();
    }
    true
}

/// `corps` et `large` : la taille des noms dans le panneau, et la place qu'ils ont.
fn travaille(dis: &Sender<Nouvelles>, o: &Options, e: f64, corps: u32, large: f64) -> Option<()> {
    // SAFETY : un descripteur tout neuf, à nous seuls.
    let guet = unsafe {
        let fd = libc::inotify_init1(libc::IN_CLOEXEC);
        (fd >= 0).then(|| OwnedFd::from_raw_fd(fd))
    };
    let envoie = |n: &mut Nouvelles| if n.liste.is_none() && n.images.is_empty() { Some(()) } else { dis.send(std::mem::take(n)).ok() };
    let mut avant = None;
    let mut faites: HashMap<String, (Option<PathBuf>, Option<SystemTime>, String, String)> = HashMap::new();
    loop {
        // D'abord regarder, puis lire : ce qui change entre les deux nous réveillera.
        if let Some(g) = &guet {
            regarde(g);
        }
        let fiches = lis();
        let (mut favoris, theme, aspect) = regle();
        favoris.retain(|f| fiches.iter().any(|x| &x.id == f));
        let du_dock = favoris.iter().filter_map(|f| fiches.iter().find(|x| &x.id == f));
        let mut a_faire: Vec<(String, String, String)> = SPECIALES.iter().map(|s| (s.0.into(), s.0.into(), String::new())).collect();
        a_faire.extend(du_dock.chain(fiches.iter().filter(|f| f.montree)).map(|f| (f.id.clone(), f.icone.clone(), f.nom.clone())));
        let premieres = SPECIALES.len() + favoris.len();
        let liste = Liste { fiches, favoris, theme: theme.clone(), aspect };
        let mut n = Nouvelles::default();
        if avant.as_ref() != Some(&liste) {
            n.liste = Some(liste.clone());
            avant = Some(liste);
        }
        for (i, (id, dessin, nom)) in a_faire.into_iter().enumerate() {
            // Le dock n'attend que ses propres icônes ; celles du panneau suivent.
            if i == premieres || n.images.len() >= 8 && i > premieres {
                envoie(&mut n)?;
            }
            let chemin = cherche(&theme, &dessin);
            // Le vrai fichier derrière le lien : celui de Flatpak garde son nom et sa date quand l'appli est mise à jour.
            let vrai = chemin.and_then(|p| fs::canonicalize(p).ok());
            let date = vrai.as_ref().and_then(|p| fs::metadata(p).ok()?.modified().ok());
            let cle = (vrai, date, nom, theme.clone());
            if faites.get(&id) == Some(&cle) {
                continue;
            }
            if let Some((d, couleurs)) = icone(&theme, &dessin, e, o) {
                let noms = ["#10182a", "#f2f4f8"].map(|encre| etiquette(&cle.2, corps, large, encre, e, o));
                n.images.push((id.clone(), Image { dessin: d, couleurs, noms }));
            }
            faites.insert(id, cle);
        }
        envoie(&mut n)?;
        if !attends(guet.as_ref()?) {
            return None;
        }
    }
}

pub fn ecoute(boucle: &LoopHandle<'static, Bureau>, polices: Arc<fontdb::Database>, e: f64, corps: u32, large: f64) -> Option<RegistrationToken> {
    let (dis, entend) = channel::channel();
    let entendu = boucle.insert_source(entend, |recu, _, bureau: &mut Bureau| {
        if let Event::Msg(n) = recu {
            bureau.nouvelles_applis(n);
        }
    });
    let entendu = entendu.map_err(|e| eprintln!("applis : {e}")).ok()?;
    std::thread::spawn(move || {
        travaille(&dis, &options(polices), e, corps, large);
        eprintln!("applis : la liste ne suit plus les changements");
    });
    Some(entendu)
}

#[cfg(test)]
mod essais {
    use super::*;

    const F: &str = "# un commentaire\n[Desktop Entry]\nType=Application\nName=Text Editor\nName[fr]=Éditeur de texte\nKeywords[fr]=écrire;œuvre;\nExec=/bin/sh -c \"a \\\\\\\\ %%\" %U\nIcon=notes\nOnlyShowIn=GNOME;\nActions=neuf;absente;\nX-Flatpak=org.essai.F\n\n[Desktop Action neuf]\nName=New Window\nName[fr]=Nouvelle fenêtre\nExec=notes --neuve %U\n";

    #[test]
    fn on_lit_une_fiche() {
        let f = fiche("org.essai", F, "fr", "Teraoctet:GNOME").unwrap();
        assert_eq!((f.nom.as_str(), f.commande.as_str(), f.icone.as_str(), f.montree), ("Éditeur de texte", r#"/bin/sh -c "a \\ %""#, "notes", true));
        assert!(f.texte.contains("ecrire oeuvre") && f.texte.contains("editeur"));
        assert_eq!((f.actions, f.cle.as_str()), (vec![("Nouvelle fenêtre".to_string(), "notes --neuve".to_string())], "org.essai.F"));
        assert_eq!(fiche("a", "[Desktop Entry]\nType=Application\nName=x\nX-Teraoctet-Arc=horloge\nX-Flatpak=y", "fr", "").unwrap().cle, "arc:horloge");
        assert!(!fiche("a", F, "fr", "KDE").unwrap().montree);
        assert_eq!(fiche("a", F, "de", "GNOME").unwrap().nom, "Text Editor");
        assert_eq!(fiche("a", "[Desktop Entry]\nType=Application\nHidden=true\nName=x", "fr", ""), None);
    }

    #[test]
    fn une_appli_dans_son_dossier_et_dans_le_terminal() {
        let f = fiche("a", "[Desktop Entry]\nType=Application\nName=x\nExec=rien-du-tout %f\nTerminal=true\nPath=/opt/l'appli", "fr", "").unwrap();
        assert_eq!(f.commande, r"cd '/opt/l'\''appli' && kgx -- rien-du-tout");
        assert!(!f.montree, "son programme n'existe pas");
        assert_eq!(programme("\"/opt/Mon Appli/x\" --a"), "/opt/Mon Appli/x");
    }

    #[test]
    fn on_suit_les_reglages() {
        let a = Aspect::lis("org.teraoctet dock 'petit'\norg.teraoctet coins 22\norg.teraoctet verre 'givre'\norg.teraoctet temoin 'socle'\norg.teraoctet caractere 'rebond'\n", "x".into(), true);
        assert_eq!((a.taille, a.verre, a.temoin == Temoin::Socle, a.caractere), (0.85, 0.45, true, anim::REBOND));
        assert!(Aspect::lis("", FOND.into(), true) == Aspect::default());
        assert_eq!(Aspect::lis("org.teraoctet caractere 'calme'", "x".into(), false).caractere, anim::COUPE);
        assert_eq!(chemin("'file:///home/toi/La%20mer%20%C3%A9t%C3%A9.jpg'\n"), Some("/home/toi/La mer été.jpg".into()));
        assert_eq!((chemin("''"), chemin("'file:///a%2'")), (None, None));
    }

    #[test]
    fn garder_une_appli_n_oublie_pas_les_autres() {
        let s = |l: &[&str]| l.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let connues = s(&["a", "b", "c"]).into_iter().collect();
        assert_eq!(favoris("['a.desktop', 'partie.desktop', 'b.desktop']\n", &s(&["b", "c"]), &connues), "['b.desktop', 'c.desktop', 'partie.desktop']");
        assert_eq!(favoris("@as []\n", &[], &connues), "[]");
    }

    #[test]
    fn les_couleurs_de_nos_icones() {
        let svg = r##"<linearGradient id="gw"><stop stop-color="#fff"/></linearGradient><linearGradient id="g" x2="0"><stop stop-color="#ff0000"/><stop offset="1" stop-color="#00f"/></linearGradient>"##;
        assert_eq!(degrade(svg), Some((c(0xff0000), c(0x0000ff))));
        assert_eq!(degrade("<svg/>"), None);
    }
}
