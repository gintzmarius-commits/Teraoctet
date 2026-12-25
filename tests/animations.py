#!/usr/bin/env python3
"""Les animations au ralenti, image par image : aucune secousse a l'arrivee, aucun saut au moment ou la vraie fenetre prend la place."""
import pathlib, subprocess, sys, time

import numpy as np
from PIL import Image, ImageDraw

from vm import H, L, SORTIE, VM, charger, greffe

LENT = 10
# Le journal du premier clic : chaque etape, de la souris jusqu'au lancement.
E = pathlib.Path("config/includes.chroot/usr/share/gnome-shell/extensions/teraoctet@teraoctet")
for f, marques in {"dock.js": ["_presse(e) {", "_lache() {", "clic(i, bouton) {", "_survol() {"], "vols.js": ["lance(app, depuis = null) {", "renonce(v = null) {"]}.items():
    t = (E / f).read_text()
    for m in marques:
        assert f"\n    {m}" in t, m
        t = t.replace(f"\n    {m}", f"\n    {m} console.log('TRACE {m.split('(')[0]}', GLib.get_monotonic_time() / 1000 | 0, this.bouton?.hover, this.bouton?.pressed);", 1)
    t = t.replace("    constructor({tiroir}) {", "    constructor({tiroir}) { global.stage.connect('captured-event', (_s, e) => { if ([3, 4, 5].includes(e.type())) console.log('TRACE souris', e.type(), GLib.get_monotonic_time() / 1000 | 0, ...e.get_coords(), String(global.stage.get_event_actor(e))); return false; });", 1)
    (E / f).write_text(t)
subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", "/tmp/b.qcow2", "30G"], check=True)
vm = VM("animations", disque="/tmp/b.qcow2", options=greffe())
vm.pret(); time.sleep(10)
journal = []


def note(titre, texte):
    journal.append(f"===== {titre}\n{texte}"); print(journal[-1], flush=True)
    (SORTIE / "journal.txt").write_text("\n".join(journal).replace("\r", ""))


vm.sh("mkdir -p /etc/systemd/user/org.gnome.Shell@wayland.service.d; printf '[Service]\\nEnvironment=GNOME_SHELL_SLOWDOWN_FACTOR=%d\\n' > /etc/systemd/user/org.gnome.Shell@wayland.service.d/lent.conf" % LENT)
note("greffe", vm.sh(charger(), 420)); time.sleep(10); vm.pret(); time.sleep(40)
note("ralenti", vm.sh("tr '\\0' '\\n' < /proc/$(pgrep -u user -x gnome-shell)/environ | grep SLOW"))


def ecran():
    vm.qmp("screendump", filename="/tmp/a.ppm")
    return np.frombuffer(pathlib.Path("/tmp/a.ppm").read_bytes()[-L * H * 3:], np.uint8).reshape(H, L, 3)


vm.souris(300, 600); time.sleep(3)
BUREAU = ecran()[:985].astype(np.int16)


def cadre(image):
    """La fenetre a l'ecran : ce qui differe nettement du bureau vide, au-dessus du dock."""
    d = np.abs(image[:951].astype(np.int16) - BUREAU[34:]).max(axis=2) > 70
    x, y = np.flatnonzero(d.sum(axis=0) > 8), np.flatnonzero(d.sum(axis=1) > 8)
    return f"{x[0]},{y[0] + 34} {x[-1] - x[0] + 1}x{y[-1] - y[0] + 1}" if len(x) and len(y) else "-"


def film(nom, geste, duree=14, zone=None, vues=24):
    """Filme le geste, garde les images distinctes, mesure de combien l'image bouge a chaque fois."""
    geste()
    t0, images, avant = time.time(), [], None
    while time.time() - t0 < duree:
        vm.qmp("screendump", filename="/tmp/a.ppm")
        brut = pathlib.Path("/tmp/a.ppm").read_bytes()[-L * H * 3:]
        if brut != avant:
            images.append((time.time() - t0, np.frombuffer(brut, np.uint8).reshape(H, L, 3)[34:].copy())); avant = brut
    ecarts = [0] + [float(np.abs(a[1].astype(np.int16) - b[1]).mean()) for a, b in zip(images, images[1:])]
    suite, vu = [], None
    for (t, i), e in zip(images, ecarts):
        c = cadre(i)
        if e >= .004 or c != vu:
            suite.append(f"{t * 1000 / LENT:.0f}ms {c} ({e:.2f})"); vu = c
    note(nom, f"{len(images)} images : temps, cadre de la fenetre, (ecart avec la precedente)\n" + "\n".join("   ".join(suite[i:i + 6]) for i in range(0, len(suite), 6)))
    choix = sorted({round(i * (len(images) - 1) / (vues - 1)) for i in range(vues)}) if len(images) > vues else range(len(images))
    x, y, l, h = zone or (0, 0, L, H - 34)
    k = 480 / l
    p = Image.new("RGB", (4 * 480, -(-len(choix) // 4) * round(h * k)))
    for n, i in enumerate(choix):
        v = Image.fromarray(images[i][1][y:y + h, x:x + l]).resize((480, round(h * k)), Image.LANCZOS)
        ImageDraw.Draw(v).text((6, 4), f"{images[i][0] * 1000 / LENT:.0f} ms", fill="red")
        p.paste(v, (n % 4 * 480, n // 4 * round(h * k)))
    p.save(SORTIE / f"{nom}.jpg", quality=88)
    return images


DOCK = {n: 627 + 65 * i for i, n in enumerate(("fichiers", "navigateur", "boutique", "photos", "notes", "calculatrice", "console", "parametres", "installer"))}
def dock(nom, ailleurs=True):
    vm.clic(DOCK[nom], 1024)
    if ailleurs:
        vm.souris(300, 600)


def erreurs():
    return vm.sh("journalctl -b --no-pager -o cat _COMM=gnome-shell | grep -E 'JS ERROR|Error:' -A6 | tail -40")


vm.capture("avant"); note("erreurs au demarrage", erreurs())
dock("notes"); time.sleep(12); vm.capture("premier-clic")
note("premier clic", vm.sh("journalctl -b --no-pager -o short-precise _COMM=gnome-shell | grep TRACE | cut -c1-260 | tail -40"))
vm.sh("pkill gnome-text-edit"); time.sleep(4)
ZOOM = (560, 640, 800, 406)
for trajet in ("place", "attrape", "aspire"):
    vm.user(f"gsettings set org.teraoctet trajet {trajet}"); time.sleep(1)
    film(f"{trajet}-1-ouvre", lambda: dock("notes"), 22)
    film(f"{trajet}-2-reduit", lambda: dock("notes"), 13, None if trajet != "place" else None)
    film(f"{trajet}-3-rouvre", lambda: dock("notes"), 13)
    film(f"{trajet}-4-reduit-zoom", lambda: dock("notes", False), 13, ZOOM, 32)
    film(f"{trajet}-5-rouvre-zoom", lambda: dock("notes", False), 13, ZOOM, 32)
    vm.sh("pkill gnome-text-edit"); time.sleep(4)
vm.user("gsettings set org.teraoctet trajet place")

# Une appli longue a charger : la fenetre d'attente, puis la vraie qui prend sa place.
film("lente-1-navigateur", lambda: dock("navigateur"), 40, vues=32)
vm.clic(DOCK["navigateur"], 1024); vm.souris(300, 600); time.sleep(12)
# Une appli qui ne s'ouvre jamais : bouton rouge, puis clic ailleurs.
vm.sh(r"printf '[Desktop Entry]\nType=Application\nName=Lente\nExec=sleep 90\nIcon=com.valvesoftware.Steam\n' > /usr/share/applications/lente.desktop; update-desktop-database")
vm.user("gsettings set org.gnome.shell favorite-apps \"['org.gnome.Nautilus.desktop', 'org.gnome.TextEditor.desktop', 'lente.desktop']\""); time.sleep(12)
vm.capture("lente-dock")
X = {"lente": 910}
film("lente-2-attente", lambda: (vm.clic(X["lente"], 1024), vm.souris(300, 600)), 16)
film("lente-3-rouge", lambda: vm.clic(486, 235), 12)
vm.capture("lente-apres-rouge")
# La taille de chaque appli du systeme a sa premiere ouverture : elle part dans l'ISO (usr/share/teraoctet/fenetres.json).
note("applis", vm.sh("ls /usr/share/applications"))
for a in ("org.gnome.Nautilus", "org.teraoctet.Boutique", "org.teraoctet.Photos", "org.gnome.Calculator", "org.gnome.Console", "org.teraoctet.Parametres", "org.gnome.clocks", "org.gnome.Calendar",
          "org.gnome.Papers", "org.gnome.SystemMonitor", "org.gnome.Settings", "org.gnome.Loupe"):
    vm.lancer(f"sh -c 'gio launch /usr/share/applications/{a}.desktop; sleep 60'"); time.sleep(17)
    if a == "org.gnome.Calendar":
        vm.capture("plusieurs")
note("tailles", vm.sh("cat /home/user/.cache/teraoctet/fenetres.json"))
vm.sh("pkill -u user -f 'nautilus|boutique|loupe|calculator|kgx|control-center|clocks|calendar|papers|system-monitor|firefox'"); time.sleep(4)
vm.user("gsettings reset org.gnome.shell favorite-apps"); time.sleep(12)
if "--court" not in sys.argv:
    for c in ("calme", "rebond"):
        vm.user(f"gsettings set org.teraoctet caractere {c}"); time.sleep(1)
        film(f"{c}-1-ouvre", lambda: dock("notes"), 22); film(f"{c}-2-reduit", lambda: dock("notes"), 16)
        vm.sh("pkill gnome-text-edit"); time.sleep(4)
    vm.user("gsettings set org.teraoctet caractere fluide")
note("erreurs", erreurs())
vm.fin()
