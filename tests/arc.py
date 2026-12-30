#!/usr/bin/env python3
"""Les applis .arc : le format et l'outil (tests/arc/outil.sh), puis l'enclos mis a l'epreuve par une appli curieuse (tests/arc/sonde.py),
sans aucune permission puis avec toutes, un vrai programme compile, l'installation a la souris, la mise en pause, et le courant coupe pendant une mise a jour."""
import pathlib, re, shlex, subprocess, sys, time

from PIL import Image

from vm import SORTIE, VM, charger, greffe

E = pathlib.Path("/tmp/essais"); E.mkdir(exist_ok=True)
subprocess.run(["docker", "run", "--rm", "-v", f"{pathlib.Path('tests/arc/fenetre').resolve()}:/src:ro", "-v", f"{E}:/sortie", "rust:1-trixie", "sh", "-c",
                "apt-get update -qq && apt-get install -y -qq --no-install-recommends pkg-config libfontconfig-dev libxkbcommon-dev libwayland-dev > /dev/null; cp -r /src /tmp/src && cd /tmp/src && cargo build -q --release && cp target/release/fenetre /sortie/"], check=True)
subprocess.run(["cp", "tests/arc/outil.sh", "tests/arc/sonde.py", "tests/arc/choisir.py", "tests/arc/compte.py", str(E)], check=True)
subprocess.run(["tar", "cf", "/tmp/essais.tar", "--owner=0", "--group=0", "-C", str(E), "."], check=True)
subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", "/tmp/d.qcow2", "10G"], check=True)
OPTIONS = [*greffe(), "-drive", "file=/tmp/essais.tar,format=raw,if=virtio,readonly=on", "-audiodev", "none,id=son", "-device", "intel-hda", "-device", "hda-duplex,audiodev=son"]
vm = VM("arc", disque="/tmp/d.qcow2", options=OPTIONS)
vm.pret(); time.sleep(20)
journal, rate = [], []


def note(titre, texte):
    journal.append(f"===== {titre}\n{texte}"); print(journal[-1], flush=True)
    (SORTIE / "journal.txt").write_text("\n".join(journal).replace("\r", ""))


def exige(titre, texte, *mots, sans=()):
    note(titre, texte)
    if manque := [m for m in mots if m not in texte] + [f"trop : {m}" for m in sans if m in texte]:
        rate.append(f"{titre} {manque}"); print("RATE", titre, manque, flush=True)


def toi(cmd, delai=60):
    """Une commande de l'utilisateur, dans sa session."""
    return vm.sh(f"runuser -u user -- env -C /home/user HOME=/home/user LANG=fr_FR.UTF-8 XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY={'wayland-1' if vm.neuf else 'wayland-0'} DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus "
                 f"XDG_DATA_DIRS=/usr/local/share:/usr/share bash -c {shlex.quote(cmd)} </dev/null", delai)


greffee = "greffe" in sys.argv or "ABSENT" in vm.sh("test -x /usr/bin/arc || echo ABS''ENT")
if greffee:
    note("greffe", vm.sh(charger(), 600)); time.sleep(10); vm.pret(); time.sleep(20)
    note("son", vm.sh("systemctl --global enable teraoctet-son@arc.socket teraoctet-son@arc-micro.socket") + toi("systemctl --user daemon-reload; systemctl --user start teraoctet-son@arc.socket teraoctet-son@arc-micro.socket"))
exige("en place", vm.sh("arc; ls -l /usr/bin/arc") + toi("for i in arc arc-micro; do echo $i $(systemctl --user is-active teraoctet-son@$i.socket teraoctet-son@$i.service); done"), "arc installe FICHIER.arc", "arc active inactive", "arc-micro active inactive")
note("outils", vm.sh("export DEBIAN_FRONTEND=noninteractive; apt-get update -qq; apt-get install -y -qq --no-install-recommends minisign zstd pulseaudio-utils 2>&1 | tail -1; mkdir -p /opt/essais; tar xf /dev/vdc -C /opt/essais; ls -l /opt/essais", 300))

# 1. Le format et l'outil.
exige("format et outil", vm.sh("bash /opt/essais/outil.sh", 900), " bons, 0 rates")

# 2. Des applis d'essai, faites et signees par l'utilisateur avec une cle jetable.
FABRIQUE = r"""#!/bin/bash
# dossier programme identifiant version permissions nom
rm -rf $1; mkdir -p $1/contenu; cp $2 $1/contenu/$(basename ${2%.py}); chmod +x $1/contenu/*; cp $(ls /tmp/icone.png) $1/icone.png
printf 'nom = "%s"\nidentifiant = "%s"\nversion = "%s"\nteraoctet-minimum = "4.3"\nprogramme = "%s"\nresume = "Pour les tests"\npermissions = [%s]\n' "$6" $3 $4 $(basename ${2%.py}) "$5" > $1/fiche.toml
arc cree $1 $1.arc && printf 'quatre mots au hasard\n' | arc signe $1.arc ~/cle/cle-secrete.txt
"""
vm.sh(f"cat > /opt/essais/fabrique <<'X'\n{FABRIQUE}X\nchmod +x /opt/essais/fabrique; chmod -R a+rX /opt/essais")
vm.sh("python3 -c \"import cairo; s = cairo.ImageSurface(0, 256, 256); c = cairo.Context(s); c.set_source_rgb(.48, .36, 1); [c.arc(x, y, 60, 0, 7) or c.fill() for x in (60, 196) for y in (60, 196)]; c.rectangle(60, 0, 136, 256); c.rectangle(0, 60, 256, 136); c.fill(); s.write_to_png('/tmp/icone.png')\"; chmod a+r /tmp/icone.png")
TOUTES = '"internet", "camera", "micro", "images", "documents:lecture"'
exige("applis d'essai", toi("umask 022; echo un-secret > .secret; mkdir -p Images Documents Musique; echo une-photo > Images/photo.txt; echo une-photo-choisie > Images/choisie.txt; echo cher-toi > Documents/lettre.txt; "
      f"printf 'quatre mots au hasard\\nquatre mots au hasard\\n' | arc cle cle >/dev/null; F=/opt/essais/fabrique; $F sonde /opt/essais/sonde.py fr.exemple.Sonde 1.0 '{TOUTES}' Sonde; "
      "$F choisir /opt/essais/choisir.py fr.exemple.Choisir 1.0 '' Choisir; $F fenetre /opt/essais/fenetre fr.exemple.Fenetre 1.0 '' 'Essai .arc'; $F fenetre2 /opt/essais/fenetre fr.exemple.Fenetre 2.0 '' 'Essai .arc'; "
      "$F vide /usr/bin/true fr.exemple.Vide 1.0 '' Vide; ls -l *.arc", 200), "Sonde 1.0 est signée", "Fenetre", sans=("introuvable",))
vm.lancer("python3 -c \"import socket, time; s = socket.socket(socket.AF_UNIX); s.bind('\\0essai-dehors'); s.listen(9); time.sleep(9999)\"")
DONNEES = "/home/user/.local/share/teraoctet-arc/donnees"


def sonde(titre, reponses, *mots, sans=()):
    exige(f"{titre}, installation", toi(f"printf '{reponses}' | arc installe sonde.arc; arc liste"), "Sonde 1.0 est installée", "auteur inconnu")
    time.sleep(8)  # GNOME relit la liste des applis 5 secondes apres un changement
    vm.ouvre_avec("gtk-launch fr.exemple.Sonde")
    for _ in range(30):
        time.sleep(4)
        if "ELLE-A-FINI" in vm.sh(f"test -e {DONNEES}/fr.exemple.Sonde/resultat.txt && echo ELLE''-A-FINI", 10):
            break
    vm.capture(f"sonde-{titre.split()[0]}")
    if mots[0] == "internet OUI":  # flatpak efface les fiches des applis fermees : pas la notre, encore ouverte
        exige("flatpak ne la croit pas fermee", toi("flatpak ps; sleep 1; ls $XDG_RUNTIME_DIR/.flatpak/"), "arc-")
    exige(titre, vm.sh(f"cat {DONNEES}/fr.exemple.Sonde/resultat.txt; journalctl -b --no-pager -o cat --since -90s | grep -iE 'arc|bwrap|sonde|landlock' | tail -8"), *mots, sans=[*sans, "InvalidApp"])
    time.sleep(12)


TOUJOURS = ["maison OUI", "dossier-personnel NON", "secret NON", "musique-voir NON", "se-modifier NON", "systeme-ecrire NON", "comptes NON", "bus-systeme NON", "bus-direct NON", "materiel NON", "\nsys NON", "fils-oublies NON", "autres-processus NON",
            "prise-du-pc NON", "prises-abstraites NON", "systemd NON", "bureau NON", "trousseau NON", "reglages-dconf NON", "mes-permissions NON", "lancer-dehors NON", "nom-a-moi OUI", "nom-vole NON", "theme OUI", "capture-ecran NON", "filmer-ecran NON",
            "notification OUI", "son OUI", "trousseau-noyau NON", "io-uring NON", "perf NON", "emboitement NON", "terminal NON", "montage NON", "droits NON", "module-de-son NON", "volume-du-pc NON"]
sonde("rien accorde", "o\\nn\\nn\\nn\\nn\\nn\\n", "internet NON", "images-voir NON", "images-changer NON", "documents-voir NON", "documents-changer NON", "camera NON", "micro NON", "micro-en-mentant NON", "ecouter-le-pc NON", *TOUJOURS)
exige("le secret n'a pas bouge", vm.sh("ls /home/user/Images /home/user/Documents"), sans=("ajout",))
toi("arc desinstalle fr.exemple.Sonde")
sonde("tout accorde", "o\\no\\no\\no\\no\\no\\n", "internet OUI", "images-voir OUI une-photo", "images-changer OUI", "documents-voir OUI cher-toi", "documents-changer NON", "camera OUI", "micro OUI", *TOUJOURS)

# 3. Sans permission, elle peut ouvrir le fichier que tu choisis, et lui seul.
exige("choisir, installation", toi("printf 'o\\n' | arc installe choisir.arc"), "est installée")
vm.ouvre_avec("gtk-launch fr.exemple.Choisir"); time.sleep(9); vm.capture("choisir-1-fenetre")
vm.ecrit("choisie"); time.sleep(4); vm.capture("choisir-2-cherche"); vm.touches("ret"); time.sleep(2); vm.capture("choisir-3-choisi"); vm.touches("ret"); time.sleep(4); vm.capture("choisir-4-rendu")
exige("le fichier choisi", vm.sh(f"cat {DONNEES}/fr.exemple.Choisir/choix.txt"), "contient une-photo-choisie", "autour : ['choisie.txt']", "Images False")
vm.sh("pkill -f choisir"); time.sleep(3)

# 4. Un vrai programme compile, son poids, et ce qui est interdit tant qu'il est ouvert.
exige("fenetre, installation", toi("printf 'o\\n' | arc installe fenetre.arc"), "est installée")
vm.ouvre_avec("gtk-launch fr.exemple.Fenetre"); time.sleep(6); vm.capture("fenetre")
exige("ouverte : ni mise a jour ni desinstallation", toi("arc met-a-jour fenetre2.arc; arc desinstalle fr.exemple.Fenetre; arc liste"), "Ferme-la d'abord", "Fenetre\t1.0")
note("poids de l'enclos", vm.sh("for p in $(pgrep -x 'bwrap|xdg-dbus-proxy|fenetre'); do echo $(cat /proc/$p/comm) $(awk '/^Pss:/{print $2}' /proc/$p/smaps_rollup) Ko; done; systemd-cgls --user-unit --no-pager 2>/dev/null | grep -B1 -A8 -i fenetre | cut -c1-150"))
vm.touches("alt", "f4"); time.sleep(4)
exige("fermee : il ne reste rien", vm.sh("pgrep -a 'bwrap|xdg-dbus-proxy|fenetre' || echo RI''EN"), "RIEN")
FOND = "gdbus call --session --dest org.freedesktop.background.Monitor --object-path /org/freedesktop/background/monitor --method org.freedesktop.DBus.Properties.Get org.freedesktop.background.Monitor BackgroundApps"
exige("fermee : le bureau ne la croit plus ouverte", toi(f"sleep 16; ls $XDG_RUNTIME_DIR/.flatpak; {FOND}"), "(<", sans=("exemple",))
exige("mise a jour une fois fermee", toi("arc met-a-jour fenetre2.arc; arc liste"), "1.0 → 2.0", "Fenetre\t2.0")

# 4 bis. A la souris : un double-clic, la fenetre d'installation, et une place a part dans la Boutique.
CHOIX, BLEU, ROUGE = (230, 238, 254), (27, 102, 245), (246, 217, 217)
exige("applis qui comptent", toi("for i in Compte Joue Telecharge Calcule Lecteur Attend Copie; do /opt/essais/fabrique $i /opt/essais/compte.py fr.exemple.$i 1.0 '\"internet\", \"images:lecture\", \"micro\"' $i; done; "
      "python3 -c \"t = bytearray(open('Compte.arc', 'rb').read()); t[-40] ^= 1; open('Modifiee.arc', 'wb').write(t)\"; arc cree Compte Sans-signature.arc", 120), "Copie 1.0 est signée")
exige("type des .arc", toi("gio info -a standard::content-type Compte.arc; gio mime application/x-teraoctet-arc"), "standard::content-type: application/x-teraoctet-arc", "org.teraoctet.Boutique.desktop")
# Une appli externe est deja la : elle doit rester dans sa propre section.
vm.sh("mkdir -p /home/user/.local/share/teraoctet/externe/applis; echo '{\"genre\": \"appimage\", \"id\": \"essai\", \"nom\": \"Essai externe\", \"version\": \"1\", \"auteur\": \"\", \"detail\": \"Une appli externe\", \"origine\": \"\", \"lanceurs\": {}, \"image\": \"\", \"bus\": []}' > /home/user/.local/share/teraoctet/externe/applis/essai.json; chown -R user:user /home/user/.local/share/teraoctet")
for i in ("Modifiee", "Sans-signature"):
    vm.ouvre_avec(f"gio open /home/user/{i}.arc"); time.sleep(9); vm.capture(f"boutique-1-{i}")
vm.ouvre_avec("gio open /home/user/Compte.arc"); time.sleep(6); vm.capture("boutique-2-fenetre")
vm.clique(CHOIX, (), 20); time.sleep(2); vm.capture("boutique-3-confiance"); vm.clique(BLEU); time.sleep(5); vm.capture("boutique-4-installee")
exige("installee a la souris, sans rien accorder", toi("arc liste | cat -A"), "fr.exemple.Compte^I1.0^ICompte^I$")
vm.lancer("teraoctet-boutique installees"); time.sleep(5); vm.capture("boutique-5-installees")
vm.sh("rm -r /home/user/.local/share/teraoctet/externe/applis/essai.json")
vm.touches("alt", "f4"); time.sleep(2)

# 4 ter. En arriere-plan : en pause si elle ne fait rien, jamais si elle travaille, et de retour aussitot.
GROUPES = "/sys/fs/cgroup/user.slice/user-1000.slice/user@1000.service/app.slice/app-arc-fr.exemple."
ETAT = f"for g in {GROUPES}*; do echo $(basename $g | cut -d. -f3 | cut -d- -f1)=$(cat $g/cgroup.freeze); done | tr '\\n' ' '; echo; C=/home/user/.local/share/teraoctet-arc/donnees/fr.exemple.Compte/compte.txt; a=$(cat $C); sleep 3; b=$(cat $C); [ $a = $b ] && echo COMPTE-ARR''ETE || echo COMPTE-AV''ANCE; grep ^usage_usec {GROUPES}Compte*/cpu.stat"
toi("for i in Joue Telecharge Calcule Lecteur Attend Copie; do printf 'o\\no\\nn\\nn\\n' | arc installe $i.arc; done")
time.sleep(8)
vm.lancer("python3 -c \"import socket, time; s = socket.create_server(('127.0.0.1', 8099)); c = s.accept()[0]; [(c.sendall(bytes(5000)), time.sleep(.5)) for _ in range(9999)]\"")
vm.ouvre_avec("gtk-launch fr.exemple.Compte"); time.sleep(8); vm.capture("pause-1-ouverte")
haut = Image.open(SORTIE / "pause-1-ouverte.png").convert("RGB").crop((750, 380, 880, 460))
exige("ses boutons sont rouge, jaune, vert", f"rouge {any(r > 220 and g < 120 and b < 120 for _, (r, g, b) in haut.getcolors(99999))}", "rouge True")
exige("visible : elle tourne", vm.sh(ETAT), "Compte=0", "COMPTE-AVANCE")
vm.touches("meta_l", "h"); time.sleep(3)
exige("reduite depuis 3 secondes : elle tourne encore", vm.sh(ETAT), "Compte=0", "COMPTE-AVANCE")
time.sleep(22)
exige("reduite, sans rien a faire : en pause", vm.sh(ETAT), "Compte=1", "COMPTE-ARRETE")
vm.touches("alt", "tab"); time.sleep(.7)
exige("de retour : elle repart", vm.sh(ETAT), "Compte=0", "COMPTE-AVANCE"); vm.capture("pause-2-revenue")
vm.ouvre_avec("gtk-launch org.gnome.TextEditor"); time.sleep(8); vm.touches("meta_l", "up"); time.sleep(25); vm.capture("pause-3-couverte")
exige("cachee derriere une fenetre agrandie : en pause", vm.sh(ETAT), "Compte=1", "COMPTE-ARRETE")
vm.ouvre_avec("gtk-launch fr.exemple.Compte"); time.sleep(2)
exige("ouverte une deuxieme fois pendant sa pause : elle repond", vm.sh(ETAT), "Compte=0", "COMPTE-AVANCE"); vm.capture("pause-4-rouverte")
for i in ("Joue", "Telecharge", "Calcule", "Lecteur", "Attend", "Copie"):
    vm.ouvre_avec(f"gtk-launch fr.exemple.{i}"); time.sleep(6)
    if i == "Copie":
        vm.touches("spc"); time.sleep(1); vm.capture("pause-5-copie")
    vm.touches("meta_l", "h"); time.sleep(1)
time.sleep(45)
exige("celles qui ont une raison continuent", vm.sh(ETAT) + vm.sh("journalctl -b --no-pager -o cat | grep -aE '^fr.exemple[.][A-Z][a-z]+ ' | sort | uniq -c"), "Joue=0", "Telecharge=0", "Calcule=0", "Lecteur=0", "Attend=0", "Copie=0",
      "Joue joue du son", "Telecharge télécharge", "Calcule travaille", "Lecteur attend la touche lecture", "Attend a demandé à continuer")
vm.sh("pkill -9 -f /app/compte"); time.sleep(4)
note("le bureau n'a rien dit", vm.sh("journalctl -b --no-pager -o cat | grep -iE 'pause[.]js|JS ERROR' | tail -10; pgrep -a arc"))

# La meme chose sur le nouveau bureau, dans une fenetre de GNOME.
vm.lancer("--unit=bureau teraoctet-bureau --plein-ecran 'arc ouvre fr.exemple.Compte'"); time.sleep(20); vm.capture("pause-6-nouveau-bureau")
exige("nouveau bureau, visible : elle tourne", vm.sh(ETAT), "Compte=0", "COMPTE-AVANCE")
vm.clic(1049, 1024); time.sleep(10); vm.clic(600, 255); time.sleep(20); vm.capture("pause-7-nouveau-couverte")
exige("nouveau bureau, cachee : en pause", vm.sh(ETAT), "Compte=1", "COMPTE-ARRETE")
vm.clic(47, 61); time.sleep(1.5); vm.capture("pause-8-nouveau-revenue")
exige("nouveau bureau, de retour : elle repart", vm.sh(ETAT), "Compte=0", "COMPTE-AVANCE")
toi("systemctl --user stop bureau"); time.sleep(4)
exige("nouveau bureau ferme : il ne reste rien", vm.sh("pgrep -a 'bwrap|xdg-dbus-proxy|^arc$' || echo RI''EN"), "RIEN")
# Desinstaller depuis la Boutique.
vm.lancer("teraoctet-boutique enleve:arc:fr.exemple.Compte"); time.sleep(6); vm.capture("boutique-6-desinstaller"); vm.clique(ROUGE); time.sleep(5); vm.capture("boutique-7-desinstallee")
exige("desinstallee depuis la Boutique", toi("arc liste; ls .local/share/applications .local/share/teraoctet-arc/applis"), "fr.exemple.Copie", sans=("Compte",))
vm.touches("alt", "f4"); time.sleep(2)

exige("vide, installation", toi("printf 'o\\n' | arc installe vide.arc"), "est installée")
note("temps ajoute par l'enclos", toi("t() { d=$(date +%s%N); for i in $(seq 20); do \"$@\"; done; echo \"$* : $(( ($(date +%s%N) - d) / 20000000 )) ms\"; }; t /usr/bin/true; t bwrap --ro-bind / / true; t arc ouvre fr.exemple.Vide; t arc ouvre fr.exemple.Vide; grep -m1 'model name' /proc/cpuinfo", 120))

# 5. Desinstaller sans laisser de trace.
exige("desinstallations", toi("for i in Sonde Choisir Fenetre Vide Joue Telecharge Calcule Lecteur Attend Copie; do arc desinstalle fr.exemple.$i; done; arc liste; gio trash --list; sleep 25"), "Sonde est désinstallée", "Vide est désinstallée", "fr.exemple.Sonde", sans=("ouverte",))
# (gvfs-metadata : le journal de la corbeille elle-meme)
# Sauf le compteur d'usage de GNOME (application_state) : il est a lui, et il le reecrit sans arret.
exige("traces", toi("rm -rf .local/share/Trash; echo; echo TROUVE; find . -name '*exemple*' -not -path './sonde/*'; grep -raoE '.{0,60}exemple.{0,40}' .config .local .cache --exclude-dir=gvfs-metadata --exclude=boutique.json --exclude=application_state | tr -cd '[:print:]\\n' | head -20; dconf dump / | grep -i exemple; "
                    "gdbus call --session --dest org.freedesktop.impl.portal.PermissionStore --object-path /org/freedesktop/impl/portal/PermissionStore --method org.freedesktop.impl.portal.PermissionStore.Lookup devices camera; ls .local/share/teraoctet-arc/*; echo FINI").partition("\nTROUVE")[2], "FINI", sans=("emple",))

# 6. Le courant coupe pendant une mise a jour, sur un vrai disque.
PREPARE = "mount /dev/vda /opt/disque && chown user:user /opt/disque"
ARC = "XDG_DATA_HOME=/opt/disque arc"
exige("grosse appli", vm.sh(f"mkfs.ext4 -q /dev/vda; mkdir -p /opt/disque; {PREPARE}; mount | grep /opt/disque") + toi(
    "mkdir g; for v in 1.0 2.0; do /opt/essais/fabrique g$v /usr/bin/true fr.exemple.Grosse $v '' Grosse >/dev/null; for i in $(seq 300); do head -c 500000 /dev/urandom > g$v/contenu/$i; done; "
    "(cd g$v/contenu && sha256sum * > /tmp/e && mv /tmp/e empreintes); arc cree g$v g$v.arc >/dev/null; printf 'quatre mots au hasard\\n' | arc signe g$v.arc cle/cle-secrete.txt; done; cp g?.0.arc /opt/disque; "
    f"printf 'o\\n' | {ARC} installe /opt/disque/g1.0.arc; d=$(date +%s%N); {ARC} met-a-jour /opt/disque/g2.0.arc; echo DUREE $(( ($(date +%s%N) - d) / 1000000 )); {ARC} desinstalle fr.exemple.Grosse; printf 'o\\n' | {ARC} installe /opt/disque/g1.0.arc; sync", 400), "2.0 est installée", "1.0 est installée")
duree = int((re.search(r"DUREE (\d+)", journal[-1]) or [0, 1500])[1]) / 1000
for i, part in enumerate((.35, .8, .97)):
    vm.lancer(f"env {ARC} met-a-jour /opt/disque/g2.0.arc")
    time.sleep(duree * part)
    vm.fin()  # la machine s'arrete net, sans rien enregistrer
    vm = VM(f"arc{i}", disque="/tmp/d.qcow2", options=OPTIONS); vm.pret()
    vm.sh(f"mkdir -p /opt/disque /opt/essais; {PREPARE}; {'tar xf /dev/vdb -C / ./usr/bin/arc' if greffee else 'true'}")
    exige(f"courant coupe a {part:.0%}", toi(f"cd /opt/disque/teraoctet-arc/applis; ls -A; grep version fr.exemple.Grosse/fiche.toml; (cd fr.exemple.Grosse/contenu && sha256sum -c --quiet empreintes && echo ENT''IERE); "
                                             f"{ARC} met-a-jour /opt/disque/g2.0.arc; ls -A; {ARC} desinstalle fr.exemple.Grosse; printf 'o\\n' | {ARC} installe /opt/disque/g1.0.arc; sync", 120), "ENTIERE", "2.0 est installée", "1.0 est installée")
vm.fin()
print("RATE :", rate or "rien", flush=True)
sys.exit(bool(rate))
