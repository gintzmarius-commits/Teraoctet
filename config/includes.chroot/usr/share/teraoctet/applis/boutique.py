"""Boutique : les applis de Flathub. Une selection d'abord, la recherche pour tout le reste."""
import gzip
import html
import json
import os
import queue
import subprocess
import sys
import threading
import time
import unicodedata
import urllib.parse
import urllib.request
import weakref
import xml.etree.ElementTree as ET

LANGUE = "{http://www.w3.org/XML/1998/namespace}lang"


def indexe(dossier, sortie, langue):
    """Le catalogue de Flathub (45 Mo de XML) reduit a ce que la Boutique affiche. Tourne dans son propre processus."""
    def mot(c, nom):
        t = {e.get(LANGUE, ""): e for e in c.findall(nom)}
        e = t.get(langue, t.get("", None))
        return " ".join("".join(e.itertext()).split()) if e is not None else ""

    def paragraphes(c):
        t = {e.get(LANGUE, ""): e for e in c.findall("description")}
        e = t.get(langue, t.get("", None))
        if e is None:
            return ""
        return "\n\n".join(("•  " if p.tag == "li" else "") + " ".join("".join(p.itertext()).split()) for p in e.iter() if p.tag in ("p", "li") and p.get(LANGUE, langue) == langue)

    applis = {}
    with gzip.open(os.path.join(dossier, "appstream.xml.gz")) as f:
        for _, c in ET.iterparse(f):
            if c.tag != "component":
                continue
            ref = c.findtext("bundle") or ""
            if c.get("type") in ("desktop", "desktop-application") and ref.startswith("app/"):
                vues = []
                for s in c.iterfind("screenshots/screenshot"):
                    tailles = sorted((abs(int(i.get("width") or 0) - 750), i.text) for i in s.findall("image") if i.text and i.get("type") == "thumbnail")
                    if tailles:
                        vues.append(tailles[0][1])
                applis[ref.split("/")[1]] = {
                    "ref": ref, "nom": mot(c, "name"), "quoi": mot(c, "summary"), "texte": paragraphes(c), "vues": vues[:4],
                    "qui": c.findtext("developer/name") or c.findtext("developer_name") or "", "licence": c.findtext("project_license") or "",
                    "jeu": any(k.text == "Game" for k in c.iterfind("categories/category")), "mots": " ".join(k.text or "" for k in c.iterfind("keywords/keyword")),
                }
            c.clear()
    os.makedirs(os.path.dirname(sortie), exist_ok=True)
    with open(sortie + ".tmp", "w", encoding="utf-8") as f:
        json.dump({"source": os.path.realpath(dossier), "applis": applis}, f, ensure_ascii=False)
    os.replace(sortie + ".tmp", sortie)


if len(sys.argv) == 5 and sys.argv[1] == "--indexe":
    indexe(*sys.argv[2:])
    sys.exit()

from commun import *  # noqa: E402
import gi  # noqa: E402

gi.require_version("Flatpak", "1.0")
from gi.repository import Flatpak  # noqa: E402

# Nom, genre, editeur, licence, texte : ecrits a la main, affiches meme sans Internet.
CHOIX = {
    "org.kde.krita": ("Krita", T("Dessin et peinture", "Drawing and painting"), "KDE", "GPL 3", T("Un vrai atelier de peinture : des dizaines de pinceaux, des calques, et la tablette graphique reconnue. Gratuit, sans abonnement.", "A real painting studio: dozens of brushes, layers, and full graphics tablet support. Free, no subscription.")),
    "org.videolan.VLC": ("VLC", T("Lecteur vidéo", "Video player"), "VideoLAN", "GPL 2", T("Lit presque tous les fichiers vidéo et audio sans rien installer d'autre.", "Plays almost every video and audio file without installing anything else.")),
    "org.libreoffice.LibreOffice": ("LibreOffice", T("Bureautique", "Office"), "The Document Foundation", "MPL 2", T("Traitement de texte, tableur et diaporama. Ouvre les fichiers Word, Excel et PowerPoint.", "Documents, spreadsheets and slides. Opens Word, Excel and PowerPoint files.")),
    "com.spotify.Client": ("Spotify", T("Musique", "Music"), "Spotify", T("Propriétaire", "Proprietary"), T("Tes playlists et tes podcasts, avec ton compte habituel.", "Your playlists and podcasts, with your usual account.")),
    "org.telegram.desktop": ("Telegram", T("Messagerie", "Messaging"), "Telegram", "GPL 3", T("Tes discussions sur le téléphone et sur le PC, synchronisées.", "Your chats on phone and PC, in sync.")),
    "org.kde.kdenlive": ("Kdenlive", T("Montage vidéo", "Video editing"), "KDE", "GPL 3", T("Monte tes vidéos sur plusieurs pistes, avec effets et titres.", "Edit videos on several tracks, with effects and titles.")),
    "com.obsproject.Studio": ("OBS Studio", T("Enregistrement d'écran", "Screen recording"), "OBS Project", "GPL 2", T("Filme ton écran ou diffuse en direct, avec plusieurs sources.", "Record your screen or stream live, with several sources.")),
    "org.audacityteam.Audacity": ("Audacity", T("Son", "Sound"), "Audacity", "GPL 3", T("Enregistre, coupe et nettoie du son en quelques clics.", "Record, cut and clean up sound in a few clicks.")),
    "org.inkscape.Inkscape": ("Inkscape", T("Dessin vectoriel", "Vector drawing"), "Inkscape", "GPL 3", T("Logos, affiches et découpes : tout reste net, quelle que soit la taille.", "Logos, posters and cut-outs: everything stays sharp at any size.")),
    "net.supertuxkart.SuperTuxKart": ("SuperTuxKart", T("Jeu de course", "Racing game"), "SuperTuxKart", "GPL 3", T("Des courses de karts, seul ou à plusieurs, même sur un PC modeste.", "Kart races, alone or with friends, even on a modest PC.")),
}
RAYONS = [
    (T("Pour créer", "To create"), "org.gimp.GIMP org.blender.Blender org.darktable.Darktable org.shotcut.Shotcut org.musescore.MuseScore io.lmms.LMMS"),
    (T("Pour l'école et le travail", "For school and work"), "net.thunderbird.Thunderbird org.mozilla.thunderbird org.geogebra.GeoGebra net.ankiweb.Anki com.github.xournalpp.xournalpp md.obsidian.Obsidian com.visualstudio.code"),
    (T("Pour discuter", "To chat"), "com.discordapp.Discord org.signal.Signal us.zoom.Zoom im.riot.Riot com.slack.Slack com.rtosta.zapzap"),
]
# Deux mots en francais pour chaque appli mise en avant : Flathub n'a souvent que l'anglais.
GENRES = {} if not FR else {
    "org.gimp.GIMP": "Retouche photo", "org.blender.Blender": "Création 3D", "org.darktable.Darktable": "Photos RAW", "org.shotcut.Shotcut": "Montage vidéo facile", "org.musescore.MuseScore": "Partitions", "io.lmms.LMMS": "Composer de la musique",
    "net.thunderbird.Thunderbird": "Mails", "org.mozilla.thunderbird": "Mails", "org.geogebra.GeoGebra": "Maths et géométrie", "net.ankiweb.Anki": "Cartes pour réviser", "com.github.xournalpp.xournalpp": "Notes au stylet", "md.obsidian.Obsidian": "Notes reliées", "com.visualstudio.code": "Éditeur de code",
    "com.discordapp.Discord": "Salons vocaux et texte", "org.signal.Signal": "Messagerie privée", "us.zoom.Zoom": "Visioconférence", "im.riot.Riot": "Messagerie libre", "com.slack.Slack": "Messagerie d'équipe", "com.rtosta.zapzap": "WhatsApp sur le PC",
    "com.valvesoftware.Steam": "Ta bibliothèque Steam", "org.luanti.luanti": "Monde de blocs", "org.supertuxproject.SuperTux": "Jeu de plateforme", "com.play0ad.zeroad": "Stratégie antique", "org.hedgewars.Hedgewars": "Bataille de hérissons", "org.openttd.OpenTTD": "Réseaux de transport",
    "org.xonotic.Xonotic": "Jeu de tir rapide", "io.github.endless_sky.endless_sky": "Exploration spatiale", "com.github.Anuken.Mindustry": "Usines et défense", "com.heroicgameslauncher.hgl": "Jeux Epic, GOG et Amazon", "net.lutris.Lutris": "Tous tes jeux réunis",
}
NOMS = {"org.gimp.GIMP": "GIMP", "org.darktable.Darktable": "Darktable", "org.signal.Signal": "Signal"}
JEUX = "net.supertuxkart.SuperTuxKart com.valvesoftware.Steam org.luanti.luanti org.supertuxproject.SuperTux com.play0ad.zeroad org.hedgewars.Hedgewars org.openttd.OpenTTD org.xonotic.Xonotic io.github.endless_sky.endless_sky com.github.Anuken.Mindustry com.heroicgameslauncher.hgl net.lutris.Lutris"
ONGLETS = [("decouvrir", T("Découvrir", "Discover")), ("jeux", T("Jeux", "Games")), ("installees", T("Installées", "Installed")), ("maj", T("Mises à jour", "Updates"))]
CACHE = os.path.join(GLib.get_user_cache_dir(), "teraoctet", "boutique.json")


def simple(t):
    return "".join(c for c in unicodedata.normalize("NFD", t.lower()) if not unicodedata.combining(c))


def dit(e):
    """Une erreur en mots de tous les jours."""
    t = str(getattr(e, "message", e))
    if not Gio.NetworkMonitor.get_default().get_network_available() or "resolve" in t or "onnect" in t:
        return T("Pas de connexion à Internet.", "No Internet connection.")
    if "space" in t:
        return T("Il n'y a plus assez de place sur le disque.", "Not enough disk space.")
    return T("Ça n'a pas marché : ", "That did not work: ") + t.strip().split("\n")[-1][:160]


class Obtenir(Gtk.Button):
    """Installer, puis l'avancement qui remplit le bouton, puis Ouvrir."""

    def __init__(self, fen, ident):
        super().__init__(css_classes=["obtenir"], valign=Gtk.Align.CENTER)
        self.fen, self.ident, self.part = fen, ident, 0
        self.connect("clicked", lambda _b: fen.clic(ident))
        fen.boutons.add(self)
        self.maj()

    def maj(self):
        p = self.fen.en_cours.get(self.ident)
        self.part = p or 0
        self.set_label(f"{int(p)} %" if p is not None else T("Ouvrir", "Open") if self.ident in self.fen.installees else T("Installer", "Install"))
        self.queue_draw()

    def do_snapshot(self, s):
        if self.part:
            l, h = self.get_width() + 32, self.get_height()
            r = Gsk.RoundedRect()
            r.init_from_rect(Graphene.Rect().init(-16, 0, l, h), 18)
            s.push_rounded_clip(r)
            s.append_color(TEINTE, Graphene.Rect().init(-16, 0, l * self.part / 100, h))
            s.pop()
        Gtk.Button.do_snapshot(self, s)


TEINTE = Gdk.RGBA()
TEINTE.parse("rgba(27,102,245,.28)")


class Fenetre(Adw.ApplicationWindow):
    STYLE = """
.onglet { min-height: 36px; padding: 0 13px; border-radius: 18px; background: none; box-shadow: none; font-weight: 500; color: color-mix(in srgb, currentColor 62%, transparent); }
.onglet:hover { color: var(--view-fg-color); }
.onglet:checked { font-weight: 700; color: var(--view-fg-color); background: none; }
.une picture, .vue { border-radius: 20px; }
.rang { border-bottom: 1px solid var(--ligne); min-height: 64px; }
.une .rang { border: none; }
.vers { padding: 6px 4px; border-radius: 16px; background: none; box-shadow: none; font-weight: 400; }
.vers:active image, .vers:active overlay { transform: scale(0.92); }
.vers image { transition: transform 180ms; }
.fait { border-top: 1px solid var(--ligne); min-height: 44px; }
flowbox.liste > flowboxchild { padding: 0; border-radius: 0; background: none; }
.retour { min-height: 36px; padding: 0 12px 0 6px; border-radius: 18px; color: var(--accent-color); font-weight: 600; background: none; box-shadow: none; }
.retour:hover { background-color: var(--creux); }
"""

    def __init__(self, app):
        super().__init__(application=app, title=T("Boutique", "Store"), default_width=1000, default_height=650)
        self.set_size_request(760, 480)
        self.boutons, self.installees, self.en_cours = weakref.WeakSet(), {}, {}
        self.applis, self.icones = {}, None
        self.file = queue.Queue()
        self.page, self.onglet = None, "decouvrir"
        self.theme = Gtk.IconTheme.get_for_display(self.get_display())

        nav, premier, self.onglets = boite(espace=4), None, {}
        for k, n in ONGLETS:
            b = Gtk.ToggleButton(label=n, css_classes=["onglet"], group=premier, valign=Gtk.Align.CENTER)
            premier = premier or b
            b.connect("clicked", lambda _b, k=k: self.va_onglet(k))
            self.onglets[k] = b
            nav.append(b)
        self.cherche = Gtk.SearchEntry(placeholder_text=T("Rechercher", "Search"), css_classes=["cherche"], width_request=230, valign=Gtk.Align.CENTER, search_delay=180)
        self.cherche.connect("search-changed", lambda _e: self.montre(self.p_recherche(), 0) if self.cherche.get_text().strip() else self.page == "recherche" and self.va_onglet(self.onglet))
        self.cherche.connect("stop-search", lambda e: e.set_text(""))
        self.pile = Gtk.Stack(transition_duration=280, vexpand=True)
        self.infos = Adw.ToastOverlay(child=self.pile)
        self.set_content(boite(entete(gauche=nav, droite=self.cherche), self.infos, vertical=True))
        self.cherche.set_key_capture_widget(self)
        self.va_onglet("decouvrir")
        threading.Thread(target=self._ouvrier, daemon=True).start()
        en_fond(self._lit_installees, self._recoit_installees)
        en_fond(self._lit_catalogue, self._recoit_catalogue)

    # --- Donnees ---
    @staticmethod
    def _lit_installees():
        inst = Flatpak.Installation.new_system(None)
        return {r.get_name(): (r.get_appdata_name() or r.get_name(), r.get_appdata_summary() or "", r.format_ref()) for r in inst.list_installed_refs_by_kind(Flatpak.RefKind.APP, None)}

    def _recoit_installees(self, r, e):
        if e:
            print("boutique :", e)
            return
        self.installees = r
        for b in list(self.boutons):
            b.maj()
        if self.page == "installees":
            self.montre(self.p_installees(), 0, "installees")

    def _lit_catalogue(self, neuf=False):
        inst = Flatpak.Installation.new_system(None)
        depot = inst.get_remote_by_name("flathub", None)
        dossier = depot.get_appstream_dir(None).get_path()
        if neuf:
            inst.update_appstream_sync("flathub", None, None)
        if not os.path.exists(dossier + "/appstream.xml.gz"):
            return None
        try:
            c = json.load(open(CACHE, encoding="utf-8"))
        except (OSError, ValueError):
            c = {}
        if c.get("source") != os.path.realpath(dossier):
            subprocess.run([sys.executable, os.path.abspath(__file__), "--indexe", dossier, CACHE, "fr" if FR else ""], check=True)
            c = json.load(open(CACHE, encoding="utf-8"))
        date = depot.get_appstream_timestamp(None).query_info("time::modified", 0, None).get_attribute_uint64("time::modified")
        return c["applis"], dossier + "/icons/128x128", time.time() - date > 86400

    def _recoit_catalogue(self, r, e, neuf=False):
        if e:
            print("boutique :", e)
        vieux = True
        if r:
            self.applis, self.icones, vieux = r
            if self.page in ("decouvrir", "jeux", "recherche"):
                self.rafraichit()
        if vieux and not neuf:  # absent, ou plus vieux qu'un jour : on le telecharge sans rien bloquer
            en_fond(lambda: self._lit_catalogue(True), lambda r, e: self._recoit_catalogue(r, e, True))

    def fiche_de(self, i):
        """Nom, genre, editeur, licence, texte."""
        if i in CHOIX:
            return CHOIX[i]
        a = self.applis.get(i)
        if a:
            return NOMS.get(i, a["nom"]), GENRES.get(i, a["quoi"]), a["qui"], a["licence"], a["texte"]
        n = self.installees.get(i, (i, "", ""))
        return n[0], n[1], "", "", n[1]

    # --- Installer, ouvrir, enlever ---
    def _ouvrier(self):
        while True:
            travail, ident, suite = self.file.get()
            erreur = None
            try:
                travail(lambda p, i=ident: GLib.idle_add(self._avance, i, p))
            except Exception as x:
                erreur = x
            GLib.idle_add(self._termine, ident, suite, erreur)

    def _avance(self, ident, p):
        if ident in self.en_cours:
            self.en_cours[ident] = p
            for b in list(self.boutons):
                if b.ident == ident:
                    b.maj()

    def _termine(self, ident, suite, erreur):
        self.en_cours.pop(ident, None)
        if erreur and "cancel" not in str(erreur).lower() and "not authorized" not in str(erreur).lower():
            print("boutique :", erreur)
            self.infos.add_toast(Adw.Toast(title=html.escape(dit(erreur)), timeout=6))
        en_fond(self._lit_installees, lambda r, e: (self._recoit_installees(r, e), suite and suite(erreur)))

    def _transaction(self, ident, prepare, suite=None):
        def travail(avance):
            t = Flatpak.Transaction.new_for_installation(Flatpak.Installation.new_system(None), None)
            t.add_default_dependency_sources()
            prepare(t)

            def nouvelle(t, op, p):
                ops = t.get_operations()
                poids = [max(o.get_download_size(), 1) for o in ops]
                n = next((k for k, o in enumerate(ops) if o.get_ref() == op.get_ref()), 0)
                p.set_update_frequency(150)
                p.connect("changed", lambda p: avance(min(99, 100 * (sum(poids[:n]) + poids[n] * p.get_progress() / 100) / sum(poids))))
            t.connect("new-operation", nouvelle)
            t.connect("ready", lambda _t: True)
            t.connect("operation-error", lambda _t, _o, _e, d: bool(d & Flatpak.TransactionErrorDetails.NON_FATAL))
            t.run(None)
        self._met(ident, travail, suite)

    def _met(self, ident, travail, suite=None):
        self.en_cours[ident] = 0
        self._avance(ident, 0)
        self.file.put((travail, ident, suite))

    def clic(self, i):
        if i in self.en_cours:
            return
        if i in self.installees:
            a = Gio.DesktopAppInfo.new(i + ".desktop")
            if a:
                a.launch([], self.get_display().get_app_launch_context())
            else:
                lance("flatpak", "run", i)
            return
        ref = self.applis.get(i, {}).get("ref") or f"app/{i}/{Flatpak.get_default_arch()}/stable"
        self._transaction(i, lambda t: t.add_install("flathub", ref, None), lambda e: e or self._annonce(self.fiche_de(i)[0]))

    def _annonce(self, nom):
        if not self.is_active():
            n = Gio.Notification.new(nom)
            n.set_body(T("L'appli est installée.", "The app is installed."))
            self.get_application().send_notification(None, n)

    def enleve(self, i):
        d = Adw.AlertDialog(heading=T(f"Désinstaller {self.fiche_de(i)[0]} ?", f"Uninstall {self.fiche_de(i)[0]}?"), body=T("Tes fichiers personnels ne sont pas touchés.", "Your personal files are not touched."))
        d.add_response("non", T("Garder", "Keep"))
        d.add_response("oui", T("Désinstaller", "Uninstall"))
        d.set_response_appearance("oui", Adw.ResponseAppearance.DESTRUCTIVE)
        d.connect("response", lambda _d, r: r == "oui" and self._transaction(i, lambda t: t.add_uninstall(self.installees[i][2]), lambda _e: self.rafraichit()))
        d.present(self)

    # --- Morceaux de page ---
    def icone(self, i, taille):
        if self.theme.has_icon(i) and i in CHOIX:
            return Gtk.Image(icon_name=i, pixel_size=taille, css_classes=["icone"])
        o = Gtk.Overlay(child=Gtk.Image(icon_name="teraoctet-carreau", pixel_size=taille, css_classes=["icone"]), valign=Gtk.Align.CENTER)
        png = f"{self.icones}/{i}.png"
        dessus = Gtk.Image.new_from_file(png) if self.icones and os.path.exists(png) else Gtk.Image(icon_name=i if self.theme.has_icon(i) else "application-x-executable")
        dessus.set_pixel_size(round(taille * .7))
        dessus.set_halign(Gtk.Align.CENTER)
        dessus.set_valign(Gtk.Align.CENTER)
        o.add_overlay(dessus)
        return o

    def rangee(self, i, bouton_=None):
        nom, genre = self.fiche_de(i)[:2]
        mots = boite(texte(nom, "nom", ellipsize=Pango.EllipsizeMode.END), texte(genre, "gris", "petit", ellipsize=Pango.EllipsizeMode.END), vertical=True, valign=Gtk.Align.CENTER, hexpand=True)
        b = Gtk.Button(child=boite(self.icone(i, 52), mots, espace=14), css_classes=["vers"], hexpand=True)
        b.connect("clicked", lambda _b: self.montre(self.p_fiche(i), 1))
        return boite(b, bouton_ or Obtenir(self, i), espace=10, classes=["rang"])

    def liste(self, ids):
        f = Gtk.FlowBox(css_classes=["liste"], selection_mode=Gtk.SelectionMode.NONE, column_spacing=36, homogeneous=True, min_children_per_line=2, max_children_per_line=3, valign=Gtk.Align.START)
        for i in ids:
            r = self.rangee(i)
            r.set_size_request(280, -1)
            f.append(Gtk.FlowBoxChild(child=r, focusable=False))
        return f

    def rayon(self, titre, ids, haut=26):
        return boite(texte(titre, "t21", margin_top=haut, margin_bottom=8), self.liste(ids), vertical=True)

    def connues(self, ids):
        return [i for i in ids.split() if i in CHOIX or i in self.applis]

    def montre(self, page, sens, nom="recherche"):
        """Glisse vers la nouvelle page ; sens 0 : remplace sans bouger."""
        self.page = nom if not isinstance(page, tuple) else page[1]
        page = page[0] if isinstance(page, tuple) else page
        self.pile.set_transition_type({1: Gtk.StackTransitionType.SLIDE_LEFT, -1: Gtk.StackTransitionType.SLIDE_RIGHT}.get(sens, Gtk.StackTransitionType.NONE))
        vieilles = [p for p in self.pile]
        self.pile.add_child(page)
        self.pile.set_visible_child(page)
        GLib.timeout_add(400 if sens else 0, lambda: [self.pile.remove(p) for p in vieilles if p.get_parent() == self.pile] and False)
        for k, b in self.onglets.items():
            b.set_active(k == self.page)

    def va_onglet(self, k):
        cles = [o[0] for o in ONGLETS]
        sens = (cles.index(k) > cles.index(self.onglet)) - (cles.index(k) < cles.index(self.onglet)) if self.page in cles else -1 if self.page else 0
        self.onglet = k
        if self.cherche.get_text():
            self.cherche.set_text("")
        self.montre(getattr(self, "p_" + k)(), sens, k)

    def rafraichit(self):
        if self.page == "recherche":
            self.montre(self.p_recherche(), 0)
        elif self.page and self.page.startswith("fiche:"):
            self.montre(self.p_fiche(self.page[6:]), 0)
        elif self.page in ("decouvrir", "jeux", "installees"):
            self.montre(getattr(self, "p_" + self.page)(), 0, self.page)

    # --- Pages ---
    def p_decouvrir(self):
        im = Gtk.Picture.new_for_filename("/usr/share/teraoctet/images/toile.jpg")
        im.set_content_fit(Gtk.ContentFit.COVER)
        im.set_size_request(440, 294)
        im.set_overflow(Gtk.Overflow.HIDDEN)
        im.set_hexpand(True)
        droite = boite(texte(T("Dessine sans payer d'abonnement", "Draw without paying a subscription"), "t32", wrap=True, max_width_chars=18), texte(CHOIX["org.kde.krita"][4], "gris", wrap=True, max_width_chars=38),
                       self.rangee("org.kde.krita"), vertical=True, espace=12, valign=Gtk.Align.CENTER, width_request=360)
        b = boite(boite(im, droite, espace=32, classes=["une"]), self.rayon(T("Les indispensables", "The essentials"), [i for i in CHOIX if i != "org.kde.krita"]), vertical=True)
        for titre, ids in RAYONS:
            la = self.connues(ids)
            if la:
                b.append(self.rayon(titre, la))
        return defile(b, large=1240)

    def p_jeux(self):
        b = self.rayon(T("Pour jouer", "Play"), self.connues(JEUX), 8)
        if not self.applis:
            b.append(texte(T("D'autres jeux arrivent dès que tu es connecté à Internet.", "More games appear once you are online."), "gris", margin_top=16))
        return defile(b, large=1240)

    def p_installees(self):
        if not self.installees:
            return vide(T("Rien d'installé pour l'instant", "Nothing installed yet"), T("Les applis que tu installes depuis la Boutique arrivent ici.", "Apps you install from the Store show up here."), "bas",
                        bouton(T("Découvrir", "Discover"), "obtenir", lambda: self.va_onglet("decouvrir")))
        return defile(self.rayon(T("Sur ce PC", "On this PC"), sorted(self.installees, key=lambda i: simple(self.fiche_de(i)[0])), 8), large=1240)

    def p_maj(self):
        coque = boite(vide(T("Je regarde…", "Checking…")), vertical=True)

        def cherche():
            return [r.get_name() for r in Flatpak.Installation.new_system(None).list_installed_refs_for_update(None) if r.get_kind() == Flatpak.RefKind.APP]

        def montre(r, e):
            if coque.get_first_child():
                coque.remove(coque.get_first_child())
            if e:
                coque.append(vide(dit(e), signe="wifi"))
                return
            if not r:
                coque.append(vide(T("Tout est à jour", "Everything is up to date"), T("Teraoctet vérifie tout seul une fois par jour.", "Teraoctet checks by itself once a day."), "coche"))
                return

            def tout():
                for i in r:
                    if i in self.installees and i not in self.en_cours:
                        self._transaction(i, lambda t, i=i: t.add_update(self.installees[i][2], None, None))
            haut = boite(texte(T("À mettre à jour", "To update"), "t21", hexpand=True), bouton(T("Tout mettre à jour", "Update all"), "plein", tout), margin_top=8, margin_bottom=8)
            coque.append(defile(boite(haut, self.liste(r), vertical=True), large=1240))
        en_fond(cherche, montre)
        return coque

    def p_recherche(self):
        q = simple(self.cherche.get_text().strip())
        notes = []
        for i in {**dict.fromkeys(CHOIX), **dict.fromkeys(self.applis)}:
            nom, genre, _q, _l, long = self.fiche_de(i)
            n, g = simple(nom), simple(genre + " " + self.applis.get(i, {}).get("mots", ""))
            p = 5 * (n == q) + 3 * n.startswith(q) + 2 * (q in n) + (q in g) + (.4 if q in simple(long) else 0) + (.7 if i in CHOIX else 0)
            if p >= (1.1 if i in CHOIX else 1):
                notes.append((-p, n, i))
        ids = [i for _, _, i in sorted(notes)[:48]]
        if ids:
            return defile(self.rayon(T(f"Résultats pour « {self.cherche.get_text().strip()} »", f"Results for “{self.cherche.get_text().strip()}”"), ids, 8), large=1240)
        return vide(T(f"Rien pour « {self.cherche.get_text().strip()} »", f"Nothing for “{self.cherche.get_text().strip()}”"),
                    T("Essaie « musique », « dessin » ou « vidéo ».", "Try “music”, “drawing” or “video”.") if self.applis else T("Connecte-toi à Internet pour chercher dans toutes les applis.", "Go online to search every app."), "loupe")

    def _retour(self):
        r = Gtk.Button(child=boite(trait("retour", 18), texte(T("Boutique", "Store")), espace=6), css_classes=["retour"], halign=Gtk.Align.START)
        r.connect("clicked", lambda _b: self.montre(self.p_recherche(), -1) if self.cherche.get_text().strip() else self.va_onglet(self.onglet))
        return r

    def p_fiche(self, i):
        nom, genre, qui, licence, long = self.fiche_de(i)
        boutons = boite(Obtenir(self, i), espace=8, margin_top=12)
        if i in self.installees and i not in self.en_cours:
            boutons.append(bouton(T("Désinstaller", "Uninstall"), "discret", lambda: self.enleve(i)))
        haut = boite(self.icone(i, 128), boite(texte(nom, "t34", wrap=True), texte(genre, "gris", wrap=True), boutons, vertical=True, espace=2, valign=Gtk.Align.CENTER, hexpand=True), espace=26, margin_top=14, margin_bottom=22)
        b = boite(self._retour(), haut, vertical=True)
        vues = self.applis.get(i, {}).get("vues", [])
        if vues:
            rang = boite(espace=14)
            for u in vues:
                p = Gtk.Picture(content_fit=Gtk.ContentFit.COVER, css_classes=["vue", "bloc"], overflow=Gtk.Overflow.HIDDEN)
                p.set_size_request(400, 250)
                rang.append(p)
                en_fond(lambda u=u: Gdk.Texture.new_from_bytes(GLib.Bytes.new(urllib.request.urlopen(u, timeout=20).read())), lambda t, _e, p=p: t and p.set_paintable(t))
            b.append(Gtk.ScrolledWindow(child=rang, vscrollbar_policy=Gtk.PolicyType.NEVER, margin_bottom=22))
        b.append(texte(long, "t18", wrap=True, max_width_chars=70, selectable=False))
        table = boite(vertical=True, margin_top=22, halign=Gtk.Align.START, width_request=560)
        for c, v in ((T("Éditeur", "Publisher"), qui), (T("Licence", "Licence"), licence), ("Source", "Flathub"), (T("Accès", "Access"), T("Seulement ce que tu autorises", "Only what you allow"))):
            if v:
                table.append(boite(texte(c, "gris", width_request=120), texte(v, wrap=True, max_width_chars=48), classes=["fait"]))
        b.append(table)
        return defile(b, large=900), "fiche:" + i

    # --- Fichiers telecharges : .deb et .flatpakref ---
    def va(self, arg, cl):
        if arg.startswith("appstream:"):
            self.montre(self.p_fiche(urllib.parse.urlparse(arg).netloc.removesuffix(".desktop") or arg.split(":")[1].strip("/")), 0)
        elif arg in self.onglets:
            self.va_onglet(arg)
        elif arg.endswith((".deb", ".flatpakref")):
            chemin = cl.create_file_for_arg(arg).get_path()
            en_fond(lambda: self._lit_fichier(chemin), lambda r, e: self.montre(self.p_fichier(chemin, *(r or (os.path.basename(chemin), "", dit(e), ""))), 0))

    @staticmethod
    def _lit_fichier(chemin):
        if chemin.endswith(".deb"):
            t = subprocess.run(["dpkg-deb", "-f", chemin, "Package", "Version", "Description"], capture_output=True, text=True, check=True).stdout
            c = dict(l.split(": ", 1) for l in t.split("\n") if ": " in l and l[0] != " ")
            return c["Package"], "Version " + c.get("Version", "?"), c.get("Description", ""), c["Package"]
        k = GLib.KeyFile()
        k.load_from_file(chemin, 0)
        return k.get_string("Flatpak Ref", "Title") if k.has_key("Flatpak Ref", "Title") else k.get_string("Flatpak Ref", "Name"), "Flatpak", "", k.get_string("Flatpak Ref", "Name")

    def p_fichier(self, chemin, nom, version, detail, ident):
        def installe():
            if chemin.endswith(".flatpakref"):
                self._transaction(ident, lambda t: t.add_install_flatpakref(GLib.Bytes.new(open(chemin, "rb").read())), lambda e: e or self.montre(self.p_fiche(ident), 1))
                return

            def travail(_avance):
                r = subprocess.run(["pkexec", "apt-get", "install", "-y", chemin], capture_output=True, text=True, stdin=subprocess.DEVNULL)
                if r.returncode == 126 or r.returncode == 127 and "authorized" in r.stderr:
                    raise RuntimeError("cancelled")
                if r.returncode:
                    raise RuntimeError(r.stderr)
            b.set_label(T("Installation…", "Installing…"))
            b.set_sensitive(False)

            def fini(e):
                b.set_sensitive(bool(e))
                b.set_label(T("Installer", "Install") if e else T("C'est installé", "Installed"))
            self._met("deb:" + ident, travail, fini)
        b = bouton(T("Installer", "Install"), "plein", installe)
        b.set_sensitive(bool(ident))
        note = T("Ce fichier ne vient pas de la Boutique. Installe-le seulement si tu fais confiance au site d'où il vient.", "This file does not come from the Store. Only install it if you trust the site it came from.")
        im = Gtk.Image(icon_name="package-x-generic", pixel_size=112, css_classes=["icone"])
        c = boite(im, texte(nom, "t32", xalign=.5, wrap=True), texte(version, "gris", xalign=.5), texte(detail, xalign=.5, wrap=True, justify=Gtk.Justification.CENTER, max_width_chars=52, margin_top=6),
                  texte(note, "gris", "petit", xalign=.5, wrap=True, justify=Gtk.Justification.CENTER, max_width_chars=52, margin_top=10, margin_bottom=14), vertical=True, espace=2, valign=Gtk.Align.CENTER, halign=Gtk.Align.CENTER, vexpand=True)
        b.set_halign(Gtk.Align.CENTER)
        c.append(b)
        return c, "fichier"


from gi.repository import Graphene, Gsk  # noqa: E402

if __name__ == "__main__":
    sys.exit(Appli("org.teraoctet.Boutique", Fenetre).run(sys.argv))
