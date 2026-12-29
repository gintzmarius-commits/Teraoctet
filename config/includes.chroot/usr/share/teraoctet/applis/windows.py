#!/usr/bin/python3
"""Les applis Windows (.exe et .msi) : Wine, pris sur Flathub la premiere fois, et un faux disque C: par appli.

Wine reste dans l'enclos de Flatpak : il ne voit que Documents, Images, Musique, Videos, Telechargements et Bureau.
Les raccourcis que l'installeur Windows cree dans son menu Demarrer deviennent des icones du panneau des applis.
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
        if d:
            import gi
            gi.require_version("GdkPixbuf", "2.0")
            from gi.repository import GdkPixbuf, GLib
            try:
                c = GdkPixbuf.PixbufLoader()
                c.write(struct.pack("<HHH", 0, 1, 1) + e[:8] + struct.pack("<II", len(d), 22) + d)
                c.close()
                return bytes(c.get_pixbuf().save_to_bufferv("png", [], [])[1])
            except GLib.Error:
                continue
    return b""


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


def commande(ident, *args, fichiers=(), sh=None):
    vus = [f"--filesystem={f}:ro" for f in fichiers]
    return ["flatpak", "run", "--branch=" + REF.rsplit("/", 1)[1], *vus, f"--env=WINEPREFIX=/var/data/applis/{ident}", "--env=WINEDEBUG=-all", "--command=" + ("sh" if sh else "wine"), WINE, *(["-c", sh, "sh"] if sh else []), *args]


def raccourcis(ident):
    """Les fiches que Wine a ecrites pour cette appli : son menu Demarrer d'abord, puis son Bureau."""
    bureau = subprocess.run(["xdg-user-dir", "DESKTOP"], capture_output=True, text=True).stdout.strip()
    menu, vus = sorted(glob.glob(DONNEES + "/applications/wine/**/*.desktop", recursive=True)), {}
    for x in menu + (sorted(glob.glob(glob.escape(bureau) + "/*.desktop")) if bureau else []):
        d = externe.fiche_bureau(open(x, encoding="utf8", errors="replace").read())
        if re.search(rf"/applis/{re.escape(ident)}\"", d.get("Exec", "")):
            vus.setdefault(d.get("Name", ""), (x, d))
    return vus


def _expose(a, vus):
    externe.efface_icones(a)
    utiles = {n: v for n, v in vus.items() if not re.search(INUTILES, n)} or vus
    for n, (x, d) in utiles.items():
        mots = shlex.split(d["Exec"])
        d["Exec"] = shlex.join(mots[next(k for k, m in enumerate(mots) if os.path.basename(m) == "wine") + 1:])
        images = glob.glob(f"{DONNEES}/icons/hicolor/*/apps/{glob.escape(d.get('Icon', '?'))}.png")
        base = "windows-" + a["id"] + ("" if len(utiles) == 1 else "-" + re.sub(r"[^a-z0-9]+", "-", n.lower()).strip("-"))
        externe.ecrit_icone(a, base, d, open(externe.meilleure(images), "rb").read() if images else a.pop("octets", b""))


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
    args = ["msiexec", "/i", "Z:" + chemin.replace("/", "\\")] if chemin.lower().endswith(".msi") else [chemin]
    # L'installeur peut rendre la main avant ses propres programmes : wineserver -w attend le dernier.
    subprocess.run(commande(i, *args, fichiers=[os.path.dirname(chemin) if not dossier_commun(os.path.dirname(chemin)) else chemin], sh='wine "$@"; wineserver -w'), stdin=subprocess.DEVNULL, capture_output=True)
    vus = raccourcis(i)
    if not vus:
        raise Souci("sans-raccourci")
    _finit(f, vus)


def _finit(f, vus):
    a = externe.resume(f, f["origine"])
    _expose(a, vus)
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
    _finit(f, {f["nom"]: ("", {"Name": f["nom"], "Exec": shlex.join(["wine", "C:\\Appli\\" + n]), "StartupWMClass": n.lower(), "Icon": ""})})


def range_fiches(ident):
    """Les fiches ecrites par Wine ne marchent qu'a l'interieur de son enclos : la notre les remplace, dans le menu et sur le Bureau."""
    for x, _d in raccourcis(ident).values():
        os.unlink(x)


def retire(ident):
    """Le faux disque C: va dans la corbeille : une partie sauvegardee peut s'y trouver."""
    a = externe.installees()["exe:" + ident]
    externe.efface_icones(a)
    os.unlink(f"{CHEZ}/applis/{ident}.json")
    subprocess.run(["update-desktop-database", "-q", externe.LANCEURS["exe"]])
    subprocess.run(["gio", "trash", disque(ident)], check=True)
    if os.path.exists(NOTRE) and not any(a["genre"] == "exe" for a in externe.installees().values()):
        if not subprocess.run(["flatpak", "uninstall", "--system", "--noninteractive", "-y", REF], stdin=subprocess.DEVNULL).returncode:
            subprocess.run(["flatpak", "uninstall", "--system", "--noninteractive", "-y", "--unused"], stdin=subprocess.DEVNULL)
            os.unlink(NOTRE)


def ouvre(a, base, fichiers):
    l = a["lanceurs"][base]
    vus = [f for f in fichiers if os.path.exists(f)]
    os.makedirs(externe.MARCHE, mode=0o700, exist_ok=True)
    with open(f"{externe.MARCHE}/exe-{a['id']}@{os.getpid()}.json", "w") as o:  # flatpak garde notre numero jusqu'a la fin de l'appli
        json.dump({"child-pid": os.getpid()}, o)
    os.execvp("flatpak", commande(a["id"], *shlex.split(l["exec"]), *vus, fichiers=vus))
