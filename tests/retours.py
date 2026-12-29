#!/usr/bin/env python3
"""Les retours d'essai sur un vrai PC (4.6) : le dock qui accueille les fenetres, et l'installation sur une cle USB.

retours.py ISO MONTAGE CAPTURES [dock] [disques] : sans argument, tout."""
import pathlib, subprocess, sys, time

from vm import SORTIE, VM, charger, greffe

PARTIES = sys.argv[4:] or ["dock", "disques"]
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
    for appli, plein in (("notes", ("meta_l", "up")), ("console", ("f11",))):
        vm.clic(X[appli], 1024); vm.souris(300, 500); time.sleep(6)
        vm.touches(*plein); time.sleep(3); vm.capture(f"dock-{appli}-1-plein")
        vm.touches("meta_l", "h"); vm.film(f"dock-{appli}-2-reduit", 20, 5); time.sleep(2); vm.capture(f"dock-{appli}-3-apres")
        if appli == "notes":  # la suivante s'ouvre par-dessus Notes agrandie
            vm.clic(X[appli], 1024); vm.souris(300, 500); time.sleep(3)
    vm.capture("dock-reste")
    note("erreurs du bureau", vm.sh("journalctl -b --no-pager -o cat _COMM=gnome-shell | grep -E 'JS ERROR|Error:' -A6 | tail -40"))
    vm.fin()


def disques():
    """Une cle USB deja formatee en FAT32, comme celle des photos : la page des disques, puis l'installation dessus sans la formater."""
    subprocess.run("qemu-img create -q -f raw /tmp/cible.img 24G && printf 'label: gpt\\nsize=300M, type=U\\ntype=EBD0A0A2-B9E5-4433-87C0-68B6B72699C7\\n' | sfdisk -q /tmp/cible.img && L=$(sudo losetup -fP --show /tmp/cible.img) && "
                   "sudo mkfs.vfat -n EFI ${L}p1 && sudo mkfs.vfat -F32 -n SAUV ${L}p2 && sudo losetup -d $L", shell=True, check=True, stdout=subprocess.DEVNULL)
    vm = demarre("disques", options=["-device", "qemu-xhci,id=x", "-drive", "if=none,id=cible,file=/tmp/cible.img,format=raw", "-device", "usb-storage,bus=x.0,drive=cible,removable=on"])
    note("disques", vm.sh("lsblk -o NAME,SIZE,FSTYPE,LABEL,TRAN; grep -n teraoctet-disque -B1 -A1 /etc/calamares/settings.conf"))
    vm.lancer("calamares-install-debian"); time.sleep(25); vm.capture("disques-0-bienvenue")
    for nom in ("1-ville", "2-clavier", "3-page"):
        vm.touches("alt", "s"); time.sleep(6); vm.capture(f"disques-{nom}")
    note("journal de l'installeur", vm.sh("grep -iE 'warn|error|teraoctet' /root/.cache/calamares/session.log | tail -40"))
    vm.fin()


for p in ("dock", "disques"):
    if p in PARTIES:
        globals()[p]()
if rates:
    sys.exit("RATE : " + ", ".join(rates))
