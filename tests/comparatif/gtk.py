import time, gi
gi.require_version("Gtk", "4.0"); gi.require_version("Adw", "1")
from gi.repository import Adw, Gio, GLib, Gtk


def ouvre(a):
    b, l = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=16, valign=Gtk.Align.CENTER), Gtk.Label(css_classes=["title-1"])
    b.append(l)
    for n in ("Alarme", "Minuteur", "Chronomètre"):
        b.append(Gtk.Button(label=n, halign=Gtk.Align.CENTER))
    tic = lambda: l.set_text(time.strftime("%H:%M:%S")) or True
    tic(); GLib.timeout_add_seconds(1, tic)
    Adw.ApplicationWindow(application=a, content=b, default_width=480, default_height=400).present()


a = Adw.Application(flags=Gio.ApplicationFlags.NON_UNIQUE); a.connect("activate", ouvre); a.run()
