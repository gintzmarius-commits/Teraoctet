#!/usr/bin/env python3
"""Les animations au ralenti, image par image : aucune secousse a l'arrivee, aucun saut au moment ou la vraie fenetre prend la place."""
import pathlib, subprocess, sys, time

import numpy as np
from PIL import Image, ImageDraw

from vm import H, L, SORTIE, VM, charger, greffe

LENT = 10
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
    # Difference avec l'image finale : elle doit fondre jusqu'a zero, sans marche.
    fin = images[-1][1].astype(np.int16)
    loin = [float(np.abs(i[1].astype(np.int16) - fin).mean()) for i in images]
    note(nom, f"{len(images)} images ; temps reel (ms) : ecart avec la precedente / avec la derniere\n" + "  ".join(f"{t * 1000 / LENT:.0f}:{e:.2f}/{l:.2f}" for (t, _), e, l in zip(images, ecarts, loin)))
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
if "--court" not in sys.argv:
    for c in ("calme", "rebond"):
        vm.user(f"gsettings set org.teraoctet caractere {c}"); time.sleep(1)
        film(f"{c}-1-ouvre", lambda: dock("notes"), 22); film(f"{c}-2-reduit", lambda: dock("notes"), 16)
        vm.sh("pkill gnome-text-edit"); time.sleep(4)
    vm.user("gsettings set org.teraoctet caractere fluide")
note("journal", vm.sh("journalctl -b --no-pager -o cat | grep -E 'JS ERROR|Teraoctet' -A8 | tail -60"))
vm.fin()
