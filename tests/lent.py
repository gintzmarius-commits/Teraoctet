#!/usr/bin/env python3
"""Banc : pourquoi l'installation echoue sur une cle USB, et pourquoi tout est lent depuis elle. Rien n'est corrige ici, on mesure."""
import json, pathlib, re, subprocess, sys, time

import vm as base
from vm import ISO, MONTE, SORTIE, VM

CLE = (35_000_000, 1500)  # une cle USB ordinaire : octets et acces par seconde
journal = []


def note(titre, texte):
    journal.append(f"===== {titre}\n{texte}"); print(journal[-1], flush=True)
    (SORTIE / "journal.txt").write_text("\n".join(journal).replace("\r", ""))


CHRONO = r'''
import json, os, pathlib, subprocess, sys, time
E = pathlib.Path("/home/user/.local/share/gnome-shell/extensions/chrono@essai")
if sys.argv[1] == "pose":
    E.mkdir(parents=True)
    (E / "metadata.json").write_text(json.dumps({"uuid": "chrono@essai", "name": "chrono", "description": "", "shell-version": ["48"]}))
    (E / "extension.js").write_text("""import GLib from 'gi://GLib';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
export default class extends Extension {
    enable() {
        global.display.connect('window-created', (_d, f) => f.get_compositor_private()?.connect('first-frame', () => console.log(`CHRONO ${GLib.get_monotonic_time()} ${f.get_wm_class()}|${f.get_title()}`)));
    }
}""")
    subprocess.run("chown -R user:user /home/user/.local; U='runuser -u user -- env XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus'; "
                   "$U gsettings set org.gnome.shell enabled-extensions \"['teraoctet@teraoctet','chrono@essai']\"; systemctl restart gdm", shell=True)
    sys.exit()
U = "runuser -u user -- env XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-0 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus "
j = subprocess.Popen(["journalctl", "-f", "-n0", "-o", "cat"], stdout=subprocess.PIPE, text=True)
os.set_blocking(j.stdout.fileno(), False)
r = {}
for a in sys.argv[2:]:
    time.sleep(2)
    while j.stdout.readline():
        pass
    t = time.monotonic()
    subprocess.Popen(U + f"systemd-run --user -q -p KillMode=process gio launch {'/usr/local/share' if os.path.exists(f'/usr/local/share/applications/{a}.desktop') else '/usr/share'}/applications/{a}.desktop", shell=True)
    while time.monotonic() - t < 150:
        l = j.stdout.readline()
        if l.startswith("CHRONO"):
            r[a] = round(int(l.split()[1]) / 1e6 - t, 2)
            break
        time.sleep(0 if l else .02)
    else:
        r[a] = None
j.kill()
print("CHRONO-RESULTAT", json.dumps(r))
'''
DOCK = ["org.gnome.Nautilus", "org.teraoctet.Boutique", "firefox-esr", "org.teraoctet.Photos", "org.gnome.TextEditor", "org.gnome.Calculator", "org.gnome.Console", "org.teraoctet.Parametres", "org.gnome.Papers"]


def cle(nom, iso, avant="", debit=CLE):
    """L'ISO branchee comme une cle USB lente ; ouvre toutes les applis du dock une premiere fois, les ferme, puis recommence."""
    pathlib.Path("/tmp/chrono.py").write_text(CHRONO)
    subprocess.run(["tar", "cf", "/tmp/chrono.tar", "--owner=0", "--group=0", "-C", "/tmp", "chrono.py"], check=True)
    vm = VM(nom, ram="8G", iso=iso, cle=debit, options=["-drive", "file=/tmp/chrono.tar,format=raw,if=virtio,readonly=on"])
    t = time.time(); vm.pret(); note(f"{nom} : bureau", f"{time.time() - t:.0f} s")
    vm.sh("tar xf /dev/vda -C /run; python3 /run/chrono.py pose", 60); time.sleep(12); vm.pret(); time.sleep(25)
    if avant:
        note(f"{nom} : avant", vm.sh(f"free -m; time ({avant}); free -m", 400))
    r = {}
    for fois in ("premiere", "deuxieme"):
        m = re.search(r"CHRONO-RESULTAT (\{.*\})", vm.sh("python3 /run/chrono.py mesure " + " ".join(DOCK), 900))
        r[fois] = json.loads(m[1]) if m else None
        vm.capture(f"{nom}-{fois}")
        vm.sh("pkill -u user -f 'nautilus|boutique|firefox|photos.py|text-editor|calculator|kgx|gnome-console|parametres|papers'; sleep 4")
    note(f"{nom} : secondes pour ouvrir", json.dumps(r, indent=1))
    note(f"{nom} : memoire", vm.sh("free -m; df -m / | tail -1; journalctl -b -o cat | grep -iE 'timed out|timeout' | sort | uniq -c | sort -rn | head -12; systemd-analyze blame | head -12"))
    vm.fin()


quoi = sys.argv[4:] or ["format", "cle", "flathub"]

if "format" in quoi:
    subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", "/tmp/f.qcow2", "40G"], check=True)
    vm = VM("format", disque="/tmp/f.qcow2")
    vm.pret(); time.sleep(15)
    note("partitions", vm.sh("printf 'label: gpt\\nsize=9G\\nsize=9G\\nsize=9G\\nsize=9G\\n' | sfdisk -q /dev/vda; mkfs.vfat -F32 /dev/vda1; mkfs.exfat /dev/vda2; mkfs.ntfs -Qq /dev/vda3; mkfs.ext4 -q /dev/vda4; "
                              "mkdir -p /sq /t; mount -o loop,ro /run/live/medium/live/filesystem.squashfs /sq; lsblk -f", 120))
    for n, f in enumerate(("vfat", "exfat", "ntfs", "ext4"), 1):
        note(f, vm.sh(f"mount /dev/vda{n} /t && mount | grep /t; rsync -aHAXSr --filter='-x trusted.overlay.*' /sq/ /t/ > /tmp/o 2>&1; echo RSYNC-CODE $?; tail -2 /tmp/o; ls -ld /t/bin /t/usr/bin/ln; "
                      "chroot /t ln -sf /etc/machine-id /var/lib/dbus/machine-id; echo CHROOT-CODE $?; umount /t", 900))
    vm.fin()

if "cle" in quoi:
    cle("cle-46", ISO)
    cle("cle-46-lue", ISO, "cat /run/live/medium/live/filesystem.squashfs > /dev/null")
    subprocess.run("apt-get install -y -qq squashfs-tools xorriso >/dev/null; cd /tmp; rm -rf plat; unsquashfs -q -n -d plat " + str(MONTE / "live/filesystem.squashfs") + " && unsquashfs -s " + str(MONTE / "live/filesystem.squashfs"), shell=True, check=True)
    for n, o in {"zstd": "-comp zstd -Xcompression-level 19 -b 256K", "zstd-1m": "-comp zstd -Xcompression-level 19 -b 1M"}.items():
        t = time.time()
        subprocess.run(f"cd /tmp; rm -f n.squashfs n.iso; mksquashfs plat n.squashfs {o} -quiet -no-progress; xorriso -indev {pathlib.Path(ISO).resolve()} -outdev n.iso -map n.squashfs /live/filesystem.squashfs -boot_image any keep 2>&1 | tail -2; ls -l n.squashfs n.iso", shell=True, check=True)
        note(n, f"{time.time() - t:.0f} s de compression, {pathlib.Path('/tmp/n.squashfs').stat().st_size / 1e6:.0f} Mo au lieu de {(MONTE / 'live/filesystem.squashfs').stat().st_size / 1e6:.0f}")
        cle(f"cle-{n}", "/tmp/n.iso")
        if n == "zstd":
            cle(f"cle-{n}-lue", "/tmp/n.iso", "cat /run/live/medium/live/filesystem.squashfs > /dev/null")

if "flathub" in quoi:
    subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", "/tmp/g.qcow2", "30G"], check=True)
    vm = VM("flathub", ram="8G", disque="/tmp/g.qcow2")
    vm.pret(); time.sleep(20)
    # /var/lib/flatpak et /var/tmp sur un vrai disque, comme une fois installe.
    vm.sh("mkfs.ext4 -q /dev/vda; mount /dev/vda /mnt; cp -a /var/lib/flatpak /mnt/flatpak; mkdir -m 1777 /mnt/tmp; mkdir -p /mnt/home; chown user /mnt/home; mount --bind /mnt/flatpak /var/lib/flatpak; mount --bind /mnt/tmp /var/tmp")
    RX = "$(cat /sys/class/net/e*/statistics/rx_bytes)"
    vide = "flatpak uninstall --system --all -y >/dev/null 2>&1; rm -rf /var/tmp/flatpak-cache*; sync; echo 3 > /proc/sys/vm/drop_caches"
    note("catalogue", vm.sh("time flatpak update --system --appstream 2>&1 | tail -1", 300))
    for app in ("org.videolan.VLC", "com.discordapp.Discord"):
        for qui, cmd in (("administrateur", ""), ("utilisateur", "runuser -u user -- env XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus ")):
            vm.sh(vide, 120)
            note(f"{app} {qui}", vm.sh(f"a={RX}; time {cmd}flatpak install --system -y --noninteractive flathub {app} 2>&1 | tail -8; echo RECU-MO $((({RX} - a) / 1000000)); flatpak list --system --columns=ref,size", 900))
    vm.sh("systemctl restart teraoctet-fenetres.service; flatpak install --system -y --noninteractive flathub org.videolan.VLC", 900)
    vm.ouvre_avec("gtk-launch org.videolan.VLC"); time.sleep(14); vm.capture("vlc-1"); vm.touches("ret"); time.sleep(4); vm.capture("vlc-2")
    note("fenetres", vm.sh("pgrep -af 'x11-frames|Xwayland|vlc' | cut -c1-200"))
    vm.fin()
