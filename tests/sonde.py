#!/usr/bin/env python3
"""Lance dans la machine virtuelle, en root, par mesures.py : releve ce que le systeme consomme.

sonde.py repos NOM COMPTE      au repos : RAM, processus, services, demarrage, paquets
sonde.py charge NOM COMPTE     la meme chose, avec beaucoup d'applis ouvertes
sonde.py pression NOM COMPTE   ajoute des applis fictives de 300 Mo jusqu'a remplir la RAM, en revenant chaque fois sur une ancienne
"""
import json, os, pathlib, pwd, random, re, resource, signal, statistics, subprocess, sys, time

BLOC = 300  # Mo
RETOURS = pathlib.Path("/dev/shm/blocs")
APPLIS = ["org.gnome.Nautilus", "org.teraoctet.Boutique", "org.teraoctet.Photos", "org.teraoctet.Parametres", "org.gnome.TextEditor",
          "org.gnome.Calculator", "org.gnome.Console", "org.gnome.Papers", "org.gnome.Settings"]
# Une page web gourmande : 30 Mo de donnees et 3000 lignes. Chaque adresse 127.0.0.x compte comme un site different.
PAGE = """<!doctype html><title>Essai</title><body><script>
var t = new Uint8Array(30 << 20); for (let i = 0; i < t.length; i += 65536) crypto.getRandomValues(t.subarray(i, i + 65536));
for (let i = 0; i < 3000; i++) document.body.appendChild(document.createElement("p")).textContent = "Ligne " + i + " " + "teraoctet ".repeat(20);
</script>"""


def sh(cmd):
    return subprocess.run(cmd, shell=True, capture_output=True, text=True, errors="replace").stdout


def utilisateur(compte):
    return (f"runuser -u {compte} -- env XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-0 "
            "DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus ")


def memoire():
    m = {l.split(":")[0]: int(l.split()[1]) // 1024 for l in open("/proc/meminfo")}
    return {"totale": m["MemTotal"], "utilisee": m["MemTotal"] - m["MemAvailable"], "disponible": m["MemAvailable"], "partagee": m["Shmem"],
            "noyau": m["SUnreclaim"] + m["KernelStack"] + m["PageTables"], "swap": m["SwapTotal"], "swap_utilise": m["SwapTotal"] - m["SwapFree"]}


def processus():
    """PSS : la memoire partagee entre plusieurs processus est repartie, donc l'addition est juste."""
    r = []
    for d in pathlib.Path("/proc").glob("[0-9]*"):
        try:
            pss = int(re.search(r"^Pss:\s+(\d+)", (d / "smaps_rollup").read_text(), re.M)[1]) / 1024
            cmd = (d / "cmdline").read_bytes().replace(b"\0", b" ").decode(errors="replace").strip()
            r.append({"mo": round(pss, 1), "nom": (d / "comm").read_text().strip(), "compte": pwd.getpwuid(d.stat().st_uid).pw_name,
                      "service": (d / "cgroup").read_text().strip().split("/")[-1], "cmd": cmd[:160]})
        except (OSError, TypeError, KeyError):
            continue
    return sorted(r, key=lambda p: -p["mo"])


def occupation(duree):
    def lit():
        v = [int(x) for x in open("/proc/stat").readline().split()[1:]]
        return sum(v[:8]), v[3] + v[4]
    a, b = lit(); time.sleep(duree); c, d = lit()
    return round(100 * (1 - (d - b) / (c - a)), 2)


def bureau():
    """Le bureau ouvert, et une question a laquelle il repond lui-meme."""
    if sh("pgrep -x teraoctet-burea"):
        return "org.freedesktop.Notifications", "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "GetServerInformation", None
    return "org.gnome.Shell", "/org/gnome/Shell", "org.freedesktop.DBus.Properties", "Get", ("(ss)", ("org.gnome.Shell", "ShellVersion"))


def temoin(compte, fichier):
    """Un processus qui demande sans cesse quelque chose au bureau et note le temps de reponse, en millisecondes."""
    *question, plus = bureau()
    if pid := os.fork():
        return pid
    import ctypes
    import gi
    from gi.repository import Gio, GLib
    resource.setrlimit(resource.RLIMIT_MEMLOCK, (resource.RLIM_INFINITY,) * 2)
    os.setresuid(1000, 1000, 1000)
    bus = Gio.DBusConnection.new_for_address_sync("unix:path=/run/user/1000/bus", Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION, None, None)
    ctypes.CDLL(None).mlockall(3)
    with open(fichier, "w", buffering=1) as f:
        while True:
            t = time.monotonic()
            try:
                bus.call_sync(*question, plus and GLib.Variant(*plus), None, 0, 60000, None)
                ok = 1
            except GLib.Error:
                ok = 0
            f.write(f"{t:.2f} {(time.monotonic() - t) * 1000:.1f} {ok}\n")
            time.sleep(0.1)


def reponses(fichier, depuis=0):
    v = [[float(x) for x in l.split()] for l in open(fichier) if l.count(" ") == 2]
    en_cours = time.monotonic() - v[-1][0] - v[-1][1] / 1000 - 0.1 if v else 0  # une question restee sans reponse compte aussi
    v = [x[1] for x in v if x[0] + x[1] / 1000 >= depuis] + ([en_cours * 1000] if en_cours > 0.5 else []) or [0]
    return {"mediane_ms": round(statistics.median(v), 1), "pire_ms": round(max(v)), "mesures": len(v)}


def repos(dossier, compte):
    r = {"memoire": memoire(), "processeur_pct": occupation(20)}
    (dossier / "free.txt").write_text(sh("free -m; swapon --show; zramctl; sysctl vm.swappiness vm.page-cluster; grep . /sys/kernel/mm/lru_gen/*; oomctl"))
    p = processus()
    r["processus"], r["nombre_processus"], r["somme_processus"] = p[:20], len(p), round(sum(x["mo"] for x in p))
    (dossier / "processus.json").write_text(json.dumps(p, indent=1, ensure_ascii=False))
    u = utilisateur(compte)
    services = {}
    for qui, prefixe in (("systeme", "systemctl"), ("session", u + "systemctl --user")):
        noms = [l.split()[0] for l in sh(f"{prefixe} list-units --type=service --state=running --no-legend --plain --no-pager").splitlines()]
        services[qui] = {}
        for bloc in sh(f"{prefixe} show -p Id -p MemoryCurrent " + " ".join(noms)).split("\n\n") if noms else []:
            v = dict(l.split("=", 1) for l in bloc.strip().splitlines())
            services[qui][v["Id"]] = round(int(v["MemoryCurrent"]) / 1048576, 1) if v.get("MemoryCurrent", "").isdigit() else None
    r["services"] = services
    r["demarrage"] = sh("systemd-analyze time").strip()
    j = sh("journalctl -b --no-pager -o short-monotonic")
    ouverte = re.search(rf"\[\s*([\d.]+)\].*session opened for user {compte}\b", j)
    session = re.findall(r"\[\s*([\d.]+)\][^\n]*(?:GNOME Shell started at|Reached target teraoctet\.target)", j)
    if ouverte and session:
        r["ouverture_session_s"] = round(float(session[-1]) - float(ouverte[1]), 1)
    if logo := re.search(r"\[\s*([\d.]+)\].*Finished plymouth-quit-wait", j):
        r["fin_du_logo_s"] = round(float(logo[1]), 1)  # depuis le debut du noyau : l'ecran de connexion est la
    paquets = sh("dpkg-query -W -f '${db:Status-Abbrev}|${Package}|${Version}|${Installed-Size}\n'").splitlines()
    r["paquets"] = sum(l.startswith("ii") for l in paquets)
    r["paquets_mo"] = sum(int(l.split("|")[3] or 0) for l in paquets if l.startswith("ii")) // 1024
    r["disque_mo"] = int(sh("df -m --output=used /").split()[-1])
    (dossier / "paquets.txt").write_text("\n".join(paquets))
    (dossier / "journal.txt").write_text(j)
    for nom, cmd in {"blame": "systemd-analyze blame --no-pager", "chaine": "systemd-analyze critical-chain --no-pager", "minuteurs": "systemctl list-timers --all --no-pager",
                     "actives": "systemctl list-unit-files --state=enabled --no-pager", "unites": "systemctl list-units --all --no-pager", "modules": "lsmod", "pci": "lspci -nn",
                     "unites-session": u + "systemctl --user list-units --all --no-pager", "minuteurs-session": u + "systemctl --user list-timers --all --no-pager",
                     "autostart": "grep -H . /etc/xdg/autostart/*.desktop", "recommandes": "apt-get -s -o APT::AutoRemove::RecommendsImportant=false -o APT::AutoRemove::SuggestsImportant=false autoremove",
                     "dpkg-status": "cat /var/lib/dpkg/status", "apt-auto": "cat /var/lib/apt/extended_states"}.items():
        (dossier / f"{nom}.txt").write_text(sh(cmd))
    return r


def ouvrir(compte, cmd):
    subprocess.run(utilisateur(compte) + f"systemd-run --user -q {cmd}", shell=True, timeout=60)


def charge(dossier, compte):
    web = pathlib.Path("/run/web"); web.mkdir(exist_ok=True); (web / "index.html").write_text(PAGE)
    subprocess.Popen(["python3", "-m", "http.server", "8000", "--bind", "0.0.0.0", "-d", str(web)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    pid = temoin(compte, "/dev/shm/charge.txt")
    for a in APPLIS:
        ouvrir(compte, f"sh -c 'gio launch /usr/share/applications/{a}.desktop; sleep 3600'"); time.sleep(4)
    ouvrir(compte, "firefox-esr " + " ".join(f"http://127.0.0.{i}:8000/" for i in range(1, 9)))
    time.sleep(75)
    r = {"memoire": memoire(), "reponse": reponses("/dev/shm/charge.txt"), "processeur_pct": occupation(15)}
    os.kill(pid, 9)
    p = processus()
    (dossier / "processus-charge.json").write_text(json.dumps(p, indent=1, ensure_ascii=False))
    r["processus"] = p[:20]
    return r


def bloc(numero):
    """Une appli fictive de 300 Mo, un tiers de donnees au hasard. En arriere-plan elle ne touche presque que 30 Mo, comme une vraie.
    Au signal, l'utilisateur revient dessus : elle relit 120 Mo et note en combien de temps."""
    n = BLOC * 256
    b = bytearray((b"\0" * 1365 + b"teraoctet " * 273 + b"\0") * n)
    for i in range(n):
        b[i * 4096:i * 4096 + 1365] = os.urandom(1365)

    def retour(*_):
        t = time.monotonic()
        sum(b[0:n * 4096 * 2 // 5:4096])
        (RETOURS / f"{numero}.ms").write_text(str(round((time.monotonic() - t) * 1000)))
    signal.signal(signal.SIGUSR1, retour)
    (RETOURS / f"{numero}.pid").write_text(str(os.getpid()))
    while True:
        for _ in range(n // 100):
            b[random.randrange(n // 10) * 4096] = 1
        for _ in range(15):
            b[random.randrange(n) * 4096] = 1
        time.sleep(1)


def revenir(numero):
    """Millisecondes pour revenir sur une appli ; 15000 si elle n'a pas repondu en 15 s, None si elle n'est plus la."""
    f = RETOURS / f"{numero}.ms"
    f.unlink(missing_ok=True)
    try:
        os.kill(int((RETOURS / f"{numero}.pid").read_text()), signal.SIGUSR1)
    except (OSError, ValueError):
        return None
    t = time.monotonic()
    while time.monotonic() - t < 15:
        if f.exists() and (v := f.read_text()):
            return int(v)
        time.sleep(0.05)
    return 15000


def pression(dossier, compte):
    import ctypes
    ctypes.CDLL(None).mlockall(1)
    pid = temoin(compte, "/dev/shm/pression.txt")
    time.sleep(5)
    r = {"bloc_mo": BLOC, "pas": [], "fini": False}
    etat = pathlib.Path("/dev/shm/pression.json")

    RETOURS.mkdir(exist_ok=True); RETOURS.chmod(0o777)
    file = []

    def note(n, t, retour=None):
        vivants = int(sh("pgrep -c -f '^/?[a-z/]*python3 /run/sonde.py bloc'") or 0)
        m = memoire()
        r["pas"].append({"blocs": n, "vivants": vivants, "disponible": m["disponible"], "swap_utilise": m["swap_utilise"], **reponses("/dev/shm/pression.txt", t),
                         "retour_ms": retour, "duree_s": round(time.monotonic() - t, 1)})
        etat.with_suffix(".tmp").write_text(json.dumps(r)); etat.with_suffix(".tmp").rename(etat)
        return n - vivants

    debut = time.monotonic()
    for n in range(1, 57):
        t = time.monotonic()
        subprocess.Popen(utilisateur(compte) + f"systemd-run --user -q python3 /run/sonde.py bloc {n}", shell=True)
        time.sleep(3)
        retour = None
        while file and retour is None:  # la plus anciennement ouverte, si elle est encore la
            retour = revenir(file[0])
            file.append(file.pop(0)) if retour is not None else file.pop(0)
        file.append(n)
        perdus = note(n, t, retour)
        while reponses("/dev/shm/pression.txt", time.monotonic() - 1)["pire_ms"] > 1000 and time.monotonic() - t < 90:
            time.sleep(1)  # bureau bloque : personne n'ouvre une appli de plus avant qu'il reponde
        r["pas"][-1]["attente_s"] = round(time.monotonic() - t, 1)
        if perdus >= 4 or time.monotonic() - debut > 420:  # le systeme sait se defendre : inutile d'insister
            break
    v = [[float(y) for y in x.split()] for x in open("/dev/shm/pression.txt") if x.count(" ") == 2]
    v = [x[1] / 1000 for x in v] + [time.monotonic() - v[-1][0] - v[-1][1] / 1000]  # la derniere question, peut-etre encore sans reponse
    r["bloque_s"], r["pire_s"] = round(sum(x for x in v if x > 1)), round(max(v))
    r["applis_vivantes"] = {a: bool(sh(f"pgrep -u {compte} -f '{a}'")) for a in ("teraoctet-bureau", "gnome-shell", "firefox-esr", "nautilus", "boutique.py", "photos.py", "parametres.py", "gnome-text-editor", "gnome-control-center")}
    r["arretes"] = sh("journalctl -b --no-pager -o cat | grep -E 'Killed process|^Killed /|sending SIG(TERM|KILL) to|oomd killed' | cut -c1-200").splitlines()
    sh("pkill -f 'sonde.py bloc'"); os.kill(pid, 9)
    r["fini"] = True
    etat.write_text(json.dumps(r))
    (dossier / "pression.json").write_text(json.dumps(r, indent=1))
    (dossier / "reponses.txt").write_text(pathlib.Path("/dev/shm/pression.txt").read_text())
    (dossier / "journal-pression.txt").write_text(sh("journalctl -b --no-pager | tail -3000"))
    return r


if __name__ == "__main__":
    if sys.argv[1] == "bloc":
        bloc(sys.argv[2])
    d = pathlib.Path("/run/m") / sys.argv[2]
    d.mkdir(parents=True, exist_ok=True)
    print("RESULTAT", json.dumps(globals()[sys.argv[1]](d, sys.argv[3]), ensure_ascii=True), flush=True)
