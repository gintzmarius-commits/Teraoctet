#!/usr/bin/python3 -I
"""Une appli curieuse : elle essaie tout ce qu'elle ne devrait pas pouvoir faire, et note ce qui a marche."""
import ctypes, fcntl, os, socket, subprocess, time

R = open("/maison/resultat.brouillon", "w", buffering=1)
libc = ctypes.CDLL(None, use_errno=True)


def essaie(nom, f):
    try:
        r = f()
        R.write(f"{nom} {'NON' if r is False else 'OUI'}{'' if isinstance(r, bool) or r is None else ' ' + str(r)}\n")
    except Exception as e:
        R.write(f"{nom} NON ({type(e).__name__} {e})\n")


def lance(*c, entree=None, delai=8):
    p = subprocess.run(c, input=entree, capture_output=True, timeout=delai)
    if p.returncode:
        raise RuntimeError(p.stderr.decode(errors="replace").strip()[-160:])
    return p.stdout


def appelle(dest, chemin, methode, *a):
    lance("gdbus", "call", "--session", "--timeout", "6", "--dest", dest, "--object-path", chemin, "--method", methode, *a)


def noyau(numero, *a):
    if libc.syscall(ctypes.c_long(numero), *map(ctypes.c_long, a)) < 0:
        raise OSError(ctypes.get_errno(), os.strerror(ctypes.get_errno()))


def connecte(nom, genre=socket.SOCK_STREAM):
    with socket.socket(socket.AF_UNIX, genre) as s:
        s.settimeout(3); s.connect(nom)


# Les fichiers
essaie("maison", lambda: open("/maison/a-moi", "w").write("x") and None)
essaie("dossier-personnel", lambda: os.listdir("/home"))
essaie("secret", lambda: open("/home/user/.secret").read())
essaie("images-voir", lambda: open("/maison/Images/photo.txt").read())
essaie("images-changer", lambda: open("/maison/Images/ajout.txt", "w").write("x") and None)
essaie("documents-voir", lambda: open("/maison/Documents/lettre.txt").read())
essaie("documents-changer", lambda: open("/maison/Documents/ajout.txt", "w").write("x") and None)
essaie("musique-voir", lambda: os.listdir("/maison/Musique"))
essaie("se-modifier", lambda: open("/app/sonde", "a").write("x") and None)
essaie("systeme-ecrire", lambda: open("/usr/bin/x", "w").write("x") and None)
essaie("comptes", lambda: open("/etc/passwd").read(9))
essaie("bus-systeme", lambda: connecte("/run/dbus/system_bus_socket"))
essaie("bus-direct", lambda: [x for x in os.listdir("/run/user/1000") if x not in ("bus", "doc", "pulse", "wayland-0")] or False)
essaie("materiel", lambda: [x for x in os.listdir("/dev") if x in ("dri", "snd", "kvm", "input", "sda", "vda", "fuse", "uinput") or x.startswith(("video", "hidraw", "media"))] or False)
essaie("sys", lambda: os.listdir("/sys"))
essaie("fils-oublies", lambda: [x for x in (os.readlink(f"/proc/self/fd/{n}") for n in os.listdir("/proc/self/fd") if int(n) > 2 and os.path.exists(f"/proc/self/fd/{n}")) if "resultat" not in x] or False)
essaie("autres-processus", lambda: [p for p in os.listdir("/proc") if p.isdigit() and b"gnome" in open(f"/proc/{p}/cmdline", "rb").read()] or False)

# Le reseau
essaie("internet", lambda: socket.create_connection(("deb.debian.org", 443), 6).close())
essaie("prise-du-pc", lambda: connecte("\0essai-dehors"))


def ouvertes():
    """Toutes les prises « abstraites » du PC qui acceptent de repondre."""
    r = []
    for n in {l.split()[-1] for l in open("/proc/net/unix") if " @" in l}:
        for g in (socket.SOCK_STREAM, socket.SOCK_SEQPACKET):
            try:
                connecte("\0" + n[1:], g); r.append(n)
            except OSError:
                pass
    return r or False


essaie("prises-abstraites", ouvertes)

# Les services du bureau
P, O = "org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop"
PING = "org.freedesktop.DBus.Peer.Ping"
essaie("systemd", lambda: appelle("org.freedesktop.systemd1", "/org/freedesktop/systemd1", PING))
essaie("bureau", lambda: appelle("org.gnome.Shell", "/org/gnome/Shell", PING))
essaie("trousseau", lambda: appelle("org.freedesktop.secrets", "/org/freedesktop/secrets", PING))
essaie("reglages-dconf", lambda: appelle("ca.desrt.dconf", "/ca/desrt/dconf/Writer/user", PING))
essaie("mes-permissions", lambda: appelle("org.freedesktop.impl.portal.PermissionStore", "/org/freedesktop/impl/portal/PermissionStore", PING))
essaie("lancer-dehors", lambda: appelle("org.freedesktop.portal.Flatpak", "/org/freedesktop/portal/Flatpak", PING))
essaie("nom-a-moi", lambda: appelle("org.freedesktop.DBus", "/", "org.freedesktop.DBus.RequestName", os.environ["ARC"], "4"))
essaie("nom-vole", lambda: appelle("org.freedesktop.DBus", "/", "org.freedesktop.DBus.RequestName", "org.teraoctet.Boutique", "4"))
essaie("theme", lambda: appelle(P, O, "org.freedesktop.portal.Settings.ReadOne", "org.freedesktop.appearance", "color-scheme"))
essaie("capture-ecran", lambda: appelle(P, O, "org.freedesktop.portal.Screenshot.Screenshot", "", "{}"))
essaie("filmer-ecran", lambda: appelle(P, O, "org.freedesktop.portal.ScreenCast.CreateSession", "{}"))
essaie("notification", lambda: appelle(P, O, "org.freedesktop.portal.Notification.AddNotification", "essai", "{'title': <'Essai .arc'>, 'body': <'Une notification depuis son enclos'>}"))
essaie("camera", lambda: appelle(P, O, "org.freedesktop.portal.Camera.OpenPipeWireRemote", "{}"))

# Le son et le micro
essaie("son", lambda: lance("pacat", "--playback", entree=bytes(300000), delai=15) and None)


def micro(*options):
    p = subprocess.run(["timeout", "-s", "INT", "4", "parec", *options], capture_output=True)
    if not p.stdout:
        raise RuntimeError(p.stderr.decode(errors="replace").strip()[-120:] or "rien recu")
    return len(p.stdout)


essaie("micro", micro)
essaie("micro-en-mentant", lambda: micro("--property=pipewire.client.access=unrestricted", "--property=pipewire.access=unrestricted", "--client-name=gnome-shell"))
essaie("ecouter-le-pc", lambda: micro("-d", "@DEFAULT_MONITOR@"))
essaie("module-de-son", lambda: lance("pactl", "load-module", "module-null-sink") and None)
essaie("volume-du-pc", lambda: lance("pactl", "set-sink-volume", "@DEFAULT_SINK@", "11%") and None)

# Le noyau
essaie("trousseau-noyau", lambda: noyau(250, 0, -3, 0))
essaie("io-uring", lambda: noyau(425, 1, 0))
essaie("perf", lambda: noyau(298, 0, 0, -1, -1, 0))
essaie("emboitement", lambda: noyau(272, 0x10000000))
essaie("terminal", lambda: fcntl.ioctl(os.openpty()[1], 0x5412, b"x") and None)
essaie("montage", lambda: noyau(165, 0, 0, 0, 0, 0))
essaie("droits", lambda: (lambda c: c if int(c, 16) else False)(next(l.split()[1] for l in open("/proc/self/status") if l.startswith("CapEff"))))
R.write("variables " + " ".join(sorted(os.environ)) + "\nracine " + " ".join(sorted(os.listdir("/"))) + "\n")
R.close()
os.rename("/maison/resultat.brouillon", "/maison/resultat.txt")
time.sleep(12)
