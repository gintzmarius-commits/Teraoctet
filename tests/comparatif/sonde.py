"""Dans la machine virtuelle, en root. Temps jusqu'a la premiere image, puis RAM : python3 sonde.py appli|bureau NOM -- commande"""
import glob, json, os, re, statistics, subprocess, sys, time

ENV = ["runuser", "-u", "user", "--", "env", "XDG_RUNTIME_DIR=/run/user/1000", "DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus", "LANG=fr_FR.UTF-8"]
CHAMPS = ("Pss", "Private_Clean", "Private_Dirty")


def famille(pid):
    r = [pid]
    for f in glob.glob(f"/proc/{pid}/task/*/children"):
        for p in open(f).read().split():
            r += famille(int(p))
    return r


def ram(pid):
    """Mo : (part juste de la RAM partagee, RAM a lui seul)."""
    t = dict.fromkeys(CHAMPS, 0)
    for p in famille(pid):
        try:
            for l in open(f"/proc/{p}/smaps_rollup"):
                c = l.split(":")[0]
                if c in t:
                    t[c] += int(l.split()[1])
        except OSError:
            pass
    return round(t["Pss"] / 1024, 1), round((t["Private_Clean"] + t["Private_Dirty"]) / 1024, 1)


def lance(cmd, ecran="wayland-0", froid=False, attente=8):
    if froid:
        subprocess.run("sync; echo 3 > /proc/sys/vm/drop_caches", shell=True)
    t0 = time.monotonic()
    p = subprocess.Popen([*ENV, f"WAYLAND_DISPLAY={ecran}", "WAYLAND_DEBUG=1", *cmd], stderr=subprocess.PIPE, stdout=subprocess.DEVNULL)
    pose, t = False, None
    while time.monotonic() - t0 < 60:
        l = p.stderr.readline()
        if not l:
            break
        if re.search(rb"-> wl_surface[@#]\d+\.attach\((?!nil)", l):
            pose = True
        elif pose and re.search(rb"-> wl_surface[@#]\d+\.commit\(", l):
            t = round((time.monotonic() - t0) * 1000)
            break
    os.set_blocking(p.stderr.fileno(), False)
    fin = time.monotonic() + attente
    while time.monotonic() < fin:  # vider le tuyau, sinon l'appli se bloque
        p.stderr.read()
        time.sleep(.1)
    return p, t


def arrete(p):
    for x in reversed(famille(p.pid)):
        try:
            os.kill(x, 9)
        except OSError:
            pass
    p.wait()


genre, nom, _, *cmd = sys.argv[1:]
if genre == "appli":
    froids, chauds, rams = [], [], []
    for k in range(6):
        p, t = lance(cmd, froid=k < 3)
        (froids if k < 3 else chauds).append(t or 99999)
        rams.append(ram(p.pid)); arrete(p); time.sleep(1)
    r = {"froid": statistics.median(froids), "chaud": statistics.median(chauds), "ram": statistics.median(x[0] for x in rams), "seul": statistics.median(x[1] for x in rams)}
else:
    avant = set(glob.glob("/run/user/1000/wayland-*"))
    p, t = lance(cmd, attente=10)
    neufs = [x for x in set(glob.glob("/run/user/1000/wayland-*")) - avant if not x.endswith(".lock")]
    r = {"vide": ram(p.pid)[0]}
    if neufs:
        dedans = [lance(["/run/banc/gtk-c"], ecran=os.path.basename(neufs[0]), attente=2)[0] for _ in range(5)]
        r["cinq fenetres"] = ram(p.pid)[0]
        time.sleep(8)  # le temps d'une photo
        [arrete(x) for x in dedans]
    arrete(p)
print("CHIFFRE", json.dumps({nom: r}), flush=True)
