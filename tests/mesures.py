#!/usr/bin/env python3
"""Mesure ce que Teraoctet consomme avec 8 Go de RAM : sur la cle USB, puis installe.

Installe, chaque chiffre est releve sur 3 demarrages, 2 minutes apres l'ouverture du bureau.
Puis beaucoup d'applis et la RAM pleine, avec un disque ralenti : petit stockage soude (eMMC), puis vieux disque dur.
Avec la variable AVANT : ces commandes passent d'abord dans le systeme installe, pour savoir ce qu'un changement rapporte.
Si elles commencent par "# pression", ce sont les essais de RAM pleine qui comptent : un seul demarrage au repos, puis eux.
Resume dans mesures.json, details dans un dossier par demarrage. Le travail dans la VM est fait par sonde.py.
"""
import json, os, pathlib, re, subprocess, sys, time

from vm import ISO, MONTE, SORTIE, VM

DISQUE = pathlib.Path("/tmp/disque.qcow2")
if not DISQUE.exists():  # une vraie installation, a la souris
    subprocess.run([sys.executable, "tests/installation.py", ISO, str(MONTE), str(SORTIE / "installation")], check=True)
AVANT = os.environ.get("AVANT", "")
PRESSION = AVANT.startswith("# pression")
pathlib.Path("/tmp/avant.sh").write_text(AVANT + "\n")
subprocess.run(["tar", "cf", "/tmp/sonde.tar", "--owner=0", "--group=0", "-C", "tests", "sonde.py", "-C", "/tmp", "avant.sh"], check=True)
resultats = {"iso_mo": os.path.getsize(ISO) // 1_000_000}


def machine(nom, **k):
    """Disques de la VM : vda le systeme installe, vdb la sonde, vdc ce qu'elle rapporte."""
    subprocess.run(["truncate", "-s", "96M", f"/tmp/{nom}.raw"], check=True)
    return VM(nom, disque=str(DISQUE), ram="8G", options=["-drive", "file=/tmp/sonde.tar,format=raw,if=virtio,readonly=on",
                                                          "-drive", f"file=/tmp/{nom}.raw,format=raw,if=virtio"], **k)


def sonder(vm, quoi, nom, delai=240):
    recu = vm.sh(f"test -e /run/sonde.py || tar xf /dev/vdb -C /run; python3 /run/sonde.py {quoi} {nom} {vm.compte}", delai)
    m = re.search(r"RESULTAT (\{.*\})", recu)
    if not m:
        sys.exit(f"{quoi} {nom} : pas de reponse\n{recu[-3000:]}")
    resultats.setdefault(nom, {})[quoi] = json.loads(m[1])
    (SORTIE / "mesures.json").write_text(json.dumps(resultats, indent=1, ensure_ascii=False))
    print(quoi, nom, json.dumps(json.loads(m[1]), ensure_ascii=False)[:1500], flush=True)


def ranger(vm, nom):
    vm.sh("tar cf /dev/vdc -C /run/m . ; sync", 60)
    vm.s.sendall(b"systemctl poweroff\n")  # un vrai arret : une coupure abime l'index de recherche et fausse la suite
    try:
        vm.p.wait(90)
    except subprocess.TimeoutExpired:
        print(nom, "ne s'eteint pas", flush=True); vm.fin()
    (SORTIE / nom).mkdir(exist_ok=True)
    subprocess.run(["tar", "xf", f"/tmp/{nom}.raw", "-C", str(SORTIE / nom)])


def attendre(vm, quoi):
    for _ in range(120):
        if "PRET" in vm.sh(f"pgrep {quoi} >/dev/null && echo PR''ET", 5):
            return
        time.sleep(1)
    vm.capture(f"{vm.nom}-echec"); sys.exit(f"{vm.nom} : le bureau ne s'ouvre pas")


# 1. Depuis la cle USB. On en profite pour ouvrir une console de mesure sur le disque installe.
vm = machine("cle", neuf=True)
attendre(vm, "-u user -x teraoctet-burea"); time.sleep(120); vm.capture("cle")
sonder(vm, "repos", "cle")
print(vm.sh("mkdir -p /m; mount /dev/vda1 /m && sed -i '/^\\s*linux/s/ quiet/ systemd.debug_shell=ttyS0 quiet/' /m/boot/grub/grub.cfg && grep -c debug_shell /m/boot/grub/grub.cfg; rm -rf /m/home/teo/.cache/tracker3; umount /m; sync"), flush=True)
if AVANT:
    print(vm.sh("mount /dev/vda1 /m; for d in dev proc sys; do mount --bind /$d /m/$d; done; cp /run/avant.sh /m/root/; "
                "DEBIAN_FRONTEND=noninteractive chroot /m sh /root/avant.sh > /run/m/avant.txt 2>&1; tail -15 /run/m/avant.txt; rm /m/root/avant.sh; umount -R /m; sync", 900), flush=True)
ranger(vm, "cle")
if not AVANT:  # la meme ISO avec GNOME, garde en secours : ce que rapporte notre bureau
    vm = machine("cle-gnome")
    attendre(vm, "-u user gnome-shell"); time.sleep(120); vm.capture("cle-gnome")
    sonder(vm, "repos", "cle-gnome"); ranger(vm, "cle-gnome")

# 2. Installe, trois demarrages, puis deux pour la RAM pleine.
STOCKAGE = {"emmc": (150_000_000, 4000), "disque-dur": (100_000_000, 120)}  # octets et acces par seconde
for nom in ("installe-1", *(() if PRESSION else ("installe-2", "installe-3")), *(STOCKAGE if PRESSION or not AVANT else ())):
    vm = machine(nom, installe=True, compte="teo")
    attendre(vm, "gnome-shell"); time.sleep(15)
    vm.touches("ret"); time.sleep(3)
    for c in "tresordunord":  # mot de passe de la VM d'essai (voir installation.py)
        vm.touches(c); time.sleep(0.15)
    vm.touches("ret")
    attendre(vm, "-u teo -x teraoctet-burea"); time.sleep(120); vm.capture(nom)
    if nom not in STOCKAGE:
        sonder(vm, "repos", nom)
        # Le trousseau parle-t-il la langue du systeme ? Sur la cle, il demarre avant elle.
        print("trousseau", vm.sh("for p in $(pgrep -u teo gnome-keyring-d); do tr '\\0' '\\n' < /proc/$p/environ | grep ^LANG; done"), flush=True)
        # Une panne du bureau ne doit pas rouvrir la session toute seule : la cle USB le fait, un PC installe jamais.
        if "SEUL" in vm.sh("grep -qi '^ *TimedLoginEnable *= *true' /etc/gdm3/daemon.conf && echo SEU''L"):
            sys.exit("RATE : le PC installe se reconnecte tout seul")
    else:
        sonder(vm, "charge", nom, 400); vm.capture(f"{nom}-charge")
        debit, acces = STOCKAGE[nom]
        vm.qmp("block_set_io_throttle", device="virtio0", bps=debit, bps_rd=0, bps_wr=0, iops=acces, iops_rd=0, iops_wr=0)
        vm.sh(f"systemd-run -q --unit=pression -p OOMScoreAdjust=-1000 python3 /run/sonde.py pression {nom} teo")
        p, debut, muet = {}, time.time(), 0
        while not p.get("fini") and time.time() - debut < 700:
            time.sleep(10); t = time.time()
            m = re.search(r"(\{.*\})", vm.sh("cat /dev/shm/pression.json", 90))
            muet = max(muet, round(time.time() - t))
            p = json.loads(m[1]) if m else p
        p["console_muette_s"] = muet
        vm.capture(f"{nom}-pression")
        vm.qmp("block_set_io_throttle", device="virtio0", bps=0, bps_rd=0, bps_wr=0, iops=0, iops_rd=0, iops_wr=0)
        resultats[nom]["pression"] = p
        (SORTIE / "mesures.json").write_text(json.dumps(resultats, indent=1, ensure_ascii=False))
        print("pression", json.dumps(p), flush=True)
    ranger(vm, nom)
