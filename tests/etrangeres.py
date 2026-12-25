#!/usr/bin/env python3
"""Les fenetres des applis de Flathub : boutons, cote, coins."""
import re, subprocess, sys, time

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
# L'extension chargee trop tard (disque lent) : le bureau doit quand meme s'afficher, pas la vue d'ensemble.
# D'abord sans nos deux o.hide(), pour verifier que l'essai provoque bien le defaut.
EXT = "/usr/share/gnome-shell/extensions/teraoctet@teraoctet/extension.js"
vm.sh(f"cp {EXT} /tmp/ext.js; sed -i '/^ *o\\.hide();/d' {EXT}; grep -c 'o.hide' {EXT}")
for tour in ("sans", "avec"):
    if tour == "avec":  # Avec le detail de ce que fait GNOME.
        etat = "o._shown, o._visible, o._animationInProgress, o._shownState, o._modal, Main.layoutManager._startingUp"
        vm.sh(f"sed -i \"s/^ *o\\.hide();/console.log('TRACE avant', {etat}); try {{ o.hide(); }} catch (e) {{ console.log('TRACE erreur', e, e.stack); }} console.log('TRACE apres', {etat}); "
              f"for (const t of [500, 2000, 6000]) setTimeout(() => console.log('TRACE', t, {etat}, o._overview?.controls?._stateAdjustment.value), t);/\" {EXT}; grep -c TRACE {EXT}")
    for ms in ("1.8", "5.0") if tour == "sans" else ("1.2", "1.5", "1.8", "2.1", "2.5", "3.0", "5.0", "8.0"):
        vm.user("gsettings set org.gnome.shell enabled-extensions '[]'"); time.sleep(1)
        vm.sh("systemctl stop gdm; sleep 2; systemctl start gdm --no-block; until pgrep -u user -x gnome-shell >/dev/null; do sleep 0.05; done; "
              f"until [ -S /run/user/1000/bus ]; do sleep 0.05; done; sleep {ms}")
        vm.user("gsettings set org.gnome.shell enabled-extensions \"['teraoctet@teraoctet']\""); time.sleep(3); vm.capture(f"tard-{tour}-{ms}-a"); time.sleep(6); vm.capture(f"tard-{tour}-{ms}-b")
        note(f"tard {tour} {ms}", vm.sh("journalctl -b --no-pager -o short-precise _COMM=gnome-shell --since -20s | grep -v 'org.gnome.Shell.desktop\\|gkr\\|Gdk' | cut -c17-260 | tail -30"))
    vm.sh(f"cp /tmp/ext.js {EXT}")
vm.user("gsettings reset org.gnome.shell enabled-extensions"); vm.sh("systemctl restart gdm"); time.sleep(10); vm.pret(); time.sleep(15); vm.capture("depart")
APPLIS = sys.argv[5].split() if len(sys.argv) > 5 and "." in sys.argv[5] else (
    "com.spotify.Client").split()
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
    if a == "com.discordapp.Discord":
        # Nos boutons poses sur sa barre doivent marcher : jaune, retour par le dock, vert, rouge.
        x, y = map(int, re.search(r'- Discord".*?\+\d+\+\d+ +\+(\d+)\+(\d+)', journal[-2]).groups())
        vm.clic(x + 16 + 46, y + 10 + 17); time.sleep(3); vm.capture("discord-jaune")
        vm.clic(1180, 1024); time.sleep(3); vm.capture("discord-revient"); vm.clic(x + 16 + 68, y + 10 + 17); time.sleep(3); vm.capture("discord-vert")
        vm.clic(24, 34 + 17); time.sleep(3); vm.capture("discord-rouge")

    vm.sh(f"flatpak kill {a}; pkill -KILL bwrap; pkill -KILL firefox"); time.sleep(4)
note("espace", vm.sh("df -h /var/lib/flatpak; free -m"))
note("journal", vm.sh("journalctl -b --no-pager -o cat | grep -E 'JS ERROR|Traceback' -A6 | tail -40"))
vm.fin()
