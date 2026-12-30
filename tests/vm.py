"""Pilote une machine virtuelle QEMU : clavier, souris, captures, console root."""
import json, pathlib, re, socket, subprocess, sys, time

ISO, MONTE, SORTIE = sys.argv[1], pathlib.Path(sys.argv[2]), pathlib.Path(sys.argv[3])
SORTIE.mkdir(parents=True, exist_ok=True)
L, H = 1920, 1080
# « neuf » : l'essai se fait sur le bureau de Teraoctet, celui par defaut. Sinon sur GNOME, garde en secours.
NEUF = "neuf" in sys.argv
BASE = "boot=live components quiet splash noeject hostname=teraoctet user-fullname=Teraoctet locales=fr_FR.UTF-8 keyboard-layouts=fr timezone=Europe/Paris systemd.debug_shell=ttyS0 usbcore.autosuspend=-1"
# usbcore.autosuspend : sans lui, la souris USB de QEMU s'endort, et parfois ne se reveille plus.


TACTILE = ["-device", "virtio-multitouch-pci"]


def greffe():
    """Un disque avec les fichiers du projet, a brancher sur une ISO deja construite."""
    subprocess.run(["tar", "cf", "/tmp/greffe.tar", "--owner=0", "--group=0", "-C", "config/includes.chroot", "."], check=True)
    return ["-drive", "file=/tmp/greffe.tar,format=raw,if=virtio,readonly=on"]


def charger(disque="vdb"):
    """La commande qui les pose dans la VM, puis relance le bureau."""
    paquets = " ".join(l for l in pathlib.Path("config/package-lists/teraoctet.list.chroot").read_text().split("\n") if l and l[0] != "#")
    return (f"rm -rf /usr/share/gnome-shell/extensions/teraoctet@teraoctet; tar xf /dev/{disque} -C / --no-same-permissions; export DEBIAN_FRONTEND=noninteractive; "
            f"apt-get update -qq; apt-get purge -y -qq gnome-software 2>&1 | tail -1; apt-get install -y -qq --no-install-recommends {paquets} 2>&1 | tail -3; "
            "sed -i s/@VERSION@/essai/ /etc/calamares/branding/teraoctet/branding.desc; sh /usr/share/teraoctet/preparer.sh > /tmp/p 2>&1 && echo PREPARE-OK; tail -12 /tmp/p; systemctl daemon-reload; systemctl enable --now teraoctet-fenetres.path; systemctl restart teraoctet-graphismes; "
            "cp -rT /etc/skel /home/user; chown -R user:user /home/user; systemctl restart gdm")


class VM:
    def __init__(self, nom, extra="", disque=None, installe=False, uefi=False, options=(), taille=(L, H), ecrans=1, ram="6G", compte="user", iso=None, cle=None, neuf=NEUF):
        self.nom, self.taille, self.compte, self.neuf = nom, taille, compte, neuf
        self.qmp_f, self.ser_f = f"/tmp/{nom}.qmp", f"/tmp/{nom}.ser"
        demarrage = [] if installe else [
            "-kernel", str(next(MONTE.glob("live/vmlinuz*"))), "-initrd", str(next(MONTE.glob("live/initrd*"))),
            "-append", f"{BASE} {'' if neuf else 'teraoctet.gnome'} {extra}", *(["-cdrom", iso or ISO] if not cle else [])]
        if cle:  # l'ISO branchee comme une cle USB : octets et acces par seconde
            demarrage += ["-device", "qemu-xhci", "-drive", f"if=none,id=cle,file={iso or ISO},format=raw,readonly=on,throttling.bps-read={cle[0]},throttling.iops-read={cle[1]}",
                          "-device", "usb-storage,drive=cle,removable=on"]
        if uefi:
            demarrage += ["-bios", "/usr/share/ovmf/OVMF.fd"]
        if installe and not disque:
            demarrage += ["-cdrom", ISO, "-boot", "d"]
        if disque:
            demarrage += ["-drive", f"file={disque},format=qcow2,if=virtio"]
        self.p = subprocess.Popen([
            "qemu-system-x86_64", "-enable-kvm", "-cpu", "host", "-smp", "4", "-m", ram, *demarrage,
            "-device", f"virtio-vga,id=carte,max_outputs={ecrans},xres={taille[0]},yres={taille[1]}", "-display", "none", "-usb", "-device", "usb-tablet",
            "-nic", "user,model=virtio-net-pci", *options,
            "-qmp", f"unix:{self.qmp_f},server,nowait", "-serial", f"unix:{self.ser_f},server,nowait"])
        time.sleep(1.5)
        self.q = socket.socket(socket.AF_UNIX); self.q.connect(self.qmp_f)
        self.qf = self.q.makefile("rw")
        self.qf.readline()
        self.qmp("qmp_capabilities")
        self.s = socket.socket(socket.AF_UNIX); self.s.connect(self.ser_f)

    def qmp(self, cmd, **args):
        self.qf.write(json.dumps({"execute": cmd, "arguments": args}) + "\n"); self.qf.flush()
        while True:
            r = json.loads(self.qf.readline())
            if "return" in r or "error" in r:
                if "error" in r:
                    print("QMP", cmd, r["error"], flush=True)
                return r

    def capture(self, nom, ecran=0):
        self.qmp("screendump", filename=str((SORTIE / f"{nom}.png").resolve()), format="png", **({"device": "carte", "head": ecran} if ecran else {}))
        print("capture", nom, flush=True)

    def souris(self, x, y):
        self.qmp("input-send-event", events=[
            {"type": "abs", "data": {"axis": "x", "value": int(x * 32767 / self.taille[0])}},
            {"type": "abs", "data": {"axis": "y", "value": int(y * 32767 / self.taille[1])}}])

    def clic(self, x, y, bouton="left"):
        self.souris(x, y); time.sleep(0.3)
        for bas in (True, False):
            self.qmp("input-send-event", events=[{"type": "btn", "data": {"down": bas, "button": bouton}}])
            time.sleep(0.06 if bas else 0.3)  # Partir trop vite relache le bouton a cote.

    def doigt(self, x, y, vers=None, tenu=.1):
        """Un doigt touche l'ecran, ou glisse jusqu'a « vers », apres « tenu » secondes. Demande un ecran tactile : options=TACTILE."""
        mt = lambda genre, axe, v, n=1: {"type": "mtt", "data": {"type": genre, "slot": 0, "tracking-id": n, "axis": axe, "value": int(v)}}
        ou = lambda x, y: [mt("data", "x", x * 32767 / self.taille[0]), mt("data", "y", y * 32767 / self.taille[1])]
        self.qmp("input-send-event", events=[mt("begin", "x", 0), *ou(x, y)]); time.sleep(tenu)
        for i in range(1, 25 if vers else 0):
            self.qmp("input-send-event", events=ou(x + (vers[0] - x) * i / 24, y + (vers[1] - y) * i / 24)); time.sleep(.016)
        self.qmp("input-send-event", events=[mt("end", "x", 0, -1)]); time.sleep(.3)

    def touches(self, *t):
        self.qmp("send-key", keys=[{"type": "qcode", "data": k} for k in t])

    def sh(self, cmd, delai=60):
        """Commande root par la console serie."""
        marque = f"FIN{time.monotonic_ns()}"
        self.s.sendall(f"{cmd}; echo {marque[:4]}''{marque[4:]}\n".encode())
        recu, fin = b"", time.time() + delai
        self.s.settimeout(2)
        while time.time() < fin:
            try:
                recu += self.s.recv(65536)
            except TimeoutError:
                continue
            if marque.encode() in recu:
                break
        return re.sub(r"\x1b\[[0-9;?]*[a-zA-Z]", "", recu.decode(errors="replace"))

    def user(self, cmd):
        """Commande dans la session graphique de l'utilisateur."""
        return self.sh(f"runuser -u {self.compte} -- env XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY={'wayland-1' if self.neuf else 'wayland-0'} "
                       f"DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus {cmd}")

    def lancer(self, app):
        self.user(f"systemd-run --user -q {app}")

    def ouvre_avec(self, cmd):
        """gio open et gtk-launch rendent la main tout de suite : sans KillMode, systemd fermerait l'appli avec eux."""
        self.lancer("-p KillMode=process " + cmd)

    def ecrit(self, mots):
        """Les touches portent leur nom anglais : sur le clavier francais, la touche « a » ecrit un q."""
        for c in mots:
            self.touches({"a": "q", "q": "a", "z": "w", "w": "z", "m": "semicolon"}.get(c, c)); time.sleep(.2)

    def clique(self, couleur, sinon=("tab", "ret"), attente=0, bouton="left"):
        """Clique le bouton de cette couleur, des qu'il apparait, ou passe par le clavier s'il n'y est pas."""
        from PIL import Image, ImageChops, ImageFilter
        self.souris(5, 500); fin = time.time() + attente
        while True:
            time.sleep(.5)
            self.qmp("screendump", filename="/tmp/clique.ppm")
            i = Image.open("/tmp/clique.ppm").convert("RGB")
            ecart = ImageChops.difference(i, Image.new("RGB", i.size, couleur)).convert("L").point(lambda v: 255 if v < 3 else 0)
            # Ni la barre du haut ni le dock. MinFilter : un vrai bouton est plein, l'ombre d'une icone n'a que quelques points de cette couleur.
            b = ecart.crop((0, 60, i.width, i.height - 110)).filter(ImageFilter.MinFilter(9)).getbbox()
            if b and 30 < b[2] - b[0] < 400 and 10 < b[3] - b[1] < 90:
                print("bouton", couleur, b, flush=True)
                self.clic((b[0] + b[2]) // 2, (b[1] + b[3]) // 2 + 60, bouton)
                return True
            if time.time() > fin:
                break
        print("bouton", couleur, "introuvable", b, flush=True)
        for t in sinon:
            self.touches(t); time.sleep(.3)
        return False

    def fin(self):
        self.p.kill(); self.p.wait()

    def pret(self):
        """Attend que le bureau tourne."""
        quoi = "-u user -x teraoctet-burea" if self.neuf else "gnome-shell"
        for _ in range(60):
            if "PRET" in self.sh(f"pgrep {quoi} >/dev/null && echo PR''ET", 5):
                return
            time.sleep(3)
        self.capture("echec"); sys.exit(f"le bureau n'a pas demarre : {quoi}")

    def rafale(self, n):
        """Images brutes rapprochees : [(instant, pixels)]."""
        t0, images = time.time(), []
        for i in range(n):
            f = f"/tmp/rafale-{i}.ppm"
            t = time.time() - t0
            self.qmp("screendump", filename=f)
            images.append((t, pathlib.Path(f).read_bytes()[-L * H * 3:]))
        return images

    def film(self, nom, n=16, delai=6, sombre=None):
        """Planche des images d'une animation, quatre par ligne. Les images identiques ne comptent pas.
        sombre=(x, y) : attend que ce point devienne sombre, et ne garde que les images autour de cet instant."""
        from PIL import Image, ImageDraw
        vues, avant, t0, bouge = [], None, time.time(), time.time()
        while (sombre or len(vues) < n) and time.time() - t0 < delai and (sombre or len(vues) < 3 or time.time() - bouge < 1.2):
            self.qmp("screendump", filename="/tmp/film.ppm")
            brut = pathlib.Path("/tmp/film.ppm").read_bytes()
            if brut == avant:
                continue
            avant, bouge = brut, time.time()
            i = Image.open("/tmp/film.ppm")
            vues.append((bouge - t0, i.resize((480, 270))))
            if sombre:
                vues = vues[-n:]
                if max(i.getpixel(sombre)) < 60:
                    sombre, n, vues = None, 12 + n // 2, vues[-12:]
        planche = Image.new("RGB", (4 * 480, -(-len(vues) // 4) * 270))
        for i, (t, v) in enumerate(vues):
            ImageDraw.Draw(v).text((8, 250), f"{t * 1000:.0f} ms", fill="white")
            planche.paste(v, (i % 4 * 480, i // 4 * 270))
        planche.save(SORTIE / f"{nom}.jpg", quality=90)
        print("film", nom, len(vues), "images", flush=True)
