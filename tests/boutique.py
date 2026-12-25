#!/usr/bin/env python3
"""Une vraie installation depuis la Boutique, a la souris, dans l'ISO telle quelle."""
import subprocess, time

from vm import SORTIE, VM

subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", "/tmp/b.qcow2", "30G"], check=True)
vm = VM("boutique", disque="/tmp/b.qcow2")
vm.pret(); time.sleep(20)
journal = []


def note(commande, delai=120, user=False):
    r = (vm.user if user else lambda c: vm.sh(c, delai))(commande)
    journal.append(f"===== {commande}\n{r}"); print(journal[-1], flush=True)


note("sed -i 's/_erreur, erreur/&/; s/print(\"boutique :\", erreur)/import traceback; print(\"boutique :\", repr(erreur), flush=True); traceback.print_exception(erreur)/' /usr/share/teraoctet/applis/boutique.py; grep -c traceback /usr/share/teraoctet/applis/boutique.py")
vm.user("systemd-run --user -q -E G_MESSAGES_DEBUG=flatpak teraoctet-boutique appstream://com.spotify.Client"); time.sleep(4); vm.capture("a-des-l-ouverture")
vm.clic(752, 443)
for i in range(4):
    time.sleep(3); vm.capture(f"b-clic-{i}")
time.sleep(60); vm.clic(752, 443)
for i in range(8):
    time.sleep(4); vm.capture(f"c-clic-{i}")
time.sleep(60); vm.capture("d-apres")
note("journalctl -b --no-pager -o cat | grep -vi 'polkit\\|find_used' | grep -i 'flatpak\\|boutique\\|ref\\|Trace\\|Error' | cut -c1-300 | tail -90")
note("flatpak list; ls -la /home/user/.cache/flatpak/system-cache/summaries; free -m; df -h /; date")
(SORTIE / "journal.txt").write_text("\n".join(journal)); vm.fin()
