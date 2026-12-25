"""Photos : toutes les images du dossier Images, et une visionneuse qui part de la vignette."""
import os
import sys

import gi

gi.require_version("GdkPixbuf", "2.0")
from gi.repository import GdkPixbuf, GObject, Graphene, Gsk  # noqa: E402
from commun import *  # noqa: E402

SORTES = (".jpg", ".jpeg", ".png", ".webp", ".gif", ".avif", ".heic", ".bmp", ".tif", ".tiff")


class Photo(GObject.Object):
    def __init__(self, chemin):
        super().__init__()
        self.chemin, self.vignette = chemin, None


class Visionneuse(Gtk.Widget):
    """La photo grandit depuis sa vignette, et y retourne."""

    def __init__(self, fen):
        super().__init__(visible=False, focusable=True, hexpand=True, vexpand=True)
        self.fen, self.image, self.depart, self.t, self.sens = fen, None, None, 0, 1
        self.anim = None
        c = Gtk.GestureClick()
        c.connect("released", lambda *_: self.ferme())
        self.add_controller(c)

    def ouvre(self, image, depart):
        self.image, self.depart = image, depart
        self.set_visible(True)
        self.grab_focus()
        self._va(1)

    def ferme(self):
        self._va(0)

    def _va(self, vers):
        self.sens = vers
        if self.anim:
            self.anim.pause()
        self.anim = Adw.SpringAnimation.new(self, self.t, vers, Adw.SpringParams.new(1, 1, 420 if vers else 520), Adw.CallbackAnimationTarget.new(self._pas))
        self.anim.set_epsilon(.001)
        self.anim.connect("done", lambda *_: self.sens == 0 and self._fini())
        self.anim.play()

    def _pas(self, v):
        self.t = v
        self.queue_draw()

    def _fini(self):
        self.set_visible(False)
        self.fen.vue_fermee()

    def do_snapshot(self, s):
        if not self.image:
            return
        L, H, t = self.get_width(), self.get_height(), self.t
        fond = self.get_color().copy()  # clair si le texte est sombre
        clair = fond.red < .5
        fond.red = fond.green = fond.blue = 1 if clair else .114
        fond.alpha = max(0, min(1, t))
        s.append_color(fond, Graphene.Rect().init(0, 0, L, H))
        iw, ih = self.image.get_width(), self.image.get_height()
        z = min((L - 48) / iw, (H - 32) / ih)
        w, h = iw * z, ih * z
        x0, y0, w0, h0 = self.depart
        x, y = x0 + ((L - w) / 2 - x0) * t, y0 + ((H - h) / 2 - 4 - y0) * t
        cw, ch = w0 + (w - w0) * t, h0 + (h - h0) * t
        r = Gsk.RoundedRect()
        r.init_from_rect(Graphene.Rect().init(x, y, cw, ch), 16)
        s.push_rounded_clip(r)
        k = max(cw / iw, ch / ih)  # remplit la vignette comme elle etait, puis montre tout
        s.append_scaled_texture(self.image, Gsk.ScalingFilter.TRILINEAR, Graphene.Rect().init(x + (cw - iw * k) / 2, y + (ch - ih * k) / 2, iw * k, ih * k))
        s.pop()


class Fenetre(Adw.ApplicationWindow):
    STYLE = """
gridview.mos { background: none; padding: 4px 21px 21px; }
gridview.mos > child { padding: 3px; border-radius: 18px; background: none; }
.vig { border-radius: 16px; background-color: var(--creux); }
.rond { min-width: 36px; min-height: 36px; padding: 0; border-radius: 18px; background: none; box-shadow: none; }
.rond:hover { background-color: var(--creux); }
"""

    def __init__(self, app):
        super().__init__(application=app, title="Photos", default_width=px(880), default_height=px(600))
        self.set_size_request(px(580), px(380))
        self.dossier = GLib.get_user_special_dir(GLib.UserDirectory.DIRECTORY_PICTURES) or GLib.get_home_dir()
        self.liste = Gio.ListStore(item_type=Photo)
        self.choix = Gtk.NoSelection(model=self.liste)
        self.ici = None
        f = Gtk.SignalListItemFactory()
        f.connect("setup", self._prepare)
        f.connect("bind", self._remplit)
        self.grille = Gtk.GridView(model=self.choix, factory=f, min_columns=2, max_columns=8, single_click_activate=True, css_classes=["mos"])
        self.grille.connect("activate", lambda _g, n: self.agrandit(n))
        self.pile = Gtk.Stack(vexpand=True)
        self.pile.add_named(Gtk.ScrolledWindow(child=self.grille, hscrollbar_policy=Gtk.PolicyType.NEVER), "grille")
        self.pile.add_named(vide(T("Aucune photo pour l'instant", "No photos yet"), T("Les images que tu mets dans le dossier Images arrivent ici.", "Pictures you put in the Pictures folder show up here."), "image",
                                 bouton(T("Ouvrir le dossier Images", "Open the Pictures folder"), "obtenir", lambda: lance("xdg-open", self.dossier))), "vide")
        self.vue = Visionneuse(self)
        o = Gtk.Overlay(child=self.pile)
        o.add_overlay(self.vue)
        self.titre = texte("Photos", "titre")
        self.retour = self._rond("retour", T("Toutes les photos", "All photos"), self.vue.ferme)
        self.outils = boite(self._rond("image", T("Mettre en fond d'écran", "Set as wallpaper"), self.en_fond_ecran), self._rond("bac", T("Mettre à la corbeille", "Move to trash"), self.jette), espace=4)
        self.set_content(boite(entete(gauche=boite(self.retour, self.titre, espace=6), droite=self.outils), o, vertical=True))
        self.retour.set_visible(False)
        self.outils.set_visible(False)
        t = Gtk.EventControllerKey(propagation_phase=Gtk.PropagationPhase.CAPTURE)
        t.connect("key-pressed", self._touche)
        self.add_controller(t)
        self.guet = Gio.File.new_for_path(self.dossier).monitor_directory(0, None)
        self.guet.connect("changed", lambda *_: self._bientot())
        self._attente = 0
        self.relit()

    def _rond(self, signe, nom, f):
        b = Gtk.Button(child=trait(signe), tooltip_text=nom, css_classes=["rond"], valign=Gtk.Align.CENTER)
        b.connect("clicked", lambda _b: f())
        return b

    def _bientot(self):
        if not self._attente:
            self._attente = GLib.timeout_add(600, self.relit)

    def relit(self):
        self._attente = 0

        def cherche():
            t = []
            for d, dossiers, noms in os.walk(self.dossier):
                dossiers[:] = [x for x in dossiers if not x.startswith(".")]
                t += [os.path.join(d, n) for n in noms if n.lower().endswith(SORTES) and not n.startswith(".")]
            return sorted(t, key=lambda p: -os.stat(p).st_mtime)[:4000]

        def recoit(r, _e):
            if r is not None and r != [p.chemin for p in self.liste]:
                self.liste.splice(0, self.liste.get_n_items(), [Photo(p) for p in r])
            self.pile.set_visible_child_name("grille" if self.liste.get_n_items() else "vide")
        en_fond(cherche, recoit)
        return False

    def _prepare(self, _f, item):
        p = Gtk.Picture(content_fit=Gtk.ContentFit.COVER, css_classes=["vig"], overflow=Gtk.Overflow.HIDDEN)
        item.set_child(Gtk.AspectFrame(ratio=1.5, obey_child=False, child=p, hexpand=True))
        p.set_size_request(px(255), px(170))  # trois par ligne a la taille d ouverture

    def _remplit(self, _f, item):
        photo, im = item.get_item(), item.get_child().get_child()
        photo.cadre = im
        im.set_paintable(photo.vignette)
        if photo.vignette:
            return

        def lit():
            b = GdkPixbuf.Pixbuf.new_from_file_at_scale(photo.chemin, 560, 560, True).apply_embedded_orientation()
            return Gdk.Texture.new_for_pixbuf(b)

        def pose(t, _e):
            photo.vignette = t
            if item.get_item() == photo:
                im.set_paintable(t)
        en_fond(lit, pose)

    def _rect(self, photo):
        c = getattr(photo, "cadre", None)
        ok, r = c.compute_bounds(self.vue) if c and c.get_mapped() else (False, None)
        return (r.get_x(), r.get_y(), r.get_width(), r.get_height()) if ok else (self.get_width() / 2 - 60, self.get_height() / 2 - 40, 120, 80)

    def agrandit(self, n, change=False):
        if not 0 <= n < self.liste.get_n_items():
            return
        self.ici, photo = n, self.liste.get_item(n)
        self.retour.set_visible(True)
        self.outils.set_visible(True)
        self.titre.set_label(os.path.splitext(os.path.basename(photo.chemin))[0])
        self.vue.set_visible(True)
        d = self._rect(photo)
        if photo.vignette:
            self.vue.image, self.vue.depart = photo.vignette, d
        if not change:
            self.vue.ouvre(photo.vignette, d)

        def lit():
            e = 2400
            return Gdk.Texture.new_for_pixbuf(GdkPixbuf.Pixbuf.new_from_file_at_scale(photo.chemin, e, e, True).apply_embedded_orientation())

        def pose(t, _e):
            if t and self.ici == n:
                self.vue.image, self.vue.depart = t, d
                self.vue.queue_draw()
        en_fond(lit, pose)
        self.vue.queue_draw()

    def vue_fermee(self):
        self.ici = None
        self.titre.set_label("Photos")
        self.retour.set_visible(False)
        self.outils.set_visible(False)

    def _touche(self, _c, touche, *_):
        if self.ici is None:
            return False
        pas = {Gdk.KEY_Right: 1, Gdk.KEY_Left: -1}.get(touche)
        if pas:
            self.agrandit(self.ici + pas, True)
        elif touche in (Gdk.KEY_Escape, Gdk.KEY_BackSpace):
            self.vue.ferme()
        elif touche == Gdk.KEY_Delete:
            self.jette()
        else:
            return False
        return True

    def en_fond_ecran(self):
        u = Gio.File.new_for_path(self.liste.get_item(self.ici).chemin).get_uri()
        g = Gio.Settings.new("org.gnome.desktop.background")
        g.set_string("picture-uri", u)
        g.set_string("picture-uri-dark", u)

    def jette(self):
        n = self.ici
        Gio.File.new_for_path(self.liste.get_item(n).chemin).trash_async(0, None, lambda f, r: f.trash_finish(r))
        self.liste.remove(n)
        if self.liste.get_n_items():
            self.agrandit(min(n, self.liste.get_n_items() - 1), True)
        else:
            self.vue.ferme()

    def va(self, _arg, _cl):
        pass


if __name__ == "__main__":
    sys.exit(Appli("org.teraoctet.Photos", Fenetre).run(sys.argv))
