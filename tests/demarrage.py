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
