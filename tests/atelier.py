#!/usr/bin/env python3
"""Banc d'essai : greffe les fichiers du projet sur une ISO deja construite, puis photographie. ~6 min au lieu de 25."""
import subprocess, time

from vm import L, SORTIE, VM

TAR, DISQUE = "/tmp/greffe.tar", "/tmp/disque.qcow2"
subprocess.run(["tar", "cf", TAR, "--owner=0", "--group=0", "-C", "config/includes.chroot", "."], check=True)
subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", DISQUE, "30G"], check=True)
GREFFE = ["-drive", f"file={TAR},format=raw,if=virtio,readonly=on"]
CHARGER = ("tar xf /dev/vdb -C / --no-same-permissions; export DEBIAN_FRONTEND=noninteractive; apt-get update -qq; apt-get install -y -qq librsvg2-bin console-setup 2>&1 | tail -3; "
           "sh /usr/share/teraoctet/preparer.sh; chmod 755 /usr/libexec/teraoctet-graphismes; systemctl restart teraoctet-graphismes; "
           "for f in .face .config/gtk-4.0/gtk.css; do install -D -o user -g user /etc/skel/$f /home/user/$f; done; systemctl restart gdm")
journal = []
# Petit ecran des PC anciens.
vm = VM("petit", options=GREFFE, taille=(1366, 768))
vm.pret(); time.sleep(10)
vm.sh(CHARGER.replace("/dev/vdb", "/dev/vda"), 240)
time.sleep(10); vm.pret(); time.sleep(20); vm.touches("esc"); time.sleep(2)
vm.clic(802, 732); time.sleep(20); vm.capture("p0-bienvenue")
for i, nom in enumerate(("emplacement", "clavier", "partitions"), 1):
    vm.touches("alt", "s"); time.sleep(6); vm.capture(f"p{i}-{nom}")
vm.touches("alt", "f4"); time.sleep(3); vm.capture("p4-quitter")
vm.sh("pkill calamares"); time.sleep(2)
vm.user("gsettings set org.gnome.desktop.lockdown disable-lock-screen false"); vm.sh("loginctl lock-sessions"); time.sleep(5)
vm.touches("spc"); time.sleep(3); vm.capture("p5-verrouillage")
vm.fin()


vm = VM("atelier", disque=DISQUE, options=GREFFE)
vm.pret(); time.sleep(10)
journal.append(vm.sh(CHARGER, 240)); print(journal[0], flush=True)
time.sleep(10); vm.pret(); time.sleep(20)
vm.touches("esc"); time.sleep(2); vm.touches("esc"); time.sleep(3)


def fermer():
    vm.touches("alt", "f4"); time.sleep(1.5)


def voir(commande, nom, attente=7, garder=False):
    vm.lancer(commande); time.sleep(attente); vm.capture(nom)
    if not garder:
        fermer()


vm.clic(L - 60, 14); time.sleep(3); vm.capture("a1-reglages-rapides"); vm.touches("esc"); time.sleep(1)
vm.clic(1199, 1044); time.sleep(4); vm.capture("a2-grille")
for c in "fic":
    vm.touches(c); time.sleep(0.2)
time.sleep(4); vm.capture("a3-recherche"); vm.touches("esc"); time.sleep(1); vm.touches("esc"); time.sleep(1); vm.touches("esc"); time.sleep(2)
voir("nautilus", "b1-fichiers", garder=True)
voir("gnome-control-center", "b2-parametres"); fermer()
voir("gnome-text-editor", "b3-editeur"); voir("kgx", "b4-console")
voir("gnome-software", "c1-explorer", 50, True)
vm.souris(1100, 700); vm.qmp("input-send-event", events=[{"type": "btn", "data": {"down": b, "button": "wheel-down"}} for _ in range(8) for b in (True, False)])
time.sleep(4); vm.capture("c2-explorer-bas")
voir("gnome-software --mode=installed", "c3-installees", 12, True)
voir("gnome-software --mode=updates", "c4-mises-a-jour", 12, True)
voir("gnome-software --search=video", "c5-recherche", 20, True)
voir("gnome-software --details=org.videolan.VLC", "c6-fiche", 15)
vm.user("gsettings set org.gnome.desktop.interface color-scheme prefer-dark"); time.sleep(2)
voir("gnome-control-center", "d1-parametres-sombre"); voir("nautilus", "d2-fichiers-sombre")
voir("gnome-software --mode=overview", "d3-logiciels-sombre", 15)
vm.user("gsettings reset org.gnome.desktop.interface color-scheme"); time.sleep(2)

vm.clic(1079, 1044); time.sleep(20); vm.capture("e0-bienvenue")
for nom in ("e1-emplacement", "e2-clavier", "e3-partitions"):
    vm.touches("alt", "s"); time.sleep(6); vm.capture(nom)
vm.clic(711, 306); time.sleep(4); vm.capture("e4-effacer")
vm.touches("alt", "s"); time.sleep(5); vm.capture("e5-utilisateur")
for mot in ("teo", None, None, None, "tresordunord", None, "tresordunord"):  # mot de passe de la VM d'essai
    for c in mot or ["tab"]:
        vm.touches(c); time.sleep(0.15)
time.sleep(3); vm.capture("e6-utilisateur-rempli")
vm.touches("alt", "s"); time.sleep(5); vm.capture("e7-resume")
vm.touches("alt", "i"); time.sleep(4); vm.capture("e8-confirmation")
vm.touches("ret"); time.sleep(40); vm.capture("e9-installation")

journal += [
    vm.sh("journalctl -b --no-pager | grep -iE 'JS ERROR|gtk.css|interface.css|verre.css|Theme pars|segfault|coredump|gnome-software|GtkBuilder|GResource' -A4 | tail -120"),
    vm.sh("grep -iE 'qml|qss|stylesheet|warn|error' /root/.cache/calamares/session.log | tail -40")]
# Ecran de connexion : on coupe l'ouverture automatique de session.
vm.sh("pkill calamares; rm -f /etc/gdm3/daemon.conf; systemctl restart gdm"); time.sleep(25); vm.capture("f1-connexion")
vm.touches("ret"); time.sleep(4); vm.capture("f2-mot-de-passe")
journal.append(vm.sh("journalctl -b --no-pager | grep -E 'JS ERROR|Extension' -A6 | tail -40"))
vm.fin()
texte = "\n=====\n".join(journal).replace("\r", "")
(SORTIE / "journal.txt").write_text(texte)
print(texte)
