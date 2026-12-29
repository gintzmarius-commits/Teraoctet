#!/usr/bin/python3 -I
"""Une fenetre qui compte le temps qui passe, et qui a une bonne raison de ne pas etre mise en pause, selon le nom de l'appli."""
import os, socket, subprocess, threading, time
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gio, GLib, Gtk

QUOI = os.environ["ARC"].split(".")[-1]
n = 0


def compte():
    global n
    n += 1
    open("/maison/compte.txt", "w").write(f"{n}\n")
    return True


def telecharge():
    s = socket.create_connection(("127.0.0.1", 8099))
    while s.recv(65536):
        pass


def calcule():
    while True:
        t = time.time()
        while time.time() - t < .3:
            pass
        time.sleep(.7)


def demarre(a):
    if a.get_active_window():
        a.get_active_window().present()
        return
    b = Gtk.Button(label="Copier")
    b.connect("clicked", lambda _b: b.get_clipboard().set("copie-depuis-" + QUOI))
    w = Gtk.ApplicationWindow(application=a, title=QUOI, default_width=400, default_height=300, child=b)
    w.present()
    if QUOI == "Joue":
        subprocess.Popen(["pacat", "/dev/zero"])
    if QUOI == "Lecteur":
        Gio.bus_own_name(Gio.BusType.SESSION, "org.mpris.MediaPlayer2." + os.environ["ARC"], 0, None, None, None)
    if QUOI == "Attend":
        a.inhibit(w, Gtk.ApplicationInhibitFlags.SUSPEND, "Pour les tests")
    if QUOI in ("Telecharge", "Calcule"):
        threading.Thread(target=globals()[QUOI.lower()], daemon=True).start()
    GLib.timeout_add(200, compte)


a = Gtk.Application(application_id=os.environ["ARC"])
a.connect("activate", demarre)
a.run()
