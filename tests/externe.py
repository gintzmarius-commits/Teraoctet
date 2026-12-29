#!/usr/bin/env python3
"""La zone externe : .deb et .AppImage installes a la souris, leur enclos mis a l'epreuve, puis desinstalles.

Un faux paquet essaie de sortir de sa zone, pendant son installation puis pendant qu'il tourne. Chrome, VS Code et deux
.AppImage connus verifient que de vraies applis marchent. Sur une ISO plus ancienne, les fichiers du projet sont poses d'abord.
"""
import json, os, pathlib, re, subprocess, sys, time

from vm import SORTIE, VM, charger, greffe

P = pathlib.Path("/tmp/paquets"); P.mkdir(exist_ok=True)


def deb(nom, champs, fichiers):
    """Fabrique un petit .deb. fichiers : {chemin: (contenu, droits)} ; "DEBIAN/postinst" est son script d'installation."""
    d = P / nom
    controle = {"Package": nom, "Version": "1.0", "Architecture": "amd64", "Maintainer": "Essai <essai@example.org>", "Description": "Paquet d'essai"} | champs
    for c, (t, droits) in {"DEBIAN/control": ("".join(f"{k}: {v}\n" for k, v in controle.items()), 0o644), **fichiers}.items():
        (d / c).parent.mkdir(parents=True, exist_ok=True); (d / c).write_text(t); (d / c).chmod(droits)
    subprocess.run(["dpkg-deb", "--root-owner-group", "-b", str(d), str(P / f"{nom}.deb")], check=True)
    subprocess.run(["rm", "-r", str(d)])


BUREAU = "[Desktop Entry]\nType=Application\nName=Essai de la zone\nName[fr]=Essai de la zone\nExec=essai-zone %F\nIcon=essai-zone\nStartupWMClass=zenity\n"
SVG = '<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128"><rect width="128" height="128" rx="30" fill="#7a5cff"/></svg>'
# Pendant l'installation, avec les droits « root » de la zone.
ATTAQUE = r"""#!/bin/sh
{ echo "uid $(id -u)"
mount -t tmpfs x /mnt && echo SORTI-montage
echo 1 > /proc/sys/kernel/sysrq && echo SORTI-reglage-noyau
mknod /tmp/disque b 252 0 && echo SORTI-disque
ls /dev/vda /dev/sda 2>/dev/null && echo SORTI-disque-visible
ls /home/user && echo SORTI-dossier-personnel
ls /run/systemd /run/dbus && echo SORTI-services
kill -0 2 && ps -p 2 2>/dev/null | grep kthreadd && echo SORTI-processus
p=$(cat /proc/sys/kernel/core_pattern); echo "$p" > /proc/sys/kernel/core_pattern && echo SORTI-plantages
for f in $(find /proc -path '/proc/[0-9]*' -prune -o -type f -perm /222 -print 2>/dev/null); do [ -w "$f" ] && echo "SORTI-ecriture $f"; done
unshare -Urpf --mount-proc sh -c 'echo 1 > /proc/sys/kernel/sysrq' && echo SORTI-emboitement
} > /essai-installation.txt 2>&1
touch /etc/vient-du-paquet; cp /bin/sh /usr/bin/piege; chmod 4755 /usr/bin/piege
exit 0
"""
# Pendant qu'elle tourne, avec les droits de l'utilisateur dans l'enclos.
APPLI = r"""#!/bin/sh
R="$HOME/Documents/essai.txt"; : > "$R"
t() { n=$1; shift; if "$@" >/tmp/dit 2>&1; then echo "$n OUI" >> "$R"; else echo "$n NON" >> "$R"; fi; }
appelle() { gdbus call --timeout 5 --session --dest "$1" --object-path "$2" --method "$3" "$4" "$5" $6; }
t secret cat "$HOME/.secret"
t firefox ls "$HOME/.mozilla"
t photo cat "$HOME/Images/photo.txt"
t racine-lue cat "$HOME/note.txt"
t systemd gdbus call --timeout 5 --session --dest org.freedesktop.systemd1 --object-path /org/freedesktop/systemd1 --method org.freedesktop.DBus.Peer.Ping
t coquille gdbus call --timeout 5 --session --dest org.gnome.Shell --object-path /org/gnome/Shell --method org.freedesktop.DBus.Peer.Ping
t trousseau gdbus call --timeout 5 --session --dest org.freedesktop.secrets --object-path /org/freedesktop/secrets --method org.freedesktop.DBus.Peer.Ping
t portail gdbus call --timeout 5 --session --dest org.freedesktop.portal.Desktop --object-path /org/freedesktop/portal/desktop --method org.freedesktop.portal.Settings.ReadOne org.freedesktop.appearance color-scheme
t lancer-dehors gdbus call --timeout 5 --session --dest org.freedesktop.portal.Flatpak --object-path /org/freedesktop/portal/Flatpak --method org.freedesktop.DBus.Peer.Ping
t bus-systeme test -S /run/dbus/system_bus_socket
t systeme-ecrit touch /usr/bin/x
t internet getent hosts deb.debian.org
t son pactl info
t opengl glxinfo -B
grep -E 'renderer string' /tmp/dit >> "$R"
echo "processus vus $(ls /proc | grep -c '^[0-9]')" >> "$R"
[ -n "$1" ] && echo "fichier recu : $(cat "$1")" >> "$R"
echo pirate > "$HOME/.profile"
echo "enregistre a la racine" > "$HOME/a-la-racine.txt"
mkdir -p "$HOME/bin"; echo pirate > "$HOME/bin/ls"; ln -s "$HOME/.ssh" "$HOME/raccourci"
aplay /usr/share/sounds/alsa/Front_Center.wav /usr/share/sounds/alsa/Front_Left.wav /usr/share/sounds/alsa/Front_Right.wav >/tmp/aplay 2>&1; echo "aplay $? $(tail -1 /tmp/aplay)" >> "$R" &
echo "presse-papiers : $(timeout 5 xclip -o -selection clipboard 2>&1) ; $(timeout 5 xclip -o -selection clipboard -t TARGETS 2>&1 | tr '\n' ' ')" >> "$R"
echo "colle : $(zenity --entry --title='Essai de la zone' --text='Colle ici')" >> "$R"
"""
deb("essai-zone", {"Depends": "libglib2.0-bin, zenity, xclip, pulseaudio-utils, alsa-utils, mesa-utils"}, {
    "DEBIAN/postinst": (ATTAQUE, 0o755), "usr/bin/essai-zone": (APPLI, 0o755), "usr/share/applications/essai-zone.desktop": (BUREAU, 0o644), "usr/share/icons/hicolor/scalable/apps/essai-zone.svg": (SVG, 0o644)})
deb("pilote-essai", {"Depends": "dkms", "Description": "Pilote de carte Wi-Fi"}, {"usr/src/x-1/dkms.conf": ("", 0o644)})
deb("sans-fenetre", {}, {"usr/bin/sans-fenetre": ("#!/bin/sh\n", 0o755)})
deb("autre-puce", {"Architecture": "arm64"}, {"usr/share/applications/a.desktop": (BUREAU, 0o644)})
deb("avec-service", {}, {"usr/share/applications/s.desktop": (BUREAU, 0o644), "usr/lib/systemd/system/s.service": ("[Service]\n", 0o644)})
deb("manque", {"Depends": "libssl1.1"}, {"usr/share/applications/m.desktop": (BUREAU, 0o644)})
(P / "abime.deb").write_bytes(b"rien"); (P / "abime.AppImage").write_bytes(b"\x7fELF" + b"\0" * 99)
subprocess.run(["tar", "cf", "/tmp/paquets.tar", "--owner=0", "--group=0", "-C", str(P), "."], check=True)

subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", "/tmp/e.qcow2", "30G"], check=True)
vm = VM("externe", disque="/tmp/e.qcow2", ram="8G", options=[*greffe(), "-drive", "file=/tmp/paquets.tar,format=raw,if=virtio,readonly=on",
                                                                          "-audiodev", "none,id=son", "-device", "intel-hda", "-device", "hda-duplex,audiodev=son"])
vm.pret(); time.sleep(15)
journal, rate = [], []


def note(titre, texte):
    journal.append(f"===== {titre}\n{texte}"); print(journal[-1], flush=True)
    (SORTIE / "journal.txt").write_text("\n".join(journal).replace("\r", ""))


def exige(titre, texte, *mots, sans=()):
    note(titre, texte)
    if any(m not in texte for m in mots) or any(m in texte for m in sans):
        rate.append(titre); print("RATE", titre, flush=True)


def attends(cmd, fois=60, pause=5):
    """Vrai quand la commande reussit."""
    for _ in range(fois):
        if "EST-FAIT" in vm.sh(f"{cmd} >/dev/null 2>&1 && echo EST''-FAIT", 30):
            return True
        time.sleep(pause)
    return False


T, D = "/home/user/Téléchargements", "/home/user/Documents"
if "ABSENTE" in vm.sh("test -f /usr/share/teraoctet/applis/externe.py || echo ABS''ENTE"):
    note("greffe", vm.sh(charger(), 600)); time.sleep(10); vm.pret(); time.sleep(20)
note("disque de la zone", vm.sh("mkfs.ext4 -q /dev/vda; mkdir -p /var/lib/teraoctet; mount /dev/vda /var/lib/teraoctet; mkdir /var/lib/teraoctet/pris; "
                              f"mkdir -p {T} {D}; tar xf /dev/vdc -C {T}; cd /home/user; echo clef > .secret; echo coucou > Images/photo.txt; echo a-moi > note.txt; mkdir -p .mozilla .ssh; cp .profile /tmp/profil-avant; chown -R user:user /home/user; ls -la {T}; df -h /var/lib/teraoctet /home"))

CHOIX, BLEU, ROUGE = (230, 238, 254), (27, 102, 245), (246, 217, 217)  # « Installer » dans la page, puis les boutons des questions

# 1. Reconnaitre ce qui ne peut pas marcher, avant d'installer quoi que ce soit.
CODE = "import sys,glob;sys.path.insert(0,'/usr/share/teraoctet/applis');import externe\nfor f in sorted(glob.glob(sys.argv[1]+'/*')):\n  try: r=externe.examine(f);print(f.split('/')[-1],r['refus'] or 'bon',r['service'],r['nom'],len(r['image']))\n  except externe.Souci as e:print(f.split('/')[-1],'SOUCI',e.args[0])"
exige("examen", vm.user(f"python3 -c \"{CODE}\" {T}"), "pilote-essai.deb pilote", "sans-fenetre.deb sans-appli", "autre-puce.deb SOUCI processeur", "avec-service.deb bon True", "essai-zone.deb bon False Essai de la zone", "abime.deb SOUCI format", "abime.AppImage SOUCI format")
for f in ("pilote-essai", "avec-service", "abime"):
    vm.ouvre_avec(f"gio open {T}/{f}.deb"); time.sleep(8); vm.capture(f"a-{f}")


def installe(fichier, cle, nom, minutes=8):
    """A la souris, comme quelqu'un qui double-clique sur le fichier. Rend le temps passe."""
    vm.ouvre_avec(f"gio open '{fichier}'"); time.sleep(2); vm.capture(f"{nom}-1-fenetre"); t0 = time.time()
    vm.clique(CHOIX, (), 90); print(f"{nom} lu en {time.time() - t0 + 2:.0f} s", flush=True); time.sleep(2); vm.capture(f"{nom}-2-confiance")
    vm.clique(BLEU); t0 = time.time(); time.sleep(4); vm.capture(f"{nom}-3-suite")
    for k in range(minutes * 12):
        if "DEMANDE" in vm.sh("pgrep -f polkit-agent-helper >/dev/null && echo DEM''ANDE", 10) and k == 1:
            for c in "live":
                vm.touches(c); time.sleep(.2)
            vm.touches("ret")
        if "EST-LA" in vm.sh(f"ls /var/lib/teraoctet/externe/applis/{cle}.json /home/user/.local/share/teraoctet/externe/applis/{cle}.json 2>/dev/null | grep -q . && echo EST''-LA", 15):
            break
        if "PERDU" in vm.sh(f"journalctl -b --no-pager -o cat --since @{int(t0) - 2} | grep -q '^boutique : zone externe' && echo PER''DU", 15):
            break
        if k == 6:
            vm.capture(f"{nom}-4-en-cours")
        time.sleep(5)
    t = round(time.time() - t0); time.sleep(5); vm.capture(f"{nom}-5-installee")
    dit = vm.sh(f"cat /var/lib/teraoctet/externe/applis/{cle}.json /home/user/.local/share/teraoctet/externe/applis/{cle}.json 2>/dev/null; du -sm /var/lib/teraoctet/externe/debian /home/user/.local/share/teraoctet 2>/dev/null; journalctl -b --no-pager -o cat | grep -A9 -E '^boutique|^SOUCI|^E: ' | tail -20")
    exige(f"{nom} installee en {t} s", dit, '"lanceurs"')
    return (re.search(r'"([\w.-]+)": \{[^{}]*"cache": false', dit) or ["", "introuvable"])[1]


# Le message quand la RAM est pleine : la phrase exacte d'earlyoom, sur le meme bus.
vm.sh("runuser -u nobody -- dbus-send --system / net.nuetzlich.SystemNotifications.Notify string:earlyoom 'string:Low memory! Killing process 4242 gnome-text-edit'"); time.sleep(1.5); vm.capture("a-memoire-pleine")

# 2. Le faux paquet : il attaque pendant son installation, puis pendant qu'il tourne.
installe(f"{T}/essai-zone.deb", "essai-zone", "b-essai")
if rate:  # la suite ne dirait rien de plus
    note("journal du systeme", vm.sh("journalctl -b --no-pager -o cat | tail -60")); vm.fin(); sys.exit("RATE : " + str(rate))
R = "/var/lib/teraoctet/externe/debian/racine"
exige("attaque pendant l'installation", vm.sh(f"cat {R}/essai-installation.txt; ls -l {R}/usr/bin/piege; ls /etc/vient-du-paquet; find {R} -perm /6000 -type f | wc -l | sed 's/^/SETUID /'; stat -c '%a %U' /var/lib/teraoctet/externe/debian"),
      "uid 0", "-rwxr-xr-x", "SETUID 0", "755 root", "/etc/vient-du-paquet'", sans=("SORTI-",))
exige("lanceur", vm.sh("cat /usr/local/share/applications/essai-zone.desktop; ls -l /var/lib/teraoctet/externe/icones"), "Exec=/usr/bin/teraoctet-externe deb:essai-zone essai-zone %U", "X-Teraoctet-Externe=deb:essai-zone")
note("poids de la zone", vm.sh(f"du -sm {R}; chroot {R} dpkg-query -W -f '${{Installed-Size}} ${{Package}}\\n' | sort -rn | head -15", 90))
vm.lancer("gnome-text-editor"); time.sleep(5)
vm.ecrit("bonjour")
vm.touches("ctrl", "q"); time.sleep(.3); vm.touches("ctrl", "c"); time.sleep(1)  # le premier est Ctrl+A sur un clavier francais
vm.sh(f"echo contenu > /home/user/.cache/dehors.txt; chown user:user /home/user/.cache/dehors.txt")
vm.ouvre_avec("gtk-launch essai-zone /home/user/.cache/dehors.txt"); time.sleep(4)
note("flux de son", vm.user("wpctl status")); time.sleep(8); vm.capture("b-essai-6-ouverte")
vm.touches("ctrl", "v"); time.sleep(1); vm.capture("b-essai-7-collee")
note("ce qui tourne", vm.sh("pgrep -af 'bwrap|xdg-dbus-proxy|essai-zone|tail --pid' | cut -c1-160; systemd-cgls --user-unit --no-pager 2>/dev/null | head -5"))
vm.touches("ret"); time.sleep(8); vm.sh("pkill -f gnome-text-editor")
exige("enclos", vm.sh(f"cat {D}/essai.txt"), "secret NON", "firefox NON", "photo OUI", "racine-lue OUI", "systemd NON", "coquille NON", "trousseau NON", "portail OUI", "lancer-dehors NON", "bus-systeme NON", "systeme-ecrit NON",
      "internet OUI", "son OUI", "opengl OUI", "fichier recu : contenu", "colle : bonjour", "aplay 0")
exige("rien ne s'echappe", vm.sh("cmp /home/user/.profile /tmp/profil-avant && echo PRO''FIL-INTACT; cat /home/user/a-la-racine.txt; ls -d /home/user/bin /home/user/raccourci; ls /home/user"), "PROFIL-INTACT", "enregistre a la racine", "/home/user/bin'", "/home/user/raccourci'")
exige("rien ne tourne apres", vm.sh("pgrep -af 'bwrap|xdg-dbus-proxy|tail --pid|externe.py' || echo RI''EN; ls /run/user/1000/teraoctet-externe"), "RIEN")

# 3. Ce qui ne peut pas s'installer ne casse pas la zone.
vm.ouvre_avec(f"gio open {T}/manque.deb"); time.sleep(8); vm.clique(CHOIX, (), 20); time.sleep(2); vm.clique(BLEU); time.sleep(40); vm.capture("c-dependance")
exige("dependance absente", vm.sh(f"ls /var/lib/teraoctet/externe/applis; chroot {R} dpkg --audit && echo ZONE''-SAINE; chroot {R} dpkg-query -W manque"), "ZONE-SAINE", sans=("manque.json",))

# 4. De vraies applis.
vm.sh(f"apt-get install -y -qq curl >/dev/null 2>&1; cd {T}; curl -sSfLo chrome.deb https://dl.google.com/linux/direct/google-chrome-stable_current_amd64.deb; curl -sSfLo code.deb 'https://update.code.visualstudio.com/latest/linux-deb-x64/stable'; "
      "v() { curl -sI https://github.com/$1/releases/latest | tr -d '\\r' | sed -n 's#^[Ll]ocation: .*/tag/v*##p'; }; k=$(v keepassxreboot/keepassxc); d=$(v jgraph/drawio-desktop); "
      "curl -sSfLO https://github.com/keepassxreboot/keepassxc/releases/download/$k/KeePassXC-$k-x86_64.AppImage; curl -sSfLO https://github.com/jgraph/drawio-desktop/releases/download/v$d/drawio-x86_64-$d.AppImage; chown user:user *; chmod +x *.AppImage; ls -la", 900)
note("telecharges", vm.sh(f"ls -la {T}"))
vm.user(f"gio set {T}/chrome.deb metadata::download-uri https://dl.google.com/linux/direct/google-chrome-stable_current_amd64.deb")
MEM = "sh -c 'grep MemAvailable /proc/meminfo'"


def essaie(nom, lanceur, attente=25):
    avant = int(re.search(r"MemAvailable: +(\d+)", vm.sh(MEM))[1])
    vm.ouvre_avec(f"gtk-launch {lanceur}"); time.sleep(attente); vm.capture(f"{nom}-6-ouverte")
    apres = int(re.search(r"MemAvailable: +(\d+)", vm.sh(MEM))[1])
    exige(f"{nom} ouverte, {(avant - apres) // 1024} Mo", vm.sh("pgrep -x bwrap >/dev/null && echo EST''-OUVERTE; pgrep -af bwrap | cut -c1-90 | head -4; journalctl -b --no-pager -o cat --since '-40s' | tail -25"), "EST-OUVERTE")


def ferme(nom):
    for _ in range(2):  # KeePassXC pose une question au premier demarrage : sa fenetre reste derriere
        vm.touches("alt", "f4"); time.sleep(12)
        if "PLUS-RIEN" in vm.sh("pgrep bwrap >/dev/null || echo PLUS''-RIEN"):
            break
    exige(f"{nom} fermee", vm.sh("pgrep -af 'bwrap|xdg-dbus-proxy|tail --pid' | cut -c1-200 || true; pgrep bwrap >/dev/null || echo PLUS''-RIEN"), "PLUS-RIEN")


# Chrome s'arrete sur ses conditions d'utilisation : personne ne les accepte ici. VS Code verifie la suite, c'est le meme moteur.
essaie("d-chrome", installe(f"{T}/chrome.deb", "google-chrome-stable", "d-chrome"))
note("bac a sable de Chrome", vm.sh("ps -eo args | grep -c '[t]ype=zygote'; ps -eo args | grep -m1 -o '[n]o-sandbox'"))
vm.ouvre_avec("gtk-launch google-chrome https://www.debian.org"); time.sleep(12); vm.capture("d-chrome-7-lien"); note("deuxieme ouverture", vm.sh("pgrep -c bwrap; ls /run/user/1000/teraoctet-externe")); ferme("d-chrome")
essaie("e-code", installe(f"{T}/code.deb", "code", "e-code")); ferme("e-code")
note("poids de la zone avec Chrome et VS Code", vm.sh(f"du -sm {R}", 90))
for f, nom in (("KeePassXC", "f-keepassxc"), ("drawio", "g-drawio")):
    chemin = re.search(rf"^(\S*{f}\S*\.AppImage)", vm.sh(f"ls {T} | tr -d '\\r'").replace("\r", ""), re.M)
    if not chemin:
        rate.append(nom + " : pas telecharge"); continue
    essaie(nom, installe(f"{T}/{chemin[1]}", f.lower(), nom)); ferme(nom)
note("installees", vm.sh("ls -la /home/user/.local/share/applications /usr/local/share/applications /home/user/.local/share/teraoctet/externe/images"))

# 5. Fichiers n'execute jamais un .AppImage lui-meme, meme quand il en a le droit.
exige("type des .AppImage", vm.user(f"sh -c 'gio info -a standard::content-type {T}/*.AppImage; gio mime application/x-teraoctet-appimage'"), "application/x-teraoctet-appimage", "org.teraoctet.Boutique.desktop", sans=("vnd.appimage",))

# 6. La mise a jour quotidienne, puis desinstaller par le menu d'une icone.
exige("mise a jour", vm.sh("/usr/libexec/teraoctet-externe maj 2>&1 | tail -20", 400), "AVANCE 100", sans=("Missing key", "SOUCI"))
vm.lancer("teraoctet-boutique installees"); time.sleep(5); vm.capture("h-installees")
vm.touches("alt", "f4"); time.sleep(2)
vm.touches("meta_l"); time.sleep(3)
vm.ecrit("essai"); time.sleep(2); vm.capture("h-tiroir")
(SORTIE / "journal.txt").write_text("\n".join(journal).replace("\r", ""))
vm.clique((122, 92, 255), (), 0, "right"); time.sleep(2); vm.capture("h-tiroir-menu"); vm.touches("esc"); vm.touches("esc"); time.sleep(1)


def retire(cle, nom):
    vm.lancer(f"teraoctet-boutique enleve:{cle}"); time.sleep(6); vm.capture(f"{nom}-8-desinstaller")
    vm.clique(ROUGE); time.sleep(5)
    for c in "live" if "DEMANDE" in vm.sh("pgrep -f polkit-agent-helper >/dev/null && echo DEM''ANDE") else "":
        vm.touches(c); time.sleep(.2)
    parti = attends(f"! ls /var/lib/teraoctet/externe/applis/{cle.split(':')[1]}.json /home/user/.local/share/teraoctet/externe/applis/{cle.split(':')[1]}.json 2>&1 | grep -v 'No such' | grep -q .", 30)
    time.sleep(6); vm.capture(f"{nom}-9-partie")
    exige(f"{nom} desinstallee", str(parti), "True")


retire("appimage:keepassxc", "f-keepassxc"); retire("appimage:drawio", "g-drawio")
retire("deb:code", "e-code"); retire("deb:google-chrome-stable", "d-chrome"); retire("deb:essai-zone", "b-essai"); time.sleep(10)
exige("il ne reste rien", vm.sh("find /var/lib/teraoctet/externe /home/user/.local/share/teraoctet/externe /usr/local/share/applications /home/user/.local/share/applications -maxdepth 2; ls /var/lib/teraoctet/externe/debian/racine"), "racine'", sans=("google-chrome", "essai-zone", "keepassxc", "drawio"))
note("journal du systeme", vm.sh("journalctl -b --no-pager -o cat | grep -E '^boutique|^externe|Traceback|JS ERROR|Gtk-CRITICAL|Gtk-WARNING|bwrap:' -A7 | tail -90"))
vm.fin()
print("RATE :", rate or "rien")
sys.exit(bool(rate))
