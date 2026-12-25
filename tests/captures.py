#!/usr/bin/env python3
"""Demarre l'ISO dans QEMU, pilote la souris et le clavier, enregistre des captures.

Usage : captures.py ISO DOSSIER_ISO_MONTE DOSSIER_CAPTURES
Echoue si une extension GNOME est en erreur.
"""
import re, subprocess, sys, time

from vm import H, L, SORTIE, VM

vm = VM("bureau")
for i in range(12):  # animation de demarrage
    time.sleep(1.5); vm.capture(f"00-demarrage-{i:02d}")
vm.pret()
time.sleep(25)
vm.souris(960, 700); time.sleep(1); vm.capture("01-premier-ecran")
Y = H - 56  # milieu des icones du dock

vm.clic(L - 60, 17); time.sleep(3); vm.capture("03-reglages-rapides"); vm.touches("esc"); time.sleep(1)
vm.clic(24, 17); time.sleep(2); vm.capture("04-menu"); vm.touches("esc"); time.sleep(1)
vm.clic(1500, 500, "right"); time.sleep(2); vm.capture("05-menu-bureau"); vm.touches("esc"); time.sleep(1)
vm.clic(627, Y); vm.souris(960, 700); vm.film("06-ouvrir", 20); time.sleep(4); vm.capture("07-fichiers")
vm.clic(627, Y); vm.souris(960, 700); vm.film("09-reduire", 20); time.sleep(1)
vm.clic(1082, Y); vm.souris(960, 700); time.sleep(6); vm.capture("10-parametres")
vm.user("gdbus call --session --dest org.freedesktop.Notifications --object-path /org/freedesktop/Notifications --method org.freedesktop.Notifications.Notify Teraoctet 0 teraoctet Teraoctet '\"Une notification\"' [] {} 8000"); time.sleep(2); vm.capture("11-notification")
vm.clic(1228, Y); time.sleep(3); vm.capture("12-applications"); vm.touches("esc"); time.sleep(1); vm.touches("esc"); time.sleep(1)
vm.clic(757, Y); time.sleep(45); vm.capture("13-boutique")
vm.clic(692, Y); time.sleep(14); vm.capture("14-navigateur")
vm.user("gsettings set org.gnome.desktop.interface color-scheme prefer-dark"); time.sleep(3)
vm.clic(L - 60, 17); time.sleep(3); vm.capture("15-sombre"); vm.touches("esc")
vm.user("gsettings reset org.gnome.desktop.interface color-scheme"); time.sleep(2)
vm.clic(1147, Y); time.sleep(20); vm.capture("16-installeur")

journal = [
    vm.sh("cat /etc/os-release; flatpak remotes --system; free -m; lsinitramfs /boot/initrd.img-* | grep -c themes/teraoctet; plymouth-set-default-theme; ls /home/user"),
    vm.user("bash -c 'for e in $(gnome-extensions list --enabled); do gnome-extensions info $e | grep -E \"^ |@\"; done'"),
    vm.sh("journalctl -b --no-pager | grep -iE 'JS ERROR|Extension .*(Error|undefined)|Traceback|gtk.css|interface.css|Theme pars|segfault|coredump' -A6 | tail -150"),
    vm.sh("systemctl --failed --no-pager; systemd-analyze")]
vm.touches("alt", "f4"); time.sleep(2)
vm.user("gsettings set org.gnome.desktop.lockdown disable-lock-screen false"); vm.sh("loginctl lock-sessions"); time.sleep(3); vm.souris(900, 500); time.sleep(1)
vm.capture("17-verrouillage"); vm.touches("spc"); time.sleep(3); vm.capture("18-mot-de-passe")
vm.fin()

vm = VM("connexion", "noautologin")
vm.pret()
time.sleep(20); vm.capture("19-connexion")
journal.append(vm.sh("journalctl -b --no-pager | grep -E 'JS ERROR|Extension' -A6 | tail -60"))
vm.fin()

# Petit ecran, courant sur les PC anciens : rien ne doit etre coupe dans l installeur.
subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", "/tmp/petit.qcow2", "30G"], check=True)
vm = VM("petit", disque="/tmp/petit.qcow2", taille=(1366, 768))
vm.pret(); time.sleep(25)
vm.clic(1366 // 2 + 134, 768 - 44); time.sleep(20); vm.capture("20-petit-ecran-0")
for i in (1, 2, 3):
    vm.touches("alt", "s"); time.sleep(6); vm.capture(f"20-petit-ecran-{i}")
vm.fin()

texte = "\n=====\n".join(journal).replace("\r", "")
(SORTIE / "journal.txt").write_text(texte)
print(texte)
etats = re.findall(r"State: (\w+)", texte) + re.findall(r"(?:État|Etat)\s*: (\w+)", texte)
if len(etats) != 2 or any(e not in ("ACTIVE", "ENABLED") for e in etats):
    sys.exit(f"Extensions pas toutes actives : {etats}")
