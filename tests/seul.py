#!/usr/bin/env python3
"""Etape B de la 5.0 : le bureau, choisi a l'ecran de connexion, tourne seul a la place de GNOME Shell. On s'en sert, on compare la RAM, on en sort."""
import base64, re, subprocess, sys, time

from PIL import Image, ImageChops

from tailles import DOUZE, change
from vm import SORTIE, TACTILE, VM

journal, rates = [], []


def note(titre, texte):
    journal.append(f"===== {titre}\n{texte}"); print(journal[-1], flush=True)
    (SORTIE / "journal.txt").write_text("\n".join(journal).replace("\r", ""))


def exige(titre, texte, mot):
    note(titre, texte)
    if mot not in texte:
        rates.append(titre)


GREFFE = "greffe" in sys.argv  # l'ISO est plus vieille que le bureau : on le pose dedans
POSES = "usr/bin/teraoctet-bureau usr/bin/teraoctet-session usr/share/wayland-sessions/teraoctet.desktop usr/share/xdg-desktop-portal/teraoctet-portals.conf usr/share/xdg-desktop-portal/portals/teraoctet.portal usr/lib/systemd/user/teraoctet.target usr/share/teraoctet/applis/parametres.py usr/share/teraoctet/applis/partage.py etc/xdg/xdg-desktop-portal-wlr/config usr/libexec/teraoctet-ecran usr/libexec/xwayland-satellite etc/pam.d/teraoctet-verrou"
if GREFFE:
    subprocess.run(f"cd config/includes.chroot && chmod 755 usr/bin/teraoctet-* usr/libexec/teraoctet-ecran usr/libexec/xwayland-satellite && tar cf /tmp/seul.tar --owner=0 --group=0 {POSES}", shell=True, check=True)
DISQUE = ["-drive", "file=/tmp/seul.tar,format=raw,if=virtio,readonly=on"] if GREFFE else []
ENCORE = "libseat1 xwayland libxcb-cursor0 xdg-desktop-portal-wlr wf-recorder orca speech-dispatcher speech-dispatcher-espeak-ng" if GREFFE else ""  # l'ISO les a deja, ou doit les avoir
POSER = f"{'tar xf /dev/vda -C / --no-same-permissions; ' if GREFFE else ''}apt-get update -qq; apt-get install -y -qq --no-install-recommends {ENCORE} wayland-utils libinput-tools gstreamer1.0-tools gstreamer1.0-pipewire gstreamer1.0-plugins-base-apps 2>&1 | tail -2"
SON = ["-audiodev", "none,id=son", "-device", "intel-hda", "-device", "hda-duplex,audiodev=son"]
vm = VM("seul", ram="8G", options=DISQUE + SON)
vm.pret(); time.sleep(60)
RAM = "sync; echo 3 > /proc/sys/vm/drop_caches; sleep 2; free -m | awk '/^Mem/{print \"UTILISEE\", $3, \"Mo\"}'; for p in $(pgrep -u user -x gnome-shell) $(pgrep -u user -x teraoctet-burea); do awk -v n=$(cat /proc/$p/comm) '/^Pss:/{p=$2} END{printf \"RAM %s %.0f Mo\\n\", n, p/1024}' /proc/$p/smaps_rollup; done"


def reconnecte():
    """Rouvre le nouveau bureau, depuis n'importe ou."""
    vm.sh("busctl call org.freedesktop.Accounts /org/freedesktop/Accounts/User1000 org.freedesktop.Accounts.User SetSession s teraoctet; systemctl restart gdm"); time.sleep(30)
    if "OUI" not in vm.sh("pgrep -u user -x teraoctet-burea >/dev/null && echo O''UI"):
        vm.touches("ret"); time.sleep(3); vm.ecrit("soleil"); vm.touches("ret"); time.sleep(20)


def vivant(quand):
    """Notre bureau tourne encore ? Sans lui, GNOME revient et la suite ne veut plus rien dire."""
    if "ICI" not in vm.sh("pgrep -u user -x teraoctet-burea >/dev/null && echo I''CI"):
        note(f"NOTRE BUREAU EST TOMBE : {quand}", vm.sh("journalctl -b --no-pager -o cat | grep -E 'teraoctet-burea|panicked|earlyoom|oom' | tail -30"))
        sys.exit(f"notre bureau est tombe : {quand} ; rates avant : {rates}")


ram = lambda titre: note(titre, "\n".join(re.findall(r"(?:RAM \S+ \d+ Mo|UTILISEE \d+ Mo)", vm.sh(RAM, 60))))
ram("GNOME")
if GREFFE:
    note("ce que pesent le partage et l'enregistrement", vm.sh("apt-get update -qq; LANG=C apt-get install --assume-no --no-install-recommends xdg-desktop-portal-wlr wf-recorder | grep -E 'newly|space|Need'", 120))
    note("ce que peserait le lecteur d'ecran", vm.sh("LANG=C apt-get install --assume-no --no-install-recommends orca speech-dispatcher speech-dispatcher-espeak-ng | grep -E 'newly|space|Need|^  '", 120))
vm.sh(POSER, 240)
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

# Les reglages rapides, avec un vrai faux Wi-Fi, une fausse batterie et un faux eclairage.
FAUX = ("modprobe mac80211_hwsim radios=2; sleep 5; nmcli -t dev wifi hotspot ifname wlan0 ssid Livebox password tresordunord; for i in 1 2 3 4; do sleep 6; nmcli dev wifi rescan ifname wlan1; sleep 3; nmcli -t dev wifi connect Livebox password tresordunord ifname wlan1 && break; done; "
        "mkdir -p /tmp/bat/BAT0 /tmp/lum/faux; cd /tmp/bat/BAT0; echo Battery > type; echo 82 > capacity; echo Discharging > status; cd /tmp/lum/faux; echo 60 > brightness; echo 100 > max_brightness; "
        "mount --bind /tmp/bat /sys/class/power_supply; mount --bind /tmp/lum /sys/class/backlight; cd /; udevadm trigger -s net; sleep 2")
VOLUME = "wpctl get-volume @DEFAULT_AUDIO_SINK@"
exige("faux materiel", vm.sh(FAUX, 120), "successfully activated")
time.sleep(2); vm.capture("d0-capsule")
bouton = lambda bas: vm.qmp("input-send-event", events=[{"type": "btn", "data": {"down": bas, "button": "left"}}])
vm.souris(1870, 16); time.sleep(.5); bouton(True); vm.film("d1-ouvre", 24, 4); bouton(False); vm.souris(1200, 700); time.sleep(1); vm.capture("d1-panneau")
vm.clic(1740, 284); time.sleep(1)
exige("volume a la souris", vm.user(VOLUME), "Volume: 0.5")
vm.clic(1566, 284); time.sleep(1); vm.capture("d2-muet")
exige("couper le son", vm.user(VOLUME), "[MUTED]")
vm.touches("volumeup"); time.sleep(1)
exige("la touche + remet le son", vm.user(VOLUME), "Volume: 0.55")
vm.clic(1586, 90); time.sleep(4); vm.capture("d3-wifi-coupe")
exige("couper le Wi-Fi", vm.sh("nmcli radio wifi"), "disabled")
vm.clic(1586, 90); time.sleep(12); vm.capture("d3-wifi-revenu")
exige("remettre le Wi-Fi", vm.sh("nmcli radio wifi"), "enabled")
vm.touches("esc"); time.sleep(1); vm.capture("d4-ferme")
vm.touches("volumedown"); time.sleep(.6); vm.capture("d5-indicateur"); time.sleep(2.5); vm.capture("d5-indicateur-parti")
exige("la touche -", vm.user(VOLUME), "Volume: 0.50")
vm.sh("echo 9 > /tmp/bat/BAT0/capacity; udevadm trigger -s net"); vm.user("gsettings set org.gnome.desktop.interface color-scheme prefer-dark")
time.sleep(1); vm.clic(1870, 16); time.sleep(2); vm.capture("d6-sombre")
vm.user("gsettings set org.gnome.desktop.interface color-scheme default"); time.sleep(3)
vm.clic(1640, 160); time.sleep(9); vm.capture("d7-parametres"); vm.clic(47, 61); time.sleep(1)
# Les notifications : la banniere, son bouton, la liste, le silence.
DIT = "gdbus call --session --dest org.freedesktop.Notifications --object-path /org/freedesktop/Notifications --method org.freedesktop.Notifications."


def dit(titre, corps="", actions="[]", appli="org.teraoctet.Photos", plus=""):
    options = "{'desktop-entry': <'%s'>%s}" % (appli, plus)
    return vm.user(DIT + f"""Notify Essai 0 '' '{titre}' '{corps}' "{actions}" "{options}" -- -1""")


def banniere(nom):
    vm.capture(nom)
    return f"banniere {min(Image.open(SORTIE / f'{nom}.png').convert('RGB').getpixel((1700, 48))) > 235}"


exige("c'est nous qui affichons", vm.user(DIT + "GetServerInformation"), "Teraoctet")
vm.lancer("--unit=ecoute sh -c 'gdbus monitor --session --dest org.freedesktop.Notifications > /tmp/ecoute'"); time.sleep(2)
vm.lancer(f"""sh -c 'sleep 2; {DIT}Notify Essai 0 "" "Import terminé" "128 photos de ton téléphone ont été rangées dans ta bibliothèque." "[\\"voir\\", \\"Voir les photos\\", \\"tard\\", \\"Plus tard\\"]" "{{\\"desktop-entry\\": <\\"org.teraoctet.Photos\\">}}" -- -1'""")
vm.film("n1-arrive", 24, 5); exige("une banniere arrive", banniere("n1-banniere"), "banniere True")
vm.clic(1675, 139); time.sleep(1)
exige("son bouton repond a l'appli", vm.sh("cat /tmp/ecoute") + banniere("n2-repondu"), "ActionInvoked"); exige("puis elle s'en va", banniere("n2-repondu"), "banniere False")
exige("elle rend un numero", dit("Sauvegarde finie", "Tout est à jour"), "uint32"); time.sleep(1); exige("deuxieme banniere", banniere("n3-courte"), "banniere True")
vm.souris(1200, 700); time.sleep(6); exige("elle part toute seule", banniere("n3-partie"), "banniere False")
# Memoire pleine : le PC ferme une appli, et le dit. Le message d'earlyoom est imite.
vm.sh("runuser -u nobody -- dbus-send --system / net.nuetzlich.SystemNotifications.Notify string:earlyoom 'string:Low memory! Killing process 4242 gnome-text-edit'"); time.sleep(1.5)
exige("memoire pleine : on dit quelle appli est fermee", banniere("n3-memoire"), "banniere True"); vm.souris(1200, 700); time.sleep(7)
dit("Un titre vraiment très long pour voir comment il se coupe au bord", "Et un texte <b>sans fin</b> " + "qui continue encore " * 20, appli="inconnue"); time.sleep(1); vm.capture("n4-longue")
vm.souris(1600, 90); time.sleep(.3); bouton(True)
for x in range(1600, 1760, 16):
    vm.souris(x, 90); time.sleep(.02)
vm.capture("n5-poussee"); bouton(False); time.sleep(1); exige("poussee, elle part", banniere("n5-partie"), "banniere False")
vm.clic(1870, 16); time.sleep(1); vm.capture("n6-liste")
vm.clic(1750, 90); time.sleep(1); vm.capture("n7-silence"); exige("silence", vm.user("gsettings get org.gnome.desktop.notifications show-banners"), "false"); vm.touches("esc"); time.sleep(1)
dit("En silence", "Je ne me montre pas"); time.sleep(1); exige("en silence, rien ne s'affiche", banniere("n8-silence"), "banniere False")
dit("Urgent", "Batterie presque vide", plus=", 'urgency': <byte 2>"); time.sleep(1); exige("sauf si c'est urgent", banniere("n8-urgent"), "banniere True")
vm.clic(1870, 16); time.sleep(1); vm.clic(1750, 90); time.sleep(1); vm.capture("n9-liste-pleine")
vm.clic(1860, 338); time.sleep(1); vm.capture("n9-effacee"); vm.touches("esc"); time.sleep(1)
dit("Photos est là", "Clique pour ouvrir"); time.sleep(1); vm.clic(1700, 60); time.sleep(8); vm.capture("n10-ouvre-photos")
exige("cliquer ouvre l'appli", vm.sh("pgrep -af photos.py"), "photos"); vm.sh("pkill -f photos.py"); time.sleep(1); vm.capture("n10-fin")
note("ce que les applis ont entendu", vm.sh("cat /tmp/ecoute; pkill gdbus"))
exige("repos, apres les reglages rapides", vm.sh(REPOS, 60), "CPU-REPOS")
vm.sh("umount /sys/class/power_supply /sys/class/backlight; modprobe -r mac80211_hwsim");

# Une appli X11 : son serveur demarre avec elle, elle a nos boutons, et on l'etire par le bord.
X11 = "apt-get update -qq; apt-get install -y -qq --no-install-recommends x11-apps x11-utils 2>&1 | tail -1"


def feu(nom):
    """Le bouton rouge de la petite fenetre du milieu, pas celui d'une grande derriere elle."""
    vm.capture(nom); i = Image.open(SORTIE / f"{nom}.png").convert("RGB")
    return next(((x, y) for y in range(40, 980, 3) for x in range(700, 1200, 3) if max(abs(a - b) for a, b in zip(i.getpixel((x, y)), (255, 95, 87))) < 6), None)


SERVEUR = "pgrep -c Xwayland; for p in $(pgrep Xwayland) $(pgrep -f xwayland-satellit[e]); do awk '/^Pss:/{print \"PSS\", $2/1024, \"Mo\"}' /proc/$p/smaps_rollup; done"
vm.sh(X11, 200); note("X11, sans appli", vm.sh(SERVEUR))
vm.sh("pkill -f parametres.py"); time.sleep(2); vm.lancer("xcalc -geometry 420x520"); time.sleep(8); rouge_ = feu("x0-calc"); exige("une appli X11 a nos boutons", f"rouge {rouge_}" + vm.sh(SERVEUR), "rouge (")
if rouge_:
    x, y = rouge_[0] + 3, rouge_[1] + 5
    # Elle perd la main et la reprend : elle ne doit pas retrecir de la hauteur de sa barre a chaque fois.
    for _ in range(2):
        vm.clic(100, 700); time.sleep(.6); vm.clic(x + 200, y); time.sleep(.6)
    exige("elle garde sa taille", vm.user("sh -c 'for d in 0 1 2; do DISPLAY=:$d timeout 3 xwininfo -root -tree; done 2>/dev/null' | grep -i calc"), "420x520")
    vm.souris(x + 397, y + 200); time.sleep(.5); vm.capture("x1-bord"); bouton(True)
    for d in range(0, 201, 10):
        vm.souris(x + 397 + d, y + 200); time.sleep(.02)
    bouton(False); time.sleep(1); large = min(Image.open(SORTIE / "x1-bord.png").convert("RGB").getpixel((x + 560, y))) > 235; vm.capture("x1-etiree")
    exige("on l'etire par le bord", f"avant {large}, apres {min(Image.open(SORTIE / 'x1-etiree.png').convert('RGB').getpixel((x + 560, y))) > 235}", "avant False, apres True")
    vm.clic(x + 46, y); time.sleep(2); vm.capture("x2-agrandie"); vm.clic(27, 56); time.sleep(2)
exige("son bouton rouge la ferme", vm.sh("pgrep -x xcalc || echo FER''MEE"), "FERMEE")

def pose(nom, texte):
    for i in range(0, len(texte.encode()), 1500):
        vm.sh(f"echo '{base64.b64encode(texte.encode()[i:i + 1500]).decode()}' | base64 -d {'>>' if i else '>'} {nom}")


DEMANDE = """from gi.repository import Gio, GLib
b = Gio.bus_get_sync(Gio.BusType.SESSION); l = GLib.MainLoop()
def recu(*a):
    r, v = a[5].unpack(); print("REPONSE", r, v.get("uri", ""), file=open("/tmp/demande", "a")); l.quit()
b.signal_subscribe(None, "org.freedesktop.portal.Request", "Response", None, None, 0, recu)
b.call_sync("org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop", "org.freedesktop.portal.Screenshot", "Screenshot", GLib.Variant("(sa{sv})", ("", {})), None, 0, -1); l.run()
"""
OREILLE = """from gi.repository import Gio, GLib
b = Gio.bus_get_sync(Gio.BusType.SESSION)
def dit(t): print(t, file=open("/tmp/oreille.log", "a"))
def entend(*a): leve, etat, touche, lettre, code = a[5]; dit(f"TOUCHE {'leve' if leve else 'pose'} {chr(lettre) if lettre > 31 else hex(touche)}")
def appelle(quoi, v=None): b.call_sync("org.freedesktop.a11y.Manager", "/org/freedesktop/a11y/Manager", "org.freedesktop.a11y.KeyboardMonitor", quoi, v, None, 0, 5000, None)
b.signal_subscribe(None, "org.freedesktop.a11y.KeyboardMonitor", "KeyEvent", None, None, 0, entend)
try: appelle("WatchKeyboard"); dit("OUVERT A TOUS")
except GLib.Error as e: dit("REFUSE" if "AccessDenied" in e.message else e.message)
Gio.bus_own_name_on_connection(b, "org.gnome.Orca.KeyboardMonitor", 0, None, None)
def orca(): appelle("WatchKeyboard"); appelle("SetKeyGrabs", GLib.Variant("(aua(uu))", ([0xff63], []))); dit("ECOUTE")
GLib.timeout_add(500, orca); GLib.MainLoop().run()
"""
CHAMP = """import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gio, Gtk
def ouvre(a):
    f = Gtk.ApplicationWindow(application=a, title="Champ", default_width=700, default_height=560)
    b, e = Gtk.Box(orientation=1), Gtk.Entry(valign=2, vexpand=True, margin_start=40, margin_end=40, margin_bottom=20)
    e.connect("changed", lambda e: open("/tmp/mots", "w").write(e.get_text())); e.connect("activate", lambda e: open("/tmp/mots", "a").write(" VALIDE"))
    g = Gtk.GestureClick(button=0, propagation_phase=1); g.connect("pressed", lambda g, *_: print("BOUTON", g.get_current_button(), file=open("/tmp/boutons", "a"))); e.add_controller(g)
    b.append(Gtk.Label(label="En haut", margin_top=20)); b.append(e); f.set_child(b); f.add_action(Gio.PropertyAction.new("plein", f, "fullscreened")); a.set_accels_for_action("win.plein", ["F11"]); f.present(); e.grab_focus()
a = Gtk.Application(application_id="org.teraoctet.Champ"); a.connect("activate", ouvre); a.run()
"""
DESSIN = """import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gdk, Gtk
def ouvre(a):
    f = Gtk.ApplicationWindow(application=a, title="Dessin", default_width=700, default_height=560); z = Gtk.DrawingArea(); g = Gtk.GestureStylus(); points = []
    def note(quoi):
        def suit(_, x, y):
            _, force = g.get_axis(Gdk.AxisUse.PRESSURE); points.append((x, y, force)); print(quoi, f"{x:.0f} {y:.0f} {force:.2f}", file=open("/tmp/trait", "a")); z.queue_draw()
        g.connect(quoi, suit)
    def dessine(_, c, l, h):
        for (x, y, _), (u, v, force) in zip(points, points[1:]):
            c.set_line_width(1 + 16 * force); c.set_line_cap(1); c.move_to(x, y); c.line_to(u, v); c.stroke()
    [note(q) for q in ("down", "motion", "up")]; z.set_draw_func(dessine); z.add_controller(g); f.set_child(z); f.present()
a = Gtk.Application(application_id="org.teraoctet.Dessin"); a.connect("activate", ouvre); a.run()
"""
GLISSE = """import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gdk, GObject, Gtk
def ouvre(a):
    f = Gtk.ApplicationWindow(application=a, title="Glisse", default_width=700, default_height=400); b = Gtk.Box(homogeneous=True); c = Gtk.CssProvider(); c.load_from_string(".pris{background:#ff00c8}.la{background:#00c8ff}")
    Gtk.StyleContext.add_provider_for_display(f.get_display(), c, 800); pris = Gtk.Label(label="Prends", halign=3, valign=3, width_request=90, height_request=90, css_classes=["pris"]); la = Gtk.Label(label="Pose", css_classes=["la"])
    s = Gtk.DragSource(); s.connect("prepare", lambda s, x, y: (s.set_icon(Gtk.WidgetPaintable(widget=pris), int(x), int(y)), Gdk.ContentProvider.new_for_value(GObject.Value(str, "bonjour")))[1]); pris.add_controller(s)
    d = Gtk.DropTarget.new(str, Gdk.DragAction.COPY); d.connect("drop", lambda d, v, x, y: print(v, file=open("/tmp/pose", "w")) or True); la.add_controller(d); b.append(pris); b.append(la); f.set_child(b); f.present()
a = Gtk.Application(application_id="org.teraoctet.Glisse"); a.connect("activate", ouvre); a.run()
"""
COLLE = """import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk
def ouvre(a):
    f = Gtk.ApplicationWindow(application=a, title="Colle", default_width=700, default_height=560); i = Gtk.Picture(); f.set_child(i); f.present()
    def lue(p, r):
        t = p.read_texture_finish(r); i.set_paintable(t); print(f"collee {t.get_width()} x {t.get_height()}", file=open("/tmp/collee", "w"))
    f.connect("notify::is-active", lambda *_: f.is_active() and f.get_clipboard().read_texture_async(None, lue))
a = Gtk.Application(application_id="org.teraoctet.Colle"); a.connect("activate", ouvre); a.run()
"""

X = {n: 627 + 65 * i for i, n in enumerate(("fichiers", "navigateur", "boutique", "photos", "notes", "calculatrice", "console", "parametres"))} | {"applis": 1228}
clic = lambda n: (vm.clic(X[n], 1024), vm.souris(300, 600))


def point(nom, x, y):
    vm.capture(nom)
    return Image.open(SORTIE / f"{nom}.png").convert("RGB").getpixel((x, y))


# Le panneau des applis : a la souris, avec la touche Super, au clavier. Et le dock, qui suit les applis ouvertes.
panneau = lambda nom: f"panneau {min(point(nom, 960, 900)) > 235}"
rouge = lambda nom: (lambda p: f"rouge {p[0] - p[2] > 80}")(point(nom, 1160, 1024))  # l'icone de Documents, apres celles qu'on garde
FICHE = "/usr/local/share/applications/zebre.desktop"
vm.souris(X["photos"], 1024); time.sleep(1); exige("le nom de l'appli sous la souris", f"nom {min(point('h0-survol', X['photos'] - 28, 954)) > 235}", "nom True")
vm.souris(X["applis"], 1024); time.sleep(.5); bouton(True); time.sleep(.1); bouton(False); vm.film("h1-ouvre", 20, 3)
exige("le panneau s'ouvre", panneau("h1-ouvert"), "panneau True"); exige("repos, panneau ouvert", vm.sh(REPOS, 60), "CPU-REPOS")
vm.touches("esc"); vm.film("h2-ferme", 12, 2); exige("Echap le ferme", panneau("h2-ferme"), "panneau False")
vm.touches("meta_l"); time.sleep(1); exige("Super l'ouvre", panneau("h3-super"), "panneau True")
vm.ecrit("docu"); time.sleep(.5); vm.capture("h3-cherche"); vm.touches("ret"); time.sleep(.6); vm.capture("h3-attend"); vm.souris(300, 600); time.sleep(10)
exige("une appli hors du dock s'ouvre et y prend sa place", rouge("h4-documents") + vm.sh("pgrep -a papers"), "rouge True")
vm.sh("pkill -x papers"); time.sleep(2); exige("fermee, elle quitte le dock", rouge("h4-parti"), "rouge False")
vm.sh(f"mkdir -p /usr/local/share/applications; printf '[Desktop Entry]\\nType=Application\\nName=Z\\303\\250bre\\nExec=touch /tmp/zebre\\nIcon=firefox-esr\\n' > {FICHE}"); time.sleep(5)
vm.touches("meta_l"); time.sleep(1); vm.capture("h5-installee"); vm.ecrit("zebre"); time.sleep(.5); vm.capture("h5-zebre"); vm.touches("ret"); time.sleep(2)
exige("une appli installee arrive dans le panneau", vm.sh("test -e /tmp/zebre && echo LAN''CEE"), "LANCEE")
vm.sh(f"rm {FICHE} /tmp/zebre"); time.sleep(5); vm.touches("meta_l"); time.sleep(1); vm.ecrit("zebre"); time.sleep(.5); vm.capture("h6-aucune"); vm.touches("ret"); time.sleep(1)
exige("enlevee, elle n'y est plus", vm.sh("test -e /tmp/zebre || echo PAR''TIE"), "PARTIE")
vm.touches("meta_l"); time.sleep(1); exige("Super le referme", panneau("h6-ferme"), "panneau False")
vm.touches("meta_l", "a"); time.sleep(1); exige("Super avec une autre touche n'ouvre rien", panneau("h7-super-a"), "panneau False")
# Les menus, la barre, et toutes les fenetres.
menu_blanc = lambda nom, x, y: f"menu {min(point(nom, x, y)) > 235}"
FAVORIS = "gsettings get org.gnome.shell favorite-apps"
touche_ = lambda k, bas: vm.qmp("input-send-event", events=[{"type": "key", "data": {"down": bas, "key": {"type": "qcode", "data": k}}}])
sombre = lambda nom: f"voile {sum(point(nom, 60, 500)) < 330}"
vm.sh("pkill -f parametres.py; pkill xcalc"); time.sleep(2); vm.capture("j0-vide")
vm.souris(26, 17); time.sleep(.3); bouton(True); time.sleep(.05); bouton(False); vm.film("j1-ouvre", 16, 3); exige("le T ouvre son menu", menu_blanc("j1-menu", 226, 100), "menu True")
vm.touches("esc"); time.sleep(1); exige("Echap le ferme aussi", menu_blanc("j1-ferme", 226, 100), "menu False")
vm.clic(26, 17); time.sleep(1); vm.clic(100, 103); time.sleep(8); vm.capture("j1-parametres"); exige("il ouvre Parametres", vm.sh("pgrep -af parametres.p[y]") + menu_blanc("j1-parti", 226, 100), "parametres.py"); vm.sh("pkill -f parametres.py"); time.sleep(1.5)
gardees = vm.user(FAVORIS); gardees = re.findall(r"\['.*?'\]", gardees)[-1]
vm.clic(X["notes"], 1024, "right"); time.sleep(1); exige("le bouton droit ouvre le menu d'une icone", menu_blanc("j2-icone", X["notes"] + 105, 940), "menu True")
vm.touches("up"); time.sleep(.3); vm.capture("j2-choix"); vm.touches("ret"); time.sleep(2); vm.capture("j2-retiree"); exige("retirer du dock", "avant " + gardees + " apres " + ("ENCORE" if "TextEditor" in re.findall(r"\['.*?'\]", vm.user(FAVORIS))[-1] else "RETIREE"), "RETIREE")
vm.user(f'gsettings set org.gnome.shell favorite-apps "{gardees}"'); time.sleep(3); vm.capture("j2-remise")
# Une appli qui demande a voir l'ecran, comme un navigateur en visio, et qui garde ce qu'elle voit.
VOIR = """import glob, subprocess, time
from gi.repository import Gio, GLib
P = "org.freedesktop.portal."; bus = Gio.bus_get_sync(Gio.BusType.SESSION); moi = bus.get_unique_name()[1:].replace(".", "_"); fait = []; S = lambda t: GLib.Variant("s", t)
def demande(methode, forme, args, options, suite):
    fait.append(methode); jeton = f"t{len(fait)}"
    def reponse(*a):
        code, r = a[5].unpack(); print(methode, code, r, flush=True); suite(r) if code == 0 else boucle.quit()
    bus.signal_subscribe(P + "Desktop", P + "Request", "Response", f"/org/freedesktop/portal/desktop/request/{moi}/{jeton}", None, 0, reponse)
    bus.call_sync(P + "Desktop", "/org/freedesktop/portal/desktop", P + "ScreenCast", methode, GLib.Variant(forme, (*args, {"handle_token": S(jeton), **options})), None, 0, -1, None)
def cree(r):
    s = r["session_handle"]; demande("SelectSources", "(oa{sv})", (s,), {"types": GLib.Variant("u", 1), "cursor_mode": GLib.Variant("u", 2)}, lambda _: demande("Start", "(osa{sv})", (s, ""), {}, voit))
def voit(r):
    # Le portail de Debian commence parfois par une image vide, datee de zero : GStreamer attend alors des minutes. On le relance.
    lance = lambda: subprocess.Popen(f"exec gst-launch-1.0 pipewiresrc path={r['streams'][0][0]} ! videoconvert ! pngenc compression-level=1 ! multifilesink location=/tmp/vue-%03d.png max-files=2", shell=True, stderr=subprocess.PIPE, text=True)
    p = lance(); time.sleep(4)
    if len(glob.glob("/tmp/vue-*")) < 2:
        print("RELANCE", flush=True); p.kill(); p = lance()
    print("FI" + "NI", p.communicate()[1][-600:], p.returncode, flush=True); boucle.quit()
boucle = GLib.MainLoop(); demande("CreateSession", "(a{sv})", (), {"session_handle_token": S("s")}, cree); boucle.run()
"""
# Deplacer une icone : les autres lui font de la place, et le bureau d'avant la retrouve au meme endroit.
def glisse(x1, y1, x2, y2, nom):
    vm.souris(x1, y1); time.sleep(.3); bouton(True); time.sleep(.2)
    for i in range(1, 25):
        vm.souris(x1 + (x2 - x1) * i / 24, y1 + (y2 - y1) * i / 24); time.sleep(.016)
    time.sleep(.8); vm.capture(nom); bouton(False); time.sleep(1.5)


glisse(X["calculatrice"], 1024, X["photos"], 1010, "j2-tiree"); vm.capture("j2-deplacee")
rangs = [i for i, n in enumerate(re.findall(r"\[.*?\]", vm.user(FAVORIS))[-1].split(", ")) if "alcul" in n]
exige("une icone deplacee garde sa place", f"rang {rangs}", "rang [3]"); exige("sans ouvrir l'appli", vm.sh("pgrep -f gnome-calculato[r] || echo FER''MEE"), "FERMEE")
vm.user(f'gsettings set org.gnome.shell favorite-apps "{gardees}"'); time.sleep(3)
vm.clic(300, 600, "right"); time.sleep(1); exige("le menu du fond d'ecran", menu_blanc("j3-fond", 300 + 222, 660), "menu True")
vm.clic(1500, 500); time.sleep(1); exige("un clic a cote le ferme", menu_blanc("j3-ferme", 300 + 222, 660), "menu False")
clic("notes"); time.sleep(8); clic("console"); time.sleep(8); vm.capture("j4-deux"); exige("deux fenetres", sombre("j4-deux"), "voile False")
vm.souris(300, 600); touche_("alt", True); time.sleep(.1); vm.touches("tab"); vm.film("j5-alt-tab", 16, 3); vm.capture("j5-tenu"); exige("Alt+Tab montre toutes les fenetres", sombre("j5-tenu"), "voile True")
touche_("alt", False); time.sleep(1.5); vm.capture("j5-lache"); exige("lacher Alt choisit", sombre("j5-lache"), "voile False")
touche_("alt", True); time.sleep(.1); vm.touches("tab"); time.sleep(.1); touche_("alt", False); time.sleep(1.5); vm.ecrit("top"); vm.touches("ret"); time.sleep(2); vm.capture("j6-console")
exige("Alt+Tab revient a la fenetre d'avant, et le clavier avec", vm.sh("pgrep -x top && echo TA''PE"), "TAPE"); vm.touches("a")
vm.clic(300, 600, "right"); time.sleep(1); vm.clic(400, 703); time.sleep(1.5); vm.capture("j7-toutes"); exige("Toutes les fenetres, par le menu du fond", sombre("j7-toutes"), "voile True")
exige("repos, toutes les fenetres", vm.sh(REPOS, 60), "CPU-REPOS"); vm.touches("esc"); time.sleep(1.5); exige("Echap les remet a leur place", sombre("j7-fini") + f", pareil {max(v for c in ImageChops.difference(*(Image.open(SORTIE / f'{n}.png').convert('RGB').crop((500, 150, 1400, 940)).resize((90, 79)) for n in ('j6-console', 'j7-fini'))).getextrema() for v in c)}", "voile False")
i = Image.open(SORTIE / "j7-fini.png").convert("RGB"); vert = next(((x, y) for y in range(40, 980, 2) for x in range(100, 1800, 2) if max(abs(a - b) for a, b in zip(i.getpixel((x, y)), (40, 201, 64))) < 6), (0, 0)); note("le bouton vert", str(vert))
vm.clic(vert[0] + 3, vert[1] + 3); time.sleep(2.5); vm.souris(300, 600); time.sleep(.5); vm.capture("j8-agrandie"); exige("agrandie, la barre devient blanche", f"barre {min(point('j8-agrandie', 600, 5)) > 235}", "barre True")
vm.sh("pkill -f gnome-text-edito[r]; pkill -x kgx"); time.sleep(3); vm.capture("j9-vide"); exige("plus rien d'agrandi, elle redevient transparente", f"barre {min(point('j9-vide', 600, 5)) > 235}", "barre False")
# Le pave tactile, un faux : toucher pour cliquer, trois doigts pour voir les fenetres. Puis une souris de gaucher.
pave = lambda ordre: (vm.sh(f"echo {ordre} > /tmp/pave"), time.sleep(2)); pose("/tmp/pave.py", open("tests/pave.py").read()); vm.user("gsettings set org.gnome.desktop.peripherals.touchpad tap-to-click true")
note("le pave tactile", vm.sh("systemd-run -q -u pave python3 /tmp/pave.py; sleep 5; journalctl -u pave --no-pager -o cat | tail -5") + vm.user("gsettings list-recursively org.gnome.desktop.peripherals.touchpad"))
vm.souris(26, 17); time.sleep(1); pave("touche"); exige("toucher le pave clique", menu_blanc("w2-touche", 226, 100), "menu True"); vm.touches("esc"); time.sleep(1); vm.souris(300, 600)
note("le meme geste, vu par libinput", vm.sh("(timeout 6 libinput debug-events --enable-tap > /tmp/li.txt 2>&1 &); sleep 3; echo touche > /tmp/pave; sleep 4; grep -v ABSOLUTE /tmp/li.txt | tail -14; journalctl -u pave --no-pager -o cat | tail -4"))
clic("console"); time.sleep(8); vm.souris(300, 600); pave("doigts 3 0 -35"); exige("trois doigts vers le haut montrent les fenetres", sombre("w3-haut"), "voile True")
pave("doigts 3 0 35"); exige("vers le bas, elles reviennent", sombre("w3-bas"), "voile False"); note("le pave a dit", vm.sh("systemctl stop pave; journalctl -u pave --no-pager -o cat | tail -5; pkill -x kgx"))
vm.user("gsettings set org.gnome.desktop.peripherals.mouse left-handed true"); time.sleep(3); vm.clic(300, 600); time.sleep(1); exige("une souris de gaucher", menu_blanc("w4-gaucher", 300 + 222, 660), "menu True")
vm.user("gsettings set org.gnome.desktop.peripherals.mouse left-handed false"); time.sleep(3); vm.touches("esc"); time.sleep(1)
# Une fenetre contre un bord de l'ecran, a la souris puis au clavier.
def coins(nom):
    """Ce que la fenetre blanche couvre : en bas a gauche, au milieu, en bas a droite."""
    vm.capture(nom); i = Image.open(SORTIE / f"{nom}.png").convert("RGB"); return " ".join("oui" if min(i.getpixel(p)) > 230 else "non" for p in ((60, 900), (960, 500), (1860, 900)))


pose("/tmp/champ.py", CHAMP); vm.lancer("python3 /tmp/champ.py"); time.sleep(8); vm.souris(300, 600); vm.capture("w5-champ"); i = Image.open(SORTIE / "w5-champ.png").convert("RGB")
vert = next(((x, y) for y in range(40, 980, 2) for x in range(100, 1800, 2) if max(abs(a - b) for a, b in zip(i.getpixel((x, y)), (40, 201, 64))) < 6), (0, 0))
glisse(vert[0] + 120, vert[1] + 3, 2, 500, "w5-apercu"); exige("sa future place se montre", f"change {sum(abs(a - b) for a, b in zip(i.getpixel((500, 930)), Image.open(SORTIE / 'w5-apercu.png').convert('RGB').getpixel((500, 930)))) > 30}", "change True")
exige("lachee a gauche, elle prend la moitie", coins("w5-gauche"), "oui non non"); vm.touches("meta_l", "right"); time.sleep(2); exige("Super+droite", coins("w5-droite"), "non non oui")
vm.touches("meta_l", "up"); time.sleep(2); exige("Super+haut l'agrandit", coins("w5-haut"), "oui oui oui")
avec = point("w5-barre", 26, 18); vm.touches("f11"); time.sleep(2); sans = point("w5-plein", 26, 18); vm.touches("f11"); time.sleep(2); exige("apres le plein ecran, elle est encore agrandie", f"la barre a ete cachee {avec != sans}, " + coins("w5-apres-plein"), "cachee True, oui oui oui"); vm.touches("meta_l", "down"); time.sleep(2); exige("Super+bas lui rend sa taille", coins("w5-bas"), "non oui non")
vm.touches("meta_l", "d"); time.sleep(2); exige("Super+D montre le bureau", coins("w5-bureau"), "non non non"); vm.touches("meta_l", "d"); time.sleep(2); exige("et la rend", coins("w5-revenue"), "non oui non")
vm.touches("alt", "f4"); time.sleep(3); exige("Alt+F4 la ferme", vm.sh("pgrep -f champ.p[y] || echo FER''MEE"), "FERMEE")
# La petite icone qu'une appli garde dans la barre : un clic, son menu, et elle s'en va avec l'appli.
SIGNE = """from gi.repository import Gio, GLib
V = GLib.Variant
arg = lambda t, sens="in": f'<arg type="{t}" direction="{sens}"/>'
XML = f'''<node><interface name="org.kde.StatusNotifierItem"><property name="Title" type="s" access="read"/><property name="Status" type="s" access="read"/><property name="IconPixmap" type="a(iiay)" access="read"/><property name="Menu" type="o" access="read"/><method name="Activate">{arg("i") * 2}</method></interface>
<interface name="com.canonical.dbusmenu"><method name="AboutToShow">{arg("i")}{arg("b", "out")}</method><method name="GetLayout">{arg("i") * 2}{arg("as")}{arg("u", "out")}{arg("(ia{sv}av)", "out")}</method><method name="Event">{arg("i")}{arg("s")}{arg("v")}{arg("u")}</method></interface></node>'''
couleur = [(255, 230, 30, 60)]
def dit(t): print(t, file=open("/tmp/signe.log", "a"))
def ligne(i, sous=(), **p): return V("(ia{sv}av)", (i, p, list(sous)))
def lit(con, qui, ou, interface, nom):
    return {"Title": V("s", "Signe"), "Status": V("s", "Active"), "Menu": V("o", "/Menu"), "IconPixmap": V("a(iiay)", [(22, 22, bytes(couleur[0]) * 484)])}[nom]
def appel(con, qui, ou, interface, nom, args, reponse):
    if nom == "Activate":
        dit("ACTIVE"); couleur[0] = (255, 20, 200, 60); con.emit_signal(None, "/StatusNotifierItem", "org.kde.StatusNotifierItem", "NewIcon", None)
    if nom == "Event" and args[1] == "clicked": dit(f"CHOISI {args[0]}")
    if nom == "AboutToShow": return reponse.return_value(V("(b)", (False,)))
    if nom == "GetLayout":
        lignes = [ligne(1, label=V("s", "_Ouvrir Signe")), ligne(2, type=V("s", "separator")), ligne(3, label=V("s", "Silencieux"), **{"toggle-state": V("i", 1)}), ligne(4, label=V("s", "Pas maintenant"), enabled=V("b", False)), ligne(5, [ligne(6, label=V("s", "Au fond"))], label=V("s", "Plus"))]
        return reponse.return_value(V("(u(ia{sv}av))", (1, (0, {}, lignes))))
    reponse.return_value(None)
con = Gio.bus_get_sync(Gio.BusType.SESSION)
un, deux = Gio.DBusNodeInfo.new_for_xml(XML).interfaces
con.register_object("/StatusNotifierItem", un, appel, lit, None); con.register_object("/Menu", deux, appel, None, None)
V_ = "org.kde.StatusNotifierWatcher"
con.call_sync(V_, "/StatusNotifierWatcher", V_, "RegisterStatusNotifierItem", V("(s)", ("/StatusNotifierItem",)), None, 0, -1, None); dit("INSCRITE")
GLib.MainLoop().run()
"""


def signe(nom, couleur):
    """Ou est cette couleur dans la barre."""
    vm.souris(900, 500); time.sleep(.4); vm.capture(nom); i = Image.open(SORTIE / f"{nom}.png").convert("RGB"); return next(((x, y) for x in range(1000, i.width) for y in range(6, 32) if max(abs(a - b) for a, b in zip(i.getpixel((x, y)), couleur)) < 12), None)


pose("/tmp/signe.py", SIGNE); vm.lancer("sh -c 'python3 /tmp/signe.py 2>>/tmp/signe.log'"); time.sleep(4); ou = signe("w6-signe", (230, 30, 60)); exige("la petite icone dans la barre", f"vue {bool(ou)}", "vue True"); ou = ou or (1600, 15)
vm.clic(ou[0] + 6, ou[1] + 6); time.sleep(1.5); exige("un clic la previent, elle change de couleur", f"prevenue {'ACTIVE' in vm.sh('cat /tmp/signe.log')}, verte {bool(signe('w6-verte', (20, 200, 60)))}", "prevenue True, verte True")
vm.souris(ou[0] + 6, ou[1] + 6); time.sleep(.3); vm.clic(ou[0] + 6, ou[1] + 6, "right"); time.sleep(1.5); vm.capture("w6-menu")
for t in ("down", "down", "down", "ret"): vm.touches(t); time.sleep(.3)
time.sleep(1); vm.capture("w6-sous"); vm.touches("down"); time.sleep(.3); vm.touches("ret"); time.sleep(1); exige("son menu, et le menu dedans", vm.sh("cat /tmp/signe.log"), "CHOISI 6")
vm.sh("pkill -f signe.p[y]"); time.sleep(1.5); exige("elle s'en va avec l'appli", f"vue {bool(signe('w6-partie', (20, 200, 60)))}", "vue False"); vivant("petites icones")
# Le fond d'ecran, le dock et les mouvements, choisis dans Parametres.
tera = lambda cle, v: (vm.user(f"gsettings set org.teraoctet {cle} {v}"), time.sleep(2))
FOND = "gsettings set org.gnome.desktop.background picture-uri file:///usr/share/backgrounds/teraoctet/"
avant = [sum(point("j9-vide", *p)) for p in ((60, 500), (598, 1040))]
vm.user(FOND + "nuit.jpg"); time.sleep(4); exige("le fond d'ecran choisi", f"change {abs(sum(point('p0-nuit', 60, 500)) - avant[0]) > 60}", "change True"); vm.user(FOND + "aube.jpg"); time.sleep(4)
tera("verre", "givre"); exige("un dock plus givre", f"plus clair {sum(point('p1-givre', 598, 1040)) > avant[1] + 60}", "plus clair True"); tera("verre", "cristal")
clic("notes"); time.sleep(8); tera("temoin", "socle"); vm.capture("p2-socle"); tera("temoin", "point"); vm.capture("p2-point"); tera("temoin", "barre"); vm.capture("p2-barre")
bas = [Image.open(SORTIE / f"p2-{n}.png").convert("RGB").crop((X["notes"] - 40, 990, X["notes"] + 40, 1066)).tobytes() for n in ("socle", "point", "barre")]; exige("trois temoins differents", str(len(set(bas))), "3")
tera("caractere", "rebond"); clic("notes"); vm.film("p3-rebond", 20, 4); clic("notes"); time.sleep(1.5); vm.user("gsettings set org.gnome.desktop.interface enable-animations false"); time.sleep(2)
clic("notes"); time.sleep(.3); vm.capture("p4-parti"); time.sleep(1); vm.capture("p4-apres"); exige("sans animations, tout arrive tout de suite", f"pareil {max(v for c in ImageChops.difference(*(Image.open(SORTIE / f'p4-{n}.png').convert('RGB').crop((300, 40, 1600, 900)).resize((130, 86)) for n in ('parti', 'apres'))).getextrema() for v in c) < 12}", "pareil True")
vm.user("gsettings set org.gnome.desktop.interface enable-animations true"); tera("caractere", "fluide"); vm.sh("pkill -f gnome-text-edito[r]"); time.sleep(2)
# « Confort des yeux ». La carte graphique d'essai ne sait pas changer ses couleurs : on verifie ce que le bureau lui demande.
C = "org.gnome.settings-daemon.plugins.color"; vm.user(f"gsettings set {C} night-light-schedule-from $(( ($(date +%-H) + 21) % 24 )).0"); vm.user(f"gsettings set {C} night-light-schedule-to $(( ($(date +%-H) + 4) % 24 )).0"); vm.user(f"gsettings set {C} night-light-enabled true"); time.sleep(3)
COULEUR = "journalctl -b --no-pager -o cat -t teraoctet-bureau | grep 'couleur de' | tail -1; "; exige("le soir, les couleurs se rechauffent", vm.sh(COULEUR + f"echo VOULUE $(runuser -u user -- gsettings get {C} night-light-temperature)"), "2700 K")
vm.user(f"gsettings set {C} night-light-enabled false"); time.sleep(3); exige("puis reviennent", vm.sh(COULEUR + "true"), "6500 K")
# La capture d'ecran : par le menu T, en tracant une zone ; puis au clavier. Elle est dans Images, et prete a coller.
PHOTOS = """python3 -c 'import glob,os,struct; [print("taille", *struct.unpack(">II", open(f, "rb").read(24)[16:])) for f in sorted(glob.glob("/home/user/*/Capt*/*.png"), key=os.path.getmtime)]'"""
vivant("captures"); vm.clic(26, 17); time.sleep(1); vm.clic(100, 188); time.sleep(1.5); vm.capture("q0-choix"); exige("l'ecran se fige pour choisir", sombre("q0-choix"), "voile True")
vm.touches("esc"); time.sleep(1); exige("Echap y renonce", sombre("q0-ferme"), "voile False"); clic("console"); time.sleep(7)
vm.touches("print"); time.sleep(1.5); glisse(700, 300, 1100, 600, "q1-trace"); vm.capture("q1-prise"); time.sleep(3); vm.capture("q1-dit"); exige("la zone tracee", vm.sh(PHOTOS), "taille 400 300")
vm.touches("shift", "print"); time.sleep(4); exige("tout l'ecran", vm.sh(PHOTOS), "taille 1920 1080"); vm.touches("alt", "print"); time.sleep(4); vm.capture("q2-fenetre"); note("la fenetre", vm.sh(PHOTOS + "; ls /home/user/*/Capt*"))
vm.sh("pkill -x kgx"); time.sleep(2); pose("/tmp/colle.py", COLLE); vm.lancer("python3 /tmp/colle.py"); time.sleep(8); vm.capture("q3-collee"); exige("on peut la coller", vm.sh("cat /tmp/collee; pkill -f colle.py"), "collee "); time.sleep(2)
# Une appli demande une capture : elle n'a que ce qu'on lui choisit, ou rien.
pose("/tmp/demande.py", DEMANDE); vm.lancer("python3 /tmp/demande.py"); time.sleep(4); vm.capture("q6-demande"); exige("une appli qui demande une capture ouvre notre choix", sombre("q6-demande"), "voile True")
vm.touches("ret"); time.sleep(4); exige("elle recoit l'image choisie", vm.sh("cat /tmp/demande; ls -d \"$(python3 -c 'import urllib.parse as u; print(u.unquote(open(\"/tmp/demande\").read().split()[2][7:]))')\""), "REPONSE 0 file:///home/user/"); vm.lancer("python3 /tmp/demande.py"); time.sleep(4)
vm.touches("esc"); time.sleep(2); exige("ou un refus", vm.sh("cat /tmp/demande"), "REPONSE 1"); vm.capture("q6-fin")
# Le partage : personne ne voit l'ecran sans notre accord, et une pastille le dit tant que cela dure.


def cherche(nom, couleur, x0, y0, x1, y1):
    """Un point au milieu de ce qui a cette couleur."""
    i = Image.open(SORTIE / f"{nom}.png").convert("RGB")
    p = [(x, y) for y in range(y0, y1) for x in range(x0, x1) if max(abs(a - b) for a, b in zip(i.getpixel((x, y)), couleur)) < 5]
    if len(p) < 61:
        return 4, 540
    y = p[len(p) // 2][1]; rang = [x for x, h in p if h == y]
    return rang[len(rang) // 2], y


def pareils(titre, fichier, nom, x0, y0):
    """L'image faite dans la machine montre la meme chose que l'ecran, a partir de ce coin."""
    points = [(x0 + x, y0 + y) for x, y in ((90, 380), (250, 60), (300, 200), (420, 330), (560, 120))]
    lu = vm.sh(f"""python3 -c 'import sys; from gi.repository import GdkPixbuf as G; i = G.Pixbuf.new_from_file(sys.argv[1]); o, n, r = i.get_pixels(), i.get_n_channels(), i.get_rowstride(); print("POINTS", [list(o[y * r + x * n:][:3]) for x, y in {[(x - x0, y - y0) for x, y in points]}])' {fichier}""")
    vus, vrais = re.findall(r"\[(\d+), (\d+), (\d+)\]", lu.split("POINTS")[-1]), [Image.open(SORTIE / f"{nom}.png").convert("RGB").getpixel(p) for p in points]
    ecart = max((abs(int(a) - b) for v, r in zip(vus, vrais) for a, b in zip(v, r)), default=999)
    exige(titre, f"{vus} {vrais} ecart {ecart} " + ("PAREIL" if len(vus) == 5 and ecart < 20 else "AUTRE"), "PAREIL")


BLEU, ROUGE, DIT = (0x1b, 0x66, 0xf5), (0xd8, 0x34, 0x2b), "journalctl -b --no-pager -o cat -t teraoctet-bureau | grep -E 'film|partage|capture' | tail -12"
exige("une appli ordinaire ne peut pas copier l'ecran", vm.user("sh -c 'WAYLAND_DISPLAY=$(ls /run/user/1000 | grep -x \"wayland-[0-9]*\" | tail -1) wayland-info > /tmp/protocoles'; grep -q wl_compositor /tmp/protocoles && ! grep -q screencopy /tmp/protocoles && echo INTER''DIT"), "INTERDIT")
pose("/tmp/voir.py", VOIR); vm.lancer("sh -c 'python3 /tmp/voir.py > /tmp/voir.txt 2>&1'"); time.sleep(8); vm.capture("q4-accord"); note("avant l'accord", vm.sh("cat /tmp/voir.txt; ls /tmp/vue-*"))
vm.clic(*cherche("q4-accord", BLEU, 500, 300, 1420, 850)); time.sleep(9); glisse(600, 500, 900, 600, "q4-glisse"); time.sleep(3); vm.capture("q4-partage")
exige("l'appli voit l'ecran", vm.sh("""cat /tmp/voir.txt; python3 -c 'import glob,struct; [print("VUE", *struct.unpack(">II", open(f, "rb").read(24)[16:])) for f in glob.glob("/tmp/vue-*.png")]'"""), "VUE 1920 1080"); pareils("elle voit vraiment l'ecran", "$(ls /tmp/vue-*.png | tail -1)", "q4-partage", 0, 0)
# L'appli se fige : elle ne demande plus d'image, mais elle peut encore voir l'ecran. La pastille reste, et arrete tout.
vm.sh("pkill -STOP gst-launch"); glisse(600, 500, 900, 600, "q4-glisse2"); glisse(900, 600, 600, 500, "q4-glisse2"); time.sleep(4); vm.capture("q4-fige")
tics = [int(re.findall(r"TICS=(\d+)", vm.sh("sleep 3; set -- $(cut -d' ' -f14,15 /proc/$(pgrep -of libexec/xdg-desktop-portal-wlr)/stat); echo TICS=$(($1+$2))"))[-1]) for _ in range(2)]
exige("et personne ne s'emballe en attendant", f"{tics[1] - tics[0]} centiemes en 3 s, calme {tics[1] - tics[0] < 30}", "calme True")
pastille = cherche("q4-fige", BLEU, 60, 6, 700, 28); exige("la pastille reste si l'appli se fige", f"pastille {pastille != (4, 540)}", "pastille True")
vm.clic(*pastille); time.sleep(5); vm.capture("q4-arrete"); exige("on l'arrete d'un clic", vm.sh("cat /tmp/voir.txt; pkill -f voir.py; pkill -KILL gst-launch; " + DIT), "partage arr"); exige("et la pastille s'en va", f"pastille {cherche('q4-arrete', BLEU, 60, 6, 700, 28) != (4, 540)}", "pastille False")
vm.sh("rm -f /tmp/vue-*; systemctl --user -M user@ --no-pager status xdg-desktop-portal-wlr | tail -5")
# Refuser : l'appli n'a rien.
vm.lancer("sh -c 'python3 /tmp/voir.py > /tmp/voir2.txt 2>&1'"); time.sleep(7); vm.touches("esc"); time.sleep(3); exige("on peut refuser", vm.sh("grep -c 'Start 0' /tmp/voir2.txt || echo REF''USE; cat /tmp/voir2.txt; ls /tmp/vue-*; pkill -f voir.py"), "REFUSE")
# L'enregistrement : la meme zone, en video.
vm.touches("print"); time.sleep(1.5); vm.clic(797, 1024); time.sleep(1); vm.capture("q5-video"); glisse(500, 300, 1100, 700, "q5-trace"); time.sleep(4); vm.capture("q5-filme"); glisse(600, 500, 1000, 600, "q5-bouge"); time.sleep(3)
vm.clic(*cherche("q5-filme", ROUGE, 60, 6, 700, 28)); time.sleep(5); vm.capture("q5-fini"); FILM = "F=$(ls /home/user/*/Enreg*/*.mp4 | tail -1); ls -l \"$F\"; gst-discoverer-1.0 \"$F\" | grep -E 'Duration|Width|Height|audio|video'; "
exige("la video", vm.sh(FILM + DIT, 60), "Width: 600"); exige("l'enregistreur est parti", vm.sh("pgrep -a wf-recorder || echo PAR''TI"), "PARTI")
vm.sh("gst-launch-1.0 -q filesrc location=\"$(ls /home/user/*/Enreg*/*.mp4 | tail -1)\" ! decodebin ! videoconvert ! pngenc snapshot=true ! filesink location=/tmp/film.png", 60); pareils("la video montre la zone", "/tmp/film.png", "q5-filme", 500, 300)
# La loupe : tout grandit autour de la souris. Puis une fleche plus grande.
vm.lancer("gnome-text-editor"); time.sleep(8); vm.souris(480, 270); time.sleep(1); vm.capture("w0-normal"); vm.user("gsettings set org.gnome.desktop.a11y.applications screen-magnifier-enabled true"); time.sleep(3); vm.capture("w0-loupe")
def ecart(net, grossi):
    """Le meme morceau de l'ecran, grossi deux fois : ce qui les separe, en moyenne."""
    a, b = (Image.open(SORTIE / f"{n}.png").convert("L") for n in (net, grossi))
    d = ImageChops.difference(a.crop((240, 135, 1200, 675)).resize((1920, 1080), Image.BILINEAR), b).histogram()
    return sum(i * n for i, n in enumerate(d)) / sum(d)


e = ecart("w0-normal", "w0-loupe"); exige("la loupe grossit autour de la souris", f"ecart {e:.1f} {'JUSTE' if e < 5 else 'FAUX'}", "JUSTE")
vm.touches("meta_l", "alt", "8"); time.sleep(2); vm.capture("w0-eteinte"); exige("Super+Alt+8 l'eteint", vm.user("gsettings get org.gnome.desktop.a11y.applications screen-magnifier-enabled"), "false")
vm.sh("pkill nautilus"); time.sleep(1); vm.touches("meta_l", "1"); time.sleep(6); exige("Super+1 ouvre la premiere appli du dock", vm.sh("pgrep -u user -a nautilus || echo RI''EN"), "nautilus"); vm.capture("w0-super1"); vm.sh("pkill nautilus"); time.sleep(1)
# Le lecteur d'ecran.
vm.touches("meta_l", "alt", "s"); time.sleep(20); exige("Super+Alt+S allume le lecteur d'ecran", vm.sh("pgrep -u user -x orca >/dev/null && echo ALLU''ME; pgrep -a speech; journalctl -b --no-pager -o cat | grep -i -E 'orca|speech' | tail -12; ps -C orca -o rss="), "ALLUME")
# Nos menus, qu'Orca ne voit pas : dits par la meme voix. On note ce qui part vers elle.
pose("/usr/local/bin/spd-say", '#!/bin/sh\nfor m; do :; done; echo "$m" >> /tmp/voix; exec /usr/bin/spd-say "$@"\n'); vm.sh("chmod 755 /usr/local/bin/spd-say; touch /tmp/voix; chmod 666 /tmp/voix")
dit = lambda: (time.sleep(1), vm.sh("tail -1 /tmp/voix"))[1]

def jusqu_a(mot, *touches):
    for _ in range(16):
        if mot in dit():
            return mot
        vm.touches(*touches)
    return "PAS TROUVE"

vm.touches("meta_l", "s"); note("la premiere case", dit()); vm.capture("w8-rapides")
exige("Tab va jusqu'a Silence", jusqu_a("Silence, d", "tab"), "Silence"); vm.capture("w8-silence"); vm.touches("ret"); exige("Entree l'active", dit(), "Silence, activ"); vm.touches("spc"); exige("Espace le coupe", dit(), "Silence, d")
vm.touches("down"); bas = dit(); vm.touches("up"); haut = dit(); exige("les fleches descendent et remontent", f"{bas} {haut} {'Silence' not in bas and 'Silence' in haut}", "True"); vm.capture("w8-fleches")
exige("le volume", jusqu_a("Volume", "tab"), "Volume"); vm.touches("left"); note("un cran de moins", dit()); vm.capture("w8-volume")
exige("Eteindre", jusqu_a("teindre", "tab"), "teindre"); vm.touches("ret"); exige("son menu", dit(), "Menu"); vm.touches("ret"); time.sleep(1); exige("Entree sans choix ne fait rien", dit(), "Menu")
exige("jusqu'a Annuler", jusqu_a("Annuler", "right"), "Annuler"); vm.capture("w8-eteindre"); vm.touches("ret"); time.sleep(1)
vm.touches("meta_l"); exige("le panneau des applis", dit(), "Applications"); vm.ecrit("calc"); exige("ce qu'on cherche", dit(), "Calculatrice"); vm.ecrit("zz"); exige("rien de ce nom", dit(), "Aucune appli"); vm.touches("esc"); time.sleep(1)
note("tout ce qu'on a dit", vm.sh("cat /tmp/voix; rm /usr/local/bin/spd-say"))
vm.touches("meta_l", "alt", "s"); time.sleep(5); exige("et l'eteint", vm.sh("pgrep -u user -x orca || echo ETE''INT"), "ETEINT")
vm.user("gsettings set org.gnome.desktop.interface cursor-size 64"); vm.souris(960, 1); vm.souris(300, 750); time.sleep(3); vm.capture("w1-fleche"); noir = Image.open(SORTIE / "w1-fleche.png").convert("RGB").getpixel((305, 776)); exige("la fleche est plus grande", f"{noir} {'GRANDE' if max(noir) < 60 else 'PETITE'}", "GRANDE")
vm.user("gsettings reset org.gnome.desktop.interface cursor-size"); vm.sh("pkill -f gnome-text-editor"); time.sleep(2)
clic("applis"); time.sleep(1.5); vm.clic(766, 618); vm.souris(300, 600); time.sleep(15); vm.capture("b1-calculatrice")
exige("un clic dans le panneau ouvre l'appli", vm.sh("pgrep -af calculator"), "gnome-calculator")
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
# Un reglage change dans Parametres est suivi tout de suite : le clavier, puis le theme.
vm.user("gsettings set org.gnome.desktop.input-sources sources \"[('xkb', 'us')]\""); time.sleep(1); vm.touches("ret"); vm.touches("a"); vm.touches("q"); time.sleep(.5)
vm.user("gsettings set org.gnome.desktop.input-sources sources \"[('xkb', 'fr')]\""); time.sleep(1); vm.touches("a"); vm.touches("q"); time.sleep(1); vm.capture("b5-clavier")  # aqqa
# Le verrouillage : rien ne se voit, rien ne passe, et seul le bon mot de passe ouvre.
vm.user("gsettings set org.gnome.desktop.lockdown disable-lock-screen false"); vm.sh("echo user:soleil | chpasswd")


def fenetre(nom):
    vm.capture(nom)
    return f"fenetre {min(Image.open(SORTIE / f'{nom}.png').convert('RGB').getpixel((960, 560))) > 235}"


exige("avant de verrouiller", fenetre("e0-avant"), "fenetre True")
vm.clic(1870, 16); time.sleep(2); vm.capture("e0-tuile")
vm.souris(1640, 160); time.sleep(.3); bouton(True); time.sleep(.1); bouton(False); vm.film("e1-ferme", 16, 3)
exige("verrouille : aucune fenetre", fenetre("e1-verrouille"), "fenetre False")
vm.touches("shift"); time.sleep(1); vm.capture("e1-maj")
vm.ecrit("lune"); time.sleep(1); vm.capture("e2-tape"); vm.touches("ret"); time.sleep(.4); vm.capture("e2-verifie"); time.sleep(4)
exige("mauvais mot de passe", fenetre("e3-refuse") + vm.sh("journalctl -b --no-pager -o cat | grep -i 'password chec[k] failed' | tail -3"), "check failed")
exige("toujours verrouille", fenetre("e3-refuse"), "fenetre False")
vm.touches("meta_l"); vm.touches("ctrl", "alt", "delete"); vm.clic(960, 16); vm.clic(X["console"], 1024); time.sleep(2)
exige("le dock ne repond pas", fenetre("e3-insiste"), "fenetre False"); exige("on ne peut pas sortir", vm.sh("pgrep -u user -x teraoctet-burea >/dev/null && echo TOU''JOURS"), "TOUJOURS")
vm.ecrit("soleil"); vm.touches("ret"); vm.film("e4-ouvre", 16, 4); time.sleep(1)
exige("bon mot de passe", fenetre("e4-ouvert"), "fenetre True")
vm.touches("meta_l", "l"); time.sleep(1); exige("Super+L", fenetre("e5-super-l"), "fenetre False")
vm.clic(500, 500); time.sleep(1); vm.capture("e5-champ"); vm.touches("esc"); time.sleep(1); vm.capture("e5-repos")
vm.sh("loginctl unlock-sessions"); time.sleep(1.5); exige("logind deverrouille", fenetre("e6-logind"), "fenetre True")
# Un accent compose dans le mot de passe, et la touche Effacer gardee enfoncee. En francais, « ^ » est a droite du P.
vm.sh("printf 'user:for\\303\\252t\\n' | chpasswd"); vm.touches("meta_l", "l"); time.sleep(1); vm.ecrit("lune"); vm.ecrit("lune"); vm.ecrit("lune")
effacer = lambda bas: vm.qmp("input-send-event", events=[{"type": "key", "data": {"down": bas, "key": {"type": "qcode", "data": "backspace"}}}])
effacer(True); time.sleep(2); effacer(False); vm.capture("e6-efface"); vm.ecrit("for"); vm.touches("bracket_left"); vm.touches("e"); vm.touches("t"); vm.touches("ret"); time.sleep(3)
exige("un accent dans le mot de passe, et Effacer se repete", fenetre("e6-accent"), "fenetre True"); vm.sh("echo user:soleil | chpasswd; loginctl unlock-sessions"); time.sleep(1.5)
exige("la veille attend l'ecran", vm.sh("systemd-inhibit --list --no-pager"), "Teraoctet")
vm.user("gsettings set org.gnome.desktop.screensaver lock-enabled true")
vm.sh("busctl emit /org/freedesktop/login1 org.freedesktop.login1.Manager PrepareForSleep b true"); time.sleep(1)
exige("un inconnu ne peut pas se faire passer pour logind", fenetre("e7-faux"), "fenetre True")
# Plus personne : l'ecran fond au noir, s'eteint, puis se verrouille. Un film le garde allume, jusqu'a ce que son appli se ferme.
CRANS = "journalctl -b --no-pager -o cat -t teraoctet-bureau | grep -oE 'cran (.{1,2}teint|rallum|verrouill|ouvert)' | tail -4 | tr '\\n' '>'"
vm.sh("echo aW1wb3J0IHRpbWUKZnJvbSBnaS5yZXBvc2l0b3J5IGltcG9ydCBHaW8sIEdMaWIKYiA9IEdpby5idXNfZ2V0X3N5bmMoR2lvLkJ1c1R5cGUuU0VTU0lPTikKcHJpbnQoYi5jYWxsX3N5bmMoIm9yZy5mcmVlZGVza3RvcC5TY3JlZW5TYXZlciIsICIvb3JnL2ZyZWVkZXNrdG9wL1NjcmVlblNhdmVyIiwgIm9yZy5mcmVlZGVza3RvcC5TY3JlZW5TYXZlciIsICJJbmhpYml0IiwgR0xpYi5WYXJpYW50KCIoc3MpIiwgKCJlc3NhaSIsICJ1biBmaWxtIikpLCBOb25lLCAwLCAtMSksIGZsdXNoPVRydWUpCnRpbWUuc2xlZXAoMzIpCg== | base64 -d > /tmp/film.py"); vm.lancer("--unit=film -p StandardOutput=file:/tmp/film.txt python3 /tmp/film.py"); time.sleep(2)
vm.souris(500, 500); vm.user("gsettings set org.gnome.desktop.session idle-delay 8"); time.sleep(24); exige("un film garde l'ecran allume", vm.sh("cat /tmp/film.txt") + fenetre("f1-film"), "fenetre True")
time.sleep(9); vm.film("f2-fondu", 16, 14, sombre=(960, 560)); time.sleep(8)
exige("puis il s'eteint et se verrouille", vm.sh(CRANS), "teint>cran verrouill")
vm.touches("s"); time.sleep(1.5); exige("une touche le rallume, verrouille", fenetre("f3-rallume") + vm.sh(CRANS), "fenetre False"); exige("rallume", vm.sh(CRANS), "cran rallum")
vm.user("gsettings set org.gnome.desktop.session idle-delay 300"); vm.ecrit("soleil"); vm.touches("ret"); time.sleep(3); exige("on revient", fenetre("f4-revenu"), "fenetre True")
# Une appli demande les droits de l'administrateur : notre fenetre le dit, et c'est Debian qui verifie le mot de passe.
pose("/etc/polkit-1/rules.d/00-essai.rules", 'polkit.addRule(function(a) { if (a.id == "org.freedesktop.policykit.exec") return polkit.Result.AUTH_ADMIN; });\n'); vm.sh("usermod -aG sudo user"); time.sleep(2)
droits = lambda: vm.sh("tr '\\n' ' ' < /tmp/droits")


def demandee(nom):
    """La fenetre du mot de passe : blanche, sur le reste assombri."""
    return f"fenetre {min(point(nom, 790, 400)) > 235 and max(point(nom, 640, 400)) < 200}"


def demande_droits(nom):
    vm.sh("rm -f /tmp/droits"); vm.lancer("sh -c 'pkexec id -u > /tmp/droits 2>&1; echo FI''NI >> /tmp/droits'"); time.sleep(4); return demandee(nom)


exige("une appli demande les droits", demande_droits("w7-admin"), "fenetre True"); vm.ecrit("lune"); vm.capture("w7-tape"); vm.touches("ret"); time.sleep(5)
exige("un mauvais mot de passe ne donne rien", f"{demandee('w7-refuse')}, fini {'FINI' in droits()}", "fenetre True, fini False"); vm.ecrit("soleil"); vm.touches("ret"); time.sleep(4)
exige("le bon les donne", droits(), "0 FINI"); exige("et la fenetre s'en va", demandee("w7-parti"), "fenetre False")
demande_droits("w7-encore"); vm.clic(869, 655); time.sleep(2); exige("Annuler", f"{demandee('w7-annule')}, fini {'FINI' in droits()}, donne {'0 FINI' in droits()}", "fenetre False, fini True, donne False")
demande_droits("w7-verrou"); vm.touches("meta_l", "l"); time.sleep(3); exige("verrouiller l'ecran la refuse", f"fini {'FINI' in droits()}, donne {'0 FINI' in droits()}", "fini True, donne False"); vm.ecrit("soleil"); vm.touches("ret"); time.sleep(3); vm.capture("w7-rouvert")
note("le trousseau et polkit", vm.sh("grep -rl -e SystemPrompter -e freedesktop.secrets /usr/share/dbus-1/services; ls /usr/libexec/gcr*; journalctl -b --no-pager -o cat -t teraoctet-bureau | grep administrateu[r] | tail; journalctl -b --no-pager -o cat -u polkit | tail -5"))
pose("/tmp/coffre.py", '''from gi.repository import Gio, GLib
b = Gio.bus_get_sync(Gio.BusType.SESSION)
def fait(chemin, quoi, *v):
    return b.call_sync("org.freedesktop.secrets", chemin, "org.freedesktop.Secret." + quoi.split(".")[0], quoi.split(".")[1], GLib.Variant(*v), None, 0, -1, None).unpack()
r = fait("/org/freedesktop/secrets", "Service.CreateCollection", "(a{sv}s)", ({"org.freedesktop.Secret.Collection.Label": GLib.Variant("s", "Essai")}, ""))
fait(r[1], "Prompt.Prompt", "(s)", ("",)); GLib.timeout_add_seconds(15, exit); GLib.MainLoop().run()
''')
vm.capture("w7-sans-coffre"); vm.lancer("sh -c 'python3 /tmp/coffre.py > /tmp/coffre.log 2>&1'"); time.sleep(7); vm.capture("w7-coffre"); exige("le trousseau demande son mot de passe", f"fenetre {ImageChops.difference(*(Image.open(SORTIE / f'w7-{n}.png').convert('L').crop((600, 200, 1320, 880)) for n in ('sans-coffre', 'coffre'))).getbbox()} " + vm.sh("cat /tmp/coffre.log; pgrep -u user -a gcr-prompter"), "/gcr-prompter"); vm.touches("esc"); time.sleep(10); vm.sh("pkill -f coffre.p[y]; pkill gcr-prompter")
# Une cle USB : elle est prete toute seule, et la banniere propose de l'ouvrir ou de la retirer.
subprocess.run("rm -f /tmp/cle.img; mkfs.vfat -C -n VACANCES /tmp/cle.img 16384", shell=True, check=True); OU = "findmnt -rno TARGET | grep VACANCE[S] || echo PAS''LA"


def branche(nom):
    vm.qmp("blockdev-add", **{"driver": "raw", "node-name": "cle", "file": {"driver": "file", "filename": "/tmp/cle.img"}}); vm.qmp("device_add", driver="usb-storage", drive="cle", id="cle", removable=True)
    for _ in range(20):
        time.sleep(.7); vue = banniere(nom)
        if "True" in vue:
            break
    return vue


exige("une cle USB branchee, la banniere le dit", branche("w8-cle"), "banniere True"); exige("elle est prete", vm.sh(OU), "/media/user/VACANCES")
vm.clic(1822, 125); time.sleep(4); vm.capture("w8-retiree"); exige("la retirer", vm.sh(OU), "PASLA"); vm.qmp("device_del", id="cle"); time.sleep(3); vm.qmp("blockdev-del", **{"node-name": "cle"}); vm.sh("pkill -x nautilus"); time.sleep(4)
exige("rebranchee, elle revient", branche("w8-encore") + vm.sh(OU), "/media/user/VACANCES"); vm.clic(1675, 125); time.sleep(8); vm.capture("w8-ouverte"); exige("l'ouvrir", vm.sh("pgrep -u user -x nautilus >/dev/null && echo OUVER''TE"), "OUVERTE")
note("les disques", vm.sh("ls -l /media/user; journalctl -b --no-pager -o cat -t teraoctet-bureau | grep -i udisk[s] | tail -5")); vm.sh("pkill -x nautilus"); vm.qmp("device_del", id="cle"); time.sleep(3)


def menu(nom):
    vm.capture(nom); i = Image.open(SORTIE / f"{nom}.png").convert("RGB")
    return f"menu {i.getpixel((1085, 455))[2] - i.getpixel((1085, 455))[0] > 150}"


# Eteindre : le menu, puis le bouton du PC.
vm.clic(1870, 16); time.sleep(1); vm.capture("g0-tuile"); vm.souris(1640, 230); time.sleep(.3); bouton(True); time.sleep(.1); bouton(False); vm.film("g1-ouvre", 16, 3)
exige("le menu Eteindre", menu("g1-menu"), "menu True"); vm.clic(960, 612); time.sleep(1); exige("annuler", menu("g2-annule"), "menu False")
exige("le bouton du PC est a nous", vm.sh("systemd-inhibit --list --no-pager | grep handle"), "handle-power-key")
vm.user("gsettings set org.gnome.settings-daemon.plugins.power power-button-action nothing"); time.sleep(1); vm.qmp("system_powerdown"); time.sleep(3); exige("le bouton du PC, sans effet", menu("g3-rien"), "menu False")
vm.user("gsettings set org.gnome.settings-daemon.plugins.power power-button-action interactive"); time.sleep(1); vm.qmp("system_powerdown"); time.sleep(3); exige("le bouton du PC demande", menu("g3-demande"), "menu True")
vm.touches("a"); vm.touches("esc"); time.sleep(1); exige("Echap ferme le menu", menu("g4-ferme"), "menu False")
note("journal du bureau", vm.sh("journalctl -b --no-pager -o cat -t teraoctet-bureau | tail -60; echo; journalctl -b --no-pager -o short-monotonic _UID=1000 -p warning | tail -50"))
# Fermer la session, depuis le menu du T. La cle USB la rouvre seule au bout de 5 secondes : on compare le numero du programme.
numero = lambda: (re.findall(r"BUREAU=(\d+)", vm.sh("echo BUREAU=$(pgrep -u user -x teraoctet-burea)")) or ["0"])[-1]


def ferme_session(nom, ouvre):
    avant = numero(); ouvre(); time.sleep(1); vm.capture(f"{nom}-menu"); vm.touches("up"); vm.touches("ret"); time.sleep(1); vm.capture(f"{nom}-sur"); vm.touches("up"); vm.touches("ret"); time.sleep(8); vm.capture(f"{nom}-sorti")
    return f"partie {avant != '0' and numero() != avant}"


# Une appli que tu veux au demarrage s'ouvre avec la session. Rien d'autre ne vient avec elle : ni les services de GNOME.
vm.sh("d=/home/user/.config/autostart; mkdir -p $d; printf '[Desktop Entry]\\nType=Application\\nName=Essai\\nExec=touch /tmp/tout-seul\\n' > $d/essai.desktop; chown -R user: $d"); vm.user("systemctl --user daemon-reload")
exige("fermer la session", ferme_session("b6", lambda: vm.clic(26, 17)), "partie True"); time.sleep(20); reconnecte(); vivant("session refermee puis rouverte")
exige("une appli au demarrage", vm.sh("[ -e /tmp/tout-seul ] && echo OUVER''TE"), "OUVERTE"); exige("rien de trop avec elle", vm.sh("pgrep -u user -af 'libexec/gsd-' || echo RIEN DE TR''OP; ps -u user -o rss,args --sort=-rss | head -30 | cut -c1-110") + vm.user("systemctl --user --no-pager --plain list-units --all 'app-*autostart*'"), "RIEN DE TROP")
# La premiere appli reveille le portail. Il ne charge pas les morceaux de GNOME ; ils viennent quand une appli s'en sert : ici, s'ouvrir au demarrage.
PORTAIL = "gdbus call --session --object-path /org/freedesktop/portal/desktop --dest org.freedesktop."
exige("le portail vient sans GNOME", vm.user(PORTAIL + "portal.Desktop --method org.freedesktop.DBus.Peer.Ping") + vm.sh("pgrep -u user -af 'portal-gnome|global-shortcuts' || echo SANS GNO''ME"), "SANS GNOME")
exige("une appli demande a s'ouvrir au demarrage", vm.user(PORTAIL + "impl.portal.desktop.teraoctet --method org.freedesktop.impl.portal.Background.EnableAutostart essai.portail true \"['true']\" 'uint32 0'") + vm.sh("grep -c Exec=true /home/user/.config/autostart/essai.portail.desktop && echo NOT''EE; rm -f /home/user/.config/autostart/essai.portail.desktop"), "NOTEE")
# Parametres > A propos > Ancien bureau : le bouton est a la place de « Nouveau bureau ».
vm.lancer("teraoctet-parametres infos"); time.sleep(6); vm.touches("meta_l", "up"); time.sleep(3); vm.capture("b7-propos"); vm.clic(*bleus[-1]); time.sleep(2); vm.capture("b7-demande"); vm.touches("ret"); time.sleep(15)
if "OUI" not in vm.sh("pgrep -u user -x gnome-shell >/dev/null && echo O''UI"):
    vm.touches("ret")
time.sleep(25); vm.capture("b7-gnome")
exige("GNOME revenu", vm.sh("pgrep -u user -x gnome-shell >/dev/null && echo REVE''NU"), "REVENU")
# Deux pannes de suite des l'ouverture : la session d'apres est celle de GNOME.
reconnecte(); vm.sh("pkill -KILL -x teraoctet-burea"); time.sleep(20); exige("une panne : on retrouve le meme bureau", f"revenu {numero() != '0'}", "revenu True")
vm.sh("pkill -KILL -x teraoctet-burea"); time.sleep(45); vm.capture("b8-panne"); exige("deux pannes de suite : GNOME", vm.sh("pgrep -u user -x gnome-shell >/dev/null && echo REVE''NU; ls -A /home/user/.local/state/teraoctet; journalctl -b --no-pager -o cat -t teraoctet-session | tail -5"), "REVENU")
# Eteindre, pour de vrai.
reconnecte(); vm.clic(1870, 16); time.sleep(1.5); vm.clic(1640, 230); time.sleep(1.5); vm.capture("g5-menu"); vm.clic(1085, 455)
depart = time.time()
try:
    vm.p.wait(40); eteint = f"OUI, en {time.time() - depart:.0f} s"
except subprocess.TimeoutExpired:
    vm.capture("g5-allume"); eteint = "NON"
exige("Eteindre eteint le PC", eteint, "OUI")
vm.fin()

# Un 12 pouces tactile, comme le Lenovo : l'interface prend la bonne taille, et tout se fait au doigt.
vm = VM("douze", ram="8G", taille=(1920, 1200), ecrans=2, options=DISQUE + TACTILE + SON + ["-device", "virtio-mouse-pci"])
vm.pret(); time.sleep(20)
vm.sh(POSER, 240)
note("faux 12 pouces", vm.sh(change(DOUZE)))
note("taille choisie", vm.sh("systemctl restart teraoctet-graphismes; cat /run/teraoctet/agrandissement; busctl call org.freedesktop.Accounts /org/freedesktop/Accounts/User1000 org.freedesktop.Accounts.User SetSession s teraoctet; systemctl start gdm"))
time.sleep(30)
if "OUI" not in vm.sh("pgrep -u user -x teraoctet-burea >/dev/null && echo O''UI"):
    vm.touches("ret"); time.sleep(20)
E = 1.25
vm.capture("c0-douze")
exige("agrandi a 125 %", vm.sh("journalctl -b --no-pager -o cat -t teraoctet-bureau | grep affichage; libinput list-devices 2>/dev/null | grep -i -A3 touch"), f"× {E}")
doigt = lambda x, y, vers=None, tenu=.1: vm.doigt(x * E, y * E, vers and (vers[0] * E, vers[1] * E), tenu)
icone = lambda i, tenu=.1: doigt(768 + (13 + 27 + 65 * i - 746.5 / 2) * 5 / 6, 911, tenu=tenu)  # le dock est aux cinq sixiemes de sa taille


def blanc(nom, x, y):
    return min(Image.open(SORTIE / f"{nom}.png").convert("RGB").getpixel((int(x * E), int(y * E)))) > 235


icone(4, .9); time.sleep(1); vm.capture("c1-menu-icone"); doigt(100, 500); time.sleep(1); vm.capture("c1-menu-ferme")
X4 = 768 + (13 + 27 + 65 * 4 - 746.5 / 2) * 5 / 6
exige("un doigt qui reste sur une icone ouvre son menu, sans la lancer", f"menu {blanc('c1-menu-icone', X4 + 100, 850)}, puis {blanc('c1-menu-ferme', X4 + 100, 850)}" + vm.sh("pgrep -x gnome-text-edit || echo PAS''-LANCEE"), "menu True, puis False"); exige("rien n'est lance", vm.sh("pgrep -f gnome-text-edito[r] || echo PAS''-LANCEE"), "PAS-LANCEE")
doigt(100, 400, tenu=.9); time.sleep(1); vm.capture("c1-menu-fond"); exige("et sur le fond aussi", str(blanc("c1-menu-fond", 100 + 222, 400 + 60)), "True"); doigt(1000, 500); time.sleep(1)
icone(4); time.sleep(12); vm.capture("c1-notes")
exige("une appli s'ouvre au doigt", str(blanc("c1-notes", 768, 600)), "True")
doigt(768, 216, (600, 420)); time.sleep(1); vm.capture("c2-deplacee")
exige("la fenetre suit le doigt", f"avant {blanc('c1-notes', 900, 230)}, apres {blanc('c2-deplacee', 900, 230)}, arrivee {blanc('c2-deplacee', 600, 700)}", "avant True, apres False, arrivee True")
doigt(600, 600); time.sleep(.5)
for c in "bonjour":
    vm.touches(c)
time.sleep(1); vm.capture("c3-tape")
doigt(320, 421); time.sleep(3); vm.capture("c4-agrandie")
exige("le bouton vert, au doigt", str(blanc("c4-agrandie", 1400, 900)), "True")
doigt(768, 957, (768, 860)); time.sleep(1.5); vm.capture("c5-dock-rappele")
exige("glisser depuis le bas rappelle le dock", f"dock cache {blanc('c4-agrandie', 800, 896)}, puis rappele {not blanc('c5-dock-rappele', 800, 896)}", "dock cache True, puis rappele True")
doigt(1000, 62, (800, 400)); time.sleep(3); vm.capture("c6-decrochee")
exige("tirer une fenetre agrandie lui rend sa taille", f"coin {blanc('c6-decrochee', 1400, 900)}, sous le doigt {blanc('c6-decrochee', 800, 450)}", "coin False, sous le doigt True")
icone(7); time.sleep(12); vm.capture("c6-parametres")
icone(0); time.sleep(10); vm.capture("c7-fichiers")
bas = Image.open(SORTIE / "c7-fichiers.png").convert("L").crop((900, 700, 901, 1000)).tobytes()
i = next(i for i, v in enumerate(bas) if v < 235)  # la demi-ligne du bord laisse voir ce qu'il y a dessous
exige("pas de trait sombre au bas d'une fenetre", f"bord {bas[i]}, dessous {bas[i + 1]}, melange {bas[i] > 123 + .3 * bas[i + 1]}", "melange True")
note("journal du 12 pouces", vm.sh("journalctl -b --no-pager -o cat -t teraoctet-bureau | tail -40"))
doigt(1490, 16); time.sleep(1.5); vm.capture("c8-rapides")
doigt(1300, 226, (1450, 226)); time.sleep(1); vm.capture("c8-curseur"); doigt(500, 500); time.sleep(1)
# Beaucoup d'applis : le panneau defile sous le doigt, et la derniere s'ouvre.
vm.sh("mkdir -p /usr/local/share/applications; for i in $(seq 10 40); do printf \"[Desktop Entry]\\nType=Application\\nName=Zebre $i\\nExec=touch /tmp/zebre$i\\nIcon=firefox-esr\\n\" > /usr/local/share/applications/zebre$i.desktop; done"); time.sleep(6)
icone(9.25); time.sleep(1.5); vm.capture("c9-panneau")
for _ in range(3):
    doigt(768, 820, (768, 560))
time.sleep(1.5); vm.capture("c9-defile")
haut = [Image.open(SORTIE / f"c9-{n}.png").convert("L").crop((600, 540, 1320, 600)).tobytes() for n in ("panneau", "defile")]
exige("le champ ne bouge pas quand la liste defile", f"pareil {haut[0] == haut[1]}", "pareil True")
doigt(560, 800); time.sleep(2); exige("une appli du bas s'ouvre au doigt", vm.sh("ls /tmp/zebre* && echo OU''VERTE"), "OUVERTE")
icone(9.25); time.sleep(1.5); doigt(100, 500); time.sleep(1); vm.capture("c9-ferme"); vm.sh("rm /usr/local/share/applications/zebre*")
# Replie en tablette : le clavier a l'ecran monte quand on touche un champ, et l'image tourne avec le PC. La charniere et le capteur sont faux (charniere.py).
RANGEES = ["1234567890<", "azertyuiopé", "qsdfghjklmè", "^wxcvbnàç'^"]


def touche(t, *longtemps):
    """Le milieu d'une touche, sur le 12 pouces couche : 1180 points de large, 60 par rangee."""
    j = next((j for j, r in enumerate(RANGEES) if t in r), 4)
    x = RANGEES[j].index(t) + .5 if j < 4 else {"№": .75, "⌄": 2, "␣": 6, "⏎": 10.25}[t]
    x, y = 178 + x * 1180 / 11, 680 + 60 * j
    doigt(x, y, (x + 1, y) if longtemps else None)


dit = lambda mots, n=6: vm.sh(f"journalctl -b --no-pager -o cat -t teraoctet-bureau | grep -E '{mots}' | tail -{n}")
CLAVIER = "clavier (ouvert|rang)"
pose("/tmp/charniere.py", open("tests/charniere.py").read()); pose("/tmp/champ.py", CHAMP)
note("la charniere", vm.sh(X11, 200) + vm.sh("systemctl stop iio-sensor-proxy; modprobe uinput; systemd-run -q -u charniere python3 /tmp/charniere.py; sleep 4; journalctl -u charniere --no-pager -o cat | tail -5; libinput list-devices | grep -A2 -i charni"))
vm.lancer("-E WAYLAND_DEBUG=client -p StandardError=file:/tmp/champ.log python3 /tmp/champ.py"); time.sleep(8); vm.capture("t0-champ")
i = Image.open(SORTIE / "t0-champ.png").convert("RGB")
champ = (next(y for y in range(450, 1150) if i.getpixel((960, y)) != i.getpixel((960, 449))) + 20) / E  # sous le trait du champ
doigt(768, champ); time.sleep(1); exige("en portable, pas de clavier", "MONTE" if "clavier ouvert" in dit(CLAVIER) else "RIEN", "RIEN")
# Le menu du clic droit : un clic ou un doigt a cote le ferme, et le clavier revient au champ.
def change_(a, b):
    a, b = (Image.open(SORTIE / f"{n}.png").convert("L") for n in (a, b))
    return ImageChops.difference(a, b).point(lambda v: 255 if v > 12 else 0).histogram()[255] > 9000


vm.capture("k0-avant"); vm.clic(960, champ * E, "right"); time.sleep(1.5); vm.capture("k1-menu"); vm.clic(120, 400); time.sleep(1); vm.capture("k2-ferme")
exige("un clic a cote ferme le menu", f"ouvert {change_('k0-avant', 'k1-menu')}, puis {change_('k0-avant', 'k2-ferme')}", "ouvert True, puis False")
vm.touches("s"); time.sleep(.5); exige("le clavier revient au champ", vm.sh("echo MOTS=$(cat /tmp/mots)"), "MOTS=s"); vm.touches("backspace")
exige("le lecteur d'ecran ne demarre pas tout seul", vm.sh("pgrep -u user -x orca || echo PER''SONNE"), "PERSONNE")
# Le lecteur d'ecran ecoute le clavier. Ici un faux : d'abord un curieux qu'on refuse, puis sous le nom d'Orca. Inser + h n'est que pour lui, et un mot de passe pour personne.
pose("/tmp/oreille.py", OREILLE); vm.lancer("python3 /tmp/oreille.py"); time.sleep(4); vm.touches("t"); vm.touches("insert", "h"); vm.touches("b"); time.sleep(1); entendu = vm.sh("cat /tmp/oreille.log; echo MOTS=$(cat /tmp/mots)")
exige("personne d'autre n'ecoute le clavier", entendu, "REFUSE"); exige("le lecteur d'ecran l'entend", entendu, "TOUCHE pose t"); exige("sa touche et une lettre", entendu, "TOUCHE pose h"); exige("l'appli ne les voit pas", entendu, "MOTS=tb")
verrou = lambda oui: (vm.user(f"gsettings set org.gnome.desktop.lockdown disable-lock-screen {'false' if oui else 'true'}"), vm.user(f"gsettings set org.gnome.desktop.screensaver lock-enabled {'true' if oui else 'false'}"), vm.sh("echo user:soleil | chpasswd"), time.sleep(3))
verrou(True); vm.sh("loginctl lock-sessions"); time.sleep(3); vm.touches("g"); time.sleep(1); vm.capture("k3-verrou"); vm.sh("loginctl unlock-sessions"); time.sleep(3); verrou(False); vm.touches("backspace"); vm.touches("backspace"); time.sleep(.5)
exige("verrouille, il n'entend rien", vm.sh("grep -c 'pose [g]' /tmp/oreille.log || echo RI''EN; cat /tmp/oreille.log; echo MOTS=$(cat /tmp/mots)=; pkill -f oreille.p[y]"), "RIEN")
vm.clic(960, champ * E, "right"); time.sleep(1.5); vm.capture("k3-menu"); doigt(96, 320); time.sleep(1); vm.capture("k4-ferme")
exige("un doigt a cote aussi", f"ouvert {change_('k0-avant', 'k3-menu')}, puis {change_('k0-avant', 'k4-ferme')}", "ouvert True, puis False")
if "un doigt a cote aussi" in rates:  # vu une fois : plus aucun clic n'arrive. La souris de QEMU, ou nous ?
    vm.sh("(timeout 6 libinput debug-events > /tmp/li 2>&1 &); sleep 2"); vm.clic(300, 600); vm.clic(1200, 700); time.sleep(5)
    note("la souris", vm.sh("grep -v KEYBOARD /tmp/li | tail -40; dmesg | grep -iE 'usb|input|hid' | tail -20; grep -E 'Name|Handlers' /proc/bus/input/devices"))
vm.clic(960, champ * E, "right"); time.sleep(3); vm.capture("k5-menu"); exige("le menu est la avant le clic", f"ouvert {change_('k0-avant', 'k5-menu')}", "ouvert True"); vm.clic(713, 1140); time.sleep(3); vm.souris(960, champ * E); time.sleep(1); vm.capture("k5-dock")
exige("un clic sur le dock ferme le menu, sans rien ouvrir", f"change {change_('k0-avant', 'k5-dock')}", "change False"); vm.souris(300, 600)
# Le stylet, faux lui aussi : une appli qui le connait recoit sa pression, et partout ailleurs il joue la souris.
stylet = lambda ordre: (vm.sh(f"echo {ordre} > /tmp/stylet"), time.sleep(1.5))
pose("/tmp/stylet.py", open("tests/stylet.py").read()); pose("/tmp/dessin.py", DESSIN)
note("le stylet", vm.sh("systemd-run -q -u stylet python3 /tmp/stylet.py; sleep 5; journalctl -u stylet --no-pager -o cat | tail -5; rm -f /tmp/trait"))
stylet(f"menu 960 {champ * E:.0f}"); vm.capture("s0-menu"); note("ce que l'appli a recu", vm.sh("cat /tmp/boutons; grep -aE 'tablet|popup' /tmp/champ.log | tail -45")); exige("son bouton ouvre le menu", f"ouvert {change_('k0-avant', 's0-menu')}", "ouvert True")
stylet("trait 120 400 121 400 .5 .5"); vm.capture("s0-ferme"); exige("a cote, il le ferme", f"ouvert {change_('k0-avant', 's0-ferme')}", "ouvert False")
vm.lancer("python3 /tmp/dessin.py"); time.sleep(8); stylet("trait 700 700 1200 500 .1 .9"); vm.capture("s1-dessin")
traits = [l.split() for l in vm.sh("cat /tmp/trait").splitlines() if l.startswith(("down ", "motion ", "up "))]; forces = [float(l[3]) for l in traits if l[0] == "motion"] or [0]
exige("l'appli recoit sa pression", f"{len(forces)} points, de {min(forces)} a {max(forces)} : {' '.join(l[0] for l in traits if l[0] != 'motion')} {len(forces) > 8 and min(forces) < .3 and max(forces) > .75}", "down up True")
stylet("trait 1000 241 1200 341 .5 .5"); p = point("s2-deplacee", 753, 341); exige("il deplace la fenetre par sa barre", f"rouge {p[0] - p[2] > 100}", "rouge True")
stylet("trait 1850 20 1850 21 .5 .5"); vm.capture("s3-reglages"); exige("il ouvre les reglages rapides", f"ouverts {change_('s2-deplacee', 's3-reglages')}", "ouverts True"); stylet("trait 1850 20 1850 21 .5 .5")
note("il s'en va", vm.sh("pkill -f dessin.py; systemctl stop stylet; journalctl -u stylet --no-pager -o cat | tail -8")); time.sleep(2)
# Glisser-deposer entre les deux moities d'une fenetre, a la souris puis au doigt.
pose("/tmp/glisse.py", GLISSE); vm.lancer("python3 /tmp/glisse.py"); time.sleep(8); vm.capture("d0-glisse"); i = Image.open(SORTIE / "d0-glisse.png").convert("RGB"); rose = lambda p: p[0] > 200 and p[1] < 60 and p[2] > 150
ou = [(x, y) for y in range(100, 1100, 6) for x in range(100, 1820, 6) if rose(i.getpixel((x, y)))] or [(960, 600)]; x, y = (sum(p[k] for p in ou) // len(ou) for k in (0, 1)); la = (x + 350 * E, y + 60)
glisse(x, y, *la, "d1-tenue"); exige("on voit ce qu'on fait glisser", f"rose {rose(Image.open(SORTIE / 'd1-tenue.png').convert('RGB').getpixel((int(la[0]) - 40, int(la[1]) - 35)))}", "rose True"); exige("on le pose", vm.sh("cat /tmp/pose; rm -f /tmp/pose"), "bonjour")
doigt(x / E, y / E, (la[0] / E, la[1] / E), .3); time.sleep(1.5); vm.capture("d2-doigt"); exige("au doigt aussi", vm.sh("cat /tmp/pose; pkill -f glisse.py"), "bonjour"); time.sleep(2)
vm.sh("echo replie > /tmp/charniere"); time.sleep(1.5); vm.capture("t1-replie")
doigt(768, champ); time.sleep(1.5); vm.capture("t2-clavier"); exige("le clavier monte", dit("tablette|" + CLAVIER), "clavier ouvert")
touche("^"); touche("t"); touche("é"); touche("␣"); touche("e", True); touche("o"); touche("k"); touche("<"); time.sleep(.5); vm.capture("t3-ecrit"); touche("⏎"); time.sleep(.5)
exige("ce qu'on y tape", vm.sh("cat /tmp/mots"), "Té êo VALIDE")
touche("⌄"); time.sleep(1); vm.capture("t4-range"); exige("il se range", dit(CLAVIER, 1), "clavier rang")
# Une appli X11 ne dit pas quand on ecrit : le petit clavier de la barre, et de vraies touches.
vm.lancer("xcalc"); time.sleep(8); doigt(1406, 17); time.sleep(1); touche("7"); touche("4"); time.sleep(.5); vm.capture("t5-x11"); touche("⌄"); time.sleep(1)
# La rotation se bloque dans les reglages rapides.
doigt(1500, 17); time.sleep(1.5); vm.capture("r0-tuile"); doigt(1253, 160); time.sleep(1.5); vm.capture("r0-bloquee"); doigt(500, 500); vm.sh("echo left-up > /tmp/charniere"); time.sleep(3)
exige("rotation bloquee, rien ne tourne", vm.sh("journalctl -b --no-pager -o cat -t teraoctet-bureau | grep -q 'cran tour[n]' && echo TOUR''NE || echo DRO''IT"), "DROIT")
vm.user("gsettings set org.gnome.settings-daemon.peripherals.touchscreen orientation-lock false"); time.sleep(3); vm.capture("r1-gauche"); Image.open(SORTIE / "r1-gauche.png").rotate(-90, expand=True).save(SORTIE / "r1-droit.png")
exige("l'image tourne", dit("tourn"), "_90")
doigt(17, 960 - 930); time.sleep(1.5); vm.capture("r2-gauche"); Image.open(SORTIE / "r2-gauche.png").rotate(-90, expand=True).save(SORTIE / "r2-droit.png")
exige("le doigt suit l'image", f"panneau {min(Image.open(SORTIE / 'r2-droit.png').convert('RGB').getpixel((1130, 65))) > 235}", "panneau True")
vm.sh("echo bottom-up > /tmp/charniere"); time.sleep(3); vm.capture("r3-envers")
vm.sh("echo ouvert > /tmp/charniere"); time.sleep(3); vm.capture("r4-ouvert")
note("de nouveau ouvert", dit("portable|tourn|clavier", 12) + vm.sh("journalctl -u charniere --no-pager -o cat | tail -5; pkill xcalc; pkill -f champ.py")); time.sleep(2)
# Un deuxieme ecran qu'on branche : une fenetre y va avec la souris, et revient quand on le debranche.
cable = lambda etat: vm.sh(f"echo {etat} > $(ls -d /sys/class/drm/card*-Virtual-2)/status; udevadm trigger --action=change $(ls -d /sys/class/drm/card? | head -1); sleep 3")


def bouge(x, y):
    """La souris, sans position : elle seule passe d'un ecran a l'autre."""
    for _ in range(20):
        vm.qmp("input-send-event", events=[{"type": "rel", "data": {"axis": a, "value": int(v / 20)}} for a, v in (("x", x), ("y", y))]); time.sleep(.02)


vm.touches("esc"); time.sleep(1); cable("on"); vm.capture("m1-premier"); vm.capture("m1-second", 1); exige("le deuxieme ecran s'allume", dit("cran :", 2), "Virtual-2")
i = Image.open(SORTIE / "m1-second.png"); note("sa taille", str(i.size))
exige("il a le fond d'ecran", f"clair {i.convert('L').resize((1, 1)).getpixel((0, 0)) > 60}", "clair True")
vm.lancer("python3 /tmp/champ.py"); time.sleep(8)
vm.souris(960, 237); time.sleep(.5); vm.capture("m2-avant"); bouton(True); time.sleep(.3); bouge(900, 0); bouton(False); time.sleep(1.5); vm.capture("m2-premier"); vm.capture("m2-second", 1)
clairs = lambda nom: sum(max(abs(a - b) for a, b in zip(p, (246, 245, 244))) < 3 for p in Image.open(SORTIE / f"{nom}.png").convert("RGB").resize((96, 60)).getdata())
note("la fenetre", f"premier {clairs('m2-avant')} puis {clairs('m2-premier')}, second {clairs('m1-second')} puis {clairs('m2-second')}")
exige("une fenetre passe d'un ecran a l'autre", f"partie {clairs('m2-premier') < clairs('m2-avant') - 300}, arrivee {clairs('m2-second') > clairs('m1-second') + 300}", "partie True, arrivee True")
cable("off"); vm.capture("m3-seul"); exige("debranche, elle revient", f"revenue {clairs('m3-seul') > clairs('m2-premier') + 300}", "revenue True")
# Parametres > Resolution et ecrans : la page de GNOME, avec les memes demandes. Sans reponse, l'ancien affichage revient.
ECRANS = """import json, subprocess, sys
B = ["busctl", "--user", "--json=short", "call", "org.gnome.Mutter.DisplayConfig", "/org/gnome/Mutter/DisplayConfig", "org.gnome.Mutter.DisplayConfig"]
def etat():
    return json.loads(subprocess.check_output(B + ["GetCurrentState"]))["data"]
serie, dalles, places, _ = etat()
def mode(nom, taille):
    l = next(d[1] for d in dalles if d[0][0] == nom)
    est = lambda m, k: m[6].get(k, {}).get("data")
    return next((m[0] for m in l if (m[0].startswith(taille + "@") if taille else est(m, "is-current"))), next(m[0] for m in l if est(m, "is-preferred")))
if len(sys.argv) > 1:
    a = [str(serie), sys.argv[1], str(len(sys.argv) - 2)]
    for p in sys.argv[2:]:
        p = p.split(); noms = p[5:]
        a += p[:5] + [str(len(noms))] + [x for n in noms for x in (n.split(":")[0], mode(*(n + ":").split(":")[:2]), "0")]
    print(subprocess.run(B + ["ApplyMonitorsConfig", "uua(iiduba(ssa{sv}))a{sv}"] + a + ["0"], capture_output=True, text=True))
else:
    for d in dalles: print("DALLE", d[0], len(d[1]), "images", d[1][0][:6], {k: v["data"] for k, v in d[2].items()})
    for p in places: print("PLACE", p[:5], [m[0] for m in p[5]])
"""
pose("/tmp/ecrans.py", ECRANS); cable("on")
regle = lambda *a: vm.user("python3 /tmp/ecrans.py " + " ".join(f"'{x}'" for x in a))
exige("Parametres voit les deux ecrans", re.sub(r"\s+", " ", regle()), "['Virtual-2']")
vm.souris(960, 600); vm.lancer("gnome-control-center display"); time.sleep(15); vm.capture("e0-premier"); vm.capture("e0-second", 1); vm.sh("pkill -f gnome-control-c"); time.sleep(1)
exige("un choix impossible est refuse", regle(2, "0 0 1.25 0 true Virtual-1", "500 0 1 0 false Virtual-2"), "Invalid argument")
note("150 %", regle(2, "0 0 1.5 0 true Virtual-1", "1280 0 1 0 false Virtual-2")); time.sleep(2.5); vm.capture("e1-150")
exige("l'interface passe a 150 %", dit("affichage", 1), "× 1.50"); time.sleep(20); vm.capture("e1-rendu")
exige("sans reponse, elle revient", dit("affichage", 2), "× 1.25"); regle(2, "0 0 1.5 0 true Virtual-1", "1280 0 1 0 false Virtual-2"); time.sleep(2.5)
vm.clic(1035 * 1.5, 132 * 1.5); time.sleep(1); vm.capture("e2-garde")
exige("Garder", dit("affichage", 2) + vm.sh("grep -c '<scale>1.5</scale>' /home/user/.config/monitors.xml && echo GAR''DE"), "GARDE")
regle(1, "768 0 1.25 0 true Virtual-1", "0 0 1 1 false Virtual-2:1024x768"); time.sleep(2.5); vm.souris(300, 600); bouge(-900, 0); time.sleep(.5); vm.capture("e3-premier"); vm.capture("e3-second", 1)
exige("a gauche, et debout", dit("affichage", 1), "Virtual-2 1024x768@")
regle(1, "0 0 1 0 true Virtual-1:1024x768 Virtual-2:1024x768"); time.sleep(3); vm.capture("e4-premier"); vm.capture("e4-second", 1)
deux = [Image.open(SORTIE / f"e4-{n}.png").convert("RGB") for n in ("premier", "second")]
ecart = max(v for c in ImageChops.difference(deux[0], deux[1].resize(deux[0].size)).resize((64, 48)).getextrema() for v in c)
exige("la meme image sur les deux", f"tailles {[i.size for i in deux]}, pareil {ecart < 12}", "pareil True")
regle(1, "0 0 1 0 true Virtual-2:1024x768", "1024 0 1.25 0 false Virtual-1:1920x1200"); time.sleep(3); vm.capture("e5-premier"); vm.capture("e5-second", 1)
exige("la barre et le dock passent sur l'autre", dit("affichage", 1), "affichage : Virtual-2")
regle(1, "0 0 1.25 0 true Virtual-1", "1536 0 1 0 false Virtual-2"); time.sleep(3); vm.capture("e6-revenu"); cable("off"); vm.capture("e6-seul")
note("les ecrans", dit("cran|affichage", 30))
doigt(500, 500); time.sleep(1); exige("fermer la session au doigt", ferme_session("c8", lambda: doigt(21, 14)), "partie True")
# Le bureau tombe en panne pendant que l'ecran est verrouille : la session se ferme avec lui, et rien ne s'ouvre.
# La cle USB de Debian reconnecte seule au bout de 5 secondes (TimedLogin) ; pas un PC installe, verifie dans mesures.py.
vm.sh("sed -i '/^TimedLogin/d' /etc/gdm3/daemon.conf"); reconnecte(); verrou(True)
vm.lancer("nautilus"); time.sleep(6); vm.sh("loginctl lock-sessions"); time.sleep(2); note("verrouille", vm.sh("journalctl -b --no-pager -o cat -t teraoctet-bureau | grep 'cran verr' | tail -1; pgrep -u user -x nautilus && echo LA")); vm.sh("pkill -KILL -x teraoctet-burea"); time.sleep(20); vm.capture("s9-panne")
exige("une panne sous le verrou n'ouvre rien", vm.sh("pgrep -u user -ax 'teraoctet-burea|gnome-shell|nautilus' || echo TOUT FER''ME"), "TOUT FERME"); reconnecte()
# La veille, une vraie : l'ecran est cache avant, et le mot de passe est demande apres. La carte graphique de la machine virtuelle ne se rallume pas : on lit le journal.
vm.sh("rtcwake -m no -s 12; systemctl suspend; sleep 20", 60); vm.ecrit("soleil"); vm.touches("ret"); time.sleep(3)
suite = re.findall("écran verrouillé|suspend entry|suspend exit|écran ouvert", vm.sh("journalctl -b --no-pager -o cat | grep -E 'cran (verr|ouv)|PM: suspend'"))
exige("la veille", " > ".join(suite), "écran verrouillé > suspend entry > suspend exit > écran ouvert")
vm.fin()
if rates:
    sys.exit("RATE : " + ", ".join(rates))
