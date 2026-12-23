#!/usr/bin/env python3
"""Installe Teraoctet sur un disque virtuel vide, puis demarre le systeme installe."""
import subprocess, time

from vm import L, VM

DISQUE = "/tmp/disque.qcow2"
subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", DISQUE, "30G"], check=True)
vm = VM("installation", disque=DISQUE)
vm.pret(); time.sleep(25)
vm.clic(1079, 1044); time.sleep(20); vm.capture("30-bienvenue")
SUIVANT = (1328, 841)
for nom in ("31-emplacement", "32-clavier", "33-partitions"):
    vm.clic(*SUIVANT); time.sleep(6); vm.capture(nom)
vm.fin()
