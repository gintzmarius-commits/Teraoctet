#!/usr/bin/env python3
"""Installe Teraoctet sur un disque virtuel vide, puis demarre le systeme installe."""
import subprocess, sys, time

from vm import SORTIE, VM

DISQUE = "/tmp/disque.qcow2"
SUIVANT = (1328, 841)
subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", DISQUE, "30G"], check=True)
vm = VM("installation", disque=DISQUE)
vm.pret(); time.sleep(25)


def ecrire(texte):  # lettres placees au meme endroit en AZERTY et en QWERTY
    for c in texte:
        vm.touches(c); time.sleep(0.15)


vm.clic(1079, 1044); time.sleep(20); vm.capture("30-bienvenue")
for nom in ("31-emplacement", "32-clavier", "33-partitions"):
    vm.clic(*SUIVANT); time.sleep(6); vm.capture(nom)
vm.clic(632, 321); time.sleep(4); vm.capture("34-effacer")
vm.clic(*SUIVANT); time.sleep(5); vm.capture("35-utilisateur")
ecrire("teo")
for _ in range(3):
    vm.touches("tab"); time.sleep(0.3)
ecrire("tresordunord"); vm.touches("tab"); ecrire("tresordunord")  # mot de passe de la VM d'essai
time.sleep(3); vm.capture("36-utilisateur-rempli")
vm.clic(*SUIVANT); time.sleep(5); vm.capture("37-resume")
vm.clic(*SUIVANT); time.sleep(4); vm.capture("38-confirmation")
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
              "ls -l /m/etc/localtime /m/usr/bin/calamares; ls -a /m/home/teo; }; umount /m; grep -iE 'error|failed' /root/.cache/calamares/session.log | tail -20")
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
vm.fin()
