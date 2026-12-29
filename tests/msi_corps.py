"""Provisoire : ouvre le meme installeur .msi plusieurs fois, de deux facons, pour savoir laquelle se bloque."""
import base64, time
from PIL import Image, ImageChops

CODE = r'''
import sys, os, subprocess
sys.path.insert(0, "/usr/share/teraoctet/applis")
import windows
i, mode, chemin = sys.argv[1:4]
os.makedirs(windows.disque(i), exist_ok=True)
args = ["msiexec", "/i", "Z:" + chemin.replace("/", "\\")]
k = dict(stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
if mode == "A":
    subprocess.run(windows.commande(i, "wineboot", "-u"), **k)
    subprocess.run(windows.commande(i, *args, fichiers=[chemin], sh='wine "$@" >/dev/null 2>&1; echo; exec wineserver -w'), **k)
else:
    subprocess.run(windows.commande(i, *args, fichiers=[chemin], sh='wine wineboot -u >/dev/null 2>&1; wineserver -w; wine "$@" >/dev/null 2>&1; echo; exec wineserver -w'), **k)
'''


def image(vm):
    vm.qmp("screendump", filename="/tmp/msi.ppm"); return Image.open("/tmp/msi.ppm").convert("L").crop((0, 60, 1920, 960))


def va(vm, note, T):
    note("wine", vm.sh("python3 -c \"import sys;sys.path.insert(0,'/usr/share/teraoctet/applis');import windows;print(windows.REF)\" > /tmp/ref; flatpak install --system -y --noninteractive flathub $(cat /tmp/ref) 2>&1 | tail -3", 900))
    vm.sh(f"echo {base64.b64encode(CODE.encode()).decode()} | base64 -d > /tmp/essai.py")
    bilan = {"A": [], "B": []}
    for tour in range(8):
        for mode in "AB":
            vide, t0, vu = image(vm), time.time(), None
            vm.lancer(f"python3 /tmp/essai.py essai{mode}{tour} {mode} {T}/putty.msi")
            while time.time() - t0 < 90 and not vu:
                time.sleep(3); d = ImageChops.difference(vide, image(vm)).point(lambda v: 255 if v > 25 else 0).histogram()[255]
                vu = d > 60000 and round(time.time() - t0)
            bilan[mode].append(vu or "BLOQUE"); print(tour, mode, vu, flush=True)
            if not vu:
                vm.capture(f"bloque-{tour}{mode}")
                note(f"bloque {tour} {mode}", vm.sh("ps -u user -o pid,ppid,etimes,stat,wchan:22,args | grep -iE 'wine|exe|bwrap|Xwayland|msi' | grep -v grep | cut -c1-200; journalctl -b --no-pager -o short | tail -15", 60))
                note(f"piles {tour} {mode}", vm.sh(f"runuser -u user -- env XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus sh -c 'timeout 60 flatpak run --env=WINEPREFIX=/var/data/applis/essai{mode}{tour} --env=WINEDEBUG=-all --command=wine org.winehq.Wine winedbg --command \"info wnd\" 2>&1 | head -40; timeout 60 flatpak run --env=WINEPREFIX=/var/data/applis/essai{mode}{tour} --env=WINEDEBUG=-all --command=wine org.winehq.Wine winedbg --command \"bt all\" 2>&1 | grep -v \"^$\" | cut -c1-150 | head -150'", 150))
            vm.user("flatpak kill org.winehq.Wine"); time.sleep(3)
            vm.sh(f"rm -rf /home/user/.var/app/org.winehq.Wine/data/applis/essai{mode}{tour}"); time.sleep(2)
    note("BILAN", str(bilan))
