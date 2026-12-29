#!/usr/bin/python3
"""Les applis Android (.apk) : Waydroid, telecharge la premiere fois, eteint des qu'aucune appli Android n'est ouverte.

Android tourne dans son propre conteneur et garde ses fichiers a lui. L'image est la version libre, sans les applis de Google.
"""
import configparser
import glob
import os
import re
import shutil
import subprocess
import sys
import time
import zipfile

import externe
from externe import CHEZ, Souci

IMAGES = "/var/lib/waydroid/images"
SOURCE = "/etc/apt/sources.list.d/teraoctet-android.sources"
MASQUES = "/usr/local/share/applications"


def prete():
    return os.path.exists(IMAGES + "/system.img") and os.path.exists("/usr/bin/waydroid")


def examine(chemin):
    """Tout ce que la fenetre d'installation montre, sans installer."""
    try:
        z = zipfile.ZipFile(chemin)
        noms, fiche = z.namelist(), z.read("AndroidManifest.xml")
    except (zipfile.BadZipFile, KeyError, OSError) as e:
        raise Souci("format") from e
    dit = subprocess.run(["aapt", "dump", "badging", chemin], capture_output=True, text=True, errors="replace").stdout
    prend = lambda motif: next(iter(re.findall(motif, dit, re.M)), "")
    ident = prend(r"^package: name='([\w.]+)'")
    if not ident:
        raise Souci("format")
    langue = os.environ.get("LANG", "")[:2]
    puces = {n.split("/")[1] for n in noms if re.match(r"lib/[^/]+/.+\.so$", n)}
    dedans = lambda mot: any(mot.encode(c) in fiche for c in ("utf-8", "utf-16-le"))
    refus = ("morceau" if dedans("com.android.vending.splits.required") or re.search(r"^package: .*split='", dit, re.M) else
             "puce-telephone" if puces and not puces & {"x86_64", "x86"} else
             "android-recent" if int(prend(r"^(?:minS|s)dkVersion:'(\d+)'") or 0) > version_android() else "")
    images = [(int(t), n) for t, n in re.findall(r"^application-icon-(\d+):'([^']+\.png)'", dit, re.M) if int(t) < 60000 and n in noms]
    avis = "verifie" if any(b"com/google/android/play/core/integrity" in z.read(n) for n in noms if re.fullmatch(r"classes\d*\.dex", n)) or dedans("com.android.vending.CHECK_LICENSE") else \
           "google" if dedans("com.google.android.gms.version") else ""
    return {"genre": "apk", "id": ident, "cle": "apk:" + ident, "nom": prend(rf"^application-label-{langue}:'(.*)'$") or prend(r"^application-label:'(.*)'$") or ident, "version": prend(r"versionName='([^']*)'"),
            "auteur": "", "detail": "", "refus": refus, "service": False, "image": z.read(max(images)[1]) if images else b"", "bureau": {}, "avis": avis,
            "chemin": chemin, "taille": os.path.getsize(chemin), "origine": externe.origine(chemin)}


def version_android():
    """Le niveau de l'Android installe, note a chaque installation ; 33 (Android 13) avant le premier telechargement."""
    try:
        return int(open(CHEZ + "/android").read())
    except (OSError, ValueError):
        return 33


# --- Allumer, eteindre ---
def waydroid(*c, attente=60):
    try:
        return subprocess.run(["waydroid", *c], capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=attente).stdout
    except subprocess.TimeoutExpired:
        return ""


def allume():
    """Vrai si Android dormait : celui qui l'a reveille le rendort."""
    if waydroid("prop", "get", "sys.boot_completed", attente=10).strip() == "1":
        return False
    # Rallume juste apres avoir ete eteint : la session d'avant finit d'abord, sinon systemd refuse la nouvelle.
    subprocess.run(["systemctl", "--user", "stop", "teraoctet-android.service"], capture_output=True)
    subprocess.Popen(["systemd-run", "--user", "--collect", "--quiet", "--unit=teraoctet-android", "waydroid", "session", "start"])
    for _ in range(90):
        time.sleep(2)
        if waydroid("prop", "get", "sys.boot_completed", attente=10).strip() == "1":
            break
    else:
        eteins()
        raise Souci("android-muet")
    if waydroid("prop", "get", "persist.waydroid.multi_windows").strip() != "true":  # normalement deja fait par regle()
        print("android : deuxieme demarrage, pour avoir une fenetre par appli", file=sys.stderr)
        waydroid("prop", "set", "persist.waydroid.multi_windows", "true")
        eteins()
        return allume()
    return True


def eteins():
    """La memoire est rendue tout de suite. Le bureau appelle la meme chose quand la derniere fenetre Android se ferme."""
    waydroid("session", "stop")
    subprocess.run(["systemctl", "stop", "waydroid-container.service"], capture_output=True)


def rendors(dormait):
    """Sauf si une appli Android a ete ouverte entre-temps."""
    if dormait and waydroid("prop", "get", "waydroid.active_apps").strip() in ("", "none"):
        eteins()


def presentes():
    return set(re.findall(r"^packageName: (\S+)", waydroid("app", "list"), re.M))


def pose(f, avance, etape):
    etape("android")
    avance(90)
    dormait = allume()
    niveau = waydroid("prop", "get", "ro.build.version.sdk").strip()
    os.makedirs(CHEZ, exist_ok=True)
    with open(CHEZ + "/android", "w") as o:
        o.write(niveau)
    avance(95)
    waydroid("app", "install", f["chemin"], attente=600)
    fiche = f"{externe.LANCEURS['apk']}/waydroid.{f['id']}.desktop"
    for _ in range(90):
        if f["id"] in presentes() and os.path.exists(fiche):
            break
        time.sleep(1)
    else:
        rendors(dormait)
        raise Souci("echec")
    d = externe.fiche_bureau(open(fiche, encoding="utf8").read())
    # Waydroid garde ce qu'on ajoute a sa fiche : c'est ce qui donne « Desinstaller » dans le menu de l'icone.
    subprocess.run(["desktop-file-edit", "--set-key=X-Teraoctet-Externe", "--set-value=" + f["cle"], fiche], capture_output=True)
    a = externe.resume(f, f["origine"]) | {"nom": d.get("Name") or f["nom"], "avis": f["avis"], "image": d.get("Icon", "")}
    a["lanceurs"][f["id"]] = {"exec": d.get("Exec", ""), "chemin": "", "fichier": os.path.basename(fiche), "cache": False}
    externe.note(a, CHEZ)
    rendors(dormait)


def retire(ident):
    if prete():
        dormait = allume()
        waydroid("app", "remove", ident)
        for _ in range(30):
            if ident not in presentes():
                break
            time.sleep(1)
        else:
            rendors(dormait)
            raise Souci("echec")
        rendors(dormait)
    os.unlink(f"{CHEZ}/applis/{ident}.json")


# --- Avec le mot de passe ---
def prepare():
    if os.uname().machine != "x86_64" or not {"sse4_1", "sse4_2", "ssse3", "popcnt"} <= set(re.search(r"^flags\s*:(.*)$", open("/proc/cpuinfo").read(), re.M)[1].split()):
        raise Souci("puce-ancienne")
    os.makedirs("/var/lib/waydroid", exist_ok=True)
    if shutil.disk_usage("/var/lib/waydroid").free < 6 << 30:
        raise Souci("place")
    with open(SOURCE, "w") as o:
        o.write("Types: deb\nURIs: http://deb.debian.org/debian\nSuites: trixie-backports\nComponents: main\nSigned-By: /usr/share/keyrings/debian-archive-keyring.gpg\n")
    env = os.environ | {"DEBIAN_FRONTEND": "noninteractive"}
    for c in (["update"], ["install", "-y", "--no-install-recommends", "waydroid"]):
        if subprocess.run(["apt-get", "-q", *c], env=env, stdout=sys.stderr).returncode:
            raise Souci("reseau")
    externe.avance(6)
    # Ses propres icones ne servent a rien ici : la Boutique installe, et chaque appli a la sienne.
    os.makedirs(MASQUES, exist_ok=True)
    for f in glob.glob("/usr/share/applications/[Ww]aydroid*.desktop"):
        with open(f"{MASQUES}/{os.path.basename(f)}", "w") as o:
            o.write("[Desktop Entry]\nType=Application\nName=Waydroid\nNoDisplay=true\nHidden=true\n")
    # Il s'allume a la demande, jamais au demarrage du PC.
    subprocess.run(["systemctl", "disable", "waydroid-container.service"], stdout=sys.stderr)
    p = subprocess.Popen(["waydroid", "init"], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")  # la coupure des lignes suit aussi \r
    recu = 0
    for l in p.stdout:
        m = re.search(r"\[Downloading\]\s+([\d.]+) MB/([\d.]+) MB", l)
        if m:  # deux images : le systeme (850 Mo) puis ses pilotes (190 Mo)
            recu = 0 if float(m[2]) > 400 else 850
            externe.avance(6 + 80 * (recu + float(m[1])) / 1040)
        else:
            print(l.rstrip(), file=sys.stderr)
    if p.wait() or not prete():
        raise Souci("reseau")
    regle()
    externe.avance(88)


def regle():
    """Une fenetre par appli, comme les autres. Et sans carte graphique connue d'Android (NVIDIA, machine virtuelle),
    le processeur dessine : plus lent, mais ca s'affiche."""
    f, c = "/var/lib/waydroid/waydroid.cfg", configparser.ConfigParser()
    c.read(f)
    c.read_dict({"properties": {"persist.waydroid.multi_windows": "true"}})
    pilotes = {os.path.basename(os.path.realpath(x)) for x in glob.glob("/sys/class/drm/renderD*/device/driver")}
    if not pilotes & {"i915", "xe", "amdgpu", "radeon", "nouveau"}:
        c.read_dict({"properties": {"ro.hardware.gralloc": "default", "ro.hardware.egl": "swiftshader"}})
    with open(f, "w") as o:
        c.write(o)
    subprocess.run(["waydroid", "upgrade", "-o"], stdout=sys.stderr)


def admin(action, *args):
    if action == "android-prepare" and not prete():
        prepare()
    elif action == "android-retire":  # avec la derniere appli, tout Android s'en va
        maison = os.path.realpath(args[0])
        subprocess.run(["systemctl", "stop", "waydroid-container.service"], stdout=sys.stderr)
        subprocess.run(["apt-get", "-q", "-y", "purge", "--autoremove", "waydroid"], env=os.environ | {"DEBIAN_FRONTEND": "noninteractive"}, stdout=sys.stderr)
        shutil.rmtree("/var/lib/waydroid", ignore_errors=True)
        for f in [SOURCE, *glob.glob(MASQUES + "/[Ww]aydroid*.desktop")]:
            if os.path.exists(f):
                os.unlink(f)
        # Les fichiers d'Android n'appartiennent pas a l'utilisateur : lui seul ne pourrait pas les effacer.
        if re.fullmatch(r"/home/[^/]+/\.local/share/waydroid", maison) and os.stat(maison).st_uid == int(os.environ.get("PKEXEC_UID", -1)):
            shutil.rmtree(maison, ignore_errors=True)
    elif action == "android-maj" and prete():
        if subprocess.run(["pgrep", "-f", "waydroid (session|app)"], stdout=subprocess.DEVNULL).returncode:
            subprocess.run(["waydroid", "upgrade"], stdout=sys.stderr)
            subprocess.run(["systemctl", "stop", "waydroid-container.service"], stdout=sys.stderr)
    externe.avance(100)
