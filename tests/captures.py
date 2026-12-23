#!/usr/bin/env python3
"""Demarre l'ISO dans QEMU, pilote la souris et le clavier, enregistre des captures.

Usage : captures.py ISO DOSSIER_ISO_MONTE DOSSIER_CAPTURES
Echoue si une extension GNOME est en erreur.
"""
import json, pathlib, re, socket, subprocess, sys, time

ISO, MONTE, SORTIE = sys.argv[1], pathlib.Path(sys.argv[2]), pathlib.Path(sys.argv[3])
SORTIE.mkdir(parents=True, exist_ok=True)
L, H = 1920, 1080
BASE = "boot=live components quiet splash hostname=teraoctet user-fullname=Teraoctet locales=fr_FR.UTF-8 keyboard-layouts=fr systemd.debug_shell=ttyS0"


class VM:
    def __init__(self, nom, extra=""):
        self.nom = nom
        self.qmp_f, self.ser_f = f"/tmp/{nom}.qmp", f"/tmp/{nom}.ser"
        self.p = subprocess.Popen([
            "qemu-system-x86_64", "-enable-kvm", "-cpu", "host", "-smp", "4", "-m", "6G",
            "-kernel", str(next(MONTE.glob("live/vmlinuz*"))), "-initrd", str(next(MONTE.glob("live/initrd*"))),
            "-append", f"{BASE} {extra}", "-cdrom", ISO,
            "-device", f"virtio-vga,xres={L},yres={H}", "-display", "none", "-usb", "-device", "usb-tablet",
            "-nic", "user,model=virtio-net-pci",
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

    def capture(self, nom):
        self.qmp("screendump", filename=str((SORTIE / f"{nom}.png").resolve()), format="png")
        print("capture", nom, flush=True)

    def souris(self, x, y):
        self.qmp("input-send-event", events=[
            {"type": "abs", "data": {"axis": "x", "value": int(x * 32767 / L)}},
            {"type": "abs", "data": {"axis": "y", "value": int(y * 32767 / H)}}])

    def clic(self, x, y, bouton="left"):
        self.souris(x, y); time.sleep(0.3)
        for bas in (True, False):
            self.qmp("input-send-event", events=[{"type": "btn", "data": {"down": bas, "button": bouton}}])
            time.sleep(0.06)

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
        return self.sh("runuser -u user -- env XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-0 "
                       f"DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus {cmd}")

    def lancer(self, app):
        self.user(f"systemd-run --user -q {app}")

    def fin(self):
        self.p.kill(); self.p.wait()


vm = VM("bureau")
for i in range(12):  # animation de demarrage
    time.sleep(1.5); vm.capture(f"00-demarrage-{i:02d}")
for _ in range(60):
    if "PRET" in vm.sh("pgrep -u user gnome-shell >/dev/null && echo PR''ET", 5):
        break
    time.sleep(3)
time.sleep(25)
vm.capture("01-premier-ecran")
vm.touches("esc"); time.sleep(2); vm.touches("esc"); time.sleep(3)
vm.souris(1500, 500)
vm.capture("02-bureau")

vm.clic(L - 60, 14); time.sleep(3); vm.capture("03-reglages-rapides"); vm.touches("esc"); time.sleep(1)
vm.clic(L // 2, 14); time.sleep(3); vm.capture("04-calendrier"); vm.touches("esc"); time.sleep(1)
vm.clic(1500, 500, "right"); time.sleep(2); vm.capture("05-menu-bureau"); vm.touches("esc"); time.sleep(1)

vm.lancer("nautilus")
for i in range(8):
    time.sleep(0.12); vm.capture(f"06-ouverture-{i}")
time.sleep(8); vm.capture("07-fichiers")
vm.lancer("gnome-text-editor"); time.sleep(8); vm.capture("08-deux-applis")
vm.touches("meta_l", "h")
for i in range(8):
    time.sleep(0.04); vm.capture(f"09-reduire-{i}")
time.sleep(2)
vm.lancer("gnome-control-center"); time.sleep(8); vm.capture("10-parametres")
vm.user("notify-send -u critical 'Teraoctet' 'Une notification en verre liquide'"); time.sleep(2); vm.capture("11-notification")
vm.touches("meta_l"); time.sleep(4); vm.capture("12-vue-ensemble"); vm.touches("esc"); time.sleep(2); vm.touches("esc"); time.sleep(2)
vm.lancer("gnome-software"); time.sleep(45); vm.capture("13-logiciels")
vm.lancer("kgx"); time.sleep(8); vm.capture("14-console")
vm.user("gsettings set org.gnome.desktop.interface color-scheme prefer-dark"); time.sleep(3)
vm.clic(L - 60, 14); time.sleep(3); vm.capture("15-sombre"); vm.touches("esc")
vm.user("gsettings reset org.gnome.desktop.interface color-scheme"); time.sleep(2)
vm.clic(1079, 1044)
for i in range(6):  # rebond de l'icone
    time.sleep(0.05); vm.capture(f"16-rebond-{i}")
time.sleep(20); vm.capture("16-installeur")

journal = [
    vm.sh("cat /etc/os-release; flatpak remotes --system; free -m; lsinitramfs /boot/initrd.img-* | grep -c themes/teraoctet; plymouth-set-default-theme"),
    vm.user("bash -c 'for e in $(gnome-extensions list --enabled); do gnome-extensions info $e | grep -E \"^ |@\"; done'"),
    vm.sh("flatpak search --system org.videolan.VLC | head -3", 120),
    vm.sh("journalctl -b --no-pager | grep -iE 'JS ERROR|Extension .*(Error|undefined)|Blur my Shell|gtk.css|Theme pars|segfault|coredump' -A6 | tail -150"),
    vm.sh("systemctl --failed --no-pager")]
vm.sh("loginctl lock-sessions"); time.sleep(5); vm.capture("17-verrouillage"); vm.touches("spc"); time.sleep(3); vm.capture("18-mot-de-passe")
vm.fin()

vm = VM("connexion", "noautologin")
for _ in range(60):
    if "PRET" in vm.sh("pgrep -x gnome-shell >/dev/null && echo PR''ET", 5):
        break
    time.sleep(3)
time.sleep(20); vm.capture("19-connexion")
journal.append(vm.sh("journalctl -b --no-pager | grep -E 'JS ERROR|Extension' -A6 | tail -60"))
vm.fin()

texte = "\n=====\n".join(journal).replace("\r", "")
(SORTIE / "journal.txt").write_text(texte)
print(texte)
etats = re.findall(r"State: (\w+)", texte) + re.findall(r"(?:État|Etat)\s*: (\w+)", texte)
if len(etats) != 6 or any(e not in ("ACTIVE", "ENABLED") for e in etats):
    sys.exit(f"Extensions pas toutes actives : {etats}")
