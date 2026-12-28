#!/usr/bin/env python3
"""Ce que les paquets "recommandes" apportaient et qui doit rester : accents, choix d'un fichier, apercu, son, Wi-Fi, Bluetooth,
impression, veille, deux ecrans. Echoue si l'un manque."""
import base64, sys, time

from vm import SORTIE, VM

journal, rate = [], []


def exige(titre, texte, mot):
    journal.append(f"===== {titre}\n{texte}"); print(journal[-1], flush=True)
    if mot not in texte:
        rate.append(titre)


vm = VM("essentiel", options=["-audiodev", "none,id=son", "-device", "intel-hda", "-device", "hda-duplex,audiodev=son"])
vm.pret(); time.sleep(25)

# Accents : circonflexe et trema sont des touches qui attendent la suivante.
vm.user("sh -c 'echo > /home/user/accents.txt'"); vm.lancer("gnome-text-editor /home/user/accents.txt"); time.sleep(8)
for t in (["bracket_left"], ["e"], ["shift", "bracket_left"], ["e"], ["bracket_left"], ["q"], ["shift", "bracket_left"], ["u"], ["2"], ["7"], ["9"], ["0"], ["alt_r", "e"]):
    vm.touches(*t); time.sleep(.3)
vm.capture("accents"); vm.touches("ctrl", "s"); time.sleep(2)
exige("accents", vm.sh("python3 -c \"print(ascii(open('/home/user/accents.txt').read()))\""), ascii("êëâüéèçà€")[1:-1])
vm.touches("alt", "f4"); time.sleep(2)

# Une appli Flathub demande un fichier : c'est le bureau qui ouvre la fenetre.
CODE = """
from gi.repository import Gio, GLib
b = Gio.bus_get_sync(Gio.BusType.SESSION)
print(b.call_sync("org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop", "org.freedesktop.portal.FileChooser", "OpenFile", GLib.Variant("(ssa{sv})", ("", "Choisir un fichier", {})), None, 0, 9000, None))
import time; time.sleep(9)
"""
vm.sh("echo " + base64.b64encode(CODE.encode()).decode() + " | base64 -d > /tmp/portail.py")
vm.lancer("python3 /tmp/portail.py"); time.sleep(7); vm.capture("choix-fichier")
exige("portail", vm.user("systemctl --user --no-pager --plain list-units 'xdg-desktop-portal*'") + vm.user("busctl --user --no-pager introspect org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop | grep interface"), "portal.FileChooser")
time.sleep(6)

# La barre d'espace montre une image sans l'ouvrir.
vm.user("cp /usr/share/backgrounds/teraoctet/aube.jpg /home/user/Images/"); vm.lancer("nautilus -s /home/user/Images/aube.jpg"); time.sleep(8); vm.touches("spc"); time.sleep(6); vm.capture("apercu")
exige("apercu", vm.user("gdbus call --session --dest org.freedesktop.DBus --object-path / --method org.freedesktop.DBus.NameHasOwner org.gnome.NautilusPreviewer"), "(true,)")
vm.touches("esc"); time.sleep(1); vm.touches("alt", "f4")

exige("son", vm.user("wpctl status"), "[alsa]")
# Deux cartes Wi-Fi simulees : l'une partage la connexion, l'autre s'y connecte avec le mot de passe.
exige("wifi", vm.sh("modprobe mac80211_hwsim radios=2; sleep 5; nmcli -t dev wifi hotspot ifname wlan0 ssid Essai password tresordunord; "
                    "for i in 1 2 3 4 5 6; do sleep 6; nmcli dev wifi rescan ifname wlan1; sleep 4; nmcli -t dev wifi connect Essai password tresordunord ifname wlan1 && break; done; sleep 2; nmcli -g GENERAL.STATE,IP4.ADDRESS dev show wlan1", 150), "10.42.0.")
vm.lancer("teraoctet-parametres reseau"); time.sleep(6); vm.capture("wifi"); vm.touches("alt", "f4")
vm.sh("nmcli dev disconnect wlan1; nmcli dev disconnect wlan0; modprobe -r mac80211_hwsim")
exige("bluetooth", vm.sh("modprobe bluetooth; sleep 1; systemctl start bluetooth; sleep 2; systemctl is-active bluetooth; ls /usr/lib/x86_64-linux-gnu/spa-0.2/bluez5/libspa-bluez5.so; modprobe -r bluetooth"), "active\r\n")

# Une imprimante de reseau simulee : trouvee sans pilote, une page imprimee, puis le service s'arrete tout seul.
exige("imprimante", vm.sh("mkdir -p /tmp/impr; chmod 777 /tmp/impr; (runuser -u user -- ippeveprinter -k -d /tmp/impr -f application/pdf,image/pwg-raster,image/urf Essai >/tmp/impr.log 2>&1 &); sleep 6; lpstat -e; "
                          "P=$(lpstat -e | head -1); runuser -u user -- lp -d $P /etc/os-release; sleep 25; ls -l /tmp/impr; test -n \"$(ls /tmp/impr)\" && echo PAGE''-IMPRIMEE; tail -5 /tmp/impr.log", 90), "PAGE-IMPRIMEE")
vm.lancer("gnome-control-center printers"); time.sleep(10); vm.capture("imprimantes"); vm.touches("alt", "f4")
vm.sh("pkill ippeveprinter"); time.sleep(200)
exige("impression au repos", vm.sh("systemctl is-active cups.service cups.socket"), "inactive\r\nactive")

exige("journal", vm.sh("systemctl --failed --no-pager; journalctl -b --no-pager -o cat | grep -E 'JS ERROR|Traceback|Failed to load module|No such file.*(gst|spa)' -A4 | tail -40"), "0 loaded")
vm.fin()

# Veille de huit secondes. La carte graphique de la machine virtuelle ne se rallume pas (4.2 comprise) : la photo est noire,
# on demande donc au systeme s'il a bien rallume l'ecran.
vm = VM("veille")
vm.pret(); time.sleep(30)
vm.sh("rtcwake -m mem -s 8", 40); time.sleep(6); vm.souris(900, 600); vm.touches("spc"); time.sleep(6)
exige("ecran apres la veille", vm.sh("cat /sys/class/drm/card*-Virtual-1/status /sys/class/drm/card*-Virtual-1/enabled /sys/class/drm/card*-Virtual-1/dpms; journalctl -b --no-pager -o cat | grep -iE 'flip|drm|atomic|kms' | tail -12"), "enabled\r\nOn")
exige("veille", vm.sh("journalctl -b --no-pager -o cat | grep -E 'PM: suspend (entry|exit)'"), "PM: suspend exit")
exige("bureau apres la veille", vm.user("gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell --method org.freedesktop.DBus.Properties.Get org.gnome.Shell ShellVersion"), "'48")
vm.fin()

vm = VM("deux-ecrans", options=["-device", "virtio-gpu-pci,id=ecran2,xres=1280,yres=720"])
vm.pret(); time.sleep(30); vm.capture("ecran-1")
vm.qmp("screendump", filename=str((SORTIE / "ecran-2.png").resolve()), format="png", device="ecran2", head=0)
exige("deux ecrans", vm.user("gdbus call --session --dest org.gnome.Mutter.DisplayConfig --object-path /org/gnome/Mutter/DisplayConfig --method org.gnome.Mutter.DisplayConfig.GetCurrentState | grep -o \"'Virtual-[0-9]*'\" | sort | uniq"), "Virtual-2")
vm.fin()
(SORTIE / "journal.txt").write_text("\n".join(journal).replace("\r", ""))
print("RATE :", rate or "rien")
sys.exit(bool(rate))
