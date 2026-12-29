#!/usr/bin/env python3
"""Les retours d'essai sur un vrai PC (4.6) : le dock qui accueille les fenetres, et l'installation sur une cle USB.

retours.py ISO MONTAGE CAPTURES [dock] [propos] [noms] [disques] [usb] : sans argument, tout."""
import base64, pathlib, re, subprocess, sys, time

from PIL import Image

from vm import SORTIE, VM, charger, greffe

PARTIES = sys.argv[4:] or ["dock", "propos", "noms", "disques", "usb"]
GREFFE = "--nu" not in PARTIES  # --nu : une ISO qui contient deja les fichiers du projet
journal, rates = [], []


def note(titre, texte):
    journal.append(f"===== {titre}\n{texte}"); print(journal[-1], flush=True)
    (SORTIE / "journal.txt").write_text("\n".join(journal).replace("\r", ""))


def demarre(nom, **o):
    vm = VM(nom, options=[*(greffe() if GREFFE else []), *o.pop("options", [])], **o)
    vm.pret(); time.sleep(10)
    if GREFFE:
        note("greffe", vm.sh(charger("vdb" if o.get("disque") else "vda"), 420)); time.sleep(10); vm.pret()
    time.sleep(25)
    return vm


def dock():
    """Au ralenti : fenetre agrandie, plein ecran, et deux fenetres agrandies l'une sur l'autre."""
    subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", "/tmp/d.qcow2", "10G"], check=True)
    vm = demarre("dock", disque="/tmp/d.qcow2")
    X = {"notes": 887, "calculatrice": 952, "console": 1017}
    for n in ("notes", "console"):
        vm.clic(X[n], 1024); vm.souris(300, 500); time.sleep(7)
    # La console agrandie par-dessus Notes agrandie : le dock ressort, la recoit, puis repart sous Notes.
    vm.touches("f11"); time.sleep(3); vm.capture("dock-console-1-plein")
    vm.touches("f11"); time.sleep(2); vm.touches("meta_l", "h"); time.sleep(3)
    vm.touches("meta_l", "up"); time.sleep(2)
    vm.souris(960, 1079); time.sleep(2); vm.clic(X["console"], 1024); vm.souris(300, 500); time.sleep(3)
    vm.touches("f11"); time.sleep(3)
    vm.touches("meta_l", "h"); vm.film("dock-console-2-reduit", 28, 5); time.sleep(2); vm.capture("dock-console-3-notes-dessous")
    vm.touches("meta_l", "h"); vm.film("dock-notes-2-reduit", 20, 5); time.sleep(2)
    vm.capture("dock-reste")
    note("erreurs du bureau", vm.sh("journalctl -b --no-pager -o cat _COMM=gnome-shell | grep -E 'JS ERROR|Error:' -A6 | tail -40"))
    vm.fin()


def propos():
    """Parametres > A propos : le bouton « Mesurer » donne la vitesse de la cle et celle d'Internet."""
    vm = demarre("propos")
    vm.lancer("teraoctet-parametres infos"); time.sleep(6); vm.capture("propos-1"); vm.touches("meta_l", "up"); time.sleep(3); vm.capture("propos-2-agrandi")
    image = Image.open(SORTIE / "propos-2-agrandi.png").convert("RGB")
    bleus = [(x, y) for y in range(300, 1000, 2) for x in range(960, 1900, 2) if image.getpixel((x, y))[2] - image.getpixel((x, y))[0] > 150]
    if not bleus:
        rates.append("bouton « Mesurer » introuvable")
    else:
        vm.clic(*bleus[len(bleus) // 2]); time.sleep(1); vm.capture("propos-3-en-cours"); time.sleep(16); vm.capture("propos-4-mesure")
    r = vm.user("sh -c 'cd /usr/share/teraoctet/applis; python3 -c \"import parametres; print(parametres.vitesses())\"'")
    note("vitesses", r + vm.sh("grep . /etc/NetworkManager/conf.d/teraoctet-wifi.conf; NetworkManager --print-config | grep -A3 '^.connection'"))
    if r.count("Mo/s") + r.count("MB/s") < 2:
        rates.append("mesure des vitesses")
    vm.fin()


BOX = """
import select, socket, time
# Une box qui perd la deuxieme question quand deux arrivent ensemble du meme programme (A et AAAA) : un defaut courant.
s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); s.bind(("127.0.0.1", 53)); vus = {}
while True:
    q, d = s.recvfrom(4096); t = time.time()
    if t - vus.get(d, 0) < .05:
        continue
    vus[d] = t
    u = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); u.settimeout(3); u.sendto(q, ("127.0.0.53", 53))
    try:
        s.sendto(u.recv(4096), d)
    except OSError:
        pass
"""
NOMS = """
import socket, time
for tour in ("premiere fois", "deuxieme fois"):
    d = time.time()
    for n in "fr.wikipedia.org dl.flathub.org www.debian.org www.youtube.com www.lemonde.fr".split():
        try:
            socket.getaddrinfo(n, 443, type=socket.SOCK_STREAM)
        except OSError as e:
            print(n, e)
    print("NOMS", tour, ":", round(time.time() - d, 2), "s pour 5 sites")
"""


def noms():
    """Trouver l'adresse des sites : box normale puis box defaillante, sans et avec la memoire des adresses (dnsmasq)."""
    vm = demarre("noms")
    vm.sh("echo " + base64.b64encode(NOMS.encode()).decode() + " | base64 -d > /tmp/noms.py")
    box = subprocess.Popen([sys.executable, "-c", BOX])  # hors de la machine virtuelle, qui la voit a l'adresse 10.0.2.2
    C = "$(nmcli -g NAME,TYPE con show --active | grep ethernet | cut -d: -f1 | head -1)"
    for memoire in ("sans", "avec"):
        if memoire == "sans":
            vm.sh("mv /etc/NetworkManager/conf.d/teraoctet-noms.conf /tmp/; systemctl restart NetworkManager; sleep 6", 60)
        else:
            vm.sh("mv /tmp/teraoctet-noms.conf /etc/NetworkManager/conf.d/; systemctl restart NetworkManager; sleep 6", 60)
        note(f"{memoire} memoire, box normale", vm.sh(f'nmcli con mod "{C}" ipv4.ignore-auto-dns no ipv4.dns "" ipv6.method disabled; systemctl restart NetworkManager; sleep 6; grep nameserver /etc/resolv.conf; python3 /tmp/noms.py; pgrep -a dnsmasq | cut -c1-90; for p in $(pgrep dnsmasq); do grep ^Pss: /proc/$p/smaps_rollup; done', 120))
        note(f"{memoire} memoire, box defaillante", vm.sh(f'nmcli con mod "{C}" ipv4.ignore-auto-dns yes ipv4.dns 10.0.2.2; systemctl restart NetworkManager; sleep 6; grep nameserver /etc/resolv.conf; python3 /tmp/noms.py', 240))
    box.kill()
    if float(re.search(r"\nNOMS premiere fois : ([\d.]+)", journal[-1])[1]) > 3:
        rates.append("adresses des sites trop longues a trouver")
    vm.fin()


CIBLE = ["-device", "qemu-xhci,id=x", "-drive", "if=none,id=cible,file=/tmp/cible.img,format=raw", "-device", "usb-storage,bus=x.0,drive=cible,removable=on"]


def installeur(nom):
    """Un disque USB comme celui des photos (demarrage en FAT32, puis « SAUV »), que GNOME ouvre tout seul. Va jusqu'a la page des disques."""
    subprocess.run("rm -f /tmp/cible.img; qemu-img create -q -f raw /tmp/cible.img 24G && printf 'label: gpt\\nsize=300M, type=U\\ntype=EBD0A0A2-B9E5-4433-87C0-68B6B72699C7\\n' | sfdisk -q /tmp/cible.img && L=$(sudo losetup -fP --show /tmp/cible.img) && "
                   "sudo mkfs.vfat -F32 -n EFI ${L}p1 && sudo mkfs.vfat -F32 -n SAUV ${L}p2 && sudo losetup -d $L", shell=True, check=True, stdout=subprocess.DEVNULL)
    vm = demarre(nom, uefi=True, options=CIBLE)
    vm.user("gio mount -d /dev/sda2"); montee = "findmnt -rno SOURCE,TARGET | grep '^/dev/sd'; echo FIN-LISTE"
    note("disque USB ouvert par GNOME", vm.sh(montee))
    vm.lancer("calamares-install-debian"); time.sleep(25); vm.capture(f"{nom}-0-bienvenue")
    note("disque USB, installeur ouvert", vm.sh(montee))
    for page in ("1-ville", "2-clavier", "3-page"):
        vm.touches("alt", "s"); time.sleep(6); vm.capture(f"{nom}-{page}")
    image = Image.open(SORTIE / f"{nom}-3-page.png").convert("RGB")
    choix = [y for y in range(421, 700, 70) if image.getpixel((1390, y)) != (255, 255, 255)]
    note("choix proposes", f"{len(choix)} (dans l'ordre : a cote, remplacer, effacer, manuel)")
    if len(choix) < 2:
        rates.append(f"{nom} : « Effacer le disque » absent")
    return vm, choix


def disques():
    """Le chemin de l'erreur : partitionnement manuel, sans formater. L'installeur doit refuser, avec un message clair."""
    vm, choix = installeur("disques")
    vm.souris(496, 239); time.sleep(.5); vm.souris(498, 240); time.sleep(1); vm.capture("disques-3-survol")  # les signes des trois boutons, dans une fenetre X11
    vm.clic(521, choix[-1]); time.sleep(3); vm.capture("disques-4-manuel"); vm.touches("alt", "s"); time.sleep(5); vm.capture("disques-5-tableau")
    vm.clic(575, 558); time.sleep(1); vm.clic(1242, 816); time.sleep(3); vm.capture("disques-6-modifier")  # SAUV, puis « Modifier »
    # Point de montage « / », en gardant le contenu : le chemin de la photo.
    vm.touches("alt", "semicolon"); time.sleep(.5); vm.touches("ctrl", "q"); time.sleep(.3); vm.touches("shift", "dot"); time.sleep(1); vm.capture("disques-7-racine")
    vm.touches("ret"); time.sleep(3); vm.capture("disques-8-tableau")
    vm.touches("alt", "s"); time.sleep(4); vm.capture("disques-9-avis")
    for _ in range(2):
        vm.touches("ret"); time.sleep(2)
    vm.capture("disques-a-compte"); compte(vm); vm.capture("disques-b-resume")
    vm.touches("alt", "s"); time.sleep(30); vm.capture("disques-c-refus")
    note("journal de l'installeur", vm.sh("grep -iE 'warn|error|teraoctet' /root/.cache/calamares/session.log | tail -40"))
    vm.fin()


def ecrire(vm, texte):  # lettres placees au meme endroit en AZERTY et en QWERTY
    for c in texte:
        vm.touches(c); time.sleep(0.15)


def compte(vm):
    for y, t in ((386, "teo"), (455, "tresordunord"), (523, "tresordunord")):  # mot de passe de la VM d'essai
        vm.clic(960, y); time.sleep(0.5); ecrire(vm, t)
    time.sleep(3); vm.touches("alt", "s"); time.sleep(5)


def usb():
    """Installe pour de vrai sur ce disque USB avec « Effacer le disque », puis demarre dessus."""
    vm, choix = installeur("usb")
    vm.clic(700, choix[-2]); time.sleep(4); vm.capture("usb-4-effacer")
    vm.touches("alt", "s"); time.sleep(5)
    compte(vm); vm.capture("usb-6-resume")
    vm.touches("alt", "s"); time.sleep(4); vm.touches("ret"); time.sleep(5)
    for i in range(80):  # Calamares demonte le disque en dernier.
        time.sleep(15)
        if i % 8 == 0:
            vm.capture(f"usb-7-copie-{i // 8:02d}")
        if "FINI" in vm.sh("mount | grep -q calamares-root || echo FI''NI", 20):
            break
    time.sleep(5); vm.capture("usb-8-fini")
    note("installation", vm.sh("lsblk -o NAME,SIZE,FSTYPE,LABEL /dev/sda; grep -iE 'error|failed' /root/.cache/calamares/session.log | tail -20; sync"))
    vm.fin()
    subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", "/tmp/vide.qcow2", "1G"], check=True)
    CIBLE[-1] += ",bootindex=1"
    vm = VM("usb-installe", disque="/tmp/vide.qcow2", installe=True, uefi=True, options=CIBLE)
    time.sleep(90); vm.capture("usb-9-connexion"); vm.touches("ret"); time.sleep(3); ecrire(vm, "tresordunord"); vm.touches("ret"); time.sleep(45); vm.capture("usb-9-bureau")
    vm.fin()


for p in ("dock", "propos", "noms", "disques", "usb"):
    if p in PARTIES:
        globals()[p]()
if rates:
    sys.exit("RATE : " + ", ".join(rates))
