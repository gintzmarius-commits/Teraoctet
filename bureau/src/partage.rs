//! L'écran montré à une appli (une visio), ou enregistré en vidéo. Les deux passent par wlr-screencopy, que seuls voient le portail,
//! qui demande l'accord avant, et notre enregistreur.
use std::{
    ffi::c_void,
    os::{
        fd::{AsRawFd, OwnedFd},
        unix::{fs::MetadataExt, net::UnixStream},
    },
    process::{Command, Stdio},
    ptr,
    sync::Arc,
    time::{Duration, Instant},
};

use smithay::{
    backend::{
        allocator::{Buffer as _, Fourcc},
        renderer::{
            damage::OutputDamageTracker,
            gles::{GlesRenderer, GlesTexture},
            Bind, ExportMem, Offscreen, Texture,
        },
    },
    output::Output,
    reexports::{
        calloop::timer::{TimeoutAction, Timer},
        wayland_protocols_wlr::screencopy::v1::server::{
            zwlr_screencopy_frame_v1::{self, Flags, ZwlrScreencopyFrameV1},
            zwlr_screencopy_manager_v1::{self, ZwlrScreencopyManagerV1},
        },
        wayland_server::{
            backend::{ClientId, DisconnectReason},
            protocol::{wl_buffer::WlBuffer, wl_shm},
            Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
        },
    },
    utils::{Buffer, Clock, Logical, Monotonic, Physical, Point, Rectangle, Size, Transform},
    wayland::{dmabuf::get_dmabuf, shm::with_buffer_contents_mut},
};

use crate::{
    dessin::{largeur, Dessin, Morceau, Pinceau},
    etat::{Bureau, ClientState},
    photo::{nom_libre, Retour},
    reglages::{cadre, hex, Cadre, BLEU},
};

type Erreur = Box<dyn std::error::Error>;

const PORTAIL: &str = "/usr/libexec/xdg-desktop-portal-wlr";
/// Trente images par seconde au plus : au-delà, un petit PC peine, et une visio n'en envoie pas plus.
const PAS: Duration = Duration::from_millis(32);
const SECONDE: Duration = Duration::from_secs(1);
/// L'appli garde toutes ses images : le portail redemande sans fin, et sans cette pause il mange un cœur entier.
const REPOS: Duration = Duration::from_millis(100);
const ROUGE: u32 = 0xd8342b;

/// Ce qu'on a demandé : cet écran, ou un morceau, compté sur la dalle.
pub struct Demande {
    sortie: Option<Output>,
    zone: Rectangle<i32, Physical>,
    entier: bool,
}

/// Une image attendue, et le tampon où la mettre.
struct Vue {
    trame: ZwlrScreencopyFrameV1,
    tampon: WlBuffer,
    client: ClientId,
    sortie: String,
    /// Elle attend que l'écran change.
    patiente: bool,
}

/// Qui regarde quel écran, et depuis quand il l'a vu.
struct Suivi {
    client: ClientId,
    sortie: String,
    /// Le dernier tampon qu'il a tendu : il le garde tant que le partage est ouvert, même s'il ne demande plus rien.
    tampon: WlBuffer,
    neuf: bool,
    quand: Option<Instant>,
    /// Combien de fois de suite il a demandé une image sans tendre de tampon où la mettre.
    a_vide: u8,
}

struct Film {
    pid: i32,
    client: ClientId,
    debut: Instant,
}

#[derive(Default)]
pub struct Partage {
    vues: Vec<Vue>,
    suivis: Vec<Suivi>,
    toile: Option<GlesTexture>,
    film: Option<Film>,
    /// Les pastilles de la barre : ce qu'elles disent, leur largeur, leur dessin.
    mots: Vec<(bool, String)>,
    larges: Vec<f64>,
    dessin: Option<Dessin>,
    bat: bool,
}

/// Le morceau demandé, en points, posé sur la dalle, qui peut être tournée.
fn sur_la_dalle(dalle: Size<i32, Physical>, sens: Transform, echelle: f64, r: Rectangle<i32, Logical>) -> Option<Rectangle<i32, Physical>> {
    let vu = sens.transform_size(dalle);
    let r = r.to_f64().to_physical(echelle).to_i32_round().intersection(Rectangle::from_size(vu))?;
    (!r.is_empty()).then(|| sens.invert().transform_rect_in(r, &vu))
}

/// Seul le portail a le droit de regarder l'écran. On compare le programme lui-même : un nom, cela s'imite.
pub fn est_le_portail(prise: &UnixStream) -> bool {
    let fichier = |f: &str| std::fs::metadata(f).map(|m| (m.dev(), m.ino())).ok();
    let mut qui = libc::ucred { pid: 0, uid: 0, gid: 0 };
    let mut taille = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY : le noyau n'écrit que dans la structure qu'on lui donne, et sa taille est juste.
    let lu = unsafe { libc::getsockopt(prise.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, ptr::from_mut(&mut qui).cast::<c_void>(), &mut taille) };
    let portail = fichier(PORTAIL);
    lu == 0 && portail.is_some() && fichier(&format!("/proc/{}/exe", qui.pid)) == portail
}

impl Partage {
    pub fn new(dh: &DisplayHandle) -> Self {
        dh.create_global::<Bureau, ZwlrScreencopyManagerV1, _>(3, ());
        Self::default()
    }

    pub fn oublie(&mut self) {
        self.dessin = None;
    }

    pub fn filme(&self) -> bool {
        self.film.is_some()
    }

    fn vivant(s: &Suivi) -> bool {
        s.tampon.is_alive() || s.quand.is_some_and(|q| q.elapsed() < SECONDE)
    }

    /// Une appli peut voir l'écran en ce moment.
    fn regarde(&self) -> Option<ClientId> {
        self.suivis.iter().find(|s| self.film.as_ref().is_none_or(|f| f.client != s.client) && Self::vivant(s)).map(|s| s.client.clone())
    }

    /// Dessine l'écran une deuxième fois, dans le tampon de celui qui regarde.
    fn copie(&mut self, carte: &mut GlesRenderer, v: &Vue, dalle: Size<i32, Physical>, sens: Transform, morceaux: &[Morceau]) -> Result<(), Erreur> {
        let d = v.trame.data::<Demande>().ok_or("demande perdue")?;
        let (z, t) = (d.zone, Size::<i32, Buffer>::from((dalle.w, dalle.h)));
        if !Rectangle::from_size(dalle).contains_rect(z) {
            return Err("l'écran a changé de taille".into());
        }
        let mut degats = OutputDamageTracker::new(dalle, 1.0, sens);
        // shortcut: la souris est toujours dans l'image, même si l'appli n'en veut pas. À faire si une visio la montre en double.
        if let Ok(tampon) = get_dmabuf(&v.tampon) {
            if !d.entier || tampon.size() != t {
                return Err("tampon d'une autre taille".into());
            }
            let mut tampon = tampon.clone();
            let mut cible = carte.bind(&mut tampon)?;
            degats.render_output(carte, &mut cible, 0, morceaux, FOND)?.sync.wait().map_err(|_| "dessin interrompu")?;
        } else {
            let mut toile = match self.toile.take().filter(|x| x.size() == t) {
                Some(x) => x,
                None => carte.create_buffer(Fourcc::Abgr8888, t)?,
            };
            let lu = {
                let mut cible = carte.bind(&mut toile)?;
                degats.render_output(carte, &mut cible, 0, morceaux, FOND)?;
                carte.copy_framebuffer(&cible, Rectangle::new((z.loc.x, z.loc.y).into(), (z.size.w, z.size.h).into()), Fourcc::Abgr8888)?
            };
            self.toile = Some(toile);
            range(carte.map_texture(&lu)?, &v.tampon, z.size)?;
        }
        let t: Duration = Clock::<Monotonic>::new().now().into();
        v.trame.flags(Flags::empty());
        if v.patiente {
            v.trame.damage(0, 0, z.size.w as u32, z.size.h as u32);
        }
        v.trame.ready((t.as_secs() >> 32) as u32, t.as_secs() as u32, t.subsec_nanos());
        Ok(())
    }
}

const FOND: [f32; 4] = [0.05, 0.1, 0.25, 1.0];

/// Ligne par ligne, dans la mémoire partagée avec l'appli.
fn range(octets: &[u8], tampon: &WlBuffer, t: Size<i32, Physical>) -> Result<(), Erreur> {
    let (l, h) = (t.w as usize * 4, t.h as usize);
    with_buffer_contents_mut(tampon, |ou, place, b| {
        let (pas, debut) = (b.stride as usize, b.offset as usize);
        if (b.width, b.height, b.format) != (t.w, t.h, wl_shm::Format::Xbgr8888) || pas < l || debut + pas * h > place || octets.len() < l * h {
            return Err("tampon d'une autre forme");
        }
        for i in 0..h {
            // SAFETY : on vient de vérifier que chaque ligne tient dans les deux mémoires, qui ne se touchent pas.
            unsafe { ptr::copy_nonoverlapping(octets[i * l..].as_ptr(), ou.add(debut + i * pas), l) };
        }
        Ok(())
    })??;
    Ok(())
}

impl Bureau {
    /// Un écran vient d'être dessiné (seul.rs) : ceux qui le regardent en reçoivent une copie.
    pub fn partage_sers(&mut self, carte: &mut GlesRenderer, sortie: &Output, dalle: Size<i32, Physical>, sens: Transform, morceaux: &[Morceau], change: bool) {
        let (nom, p, mut attente) = (sortie.name(), &mut self.partage, None);
        p.suivis.iter_mut().filter(|s| s.sortie == nom).for_each(|s| s.neuf |= change);
        let suivis = &mut p.suivis;
        let (prets, reste): (Vec<_>, Vec<_>) = std::mem::take(&mut p.vues).into_iter().filter(|v| v.trame.is_alive()).partition(|v| {
            let Some(s) = suivis.iter_mut().find(|s| s.client == v.client && s.sortie == v.sortie && s.sortie == nom) else { return false };
            if v.patiente && !s.neuf {
                return false;
            }
            let trop_tot = s.quand.map_or(Duration::ZERO, |q| PAS.saturating_sub(q.elapsed()));
            if trop_tot.is_zero() {
                (s.neuf, s.quand) = (false, Some(Instant::now()));
            } else {
                attente = Some(trop_tot);
            }
            trop_tot.is_zero()
        });
        p.vues = reste;
        for v in prets {
            if let Err(e) = p.copie(carte, &v, dalle, sens, morceaux) {
                eprintln!("partage : {e}");
                v.trame.failed();
            }
        }
        if let Some(a) = attente {
            let _ = self.boucle.insert_source(Timer::from_duration(a), |_, _, bureau: &mut Bureau| {
                bureau.sale = true;
                TimeoutAction::Drop
            });
        }
    }

    /// Chaque seconde tant qu'on regarde : le temps qui passe, et la pastille qui s'en va.
    fn partage_bat(&mut self) {
        if std::mem::replace(&mut self.partage.bat, true) {
            return;
        }
        self.sale = true;
        let _ = self.boucle.insert_source(Timer::from_duration(SECONDE), |_, _, bureau: &mut Bureau| {
            let p = &mut bureau.partage;
            p.suivis.retain(Partage::vivant);
            bureau.sale = true;
            p.bat = p.film.is_some() || !p.suivis.is_empty();
            if p.bat {
                TimeoutAction::ToDuration(SECONDE)
            } else {
                p.toile = None;
                TimeoutAction::Drop
            }
        });
    }

    // --- L'enregistrement ---

    pub fn film_demarre(&mut self, z: Cadre) {
        match self.film_lance(z) {
            Ok(f) => {
                self.partage.film = Some(f);
                self.partage_bat();
            }
            Err(e) => self.photo_rangee(Retour::Film(Err(e.to_string()))),
        }
    }

    fn film_lance(&mut self, z: Cadre) -> Result<Film, Erreur> {
        let fichier = nom_libre("VIDEOS", "Enregistrements d’écran", "Enregistrement", "mp4")?;
        // Sa prise à lui, déjà branchée : aucune autre appli ne peut se faire passer pour lui.
        let (nous, lui) = UnixStream::pair()?;
        let client = self.display_handle.insert_client(nous, Arc::new(ClientState { voit: true, ..Default::default() }))?.id();
        let mut c = Command::new("wf-recorder");
        c.args(["-c", "libx264", "-x", "yuv420p", "-p", "preset=superfast", "-p", "crf=23", "--audio=@DEFAULT_MONITOR@"]);
        c.args(["-o", &self.space.outputs().next().ok_or("aucun écran")?.name()]);
        let (x, y) = (z.loc.x.round() as i32, z.loc.y.round() as i32);
        let (l, h) = ((z.size.w.round() as i32).min(self.ecran.w - x), (z.size.h.round() as i32).min(self.ecran.h - y));
        if (l, h) != (self.ecran.w, self.ecran.h) {
            c.args(["-g", &format!("{x},{y} {l}x{h}")]);
        }
        c.arg("-f").arg(&fichier).env("WAYLAND_SOCKET", "0").stdin(Stdio::from(OwnedFd::from(lui))).stdout(Stdio::null());
        let mut enfant = c.spawn().map_err(|e| format!("wf-recorder : {e}"))?;
        let (pid, retour) = (enfant.id() as i32, self.photo.retour());
        std::thread::spawn(move || {
            let fin = enfant.wait();
            let plein = std::fs::metadata(&fichier).is_ok_and(|m| m.len() > 0);
            retour.send(Retour::Film(if plein { Ok(fichier) } else { Err(format!("rien n'a été enregistré ({fin:?})")) }))
        });
        println!("film : {l} x {h}");
        Ok(Film { pid, client, debut: Instant::now() })
    }

    /// Le fichier est fermé.
    pub fn film_fini(&mut self) {
        self.partage.film = None;
    }

    // --- Les pastilles de la barre ---

    /// La première commence là, après le bouton des fenêtres.
    pub fn pastilles(&self, x: f64) -> Vec<Cadre> {
        let larges = &self.partage.larges;
        (0..larges.len()).map(|i| cadre(x + larges[..i].iter().map(|l| l + 6.0).sum::<f64>(), 6.0, larges[i], 22.0)).collect()
    }

    /// On touche une pastille : ce qu'elle dit s'arrête.
    pub fn pastille_appuie(&mut self, i: usize) {
        let p = &mut self.partage;
        self.sale = true;
        if p.mots.get(i).is_some_and(|(film, _)| *film) {
            let Some(f) = &p.film else { return };
            // Il ne s'arrête qu'à l'image suivante : elle part tout de suite.
            p.suivis.iter_mut().filter(|s| s.client == f.client).for_each(|s| s.neuf = true);
            // SAFETY : c'est notre enregistreur, et il n'a pas fini : son fil nous l'aurait dit.
            unsafe { libc::kill(f.pid, libc::SIGINT) };
        } else if let Some(c) = p.regarde() {
            println!("partage arrêté");
            p.suivis.retain(|s| s.client != c);
            self.display_handle.backend_handle().kill_client(c, DisconnectReason::ConnectionClosed);
        }
    }

    pub fn pastilles_prepare(&mut self, pinceau: &Pinceau, r: &mut GlesRenderer) {
        let p = &mut self.partage;
        let film = p.film.as_ref().map(|f| f.debut.elapsed().as_secs()).map(|s| (true, format!("{}:{:02}", s / 60, s % 60)));
        let mots: Vec<_> = film.into_iter().chain(p.regarde().map(|_| (false, "Écran partagé".to_string()))).collect();
        if mots == p.mots && (p.dessin.is_some() || mots.is_empty()) {
            return;
        }
        p.larges = mots.iter().map(|(_, m)| largeur(&pinceau.options, &m.replace(|c: char| c.is_ascii_digit(), "0"), 13, 600).ceil() + 38.0).collect();
        let (mut x, mut s) = (0.0, String::new());
        for ((film, m), l) in mots.iter().zip(&p.larges) {
            let fond = hex(if *film { ROUGE } else { BLEU });
            s += &format!(r##"<rect x="{x}" width="{l}" height="22" rx="11" fill="{fond}"/><rect x="{}" y="7" width="8" height="8" rx="2" fill="#fff"/><text x="{}" y="15.5" font-size="13" font-weight="600" fill="#fff">{m}</text>"##, x + 11.0, x + 25.0);
            x += l + 6.0;
        }
        p.mots = mots;
        p.dessin = if x > 0.0 { pinceau.svg(r, format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{x}" height="22">{s}</svg>"#).as_bytes(), (x as u32, 22)) } else { None };
    }

    pub fn pastilles_morceaux(&self, p: &Pinceau, x: f64, m: &mut Vec<Morceau>) {
        if let Some(d) = &self.partage.dessin {
            m.push(p.image(d, Point::from((x, 6.0)), d.taille, 1.0));
        }
    }
}

impl GlobalDispatch<ZwlrScreencopyManagerV1, ()> for Bureau {
    fn bind(_: &mut Self, _: &DisplayHandle, _: &Client, gerant: New<ZwlrScreencopyManagerV1>, _: &(), init: &mut DataInit<'_, Self>) {
        init.init(gerant, ());
    }

    fn can_view(client: Client, _: &()) -> bool {
        client.get_data::<ClientState>().is_some_and(|c| c.voit)
    }
}

impl Dispatch<ZwlrScreencopyManagerV1, ()> for Bureau {
    fn request(bureau: &mut Self, client: &Client, _: &ZwlrScreencopyManagerV1, demande: zwlr_screencopy_manager_v1::Request, _: &(), _: &DisplayHandle, init: &mut DataInit<'_, Self>) {
        use zwlr_screencopy_manager_v1::Request;
        let (trame, ecran, morceau) = match demande {
            Request::CaptureOutput { frame, output, .. } => (frame, output, None),
            Request::CaptureOutputRegion { frame, output, x, y, width, height, .. } => (frame, output, Some(Rectangle::new((x, y).into(), (width.max(0), height.max(0)).into()))),
            _ => return,
        };
        let sortie = Output::from_resource(&ecran);
        let zone = sortie.as_ref().and_then(|s| {
            let dalle = s.current_mode()?.size;
            morceau.map_or(Some(Rectangle::from_size(dalle)), |r| sur_la_dalle(dalle, s.current_transform(), s.current_scale().fractional_scale(), r))
        });
        let nom = sortie.as_ref().map(Output::name);
        let trame = init.init(trame, Demande { sortie, zone: zone.unwrap_or_default(), entier: morceau.is_none() });
        let Some(z) = zone else { return trame.failed() };
        let (l, h) = (z.size.w as u32, z.size.h as u32);
        let annonce = move || {
            trame.buffer(wl_shm::Format::Xbgr8888, l, h, l * 4);
            if trame.version() >= 3 {
                if morceau.is_none() {
                    trame.linux_dmabuf(Fourcc::Xrgb8888 as u32, l, h);
                }
                trame.buffer_done();
            }
        };
        let suivi = bureau.partage.suivis.iter_mut().find(|s| s.client == client.id() && Some(&s.sortie) == nom.as_ref());
        let en_vain = suivi.map_or(0, |s| {
            s.a_vide = s.a_vide.saturating_add(1);
            s.a_vide
        });
        // Deux applis qui regardent ensemble demandent chacune la leur : ce n'est pas encore tourner en rond.
        if en_vain > 4 {
            let _ = bureau.boucle.insert_source(Timer::from_duration(REPOS), move |_, _, _| {
                annonce();
                TimeoutAction::Drop
            });
        } else {
            annonce();
        }
    }
}

impl Dispatch<ZwlrScreencopyFrameV1, Demande> for Bureau {
    fn request(bureau: &mut Self, client: &Client, trame: &ZwlrScreencopyFrameV1, demande: zwlr_screencopy_frame_v1::Request, d: &Demande, _: &DisplayHandle, _: &mut DataInit<'_, Self>) {
        use zwlr_screencopy_frame_v1::Request;
        let (tampon, patiente) = match demande {
            Request::Copy { buffer } => (buffer, false),
            Request::CopyWithDamage { buffer } => (buffer, true),
            _ => return,
        };
        let Some(sortie) = d.sortie.as_ref().map(Output::name) else { return };
        let (client, suivis) = (client.id(), &mut bureau.partage.suivis);
        let i = suivis.iter().position(|s| s.client == client && s.sortie == sortie).unwrap_or_else(|| {
            suivis.push(Suivi { client: client.clone(), sortie: sortie.clone(), tampon: tampon.clone(), neuf: true, quand: None, a_vide: 0 });
            suivis.len() - 1
        });
        // Il revient après une pause : sa première image n'attend pas que l'écran change.
        suivis[i].neuf |= suivis[i].quand.is_some_and(|q| q.elapsed() > SECONDE);
        (suivis[i].tampon, suivis[i].a_vide) = (tampon.clone(), 0);
        bureau.sale |= !patiente || suivis[i].neuf;
        bureau.partage.vues.push(Vue { trame: trame.clone(), tampon, client, sortie, patiente });
        bureau.partage_bat();
    }

    fn destroyed(bureau: &mut Self, _: ClientId, trame: &ZwlrScreencopyFrameV1, _: &Demande) {
        bureau.partage.vues.retain(|v| v.trame != *trame);
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn un_morceau_d_un_ecran_droit_ou_tourne() {
        let (dalle, r) = (Size::from((1920, 1200)), Rectangle::<i32, Logical>::new((8, 80).into(), (400, 200).into()));
        assert_eq!(sur_la_dalle(dalle, Transform::Normal, 1.25, r), Some(Rectangle::new((10, 100).into(), (500, 250).into())));
        // Tourné, il est couché sur la dalle, et toujours dedans.
        let z = sur_la_dalle(dalle, Transform::_90, 1.25, r).unwrap();
        assert_eq!((z.size.w, z.size.h), (250, 500));
        assert!(Rectangle::from_size(dalle).contains_rect(z));
        assert_eq!(sur_la_dalle(dalle, Transform::Normal, 1.25, Rectangle::new((3000, 0).into(), (10, 10).into())), None);
    }
}
