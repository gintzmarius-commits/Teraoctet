#!/usr/bin/env python3
"""Demarre l'ISO comme une vraie cle USB, en BIOS et en UEFI, puis en mode de secours."""
import time

from vm import VM

for nom, uefi in (("bios", False), ("uefi", True)):
    vm = VM(nom, installe=True, uefi=uefi)
    for i in range(24):
        time.sleep(1); vm.capture(f"60-{nom}-{i:02d}")
    time.sleep(50); vm.capture(f"61-{nom}-bureau")
    vm.fin()
    vm = VM(f"{nom}-secours", installe=True, uefi=uefi)
    for _ in range(40):  # le menu ne s'ouvre que pendant 2 secondes
        vm.touches("f4"); time.sleep(0.25)
    vm.capture(f"62-{nom}-menu")
    vm.touches("down"); time.sleep(1); vm.capture(f"63-{nom}-secours-choisi"); vm.touches("ret")
    time.sleep(100); vm.capture(f"64-{nom}-secours-bureau")
    vm.fin()

# Dock sans flou des PC anciens.
vm = VM("leger", extra="teraoctet=leger")
vm.pret(); time.sleep(25)
vm.lancer("nautilus"); time.sleep(8); vm.capture("65-leger-fichiers")
vm.clic(1860, 14); time.sleep(3); vm.capture("66-leger-menu")
etat = vm.sh("systemctl status teraoctet-graphismes --no-pager | tail -4; ls /run/teraoctet") + vm.user(
    "bash -c 'for e in $(gnome-extensions list --enabled); do gnome-extensions info $e | grep -E \"State|@\"; done'")
print("LEGER", etat, flush=True)
vm.fin()
