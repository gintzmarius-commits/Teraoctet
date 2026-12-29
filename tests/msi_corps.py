"""Provisoire : ouvre des installeurs plusieurs fois et regarde ou se perd la fenetre quand elle ne s'affiche pas."""
import base64, time
from PIL import Image, ImageChops

CODE = r'''
import sys, os, subprocess
sys.path.insert(0, "/usr/share/teraoctet/applis")
import windows
i, trace, chemin = sys.argv[1:4]
os.makedirs(windows.disque(i), exist_ok=True)
k = dict(stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
subprocess.run(windows.commande(i, "wineboot", "-u"), **k)
args = windows._msi(i, chemin)
d = "WINEDEBUG=+x11drv,+timestamp" if trace == "oui" else "WINEDEBUG=fixme-all"
subprocess.run(windows.commande(i, *args, fichiers=[chemin], sh=d + ' wine "$@" >/var/data/trace 2>&1; echo; exec wineserver -w'), **k)
'''
X = "XAUTHORITY=$(ls /run/user/1000/.mutter-Xwaylandauth.* | head -1) DISPLAY=:0"
VOIR = r'''
sh -c 'echo ---- arbre; timeout 10 xwininfo -root -tree | cut -c1-150 | head -60; for w in $(timeout 10 xwininfo -root -tree | grep -iE "putty|7-zip|installer|msi" | grep -oE "^ *0x[0-9a-f]+"); do echo "---- $w"; timeout 5 xwininfo -id $w | grep -E "Map State|Width|Height|Absolute|Override"; timeout 5 xprop -id $w | grep -vE "_NET_WM_ICON|^\s*$" | cut -c1-160 | head -40; done' </dev/null 2>&1
'''.strip()


def image(vm):
    vm.qmp("screendump", filename="/tmp/msi.ppm"); return Image.open("/tmp/msi.ppm").convert("L").crop((0, 60, 1920, 960))


def va(vm, note, T):
    note("wine", vm.sh("python3 -c \"import sys;sys.path.insert(0,'/usr/share/teraoctet/applis');import windows;print(windows.REF)\" > /tmp/ref; flatpak install --system -y --noninteractive flathub $(cat /tmp/ref) 2>&1 </dev/null | tail -3; DEBIAN_FRONTEND=noninteractive apt-get install -y -qq x11-utils </dev/null 2>&1 | tail -1; flatpak info org.winehq.Wine </dev/null | grep -i version", 900))
    vm.sh(f"echo {base64.b64encode(CODE.encode()).decode()} | base64 -d > /tmp/essai.py")
    D, bilan = "/home/user/.var/app/org.winehq.Wine/data", []

    def tour(n, f, trace, titre):
        vide, t0, vu = image(vm), time.time(), None
        vm.lancer(f"python3 /tmp/essai.py essai{n} {trace} {T}/{f}")
        while time.time() - t0 < 50 and not vu:
            time.sleep(2); d = ImageChops.difference(vide, image(vm)).point(lambda v: 255 if v > 25 else 0).histogram()[255]
            vu = d > 60000 and round(time.time() - t0)
        bilan.append((titre, f[-3:], trace, vu or "CACHEE")); print(bilan[-1], flush=True)
        if not vu:
            vm.capture(f"cachee-{n}")
        time.sleep(3)
        if n < 2:
            vm.capture(f"vue-{n}")
        if not vu or trace == "oui":
            note(f"{n} {bilan[-1]}", vm.sh(f"runuser -u user -- env {X} {VOIR}", 90))
        if trace == "oui":
            note(f"trace {n}", vm.sh(f"grep -aE 'wm_state|WM_STATE|MapWindow|map_window|unmap|make_owner|create_whole|destroy_whole|sync_window|net_active|mwm|withdraw|serial' {D}/trace | grep -av keyboard | cut -c1-190 | tail -170", 60))
        vm.sh("runuser -u user -- env XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus timeout 20 flatpak kill org.winehq.Wine </dev/null", 40); time.sleep(3)
        vm.sh(f"rm -rf {D}/applis/essai{n}"); time.sleep(2)
    for n in range(20):
        tour(n, "putty.msi" if n % 4 else "7zip-x64.msi", "oui" if n in (1, 4) else "non", "premiere page cachee")
        if n < 2:
            note(f"messages {n}", vm.sh(f"grep -aiE 'jscript|wscript|wshom|msi|err:' {D}/trace | grep -av x11drv | head -30"))
    note("BILAN", "\n".join(map(str, bilan)))
