#!/usr/bin/env python3
"""Etape B de la 5.0 : le bureau, choisi a l'ecran de connexion, tourne seul a la place de GNOME Shell. On s'en sert, on compare la RAM, on en sort."""
import re, subprocess, sys, time

from vm import SORTIE, VM

journal, rates = [], []


def note(titre, texte):
    journal.append(f"===== {titre}\n{texte}"); print(journal[-1], flush=True)
    (SORTIE / "journal.txt").write_text("\n".join(journal).replace("\r", ""))


def exige(titre, texte, mot):
    note(titre, texte)
    if mot not in texte:
        rates.append(titre)


subprocess.run("mkdir -p /tmp/s/usr/bin /tmp/s/usr/share/wayland-sessions /tmp/s/usr/share/xdg-desktop-portal /tmp/s/usr/lib/systemd/user && install -m755 bureau/target/release/teraoctet-bureau bureau/session/teraoctet-session /tmp/s/usr/bin/ && "
               "cp bureau/session/teraoctet.desktop /tmp/s/usr/share/wayland-sessions/ && cp bureau/session/teraoctet-portals.conf /tmp/s/usr/share/xdg-desktop-portal/ && cp bureau/session/teraoctet.target /tmp/s/usr/lib/systemd/user/ && "
               "tar cf /tmp/seul.tar --owner=0 --group=0 -C /tmp/s usr", shell=True, check=True)
vm = VM("seul", ram="8G", options=["-drive", "file=/tmp/seul.tar,format=raw,if=virtio,readonly=on"])
vm.pret(); time.sleep(60)
RAM = "sync; echo 3 > /proc/sys/vm/drop_caches; sleep 2; free -m | awk '/^Mem/{print \"UTILISEE\", $3, \"Mo\"}'; for p in $(pgrep -u user -x gnome-shell) $(pgrep -u user -x teraoctet-burea); do awk -v n=$(cat /proc/$p/comm) '/^Pss:/{p=$2} END{printf \"RAM %s %.0f Mo\\n\", n, p/1024}' /proc/$p/smaps_rollup; done"
ram = lambda titre: note(titre, "\n".join(re.findall(r"(?:RAM \S+ \d+ Mo|UTILISEE \d+ Mo)", vm.sh(RAM, 60))))
ram("GNOME")
note("pose", vm.sh("tar xf /dev/vda -C /; apt-get update -qq; apt-get install -y -qq --no-install-recommends libseat1 2>&1 | tail -2; ldd /usr/bin/teraoctet-bureau | grep 'not found'; "
                   "mkdir -p /var/lib/AccountsService/users; printf '[User]\\nSession=teraoctet\\nSystemAccount=false\\n' > /var/lib/AccountsService/users/user; systemctl stop gdm; sleep 3; systemctl stop user@1000; systemctl restart accounts-daemon; systemctl start gdm", 240))
time.sleep(25); vm.capture("b0-seul")
exige("bureau seul", vm.sh("pgrep -a teraoctet; loginctl; pgrep -u user -x gnome-shell || echo SANS''-GNOME; journalctl -b --no-pager -o cat -t teraoctet-bureau | tail -40"), "SANS-GNOME")
if "ecran" not in journal[-1] and "écran :" not in journal[-1]:
    rates.append("aucun ecran")
ram("notre bureau, seul")
REPOS = "P=$(pgrep -u user -x teraoctet-burea); a=$(awk '{print $14+$15}' /proc/$P/stat); sleep 30; b=$(awk '{print $14+$15}' /proc/$P/stat); echo CPU-REPOS $((b - a)) centiemes de seconde en 30 s"
exige("repos, sans fenetre", vm.sh(REPOS, 60), "CPU-REPOS")
X = {n: 732 + 65 * i for i, n in enumerate(("fichiers", "navigateur", "boutique", "photos", "notes", "calculatrice", "console", "parametres"))}
clic = lambda n: (vm.clic(X[n], 1024), vm.souris(300, 600))
clic("calculatrice"); time.sleep(15); vm.capture("b1-calculatrice")
clic("notes"); vm.film("b2-ouvre", 24, 12); time.sleep(2)
for c in "bonjour":
    vm.touches(c)
time.sleep(1); vm.souris(960, 400); time.sleep(1); vm.capture("b2-tape")
clic("notes"); vm.film("b3-reduit", 20, 4); time.sleep(1)
for n in ("console", "fichiers", "parametres"):
    clic(n); time.sleep(9); vm.capture(f"b4-{n}")
ram("notre bureau, cinq fenetres")
exige("repos, cinq fenetres, Parametres devant", vm.sh(REPOS, 60), "CPU-REPOS")
note("qui travaille", vm.sh("top -b -d 10 -n 2 -w 120 | awk '/^top/{n++} n==2' | sed -n '7,16p'", 60))
# Partir sur une autre session et revenir, comme au changement d'utilisateur.
vm.touches("ctrl", "alt", "f5"); time.sleep(4); vm.capture("b5-ailleurs")
note("retour", vm.sh("N=$(ps -o tty= -p $(pgrep -u user -x teraoctet-burea) | tr -dc 0-9); echo ecran $N; chvt $N")); time.sleep(4); vm.capture("b5-revenu"); clic("notes"); time.sleep(3); vm.capture("b5-revenu-clic")
note("journal du bureau", vm.sh("journalctl -b --no-pager -o cat -t teraoctet-bureau | tail -60; echo; journalctl -b --no-pager -o short-monotonic _UID=1000 -p warning | tail -50"))
avant = vm.sh("echo PID-$(pgrep -u user -x teraoctet-burea)-")
vm.touches("ctrl", "alt", "delete"); time.sleep(12); vm.capture("b6-sorti")
# En mode essai, l'ecran de connexion rouvre tout seul la session : c'est donc un autre programme qui tourne.
note("sortie", vm.sh("echo PID-$(pgrep -u user -x teraoctet-burea)-"))
if re.findall(r"PID-(\d*)-", avant)[-1:] == re.findall(r"PID-(\d*)-", journal[-1])[-1:]:
    rates.append("sortie")
vm.fin()
if rates:
    sys.exit("RATE : " + ", ".join(rates))
