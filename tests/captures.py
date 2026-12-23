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
vm.capture("01-premier-ecran")
vm.touches("esc"); time.sleep(2); vm.touches("esc"); time.sleep(3)
vm.souris(1500, 500)
vm.capture("02-bureau")

vm.clic(L - 60, 14); time.sleep(3); vm.capture("03-reglages-rapides"); vm.touches("esc"); time.sleep(1)
vm.clic(L // 2, 14); time.sleep(3); vm.capture("04-calendrier"); vm.touches("esc"); time.sleep(1)
vm.clic(1500, 500, "right"); time.sleep(2); vm.capture("05-menu-bureau"); vm.touches("esc"); time.sleep(1)

vm.lancer("nautilus")
for i in range(8):
    time.sleep(0.12); vm.capture(f"06-ouverture-{i}")
time.sleep(8); vm.capture("07-fichiers")
vm.lancer("gnome-text-editor"); time.sleep(8); vm.capture("08-deux-applis")
vm.touches("meta_l", "h")
for i in range(8):
    time.sleep(0.04); vm.capture(f"09-reduire-{i}")
time.sleep(2)
vm.lancer("gnome-control-center"); time.sleep(8); vm.capture("10-parametres")
vm.user("gdbus call --session --dest org.freedesktop.Notifications --object-path /org/freedesktop/Notifications --method org.freedesktop.Notifications.Notify Teraoctet 0 teraoctet Teraoctet '\"Une notification en verre liquide\"' [] {} 8000"); time.sleep(2); vm.capture("11-notification")
vm.touches("meta_l"); time.sleep(4); vm.capture("12-vue-ensemble"); vm.touches("esc"); time.sleep(2); vm.touches("esc"); time.sleep(2)
vm.clic(1199, 1044); time.sleep(4); vm.capture("12b-applications"); vm.touches("esc"); time.sleep(1); vm.touches("esc"); time.sleep(2)
vm.lancer("gnome-software"); time.sleep(45); vm.capture("13-logiciels")
vm.clic(480, 306); time.sleep(8); vm.capture("13b-logiciels-installees")  # clic dans la barre laterale
vm.clic(480, 183); time.sleep(1)
for c in "vlc":
    vm.touches(c); time.sleep(0.2)
time.sleep(12); vm.capture("13c-logiciels-recherche")
vm.lancer("kgx"); time.sleep(8); vm.capture("14-console")
vm.user("gsettings set org.gnome.desktop.interface color-scheme prefer-dark"); time.sleep(3)
vm.clic(L - 60, 14); time.sleep(3); vm.capture("15-sombre"); vm.touches("esc")
vm.user("gsettings reset org.gnome.desktop.interface color-scheme"); time.sleep(2)
vm.clic(1079, 1044)
# Rebond : hauteur du haut du T blanc de l'icone sur chaque image.
hauteurs = []
for t, px in vm.rafale(120):
    y = next((y for y in range(1000, 1060) if min(px[(y * L + 1079) * 3:(y * L + 1079) * 3 + 3]) > 240), None)
    if not hauteurs or hauteurs[-1][1] != y:
        hauteurs.append((round(t, 2), y))
print("REBOND", hauteurs, flush=True)
time.sleep(20); vm.capture("16-installeur")

journal = [
    vm.sh("cat /etc/os-release; flatpak remotes --system; free -m; lsinitramfs /boot/initrd.img-* | grep -c themes/teraoctet; plymouth-set-default-theme"),
    vm.user("bash -c 'for e in $(gnome-extensions list --enabled); do gnome-extensions info $e | grep -E \"^ |@\"; done'"),
    vm.sh("flatpak search --system org.videolan.VLC | head -3", 120),
    vm.sh("journalctl -b --no-pager | grep -iE 'JS ERROR|Extension .*(Error|undefined)|Blur my Shell|gtk.css|Theme pars|segfault|coredump' -A6 | tail -150"),
    vm.sh("systemctl --failed --no-pager")]
vm.touches("alt", "f4"); time.sleep(2)
vm.user("gsettings set org.gnome.desktop.lockdown disable-lock-screen false"); vm.sh("loginctl lock-sessions"); time.sleep(5); vm.capture("17-verrouillage"); vm.touches("spc"); time.sleep(3); vm.capture("18-mot-de-passe")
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
vm.clic(802, 732); time.sleep(20); vm.capture("20-petit-ecran-0")
for i in (1, 2, 3):
    vm.touches("alt", "s"); time.sleep(6); vm.capture(f"20-petit-ecran-{i}")
vm.fin()

texte = "\n=====\n".join(journal).replace("\r", "")
(SORTIE / "journal.txt").write_text(texte)
print(texte)
etats = re.findall(r"State: (\w+)", texte) + re.findall(r"(?:État|Etat)\s*: (\w+)", texte)
if len(etats) != 6 or any(e not in ("ACTIVE", "ENABLED") for e in etats):
    sys.exit(f"Extensions pas toutes actives : {etats}")
