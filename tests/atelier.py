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


vm = VM("atelier", disque=DISQUE, options=GREFFE)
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
    if "installeur" in sys.argv:
        journal_ = "/root/.cache/calamares/session.log"
        qui = ("import ctypes as c;x=c.CDLL('libX11.so.6');x.XOpenDisplay.restype=c.c_void_p;d=c.c_void_p(x.XOpenDisplay(None));w=c.c_ulong();r=c.c_int();"
               "x.XGetInputFocus(d,c.byref(w),c.byref(r));print(hex(w.value))")
        vm.sh(f"echo \"{qui}\" > /tmp/qui.py; chmod 644 /tmp/qui.py")
        for tour in ("avec", "sans"):
            for n, y in enumerate((386, 455, 523, 386, 455, 523, 455, 386, 523, 523, 455, 455)):
                vm.clic(960, y); time.sleep(0.8)
                vm.sh(f"echo \"FOCUS == {tour} {n} {y} X=$(runuser -u user -- env DISPLAY=:0 XAUTHORITY=$(ls /run/user/1000/.mutter-Xwaylandauth* | head -1) python3 /tmp/qui.py 2>&1 | tail -1)\" >> {journal_}")
            vm.capture(f"f5-{tour}")
            vm.user("gnome-extensions disable teraoctet@teraoctet"); time.sleep(3)
        note("clics", vm.sh(f"grep -a FOCUS {journal_}"))
        vm.lancer("gnome-text-editor"); time.sleep(6)
        for i in range(4):
            vm.clic(900 + 40 * i, 560); time.sleep(0.8); vm.touches("aeot"[i]); time.sleep(0.4)
        time.sleep(1); vm.capture("f5-editeur"); fermer(); vm.capture("f5-ferme")
    # A la souris, de case en case (mot de passe de la VM d'essai).
    for i, (y, t) in enumerate(((386, "teo"), (455, "tresordunord"), (523, "tresordunord"))):
        vm.clic(960, y); time.sleep(0.5); vm.capture(f"f6-{i}-clic")
        for c in t:
            vm.touches(c); time.sleep(0.15)
        time.sleep(1); vm.capture(f"f6-{i}-tape")
    for i, y in enumerate((386, 455, 523)):
        vm.clic(960, y); time.sleep(1); vm.capture(f"f6-{i}-reclic")
    vm.touches("alt", "s"); time.sleep(4); vm.capture("f7-resume")
    note("installeur", vm.sh("grep -iE 'qml|qss|stylesheet|warn|error|FOCUS' /root/.cache/calamares/session.log | tail -50; ls /root/.cache/calamares"))
    (SORTIE / "journal.txt").write_text("\n".join(journal))


if "installeur" in sys.argv:
    installeur(); vm.fin(); sys.exit()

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
