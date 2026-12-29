#!/usr/bin/env python3
"""Banc : combien de temps met chaque appli a s'ouvrir. cle : depuis l'ISO sur une cle USB tres lente ; « cle xz-1m » la compare a une autre compression. installe : une fois installe. flathub : les telechargements."""
import json, pathlib, re, subprocess, sys, time

from vm import ISO, MONTE, SORTIE, VM

LENTE = (6_000_000, 300)  # une tres mauvaise cle USB : octets et acces par seconde
EMMC = (150_000_000, 4000)
journal = []


def note(titre, texte):
    journal.append(f"===== {titre}\n{texte}"); print(journal[-1], flush=True)
    (SORTIE / "journal.txt").write_text("\n".join(journal).replace("\r", ""))


CHRONO = r'''
import glob, json, os, pathlib, subprocess, sys, time
if sys.argv[1] == "pose":  # le bureau ecrira un fichier par fenetre, au moment ou elle apparait
    f = pathlib.Path(sys.argv[2] + "/usr/share/gnome-shell/extensions/teraoctet@teraoctet/extension.js")
    avant = "        global.display.connectObject('window-created'"
    trace = "        global.window_manager.connect('map', (_w, a) => imports.gi.GLib.file_set_contents(`/run/user/1000/chrono-${imports.gi.GLib.get_monotonic_time()}`, String(a.meta_window.get_wm_class())));\n"
    s = f.read_text(); assert s.count(avant) == 1
    f.write_text(s.replace(avant, trace + avant)); sys.exit("POSE-OK")
compte, applis = sys.argv[1], sys.argv[2:]
U = f"runuser -u {compte} -- env XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-0 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus "
r = {}
for a in applis:
    for f in glob.glob("/run/user/1000/chrono-*"):
        os.remove(f)
    t = time.monotonic(); ou = "/usr/local/share" if os.path.exists(f"/usr/local/share/applications/{a}.desktop") else "/usr/share"
    subprocess.Popen(U + f"systemd-run --user -q -p KillMode=process gio launch {ou}/applications/{a}.desktop", shell=True)
    while time.monotonic() - t < 90 and not (f := glob.glob("/run/user/1000/chrono-*")):
        time.sleep(.02)
    r[a.split(".")[-1]] = round(int(f[0].split("-")[-1]) / 1e6 - t, 1) if f else None
    time.sleep(3)
print("CHRONO-RESULTAT", json.dumps(r))
'''
DOCK = ["org.gnome.Nautilus", "org.teraoctet.Boutique", "firefox-esr", "org.teraoctet.Photos", "org.gnome.TextEditor", "org.gnome.Calculator", "org.gnome.Console", "org.teraoctet.Parametres", "org.gnome.Papers"]
pathlib.Path("/tmp/chrono.py").write_text(CHRONO)
subprocess.run(["tar", "cf", "/tmp/chrono.tar", "--owner=0", "--group=0", "-C", "/tmp", "chrono.py"], check=True)
SONDE = ["-drive", "file=/tmp/chrono.tar,format=raw,if=virtio,readonly=on"]


def chronometre(vm, nom, disque="vda"):
    vm.sh(f"tar xf /dev/{disque} -C /run", 60)
    r = {}
    for fois in ("premiere", "deuxieme"):
        recu = vm.sh(f"python3 /run/chrono.py {vm.compte} " + " ".join(DOCK), 900)
        m = re.search(r"CHRONO-RESULTAT (\{.*\})", recu)
        r[fois] = json.loads(m[1]) if m else recu[-600:]
        vm.capture(f"{nom}-{fois}")
        vm.sh(f"pkill -u {vm.compte} -f 'nautilus|boutique|firefox|photos.py|text-editor|calculator|kgx|gnome-console|parametres|papers'; sleep 4")
    note(f"{nom} : secondes pour ouvrir", json.dumps(r, indent=1))
    note(f"{nom} : memoire", vm.sh("free -m"))


quoi = sys.argv[4:] or ["cle", "installe", "flathub"]

def cle(nom, iso=ISO, extra="", ram="8G", avant=""):
    vm = VM(nom, extra, ram=ram, iso=iso, cle=LENTE, options=SONDE)
    t = time.time(); vm.pret(); note(f"{nom} : bureau affiche apres", f"{time.time() - t:.0f} s")
    note(f"{nom} : chronometre pose", vm.sh("tar xf /dev/vda -C /run; python3 /run/chrono.py pose ''; systemctl restart gdm", 90)); time.sleep(20); vm.pret(); time.sleep(20)
    if avant:
        note(f"{nom} : avant", vm.sh(avant, 300))
    chronometre(vm, nom); note(f"{nom} : lu sur la cle", vm.sh("awk '{print $3 / 2048, \"Mo en\", $1, \"fois\"}' /sys/block/sda/stat")); vm.fin()


# Essayer des applis depuis la cle : elles vont dans la memoire. Un telechargement refuse faute de place y laisse tout ce qu'il a deja pris.
REMPLIT = "df -h /var/tmp | tail -1; dd if=/dev/urandom of=/var/tmp/plein bs=1M count=$(($(df --output=avail -m /var/tmp | tail -1) - 500)) status=none; df -h /var/tmp | tail -1; free -m"
if "pleine" in quoi:
    for ram in ("4G", "8G"):
        cle(f"pleine-{ram}", ram=ram, extra="systemd.mask=teraoctet-cle.service", avant=REMPLIT)

if "cle" in quoi:
    source = MONTE / "live/filesystem.squashfs"
    note("compression actuelle", subprocess.run(f"apt-get install -y -qq squashfs-tools xorriso >/dev/null; unsquashfs -s {source}; cd /tmp; rm -rf plat; unsquashfs -q -n -d plat {source}", shell=True, capture_output=True, text=True).stdout)
    cle("telle-quelle", extra="systemd.mask=teraoctet-cle.service")
    for n, o in {"xz-1m": "-comp xz -b 1M", "zstd-128k": "-comp zstd -Xcompression-level 19 -b 128K", "xz-128k": "-comp xz -b 128K"}.items():
        if n not in quoi:
            continue
        subprocess.run(f"cd /tmp; rm -f n.squashfs n.iso; mksquashfs plat n.squashfs {o} -quiet -no-progress; xorriso -indev {pathlib.Path(ISO).resolve()} -outdev n.iso -map n.squashfs /live/filesystem.squashfs -boot_image any keep 2>&1 | tail -2", shell=True, check=True)
        note(n, f"{pathlib.Path('/tmp/n.squashfs').stat().st_size / 1e6:.0f} Mo au lieu de {source.stat().st_size / 1e6:.0f}")
        cle(n, "/tmp/n.iso", "systemd.mask=teraoctet-cle.service")

if "installe" in quoi:
    subprocess.run([sys.executable, "tests/installation.py", ISO, str(MONTE), str(SORTIE / "installation")], check=True)
    vm = VM("prepare", disque="/tmp/disque.qcow2", options=SONDE); vm.pret()
    note("chronometre pose", vm.sh("mkdir -p /m; mount /dev/vda1 /m && sed -i '/^\\s*linux/s/ quiet/ systemd.debug_shell=ttyS0 quiet/' /m/boot/grub/grub.cfg; tar xf /dev/vdb -C /run; python3 /run/chrono.py pose /m; umount /m; sync"))
    vm.fin()
    vm = VM("installe", disque="/tmp/disque.qcow2", installe=True, compte="teo", ram="8G", options=SONDE)
    vm.qmp("block_set_io_throttle", device="virtio0", bps=EMMC[0], bps_rd=0, bps_wr=0, iops=EMMC[1], iops_rd=0, iops_wr=0)
    vm.pret(); time.sleep(15); vm.touches("ret"); time.sleep(3)
    for c in "tresordunord":  # mot de passe de la VM d'essai (voir installation.py)
        vm.touches(c); time.sleep(.15)
    vm.touches("ret"); time.sleep(30)
    chronometre(vm, "installe", "vdb"); vm.fin()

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
        vm.sh(vide, 120)
        note(app, vm.sh(f"a={RX}; time flatpak install --system -y --noninteractive flathub {app} 2>&1 | tail -8; echo RECU-MO $((({RX} - a) / 1000000)); flatpak list --system --columns=ref,size", 900))
    vm.sh("systemctl restart teraoctet-fenetres.service; flatpak install --system -y --noninteractive flathub org.videolan.VLC", 900)
    vm.ouvre_avec("gtk-launch org.videolan.VLC"); time.sleep(14); vm.capture("vlc-1"); vm.touches("ret"); time.sleep(4); vm.capture("vlc-2")
    vm.touches("meta_l", "up"); time.sleep(3); vm.souris(48, 52); time.sleep(2); vm.capture("vlc-3-survol")
    note("fenetres", vm.sh("pgrep -af 'x11-frames|Xwayland|vlc' | cut -c1-200"))
    vm.fin()
