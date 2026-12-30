#!/usr/bin/env python3
"""La Boutique pour de vrai : une horloge fausse, une panne de reseau, puis Spotify installe et ouvert a la souris."""
import base64, subprocess, sys, time

from vm import SORTIE, VM, charger, greffe

subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", "/tmp/b.qcow2", "30G"], check=True)
GREFFE = "greffe" in sys.argv
vm = VM("boutique", disque="/tmp/b.qcow2", options=greffe() if GREFFE else ())
vm.pret(); time.sleep(15)
journal, rate = [], []
DY = -50 if vm.neuf else 0  # notre bureau pose les fenetres un peu plus haut


def note(titre, texte):
    journal.append(f"===== {titre}\n{texte}"); print(journal[-1], flush=True)


def exige(titre, texte, mot):
    note(titre, texte)
    if mot not in texte:
        rate.append(titre)


if GREFFE:
    note("greffe", vm.sh(charger(), 420)); time.sleep(10); vm.pret(); time.sleep(20)
exige("service de temps", vm.sh("systemctl is-active systemd-timesyncd; timedatectl; cat /etc/adjtime"), "active\r\n")

# 1. Une horloge en retard, sans serveur de temps : la Boutique dit pourquoi, puis le PC se corrige des qu'il se reconnecte.
vm.sh("systemctl mask --runtime --now teraoctet-heure.service; systemctl stop systemd-timesyncd; date -s '2026-01-05 10:00'")
vm.lancer("teraoctet-boutique appstream://com.spotify.Client"); time.sleep(6); vm.clic(752, 443 + DY); time.sleep(9); vm.capture("a-horloge-fausse")
vm.touches("alt", "f4")
vm.sh("systemctl unmask --runtime teraoctet-heure.service; nmcli networking off; sleep 2; nmcli networking on; sleep 45", 90)
exige("horloge corrigee", vm.sh("date; journalctl -b --no-pager -o cat -u teraoctet-heure | tail -5; date +%Y-%m | grep -qv 2026-01 && echo BONNE''-HEURE"), "BONNE-HEURE")

# 2. Tout le catalogue, et chaque appli mise en avant existe dans le depot.
vm.lancer("teraoctet-boutique"); time.sleep(3); vm.capture("b-attente")
for i in range(30):
    time.sleep(5)
    if "LA" in vm.sh("test -s /home/user/.cache/teraoctet/boutique.json && echo L''A", 10):
        break
time.sleep(6); vm.capture("b-decouvrir")
CODE = r'''
import json, re, subprocess
c = json.load(open("/home/user/.cache/teraoctet/boutique.json"))["applis"]
source = open("/usr/share/teraoctet/applis/boutique.py").read()
choix = re.findall(r'^    "([\w.-]+)": \(', source.split("CHOIX = {")[1].split("\n}")[0], re.M)
l = json.load(open("/home/user/.cache/teraoctet/flathub.json"))
depot = set(subprocess.run(["flatpak", "remote-ls", "--system", "--app", "--columns=application", "flathub"], capture_output=True, text=True).stdout.split())
print("CATALOGUE", len(c), "DEPOT", len(depot), "INDISPENSABLES", len(choix))
print("ABSENTES", [i for i in choix if i not in depot or i not in c], "hors depot :", [i for i in c if i not in depot][:9])
print("LISTES", {k: len(v) for k, v in l.items() if isinstance(v, list)}, l.get("jour"))
'''
vm.sh("echo " + base64.b64encode(CODE.encode()).decode() + " | base64 -d > /tmp/c.py")
exige("catalogue", vm.sh("python3 /tmp/c.py", 90), "ABSENTES []")
vm.souris(960, 700)
for i in range(3):
    for _ in range(6):
        vm.qmp("input-send-event", events=[{"type": "btn", "data": {"down": b, "button": "wheel-down"}} for b in (True, False)]); time.sleep(.1)
    time.sleep(2); vm.capture(f"b-decouvrir-{i}")
vm.lancer("teraoctet-boutique rayons"); time.sleep(4); vm.capture("c-categories")
vm.clic(660, 370 + DY); time.sleep(4); vm.capture("c-jeux")
for _ in range(60):
    vm.qmp("input-send-event", events=[{"type": "btn", "data": {"down": b, "button": "wheel-down"}} for b in (True, False)]); time.sleep(.05)
time.sleep(3); vm.capture("c-jeux-plus-bas")
for c in "jeu":
    vm.touches(c); time.sleep(.2)
time.sleep(3); vm.capture("c-recherche")
vm.lancer("teraoctet-boutique 'flatpak+https://dl.flathub.org/repo/appstream/org.videolan.VLC.flatpakref'"); time.sleep(4); vm.capture("c-lien-du-site")

# 3. Flathub injoignable : un message clair.
vm.sh("cp /etc/hosts /tmp/h; echo 127.0.0.1 dl.flathub.org >> /etc/hosts"); vm.clic(752, 443 + DY); time.sleep(8); vm.capture("d-flathub-coupe"); vm.sh("cat /tmp/h > /etc/hosts")

# 4. Spotify, au clic, jusqu'a sa fenetre. La Boutique fermee en route finit l'installation, puis s'arrete.
vm.lancer("teraoctet-boutique appstream://com.spotify.Client"); time.sleep(5); vm.clic(752, 443 + DY); time.sleep(8); vm.capture("e-en-cours")
vm.user("gapplication action org.teraoctet.Boutique ferme"); time.sleep(3); vm.capture("e-fermee-en-cours")
for i in range(60):
    time.sleep(8)
    if "POSEE" in vm.sh("flatpak info com.spotify.Client >/dev/null 2>&1 && echo POS''EE", 15):
        break
time.sleep(8); exige("arret apres l'installation", vm.sh("pgrep -af applis/boutique.py || echo PAR''TIE"), "PARTIE")
vm.lancer("teraoctet-boutique appstream://com.spotify.Client"); time.sleep(6); vm.capture("e-installee")
exige("spotify", vm.sh("flatpak info com.spotify.Client | head -12"), "app/com.spotify.Client")
exige("cadre du bureau", vm.sh("cat /var/lib/flatpak/overrides/com.spotify.Client; ls /var/lib/flatpak/extension/*/*/*"), "sockets=x11;!wayland;")
vm.clic(752, 443 + DY); time.sleep(25); vm.capture("e-spotify-ouvert")
exige("spotify tourne", vm.user("flatpak ps --columns=application"), "com.spotify.Client\r\n")

# 5. Steam propose le complement des manettes. Puis on ferme tout : au bout de quelques minutes, plus rien ne doit tourner.
vm.user("flatpak kill com.spotify.Client"); time.sleep(3)
vm.lancer("teraoctet-boutique appstream://com.valvesoftware.Steam"); time.sleep(5); vm.clic(752, 443 + DY); time.sleep(3); vm.capture("f-manettes")
vm.touches("esc"); time.sleep(5); vm.capture("f-manettes-echap")  # fermer la question n'installe rien
exige("question fermee", vm.sh("ls -d /var/lib/flatpak/app/com.valvesoftware.Steam /var/lib/flatpak/repo/refs/remotes/flathub/app/com.valvesoftware.Steam 2>&1 | grep -c 'No such' | sed 's/^/ABSENTES /'"), "ABSENTES 2")
vm.clic(752, 443 + DY); time.sleep(3); vm.touches("ret"); time.sleep(4); vm.capture("f-manettes-suite")
for c in "live":  # mot de passe de la cle USB, s'il est demande
    vm.touches(c); time.sleep(.2)
vm.touches("ret"); time.sleep(45); vm.capture("f-steam")
exige("manettes", vm.sh("ls /usr/share/doc/steam-devices /usr/lib/udev/rules.d | grep -i steam; ls -l /dev/uinput"), "steam-input")
vm.user("gapplication action org.teraoctet.Boutique ferme"); fermee = time.time(); time.sleep(5); vm.capture("g-fermee")
# flatpak-session-helper vient de Spotify, pas de la Boutique : Flatpak le garde jusqu'a la fin de la session. On note son poids.
note("auxiliaire de Flatpak", vm.sh("for p in $(pgrep -f 'flatpak-session-helper|flatpak-helper/pkcs11'); do grep -h ^Pss: /proc/$p/smaps_rollup; done"))
RESTE = "pgrep -af 'flatpak|bwrap|boutique|revokefs|apt-get' | grep -v -e pgrep -e session-helper -e flatpak-helper/pkcs11"
while time.time() - fermee < 900:
    reste = vm.sh(f"{RESTE} || echo RIEN''-NE-TOURNE")
    print(round(time.time() - fermee), "s :", reste, flush=True)
    if "RIEN-NE-TOURNE" in reste:
        break
    time.sleep(30)
exige(f"Boutique fermee, {round(time.time() - fermee)} s apres", reste, "RIEN-NE-TOURNE")
note("journal", vm.sh("journalctl -b --no-pager -o cat | grep -E '^boutique|Traceback|JS ERROR|Gtk-CRITICAL|Gtk-WARNING' -A6 | tail -60"))
(SORTIE / "journal.txt").write_text("\n".join(journal).replace("\r", "")); vm.fin()
print("RATE :", rate or "rien")
sys.exit(bool(rate))
