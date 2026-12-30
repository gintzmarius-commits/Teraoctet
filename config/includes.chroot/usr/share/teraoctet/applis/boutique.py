"""Boutique : tout Flathub, avec ses propres listes. Rien n'est filtre."""
import email.utils
import gzip
import html
import http.client
import json
import os
import queue
import re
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
FORMAT = 2  # a augmenter quand indexe() change : l'ancien index est alors refait


def simple(t):
    return "".join(c for c in unicodedata.normalize("NFD", t.lower()) if not unicodedata.combining(c))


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
            if ref.startswith("app/") and c.get("type") not in ("runtime", "addon", "localization"):
                vues = []
                for s in c.iterfind("screenshots/screenshot"):
                    tailles = sorted((abs(int(i.get("width") or 0) - 750), i.text) for i in s.findall("image") if i.text and i.get("type") == "thumbnail")
                    if tailles:
                        vues.append(tailles[0][1])
                nom, quoi, texte = mot(c, "name"), mot(c, "summary"), paragraphes(c)
                applis[ref.split("/")[1]] = {
                    "ref": ref, "nom": nom, "quoi": quoi, "texte": texte, "vues": vues[:4],
                    "qui": c.findtext("developer/name") or c.findtext("developer_name") or "", "licence": c.findtext("project_license") or "",
                    "genres": [k.text for k in c.iterfind("categories/category")],
                    "cles": [simple(nom), simple(quoi + " " + " ".join(k.text or "" for k in c.iterfind("keywords/keyword"))), simple(texte)],
                }
            c.clear()
    os.makedirs(os.path.dirname(sortie), exist_ok=True)
    with open(sortie + ".tmp", "w", encoding="utf-8") as f:
        json.dump({"source": [FORMAT, os.path.realpath(dossier)], "applis": applis}, f, ensure_ascii=False)
    os.replace(sortie + ".tmp", sortie)


if len(sys.argv) == 5 and sys.argv[1] == "--indexe":
    indexe(*sys.argv[2:])
    sys.exit()

import android  # noqa: E402
import externe  # noqa: E402
import natives  # noqa: E402
import windows  # noqa: E402
from commun import *  # noqa: E402
import gi  # noqa: E402

gi.require_version("Flatpak", "1.0")
from gi.repository import Flatpak  # noqa: E402

# Les indispensables. Nom, genre, editeur, licence, texte : Flathub n'a que l'anglais pour la plupart.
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
# Les categories de Flathub.
RAYONS = [
    ("Game", T("Jeux", "Games")), ("AudioVideo", T("Musique et vidéo", "Music and video")), ("Graphics", T("Image et dessin", "Graphics and photos")),
    ("Network", T("Internet et discussion", "Internet and chat")), ("Office", T("Bureautique", "Office")), ("Education", T("Éducation", "Education")),
    ("Development", T("Développement", "Development")), ("Science", "Sciences" if FR else "Science"), ("Utility", T("Outils", "Utilities")), ("System", T("Système", "System")),
    ("", T("Toutes les applis", "All apps")),
]
# Les listes de Flathub, telles que son site les donne.
LISTES = [("popular", T("Les plus installées", "Most installed"), 250), ("trending", T("Tendances", "Trending"), 48), ("recently-added", T("Nouvelles sur Flathub", "New on Flathub"), 48), ("recently-updated", T("Mises à jour récemment", "Recently updated"), 48)]
API = "https://flathub.org/api/v2/"
# Deux mots en francais pour chaque appli mise en avant : Flathub n'a souvent que l'anglais.
GENRES = {} if not FR else {
    "org.gimp.GIMP": "Retouche photo", "org.blender.Blender": "Création 3D", "org.darktable.Darktable": "Photos RAW", "org.shotcut.Shotcut": "Montage vidéo facile", "org.musescore.MuseScore": "Partitions", "io.lmms.LMMS": "Composer de la musique",
    "org.mozilla.thunderbird": "Mails", "org.geogebra.GeoGebra": "Maths et géométrie", "net.ankiweb.Anki": "Cartes pour réviser", "com.github.xournalpp.xournalpp": "Notes au stylet", "md.obsidian.Obsidian": "Notes reliées", "com.visualstudio.code": "Éditeur de code",
    "com.discordapp.Discord": "Salons vocaux et texte", "org.signal.Signal": "Messagerie privée", "us.zoom.Zoom": "Visioconférence", "im.riot.Riot": "Messagerie libre", "com.slack.Slack": "Messagerie d'équipe", "com.rtosta.zapzap": "WhatsApp sur le PC",
    "com.valvesoftware.Steam": "Ta bibliothèque Steam", "org.luanti.luanti": "Monde de blocs", "org.supertuxproject.SuperTux": "Jeu de plateforme", "com.play0ad.zeroad": "Stratégie antique", "org.hedgewars.Hedgewars": "Bataille de hérissons", "org.openttd.OpenTTD": "Réseaux de transport",
    "org.xonotic.Xonotic": "Jeu de tir rapide", "io.github.endless_sky.endless_sky": "Exploration spatiale", "com.github.Anuken.Mindustry": "Usines et défense", "com.heroicgameslauncher.hgl": "Jeux Epic, GOG et Amazon", "net.lutris.Lutris": "Tous tes jeux réunis",
}
NOMS = {"org.gimp.GIMP": "GIMP", "org.darktable.Darktable": "Darktable", "org.signal.Signal": "Signal"}
ONGLETS = [("decouvrir", T("Découvrir", "Discover")), ("rayons", T("Catégories", "Categories")), ("installees", T("Installées", "Installed")), ("maj", T("Mises à jour", "Updates"))]
CACHE = os.path.join(GLib.get_user_cache_dir(), "teraoctet", "boutique.json")
CACHE_LISTES = os.path.join(GLib.get_user_cache_dir(), "teraoctet", "flathub.json")


class Souci(Exception):
    """Une erreur deja ecrite pour l'ecran."""


def _panne(t):
    """Pourquoi Flathub ne repond pas. Interroge le reseau : jamais dans le fil de l'interface."""
    if not Gio.NetworkMonitor.get_default().get_network_available():
        return T("Pas de connexion à Internet.", "No Internet connection.")
    if "SSL" in t or "certificate" in t.lower():
        try:
            c = http.client.HTTPConnection("dl.flathub.org", timeout=8)
            c.request("HEAD", "/")
            ecart = abs(email.utils.parsedate_to_datetime(c.getresponse().headers["Date"]).timestamp() - time.time())
        except (OSError, TypeError, ValueError, http.client.HTTPException):
            ecart = 0
        if ecart > 600:
            return T("L'heure de ce PC est fausse, alors Flathub refuse la connexion. Remets-le à l'heure, puis réessaie.", "This PC's clock is wrong, so Flathub refuses the connection. Set the time, then try again.")
        return T("Ce réseau bloque Flathub. Essaie avec une autre connexion, par exemple le partage de ton téléphone.", "This network blocks Flathub. Try another connection, such as your phone's hotspot.")
    return T("Flathub ne répond pas. Vérifie ta connexion, puis réessaie.", "Flathub is not responding. Check your connection, then try again.")


def joint(inst, ref="app/org.videolan.VLC/x86_64/stable"):
    """Verifie que Flathub repond et connait l'appli.

    Sans cette question directe, Flatpak cache toute panne de connexion derriere "No such ref".
    """
    _app, nom, arch, branche = ref.split("/")
    for essai in (1, 2, 3):
        try:
            return inst.fetch_remote_ref_sync("flathub", Flatpak.RefKind.APP, nom, arch, branche, None)
        except GLib.Error as e:
            print("boutique : Flathub :", e.message, flush=True)
            if e.matches(Flatpak.Error.quark(), Flatpak.Error.REF_NOT_FOUND):
                raise Souci(T("Cette appli n'est pas disponible pour le moment.", "This app is not available right now.")) from e
            if essai == 3:
                raise Souci(_panne(e.message)) from e
            time.sleep(2)


def dit(e):
    """Une erreur en mots de tous les jours. Le detail technique va dans le journal."""
    if isinstance(e, (Souci, natives.Souci)):
        return str(e)
    if isinstance(e, externe.Souci):
        return dit_externe(e)
    print("boutique :", repr(e), flush=True)
    if "space" in str(e):
        if os.path.exists("/run/live"):
            return T("Plus assez de place en mode essai. Installe Teraoctet sur le disque pour ajouter cette appli.", "Not enough room in trial mode. Install Teraoctet on the disk to add this app.")
        return T("Il n'y a plus assez de place sur le disque.", "Not enough disk space.")
    if not Gio.NetworkMonitor.get_default().get_network_available():
        return T("Pas de connexion à Internet.", "No Internet connection.")
    return T("Ça n'a pas marché. Réessaie dans un moment.", "That did not work. Try again in a moment.")


def administrateur(*commande):
    """Une commande qui demande le mot de passe."""
    r = subprocess.run(["pkexec", *commande], capture_output=True, text=True, stdin=subprocess.DEVNULL)
    if r.returncode == 126 or r.returncode == 127 and "authorized" in r.stderr:
        raise RuntimeError("cancelled")
    if r.returncode:
        raise RuntimeError(r.stderr)


def zone_externe(avance, *args):
    """Demande le mot de passe, puis change les .deb de la zone externe (voir externe.py)."""
    p = subprocess.Popen(["pkexec", "/usr/libexec/teraoctet-externe", *args], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, text=True)
    souci = None
    for l in p.stdout:
        mot, _, suite = l.strip().partition(" ")
        if mot == "AVANCE":
            avance(min(99, int(suite)))
        elif mot == "SOUCI":
            souci = externe.Souci(*json.loads(suite))
    code = p.wait()
    if souci:
        raise souci
    if code in (126, 127):
        raise RuntimeError("cancelled")
    if code:
        raise externe.Souci("echec")


def dit_externe(e):
    mot, detail = [*e.args, ""][:2]
    print("boutique : zone externe :", mot, detail, flush=True)
    return {
        "ancien": T("Ce programme date de MS-DOS ou des tout premiers Windows. Essaie DOSBox, dans la Boutique.", "This program dates from MS-DOS or the very first Windows. Try DOSBox, in the Store."),
        "pilote-windows": T("C'est un pilote pour Windows : il ne peut pas marcher ici. Linux a presque toujours le sien, déjà installé.", "This is a Windows driver: it cannot work here. Linux almost always has its own, already installed."),
        "rien-ajoute": T("L'installeur s'est fermé sans rien ajouter.", "The installer closed without adding anything."),
        "morceau": T("Ce fichier n'est qu'un morceau d'appli. Cherche l'APK complet, souvent appelé « universal ».", "This file is only one piece of an app. Look for the full APK, often called “universal”."),
        "puce-telephone": T("Cette appli est faite pour les processeurs de téléphone (ARM) seulement. Cherche une version « x86_64 » ou « universal ».", "This app is made for phone processors (ARM) only. Look for an “x86_64” or “universal” version."),
        "android-recent": T("Cette appli demande une version d'Android plus récente que celle de Teraoctet.", "This app needs a newer version of Android than the one in Teraoctet."),
        "android-muet": T("Android n'a pas réussi à démarrer. Redémarre le PC, puis réessaie.", "Android could not start. Restart the PC, then try again."),
        "puce-ancienne": T("Le processeur de ce PC est trop ancien pour les applis Android.", "This PC's processor is too old for Android apps."),
        "format": T("Ce fichier est abîmé, ou trop ancien pour être lu. Télécharge-le à nouveau.", "This file is damaged, or too old to be read. Download it again."),
        "processeur": T("Cette appli est faite pour un autre type de processeur. Cherche la version « x86_64 » ou « amd64 ».", "This app is made for another kind of processor. Look for the “x86_64” or “amd64” version."),
        "pilote": T("C'est un pilote : il a besoin d'entrer dans le système, pas dans la zone à part.", "This is a driver: it has to go into the system, not the separate area."),
        "sans-appli": T("Ce fichier n'ajoute aucune appli avec une fenêtre.", "This file does not add any app with a window."),
        "ouverte": T("Ferme d'abord l'appli, puis réessaie.", "Close the app first, then try again."),
        "depend": T(f"Il manque « {detail} », qui n'existe pas dans Debian 13. Cette appli est faite pour un autre système.", f"“{detail}” is missing and does not exist in Debian 13. This app is made for another system."),
        "place": T("Plus assez de place en mode essai. Installe Teraoctet sur le disque pour ajouter cette appli.", "Not enough room in trial mode. Install Teraoctet on the disk to add this app.") if os.path.exists("/run/live")
        else T("Il n'y a plus assez de place sur le disque.", "Not enough disk space."),
        "reseau": T("Le téléchargement s'est arrêté. Vérifie ta connexion, puis réessaie.", "The download stopped. Check your connection, then try again."),
    }.get(mot, T("Cette appli n'a pas voulu s'installer. Elle n'est peut-être pas faite pour Debian 13.", "This app could not be installed. It may not be made for Debian 13."))


def dit_avis(a):
    """Ce qui risque de ne pas marcher. On previent, on ne contourne rien."""
    mot = a.get("avis")
    return "" if not mot else {
        "google": T("Cette appli s'appuie sur les services de Google, absents de cet Android. Une partie peut manquer : compte Google, cartes, notifications, achats.", "This app relies on Google services, which this Android does not have. Some parts may be missing: Google account, maps, notifications, purchases."),
        "verifie": T("Cette appli fait vérifier l'appareil par Google Play. Elle refusera peut-être de s'ouvrir : Teraoctet ne contourne pas cette vérification.", "This app has Google Play check the device. It may refuse to open: Teraoctet does not get around that check."),
    }.get(mot, T(f"Elle utilise {mot}, une protection contre la triche faite pour surveiller Windows. En général, le jeu refuse de se lancer ici : Teraoctet ne la contourne pas.", f"It uses {mot}, an anti-cheat made to watch Windows. The game usually refuses to start here: Teraoctet does not get around it."))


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
        la, f = self.ident in self.fen.installees, self.fen.fichiers.get(self.ident)
        self.set_label(T("Arrêter", "Stop") if self.ident in windows.POSES else f"{int(p)} %" if p is not None else T("Mettre à jour", "Update") if f and f.get("installee") not in (None, "", f["version"]) else T("Remplacer", "Replace") if la and f else T("Ouvrir", "Open") if la else T("Installer", "Install"))
        self.queue_draw()

    def do_snapshot(self, s):
        if self.part:
            m = px(16)  # la marge de .obtenir
            l, h = self.get_width() + 2 * m, self.get_height()
            r = Gsk.RoundedRect()
            r.init_from_rect(Graphene.Rect().init(-m, 0, l, h), px(18))
            s.push_rounded_clip(r)
            s.append_color(TEINTE, Graphene.Rect().init(-m, 0, l * self.part / 100, h))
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
.famille { padding: 18px 20px; border-radius: 22px; background-color: var(--creux); background-image: none; box-shadow: none; font-weight: 400; }
.famille:hover { background-color: var(--creux2); }

.tout { min-height: 34px; padding: 0 12px; border-radius: 17px; background: none; box-shadow: none; font-weight: 600; color: var(--accent-color); }
.tout:hover { background-color: var(--creux); }
.fait { border-top: 1px solid var(--ligne); min-height: 24px; padding: 10px 0; }
flowbox.liste > flowboxchild { padding: 0; border-radius: 0; background: none; }
.retour { min-height: 36px; padding: 0 12px 0 6px; border-radius: 18px; color: var(--accent-color); font-weight: 600; background: none; box-shadow: none; }
.retour:hover { background-color: var(--creux); }
"""

    def __init__(self, app):
        super().__init__(application=app, title=T("Boutique", "Store"), default_width=px(1000), default_height=px(650))
        self.set_size_request(px(760), px(480))
        self.boutons, self.installees, self.en_cours = weakref.WeakSet(), {}, {}
        self.applis, self.icones, self.externes, self.arcs, self.fichiers = {}, None, {}, {}, {}
        self.listes, self.rang, self.souci = None, {}, None
        self.file = queue.Queue()
        self.page, self.onglet, self.chemin = None, "decouvrir", []
        self.theme = Gtk.IconTheme.get_for_display(self.get_display())

        nav, premier, self.onglets = boite(espace=4), None, {}
        for k, n in ONGLETS:
            b = Gtk.ToggleButton(label=n, css_classes=["onglet"], group=premier, valign=Gtk.Align.CENTER)
            premier = premier or b
            b.connect("clicked", lambda _b, k=k: self.va_onglet(k))
            self.onglets[k] = b
            nav.append(b)
        self.cherche = Gtk.SearchEntry(placeholder_text=T("Rechercher", "Search"), css_classes=["cherche"], width_request=px(230), valign=Gtk.Align.CENTER, search_delay=180)
        self.cherche.connect("search-changed", lambda _e: self.montre(self.p_recherche(), 0) if self.cherche.get_text().strip() else self.page == "recherche" and self.va_onglet(self.onglet))
        self.cherche.connect("stop-search", lambda e: e.set_text(""))
        self.pile = Gtk.Stack(transition_duration=280, vexpand=True)
        self.infos = Adw.ToastOverlay(child=self.pile)
        self.set_content(boite(entete(gauche=nav, droite=self.cherche), self.infos, vertical=True))
        self.cherche.set_key_capture_widget(self)
        self.va_onglet("decouvrir")
        threading.Thread(target=self._ouvrier, daemon=True).start()
        en_fond(self._lit_installees, self._recoit_installees)
        self.charge()
        Gio.NetworkMonitor.get_default().connect("network-changed", lambda _m, la: la and self.souci and self.charge())

    def charge(self):
        """Le catalogue et les listes de Flathub, sans bloquer la fenetre."""
        self.souci = None
        if not self.applis and self.page:
            self.rafraichit()
        en_fond(self._lit_listes, self._recoit_listes)
        en_fond(self._lit_catalogue, self._recoit_catalogue)

    # --- Donnees ---
    @staticmethod
    def _lit_installees():
        inst = Flatpak.Installation.new_system(None)
        r = {r.get_name(): (r.get_appdata_name() or r.get_name(), r.get_appdata_summary() or "", r.format_ref()) for r in inst.list_installed_refs_by_kind(Flatpak.RefKind.APP, None) if r.get_name() != windows.WINE or not os.path.exists(windows.NOTRE)}
        r |= {k: (a["nom"], a["resume"] or T("Appli Teraoctet", "Teraoctet app"), a) for k, a in natives.installees().items()}
        return r | {k: (a["nom"], a["detail"] or T("Appli externe", "External app"), a) for k, a in externe.installees().items()}

    def _recoit_installees(self, r, e):
        if e:
            print("boutique :", e)
            return
        self.installees = r
        self.arcs = {i: v[2] for i, v in r.items() if i.startswith("arc:")}
        self.externes = {i: v[2] for i, v in r.items() if ":" in i and i not in self.arcs}
        for b in list(self.boutons):
            b.maj()
        if self.page == "installees":
            self.montre(self.p_installees(), 0, "installees")

    def _lit_catalogue(self, neuf=False):
        inst = Flatpak.Installation.new_system(None)
        depot = inst.get_remote_by_name("flathub", None)
        dossier = depot.get_appstream_dir(None).get_path()
        if neuf:
            joint(inst)
            inst.update_appstream_sync("flathub", None, None)
        if not os.path.exists(dossier + "/appstream.xml.gz"):
            return None
        try:
            c = json.load(open(CACHE, encoding="utf-8"))
        except (OSError, ValueError):
            c = {}
        if c.get("source") != [FORMAT, os.path.realpath(dossier)]:
            subprocess.run([sys.executable, os.path.abspath(__file__), "--indexe", dossier, CACHE, "fr" if FR else ""], check=True)
            c = json.load(open(CACHE, encoding="utf-8"))
        date = depot.get_appstream_timestamp(None).query_info("time::modified", 0, None).get_attribute_uint64("time::modified")
        return c["applis"], dossier + "/icons/128x128", time.time() - date > 86400

    def _recoit_catalogue(self, r, e, neuf=False):
        if e and neuf and not self.applis:
            self.souci = dit(e)
            self.rafraichit()
        vieux, premier = True, not self.applis
        if r:
            self.applis, self.icones, vieux = r
            if premier:
                self.rafraichit()
        if vieux and not neuf:  # absent, ou plus vieux qu'un jour : on le telecharge sans rien bloquer
            en_fond(lambda: self._lit_catalogue(True), lambda r, e: self._recoit_catalogue(r, e, True))

    @staticmethod
    def _lit_listes():
        """Le classement de Flathub, garde un jour."""
        try:
            l = json.load(open(CACHE_LISTES, encoding="utf-8"))
        except (OSError, ValueError):
            l = {}
        if time.time() - l.get("le", 0) < 86400:
            return l

        def demande(quoi):
            r = urllib.request.urlopen(urllib.request.Request(API + quoi, headers={"Accept-Encoding": "gzip", "User-Agent": "Boutique"}), timeout=15)
            d = r.read()
            return json.loads(gzip.decompress(d) if r.headers.get("Content-Encoding") == "gzip" else d)
        try:
            l = {k: [a["app_id"] for a in demande(f"collection/{k}?page=1&per_page={n}")["hits"]] for k, _t, n in LISTES}
            l["jour"] = demande("app-picks/app-of-the-day/" + time.strftime("%Y-%m-%d"))["app_id"]
            l["le"] = time.time()
            os.makedirs(os.path.dirname(CACHE_LISTES), exist_ok=True)
            with open(CACHE_LISTES, "w", encoding="utf-8") as f:
                json.dump(l, f)
        except (OSError, ValueError, KeyError, http.client.HTTPException) as e:  # les applis restent la, seulement sans classement
            print("boutique : listes :", e, flush=True)
        return l

    def _recoit_listes(self, r, _e):
        self.listes = r or {}
        self.rang = {i: n for n, i in enumerate(self.listes.get("popular", []))}
        if self.applis and self.page == "decouvrir":
            self.rafraichit()

    def fiche_de(self, i):
        """Nom, genre, editeur, licence, texte."""
        a = self.applis.get(i)
        if i in CHOIX:
            return CHOIX[i]
        if a:
            return NOMS.get(i, a["nom"]), GENRES.get(i, a["quoi"]), a["qui"], a["licence"], a["texte"]
        n = self.installees.get(i, (i, "", ""))
        return n[0], n[1], "", "", n[1]

    # --- Installer, ouvrir, enlever ---
    def _ouvrier(self):
        while True:
            self._fait(*self.file.get())

    def _fait(self, travail, ident, suite):
        erreur = None
        try:
            travail(lambda p: GLib.idle_add(self._avance, ident, p))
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
        if erreur and not re.search("cancel|not authorized|^sans-raccourci$", str(erreur), re.I):
            if self.get_visible():
                self.infos.add_toast(Adw.Toast(title=html.escape(dit(erreur)), timeout=12))
            else:
                self._previent(self.fiche_de(ident)[0], dit(erreur))

        def fin(r, e):
            self._recoit_installees(r, e)
            if suite:
                suite(erreur)
            if not self.en_cours and not self.get_visible():  # fermee pendant l'installation. Partir plus tot laisserait tourner deux programmes de Flatpak
                self.close()
        en_fond(self._lit_installees, fin)

    def _transaction(self, ident, prepare, suite=None, ref=None):
        """ref : l'appli a demander d'abord a Flathub ; rien pour une desinstallation."""
        def travail(avance):
            inst = Flatpak.Installation.new_system(None)
            if ref:
                joint(inst, ref)
            t = Flatpak.Transaction.new_for_installation(inst, None)
            t.add_default_dependency_sources()
            prepare(t)

            def nouvelle(t, op, p):
                ops = t.get_operations()
                poids = [max(o.get_download_size(), 1) for o in ops]
                n = next((k for k, o in enumerate(ops) if o.get_ref() == op.get_ref()), 0)
                p.set_update_frequency(150)
                p.connect("changed", lambda p: avance(min(99, 100 * (sum(poids[:n]) + poids[n] * p.get_progress() / 100) / sum(poids))))
            t.connect("new-operation", nouvelle)

            def assez(t):
                """Flatpak telecharge d'abord et ne compte qu'apres. On ne refuse que ce qui est sur de ne pas tenir, avec les 500 Mo qu'il garde libres :
                les langues comptent pour rien (il n'en prend que quelques-unes), et deux versions d'un meme module pour une (il partage leurs fichiers)."""
                tailles = {}
                for o in t.get_operations():
                    nom = o.get_ref().split("/")[1]
                    if o.get_operation_type() == Flatpak.TransactionOperationType.INSTALL and not nom.endswith(".Locale"):
                        tailles[nom] = max(tailles.get(nom, 0), o.get_installed_size())
                besoin = sum(tailles.values())
                d = os.statvfs("/var/lib/flatpak")
                plein[:] = [besoin] if besoin and besoin + 500_000_000 > d.f_bavail * d.f_frsize else []
                return not plein
            plein = []
            t.connect("ready", assez)
            t.connect("operation-error", lambda _t, _o, _e, d: bool(int(d) & 1))  # 1 : sans consequence, on continue (Python ne connait pas ce nom)
            try:
                t.run(None)
            except GLib.Error:
                if plein:
                    raise RuntimeError(f"space: {plein[0] / 1e6:.0f} Mo") from None
                raise
        self._met(ident, travail, suite)

    def _met(self, ident, travail, suite=None, a_part=False):
        """a_part : un installeur Windows attend l'utilisateur, il ne doit pas faire attendre les autres applis."""
        self.en_cours[ident] = 0
        self._avance(ident, 0)
        if a_part:
            threading.Thread(target=self._fait, args=(travail, ident, suite), daemon=True).start()
        else:
            self.file.put((travail, ident, suite))

    def arrete(self, i):
        d = Adw.AlertDialog(heading=T("Arrêter l'installation ?", "Stop the installation?"), body=T("L'installeur Windows sera fermé, et rien ne sera ajouté.", "The Windows installer will be closed, and nothing will be added."))
        d.add_response("non", T("Continuer", "Continue"))
        d.add_response("oui", T("Arrêter", "Stop"))
        d.set_response_appearance("oui", Adw.ResponseAppearance.DESTRUCTIVE)
        d.connect("response", lambda _d, r: r == "oui" and windows.arrete(i))
        d.present(self)

    def clic(self, i):
        if i in windows.POSES:
            self.arrete(i)
        if i in self.en_cours:
            return
        if i in self.fichiers:
            (self.confiance_arc if i.startswith("arc:") else self.confiance)(self.fichiers[i])
            return
        if i in self.externes or i in self.arcs:
            a = Gio.DesktopAppInfo.new_from_filename(natives.lanceur(i) if i in self.arcs else externe.lanceur(self.externes[i]))
            if a:
                a.launch([], self.get_display().get_app_launch_context())
                if i.startswith("apk:") and subprocess.run(["pgrep", "-x", "surfaceflinger"], stdout=subprocess.DEVNULL).returncode:
                    self.infos.add_toast(Adw.Toast(title=T("Android démarre, l'appli s'ouvre juste après.", "Android is starting, the app opens right after."), timeout=12))
            return
        if i in self.installees:
            a = Gio.DesktopAppInfo.new(i + ".desktop")
            if a:
                a.launch([], self.get_display().get_app_launch_context())
            else:
                lance("flatpak", "run", i)
            return
        ref = self.applis.get(i, {}).get("ref") or f"app/{i}/{Flatpak.get_default_arch()}/stable"
        pose = lambda: self._transaction(i, lambda t: t.add_install("flathub", ref, None), lambda e: e or self._annonce(self.fiche_de(i)[0]), ref)
        if i == "com.valvesoftware.Steam" and not os.path.exists("/usr/share/doc/steam-devices"):
            self.manettes(pose)
        else:
            pose()

    def manettes(self, suite):
        """Le complement que Steam demande pour les manettes : pose seulement chez ceux qui jouent avec."""
        def reponse(_d, r):
            if r == "oui":
                self._met("manettes", lambda _avance: administrateur("/usr/libexec/teraoctet-manettes"))
            if r in ("oui", "non"):
                suite()
        d = Adw.AlertDialog(heading=T("Tu joues à la manette ?", "Do you play with a controller?"), body=T("Steam a besoin d'un petit complément pour bien la reconnaître. Ton mot de passe te sera demandé.", "Steam needs a small add-on to recognise it properly. You will be asked for your password."))
        d.add_response("non", T("Non merci", "No thanks"))
        d.add_response("oui", T("Ajouter", "Add"))
        d.set_response_appearance("oui", Adw.ResponseAppearance.SUGGESTED)
        d.set_default_response("oui")
        d.connect("response", reponse)  # fermer la question sans choisir n'installe rien
        d.present(self)

    def _annonce(self, nom):
        if not self.is_active():
            self._previent(nom, T("L'appli est installée.", "The app is installed."))

    def _previent(self, titre, texte):
        n = Gio.Notification.new(titre)
        n.set_body(texte)
        self.get_application().send_notification(None, n)

    def confiance(self, f):
        """Avant un fichier qui ne vient pas de la Boutique : on dit ce qu'on sait, et l'utilisateur choisit."""
        def reponse(_d, r):
            if r == "oui":
                self.pose_externe(f, fini)

        def fini(e):
            if str(e) == "sans-raccourci":
                self.tel_quel(f, fini)
            elif not e:
                self.fichiers.pop(f["cle"], None)
                self._annonce(f["nom"])
                if self.page == "fichier":
                    self.montre(self.p_fiche(f["cle"]), 0)
        site = T(f"Il vient de {f['origine']}.", f"It comes from {f['origine']}.") if f["origine"] else T("On ne sait pas de quel site il vient.", "We don't know which site it comes from.")
        d = Adw.AlertDialog(heading=T("Tu fais confiance à ce fichier ?", "Do you trust this file?"),
                            body=site + "\n" + (T("Personne ne l'a vérifié pour toi. L'appli pourra utiliser Internet et le micro, mais pas lire tes documents.", "Nobody has checked it for you. The app will be able to use the Internet and the microphone, but not read your documents.") if f["genre"] == "apk" else
                                                T("Personne ne l'a vérifié pour toi. L'appli pourra lire et modifier tes documents et tes photos, et utiliser Internet.", "Nobody has checked it for you. The app will be able to read and change your documents and photos, and use the Internet.")))
        d.add_response("non", T("Annuler", "Cancel"))
        d.add_response("oui", T("Installer", "Install"))
        d.set_response_appearance("oui", Adw.ResponseAppearance.SUGGESTED)
        d.connect("response", reponse)
        d.present(self)

    def confiance_arc(self, f):
        """Une appli .arc signee par un inconnu : le fichier est intact, mais on ne sait pas qui l'a fait."""
        def pose():
            self._met(f["cle"], lambda _avance: natives.pose(f, f["choix"]), fini)

        def fini(e):
            if not e:
                self.fichiers.pop(f["cle"], None)
                self._annonce(f["nom"])
                if self.page == "fichier":
                    self.montre(self.p_fiche(f["cle"]), 0)
        if f["auteur"] or f["installee"]:
            pose()
            return
        d = Adw.AlertDialog(heading=T("Tu fais confiance à cet auteur ?", "Do you trust this author?"),
                            body=T("Teraoctet ne le connaît pas, et personne n'a vérifié l'appli pour toi. Elle n'aura accès qu'à ce que tu as autorisé.", "Teraoctet does not know them, and nobody has checked the app for you. It will only have access to what you allowed."))
        d.add_response("non", T("Annuler", "Cancel"))
        d.add_response("oui", T("Installer", "Install"))
        d.set_response_appearance("oui", Adw.ResponseAppearance.SUGGESTED)
        d.connect("response", lambda _d, r: r == "oui" and pose())
        d.present(self)

    def pose_externe(self, f, fini):
        """Chaque genre a sa facon. Windows et Android telechargent leur moteur la premiere fois."""
        def etape(mot):
            t = {"prepare": T("Préparation d'un disque Windows pour cette appli…", "Preparing a Windows disk for this app…"), "installeur": T("L'installeur Windows s'ouvre. Suis ses étapes, puis reviens ici.", "The Windows installer is opening. Follow its steps, then come back here."),
                 "android": T("Android démarre…", "Android is starting…")}[mot]
            GLib.idle_add(lambda: self.infos.add_toast(Adw.Toast(title=t, timeout=6)) and False)

        def apk(avance):
            if not android.prete():
                zone_externe(lambda p: avance(min(p, 90)), "android-prepare")
            android.pose(f, avance, etape)
        travail = {"deb": lambda avance: zone_externe(avance, "pose", f["chemin"], f["origine"]), "appimage": lambda _avance: externe.pose_appimage(f),
                   "exe": lambda avance: windows.pose(f, avance, etape), "apk": apk}[f["genre"]]
        if f["genre"] == "exe" and not windows.prete():
            def la(e):
                if not e:
                    windows.est_venu()
                    self._met(f["cle"], travail, fini, True)
            self._transaction(f["cle"], lambda t: t.add_install("flathub", windows.REF, None), la, windows.REF)
        else:
            self._met(f["cle"], travail, fini, f["genre"] == "exe")

    def tel_quel(self, f, fini):
        """L'installeur n'a pose aucune icone : il a ete annule, ou ce n'etait pas un installeur."""
        d = Adw.AlertDialog(heading=T("Rien n'a été ajouté", "Nothing was added"),
                            body=T("Si tu as annulé l'installation, il n'y a rien à faire. Si l'appli s'est ouverte directement, c'est qu'elle marche sans installation : Teraoctet peut la garder et lui faire une icône.",
                                   "If you cancelled the installation, there is nothing to do. If the app opened directly, it works without being installed: Teraoctet can keep it and give it an icon."))
        d.add_response("non", T("Laisser", "Leave it"))
        d.add_response("oui", T("Garder l'appli", "Keep the app"))
        d.set_response_appearance("oui", Adw.ResponseAppearance.SUGGESTED)
        d.connect("response", lambda _d, r: self._met(f["cle"], lambda _avance: windows.garde(f), fini) if r == "oui" else windows.oublie(f["id"]))
        d.present(self)

    def enleve(self, i):
        if self.arcs.get(i, {}).get("systeme"):
            self.infos.add_toast(Adw.Toast(title=T("Cette appli fait partie de Teraoctet : elle ne se désinstalle pas.", "This app is part of Teraoctet: it cannot be uninstalled.")))
            return
        if i in self.externes and externe.ouverte(i):
            self.infos.add_toast(Adw.Toast(title=dit(externe.Souci("ouverte"))))
            return
        d = Adw.AlertDialog(heading=T(f"Désinstaller {self.fiche_de(i)[0]} ?", f"Uninstall {self.fiche_de(i)[0]}?"), body=T("Tes fichiers personnels ne sont pas touchés.", "Your personal files are not touched.")
                            + ("" if i not in self.externes and i not in self.arcs else T(" Ce que l'appli a enregistré dans son Android est effacé.", " What the app saved in its Android is erased.") if i.startswith("apk:") else T(" Les réglages de l'appli vont dans la corbeille.", " The app's settings go to the trash.")))
        d.add_response("non", T("Garder", "Keep"))
        d.add_response("oui", T("Désinstaller", "Uninstall"))
        d.set_response_appearance("oui", Adw.ResponseAppearance.DESTRUCTIVE)
        def travail(avance):
            genre, n = i.split(":")
            if genre == "arc":
                natives.retire(n)
                return
            {"deb": lambda: zone_externe(avance, "retire", n), "appimage": lambda: externe.retire_appimage(n), "exe": lambda: windows.retire(n), "apk": lambda: android.retire(n, lambda *a: zone_externe(avance, *a))}[genre]()
            if os.path.exists(externe.maison(i)):
                Gio.File.new_for_path(externe.maison(i)).trash(None)

        def fini(e):
            if not e and self.page == "fiche:" + i:
                self.va_onglet("installees")
            else:
                self.rafraichit()
        d.connect("response", lambda _d, r: r == "oui" and (self._met(i, travail, fini) if i in self.externes or i in self.arcs else self._transaction(i, lambda t: t.add_uninstall(self.installees[i][2]), lambda _e: self.rafraichit())))
        d.present(self)

    # --- Morceaux de page ---
    def icone(self, i, taille, octets=None):
        """octets : l'image d'une appli pas encore installee."""
        taille = px(taille)
        if self.theme.has_icon(i) and i in CHOIX:
            return Gtk.Image(icon_name=i, pixel_size=taille, css_classes=["icone"])
        o = Gtk.Overlay(child=Gtk.Image(icon_name="teraoctet-carreau", pixel_size=taille, css_classes=["icone"]), valign=Gtk.Align.CENTER)
        png = self.externes[i]["image"] if i in self.externes else self.arcs[i]["icone"] if i in self.arcs else f"{self.icones}/{i}.png"
        dessus = Gtk.Image.new_from_file(png) if os.path.exists(png) else Gtk.Image(icon_name=i if self.theme.has_icon(i) else "teraoctet-fen-symbolic")
        if octets:
            try:
                dessus = Gtk.Image.new_from_paintable(Gdk.Texture.new_from_bytes(GLib.Bytes.new(octets)))
            except GLib.Error as e:
                print("boutique : icone :", e, flush=True)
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
            r.set_size_request(px(280), -1)
            f.append(Gtk.FlowBoxChild(child=r, focusable=False))
        return f

    def rayon(self, titre, ids, haut=26, n=None):
        """Un titre et ses applis ; n : seulement les premieres, avec un bouton pour voir la suite."""
        t = boite(texte(titre, "t21", hexpand=True), margin_top=haut, margin_bottom=8)
        if n and len(ids) > n:
            t.append(bouton(T("Tout voir", "See all"), "tout", lambda: self.montre(self.p_liste(titre, ids), 1)))
        return boite(t, self.liste(ids[:n]), vertical=True)

    def connues(self, ids):
        return [i for i in ids if i in self.applis]

    def range(self, ids):
        """Les plus installees d'abord, puis par ordre alphabetique."""
        return sorted(ids, key=lambda i: (self.rang.get(i, 9999), self.applis[i]["cles"][0]))

    def montre(self, page, sens, nom="recherche"):
        """Glisse vers la nouvelle page ; sens 0 : remplace sans bouger. sens 1 : la page quittee attend le retour, la ou elle etait."""
        avant = self.pile.get_visible_child(), self.page
        self.page = nom if not isinstance(page, tuple) else page[1]
        page = page[0] if isinstance(page, tuple) else page
        if sens == 1:
            self.chemin.append(avant)
        elif self.page in self.onglets or self.page == "recherche":
            self.chemin = []
        if page.get_parent() != self.pile:
            self.pile.add_child(page)
        self._glisse(page, sens)
        for k, b in self.onglets.items():
            b.set_active(k == (self.page if self.page in self.onglets else self.onglet if self.page != "recherche" else None))

    def _glisse(self, page, sens):
        self.pile.set_transition_type(Gtk.StackTransitionType.SLIDE_LEFT if sens > 0 else Gtk.StackTransitionType.SLIDE_RIGHT if sens else Gtk.StackTransitionType.NONE)
        self.pile.set_visible_child(page)
        # Le menage attend la fin du glissement, et garde les pages ou l'on peut revenir.
        GLib.timeout_add(400 if sens else 0, lambda: [self.pile.remove(p) for p in list(self.pile) if p != self.pile.get_visible_child() and p not in [c for c, _n in self.chemin]] and False)

    def va_onglet(self, k):
        cles = [o[0] for o in ONGLETS]
        sens = (cles.index(k) > cles.index(self.onglet)) - (cles.index(k) < cles.index(self.onglet)) if self.page in cles else -1 if self.page else 0
        self.onglet = k
        if self.cherche.get_text():
            self.cherche.set_text("")
        self.montre(getattr(self, "p_" + k)(), sens * 2, k)  # 2 : d'un onglet a l'autre, rien a retenir

    def rafraichit(self):
        if self.page == "recherche":
            self.montre(self.p_recherche(), 0)
        elif self.page and self.page.startswith("fiche:"):
            self.montre(self.p_fiche(self.page[6:]), 0)
        elif self.page in ("decouvrir", "rayons", "installees"):
            self.montre(getattr(self, "p_" + self.page)(), 0, self.page)

    # --- Pages ---
    def attente(self, titre="", mots=""):
        if self.souci and not titre:
            return vide(self.souci, T("Les applis de Flathub s'affichent dès que la connexion revient.", "Flathub's apps show up as soon as the connection is back."), "wifi", bouton(T("Réessayer", "Try again"), "obtenir", self.charge))
        r = Adw.Spinner(width_request=36, height_request=36, halign=Gtk.Align.CENTER, margin_bottom=8)
        b = vide(titre or T("Je prépare les applis de Flathub", "Getting Flathub's apps ready"), mots or T("La première fois, ça prend un petit moment.", "The first time takes a little while."))
        b.prepend(r)
        return b

    def photo(self, u, large, haut):
        """Une capture d'ecran, posee quand elle arrive."""
        p = Gtk.Picture(content_fit=Gtk.ContentFit.COVER, css_classes=["vue", "bloc"], overflow=Gtk.Overflow.HIDDEN)
        p.set_size_request(px(large), px(haut))
        en_fond(lambda: Gdk.Texture.new_from_bytes(GLib.Bytes.new(urllib.request.urlopen(u, timeout=20).read())), lambda t, _e: t and p.set_paintable(t))
        return p

    def p_decouvrir(self):
        if not self.applis:
            return self.attente()
        l = self.listes or {}
        b = boite(vertical=True)
        if os.path.exists("/run/live"):
            b.append(boite(texte(T("Tu essaies Teraoctet depuis la clé : les applis y sont plus lentes, il y a peu de place, et tout s'efface à l'arrêt.", "You are trying Teraoctet from the USB drive: apps are slower, there is little room, and everything is erased at shutdown."),
                                 wrap=True, hexpand=True, margin_top=12, margin_bottom=12),
                           bouton(T("Installer Teraoctet", "Install Teraoctet"), "obtenir", lambda: lance("gtk-launch", "calamares-install-debian")), espace=18, classes=["bloc"], margin_bottom=20))
        jour = next((i for i in [l.get("jour"), *l.get("trending", []), "org.kde.krita"] if self.applis.get(i, {}).get("vues")), None)
        if jour:
            nom, genre = self.fiche_de(jour)[:2]
            im = self.photo(self.applis[jour]["vues"][0], 440, 280)
            im.set_hexpand(True)
            va = boite(Obtenir(self, jour), bouton(T("Voir l'appli", "View app"), "tout", lambda: self.montre(self.p_fiche(jour), 1)), espace=8, margin_top=14)
            signe = self.icone(jour, 64)
            signe.set_halign(Gtk.Align.START)
            mots = boite(signe, texte(T("L'appli du jour", "App of the day"), "gris", "petit", margin_top=14), texte(nom, "t32", wrap=True, max_width_chars=18), texte(genre, "gris", wrap=True, max_width_chars=34, lines=3, ellipsize=Pango.EllipsizeMode.END), va, vertical=True, espace=3, valign=Gtk.Align.CENTER, width_request=340)
            b.append(boite(im, mots, espace=32, classes=["une"]))
        b.append(self.rayon(T("Les indispensables", "The essentials"), self.connues(CHOIX)))
        for k, titre, _n in LISTES:
            la = self.connues(l.get(k, []))
            if la:
                b.append(self.rayon(titre, la, n=6))
        return defile(b, large=1240)

    def p_rayons(self):
        if not self.applis:
            return self.attente()
        f = Gtk.FlowBox(css_classes=["liste"], selection_mode=Gtk.SelectionMode.NONE, column_spacing=14, row_spacing=14, homogeneous=True, min_children_per_line=2, max_children_per_line=3, valign=Gtk.Align.START, margin_top=8)
        for k, nom in RAYONS:
            ids = self.range(i for i, a in self.applis.items() if not k or k in a["genres"])
            n = f"{len(ids):,}".replace(",", "\u202f" if FR else ",") + T(" applis", " apps")
            devant = boite(*[self.icone(i, 44) for i in ids[:3]], espace=6)
            t = Gtk.Button(child=boite(devant, boite(texte(nom, "nom", "t18"), texte(n, "gris", "petit"), vertical=True, espace=1, valign=Gtk.Align.CENTER), espace=16), css_classes=["famille"])
            t.connect("clicked", lambda _b, nom=nom, ids=ids: self.montre(self.p_liste(nom, ids), 1))
            f.append(Gtk.FlowBoxChild(child=t, focusable=False))
        return defile(f, large=1240)

    def p_liste(self, titre, ids, retour=True):
        """Autant d'applis qu'il y en a : la suite se pose pendant qu'on descend."""
        b = boite(texte(titre, "t26", margin_top=6 if retour else 8, margin_bottom=8), vertical=True)
        if retour:
            b.prepend(self._retour())
        page = defile(b, large=1240)
        a, pose = page.get_vadjustment(), [0]

        def suite():
            if pose[0] < len(ids) and (not pose[0] or a.get_upper() - a.get_value() - a.get_page_size() < 1500):
                b.append(self.liste(ids[pose[0]:pose[0] + 30]))
                pose[0] += 30
            return False
        suite()
        for s in ("changed", "value-changed"):
            a.connect(s, lambda _a: GLib.idle_add(suite))
        return page, "liste"

    def p_installees(self):
        if not self.installees:
            return vide(T("Rien d'installé pour l'instant", "Nothing installed yet"), T("Les applis que tu installes depuis la Boutique arrivent ici.", "Apps you install from the Store show up here."), "bas",
                        bouton(T("Découvrir", "Discover"), "obtenir", lambda: self.va_onglet("decouvrir")))
        ids = sorted(self.installees, key=lambda i: simple(self.fiche_de(i)[0]))
        b = boite(vertical=True)
        for titre, la in (
            (T("Applis Teraoctet", "Teraoctet apps"), [i for i in ids if i in self.arcs]),
            (T("Applis de Flathub", "Flathub apps"), [i for i in ids if ":" not in i]),
            (T("Applis externes", "External apps"), [i for i in ids if i in self.externes]),
        ):
            if la:
                b.append(self.rayon(titre, la, 26 if b.get_first_child() else 8))
        return defile(b, large=1240)

    def p_maj(self):
        coque = boite(vide(T("Je regarde…", "Checking…")), vertical=True)

        def cherche():
            inst = Flatpak.Installation.new_system(None)
            joint(inst)
            return [r.get_name() for r in inst.list_installed_refs_for_update(None) if r.get_kind() == Flatpak.RefKind.APP]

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
                        self._transaction(i, lambda t, i=i: t.add_update(self.installees[i][2], None, None), ref=self.installees[i][2])
            haut = boite(texte(T("À mettre à jour", "To update"), "t21", hexpand=True), bouton(T("Tout mettre à jour", "Update all"), "plein", tout), margin_top=8, margin_bottom=8)
            coque.append(defile(boite(haut, self.liste(r), vertical=True), large=1240))
        en_fond(cherche, montre)
        return coque

    def p_recherche(self):
        if not self.applis:
            return self.attente()
        mots = self.cherche.get_text().strip()
        q, notes = simple(mots), []
        for i, a in self.applis.items():
            n, g, long = a["cles"]
            if i in CHOIX or i in GENRES:
                g += " " + simple(self.fiche_de(i)[1])
            p = 5 * (n == q) + 3 * n.startswith(q) + 2 * (q in n) + (q in g) + .5 * (q in long)
            if p or q == i.lower():
                notes.append((-p, self.rang.get(i, 9999), n, i))
        if notes:
            return self.p_liste(T(f"Résultats pour « {mots} »", f"Results for “{mots}”"), [n[-1] for n in sorted(notes)], False)[0]
        return vide(T(f"Rien pour « {mots} »", f"Nothing for “{mots}”"), T("Essaie « musique », « dessin » ou « vidéo ».", "Try “music”, “drawing” or “video”."), "loupe")

    def _retour(self):
        r = Gtk.Button(child=boite(trait("retour", 18), texte(T("Retour", "Back")), espace=6), css_classes=["retour"], halign=Gtk.Align.START)
        r.connect("clicked", lambda _b: self.revient())
        return r

    def revient(self):
        if not self.chemin:
            return self.va_onglet(self.onglet)
        page, self.page = self.chemin.pop()
        self._glisse(page, -1)

    def p_fiche(self, i):
        nom, genre, qui, licence, long = self.fiche_de(i)
        boutons = boite(Obtenir(self, i), espace=8, margin_top=12)
        if i in self.installees and i not in self.en_cours and not self.arcs.get(i, {}).get("systeme"):
            boutons.append(bouton(T("Désinstaller", "Uninstall"), "discret", lambda: self.enleve(i)))
        haut = boite(self.icone(i, 128), boite(texte(nom, "t34", wrap=True), texte(genre, "gris", wrap=True), boutons, vertical=True, espace=2, valign=Gtk.Align.CENTER, hexpand=True), espace=26, margin_top=14, margin_bottom=22)
        b = boite(self._retour(), haut, vertical=True)
        vues = self.applis.get(i, {}).get("vues", [])
        if vues:
            rang = boite(espace=14)
            for u in vues:
                rang.append(self.photo(u, 400, 250))
            b.append(Gtk.ScrolledWindow(child=rang, vscrollbar_policy=Gtk.PolicyType.NEVER, margin_bottom=22))
        b.append(texte(long, "t18", wrap=True, max_width_chars=70, selectable=False))
        table = boite(vertical=True, margin_top=22, halign=Gtk.Align.START, width_request=560)
        a, n = self.externes.get(i), self.arcs.get(i)
        faits = (
            ("Version", n["version"]), (T("Auteur", "Author"), n["auteur"] or T("Inconnu de Teraoctet", "Unknown to Teraoctet")),
            (T("Autorisé", "Allowed"), "\n".join(p["phrase"] for p in n["permission"] if p["accordee"]) or T("Rien", "Nothing")),
            (T("Refusé", "Refused"), "\n".join(p["phrase"] for p in n["permission"] if not p["accordee"])),
            (T("Pour changer", "To change"), T("Ouvre à nouveau son fichier .arc", "Open its .arc file again") if n["permission"] and not n["systeme"] else ""),
            (T("À savoir", "Good to know"), T("Livrée avec Teraoctet", "Comes with Teraoctet") if n["systeme"] else "")) if n else (
            (T("Éditeur", "Publisher"), qui), (T("Licence", "Licence"), licence), ("Source", "Flathub")) if not a else (
            ("Version", a["version"]), (T("Éditeur", "Publisher"), a["auteur"]), ("Source", a["origine"] or T("Un fichier téléchargé", "A downloaded file")),
            (T("Mises à jour", "Updates"), T("Une fois par jour, si l'éditeur les propose", "Once a day, if the publisher offers them") if a["genre"] == "deb" else T("Télécharge le nouveau fichier et ouvre-le", "Download the new file and open it")), (T("À savoir", "Good to know"), dit_avis(a)))
        for c, v in faits:
            if v:
                table.append(boite(texte(c, "gris", width_request=120), texte(v, wrap=True, natural_wrap_mode=Gtk.NaturalWrapMode.NONE, max_width_chars=48), classes=["fait"]))
        b.append(table)
        return defile(b, large=900), "fiche:" + i

    # --- Fichiers ouverts : .arc, .deb, .AppImage, .exe, .msi, .apk et .flatpakref ---
    def va(self, arg, cl):
        if arg.startswith("appstream:"):
            self.montre(self.p_fiche(urllib.parse.urlparse(arg).netloc.removesuffix(".desktop") or arg.split(":")[1].strip("/")), 0)
        elif arg.startswith("flatpak+https://dl.flathub.org/"):  # le bouton "Install" du site flathub.org
            self.montre(self.p_fiche(os.path.basename(urllib.parse.urlparse(arg).path).removesuffix(".flatpakref")), 0)
        elif arg in self.onglets:
            self.va_onglet(arg)
        elif arg.startswith("enleve:"):  # le menu d'une icone
            en_fond(self._lit_installees, lambda r, e: [self._recoit_installees(r, e), i := arg[7:], (self.montre(self.p_fiche(i), 0), self.enleve(i)) if i in self.installees else self.va_onglet("installees")])
        elif arg.lower().endswith((".arc", ".deb", ".appimage", ".exe", ".msi", ".apk", ".flatpakref", *externe.SANS_FENETRE)):
            chemin = cl.create_file_for_arg(arg).get_path()
            self.montre((self.attente(T("Lecture du fichier", "Reading the file"), os.path.basename(chemin)), "lecture"), 0)
            en_fond(lambda: self._lit_fichier(chemin), lambda r, e: self.montre(self.p_illisible(chemin, e) if e else self.p_arc(r) if chemin.lower().endswith(".arc") else self.p_externe(r) if isinstance(r, dict) else self.p_fichier(chemin, *r), 0))

    @staticmethod
    def _lit_fichier(chemin):
        if chemin.lower().endswith(".arc"):
            return natives.examine(chemin) | {"origine": externe.origine(chemin)}
        if not chemin.endswith(".flatpakref"):
            return externe.examine(chemin)
        k = GLib.KeyFile()
        k.load_from_file(chemin, 0)
        return k.get_string("Flatpak Ref", "Title") if k.has_key("Flatpak Ref", "Title") else k.get_string("Flatpak Ref", "Name"), "Flatpak", "", k.get_string("Flatpak Ref", "Name")

    def p_illisible(self, chemin, e):
        return vide(os.path.basename(chemin), dit(e)), "fichier"

    def p_arc(self, f):
        """La fenetre d'installation d'une appli .arc : qui l'a faite, et ce qu'elle demande, une permission a la fois."""
        self.fichiers[f["cle"]] = f
        f["choix"] = [p["cle"] for p in f["permission"] if p["accordee"]]

        def choisit(b, _p, cle):
            (f["choix"].append if b.get_active() else f["choix"].remove)(cle)
        demandes = []
        for p in f["permission"]:
            b = Gtk.Switch(active=p["accordee"])
            b.connect("notify::active", choisit, p["cle"])
            demandes.append(ligne(p["phrase"], T("Nouveau dans cette version", "New in this version") if f["installee"] and p["nouvelle"] else "", b))
        qui = ligne(f["auteur"], T("Auteur vérifié : le fichier est intact, et c'est bien lui qui l'a signé.", "Verified author: the file is intact, and they are the one who signed it."), trait("coche")) if f["auteur"] else ligne(
            T("Auteur inconnu", "Unknown author"), (T(f"Le fichier vient de {f['origine']}. ", f"The file comes from {f['origine']}. ") if f["origine"] else "")
            + T("Le fichier est intact, mais Teraoctet ne connaît pas la personne qui l'a signé. Installe-la seulement si tu lui fais confiance.", "The file is intact, but Teraoctet does not know who signed it. Only install it if you trust them."))
        lignes = [qui, ligne(T("Où elle s'installe", "Where it goes"), T("Dans ton dossier personnel, enfermée à part. Aucun mot de passe n'est demandé.", "In your home folder, locked in its own area. No password is needed."))]
        if f["installee"]:
            lignes.insert(0, ligne(T("Déjà installée", "Already installed"), "Version " + f["installee"] + T(". Tes réglages seront gardés.", ". Your settings will be kept.")))
        mots = boite(texte(f["nom"], "t34", wrap=True), texte("Version " + f["version"], "gris"), boite(Obtenir(self, f["cle"]), margin_top=12), vertical=True, espace=2, valign=Gtk.Align.CENTER, hexpand=True)
        return defile(boite(
            boite(self.icone(f["cle"], 112, f["icone"]), mots, espace=26, margin_top=14, margin_bottom=22), texte(f["resume"], "t18", wrap=True, max_width_chars=70, margin_bottom=18, visible=bool(f["resume"])), bloc(*lignes),
            texte(T("Ce qu'elle demande", "What it asks for"), "t21", margin_top=12, margin_bottom=2),
            texte(T("Tu choisis. Elle s'installe même si tu refuses tout.", "You choose. It installs even if you refuse everything.") if demandes else T("Rien : ni Internet, ni tes fichiers, ni le micro, ni la caméra.", "Nothing: no Internet, files, microphone or camera."), "gris", wrap=True, margin_bottom=10),
            *([bloc(*demandes)] if demandes else []), vertical=True), large=760), "fichier"

    def p_externe(self, f):
        """La fenetre d'installation d'un fichier qui ne vient pas de la Boutique."""
        i, la = f["cle"], self.externes.get(f["cle"])
        mots = boite(texte(f["nom"], "t34", wrap=True), texte("  ·  ".join(x for x in (f["version"] and "Version " + f["version"], f["auteur"]) if x), "gris", wrap=True), vertical=True, espace=2, valign=Gtk.Align.CENTER, hexpand=True)
        lignes = []
        if f["refus"]:
            lignes.append(ligne(T("Impossible dans la zone à part", "Not possible in the separate area") if f["genre"] == "deb" else T("Cette appli ne peut pas marcher ici", "This app cannot work here"), dit(externe.Souci(f["refus"]))))
        else:
            self.fichiers[i] = f
            mots.append(boite(Obtenir(self, i), margin_top=12))
            if la:
                lignes.append(ligne(T("Déjà installée", "Already installed"), "Version " + la["version"] if la["version"] else T("Tes réglages seront gardés.", "Your settings will be kept.")))
            ou = {"exe": T("Dans un faux disque Windows, fait pour elle seule.", "In a pretend Windows disk, made just for it."), "apk": T("Dans un Android à part, éteint quand aucune appli Android n'est ouverte.", "In a separate Android, switched off when no Android app is open.")}.get(
                f["genre"], T("Dans une zone à part, séparée du système.", "In an area of its own, separate from the system."))
            if f["genre"] == "deb" and not os.path.isdir(externe.RACINE):
                ou += T(" La première fois, Teraoctet la prépare : compte quelques minutes.", " The first time, Teraoctet gets it ready: allow a few minutes.")
            elif f["genre"] == "exe" and not windows.prete():
                ou += T(" La première fois, Teraoctet télécharge Wine, qui fait marcher les applis Windows.", " The first time, Teraoctet downloads Wine, which runs Windows apps.")
            elif f["genre"] == "apk" and not android.prete():
                ou += T(" La première fois, Teraoctet télécharge Android : environ 1 Go.", " The first time, Teraoctet downloads Android: about 1 GB.")
            peut = {"exe": T("Tes documents, tes photos, tes téléchargements, Internet, le son et le micro. Les applis Windows peuvent aussi voir les fichiers les unes des autres.", "Your documents, photos, downloads, the Internet, sound and microphone. Windows apps can also see each other's files."),
                    "apk": T("Internet, le son et le micro. Elle ne voit pas tes documents ni tes photos.", "The Internet, sound and microphone. It does not see your documents or photos.")}.get(
                f["genre"], T("Tes documents, tes photos, Internet, le son, le micro et la caméra. Pas tes mots de passe enregistrés, ni les réglages du système.", "Your documents, photos, the Internet, sound, microphone and camera. Not your saved passwords, nor the system settings."))
            lignes += [ligne(T("Où elle s'installe", "Where it goes"), ou), ligne(T("Ce qu'elle pourra utiliser", "What it can use"), peut)]
            if f.get("avis"):
                lignes.append(ligne(T("Risque de ne pas marcher", "May not work"), dit_avis(f)))
            elif f["genre"] == "exe":
                lignes.append(ligne(T("À savoir", "Good to know"), T("Certaines applis Windows ne marchent pas ici. Si la Boutique a la même, préfère-la. Pour un jeu, essaie d'abord Steam.", "Some Windows apps do not work here. If the Store has the same one, choose it. For a game, try Steam first.")))
        lignes.insert(0, ligne(T("D'où vient ce fichier", "Where this file comes from"), f["origine"] or T("On ne sait pas. Installe-le seulement si tu fais confiance au site où tu l'as pris.", "We don't know. Only install it if you trust the site you got it from.")))
        if f["service"] and not f["refus"]:
            lignes.append(ligne(T("À savoir", "Good to know"), T("Une partie de cette appli est faite pour tourner en permanence dans le système. Dans la zone à part, cette partie ne marchera pas.", "Part of this app is meant to run all the time inside the system. In the separate area, that part will not work.")))
        b = boite(boite(self.icone(i, 112, f["image"]), mots, espace=26, margin_top=14, margin_bottom=22), texte(f["detail"], "t18", wrap=True, max_width_chars=70, margin_bottom=18, visible=bool(f["detail"])), bloc(*lignes), vertical=True)
        if f["genre"] == "deb" and (f["service"] or f["refus"]):
            b.append(bouton(T("Installer dans le système…", "Install into the system…"), "discret", lambda: self.systeme(f)))
            b.get_last_child().set_halign(Gtk.Align.START)
        return defile(b, large=760), "fichier"

    def systeme(self, f):
        """Pour un pilote, il n'y a pas d'autre moyen : il entre dans le systeme, avec tous les droits."""
        d = Adw.AlertDialog(heading=T("Lui donner tous les droits ?", "Give it full rights?"),
                            body=T("Dans le système, ce fichier peut tout changer sur ce PC, et l'empêcher de démarrer s'il est mal fait. Continue seulement si c'est un pilote pris sur le site du fabricant.", "Inside the system, this file can change anything on this PC, and stop it from starting if it is badly made. Only continue if it is a driver from the manufacturer's site."))
        d.add_response("non", T("Annuler", "Cancel"))
        d.add_response("oui", T("Installer dans le système", "Install into the system"))
        d.set_response_appearance("oui", Adw.ResponseAppearance.DESTRUCTIVE)

        def reponse(_d, r):
            if r == "oui":
                self.infos.add_toast(Adw.Toast(title=T("Installation en cours…", "Installing…"), timeout=4))
                self._met("systeme", lambda _avance: administrateur("apt-get", "install", "-y", f["chemin"]), lambda e: e or self.infos.add_toast(Adw.Toast(title=T(f"{f['nom']} est installé.", f"{f['nom']} is installed."), timeout=12)))
        d.connect("response", reponse)
        d.present(self)

    def p_fichier(self, chemin, nom, version, detail, ident):
        def installe():
            self._transaction(ident, lambda t: t.add_install_flatpakref(GLib.Bytes.new(open(chemin, "rb").read())), lambda e: e or self.montre(self.p_fiche(ident), 1))
        b = bouton(T("Installer", "Install"), "plein", installe)
        note = T("Ce fichier ne vient pas de la Boutique. Installe-le seulement si tu fais confiance au site d'où il vient.", "This file does not come from the Store. Only install it if you trust the site it came from.")
        im = Gtk.Image(icon_name="package-x-generic", pixel_size=px(112), css_classes=["icone"])
        c = boite(im, texte(nom, "t32", xalign=.5, wrap=True), texte(version, "gris", xalign=.5), texte(detail, xalign=.5, wrap=True, justify=Gtk.Justification.CENTER, max_width_chars=52, margin_top=6),
                  texte(note, "gris", "petit", xalign=.5, wrap=True, justify=Gtk.Justification.CENTER, max_width_chars=52, margin_top=10, margin_bottom=14), vertical=True, espace=2, valign=Gtk.Align.CENTER, halign=Gtk.Align.CENTER, vexpand=True)
        b.set_halign(Gtk.Align.CENTER)
        c.append(b)
        return c, "fichier"


from gi.repository import Graphene, Gsk  # noqa: E402

if __name__ == "__main__":
    sys.exit(Appli("org.teraoctet.Boutique", Fenetre).run(sys.argv))
