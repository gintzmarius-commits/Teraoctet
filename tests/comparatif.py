#!/usr/bin/env python3
"""Pour le plan de la 5.0 : la meme fenetre dans plusieurs technologies, et des bureaux Wayland legers a cote de GNOME.

Sans carte graphique, tout est dessine par le processeur : les chiffres se comparent entre eux, pas avec un vrai PC.
"""
import json, pathlib, re, subprocess, time

from vm import SORTIE, VM

B = pathlib.Path("/tmp/banc"); B.mkdir(exist_ok=True)
subprocess.run(["docker", "run", "--rm", "-v", f"{pathlib.Path('tests/comparatif').resolve()}:/src:ro", "-v", f"{B}:/sortie", "rust:1-trixie", "sh", "/src/construit.sh"], check=True)
subprocess.run(["cp", "tests/comparatif/sonde.py", str(B)], check=True)
subprocess.run(["tar", "cf", "/tmp/banc.tar", "-C", str(B), "."], check=True)
subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", "/tmp/c.qcow2", "10G"], check=True)
vm = VM("comparatif", disque="/tmp/c.qcow2", ram="8G", options=["-drive", "file=/tmp/banc.tar,format=raw,if=virtio,readonly=on"])
vm.pret(); time.sleep(60)
print(vm.sh("mkdir /run/banc; mount -o remount,exec /run; tar xf /dev/vdb -C /run/banc; chmod -R a+rX /run/banc; export DEBIAN_FRONTEND=noninteractive; apt-get update -qq; "
            "apt-get install -y -qq --no-install-recommends labwc gnome-clocks qt6-wayland qml6-module-qtquick-controls qml6-module-qtquick-layouts qml6-module-qtquick-window qml6-module-qtquick-templates qml6-module-qtqml-workerscript qml6-module-qtquick "
            "libseat1 libdisplay-info2 libinput10 2>&1 | tail -2; ls -l /run/banc", 600))
r = {}


def mesure(genre, nom, cmd):
    vm.sh(f"(python3 /run/banc/sonde.py {genre} '{nom}' -- {cmd} > /run/chiffre 2>&1 &) ")
    for k in range(80):
        time.sleep(4)
        if k == (1 if genre == "appli" else 8):
            vm.capture(re.sub(r"[^a-z0-9]+", "-", nom.lower()))
        t = vm.sh("cat /run/chiffre", 20)
        m = re.search(r"CHIFFRE (\{.*\})", t)
        if m or "Traceback" in t:
            break
    if m:
        r.update(json.loads(m[1]))
    else:
        r[nom] = {"rate": t[-600:]}
    print(nom, r[nom], flush=True)
    (SORTIE / "chiffres.json").write_text(json.dumps(r, indent=1, ensure_ascii=False))


print(vm.sh("for p in $(pgrep -x gnome-shell); do awk -v p=$p '/^Pss:/{print \"GNOME-SHELL\", p, $2/1024, \"Mo\"}' /proc/$p/smaps_rollup; done; free -m; grep -m1 'model name' /proc/cpuinfo"))
mesure("appli", "Horloges de GNOME", "gnome-clocks")
mesure("appli", "Horloges de GNOME, processeur", "env GSK_RENDERER=cairo gnome-clocks")
mesure("appli", "GTK 4 en Python", "python3 /run/banc/gtk.py")
mesure("appli", "GTK 4 en C", "/run/banc/gtk-c")
mesure("appli", "GTK 4 en C, processeur", "env GSK_RENDERER=cairo /run/banc/gtk-c")
mesure("appli", "Slint en Rust, processeur", "env SLINT_BACKEND=winit-software /run/banc/slint")
mesure("appli", "Slint en Rust, carte graphique", "env SLINT_BACKEND=winit-femtovg /run/banc/slint")
mesure("appli", "iced en Rust", "/run/banc/iced")
mesure("appli", "Qt Quick en C++", "/run/banc/qt")
mesure("bureau", "labwc (wlroots)", "labwc")
mesure("bureau", "smallvil (Smithay, exemple nu)", "/run/banc/smallvil")
mesure("bureau", "niri (Smithay)", "/run/banc/niri")
vm.fin()
for n, v in r.items():
    print(n, v)
