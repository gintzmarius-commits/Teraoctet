"""« Partager ton ecran ? », sur le nouveau bureau : l'accord demande avant qu'une appli ne voie l'ecran.
Le portail nous lance, nous dit les ecrans, un par ligne, et attend le nom de celui qu'on choisit. Rien : c'est non."""
import sys

from commun import Adw, GLib, Gtk, T, boite

ecrans = sys.stdin.read().split()
choix = ecrans[:1]


def nom(e):
    return T("L'écran du PC", "This PC's screen") if e.startswith(("eDP", "LVDS", "DSI")) else T(f"L'écran branché ({e})", f"External screen ({e})")


Adw.init()
boucle = GLib.MainLoop()
d = Adw.AlertDialog(heading=T("Partager ton écran ?", "Share your screen?"),
                    body=T("Une appli veut voir ton écran. Elle verra tout ce qu'il montre, jusqu'à ce que tu cliques sur « Écran partagé » en haut.",
                           "An app wants to see your screen. It will see everything on it, until you click the blue label at the top."))
if len(ecrans) > 1:
    b, premier = boite(vertical=True, espace=6), None
    for e in ecrans:
        r = Gtk.CheckButton(label=nom(e), group=premier, active=premier is None)
        premier = premier or r
        r.connect("toggled", lambda r, e=e: r.get_active() and choix.__setitem__(0, e))
        b.append(r)
    d.set_extra_child(b)
d.add_response("non", T("Refuser", "Don't share"))
d.add_response("oui", T("Partager", "Share"))
d.set_response_appearance("oui", Adw.ResponseAppearance.SUGGESTED)
d.set_close_response("non")
d.connect("response", lambda _d, r: (r == "oui" and print(*choix), boucle.quit()))
d.present(None)
boucle.run()
