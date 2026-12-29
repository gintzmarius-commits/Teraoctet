#!/usr/bin/python3
"""Les applis Windows (.exe et .msi) : Wine, pris sur Flathub la premiere fois, et un faux disque C: par appli.

Wine reste dans l'enclos de Flatpak : il ne voit que Documents, Images, Musique, Videos, Telechargements et Bureau.
Le Wine de Flathub est fabrique sans l'outil qui en fait des icones : c'est ce module qui lit les raccourcis (.lnk)
que l'installeur Windows pose dans son menu Demarrer, et qui en fait des icones du panneau des applis.
"""
import glob
import json
import mmap
import os
import re
import shlex
import shutil
import struct
import subprocess
import threading
import time

import externe
from externe import CHEZ, Souci

NOTRE = CHEZ + "/wine-pose"  # Wine est arrive avec une appli Windows, pas choisi dans la Boutique : il repartira avec la derniere

WINE = "org.winehq.Wine"
REF = f"app/{WINE}/x86_64/wow64-25.08"  # 32 et 64 bits sans la deuxieme moitie du systeme que demandent les autres versions
DONNEES = os.path.expanduser(f"~/.var/app/{WINE}/data")
INUTILES = r"(?i)uninst|d[eé]sinst|remove|read ?me|lisez|licen[sc]e|web ?site|site web|manual|manuel|documentation|\bhelp\b|\baide\b"
# Ces protections surveillent Windows lui-meme. On previent ; on ne contourne rien.
ANTITRICHES = {"Riot Vanguard": ("vgk.sys", "Riot Vanguard", "Riot Client"), "Easy Anti-Cheat": ("EasyAntiCheat",), "BattlEye": ("BEService", "BattlEye"), "EA AntiCheat": ("EAAntiCheat",),
               "FACEIT": ("FACEIT AC", "faceit.sys"), "nProtect GameGuard": ("GameGuard", "GameMon.des"), "XIGNCODE3": ("xigncode", "xhunter1"), "Ricochet": ("Ricochet Anti-Cheat",)}


# --- Lire un .exe sans le lancer ---
def _pe(t):
    """(ressources, sous-systeme) d'un programme Windows. Une ressource se lit par son genre."""
    if t[:2] != b"MZ":
        raise Souci("format")
    p = struct.unpack_from("<I", t, 60)[0]
    if t[p:p + 4] != b"PE\0\0":
        raise Souci("ancien")  # MS-DOS ou Windows 3
    machine, sections, taille = struct.unpack_from("<HH12xH", t, p + 4)
    if machine not in (0x14c, 0x8664):
        raise Souci("processeur")
    opt = p + 24
    large = struct.unpack_from("<H", t, opt)[0] == 0x20b
    sous, table = struct.unpack_from("<H", t, opt + 68)[0], struct.unpack_from("<I", t, opt + (112 if large else 96) + 16)[0]
    plages = [struct.unpack_from("<IIII", t, opt + taille + 40 * k + 8) for k in range(sections)]
    place = lambda v: next((v - a + brut for _t, a, n, brut in plages if a <= v < a + n), None)
    base = place(table) if table else None

    def feuilles(o, chemin=()):
        noms, nums = struct.unpack_from("<HH", t, base + o + 12)
        for k in range(min(noms + nums, 4096)):
            i, ou = struct.unpack_from("<II", t, base + o + 16 + 8 * k)
            if ou >> 31 and len(chemin) < 2:
                yield from feuilles(ou & 0x7fffffff, (*chemin, i))
            elif not ou >> 31:
                v, n = struct.unpack_from("<II", t, base + ou)
                if place(v) is not None:
                    yield (*chemin, i), t[place(v):place(v) + n]
    r = {}
    if base is not None:
        for (genre, ident, *_), d in feuilles(0):
            if genre in (3, 14, 16):  # images d'icones, icones, fiche de version
                r.setdefault(genre, {}).setdefault(ident, d)
    return r, sous


def _fiche(d):
    """Ce que l'editeur a ecrit sur son programme : nom, version, societe."""
    r = {}
    for cle in ("ProductName", "FileDescription", "CompanyName", "ProductVersion"):
        m = re.search(re.escape((cle + "\0").encode("utf-16-le")) + rb"((?:\0\0)*)((?:(?!\0\0)..)+)", d, re.S)
        if m:
            r[cle] = m[2].decode("utf-16-le", "replace").strip()
    return r


def _image(r):
    """La plus grande icone, en PNG."""
    if 14 not in r:
        return b""
    g = next(iter(r[14].values()))
    images = sorted((g[6 + 14 * k:20 + 14 * k] for k in range(struct.unpack_from("<H", g, 4)[0])), key=lambda e: ((e[0] or 256), struct.unpack_from("<H", e, 6)[0]))
    for e in reversed([e for e in images if len(e) == 14]):
        d = r.get(3, {}).get(struct.unpack_from("<H", e, 12)[0], b"")
        if d[:4] == b"\x89PNG":
            return bytes(d)
        p = d and _png(struct.pack("<HHH", 0, 1, 1) + e[:8] + struct.pack("<II", len(d), 22) + d)
        if p:
            return p
    return b""


def _png(ico):
    import gi
    gi.require_version("GdkPixbuf", "2.0")
    from gi.repository import GdkPixbuf, GLib
    try:
        c = GdkPixbuf.PixbufLoader()
        c.write(ico)
        c.close()
        return bytes(c.get_pixbuf().save_to_bufferv("png", [], [])[1])
    except GLib.Error:
        return b""


def dessin(chemin):
    """L'icone d'un programme ou d'un fichier .ico, en PNG."""
    try:
        with open(chemin, "rb") as o:
            t = mmap.mmap(o.fileno(), 0, access=mmap.ACCESS_READ)
            return _image(_pe(t)[0]) if t[:2] == b"MZ" else _png(t[:])
    except (OSError, ValueError, Souci, struct.error, RecursionError):
        return b""


def _lnk(t):
    """(programme, arguments, dossier, icone) d'un raccourci Windows."""
    if t[:4] != b"L\0\0\0":
        raise ValueError
    a, p, cible, mots = struct.unpack_from("<I", t, 20)[0], 76, "", []
    if a & 1:
        p += 2 + struct.unpack_from("<H", t, p)[0]
    if a & 2:
        taille, _tete, genre, _volume, debut, _reseau, fin = struct.unpack_from("<7I", t, p)
        if genre & 1:
            cible = "".join(t[p + o:t.index(b"\0", p + o)].decode("cp1252", "replace") for o in (debut, fin))
        p += taille
    for bit in (4, 8, 16, 32, 64):  # description, chemin relatif, dossier, arguments, icone
        n = struct.unpack_from("<H", t, p)[0] * (2 if a & 128 else 1) if a & bit else 0
        mots.append(t[p + 2:p + 2 + n].decode("utf-16-le" if a & 128 else "cp1252", "replace"))
        p += 2 + n if a & bit else 0
    return cible, *(mots[i].split("\0")[0] for i in (3, 2, 4))


def antitriche(t, noms=""):
    for nom, marques in ANTITRICHES.items():
        if any(t.find(m.encode(c)) >= 0 for m in marques for c in ("ascii", "utf-16-le")) or any(m.lower() in noms.lower() for m in marques):
            return nom
    return ""


def examine(chemin):
    """Tout ce que la fenetre d'installation montre, sans lancer le fichier."""
    f = {"genre": "exe", "nom": "", "version": "", "auteur": "", "detail": "", "refus": "", "service": False, "image": b"", "bureau": {}, "avis": ""}
    with open(chemin, "rb") as o:
        t = mmap.mmap(o.fileno(), 0, access=mmap.ACCESS_READ) if os.path.getsize(chemin) > 64 else b""
        if t[:8] == b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1" and chemin.lower().endswith(".msi"):
            d = {}
        else:
            try:
                r, sous = _pe(t)
            except (struct.error, RecursionError) as e:
                raise Souci("format") from e
            d = _fiche(next(iter(r.get(16, {}).values()), b""))
            f["image"] = _image(r)
            if sous == 1:
                f["refus"] = "pilote-windows"
        voisins = " ".join(os.listdir(os.path.dirname(chemin))) if not dossier_commun(os.path.dirname(chemin)) else ""
        f["avis"] = antitriche(t, voisins + " " + d.get("ProductName", ""))
    brut = d.get("ProductName") or d.get("FileDescription") or re.split(r"[-_ ]v?\d|\.(exe|msi)$", os.path.basename(chemin), flags=re.I)[0]
    f["nom"] = re.sub(r"(?i)[\s_-]*\b(setup|installer|installation|install|bootstrapper)\b[\s_-]*", " ", brut).strip() or brut
    f |= {"version": d.get("ProductVersion", ""), "auteur": d.get("CompanyName", ""), "id": re.sub(r"[^a-z0-9]+", "-", f["nom"].lower()).strip("-") or "appli"}
    return f | {"chemin": chemin, "cle": "exe:" + f["id"], "taille": os.path.getsize(chemin), "origine": externe.origine(chemin)}


def dossier_commun(d):
    """Vrai pour Telechargements, Bureau, une cle USB... : la, les fichiers voisins n'ont rien a voir avec le programme."""
    chez = os.path.expanduser("~")
    return os.path.dirname(d) in (chez, "/media", "/mnt", os.path.dirname(chez)) or os.path.dirname(os.path.dirname(d)) in ("/media", "/run/media")


# --- Lancer Wine ---
def prete():
    """Wine est-il la ? Dans le systeme, comme les autres applis de la Boutique."""
    return os.path.isdir(f"/var/lib/flatpak/{REF}/active")


def est_venu():
    os.makedirs(CHEZ, exist_ok=True)
    open(NOTRE, "w").close()


def oublie(ident):
    """Un essai sans suite : son disque C: ne sert a rien, sauf si l'appli etait deja installee."""
    if "exe:" + ident not in externe.installees():
        shutil.rmtree(disque(ident), ignore_errors=True)


def disque(ident):
    return f"{DONNEES}/applis/{ident}"


def commande(ident, *args, fichiers=(), sh=None, dossier=""):
    vus = [f"--filesystem={f}:ro" for f in fichiers] + ([f"--cwd={dossier}"] if dossier else [])
    return ["flatpak", "run", "--branch=" + REF.rsplit("/", 1)[1], *vus, f"--env=WINEPREFIX=/var/data/applis/{ident}", "--env=WINEDEBUG=-all", "--command=" + ("sh" if sh else "wine"), WINE, *(["-c", sh, "sh"] if sh else []), *args]


def _ici(ident, p):
    """Ou se trouve « C:\\Truc\\Machin » vu de Linux, qui distingue les majuscules. Vide s'il n'est pas sur ce disque."""
    d = disque(ident) + "/drive_c"
    if not p[:3].lower().replace("/", "\\") == "c:\\":
        return ""
    for mot in filter(None, re.split(r"[\\/]", p[3:])):
        if not os.path.isdir(d) or mot in (".", ".."):
            return ""
        mot = mot if os.path.exists(f"{d}/{mot}") else next((x for x in os.listdir(d) if x.lower() == mot.lower()), "")
        if not mot:
            return ""
        d += "/" + mot
    return d


MENU = ("ProgramData/Microsoft/Windows/Start Menu/**", "users/*/AppData/Roaming/Microsoft/Windows/Start Menu/**")
BUREAU = ("users/*/Desktop",)  # celui de l'utilisateur mene a son vrai Bureau


def raccourcis(ident, ou):
    """(raccourci, programme, arguments, dossier, icone) pour chaque raccourci qui mene a un programme de ce disque C:."""
    for x in sorted(x for o in ou for x in glob.glob(f"{glob.escape(disque(ident))}/drive_c/{o}/*.lnk", recursive=True)):
        try:
            r = _lnk(open(x, "rb").read())
        except (OSError, ValueError, struct.error):
            continue
        if re.search(r"(?i)\.(exe|bat|cmd)$", r[0]) and _ici(ident, r[0]) and "/startup/" not in x.lower():
            yield (x, *r)


def trouve(ident):
    """Les icones a poser : le menu Demarrer d'abord, puis le Bureau, une seule fois chaque programme."""
    vus, noms = set(), {}
    for x, cible, args, dossier, icone in [*raccourcis(ident, MENU), *raccourcis(ident, BUREAU)]:
        if not re.search(INUTILES, os.path.basename(x)) and (cible.lower(), args) not in vus:
            vus.add((cible.lower(), args))
            nom = os.path.basename(x)[:-4]
            mots = [m.replace('"', "") for m in re.findall(r'(?:[^\s"]|"[^"]*"?)+', args)]
            chemin = _ici(ident, dossier) or os.path.dirname(_ici(ident, cible))
            noms[nom] = ({"Name": nom, "Exec": shlex.join([cible, *mots]), "Path": chemin.replace(disque(ident), "/var/data/applis/" + ident, 1), "StartupWMClass": cible.rsplit("\\", 1)[-1].lower()},
                         dessin(_ici(ident, icone)) or dessin(_ici(ident, cible)))
    return noms


def _expose(a, noms, secours):
    externe.efface_icones(a)
    for n, (d, image) in noms.items():  # le nom de Wine devant : sans lui, GNOME refuse de rattacher la fenetre a cette icone
        externe.ecrit_icone(a, WINE + "." + a["id"] + ("" if len(noms) == 1 else "-" + re.sub(r"[^a-z0-9]+", "-", n.lower()).strip("-")), d, image or secours)


# Beaucoup de .msi ouvrent d'abord une petite fenetre (« preparation ») qui se referme aussitot. GNOME annonce toute fenetre neuve
# comme reduite pendant un instant ; Wine range alors la page suivante hors de l'ecran, et l'installeur reste invisible.
# Quand la premiere page n'attend rien de l'utilisateur, on l'ouvre donc cachee : seule la suivante se montre.
MSI = r"""
var msi = WScript.Arguments.Item(0), montre = 1;
try {
    var base = new ActiveXObject("WindowsInstaller.Installer").OpenDatabase(msi, 0), r, p;
    var suite = base.OpenView("SELECT `Action`, `Sequence` FROM `InstallUISequence` WHERE `Sequence` > 0 ORDER BY `Sequence`");
    suite.Execute();
    while (!p && (r = suite.Fetch())) {
        var page = base.OpenView("SELECT `Attributes` FROM `Dialog` WHERE `Dialog` = '" + r.StringData(1) + "'");
        page.Execute();
        if (p = page.Fetch())
            montre = p.IntegerData(1) & 2 ? 1 : 0;  // 2 : la page attend une reponse
    }
} catch (e) {}
WScript.Quit(new ActiveXObject("WScript.Shell").Run('msiexec /i "' + msi + '"', montre, true));
"""


def _msi(ident, chemin):
    with open(disque(ident) + "/drive_c/windows/temp/ouvre-msi.js", "w") as o:
        o.write(MSI)
    return ["wscript", r"C:\windows\temp\ouvre-msi.js", "Z:" + chemin.replace("/", "\\")]


POSES = {}  # les installeurs ouverts


def arrete(cle):
    """Un installeur fige, ou dont on ne veut plus : tout ce qu'il a ouvert se ferme avec lui."""
    p = POSES.pop(cle, None)
    try:
        groupe = open(f"/proc/{p.pid}/cgroup").read().strip().rsplit("/", 1)[-1]
    except (AttributeError, OSError):  # il vient de finir
        return
    if groupe.startswith("app-flatpak-"):
        subprocess.run(["systemctl", "--user", "stop", "--no-block", groupe])
    else:
        p.terminate()


def pose(f, avance, etape):
    """Prepare un disque C: neuf, laisse l'installeur Windows faire, puis ramasse les icones. Wine est deja la."""
    i = f["id"]
    if externe.ouverte(f["cle"]):
        raise Souci("ouverte")
    neuf = not os.path.isdir(disque(i))
    os.makedirs(disque(i), exist_ok=True)
    etape("prepare")
    if subprocess.run(commande(i, "wineboot", "-u"), stdin=subprocess.DEVNULL, capture_output=True).returncode and neuf:
        shutil.rmtree(disque(i), ignore_errors=True)
        raise Souci("echec")
    avance(99)
    etape("installeur")
    chemin = f["chemin"]
    args = _msi(i, chemin) if chemin.lower().endswith(".msi") else [chemin]
    p = subprocess.Popen(commande(i, *args, fichiers=[os.path.dirname(chemin) if not dossier_commun(os.path.dirname(chemin)) else chemin], sh='wine "$@" >/dev/null 2>&1; echo; exec wineserver -w'),
                         stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    POSES[f["cle"]] = p
    avance(99)
    p.stdout.readline()
    # L'installeur a rendu la main. Un autre programme continue peut-etre son travail : on attend. Ou bien c'est l'appli,
    # ouverte par « Lancer maintenant » : on n'attend pas qu'elle se ferme, seulement que les raccourcis ne bougent plus.
    avant = None
    while p.poll() is None:
        la = [x for x, *_r in raccourcis(i, MENU + BUREAU)]
        if la and la == avant:
            marque(i, p.pid)
            threading.Thread(target=p.wait, daemon=True).start()
            break
        avant = la
        time.sleep(5)
    if not POSES.pop(f["cle"], None):
        oublie(i)
        raise RuntimeError("cancelled")
    noms = trouve(i)
    if not noms and len(args) > 1:  # un .msi n'est jamais l'appli elle-meme : il n'y a rien a garder
        oublie(i)
        raise Souci("rien-ajoute")
    if not noms:
        raise Souci("sans-raccourci")
    _finit(f, noms)


def _finit(f, noms):
    a = externe.resume(f, f["origine"])
    _expose(a, noms, f["image"])
    a["avis"] = f["avis"] or next((n for n in (antitriche(b"", " ".join(fichiers)) for _d, _s, fichiers in os.walk(disque(f["id"]) + "/drive_c")) if n), "")
    externe.note(a, CHEZ)
    range_fiches(f["id"])


def garde(f):
    """Un programme sans installeur : on le garde tel quel, avec les fichiers qui l'accompagnent."""
    d, vers = os.path.dirname(f["chemin"]), f"{disque(f['id'])}/drive_c/Appli"
    shutil.rmtree(vers, ignore_errors=True)
    if dossier_commun(d):
        os.makedirs(vers)
        shutil.copy(f["chemin"], vers)
    else:
        shutil.copytree(d, vers)
    n = os.path.basename(f["chemin"])
    _finit(f, {f["nom"]: ({"Name": f["nom"], "Exec": shlex.join(["C:\\Appli\\" + n]), "Path": f"/var/data/applis/{f['id']}/drive_c/Appli", "StartupWMClass": n.lower()}, b"")})


def range_fiches(ident):
    """Un raccourci Windows pose sur le vrai Bureau ne s'ouvre pas : l'icone du panneau des applis le remplace."""
    for x, *_r in raccourcis(ident, BUREAU):
        os.unlink(x)


def retire(ident):
    """Le faux disque C: va dans la corbeille : une partie sauvegardee peut s'y trouver."""
    a = externe.installees()["exe:" + ident]
    externe.efface_icones(a)
    os.unlink(f"{CHEZ}/applis/{ident}.json")
    subprocess.run(["update-desktop-database", "-q", externe.LANCEURS["exe"]])
    subprocess.run(["gio", "trash", disque(ident)], check=True)
    if os.path.exists(NOTRE) and not POSES and not any(a["genre"] == "exe" for a in externe.installees().values()):
        if not subprocess.run(["flatpak", "uninstall", "--system", "--noninteractive", "-y", REF], stdin=subprocess.DEVNULL).returncode:
            subprocess.run(["flatpak", "uninstall", "--system", "--noninteractive", "-y", "--unused"], stdin=subprocess.DEVNULL)
            os.unlink(NOTRE)


def marque(ident, pid):
    os.makedirs(externe.MARCHE, mode=0o700, exist_ok=True)
    with open(f"{externe.MARCHE}/exe-{ident}@{pid}.json", "w") as o:
        json.dump({"child-pid": pid}, o)


def ouvre(a, base, fichiers):
    l = a["lanceurs"][base]
    vus = [f for f in fichiers if os.path.exists(f)]
    marque(a["id"], os.getpid())  # flatpak garde notre numero jusqu'a la fin de l'appli
    os.execvp("flatpak", commande(a["id"], *shlex.split(l["exec"]), *("Z:" + f.replace("/", "\\") for f in vus), fichiers=vus, dossier=l["chemin"]))
