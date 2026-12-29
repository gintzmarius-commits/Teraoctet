#!/usr/bin/python3 -I
"""Sans aucune permission, une appli peut quand meme ouvrir LE fichier que tu choisis, et lui seul."""
import gi, os
gi.require_version("Gtk", "4.0")
from gi.repository import Gio, GLib, Gtk


def choisi(d, r):
    try:
        f = d.open_finish(r)
        t = f"{f.get_path()} contient {f.load_contents(None)[1].decode()}\nautour : {os.listdir(os.path.dirname(f.get_path()))}\n"
    except GLib.Error as e:
        t = f"ERREUR {e.message}\n"
    open("/maison/choix.txt", "w").write(t + f"Images {os.path.exists('/maison/Images')}\n")


def demarre(a):
    w = Gtk.ApplicationWindow(application=a, title="Choisir", default_width=400, default_height=300)
    w.present()
    Gtk.FileDialog().open(w, None, choisi)


a = Gtk.Application(application_id=os.environ["ARC"])
a.connect("activate", demarre)
a.run()
