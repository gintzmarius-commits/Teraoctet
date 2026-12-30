#!/usr/bin/env python3
"""Installe Teraoctet sur un disque virtuel vide, puis demarre le systeme installe."""
import subprocess, sys, time

from vm import SORTIE, VM

DISQUE = "/tmp/disque.qcow2"
subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", DISQUE, "30G"], check=True)
vm = VM("installation", disque=DISQUE)
vm.pret(); time.sleep(25)
DY = -44 if vm.neuf else 0  # notre bureau centre les fenetres entre la barre et le dock


def ecrire(texte):  # lettres placees au meme endroit en AZERTY et en QWERTY
    for c in texte:
        vm.touches(c); time.sleep(0.15)


vm.clic(1147, 1024); time.sleep(20); vm.capture("30-bienvenue")
for nom in ("31-emplacement", "32-clavier", "33-partitions"):
    vm.touches("alt", "s"); time.sleep(6); vm.capture(nom)
vm.clic(700, 415 + DY); time.sleep(4); vm.capture("34-effacer")
vm.touches("alt", "s"); time.sleep(5); vm.capture("35-utilisateur")
for y, t in ((386, "teo"), (455, "tresordunord"), (523, "tresordunord")):  # mot de passe de la VM d'essai
    vm.clic(960, y + DY); time.sleep(0.5); ecrire(t)
time.sleep(3); vm.capture("36-utilisateur-rempli")
vm.touches("alt", "s"); time.sleep(5); vm.capture("37-resume")
vm.touches("alt", "s"); time.sleep(4); vm.capture("38-confirmation")
vm.touches("ret"); time.sleep(5); vm.capture("39-installation")

# Calamares demonte le disque en dernier : c'est le signe que l'installation est finie.
for i in range(60):
    time.sleep(15)
    if i % 4 == 0:
        vm.capture(f"40-progression-{i // 4:02d}")
    if "FINI" in vm.sh("mount | grep -q calamares-root || echo FI''NI", 20):
        break
time.sleep(5); vm.capture("41-termine")
verif = vm.sh("mkdir -p /m; mount -o ro /dev/vda1 /m && { grep -E '^PRETTY_NAME|^LOGO' /m/etc/os-release; grep -oE \"menuentry '[^']*'\" /m/boot/grub/grub.cfg; "
              "ls -l /m/etc/localtime /m/usr/bin/calamares; ls -a /m/home/teo; }; umount /m; grep -iE 'error|failed|zram' /root/.cache/calamares/session.log | tail -20")
# Mises a jour, vues depuis le systeme installe.
vm.sh("mount /dev/vda1 /m && sed -i '/^\\s*linux/s/ quiet/ systemd.debug_shell=ttyS0 quiet/' /m/boot/grub/grub.cfg; umount /m")  # une console, pour la suite
verif += vm.sh("mount /dev/vda1 /m && for d in dev proc sys; do mount --bind /$d /m/$d; done; cp --remove-destination /etc/resolv.conf /tmp/r; mount --bind /tmp/r $(readlink -f /m/etc/resolv.conf) 2>/dev/null; "
               "grep -rhE '^(deb|URIs|Suites)' /m/etc/apt/sources.list /m/etc/apt/sources.list.d; grep -n background_image /m/boot/grub/grub.cfg; "
               "chroot /m apt-get update 2>&1 | tail -4; chroot /m apt-config dump | grep Periodic; chroot /m unattended-upgrade --dry-run -v 2>&1 | tail -12; "
               "chroot /m apt list --upgradable 2>/dev/null; echo MAJ-FAIT; umount -R /m", 300)
print("INSTALL", verif, flush=True)
(SORTIE / "journal.txt").write_text(verif)
vm.sh("sync"); vm.fin()
if "PRETTY_NAME=\"Teraoctet" not in verif or "menuentry 'Teraoctet" not in verif:
    sys.exit("Installation incomplete")

vm = VM("installe", disque=DISQUE, installe=True)
for i in range(15):
    time.sleep(3); vm.capture(f"50-demarrage-{i:02d}")
time.sleep(20); vm.capture("51-connexion")
vm.touches("ret"); time.sleep(3); vm.capture("52-mot-de-passe")
ecrire("tresordunord"); vm.touches("ret")
time.sleep(30); vm.capture("53-bureau-installe")
# Le bureau ouvert est le notre, sans rien choisir, et les alarmes y sont pretes.
etat = vm.sh("pgrep -u teo -x teraoctet-burea >/dev/null && echo NOTRE''-BUREAU; pgrep -u teo -x gnome-shell; systemctl --user -M teo@ is-active teraoctet-reveils.path; systemctl --failed --no-pager; ls /home/teo")
print("INSTALLE", etat, flush=True); (SORTIE / "journal.txt").write_text(verif + etat)
vm.fin()
if "NOTRE-BUREAU" not in etat or "\nactive" not in etat:
    sys.exit("Le PC installe n'ouvre pas le bureau de Teraoctet")
if not all(d in etat for d in ("Documents", "Images", "Musique")):
    sys.exit("Tes dossiers n'ont pas ete crees")
