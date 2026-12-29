#!/usr/bin/env python3
"""Etape B de la 5.0 : le bureau, choisi a l'ecran de connexion, tourne seul a la place de GNOME Shell. On s'en sert, on compare la RAM, on en sort."""
import re, subprocess, sys, time

from PIL import Image

from vm import SORTIE, VM

journal, rates = [], []


def note(titre, texte):
    journal.append(f"===== {titre}\n{texte}"); print(journal[-1], flush=True)
    (SORTIE / "journal.txt").write_text("\n".join(journal).replace("\r", ""))


def exige(titre, texte, mot):
    note(titre, texte)
    if mot not in texte:
        rates.append(titre)


GREFFE = "greffe" in sys.argv  # l'ISO est plus vieille que le bureau : on le pose dedans
POSES = "usr/bin/teraoctet-bureau usr/bin/teraoctet-session usr/share/wayland-sessions/teraoctet.desktop usr/share/xdg-desktop-portal/teraoctet-portals.conf usr/lib/systemd/user/teraoctet.target usr/share/teraoctet/applis/parametres.py"
if GREFFE:
    subprocess.run(f"cd config/includes.chroot && chmod 755 usr/bin/teraoctet-* && tar cf /tmp/seul.tar --owner=0 --group=0 {POSES}", shell=True, check=True)
vm = VM("seul", ram="8G", options=["-drive", "file=/tmp/seul.tar,format=raw,if=virtio,readonly=on"] if GREFFE else [])
vm.pret(); time.sleep(60)
RAM = "sync; echo 3 > /proc/sys/vm/drop_caches; sleep 2; free -m | awk '/^Mem/{print \"UTILISEE\", $3, \"Mo\"}'; for p in $(pgrep -u user -x gnome-shell) $(pgrep -u user -x teraoctet-burea); do awk -v n=$(cat /proc/$p/comm) '/^Pss:/{p=$2} END{printf \"RAM %s %.0f Mo\\n\", n, p/1024}' /proc/$p/smaps_rollup; done"
ram = lambda titre: note(titre, "\n".join(re.findall(r"(?:RAM \S+ \d+ Mo|UTILISEE \d+ Mo)", vm.sh(RAM, 60))))
ram("GNOME")
if GREFFE:
    vm.sh("tar xf /dev/vda -C / --no-same-permissions; apt-get update -qq; apt-get install -y -qq --no-install-recommends libseat1 2>&1 | tail -2", 240)
exige("pose", vm.sh("ldd /usr/bin/teraoctet-bureau | grep 'not found' || echo COMP''LET; ls -l /usr/bin/teraoctet-*; ls /usr/share/wayland-sessions"), "COMPLET")
# Parametres > A propos > Nouveau bureau : « Essayer », le dernier bouton de la page.
vm.lancer("teraoctet-parametres infos"); time.sleep(6); vm.touches("meta_l", "up"); time.sleep(3); vm.capture("a0-propos")
image = Image.open(SORTIE / "a0-propos.png").convert("RGB")
bleus = [(x, y) for y in range(300, 1000, 2) for x in range(960, 1900, 2) if image.getpixel((x, y))[2] - image.getpixel((x, y))[0] > 150]
vm.clic(*bleus[-1]); time.sleep(2); vm.capture("a1-demande"); vm.touches("ret"); time.sleep(15); vm.capture("a2-connexion")
if "OUI" not in vm.sh("pgrep -u user -x teraoctet-burea >/dev/null && echo O''UI"):
    vm.touches("ret")  # l'ecran de connexion : un seul compte
time.sleep(25); vm.capture("b0-seul")
exige("bureau seul", vm.sh("pgrep -a teraoctet; loginctl; pgrep -u user -x gnome-shell || echo SANS''-GNOME; journalctl -b --no-pager -o cat -t teraoctet-bureau | tail -40"), "SANS-GNOME")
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
vm.clic(1840, 16); time.sleep(15); vm.capture("b6-sorti")
exige("sortie", vm.sh("pgrep -u user -x teraoctet-burea || echo PAR''TI; cat /var/lib/AccountsService/users/user"), "PARTI")
vm.touches("ret"); time.sleep(25); vm.capture("b7-gnome")
exige("GNOME revenu", vm.sh("pgrep -u user -x gnome-shell >/dev/null && echo REVE''NU"), "REVENU")
vm.fin()
if rates:
    sys.exit("RATE : " + ", ".join(rates))
