#!/usr/bin/env python3
"""Etape A de la 5.0 : notre bureau dans une fenetre de GNOME. Il s'ouvre, on s'en sert, et on compare sa RAM a celle de GNOME Shell.

Sans carte graphique, tout est dessine par le processeur, pour les deux."""
import re, subprocess, sys, time

from vm import SORTIE, VM

journal = []


def note(titre, texte):
    journal.append(f"===== {titre}\n{texte}"); print(journal[-1], flush=True)
    (SORTIE / "journal.txt").write_text("\n".join(journal).replace("\r", ""))


subprocess.run(["tar", "cf", "/tmp/bureau.tar", "--owner=0", "--group=0", "-C", "bureau/target/release", "teraoctet-bureau"], check=True)
vm = VM("bureau", ram="8G", options=["-drive", "file=/tmp/bureau.tar,format=raw,if=virtio,readonly=on"])
vm.pret(); time.sleep(60)
vm.sh("tar xf /dev/vda -C /usr/local/bin; chmod 755 /usr/local/bin/teraoctet-bureau; ldd /usr/local/bin/teraoctet-bureau | grep 'not found'")


def ram(titre):
    t = vm.sh("for p in $(pgrep -u user -x gnome-shell) $(pgrep -u user -f ^/usr/local/bin/teraoctet-bureau); do awk -v n=$(cat /proc/$p/comm) '/^Pss:/{p=$2} /^Private_Dirty:/{d=$2} END{printf \"RAM %s %.0f Mo dont %.0f a lui seul\\n\", n, p/1024, d/1024}' /proc/$p/smaps_rollup; done")
    note(titre, "\n".join(re.findall(r"RAM .* seul", t)))


ram("GNOME seul")
vm.lancer("--unit=bureau dbus-run-session -- /usr/local/bin/teraoctet-bureau --plein-ecran"); time.sleep(12)
vm.capture("a0-vide"); ram("notre bureau, vide")
X = {n: 732 + 65 * i for i, n in enumerate(("fichiers", "navigateur", "boutique", "photos", "notes", "calculatrice", "console", "parametres"))}
clic = lambda n: (vm.clic(X[n], 1024), vm.souris(300, 600))
clic("calculatrice"); time.sleep(25)  # la premiere appli reveille les services de la session
clic("calculatrice"); time.sleep(3); clic("notes"); time.sleep(12)
vm.touches("ctrl", "a"); time.sleep(2)  # Ctrl+Q sur le clavier francais
clic("notes"); vm.film("a1-ouvre", 24, 12); time.sleep(2); vm.capture("a1-ouvert")
clic("notes"); vm.film("a2-reduit", 20, 4); time.sleep(1); vm.capture("a2-reduit-fin")
clic("notes"); vm.film("a3-revient", 20, 4); time.sleep(1)
for n in ("console", "fichiers", "parametres"):
    clic(n); time.sleep(9); vm.capture(f"a4-{n}")
ram("notre bureau, cinq fenetres")
vm.clic(600, 255); vm.souris(300, 600); time.sleep(3); vm.capture("a5-agrandie")  # le bouton vert de Parametres
vm.clic(47, 61); vm.film("a6-dock-revient", 20, 4)
note("repos", vm.sh("P=$(pgrep -u user -f ^/usr/local/bin/teraoctet-bureau); a=$(awk '{print $14+$15}' /proc/$P/stat); sleep 30; b=$(awk '{print $14+$15}' /proc/$P/stat); echo CPU-REPOS $((b - a)) centiemes de seconde en 30 s", 60))
note("journal du bureau", vm.sh("journalctl --user-unit=bureau -b --no-pager -o cat | tail -40; journalctl -b --no-pager -o cat _SYSTEMD_USER_UNIT=bureau.service | tail -60"))
vm.fin()
if "notre bureau, vide\nRAM" not in "\n".join(journal) or "teraoctet-burea" not in "\n".join(journal):
    sys.exit("Notre bureau n'a pas demarre")
