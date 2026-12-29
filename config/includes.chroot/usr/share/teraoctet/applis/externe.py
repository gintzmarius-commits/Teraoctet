"""La zone externe : ou vivent les applis qui ne viennent pas de Flathub.

- Un .deb va dans un petit Debian a part (RACINE), jamais dans le systeme.
- Un .AppImage est deplie dans le dossier personnel, sans mot de passe.
Dans les deux cas l'appli tourne dans un enclos (bubblewrap, l'outil de Flatpak). L'enclos nait avec elle et
disparait avec elle : rien ne tourne quand aucune appli externe n'est ouverte.
- Un .exe ou un .msi passe par windows.py, un .apk par android.py.

    externe.py ouvre CLE LANCEUR [fichiers...]   par les icones, avec les droits de l'utilisateur
    externe.py eteins                            par le bureau, quand la derniere fenetre Android se ferme
    externe.py reveille                          avant d'ouvrir une appli Android (voir android.LANCEUR)
    externe.py admin pose|retire|maj ...         par pkexec (voir /usr/libexec/teraoctet-externe)
"""
import fcntl
import glob
import importlib
import json
import os
import re
import shlex
import shutil
import struct
import subprocess
import sys
import tarfile
import tempfile
import time
import urllib.parse

ZONE = "/var/lib/teraoctet/externe"
COFFRE = ZONE + "/debian"  # ferme pendant une installation : les scripts du paquet y ecrivent en root
RACINE = COFFRE + "/racine"
CHEZ = os.path.expanduser("~/.local/share/teraoctet/externe")
MARCHE = os.environ.get("XDG_RUNTIME_DIR", f"/run/user/{os.getuid()}") + "/teraoctet-externe"
LANCEURS = {"deb": "/usr/local/share/applications"} | dict.fromkeys(("appimage", "exe", "apk"), os.path.expanduser("~/.local/share/applications"))
# Ce qu'une appli attend de trouver dans un Debian de bureau : la carte graphique, le son, et l'ouverture des liens par le vrai bureau.
SANS_FENETRE = (".dll", ".sys", ".scr", ".ocx", ".cpl", ".efi")  # des morceaux de Windows, du meme type qu'un .exe
BASE = "ca-certificates,gpg,tzdata,fontconfig,flatpak-xdg-utils,libgl1,libegl1,libgles2,libgl1-mesa-dri,mesa-vulkan-drivers,libgtk-3-0t64,libpulse0,libasound2-plugins"
NOM = re.compile(r"\w[\w.+-]*", re.A)
FR = os.environ.get("LANG", "").startswith("fr")


class Souci(Exception):
    """args[0] : un mot que la Boutique sait expliquer. args[1] : un detail pour le journal ou le message."""


def module(nom):
    """Windows et Android ne sont charges que si on s'en sert."""
    return importlib.import_module(nom)


def sortie(*c, **k):
    return subprocess.run(c, capture_output=True, check=True, **k).stdout


def fiche_bureau(texte):
    """Le contenu utile d'un fichier .desktop."""
    d, dans = {}, False
    for l in texte.replace("\r", "").split("\n"):
        if l.startswith("["):
            dans = l.strip() == "[Desktop Entry]"
        elif dans and "=" in l and l[0] != "#":
            k, v = l.split("=", 1)
            d.setdefault(k.strip(), " ".join(v.split()))
    return d


# --- Lire un fichier sans rien executer de ce qu'il contient ---
def contenu(chemin):
    """Les noms des fichiers d'un .deb, et le contenu de ses .desktop et de ses icones. Une seule lecture : un gros paquet prend plusieurs secondes."""
    noms, garde = [], {}
    p = subprocess.Popen(["dpkg-deb", "--fsys-tarfile", chemin], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    with p, tarfile.open(fileobj=p.stdout, mode="r|") as t:
        for m in t:
            noms.append("/" + m.name.removeprefix(".").strip("/"))
            if m.isfile() and m.size < 2 << 20 and re.search(r"\.desktop$|/(icons|pixmaps)/.*\.(png|svg)$|^/opt/([^/]+/){1,2}[^/]+\.(png|svg)$", noms[-1]):
                garde[noms[-1]] = t.extractfile(m).read()
        while p.stdout.read(1 << 16):  # la fin du fichier, sinon dpkg-deb croit qu'on l'a coupe
            pass
    if p.returncode:
        raise subprocess.CalledProcessError(p.returncode, "dpkg-deb")
    return noms, garde


def _deb(chemin):
    try:
        t = sortie("dpkg-deb", "-f", chemin, text=True, errors="replace")
        fichiers, garde = contenu(chemin)
    except (subprocess.CalledProcessError, tarfile.TarError) as e:
        raise Souci("format") from e
    c = dict(l.split(": ", 1) for l in t.split("\n") if ": " in l and l[0] != " ")
    if not NOM.fullmatch(c.get("Package", "")):
        raise Souci("format")
    if c.get("Architecture") not in ("amd64", "all"):
        raise Souci("processeur")

    a = lambda motif: any(re.match(motif, x) for x in fichiers)
    demande = " ".join(c.get(k, "") for k in ("Depends", "Pre-Depends", "Recommends"))
    bureaux = [x for x in fichiers if x.endswith(".desktop") and "/autostart/" not in x]
    f = {"genre": "deb", "id": c["Package"], "nom": c["Package"], "version": c.get("Version", ""), "auteur": re.sub(r"\s*<.*", "", c.get("Maintainer", "")), "detail": c.get("Description", ""),
         "refus": "", "service": a(r"(/usr)?/lib/systemd/system/[^/]*\.(service|socket)$|/etc/init\.d/.")}
    if re.search(r"\b(dkms|linux-(headers|image|modules))", demande) or a(r"(/usr)?/lib/(modules|firmware)/.|/usr/src/[^/]+/dkms\.conf|(/usr/lib|/opt/.*)/cups/(filter|backend|driver)/.|/usr/share/(cups/model|ppd)/.|/boot/."):
        f["refus"] = "pilote"
    elif not bureaux:
        f["refus"] = "sans-appli"
    d = fiche_bureau(garde.get(sorted(bureaux, key=lambda x: ("/usr/share/applications/" not in x, len(x)))[0], b"").decode(errors="replace")) if bureaux else {}
    i = re.sub(r"\.(png|svg|xpm)$", "", os.path.basename(d.get("Icon", "")))
    # Chrome, Edge et leurs cousins ne posent leur icone qu'a l'installation : avant, elle s'appelle product_logo.
    images = [x for x in garde if i and re.fullmatch(re.escape(i) + r"\.(png|svg)", os.path.basename(x)) and "symbolic" not in x] or [x for x in garde if re.search(r"/product_logo_\d+\.png$", x)]
    return f, d, garde[meilleure(images)] if images else b""


def _appimage(chemin):
    """L'endroit ou commence l'image compressee : juste apres le petit programme du debut."""
    with open(chemin, "rb") as o:
        t = o.read(64)
        if len(t) < 64 or t[:4] != b"\x7fELF" or t[4] != 2:
            raise Souci("format")
        if struct.unpack_from("<H", t, 18)[0] != 62:
            raise Souci("processeur")
        taille, nombre = struct.unpack_from("<HH", t, 58)
        debut = struct.unpack_from("<Q", t, 40)[0] + taille * nombre
        o.seek(debut)
        if o.read(4) != b"hsqs":
            raise Souci("format")
    return debut


def deplie(chemin, vers, *motifs):
    """Sort des fichiers d'un .AppImage, dans un enclos sans reseau qui ne peut ecrire que dans le dossier de « vers »."""
    haut = os.path.dirname(vers)
    r = subprocess.run(["bwrap", "--unshare-all", "--die-with-parent", "--ro-bind", "/", "/", "--dev", "/dev", "--bind", haut, haut,
                        "unsquashfs", "-q", "-n", "-no-xattrs", "-o", str(_appimage(chemin)), "-d", vers, chemin, *motifs], capture_output=True, text=True)
    if r.returncode and not motifs:
        raise Souci("place" if "space" in r.stderr.lower() else "format", r.stderr[-400:])
    subprocess.run(["chmod", "-R", "u+rwX", vers], capture_output=True)


def dedans(racine, chemin):
    """Le vrai fichier derriere les raccourcis, s'il reste dans racine."""
    r = os.path.realpath(chemin)
    return r if r.startswith(os.path.realpath(racine) + "/") and os.path.isfile(r) else None


def meilleure(images):
    """La plus grande image : les dossiers s'appellent 256x256, 48x48..."""
    def note(x):
        m = re.search(r"/(\d+)x\d+|_(\d+)\.png$", x)
        return int(m[1] or m[2]) if m else 1000 if x.endswith(".svg") else 128
    return max(images, key=note)


def examine(chemin):
    """Tout ce que la fenetre d'installation montre. Souci si le fichier est illisible."""
    if chemin.lower().endswith(SANS_FENETRE):
        raise Souci("sans-appli")
    if chemin.lower().endswith((".exe", ".msi")):
        return module("windows").examine(chemin)
    if chemin.lower().endswith(".apk"):
        return module("android").examine(chemin)
    if chemin.lower().endswith(".deb"):
        f, d, image = _deb(chemin)
        f["image"] = image
    else:
        with tempfile.TemporaryDirectory() as t:
            v = t + "/a"
            deplie(chemin, v, "*.desktop", "*.png", "*.svg", ".DirIcon", "usr/share/applications", "usr/share/icons/hicolor")
            bureaux = [x for x in (dedans(v, x) for x in sorted(glob.glob(v + "/*.desktop")) + sorted(glob.glob(v + "/usr/share/applications/*.desktop"))) if x]
            d = fiche_bureau(open(bureaux[0], encoding="utf8", errors="replace").read()) if bureaux else {}
            i = glob.escape(re.sub(r"\.(png|svg|xpm)$", "", os.path.basename(d.get("Icon", ""))) or "?")
            images = [x for x in glob.glob(f"{v}/{i}.*") + glob.glob(f"{v}/usr/share/icons/hicolor/*/apps/{i}.*") if x.endswith((".png", ".svg"))]
            im = next((x for x in (dedans(v, x) for x in ([meilleure(images)] if images else []) + [v + "/.DirIcon"]) if x), None)
            image = open(im, "rb").read() if im else b""
        nom = d.get("Name") or re.split(r"[-_ ]v?\d|\.appimage", os.path.basename(chemin), flags=re.I)[0]
        f = {"genre": "appimage", "id": re.sub(r"[^a-z0-9]+", "-", nom.lower()).strip("-") or "appli", "nom": nom, "version": d.get("X-AppImage-Version", ""), "auteur": "", "detail": "",
             "refus": "", "service": False, "image": image, "bureau": d}
    langue = os.environ.get("LANG", "")[:2]
    f["nom"] = d.get(f"Name[{langue}]") or d.get("Name") or f["nom"]
    f["detail"] = d.get(f"Comment[{langue}]") or d.get("Comment") or f["detail"]
    f |= {"chemin": chemin, "cle": f["genre"] + ":" + f["id"], "taille": os.path.getsize(chemin), "origine": origine(chemin)}
    return f


def origine(chemin):
    """Le site d'ou vient le fichier, si le navigateur l'a note."""
    for cle in ("metadata::download-uri", "xattr::xdg.origin.url"):
        r = subprocess.run(["gio", "info", "-a", cle, chemin], capture_output=True, text=True).stdout
        m = re.search(re.escape(cle) + r": (\S+)", r)
        if m:
            return urllib.parse.urlparse(m[1].replace("\\x3a", ":")).hostname or ""
    return ""


# --- Ce qui est installe, ce qui est ouvert ---
def installees():
    r = {}
    for f in sorted(glob.glob(ZONE + "/applis/*.json") + glob.glob(CHEZ + "/applis/*.json")):
        try:
            a = json.load(open(f, encoding="utf8"))
            r[a["genre"] + ":" + a["id"]] = a
        except (OSError, ValueError, KeyError) as e:
            print("externe :", f, e, file=sys.stderr)
    return r


def _etat(f):
    """Les notes de bubblewrap : le numero de l'enclos, puis comment l'appli s'est arretee."""
    d = {}
    try:
        for l in open(f, encoding="utf8"):
            d |= json.loads(l)
    except (OSError, ValueError):
        pass
    return d


def ouverte(cle):
    return any(os.path.exists(f"/proc/{_etat(f).get('child-pid', 0)}") for f in glob.glob(f"{MARCHE}/{glob.escape(cle.replace(':', '-'))}@*.json"))


def lanceur(a):
    """Le fichier .desktop a ouvrir quand on clique sur l'appli dans la Boutique."""
    l = sorted(a["lanceurs"].values(), key=lambda l: l["cache"])
    return f"{LANCEURS[a['genre']]}/{l[0]['fichier']}" if l else ""


# --- Poser les icones ---
def pris(nom, ou):
    """Vrai si une autre appli s'appelle deja comme ca : une appli externe ne doit jamais prendre la place d'une vraie."""
    dossiers = ["/usr/share", "/var/lib/flatpak/exports/share", "/usr/local/share", os.path.expanduser("~/.local/share")]
    return any(os.path.exists(f"{d}/applications/{nom}") for d in dossiers if d + "/applications" != ou)


def ecrit_icone(a, base, d, image):
    """Pose l'icone dans le panneau des applis. La commande de l'original n'est jamais reprise : la notre ouvre l'enclos."""
    ou, haut = LANCEURS[a["genre"]], ZONE if a["genre"] == "deb" else CHEZ
    os.makedirs(ou, exist_ok=True)
    os.makedirs(haut + "/icones", exist_ok=True)
    nom = base + ".desktop"
    if pris(nom, ou):
        nom = "externe-" + nom
    f = "application-x-executable"
    if image:
        f = f"{haut}/icones/{a['id']}@{base}.{'png' if image[:4] == bytes([137, 80, 78, 71]) else 'svg'}"
        with open(f, "wb") as o:
            o.write(image)
    l = ["[Desktop Entry]", "Type=Application", "Version=1.0"]
    l += [f"{k}={v}" for k, v in d.items() if re.fullmatch(r"(Name|GenericName|Comment|Keywords)(\[[\w@.]+\])?|Categories|MimeType|StartupWMClass|StartupNotify|NoDisplay", k)]
    if not d.get("Name"):
        l.append("Name=" + a["nom"])
    veut = re.search(r"%[uUfF]", d.get("Exec", "")) or a["genre"] == "appimage"
    l += [f"Icon={f}", f"Exec=/usr/bin/teraoctet-externe {a['genre']}:{a['id']} {base}{' %U' if veut else ''}", "Terminal=false", f"X-Teraoctet-Externe={a['genre']}:{a['id']}"]
    with open(f"{ou}/{nom}", "w", encoding="utf8") as o:
        o.write("\n".join(l) + "\n")
    cache = d.get("NoDisplay", "").lower() == "true"
    a["lanceurs"][base] = {"exec": d.get("Exec", ""), "chemin": d.get("Path", ""), "fichier": nom, "cache": cache}
    if image and not (cache and a["image"]):
        a["image"] = f


def efface_icones(a):
    haut = ZONE if a["genre"] == "deb" else CHEZ
    for f in [f"{LANCEURS[a['genre']]}/{l['fichier']}" for l in a["lanceurs"].values()] + glob.glob(f"{haut}/icones/{glob.escape(a['id'])}@*"):
        if os.path.lexists(f):
            os.unlink(f)
    a["lanceurs"], a["image"] = {}, ""


def note(a, haut):
    os.makedirs(haut + "/applis", exist_ok=True)
    f = f"{haut}/applis/{a['id']}.json"
    with open(f + ".tmp", "w", encoding="utf8") as o:
        json.dump(a, o, ensure_ascii=False, indent=1)
    os.replace(f + ".tmp", f)
    subprocess.run(["update-desktop-database", "-q", LANCEURS[a["genre"]]])


def resume(f, site):
    return {k: f[k] for k in ("genre", "id", "nom", "version", "auteur", "detail")} | {"origine": site, "lanceurs": {}, "image": "", "bus": []}


# Une appli GTK refuse de demarrer si elle ne peut pas prendre son nom sur le bus de messages. On cherche ce nom dans ses fichiers.
BUS = r"\b(com|org|io|net|dev|app|me|page|info|xyz|fr|de|eu|uk|ch|nl|it|es|be|ca|us)(\.[A-Za-z_][A-Za-z0-9_-]*){2,5}"


def noms_de_bus(trouves, a):
    court = lambda x: re.sub(r"[^a-z0-9]", "", x.lower())
    mots = [m for m in {court(a["id"]), court(a["nom"]), *map(court, a["lanceurs"])} if len(m) > 2]
    return sorted({n for n in trouves.split() if any(m in court(n) for m in mots)} | {b for b in a["lanceurs"] if re.fullmatch(BUS, b)}, key=len)[:40]


# --- Les .AppImage : tout se passe dans le dossier personnel ---
def pose_appimage(f):
    if ouverte(f["cle"]):
        raise Souci("ouverte")
    images = CHEZ + "/images"
    os.makedirs(images, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=images, prefix=".neuf-", ignore_cleanup_errors=True) as t:
        neuf = t + "/a"
        deplie(f["chemin"], neuf)
        if not os.path.exists(neuf + "/AppRun"):
            raise Souci("format")
        shutil.rmtree(f"{images}/{f['id']}", ignore_errors=True)
        os.rename(neuf, f"{images}/{f['id']}")
    a = resume(f, f["origine"])
    ecrit_icone(a, f["id"], f["bureau"], f["image"])
    a["bus"] = noms_de_bus(subprocess.run(["grep", "-rahoE", "--", BUS, f"{images}/{f['id']}"], capture_output=True, text=True, errors="replace").stdout, a)
    note(a, CHEZ)


def retire_appimage(ident):
    a = installees()["appimage:" + ident]
    efface_icones(a)
    os.unlink(f"{CHEZ}/applis/{ident}.json")
    shutil.rmtree(f"{CHEZ}/images/{ident}", ignore_errors=True)
    subprocess.run(["update-desktop-database", "-q", LANCEURS["appimage"]])


def maison(cle):
    """Le faux dossier personnel de l'appli : ses reglages, ranges a part des tiens."""
    return f"{CHEZ}/maisons/{cle.replace(':', '-')}"


# --- Ouvrir une appli dans son enclos ---
def previens(titre, corps):
    from gi.repository import Gio, GLib
    Gio.bus_get_sync(Gio.BusType.SESSION).call_sync("org.freedesktop.Notifications", "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "Notify",
                                                    GLib.Variant("(susssasa{sv}i)", ("Teraoctet", 0, "org.teraoctet.Boutique", titre, corps, [], {}, -1)), None, Gio.DBusCallFlags.NONE, 5000, None)


def fond(a):
    liens = [x for n in ("bin", "sbin", "lib", "lib64") for x in ("--symlink", "usr/" + n, "/" + n)]
    if a["genre"] == "appimage":  # elle apporte presque tout, et prend le reste au systeme, sans pouvoir l'ecrire
        return ["--ro-bind", "/usr", "/usr", "--ro-bind", "/usr/libexec/teraoctet-lance-direct", "/usr/bin/systemd-run", *liens, "--ro-bind", "/etc", "/etc", "--tmpfs", "/var/tmp", "--ro-bind", f"{CHEZ}/images/{a['id']}", "/opt/appimage"]
    direct = ["--ro-bind", "/usr/libexec/teraoctet-lance-direct", "/usr/bin/systemd-run"] if os.path.exists(RACINE + "/usr/bin/systemd-run") else []
    return [x for d in ("usr", "etc", "opt", "var") for x in ("--ro-bind", f"{RACINE}/{d}", "/" + d)] + [*direct,
        *liens, "--tmpfs", "/var/tmp", *[x for f in ("/usr/lib/locale", "/etc/passwd", "/etc/group") for x in ("--ro-bind", f, f)]]


def partages(chez):
    """Ce que tu vois dans Fichiers : tes dossiers, tes fichiers, les cles USB. Pas ce qui est cache : les mots de passe y sont.
    Pas ~/bin non plus : le systeme lance ce qui s'y trouve."""
    r = [f"{chez}/{n}" for n in sorted(os.listdir(chez)) if n[0] != "." and n != "bin"]
    try:
        ailleurs = re.findall(r'^XDG_\w+_DIR="(/.*)"', open(chez + "/.config/user-dirs.dirs", encoding="utf8").read(), re.M)
    except OSError:
        ailleurs = []
    return [d for d in r + ailleurs + ["/media", "/run/media", "/mnt"] if os.path.exists(d)]


def filtre_messages(prive, noms):
    """L'appli ne parle qu'aux services listes ici : sans ce filtre, elle pourrait demander au bureau de lancer n'importe quoi hors de l'enclos."""
    portail, ici = "org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop"
    regles = [f"--call={portail}=org.freedesktop.portal.{i}.*@{ici}" for i in ("Settings", "OpenURI", "Email", "Notification", "Inhibit", "FileChooser", "Print", "NetworkMonitor", "ProxyResolver", "Screenshot", "ScreenCast", "Camera")]
    regles += [f"--call={portail}=org.freedesktop.portal.{i}.*@{ici}/*" for i in ("Request", "Session")]
    regles += [f"--call={portail}=org.freedesktop.DBus.{i}.*@{ici}" for i in ("Properties", "Introspectable")]
    regles += [f"--broadcast={portail}=*@{ici}", f"--broadcast={portail}=*@{ici}/*", "--talk=org.freedesktop.Notifications", "--talk=org.kde.StatusNotifierWatcher", "--own=org.kde.*", "--own=org.mpris.MediaPlayer2.*"]
    services = {os.path.basename(f).removesuffix(".service") for d in ("/usr/share", "/var/lib/flatpak/exports/share") for f in glob.glob(d + "/dbus-1/services/*.service")}
    regles += ["--own=" + n for n in noms if n not in services and not re.match(r"org\.(freedesktop|teraoctet|gtk|a11y|gnome\.(Shell|Mutter|SettingsDaemon|SessionManager|ScreenSaver|keyring))\b", n)]
    lit, ecrit = os.pipe()
    subprocess.Popen(["xdg-dbus-proxy", f"--fd={ecrit}", os.environ["DBUS_SESSION_BUS_ADDRESS"], prive, "--filter", *regles], pass_fds=(ecrit,), start_new_session=True)
    os.close(ecrit)
    os.read(lit, 1)  # pret. Le filtre s'arrete quand l'enclos ferme l'autre bout.
    return lit


def ouvre(cle, base, args):
    a = installees()[cle]
    if a["genre"] == "exe":
        return module("windows").ouvre(a, base, [urllib.parse.unquote(urllib.parse.urlparse(x).path) if x.startswith("file://") else x for x in args])
    if a["genre"] == "deb" and not os.access(RACINE, os.X_OK):
        return previens(a["nom"], "Une installation est en cours. Rouvre l'appli dans un instant." if FR else "An installation is in progress. Open the app again in a moment.")
    l, chez, marche, chezelle = a["lanceurs"][base], os.path.expanduser("~"), os.path.dirname(MARCHE), maison(cle)
    # /tmp est partage entre deux fenetres de la meme appli : Chrome y laisse de quoi se retrouver.
    os.makedirs(chezelle + "/.config", exist_ok=True)
    os.makedirs(chezelle + "/.tmp", exist_ok=True)
    os.makedirs(MARCHE, mode=0o700, exist_ok=True)
    fichiers = [urllib.parse.unquote(urllib.parse.urlparse(x).path) if x.startswith("file://") else x for x in args]
    commande = []
    for m in shlex.split(l["exec"]) or [""]:
        if re.fullmatch(r"%[uUfF]", m):
            commande += fichiers
        elif not re.fullmatch(r"%[a-zA-Z]", m):
            commande.append(m.replace("%%", "%"))
    if a["genre"] == "appimage":  # la commande ecrite dans l'image est relative a elle-meme : c'est toujours AppRun qui demarre
        commande = ["/opt/appimage/AppRun", *commande[1:]] + ([] if re.search(r"%[uUfF]", l["exec"]) else fichiers)

    etat = f"{MARCHE}/{cle.replace(':', '-')}@{os.getpid()}"
    fil = filtre_messages(etat + ".bus", a["bus"])
    c = [*fond(a), "--proc", "/proc", "--dev", "/dev", "--bind", chezelle + "/.tmp", "/tmp", "--tmpfs", "/run", "--perms", "0700", "--dir", marche,
         "--unshare-user", "--unshare-pid", "--unshare-uts", "--unshare-cgroup-try", "--new-session", "--sync-fd", str(fil),
         "--ro-bind-try", "/run/NetworkManager", "/run/NetworkManager", "--bind", chezelle, chez]
    for d in ("block", "bus", "class", "dev", "devices"):
        c += ["--ro-bind-try", "/sys/" + d, "/sys/" + d]
    for d in ["/dev/dri", *glob.glob("/dev/video*"), *glob.glob("/dev/nvidia*")]:
        c += ["--dev-bind-try", d, d]
    vus = partages(chez)
    # Un fichier ouvert expres avec l'appli, meme hors des dossiers partages.
    vus += [f for f in fichiers if re.match(r"/(?!usr/|etc/|opt/|var/|proc/|sys/|dev/)", f) and os.path.isfile(f) and not any(f == d or f.startswith(d + "/") for d in vus)]
    for d in vus:
        c += ["--bind", d, d]
    c += ["--ro-bind-try", chez + "/.config/user-dirs.dirs", chez + "/.config/user-dirs.dirs"]
    for d in ("themes", "icons", "fonts"):  # l'appli ressemble aux autres
        c += ["--ro-bind", "/usr/share/" + d, "/run/hote/share/" + d]
    c += ["--ro-bind", etat + ".bus", marche + "/bus", "--ro-bind-try", marche + "/pulse/native", marche + "/pulse/native"]
    e = {k: os.environ[k] for k in ("LANG", "LANGUAGE", "USER", "LOGNAME", "XCURSOR_THEME", "XCURSOR_SIZE", "DISPLAY", "XAUTHORITY", "DESKTOP_STARTUP_ID", "XDG_CURRENT_DESKTOP") if k in os.environ}
    ecran = "/tmp/.X11-unix/X" + e.get("DISPLAY", ":0").split(":")[-1].split(".")[0]
    c += ["--ro-bind-try", ecran, ecran]
    if "XAUTHORITY" in e:
        c += ["--ro-bind-try", e["XAUTHORITY"], e["XAUTHORITY"]]
    # Par X11, c'est le bureau qui dessine le cadre : feu tricolore et coins ronds, comme pour Flathub (voir teraoctet-fenetres).
    e |= {"HOME": chez, "PATH": "/usr/libexec/flatpak-xdg-utils:/usr/local/bin:/usr/bin:/bin:/usr/games", "SHELL": "/bin/sh", "TERM": "dumb",
          "XDG_RUNTIME_DIR": marche, "XDG_SESSION_TYPE": "x11", "GDK_BACKEND": "x11", "QT_QPA_PLATFORM": "xcb", "NO_AT_BRIDGE": "1",
          "DBUS_SESSION_BUS_ADDRESS": f"unix:path={marche}/bus", "PULSE_SERVER": f"unix:{marche}/pulse/native",
          "XDG_DATA_DIRS": "/usr/local/share:/usr/share:/run/hote/share", "XCURSOR_PATH": "/run/hote/share/icons:/usr/share/icons",
          "TZ": os.path.realpath("/etc/localtime").partition("/zoneinfo/")[2] or "UTC"}
    if a["genre"] == "appimage":
        e["APPDIR"] = "/opt/appimage"
    c.append("--clearenv")
    for k, v in e.items():
        c += ["--setenv", k, v]
    c += ["--chdir", l["chemin"] if l["chemin"].startswith("/") and a["genre"] == "deb" else chez]
    with open(etat + ".json", "w") as j:
        p = subprocess.Popen(["bwrap", "--json-status-fd", str(j.fileno()), *c, "--", *commande], pass_fds=(j.fileno(), fil))
    os.close(fil)
    while p.poll() is None and "child-pid" not in _etat(etat + ".json"):
        time.sleep(.02)
    # Python laisse la place a un tout petit programme, qui attend la fin de l'enclos puis range.
    attend = 'tail --pid="$1" -s 3 -f /dev/null; exec /usr/bin/python3 -I "$2" range "$3" "$4" "$5"'
    os.execvp("sh", ["sh", "-c", attend, "sh", str(_etat(etat + ".json").get("child-pid", 0) or p.pid), os.path.abspath(__file__), cle, etat, str(time.time())])


def range_apres(cle, etat, debut):
    """L'appli est fermee : ce qu'elle a enregistre a la racine de son faux dossier personnel va dans le vrai."""
    code = _etat(etat + ".json").get("exit-code", 1)
    for f in (etat + ".json", etat + ".bus"):
        if os.path.lexists(f):
            os.unlink(f)
    chez, ici = os.path.expanduser("~"), maison(cle)
    for n in os.listdir(ici):
        f, vers = f"{ici}/{n}", f"{chez}/{n}"
        if n[0] == "." or n == "bin" or os.path.islink(f):  # un raccourci pourrait pointer vers un dossier cache
            continue
        if os.path.isdir(f) and not os.listdir(f):
            os.rmdir(f)
        elif os.path.isfile(f) and not os.path.getsize(f):
            os.unlink(f)
        else:
            nom, k = vers, 2
            while os.path.lexists(vers):
                t, x = os.path.splitext(nom)
                vers, k = f"{t} ({k}){x}", k + 1
            os.rename(f, vers)
    if not ouverte(cle):
        shutil.rmtree(ici + "/.tmp", ignore_errors=True)
    if code and time.time() - float(debut) < 8:
        previens(installees().get(cle, {}).get("nom", cle), "Fermée dès l'ouverture : peut-être incompatible." if FR else "Closed right away: it may not be compatible.")


# --- Avec le mot de passe : le petit Debian des .deb ---
def interieur(*commande, avec=(), lance=subprocess.run, **k):
    """Une commande dans le Debian a part. Les scripts d'un .deb y sont « root », mais sans pouvoir sur le vrai PC : ni disques, ni reglages, ni services."""
    droits = [x for d in ("CHOWN", "DAC_OVERRIDE", "FOWNER", "FSETID", "SETGID", "SETUID", "KILL") for x in ("--cap-add", "CAP_" + d)]
    # Ces scripts ont le numero du vrai root : sans ca, ils changeraient les reglages du noyau, et sortiraient par la. bwrap ne protege pas /proc/sys tout seul.
    fige = [x for n in os.listdir("/proc") if not n.isdigit() and not os.path.islink("/proc/" + n) for x in ("--ro-bind-try", "/proc/" + n, "/proc/" + n)]
    # 1777 : apt telecharge avec un compte a lui, qui doit pouvoir ecrire dans /tmp.
    return lance(["bwrap", "--bind", RACINE, "/", "--proc", "/proc", *fige, "--dev", "/dev", "--tmpfs", "/run", "--perms", "1777", "--tmpfs", "/tmp", "--ro-bind-try", "/run/NetworkManager", "/run/NetworkManager", *avec,
                  "--unshare-pid", "--unshare-ipc", "--unshare-uts", "--unshare-cgroup-try", "--die-with-parent", "--cap-drop", "ALL", *droits, "--clearenv",
                  "--setenv", "PATH", "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin", "--setenv", "HOME", "/root", "--setenv", "LANG", "C.UTF-8", "--setenv", "DEBIAN_FRONTEND", "noninteractive", "--chdir", "/", "--", *commande], **k)


def dedans_lit(*commande):
    return interieur(*commande, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL).stdout.decode(errors="replace")


def avance(p):
    print("AVANCE", round(p), flush=True)


def prepare():
    """Le petit Debian, telecharge la premiere fois qu'on en a besoin."""
    if os.path.isdir(RACINE):
        return
    if shutil.disk_usage(ZONE).free < 2 << 30:
        raise Souci("place")
    neuf = COFFRE + "/neuf"
    shutil.rmtree(neuf, ignore_errors=True)
    etapes = ["running apt-get update", "downloading packages", "extracting archives", "installing essential", "installing remaining", "cleaning package"]
    p = subprocess.Popen(["mmdebstrap", "--variant=apt", "--mode=root", "--include=" + BASE, '--aptopt=APT::Install-Recommends "false"', '--aptopt=Acquire::Languages "none"',
                          "--dpkgopt=path-exclude=/usr/share/doc/*", "--dpkgopt=path-exclude=/usr/share/man/*", "trixie", neuf], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
    fin = []
    for l in p.stderr:
        fin = [*fin[-20:], l]
        n = next((n for n, e in enumerate(etapes) if e in l), None)
        if n is not None:
            avance(2 + n * 11)
    if p.wait():
        shutil.rmtree(neuf, ignore_errors=True)
        raise Souci("reseau", "".join(fin))

    def ecrit(f, t, m=0o644):
        if os.path.lexists(neuf + f):
            os.unlink(neuf + f)
        with open(neuf + f, "w") as o:
            o.write(t)
        os.chmod(neuf + f, m)
    ecrit("/usr/sbin/policy-rc.d", "#!/bin/sh\nexit 101\n", 0o755)  # aucun service ne demarre ici
    ecrit("/etc/fonts/local.conf", '<?xml version="1.0"?>\n<!DOCTYPE fontconfig SYSTEM "fonts.dtd">\n<fontconfig><dir>/run/hote/share/fonts</dir></fontconfig>\n')
    ecrit("/etc/asound.conf", "pcm.!default { type pulse }\nctl.!default { type pulse }\n")
    ecrit("/etc/hosts", "127.0.0.1 localhost\n::1 localhost\n")
    ecrit("/etc/machine-id", os.urandom(16).hex() + "\n")
    os.unlink(neuf + "/etc/resolv.conf") if os.path.lexists(neuf + "/etc/resolv.conf") else None
    os.symlink("/run/NetworkManager/resolv.conf", neuf + "/etc/resolv.conf")
    os.rename(neuf, RACINE)


def bureaux_de(paquet, avant=()):
    """Toutes les fiches d'applis du petit Debian, puis celles de ce paquet, y compris celles que ses scripts ajoutent."""
    tous = dedans_lit("sh", "-c", "ls /usr/share/applications/*.desktop /usr/local/share/applications/*.desktop 2>/dev/null").split()
    maitre = {x: dedans_lit("dpkg-query", "-S", x).partition(":")[0] for x in tous}
    return tous, [x for x in tous if maitre[x] == paquet or not maitre[x] and x not in avant]


def expose(a, bureaux):
    """Les icones des applis du paquet, dans le vrai panneau des applis."""
    lit = lambda x: interieur("cat", x, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL).stdout
    efface_icones(a)
    for b in bureaux:
        base, d = os.path.basename(b).removesuffix(".desktop"), fiche_bureau(lit(b).decode(errors="replace"))
        if not NOM.fullmatch(base) or d.get("Type", "Application") != "Application" or not d.get("Exec") or d.get("Terminal", "").lower() == "true":
            continue
        i, images = re.sub(r"\.(png|svg|xpm)$", "", d.get("Icon", "")), []
        if d.get("Icon", "").startswith("/"):
            images = [d["Icon"]]
        elif i:
            images = [x for x in dedans_lit("find", "/usr/share/icons/hicolor", "/usr/share/pixmaps", "/usr/local/share/icons", "-name", re.sub(r"[*?\[\]\\]", "", i) + ".*").split("\n") if x.endswith((".png", ".svg"))]
        ecrit_icone(a, base, d, lit(meilleure(images)) if images else b"")
    if a["lanceurs"]:
        a["bus"] = noms_de_bus(dedans_lit("sh", "-c", 'dpkg -L "$0" | while IFS= read -r f; do test -f "$f" && printf "%s\\n" "$f"; done | xargs -d "\\n" grep -ahoE -- "$1" | sort -u', a["id"], BUS), a)
        note(a, ZONE)


def apt(*c, avec=(), de=0, a=0):
    """apt dans le Debian a part, avec son avancement de « de » a « a »."""
    p = interieur("apt-get", "-y", "-q", "-o", "APT::Status-Fd=1", "-o", "Dpkg::Options::=--force-confdef", "-o", "Dpkg::Options::=--force-confold", *c, avec=avec,
                  lance=subprocess.Popen, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")
    fin = []
    for l in p.stdout:
        m = re.match(r"(dl|pm)status:[^:]*:([\d.]+):", l)
        if m and a:
            avance(de + (a - de) * (float(m[2]) / 200 + (.5 if m[1] == "pm" else 0)))
        elif not m:
            fin = [*fin[-60:], l]
    if p.wait():
        t = "".join(fin)
        print(t, file=sys.stderr)
        m = re.search(r"Depends: ([\w.+-]+)[^\n]*(?:not installable|not going to be installed)", t)
        raise Souci("depend", m[1]) if m else Souci("reseau" if re.search("Failed to fetch|resolve", t) else "place" if "space" in t else "echec")


def lit_depots():
    """Un depot en panne ou mal signe ne doit bloquer ni les autres, ni une installation."""
    try:
        apt("update")
    except Souci:
        pass


def enleve_paquet(ident):
    if glob.glob(ZONE + "/applis/*.json"):
        apt("purge", "--autoremove", ident)
    else:
        shutil.rmtree(RACINE)  # plus aucune appli : tout le Debian a part s'en va avec la derniere


def admin(action, *args):
    os.umask(0o022)
    if action.startswith("android-"):
        return module("android").admin(action, *args)
    os.makedirs(COFFRE, exist_ok=True)
    verrou = open(ZONE + "/.verrou", "w")
    fcntl.flock(verrou, fcntl.LOCK_EX)
    os.chmod(COFFRE, 0o700)
    try:
        if action == "pose":
            with tempfile.TemporaryDirectory(dir=ZONE) as t:
                copie = t + "/appli.deb"  # une copie que personne d'autre ne peut changer entre le controle et l'installation
                shutil.copyfile(args[0], copie)
                f = examine(copie)
                if f["refus"]:
                    raise Souci(f["refus"])
                prepare()
                avance(64)
                lit_depots()
                avant = bureaux_de(f["id"])[0]
                try:
                    apt("install", "--no-install-recommends", "/run/appli.deb", avec=("--ro-bind", copie, "/run/appli.deb"), de=66, a=94)
                except Souci:
                    dedans_lit("dpkg", "--purge", "--force-all", f["id"])
                    raise
                apt("clean")
                a = resume(f, args[1][:100] if len(args) > 1 else "")
                expose(a, bureaux_de(f["id"], avant)[1])
                if not a["lanceurs"]:
                    enleve_paquet(f["id"])
                    raise Souci("sans-appli")
        elif action == "retire":
            a = installees()["deb:" + args[0]]
            efface_icones(a)
            os.unlink(f"{ZONE}/applis/{a['id']}.json")
            subprocess.run(["update-desktop-database", "-q", LANCEURS["deb"]])
            enleve_paquet(a["id"])
        elif action == "maj" and os.path.isdir(RACINE):
            siennes = [a for a in installees().values() if a["genre"] == "deb"]
            if not siennes:  # une premiere installation ratee
                return shutil.rmtree(RACINE)
            lit_depots()
            apt("dist-upgrade", "--autoremove")
            apt("clean")
            for a in siennes:
                v = dedans_lit("dpkg-query", "-W", "-f", "${Version}", a["id"])
                if v and v != a["version"]:
                    gardees = [x for x in bureaux_de(a["id"])[1] if os.path.basename(x).removesuffix(".desktop") in a["lanceurs"]]
                    a["version"] = v
                    expose(a, gardees)
        avance(100)
    finally:
        if os.path.isdir(RACINE):  # un programme « setuid » pose par un .deb n'a rien a faire sur le disque du PC
            subprocess.run(["find", RACINE, "-xdev", "-type", "f", "-perm", "/6000", "-exec", "chmod", "ug-s", "{}", "+"], check=True)
        os.chmod(COFFRE, 0o755)


def principal():
    try:
        {"ouvre": lambda: ouvre(sys.argv[2], sys.argv[3], sys.argv[4:]), "range": lambda: range_apres(*sys.argv[2:]), "admin": lambda: admin(*sys.argv[2:]), "eteins": lambda: module("android").ferme(), "reveille": lambda: module("android").reveille()}[sys.argv[1]]()
    except Souci as e:
        print("SOUCI", json.dumps(e.args), flush=True)
        sys.exit(3)


if __name__ == "__main__":
    # python3 -I ne cherche pas a cote du programme. Et windows.py et android.py doivent partager ce module-ci, pas une copie.
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    importlib.import_module("externe").principal()
