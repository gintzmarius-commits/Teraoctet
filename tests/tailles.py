#!/usr/bin/env python3
"""L'interface sur les petits ecrans : un 12 pouces en 1920x1200 (GNOME y choisit 150 % tout seul), puis un vieux 1366x768."""
import base64, subprocess, time

from vm import SORTIE, VM, charger, greffe

journal = []


def note(titre, texte):
    journal.append(f"===== {titre}\n{texte}")
    print(journal[-1], flush=True)
    (SORTIE / "journal.txt").write_text("\n".join(journal))


def edid(l, bl, h, bh, horloge, cml, cmh):
    """Un ecran imaginaire, sans nom ni numero, comme beaucoup de dalles de portables."""
    e = bytearray(128)
    e[0:8] = b"\0\xff\xff\xff\xff\xff\xff\0"
    e[8:10] = (20 << 10 | 19 << 5 | 20).to_bytes(2, "big")  # TST
    e[10:12] = (0x1234).to_bytes(2, "little")
    e[16:25] = bytes([1, 34, 1, 4, 0xA5, cml, cmh, 120, 3])
    e[25:35] = bytes.fromhex("ee91a3544c99260f5054")
    e[38:54] = b"\1\1" * 8
    mml, mmh = cml * 10, cmh * 10
    e[54:72] = (horloge // 10).to_bytes(2, "little") + bytes([l & 255, bl & 255, l >> 8 << 4 | bl >> 8, h & 255, bh & 255, h >> 8 << 4 | bh >> 8, 64, 16, 16 | 0, 0, mml & 255, mmh & 255, mml >> 8 << 4 | mmh >> 8, 0, 0, 0x18])
    for o in (72, 90, 108):
        e[o:o + 18] = b"\0\0\0\x10" + b"\0" * 14
    e[127] = -sum(e[:127]) & 255
    return bytes(e)


DOUZE = edid(1920, 184, 1200, 36, 156100, 26, 16)  # un 12 pouces


def change(faux):
    """La commande qui arrete le bureau, et remplace l'ecran de QEMU par cet ecran imaginaire quand le pilote repart."""
    return (f"mkdir -p /lib/firmware/edid; echo {base64.b64encode(faux).decode()} | base64 -d > /lib/firmware/edid/petit.bin; "
            "echo edid/petit.bin > /sys/module/drm/parameters/edid_firmware; systemctl stop gdm; sleep 3; "
            "v=$(basename $(ls -d /sys/bus/virtio/drivers/virtio_gpu/virtio*)); echo $v > /sys/bus/virtio/drivers/virtio_gpu/unbind; sleep 1; echo $v > /sys/bus/virtio/drivers/virtio_gpu/bind; sleep 2; "
            "cat /sys/class/drm/card*-Virtual-*/modes | head -2; md5sum /sys/class/drm/card*-Virtual-*/edid /lib/firmware/edid/petit.bin; dmesg | tail -5")


ETAT = """gdbus call --session --dest org.gnome.Mutter.DisplayConfig --object-path /org/gnome/Mutter/DisplayConfig --method org.gnome.Mutter.DisplayConfig.GetCurrentState | grep -oE "\\[\\(0, 0, [0-9.]+" """


def essai(nom, taille, faux=None):
    disque = f"/tmp/{nom}.qcow2"
    subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", disque, "30G"], check=True)
    vm = VM(nom, disque=disque, options=greffe(), taille=taille)
    vm.pret(); time.sleep(10)
    if faux:
        note(nom + " faux ecran", vm.sh(change(faux)))
        vm.sh("systemctl start gdm"); time.sleep(25); vm.pret(); time.sleep(8)
        note(nom + " GNOME seul", vm.user(f"sh -c '{ETAT}'")); vm.capture(f"{nom}-0-avant")
    note(nom + " greffe", vm.sh(charger(), 420))
    time.sleep(10); vm.pret(); time.sleep(20)
    note(nom + " ecran", vm.sh("journalctl -b -u teraoctet-graphismes -o cat --no-pager | tail -4; cat /etc/xdg/monitors.xml; tail -3 /run/teraoctet/interface.css"))
    echelle = float((vm.user(f"sh -c '{ETAT}'").split("[(0, 0, ") + ["1"])[1].split()[0].split("\r")[0])
    note(nom + " echelle", str(echelle))
    L, H = taille[0] / echelle, taille[1] / echelle
    clic = lambda x, y, b="left": vm.clic(x * echelle, y * echelle, b)

    def dock(rang, facteur=1):
        """Clique l'icone numero rang : 9 applis, puis le panneau et la corbeille."""
        u = max(.72, min(1, 1 - 1.5 * (1 - H / 1080))) * facteur
        n = 11
        long = 2 * 13 + n * 54 + 5.5 + 11 * n
        clic(L / 2 + u * (-long / 2 + 13 + 27 + rang * 65 + (16.5 if rang > 8 else 0)), H - 12 - (82 - 11 - 27) * u)

    def loin():
        vm.souris(taille[0] - 20, taille[1] // 2)

    vm.capture(f"{nom}-1-bureau")
    dock(9); time.sleep(3); vm.capture(f"{nom}-2-tiroir"); vm.touches("esc"); time.sleep(1.5)
    dock(7); loin(); vm.film(f"{nom}-3-parametres-film", 20); time.sleep(3); vm.capture(f"{nom}-3-parametres")
    for p in ("fenetres", "dock", "anim", "ecran", "reste", "infos"):
        vm.lancer(f"teraoctet-parametres {p}"); time.sleep(2.5); vm.capture(f"{nom}-3-{p}")
    note(nom + " fenetres", vm.user("cat /home/user/.cache/teraoctet/fenetres.json"))
    vm.touches("alt", "f4"); time.sleep(1.5)
    for i, (rang, n) in enumerate(((2, "boutique"), (3, "photos"), (0, "fichiers"), (1, "navigateur"))):
        dock(rang); loin(); time.sleep(14 if n == "navigateur" else 9); vm.capture(f"{nom}-{4 + i}-{n}"); vm.touches("alt", "f4"); time.sleep(2)
    vm.lancer("gnome-control-center"); time.sleep(8); vm.capture(f"{nom}-8-reglages"); vm.touches("alt", "f4"); time.sleep(2)
    clic(L - 60, 17); time.sleep(2); vm.capture(f"{nom}-8-menu"); vm.touches("esc"); time.sleep(1)
    for t, f in (("petit", .85), ("grand", 1.2)):
        vm.user(f"gsettings set org.teraoctet dock {t}"); time.sleep(1.5); vm.capture(f"{nom}-9-dock-{t}")
        dock(9, f); time.sleep(3); vm.capture(f"{nom}-9-tiroir-{t}"); vm.touches("esc"); time.sleep(1.5)
    vm.user("gsettings set org.teraoctet temoin socle"); vm.user("gsettings set org.teraoctet dock moyen"); dock(5); loin(); time.sleep(4); vm.capture(f"{nom}-9-socle")
    vm.user("gsettings reset org.teraoctet temoin"); vm.touches("alt", "f4"); time.sleep(2)
    dock(8); loin(); time.sleep(20); vm.capture(f"{nom}-i0-installeur")
    for i in (1, 2, 3):
        vm.touches("alt", "s"); time.sleep(6); vm.capture(f"{nom}-i{i}-installeur")
    vm.sh("pkill -f calamares"); time.sleep(2)
    if faux:
        # La taille change depuis Parametres : 100 %, on garde ; puis 150 %, sans reponse, GNOME revient.
        vm.lancer("teraoctet-parametres ecran"); time.sleep(4); vm.capture(f"{nom}-a0-ecran")
        code = ("import gi; from gi.repository import Gio, GLib; p=Gio.DBusProxy.new_for_bus_sync(Gio.BusType.SESSION,0,None,'org.gnome.Mutter.DisplayConfig','/org/gnome/Mutter/DisplayConfig','org.gnome.Mutter.DisplayConfig',None); "
                "print([m for m in p.call_sync('GetCurrentState',None,0,-1,None).unpack()[1][0][1] if m[6]])")
        note("modes", vm.user(f'python3 -c "{code}"'))
        # Fenetre centree : la rangee de cases est a droite de la premiere ligne.
        k = max(.86, min(1, H / 1080))
        x0, y0 = (L + 860 * k) / 2, 34 + (H - 34 - 560 * k) / 2
        clic(x0 - (24 + 18 + 262) * k, y0 + (56 + 4 + 4 + 32) * k); time.sleep(3); vm.capture(f"{nom}-a1-cent"); note("apres clic", vm.user(f"sh -c '{ETAT}'"))
        time.sleep(22); vm.capture(f"{nom}-a2-retour"); note("sans reponse", vm.user(f"sh -c '{ETAT}'"))
    note(nom + " erreurs", vm.sh("journalctl -b --no-pager -o cat | grep -iE 'JS ERROR|Traceback|Error:|interface.css|gtk.css|Theme pars|segfault|coredump|monitor conf|monitors.xml|CRITICAL' -A5 | tail -60"))
    vm.fin()


if __name__ == "__main__":
    essai("douze", (1920, 1200), DOUZE)
    essai("vieux", (1366, 768))
