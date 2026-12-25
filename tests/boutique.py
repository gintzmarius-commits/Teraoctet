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


note("date; flatpak --version; flatpak remotes --show-details; cat /var/lib/flatpak/repo/config")
note("ls -la /var/lib/flatpak /var/lib/flatpak/repo /var/lib/flatpak/appstream /var/lib/flatpak/repo/tmp /var/lib/flatpak/repo/tmp/cache /var/lib/flatpak/repo/tmp/cache/summaries /var/lib/flatpak/repo/refs/remotes 2>&1")
note("df -h / /var/lib/flatpak; free -m")
note("flatpak remote-info flathub com.spotify.Client 2>&1 | head -20", user=True)
note("flatpak remote-ls --system --app flathub 2>&1 | wc -l", user=True)
vm.lancer("teraoctet-boutique"); time.sleep(75); vm.capture("a-catalogue")
vm.lancer("teraoctet-boutique appstream://com.spotify.Client"); time.sleep(8); vm.capture("b-fiche")
note("env G_MESSAGES_DEBUG=all python3 -c 'import gi; gi.require_version(\"Flatpak\",\"1.0\"); from gi.repository import Flatpak as F; i=F.Installation.new_system(None); t=F.Transaction.new_for_installation(i,None); t.add_default_dependency_sources(); t.add_install(\"flathub\",\"app/com.spotify.Client/x86_64/stable\",None); t.connect(\"ready\",lambda _t: print(\"PRET\",[o.get_ref() for o in _t.get_operations()]) or False); t.run(None)' 2>&1 | tail -40", user=True)
note("ls -laR /home/user/.cache/flatpak | head -30; flatpak update --appstream 2>&1 | tail -5; flatpak remote-info --system flathub com.spotify.Client 2>&1 | head -20")
note("journalctl -b --no-pager | grep -i flatpak | tail -40")
(SORTIE / "journal.txt").write_text("\n".join(journal)); vm.fin()
