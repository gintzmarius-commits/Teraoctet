"""Ce que partagent Boutique, Parametres et Photos."""
import locale
import re
import subprocess
import threading

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Adw", "1")
from gi.repository import Adw, Gdk, Gio, GLib, Gtk, Pango  # noqa: E402

try:
    locale.setlocale(locale.LC_ALL, "")
except locale.Error:
    pass
FR = any(l.startswith("fr") for l in GLib.get_language_names())



def _echelle():
    """1 a partir de 1080 points de haut, moins sur un petit ecran. Meme calcul que K dans dock.js."""
    e = Gdk.Display.get_default()
    m = e and e.get_monitors().get_item(0)
    return max(.86, min(1, m.get_geometry().height / 1080)) if m else 1


K = _echelle()


def px(v):
    return round(v * K)


def _regle(k):
    return {c: px(v) if c.startswith("margin_") or c.endswith("_request") else v for c, v in k.items()}


STYLE = """
.titre { font-size: 17px; font-weight: 600; }
.lateral { min-width: 232px; border-right: 1px solid var(--ligne); }
.puce { min-width: 28px; min-height: 28px; border-radius: 10px; color: white; }
.bloc { background-color: var(--creux); border-radius: 20px; padding: 4px 18px; }
.lig { min-height: 44px; padding: 10px 0; }
.lig + .lig, .bloc > separator { border-top: 1px solid var(--ligne); background: none; }
.nom { font-weight: 600; }
.gris { color: color-mix(in srgb, currentColor 62%, transparent); }
.petit { font-size: 13.5px; }
.seg { background-color: var(--creux2); border-radius: 20px; padding: 4px; border-spacing: 2px; }
.seg button { min-height: 32px; padding: 0 14px; border-radius: 16px; background: none; box-shadow: none; font-weight: 500; color: color-mix(in srgb, currentColor 62%, transparent); }
.seg button:hover { background-color: color-mix(in srgb, var(--view-bg-color) 45%, transparent); }
.seg button:checked { background-color: var(--view-bg-color); color: var(--view-fg-color); box-shadow: 0 1px 3px rgb(15 31 64 / 14%); }
.obtenir { min-height: 36px; min-width: 60px; padding: 0 16px; border-radius: 18px; font-weight: 600; color: var(--accent-color); background-color: var(--choix); box-shadow: none; font-feature-settings: "tnum"; }
.obtenir:hover { background-color: color-mix(in srgb, #1b66f5 18%, var(--view-bg-color)); }
.plein { min-height: 40px; padding: 0 22px; border-radius: 20px; font-weight: 600; color: white; background-color: #1b66f5; box-shadow: none; }
.plein:hover { background-color: #1459df; }
.discret { min-height: 34px; padding: 0 14px; border-radius: 17px; background: none; box-shadow: none; font-weight: 600; }
.discret:hover { background-color: var(--creux); }
.icone { -gtk-icon-shadow: 0 2px 4px rgb(11 27 64 / 20%); }
.t21 { font-size: 21px; font-weight: 600; }
.t26 { font-size: 26px; font-weight: 600; }
.t34 { font-size: 34px; font-weight: 600; }
.t18 { font-size: 18px; }
.vert { color: #12a150; }
.cherche { min-height: 38px; border-radius: 19px; padding: 0 14px; background-color: var(--creux); min-width: 200px; }
.cherche:focus-within { outline: 2px solid #1b66f5; outline-offset: -2px; }
.t32 { font-size: 32px; font-weight: 600; letter-spacing: -0.4px; }
"""


def T(fr, en):
    return fr if FR else en


def trait(nom, taille=20):
    return Gtk.Image(icon_name=f"teraoctet-{nom}-symbolic", pixel_size=px(taille))


def texte(t, *classes, **k):
    k.setdefault("xalign", 0)
    e = Gtk.Label(label=t, css_classes=list(classes), **_regle(k))
    return e


def boite(*enfants, vertical=False, espace=0, classes=(), **k):
    b = Gtk.Box(orientation=Gtk.Orientation.VERTICAL if vertical else Gtk.Orientation.HORIZONTAL, spacing=px(espace), css_classes=list(classes), **_regle(k))
    for e in enfants:
        b.append(e)
    return b


def bouton(t, classe, f):
    b = Gtk.Button(label=t, css_classes=[classe], valign=Gtk.Align.CENTER)
    b.connect("clicked", lambda _b: f())
    return b


def entete(gauche=None, centre=None, droite=None, feux=True):
    """La barre du haut : boutons rouge, jaune, vert, puis ce qu'on veut."""
    h = Adw.HeaderBar(show_start_title_buttons=feux, show_end_title_buttons=False, title_widget=centre or Gtk.Box())
    if gauche:
        h.pack_start(gauche)
    if droite:
        h.pack_end(droite)
    return h


def defile(enfant, marges=(4, 24, 24, 24), large=None):
    haut, dr, bas, ga = map(px, marges)
    if large:
        enfant = Adw.Clamp(maximum_size=large, child=enfant)
    enfant.set_margin_top(haut)
    enfant.set_margin_end(dr)
    enfant.set_margin_bottom(bas)
    enfant.set_margin_start(ga)
    # NATURAL : la hauteur minimale des listes sur plusieurs colonnes est trop courte, le bas de la page serait coupe.
    return Gtk.ScrolledWindow(hscrollbar_policy=Gtk.PolicyType.NEVER, vexpand=True, hexpand=True, child=Gtk.Viewport(child=enfant, vscroll_policy=Gtk.ScrollablePolicy.NATURAL))


def ligne(titre, detail, fin=None):
    g = boite(texte(titre, "nom", wrap=True), vertical=True, espace=1, valign=Gtk.Align.CENTER, hexpand=True)
    g.detail = texte(detail or "", "gris", "petit", wrap=True, visible=bool(detail))
    g.append(g.detail)
    l = boite(g, espace=16, classes=["lig"])
    l.detail = g.detail
    if fin:
        fin.set_valign(Gtk.Align.CENTER)
        l.append(fin)
    return l


def bloc(*lignes):
    return boite(*lignes, vertical=True, classes=["bloc"], margin_bottom=14, valign=Gtk.Align.START)


def vide(titre, detail="", signe=None, *suite):
    """Le milieu d'une page qui n'a rien a montrer."""
    b = boite(vertical=True, espace=6, valign=Gtk.Align.CENTER, halign=Gtk.Align.CENTER, vexpand=True, hexpand=True)
    if signe:
        i = trait(signe, 44)
        i.add_css_class("vert" if signe == "coche" else "gris")
        b.append(i)
    b.append(texte(titre, "nom", "t18", xalign=.5, wrap=True, justify=Gtk.Justification.CENTER))
    if detail:
        b.append(texte(detail, "gris", xalign=.5, wrap=True, justify=Gtk.Justification.CENTER, max_width_chars=52))
    for e in suite:
        e.set_halign(Gtk.Align.CENTER)
        e.set_margin_top(px(12))
        b.append(e)
    return b


def segment(choix, actuel, f):
    b = boite(classes=["seg"])
    premier = None
    for v, n in choix:
        t = Gtk.ToggleButton(label=n, active=str(v) == str(actuel), group=premier)
        premier = premier or t
        t.connect("toggled", lambda t, v=v: t.get_active() and f(v))
        b.append(t)
    return b


def en_fond(travail, suite=None):
    """travail() dans un fil a part, puis suite(resultat, erreur) dans l'interface."""
    def fil():
        try:
            r, e = travail(), None
        except Exception as x:  # l'appli doit rester debout : l'erreur est montree a l'ecran
            r, e = None, x
        if suite:
            GLib.idle_add(lambda: suite(r, e) and False)
    threading.Thread(target=fil, daemon=True).start()


def lance(*commande):
    try:
        subprocess.Popen(commande, start_new_session=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    except OSError as e:
        print("teraoctet :", e)


class Appli(Adw.Application):
    """Une seule fenetre ; relancer l'appli avec un mot l'emmene a la bonne page."""

    def __init__(self, ident, fenetre):
        super().__init__(application_id=ident, flags=Gio.ApplicationFlags.HANDLES_COMMAND_LINE)
        self.fabrique, self.fen = fenetre, None

    def do_startup(self):
        Adw.Application.do_startup(self)
        c = Gtk.CssProvider()
        # Toutes les tailles suivent l'ecran, sauf les traits fins. Le texte courant suit par sa resolution.
        c.load_from_string(re.sub(r"\b(\d+(?:\.\d+)?)px", lambda m: m[0] if float(m[1]) < 4 else f"{float(m[1]) * K:.1f}px", STYLE + getattr(self.fabrique, "STYLE", "")))
        s = Gtk.Settings.get_default()
        s.props.gtk_xft_dpi = round((s.props.gtk_xft_dpi if s.props.gtk_xft_dpi > 0 else 96 * 1024) * K)
        Gtk.StyleContext.add_provider_for_display(Gdk.Display.get_default(), c, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
        a = Gio.SimpleAction.new("ferme", None)
        a.connect("activate", lambda *_: self.fen and self.fen.close())
        self.add_action(a)
        self.set_accels_for_action("app.ferme", ["<Control>w", "<Control>q"])

    def do_command_line(self, cl):
        if not self.fen:
            self.fen = self.fabrique(self)
            self.fen.connect("close-request", self._fermee)
        args = cl.get_arguments()[1:]
        if args:
            self.fen.va(args[0], cl)
        self.fen.present()
        return 0

    def _fermee(self, fen):
        if getattr(fen, "en_cours", None):  # la Boutique finit ce qu'elle installe, fenetre cachee, puis se ferme (voir _termine)
            fen.set_visible(False)
            return True
        self.fen = None
        return False


__all__ = ["Adw", "Appli", "FR", "Gdk", "Gio", "GLib", "Gtk", "Pango", "T", "bloc", "boite", "bouton", "defile", "en_fond", "entete", "lance", "ligne", "px", "segment", "texte", "trait", "vide"]
