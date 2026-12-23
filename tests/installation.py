#!/usr/bin/env python3
"""Installe Teraoctet sur un disque virtuel vide, puis demarre le systeme installe."""
import subprocess, time

from vm import VM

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
print("INSTALL", vm.sh("lsblk /dev/vda"), flush=True)
vm.fin()
