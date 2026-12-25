#!/usr/bin/env python3
"""Ce que repond Flatpak quand le PC n'arrive pas a joindre Flathub, panne par panne."""
import subprocess, time

from vm import SORTIE, VM

subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", "/tmp/b.qcow2", "30G"], check=True)
vm = VM("boutique", disque="/tmp/b.qcow2")
vm.pret(); time.sleep(20)
journal = []


def note(commande, delai=90):
    journal.append(f"===== {commande}\n{vm.sh(commande, delai)}"); print(journal[-1], flush=True)


CODE = r'''
import gi; gi.require_version("Flatpak","1.0"); gi.require_version("NM","1.0")
from gi.repository import Flatpak as F, Gio
print("RESEAU", Gio.NetworkMonitor.get_default().get_network_available(), Gio.NetworkMonitor.get_default().get_connectivity().value_nick)
i = F.Installation.new_system(None)
t = F.Transaction.new_for_installation(i, None); t.add_default_dependency_sources(); t.add_install("flathub", "app/com.spotify.Client/x86_64/stable", None)
t.connect("ready", lambda t: print("PRET") or False)
try: t.run(None)
except Exception as e: print("TRANSACTION", e)
try: print("DIRECT", F.Installation.new_system(None).fetch_remote_ref_sync("flathub", F.RefKind.APP, "com.spotify.Client", None, "stable", None).get_commit())
except Exception as e: print("DIRECT", e)
'''
import base64
vm.sh("echo " + base64.b64encode(CODE.encode()).decode() + " | base64 -d > /tmp/essai.py; chmod 644 /tmp/essai.py")
U = "runuser -u user -- env XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus "
E = U + "python3 /tmp/essai.py 2>&1 | grep -a '^RESEAU\\|^PRET\\|^TRANS\\|^DIRECT'"
V = "rm -rf /home/user/.cache/flatpak; "
note("timedatectl; dpkg -l | grep -i 'timesync\\|chrony\\|ntp\\|ca-cert\\|network-manager\\|curl'; nmcli general")
note(E)
note(V + "date -s '2020-01-01'; " + E)
note(V + "date -s '2026-12-20'; " + E)
note(V + "hwclock -s; date -s '+1 hour'; " + E)
note(V + "hwclock -s; date; cp /etc/hosts /tmp/h; echo '127.0.0.1 dl.flathub.org' >> /etc/hosts; " + E + "; cp /tmp/h /etc/hosts")
note(V + "cp /etc/resolv.conf /tmp/r; echo 'nameserver 127.0.0.9' > /etc/resolv.conf; " + E + "; cat /tmp/r > /etc/resolv.conf")
note(V + "mkdir -p /home/user/.cache/flatpak; chown root /home/user/.cache/flatpak; " + E + "; ls -la /home/user/.cache")
note(V + "nmcli networking off; sleep 2; nmcli general; " + E)
vm.user("systemd-run --user -q teraoctet-boutique appstream://com.spotify.Client"); time.sleep(5); vm.clic(752, 443); time.sleep(6); vm.capture("sans-reseau")
note("nmcli networking on; sleep 8; nmcli general; " + E)
(SORTIE / "journal.txt").write_text("\n".join(journal)); vm.fin()
