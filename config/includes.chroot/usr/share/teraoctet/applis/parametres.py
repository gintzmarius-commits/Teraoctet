"""Parametres : l'aspect de Teraoctet, l'essentiel du PC, et un chemin vers tout le reste."""
import glob
import os
import re
import subprocess
import time
import urllib.request

from commun import *

FONDS = "/usr/share/backgrounds/teraoctet"
SECTIONS = [
    ("fond", T("Fond d'écran", "Wallpaper"), "image", "#22c3a2"),
    ("fenetres", T("Fenêtres", "Windows"), "fen", "#1f6bff"),
    ("dock", "Dock", "dock", "#7a5cff"),
    ("anim", "Animations", "vite", "#ff7a3d"),
    ("ecran", T("Écran", "Display"), "soleil", "#ffab1a"),
    ("reseau", "Wi-Fi", "wifi", "#17a5f5"),
    ("reste", T("Tout le reste", "Everything else"), "reglages", "#5b677b"),
    ("infos", T("À propos", "About"), "info", "#76839a"),
]
# Les pages du centre de configuration de GNOME.
RESTE = [
    ("bluetooth", "Bluetooth", T("Casques, souris, manettes", "Headphones, mice, controllers")),
    ("sound", T("Son", "Sound"), T("Haut-parleurs et micro", "Speakers and microphone")),
    ("power", T("Batterie et veille", "Battery and sleep"), T("Économie d'énergie, mise en veille", "Power saving, suspend")),
    ("notifications", "Notifications", T("Quelles applis peuvent prévenir", "Which apps may notify you")),
    ("applications", "Applications", T("Applis par défaut et autorisations", "Default apps and permissions")),
    ("keyboard", T("Clavier", "Keyboard"), T("Langue des touches et raccourcis", "Layout and shortcuts")),
    ("mouse", T("Souris et pavé tactile", "Mouse and touchpad"), T("Vitesse, défilement, gestes", "Speed, scrolling, gestures")),
    ("printers", T("Imprimantes", "Printers"), T("Ajouter ou retirer une imprimante", "Add or remove a printer")),
    ("network", T("Réseau", "Network"), T("Câble, VPN, proxy", "Wired, VPN, proxy")),
    ("privacy", T("Confidentialité", "Privacy"), T("Verrouillage, caméra, micro", "Screen lock, camera, microphone")),
    ("universal-access", T("Accessibilité", "Accessibility"), T("Texte plus grand, contraste, lecteur d'écran", "Larger text, contrast, screen reader")),
    ("system", T("Système", "System"), T("Langue, date et heure, utilisateurs", "Language, date and time, users")),
]


def cles(schema):
    s = Gio.SettingsSchemaSource.get_default().lookup(schema, True)
    return Gio.Settings.new(schema) if s else None


CLE = "/run/live/medium/live/filesystem.squashfs"  # present seulement quand on demarre depuis la cle


def vitesse(ouvre, duree):
    """Mo par seconde, en lisant au plus 64 Mo ou `duree` secondes."""
    with ouvre() as f:
        debut, lu = time.monotonic(), 0
        while lu < 64_000_000 and time.monotonic() - debut < duree and (m := f.read(1 << 18)):
            lu += len(m)
        return lu / 1e6 / max(time.monotonic() - debut, .001)


def graphismes():
    """La carte qui dessine l'ecran. Sans pilote, le processeur fait tout et le bureau est lent : autant le voir ici."""
    cartes = [os.path.realpath(c) for c in sorted(glob.glob("/sys/class/drm/renderD*/device"))]
    if not cartes:
        return T("Aucun pilote, le processeur fait tout", "No driver, the processor does it all")
    def nom(c):
        m = re.search(r"ID_MODEL_FROM_DATABASE=(.*)", subprocess.run(["udevadm", "info", "-q", "property", "-p", c], capture_output=True, text=True).stdout)
        return re.sub(r".*\[(.*)\].*", r"\1", m[1]) if m else os.path.basename(os.path.realpath(c + "/driver"))
    return ", ".join(map(nom, cartes))


def processeur():
    """La frequence atteinte apres une demi-seconde d'effort : un PC trop chaud ou bride reste tres bas."""
    fin = time.monotonic() + .5
    while time.monotonic() < fin:
        pass
    f = [int(open(x).read()) for x in glob.glob("/sys/devices/system/cpu/cpu*/cpufreq/scaling_cur_freq")]
    return nombre(max(f) / 1e6) + " GHz" if f else "?"


# Ce que les applis reveillent en s'ouvrant. Si l'un ne repond pas, elles attendent 25 secondes ou plus.
SERVICES = ["org.freedesktop.portal.Desktop", "org.freedesktop.impl.portal.PermissionStore", "org.a11y.Bus", "org.gtk.vfs.Daemon", "org.gtk.vfs.UDisks2VolumeMonitor"]


def nombre(v):
    return f"{v:.1f}".replace(".", "," if FR else ".")


def services():
    """Le plus lent a repondre, et en combien de temps."""
    bus, pire = Gio.bus_get_sync(Gio.BusType.SESSION), (0, "")
    for s in SERVICES:
        debut = time.monotonic()
        try:
            bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "StartServiceByName", GLib.Variant("(su)", (s, 0)), None, Gio.DBusCallFlags.NONE, 60000)
        except GLib.Error as e:
            print("teraoctet :", s, e.message)
        pire = max(pire, (time.monotonic() - debut, s.split(".")[-1]))
    return nombre(pire[0]) + " s" + (f" ({pire[1]})" if pire[0] > 1 else "")


def vitesses():
    """La cle ou le disque, Internet, les services et le processeur : de quoi trouver ce qui ralentit un PC sur une seule photo."""
    def disque():
        f = open(CLE if os.path.exists(CLE) else max((x for x in glob.glob("/boot/*-*") if os.access(x, os.R_OK)), key=os.path.getsize), "rb", buffering=0)
        os.posix_fadvise(f.fileno(), 0, 0, os.POSIX_FADV_DONTNEED)  # sinon on mesurerait la memoire
        return f
    def essaie(ouvre, duree):
        debut = time.monotonic()
        try:
            f = ouvre()
            attente = time.monotonic() - debut
            return nombre(vitesse(lambda: f, duree)) + T(" Mo/s", " MB/s"), attente
        except (OSError, ValueError):
            return T("pas de réponse", "no answer"), time.monotonic() - debut
    net, attente = essaie(lambda: urllib.request.urlopen("https://dl.flathub.org/repo/appstream/x86_64/appstream.xml.gz", timeout=8), 8)
    return [(T("Clé USB", "USB drive") if os.path.exists(CLE) else T("Disque", "Disk"), essaie(disque, 5)[0]),
            ("Internet", net + T(", réponse en ", ", answer in ") + nombre(attente) + " s"),
            ("Services", services()), (T("Processeur", "Processor"), processeur())]


class Fenetre(Adw.ApplicationWindow):
    STYLE = """
.mur { padding: 0; border-radius: 20px; background: none; box-shadow: none; }
.mur picture { border-radius: 18px; }
.mur:checked > box > .cadre { box-shadow: 0 0 0 3px var(--view-bg-color), 0 0 0 6px #1b66f5; }
.cadre { border-radius: 18px; }
.curseur { min-width: 220px; }
.curseur trough { min-height: 34px; border-radius: 17px; background-color: var(--creux2); }
.curseur trough highlight { min-height: 34px; border-radius: 17px; background-color: #1b66f5; }
.curseur trough slider { min-width: 24px; min-height: 24px; margin: 0; border: 5px solid #1b66f5; background-color: white; border-radius: 99px; box-shadow: none; }
"""

    def __init__(self, app):
        super().__init__(application=app, title=T("Paramètres", "Settings"), default_width=px(860), default_height=px(560))
        self.set_size_request(px(660), px(420))
        self.tera = Gio.Settings.new("org.teraoctet")
        self.inter = Gio.Settings.new("org.gnome.desktop.interface")
        self.fond = Gio.Settings.new("org.gnome.desktop.background")
        self.essai = Gtk.CssProvider()
        Gtk.StyleContext.add_provider_for_display(self.get_display(), self.essai, Gtk.STYLE_PROVIDER_PRIORITY_USER + 1)

        self.liste = Gtk.ListBox(css_classes=["navigation-sidebar"], selection_mode=Gtk.SelectionMode.BROWSE)
        self.liste.set_margin_start(8)
        self.liste.set_margin_end(8)
        couleurs = Gtk.CssProvider()
        couleurs.load_from_string("\n".join(f".puce-{k} {{ background-color: {c}; }}" for k, _n, _t, c in SECTIONS))
        Gtk.StyleContext.add_provider_for_display(self.get_display(), couleurs, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
        for k, n, t, _c in SECTIONS:
            p = boite(trait(t, 18), classes=["puce", f"puce-{k}"], valign=Gtk.Align.CENTER)
            p.get_first_child().set_margin_start(px(5))
            r = Gtk.ListBoxRow(child=boite(p, texte(n), espace=12))
            r.cle = k
            self.liste.append(r)
        self.titre = texte("", "titre", hexpand=True)
        self.pile = Gtk.Stack(transition_type=Gtk.StackTransitionType.SLIDE_UP_DOWN, transition_duration=280, vexpand=True)
        self.pages = {}
        self.liste.connect("row-selected", lambda _l, r: r and self._montre(r.cle))
        gauche = boite(entete(), Gtk.ScrolledWindow(child=self.liste, vexpand=True, hscrollbar_policy=Gtk.PolicyType.NEVER), vertical=True, classes=["lateral"])
        droite = boite(entete(gauche=self.titre, feux=False), self.pile, vertical=True, hexpand=True)
        self.set_content(boite(gauche, droite))
        self.liste.select_row(self.liste.get_row_at_index(0))

    def va(self, page, _cl=None):
        for i, s in enumerate(SECTIONS):
            if s[0] == page:
                self.liste.select_row(self.liste.get_row_at_index(i))

    def _montre(self, k):
        if k not in self.pages:
            self.pages[k] = defile(getattr(self, "page_" + k)(), large=720)
            self.pile.add_named(self.pages[k], k)
        self.titre.set_label(next(s[1] for s in SECTIONS if s[0] == k))
        self.pile.set_visible_child_name(k)

    # --- Aspect ---
    def page_fond(self):
        g = Gtk.FlowBox(max_children_per_line=3, min_children_per_line=3, column_spacing=px(14), row_spacing=px(14), selection_mode=Gtk.SelectionMode.NONE, homogeneous=True)
        ici = self.fond.get_string("picture-uri")
        premier = None
        for k, n in (("aube", T("Aube", "Dawn")), ("midi", T("Midi", "Noon")), ("nuit", T("Nuit", "Night"))):
            uri = f"file://{FONDS}/{k}.jpg"
            im = Gtk.Picture.new_for_filename(f"/usr/share/teraoctet/images/{k}-mini.jpg")
            im.set_content_fit(Gtk.ContentFit.COVER)
            im.set_size_request(px(130), px(81))
            im.set_hexpand(True)
            cadre = boite(im, classes=["cadre"], overflow=Gtk.Overflow.HIDDEN)
            b = Gtk.ToggleButton(css_classes=["mur"], active=ici == uri, group=premier, child=boite(cadre, texte(n, "nom", xalign=.5), vertical=True, espace=10))
            premier = premier or b
            b.connect("toggled", lambda b, u=uri: b.get_active() and self._peint(u))
            g.append(b)
        sombre = self.inter.get_string("color-scheme") == "prefer-dark"
        return boite(
            g,
            boite(vertical=True, height_request=20),
            bloc(
                ligne(T("Une autre image", "Another picture"), T("Choisis une photo de ton PC", "Pick a photo from your PC"), bouton(T("Choisir…", "Choose…"), "obtenir", self._choisit)),
                ligne(T("Couleur des fenêtres", "Window colour"), T("Blanc le jour, noir si tu préfères", "White, or black if you prefer"),
                      segment([("default", T("Claires", "Light")), ("prefer-dark", T("Sombres", "Dark"))], "prefer-dark" if sombre else "default", self._theme))),
            vertical=True)

    def _peint(self, uri):
        for c in ("picture-uri", "picture-uri-dark"):
            self.fond.set_string(c, uri)
        Gio.Settings.new("org.gnome.desktop.screensaver").set_string("picture-uri", uri)

    def _choisit(self):
        f = Gtk.FileFilter(name="Images", mime_types=["image/*"])
        d = Gtk.FileDialog(title=T("Choisir une image", "Choose a picture"), default_filter=f)

        def fini(d, r):
            try:
                self._peint(d.open_finish(r).get_uri())
            except GLib.Error:
                pass  # fenetre fermee sans choisir
        d.open(self, None, fini)

    def _theme(self, v):
        self.inter.set_string("color-scheme", v)
        self.inter.set_string("gtk-theme", "Teraoctet-sombre" if v == "prefer-dark" else "Teraoctet")

    def _style(self, cle, v):
        self.tera.set_int(cle, int(v))
        t = f":root {{ --window-radius: {self.tera.get_int('coins')}px; --feu: {self.tera.get_int('feux')}px; }}\nwindow.csd.maximized, window.csd.fullscreen {{ --window-radius: 0px; }}\n"
        self.essai.load_from_string(t)
        d = os.path.join(GLib.get_user_config_dir(), "gtk-4.0")
        os.makedirs(d, exist_ok=True)
        with open(os.path.join(d, "teraoctet.css"), "w") as f:
            f.write("/* Ecrit par Parametres. */\n" + t)

    def _regle(self, cle, v):
        self.tera.set_string(cle, v)

    def page_fenetres(self):
        return boite(
            bloc(
                ligne(T("Coins", "Corners"), T("Pour toutes les fenêtres", "For every window"),
                      segment([(14, T("Discrets", "Subtle")), (22, T("Ronds", "Round")), (32, T("Très ronds", "Very round"))], self.tera.get_int("coins"), lambda v: self._style("coins", v))),
                ligne(T("Boutons rouge, jaune, vert", "Red, yellow, green buttons"), T("En haut à gauche, partout", "Top left, everywhere"),
                      segment([(12, T("Petits", "Small")), (14, T("Moyens", "Medium")), (17, T("Grands", "Large"))], self.tera.get_int("feux"), lambda v: self._style("feux", v)))),
            texte(T("Les applis déjà ouvertes prennent le nouveau style quand tu les rouvres.", "Open apps pick up the new style when you reopen them."), "gris", "petit", wrap=True, margin_start=18),
            vertical=True)

    def page_dock(self):
        forme = self.inter.get_string("icon-theme")
        return boite(
            bloc(
                ligne(T("Taille", "Size"), T("Il s'adapte déjà à ton écran", "It already fits your screen"),
                      segment([("petit", T("Petit", "Small")), ("moyen", T("Moyen", "Medium")), ("grand", T("Grand", "Large"))], self.tera.get_string("dock"), lambda v: self._regle("dock", v))),
                ligne("Transparence" if FR else "Transparency", T("On voit le fond à travers", "The wallpaper shows through"),
                      segment([("cristal", T("Cristal", "Crystal")), ("verre", T("Verre", "Glass")), ("givre", T("Givré", "Frosted"))], self.tera.get_string("verre"), lambda v: self._regle("verre", v))),
                ligne(T("Appli ouverte", "Open app"), T("Le témoin sous l'icône", "The mark under the icon"),
                      segment([("barre", T("Barre", "Bar")), ("point", "Points" if FR else "Dots"), ("socle", T("Socle", "Plate"))], self.tera.get_string("temoin"), lambda v: self._regle("temoin", v)))),
            bloc(ligne(T("Forme des icônes", "Icon shape"), T("Dans le dock et le panneau des applis", "In the dock and the app panel"),
                       segment([("Teraoctet-ronde", T("Plus ronde", "Rounder")), ("Teraoctet", "Samsung"), ("Teraoctet-carree", T("Plus carrée", "Squarer"))], forme, lambda v: self.inter.set_string("icon-theme", v)))),
            texte(T("Pour changer l'ordre des icônes, fais-les glisser dans le dock.", "To reorder icons, drag them in the dock."), "gris", "petit", wrap=True, margin_start=18),
            vertical=True)

    def page_anim(self):
        marche = Gtk.Switch(active=self.inter.get_boolean("enable-animations"))
        self.inter.bind("enable-animations", marche, "active", Gio.SettingsBindFlags.DEFAULT)
        return bloc(
            ligne("Animations", T("Coupe tout sur un PC vraiment lent", "Turn off on a very slow PC"), marche),
            ligne(T("Caractère", "Character"), T("La vivacité de tous les mouvements", "How lively every movement feels"),
                  segment([("calme", T("Calme", "Calm")), ("fluide", T("Fluide", "Fluid")), ("rebond", T("Rebond", "Bouncy"))], self.tera.get_string("caractere"), lambda v: self._regle("caractere", v))),
            ligne(T("Ouvrir et réduire", "Open and minimise"), T("Réduis cette fenêtre pour essayer", "Minimise this window to try"),
                  segment([("place", T("Place vide", "Empty spot")), ("attrape", T("Attraper", "Catch")), ("aspire", T("Aspirer", "Pull in"))], self.tera.get_string("trajet"), lambda v: self._regle("trajet", v))))

    # --- Le PC ---
    def _taille(self):
        """Agrandir ou reduire tout ce qui s'affiche. Avec deux ecrans, ca se passe dans « Resolution et ecrans »."""
        def etat():
            return p.call_sync("GetCurrentState", None, 0, -1, None).unpack()
        try:
            p = Gio.DBusProxy.new_for_bus_sync(Gio.BusType.SESSION, 0, None, "org.gnome.Mutter.DisplayConfig", "/org/gnome/Mutter/DisplayConfig", "org.gnome.Mutter.DisplayConfig", None)
            _serie, ecrans, places, _ = etat()
        except GLib.Error:
            return None
        mode = next((m for m in ecrans[0][1] if m[6].get("is-current")), None) if len(ecrans) == len(places) == 1 else None
        choix = [s for s in mode[5] if min(mode[1:3]) / s >= 640][:4] if mode else []
        if len(choix) < 2:
            return None
        ici = lambda places: min(choix, key=lambda s: abs(s - places[0][2]))

        def pose(s):
            serie, _e, places, _ = etat()
            if s != ici(places):
                # 2 : garde le choix. GNOME demande une confirmation, et revient tout seul sans reponse.
                p.call("ApplyMonitorsConfig", GLib.Variant("(uua(iiduba(ssa{sv}))a{sv})", (serie, 2, [(0, 0, s, places[0][3], True, [(ecrans[0][0][0], mode[0], {})])], {})), 0, -1, None, None)
        b = segment([(s, f"{s * 100:.0f} %") for s in choix], ici(places), pose)

        def suit(_p, _qui, signal, _v):
            if signal == "MonitorsChanged" and len(etat()[2]) == 1:
                list(b)[choix.index(ici(etat()[2]))].set_active(True)
        p.connect("g-signal", suit)
        return ligne(T("Taille de l'interface", "Interface size"), T("Plus petit, on voit plus de choses à la fois", "Smaller shows more at once"), b)

    def page_ecran(self):
        l = [x for x in [self._taille()] if x]
        try:
            p = Gio.DBusProxy.new_for_bus_sync(Gio.BusType.SESSION, 0, None, "org.gnome.SettingsDaemon.Power", "/org/gnome/SettingsDaemon/Power", "org.gnome.SettingsDaemon.Power.Screen", None)
            v = p.get_cached_property("Brightness")
        except GLib.Error:
            v = None
        if v and v.unpack() >= 0:
            c = Gtk.Scale.new_with_range(Gtk.Orientation.HORIZONTAL, 5, 100, 1)
            c.add_css_class("curseur")
            c.set_value(v.unpack())
            c.connect("value-changed", lambda c: p.call("org.freedesktop.DBus.Properties.Set", GLib.Variant("(ssv)", ("org.gnome.SettingsDaemon.Power.Screen", "Brightness", GLib.Variant("i", int(c.get_value())))), 0, -1, None, None))
            l.append(ligne(T("Luminosité", "Brightness"), "", c))
        nuit = cles("org.gnome.settings-daemon.plugins.color")
        if nuit:
            s = Gtk.Switch()
            nuit.bind("night-light-enabled", s, "active", Gio.SettingsBindFlags.DEFAULT)
            self._nuit = nuit
            l.append(ligne(T("Confort des yeux", "Night light"), T("Couleurs plus chaudes le soir", "Warmer colours in the evening"), s))
        l.append(ligne(T("Résolution et écrans", "Resolution and displays"), T("Taille de l'image, deuxième écran", "Image size, second display"), bouton(T("Ouvrir", "Open"), "obtenir", lambda: lance("gnome-control-center", "display"))))
        return bloc(*l)

    def page_reseau(self):
        s = Gtk.Switch()
        l = ligne("Wi-Fi", "", s)
        autre = ligne(T("Choisir un réseau", "Choose a network"), T("Mot de passe, réseaux cachés", "Password, hidden networks"), bouton(T("Ouvrir", "Open"), "obtenir", lambda: lance("gnome-control-center", "wifi")))
        try:
            gi_nm()
            from gi.repository import NM
            c = self._nm = NM.Client.new(None)
        except (ImportError, ValueError, GLib.Error):
            l.detail.set_label(T("Réseau indisponible", "Network unavailable"))
            l.detail.set_visible(True)
            s.set_sensitive(False)
            return bloc(l)
        carte = any(d.get_device_type() == NM.DeviceType.WIFI for d in c.get_devices())

        def maj(*_):
            a, on = c.get_primary_connection(), c.props.wireless_enabled
            if not carte:
                t = T("Pas de carte Wi-Fi sur ce PC", "No Wi-Fi card in this PC")
            elif not on:
                t = T("Désactivé", "Off")
            elif a and a.get_connection_type() == "802-11-wireless":
                t = T("Connecté à ", "Connected to ") + a.get_id()
            else:
                t = T("Pas connecté", "Not connected")
            l.detail.set_label(t)
            l.detail.set_visible(True)
            if s.get_active() != on:
                s.set_active(on)
        c.connect("notify::primary-connection", maj)
        c.connect("notify::wireless-enabled", maj)
        s.set_sensitive(carte)
        maj()
        s.connect("notify::active", lambda *_: c.props.wireless_enabled != s.get_active() and setattr(c.props, "wireless_enabled", s.get_active()))
        return bloc(l, autre) if carte else bloc(l)

    def page_reste(self):
        return bloc(*[ligne(n, d, bouton(T("Ouvrir", "Open"), "obtenir", lambda k=k: lance("gnome-control-center", k))) for k, n, d in RESTE])

    def page_infos(self):
        os_ = dict(re.findall(r'^(\w+)="?([^"\n]*)"?$', open("/etc/os-release").read(), re.M))
        lire = lambda f, r: (re.search(r, open(f).read()) or [None, "?"])[1].strip()
        mem = round(int(lire("/proc/meminfo", r"MemTotal:\s*(\d+)")) / 1024 / 1024)
        v = lambda t: texte(t, "gris", xalign=1, ellipsize=Pango.EllipsizeMode.END, max_width_chars=40)
        rang = lambda n, t: ligne(n, "", v(t))
        haut = boite(
            Gtk.Image(icon_name="teraoctet", pixel_size=px(104), margin_bottom=px(10), css_classes=["icone"]),
            texte("Teraoctet", "t26", xalign=.5), texte("Version " + os_.get("PRETTY_NAME", "").replace("Teraoctet ", ""), "gris", xalign=.5),
            vertical=True, espace=2, margin_top=10, margin_bottom=24)
        return boite(haut, bloc(
            rang(T("Nom du PC", "PC name"), GLib.get_host_name()),
            rang(T("Processeur", "Processor"), re.sub(r"\((R|TM)\)|CPU|\s@.*", "", lire("/proc/cpuinfo", r"model name\s*:\s*(.*)"))),
            rang(T("Graphismes", "Graphics"), graphismes()),
            rang(T("Mémoire", "Memory"), f"{mem} Go" if FR else f"{mem} GB"),
            rang("Base", f"Debian {os_.get('VERSION_ID', '13')}"),
            rang("Applications", T("Debian et Flathub", "Debian and Flathub"))),
            self._vitesse(), *self._bureau(), vertical=True)

    def _vitesse(self):
        def mesure():
            b.set_sensitive(False)
            l.detail.set_label(T("Mesure en cours…", "Measuring…"))
            en_fond(vitesses, fini)
        def fini(r, e):
            b.set_sensitive(True)
            l.detail.set_label("\n".join(f"{n} : {v}" if FR else f"{n}: {v}" for n, v in r) if r else str(e))
        b = bouton(T("Mesurer", "Measure"), "obtenir", mesure)
        l = ligne(T("Vitesse", "Speed"), T("Trouver ce qui ralentit ce PC", "Find what slows this PC down"), b)
        return bloc(l)

    def _bureau(self):
        """Passer du bureau de Teraoctet a celui de GNOME, garde en secours, et revenir."""
        if not os.path.exists("/usr/bin/teraoctet-bureau") or not os.path.exists("/usr/share/wayland-sessions/gnome.desktop"):
            return []
        neuf = "Teraoctet" in os.environ.get("XDG_CURRENT_DESKTOP", "")

        def change(_d, r):
            if r != "oui":
                return
            try:
                Gio.bus_get_sync(Gio.BusType.SYSTEM).call_sync("org.freedesktop.Accounts", f"/org/freedesktop/Accounts/User{os.getuid()}", "org.freedesktop.Accounts.User",
                                                               "SetSession", GLib.Variant("(s)", ("gnome" if neuf else "teraoctet",)), None, Gio.DBusCallFlags.NONE, 10000)
            except GLib.Error as e:
                l.detail.set_label(e.message)
                return
            lance("pkill", "-TERM", "-u", str(os.getuid()), "-x", "teraoctet-burea") if neuf else lance("gnome-session-quit", "--logout", "--no-prompt")

        def demande():
            d = Adw.AlertDialog(heading=T("Changer de bureau ?", "Switch desktops?"),
                                body=T("Tes applis ouvertes vont se fermer : enregistre d'abord ton travail. Tu pourras revenir au même endroit.",
                                       "Your open apps will close: save your work first. You can switch back from the same place."))
            d.add_response("non", T("Annuler", "Cancel"))
            d.add_response("oui", T("Changer", "Switch"))
            d.set_response_appearance("oui", Adw.ResponseAppearance.SUGGESTED)
            d.set_default_response("oui")
            d.connect("response", change)
            d.present(self)
        l = ligne(T("Ancien bureau", "Old desktop"), T("Celui de GNOME. Il prend plus de mémoire : garde-le pour dépanner.", "The GNOME one. It uses more memory: keep it as a backup."), bouton(T("Changer", "Switch"), "discret", demande)) if neuf else ligne(
            T("Nouveau bureau", "New desktop"), T("Celui de Teraoctet, plus léger", "The Teraoctet one, which is lighter"), bouton(T("Changer", "Switch"), "obtenir", demande))
        return [bloc(l)]


def gi_nm():
    import gi
    gi.require_version("NM", "1.0")


if __name__ == "__main__":
    import sys
    sys.exit(Appli("org.teraoctet.Parametres", Fenetre).run(sys.argv))
