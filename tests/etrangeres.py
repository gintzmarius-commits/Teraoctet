#!/usr/bin/env python3
"""Les fenetres des applis de Flathub : boutons, cote, coins."""
import subprocess, sys, time

from vm import SORTIE, VM, charger, greffe

subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", "/mnt/applis.qcow2", "60G"], check=True)
vm = VM("etrangeres", disque="/mnt/applis.qcow2", options=greffe())
vm.pret(); time.sleep(10)
journal = []


def note(titre, texte):
    journal.append(f"===== {titre}\n{texte}"); print(journal[-1], flush=True)
    (SORTIE / "journal.txt").write_text("\n".join(journal).replace("\r", ""))


note("greffe", vm.sh(charger(), 420)); time.sleep(10); vm.pret(); time.sleep(20)
note("disque", vm.sh("mkfs.ext4 -q /dev/vda; mkdir -p /m; mount /dev/vda /m; cp -a /var/lib/flatpak/. /m/; mkdir -p /m/cache; umount /m; mount /dev/vda /var/lib/flatpak; df -h /var/lib/flatpak; "
                     "mkdir -p /var/lib/flatpak/tmp /var/lib/flatpak/var; mount --bind /var/lib/flatpak/tmp /var/tmp; chmod 1777 /var/tmp; mount --bind /var/lib/flatpak/var /home/user/.var 2>/dev/null || { mkdir -p /home/user/.var; mount --bind /var/lib/flatpak/var /home/user/.var; }; cp -rT /etc/skel/.var /home/user/.var; chown -R user:user /home/user/.var; "
                     "systemctl restart teraoctet-fenetres.path; apt-get install -y -qq x11-utils 2>&1 | tail -1", 200))
vm.sh("rm -rf /home/user/.local/share/keyrings")
note("trousseau", vm.sh("sh -x /usr/lib/live/config/9990-teraoctet-trousseau 2>&1 | tail -4; ls -l /home/user/.local/share/keyrings; pkill gnome-keyring; sleep 1; echo ok"))
APPLIS = sys.argv[5].split() if len(sys.argv) > 5 and "." in sys.argv[5] else (
    "org.blender.Blender com.valvesoftware.Steam app.zen_browser.zen one.ablaze.floorp com.discordapp.Discord").split()
SANS_QUESTION = {a: " --no-first-run --no-default-browser-check" for a in ("com.google.Chrome", "com.brave.Browser", "com.microsoft.Edge")}
# Au demarrage, ces droits sont deja poses.
note("manettes", vm.sh("dpkg -l steam-devices | tail -1; udevadm control --reload; modprobe uinput; udevadm trigger -s misc; sleep 3; getfacl /dev/uinput 2>/dev/null || ls -l /dev/uinput"))
for a in APPLIS:
    r = vm.sh(f"flatpak install --system -y --noninteractive flathub {a} 2>&1 | tail -2; flatpak info --show-permissions {a} | grep sockets", 500)
    note("pose " + a, r)
    note("reglage " + a, vm.sh(f"cat /var/lib/flatpak/overrides/{a}"))
    vm.lancer(f"flatpak run {a}{SANS_QUESTION.get(a, '')}"); time.sleep(24); vm.capture(a.split(".")[-1] if a[:3] != "com" or a.count(".") > 2 else a.split(".")[1]); time.sleep(1)
    note("x11 " + a, vm.sh("export DISPLAY=:0 XAUTHORITY=$(ls /run/user/1000/.mutter-Xwaylandauth* | head -1); xwininfo -root -tree | grep -E '^ {5,14}0x' | grep -v '1x1\\|10x10' | head -14; "
                          "for w in $(xprop -root _NET_CLIENT_LIST | grep -oE '0x[0-9a-f]+'); do xprop -id $w WM_CLASS _MOTIF_WM_HINTS _GTK_FRAME_EXTENTS _NET_WM_WINDOW_TYPE _NET_FRAME_EXTENTS; done"))
    note("messages " + a, vm.sh("journalctl -b --no-pager -o cat _UID=1000 --since -28s | grep -v 'gnome-shell\\|^$' | cut -c1-200 | tail -9"))
    if a == "org.blender.Blender":
        time.sleep(30); vm.capture("blender-plus-tard"); note("blender", vm.sh("ps aux | grep -i blende[r] | cut -c1-200; free -m; dmesg | tail -4"))
        vm.sh(f"flatpak kill {a}"); time.sleep(3)
        vm.lancer(f"flatpak run --nosocket=x11 --socket=wayland --env=XDG_SESSION_TYPE=wayland {a}"); time.sleep(40); vm.capture("blender-wayland")
        note("blender wayland", vm.sh("journalctl -b --no-pager -o cat _UID=1000 --since -45s | grep -v gnome-shell | cut -c1-200 | tail -20"))
    vm.sh(f"flatpak kill {a}; pkill -KILL bwrap; pkill -KILL firefox"); time.sleep(4)
note("espace", vm.sh("df -h /var/lib/flatpak; free -m"))
note("journal", vm.sh("journalctl -b --no-pager -o cat | grep -E 'JS ERROR|Traceback' -A6 | tail -40"))
vm.fin()
