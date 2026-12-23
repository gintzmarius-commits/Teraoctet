#!/usr/bin/env python3
"""Banc d'essai : greffe les fichiers du projet sur une ISO deja construite, puis photographie. ~10 min au lieu de 30."""
import pathlib, subprocess, sys, time

from vm import L, SORTIE, VM

TAR, DISQUE = "/tmp/greffe.tar", "/tmp/disque.qcow2"
subprocess.run(["tar", "cf", TAR, "--owner=0", "--group=0", "-C", "config/includes.chroot", "."], check=True)
subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", DISQUE, "30G"], check=True)
GREFFE = ["-drive", f"file={TAR},format=raw,if=virtio,readonly=on"]
PAQUETS = " ".join(l for l in pathlib.Path("config/package-lists/teraoctet.list.chroot").read_text().split("\n") if l and l[0] != "#")
CHARGER = ("rm -rf /usr/share/gnome-shell/extensions/teraoctet@teraoctet; tar xf /dev/vdb -C / --no-same-permissions; export DEBIAN_FRONTEND=noninteractive; "
           f"apt-get update -qq; apt-get purge -y -qq gnome-software 2>&1 | tail -1; apt-get install -y -qq --no-install-recommends {PAQUETS} 2>&1 | tail -3; "
           "sh /usr/share/teraoctet/preparer.sh > /tmp/p 2>&1 && echo PREPARE-OK; tail -12 /tmp/p; systemctl daemon-reload; systemctl restart teraoctet-graphismes; "
           "cp -rT /etc/skel /home/user; chown -R user:user /home/user; systemctl restart gdm")
journal = []


def note(titre, texte):
    journal.append(f"===== {titre}\n{texte}")
    print(journal[-1], flush=True)


PETIT = "installeur" in sys.argv
if PETIT:
    # L'ISO telle quelle, demarree plusieurs fois a froid ; l'extension raconte ses vols.
    V = "/usr/share/gnome-shell/extensions/teraoctet@teraoctet/vols.js"
    ESPION = ("sed -i -e 's/^    finit() {$/    finit() { console.log(\"TERA finit \" + JSON.stringify([this.B, this.W, this.H, this.an.s.w.v, this.clone.width, this.acteur.width, this.acteur.height, this.acteur.x, this.acteur.y]));/' "
              "-e 's/^    arrive() {$/    arrive() { console.log(\"TERA arrive\");/' -e 's/^    mesure() {$/    mesure() { console.log(\"TERA mesure \" + JSON.stringify(cadreDe(this.fen)));/' "
              "-e 's/^    regle() {$/    regle() { { const b = this.fen.get_buffer_rect(), a = this.surface; console.log(\"TERA coins \" + [b.x, b.y, b.width, b.height, a.x, a.y, a.width, a.height, a.scale_x]); }/' " + V)
    for essai in range(5):
        p = f"/tmp/petit{essai}.qcow2"
        subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", p, "30G"], check=True)
        vm = VM(f"petit{essai}", disque=p, taille=(1366, 768))
        vm.pret()
        if essai:
            note("espion", vm.sh("systemctl stop gdm; " + ESPION + "; grep -c TERA " + V + "; systemctl start gdm")); time.sleep(8); vm.pret()
        time.sleep(25); vm.clic(1366 // 2 + 187, 768 - 56); debut = time.time()
        while time.time() - debut < 34:
            vm.capture(f"p{essai}-{(time.time() - debut) * 10:03.0f}"); time.sleep(1.5)
        vm.souris(500, 300); time.sleep(2); vm.capture(f"p{essai}-souris")
        note(f"essai {essai}", vm.sh("journalctl -b --no-pager -o short-precise | grep -E 'TERA|JS ERROR' | tail -60")); vm.fin()
    (SORTIE / "journal.txt").write_text("\n".join(journal)); sys.exit()
vm = VM("atelier", disque=DISQUE, options=GREFFE, taille=(1366, 768) if PETIT else (1920, 1080))
vm.pret(); time.sleep(10)
note("greffe", vm.sh(CHARGER, 420))
time.sleep(10); vm.pret(); time.sleep(20)


def erreurs(titre):
    note(titre, vm.sh("journalctl -b --no-pager -o cat --since '-4min' | grep -iE 'JS ERROR|Traceback|Error:|gtk.css|interface.css|Theme pars|segfault|coredump|stylesheet|CRITICAL|WARNING \\*\\*' -A5 | tail -70"))


def fermer():
    vm.touches("alt", "f4"); time.sleep(1.5)


def voir(commande, nom, attente=6, garder=False):
    vm.lancer(commande); time.sleep(attente); vm.capture(nom)
    if not garder:
        fermer()


DOCK = {n: 627 + 65 * i for i, n in enumerate(("fichiers", "navigateur", "boutique", "photos", "notes", "calculatrice", "console", "parametres", "installer"))}
DOCK.update(applis=1228, corbeille=1293)


def dock(nom):
    vm.clic(DOCK[nom], 1024); vm.souris(960, 700)


def installeur():
    vm.lancer("calamares-install-debian"); time.sleep(20); vm.capture("f0-bienvenue")
    for nom in ("f1-ville", "f2-clavier", "f3-disque"):
        vm.touches("alt", "s"); time.sleep(6); vm.capture(nom)
    vm.clic(700, 415); time.sleep(3); vm.capture("f4-effacer"); vm.touches("alt", "s"); time.sleep(6); vm.capture("f5-compte")
    # A la souris, de case en case (mot de passe de la VM d'essai).
    for i, (y, t) in enumerate(((386, "teo"), (455, "tresordunord"), (523, "tresordunord"))):
        vm.clic(960, y); time.sleep(0.5); vm.capture(f"f6-{i}-clic")
        for c in t:
            vm.touches(c); time.sleep(0.15)
        time.sleep(1); vm.capture(f"f6-{i}-tape")
    vm.touches("alt", "s"); time.sleep(4); vm.capture("f7-resume")
    note("installeur", vm.sh("grep -iE 'qml|qss|stylesheet|warn|error' /root/.cache/calamares/session.log | tail -50; ls /root/.cache/calamares"))
    (SORTIE / "journal.txt").write_text("\n".join(journal))


if PETIT:
    for essai in "ab":
        vm.clic(1366 // 2 + 187, 768 - 56); debut = time.time()
        for _ in range(26):
            vm.capture(f"p{essai}-{(time.time() - debut) * 10:03.0f}"); time.sleep(0.8)
        if essai == "a":
            time.sleep(10); vm.capture("pa-fin"); vm.sh("pkill calamares"); time.sleep(4)
    erreurs("petit ecran"); (SORTIE / "journal.txt").write_text("\n".join(journal)); vm.fin(); sys.exit()

vm.souris(960, 700); time.sleep(1); vm.capture("a0-bureau")
vm.clic(L - 60, 17); time.sleep(2); vm.capture("a1-reglages-rapides"); vm.touches("esc"); time.sleep(1)
vm.clic(24, 17); time.sleep(2); vm.capture("a2-menu-t"); vm.touches("esc"); time.sleep(1)
vm.clic(1500, 500, "right"); time.sleep(2); vm.capture("a3-menu-bureau"); vm.touches("esc"); time.sleep(1)
dock("applis"); vm.film("a4-tiroir"); time.sleep(2); vm.capture("a5-tiroir")
for c in "no":
    vm.touches(c); time.sleep(0.2)
time.sleep(2); vm.capture("a6-recherche"); vm.touches("esc"); time.sleep(1); vm.touches("esc"); time.sleep(2)
note("dossiers", vm.sh("ls /home/user; cat /home/user/.config/user-dirs.dirs | grep -v '#'; ls /usr/share/applications | tr '\\n' ' '"))
erreurs("bureau")

dock("fichiers"); vm.film("b0-ouvrir", 20); time.sleep(3); vm.capture("b1-fichiers")
dock("fichiers"); vm.film("b2-reduire", 20); time.sleep(1); vm.capture("b3-reduit")
dock("fichiers"); vm.film("b3-rouvrir", 20); time.sleep(1)
dock("parametres"); vm.film("b4-parametres-film", 20); time.sleep(3); vm.capture("b4-parametres")
for p in ("fenetres", "dock", "anim", "ecran", "reseau", "reste", "infos"):
    vm.lancer(f"teraoctet-parametres {p}"); time.sleep(2.5); vm.capture(f"b5-{p}")
vm.touches("meta_l", "up"); time.sleep(3); vm.capture("b6-plein")
vm.souris(960, 1079); time.sleep(2); vm.capture("b7-plein-dock"); vm.souris(960, 400); time.sleep(1.5)
vm.touches("meta_l", "down"); time.sleep(2)
dock("calculatrice"); time.sleep(4); vm.capture("b7-trois-fenetres")
vm.touches("alt", "tab"); time.sleep(2)
dock("fichiers"); time.sleep(2); vm.clic(123, 17); time.sleep(3); vm.capture("b8-toutes-les-fenetres"); vm.touches("esc"); time.sleep(2)
erreurs("fenetres")
for _ in range(3):
    fermer()
vm.capture("b9-apres")
voir("firefox-esr", "c1-navigateur", 14, True); vm.touches("meta_l", "up"); time.sleep(2); vm.capture("c1-navigateur-plein"); fermer()
voir("gnome-text-editor", "c2-notes"); voir("kgx", "c3-console")
voir("gnome-calculator", "c4-calculatrice"); voir("gnome-clocks", "c5-horloge"); voir("gnome-calendar", "c6-calendrier", 8)
voir("gnome-control-center", "c7-centre", 6); fermer()
vm.user("bash -c 'cp /usr/share/backgrounds/teraoctet/{aube,midi,nuit}.jpg ~/Images/; cp /usr/share/teraoctet/images/toile.jpg ~/Images/'"); time.sleep(1)
voir("teraoctet-photos", "c8-photos", 6, True); vm.clic(611, 362); time.sleep(2); vm.capture("c9-photo"); fermer()
erreurs("applis")

vm.lancer("teraoctet-boutique"); time.sleep(6); vm.capture("d1-boutique")
time.sleep(60); vm.capture("d2-boutique-catalogue")
vm.lancer("teraoctet-boutique jeux"); time.sleep(4); vm.capture("d3-jeux")
vm.lancer("teraoctet-boutique maj"); time.sleep(8); vm.capture("d4-maj")
vm.lancer("teraoctet-boutique appstream://org.gimp.GIMP"); time.sleep(8); vm.capture("d5-fiche")
for c in "dessin":
    vm.touches(c); time.sleep(0.2)
time.sleep(4); vm.capture("d6-recherche"); fermer()
erreurs("boutique")
vm.user("gsettings set org.gnome.desktop.interface color-scheme prefer-dark"); time.sleep(2)
voir("teraoctet-parametres", "e1-sombre", 5, True); voir("nautilus", "e2-sombre-fichiers", 6, True)
vm.clic(L - 60, 17); time.sleep(2); vm.capture("e3-sombre-reglages"); vm.touches("esc"); time.sleep(1); fermer(); fermer()
vm.user("gsettings reset org.gnome.desktop.interface color-scheme"); time.sleep(2)

installeur()
vm.sh("pkill calamares"); time.sleep(2)
vm.user("gsettings set org.gnome.desktop.lockdown disable-lock-screen false"); vm.sh("loginctl lock-sessions"); time.sleep(3); vm.souris(900, 500); time.sleep(1); vm.capture("g1-verrouille")
vm.touches("spc"); time.sleep(3); vm.capture("g2-mot-de-passe")
vm.sh("rm -f /etc/gdm3/daemon.conf; systemctl restart gdm"); time.sleep(25); vm.capture("g3-connexion")
vm.touches("ret"); time.sleep(4); vm.capture("g4-connexion-mdp")
erreurs("fin")
vm.fin()
(SORTIE / "journal.txt").write_text("\n".join(journal).replace("\r", ""))
