#!/usr/bin/env python3
"""Les applis Windows (.exe, .msi) et Android (.apk) : installees a la souris, ouvertes, fermees, desinstallees.

Verifie aussi ce qui ne peut pas marcher (pilote, vieux programme, autre processeur, anti-triche) et qu'Android s'eteint tout seul.
"""
import json, os, pathlib, re, shutil, struct, subprocess, sys, time, urllib.request, zipfile

from vm import SORTIE, VM, charger, greffe

CHOIX, BLEU, ROUGE = (230, 238, 254), (27, 102, 245), (246, 217, 217)
T, NOTES, DISQUES = "/home/user/Téléchargements", "/home/user/.local/share/teraoctet/externe/applis", "/home/user/.var/app/org.winehq.Wine/data/applis"
# Les fichiers : de vraies applis, et de faux cas faits a partir d'elles.
P = pathlib.Path("/tmp/fichiers"); P.mkdir(exist_ok=True); ici = os.getcwd(); os.chdir(P)
lit = lambda u: urllib.request.urlopen(urllib.request.Request(u, headers={"User-Agent": "essai"}), timeout=120)
der = lambda d: lit(f"https://github.com/{d}/releases/latest").url.split("/tag/")[1]
def prend(u, f):
    with lit(u) as r, open(f, "wb") as o: shutil.copyfileobj(r, o)
v = der("ip7z/7zip"); n = v.replace(".", "")
for x in ("exe", "msi"): prend(f"https://github.com/ip7z/7zip/releases/download/{v}/7z{n}-x64.{x}", f"7zip-x64.{x}")
v = der("notepad-plus-plus/notepad-plus-plus"); prend(f"https://github.com/notepad-plus-plus/notepad-plus-plus/releases/download/{v}/npp.{v[1:]}.Installer.x64.exe", "npp-installer.exe")
prend("https://the.earth.li/~sgtatham/putty/latest/w64/putty.exe", "putty.exe"); v = lit("https://the.earth.li/~sgtatham/putty/latest/w64/putty.exe").url.split("/putty/")[1].split("/")[0]
prend(f"https://the.earth.li/~sgtatham/putty/{v}/w64/putty-64bit-{v}-installer.msi", "putty.msi"); prend("https://the.earth.li/~sgtatham/putty/latest/wa64/putty.exe", "putty-arm.exe")
prend("https://f-droid.org/F-Droid.apk", "F-Droid.apk")
p = "org.fossify.math"; c = json.load(lit("https://f-droid.org/api/v1/packages/" + p))["suggestedVersionCode"]; prend(f"https://f-droid.org/repo/{p}_{c}.apk", "calculatrice.apk")
t = bytearray(open("putty.exe", "rb").read()); e = struct.unpack_from("<I", t, 60)[0]
open("jeu.exe", "wb").write(bytes(t) + b"EasyAntiCheat"); struct.pack_into("<H", t, e + 24 + 68, 1); open("pilote.exe", "wb").write(t)
open("vieux.exe", "wb").write(b"MZ" + b"\0" * 400); open("abime.exe", "wb").write(b"rien" * 99); open("abime.apk", "wb").write(b"rien" * 99)
z = zipfile.ZipFile("calculatrice.apk"); s = zipfile.ZipFile("telephone.apk", "w")
for i in z.infolist():
    if not i.filename.startswith("lib/"): s.writestr(i, z.read(i))
s.writestr("lib/arm64-v8a/libx.so", b"x"); s.close()
os.chdir(ici)
subprocess.run(["tar", "cf", "/tmp/fichiers.tar", "--owner=0", "--group=0", "-C", str(P), "."], check=True)

subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", "/tmp/a.qcow2", "40G"], check=True)
vm = VM("autres", disque="/tmp/a.qcow2", ram="8G", options=[*greffe(), "-drive", "file=/tmp/fichiers.tar,format=raw,if=virtio,readonly=on", "-audiodev", "none,id=son", "-device", "intel-hda", "-device", "hda-duplex,audiodev=son"])
vm.pret(); time.sleep(15)
journal, rate = [], []


def note(titre, texte):
    journal.append(f"===== {titre}\n{texte}"); print(journal[-1], flush=True)
    (SORTIE / "journal.txt").write_text("\n".join(journal).replace("\r", ""))


def exige(titre, texte, *mots, sans=()):
    note(titre, texte)
    if any(m not in texte for m in mots) or any(m in texte for m in sans):
        rate.append(titre); print("RATE", titre, flush=True)
    return titre not in rate


def libre():
    return int(re.search(r"MemAvailable: +(\d+)", vm.sh("sh -c 'grep MemAvailable /proc/meminfo'"))[1]) // 1024


# Tout ce qui pese va sur un vrai disque : en mode essai, le systeme ecrit dans la RAM.
note("disque", vm.sh("systemctl stop gdm; loginctl terminate-user user; sleep 3; mkfs.ext4 -q /dev/vda; mkdir -p /mnt/d; mount /dev/vda /mnt/d; mkdir -p /var/lib/waydroid /mnt/d/waydroid; "
                     "cp -a /var/lib/flatpak /home/user /mnt/d/; mount --bind /mnt/d/flatpak /var/lib/flatpak; mount --bind /mnt/d/user /home/user; mount --bind /mnt/d/waydroid /var/lib/waydroid; df -h /home/user /var/lib/waydroid", 120))
if "ABSENTE" in vm.sh("test -f /usr/share/teraoctet/applis/android.py || echo ABS''ENTE"):
    note("greffe", vm.sh(charger(), 600))
else:
    vm.sh("systemctl start gdm")
time.sleep(12); vm.pret(); time.sleep(25)

note("fichiers", vm.sh(f"mkdir -p {T}; tar xf /dev/vdc -C {T}; chown -R user:user {T}; ls -la {T}", 120))

if "MSI" in os.environ:
    import msi_corps; msi_corps.va(vm, note, T); vm.fin(); sys.exit()

# 1. Reconnaitre, avant d'installer quoi que ce soit.
CODE = "import sys,glob;sys.path.insert(0,'/usr/share/teraoctet/applis');import externe\nfor f in sorted(glob.glob(sys.argv[1]+'/*')):\n  try: r=externe.examine(f);print(f.split('/')[-1],r['refus'] or 'bon',r['avis'] or 'sans-avis',r['id'],r['version'],len(r['image']))\n  except externe.Souci as e:print(f.split('/')[-1],'SOUCI',e.args[0])"
exige("examen", vm.user(f"python3 -c \"{CODE}\" {T}"), "7zip-x64.exe bon sans-avis 7-zip", "npp-installer.exe bon sans-avis notepad", "putty.exe bon sans-avis putty", "putty-arm.exe SOUCI processeur", "jeu.exe bon Easy Anti-Cheat", "pilote.exe pilote-windows", "vieux.exe SOUCI ancien",
      "abime.exe SOUCI format", "abime.apk SOUCI format", "F-Droid.apk bon", "calculatrice.apk bon", "telephone.apk puce-telephone")
exige("types", vm.user(f"sh -c 'for f in putty.exe 7zip-x64.msi F-Droid.apk; do gio info -a standard::content-type {T}/$f; done; for m in x-teraoctet-windows x-msi vnd.android.package-archive; do echo BOUTIQUE $(gio mime application/$m | grep -c Boutique); done'"), "content-type: application/x-teraoctet-windows", "content-type: application/x-msi", "content-type: application/vnd.android.package-archive", sans=("BOUTIQUE 0", "portable-executable"))
for f in ("pilote.exe", "jeu.exe", "telephone.apk", "vieux.exe"):
    vm.ouvre_avec(f"gio open {T}/{f}"); time.sleep(8); vm.capture("a-" + f.split(".")[0])


def confie(fichier, nom):
    """Double-clic, « Installer », puis la question de confiance."""
    vm.touches("esc"); time.sleep(1)  # une question restee ouverte apres un essai rate
    vm.ouvre_avec(f"gio open {T}/{fichier}"); time.sleep(8); vm.capture(f"{nom}-1-fenetre")
    vm.clique(CHOIX, (), 90); time.sleep(2); vm.capture(f"{nom}-2-confiance"); vm.clique(BLEU)
    return time.time()


def attend(titre, cmd, minutes, tique=None):
    t0 = time.time()
    while time.time() - t0 < minutes * 60:
        if "EST-FAIT" in vm.sh(f"{{ {cmd}; }} >/dev/null 2>&1 && echo EST''-FAIT", 30):
            return True
        tique and tique(round(time.time() - t0)); time.sleep(5)
    rate.append(titre); note("RATE " + titre, vm.sh("journalctl -b --no-pager -o cat | tail -50")); return False


def retire(cle, nom):
    vm.lancer(f"teraoctet-boutique enleve:{cle}"); time.sleep(6); vm.capture(f"{nom}-8-desinstaller"); vm.clique(ROUGE); time.sleep(3)
    attend(f"{nom} desinstallee", f"! test -e {NOTES}/{cle.split(':')[1]}.json", 4); time.sleep(5)
    if "DEMANDE" in vm.sh("pgrep -f polkit-agent-helper >/dev/null && echo DEM''ANDE"):
        vm.capture(f"{nom}-8-mot-de-passe"); vm.ecrit("live"); vm.touches("ret"); time.sleep(40)
    vm.capture(f"{nom}-9-partie")


# 2. Windows : 7-Zip (.exe), Notepad++ (.exe), 7-Zip (.msi), puis PuTTY, un programme sans installeur.
def windows(fichier, ident, nom, touches, minutes=6):
    t0 = confie(fichier, nom)
    if not attend(f"{nom} : installeur ouvert", f"pgrep -f 'Z:|{fichier}|msiexec' | grep -q . && pgrep -x wineserver", minutes):
        return False
    t = round(time.time() - t0); time.sleep(25); vm.capture(f"{nom}-3-installeur")
    for k, x in enumerate(touches):
        time.sleep(25) if x == "attends" else vm.touches(*x.split("+")); time.sleep(6)
        if k in (0, 2, 5):
            vm.capture(f"{nom}-3-installeur-{k}")
    la = attend(f"{nom} installee", f"test -s {NOTES}/{ident}.json", 4); time.sleep(4); vm.capture(f"{nom}-4-installee")
    note(f"{nom}, installeur ouvert apres {t} s", vm.sh(f"cat {NOTES}/{ident}.json /home/user/.local/share/applications/org.winehq.Wine.{ident}*.desktop; du -sm {DISQUES}/* /var/lib/flatpak; journalctl -b --no-pager -o cat | grep -A9 -E '^boutique|^SOUCI|Traceback' | tail -20"))
    return la


def ouvre(nom, lanceur, attente, signe):
    m = libre(); vm.ouvre_avec(f"gtk-launch {lanceur}"); time.sleep(attente); vm.capture(f"{nom}-5-ouverte"); m -= libre()
    return exige(f"{nom} ouverte, {m} Mo", vm.sh(f"pgrep -af '{signe}' | cut -c1-150 | head -5; ls /run/user/1000/teraoctet-externe"), signe)


sept = windows("7zip-x64.exe", "7-zip", "b-7zip", ["ret", "ret"], 15)
if sept:
    ouvre("b-7zip", "org.winehq.Wine.7-zip", 20, "7zFM"); vm.touches("alt", "f4"); time.sleep(10)
    exige("Windows ferme : rien ne tourne", vm.sh("pgrep -af 'wineserver|bwrap|7zFM' || echo RI''EN"), "RIEN")
    if windows("npp-installer.exe", "notepad", "c-npp", ["ret"] * 7):  # la derniere page ouvre Notepad++ : l'installation se termine quand meme
        ouvre("c-npp", "org.winehq.Wine.notepad", 20, "notepad"); vm.touches("alt", "f4"); time.sleep(10)
        exige("Notepad++ ferme : rien ne tourne", vm.sh("pgrep -af 'wineserver|bwrap|notepad' || echo RI''EN"), "RIEN")
    if windows("putty.msi", "putty", "d-msi", ["ret", "ret", "alt+i", "attends", "ret"]):  # son installeur ne fait accepter aucune licence
        ouvre("d-msi", "org.winehq.Wine.putty-putty", 20, "putty.exe"); vm.touches("alt", "f4"); time.sleep(8)
        note("ce qui reste ouvert", vm.sh("pgrep -af 'wineserver|bwrap|notepad' | cut -c1-120; ls /run/user/1000/teraoctet-externe")); vm.touches("alt", "f4"); time.sleep(8); retire("exe:putty", "d-msi")
    # Un installeur fige : « Arreter » le ferme, avec tout ce qu'il a ouvert, et la Boutique continue.
    confie("putty.msi", "d-arret"); time.sleep(40); vm.capture("d-arret-3-installeur")
    vm.clic(1300, 850); time.sleep(2); vm.clique((174, 201, 252)); time.sleep(2); vm.capture("d-arret-4-question"); vm.clique(ROUGE); time.sleep(15); vm.capture("d-arret-5-arrete")
    exige("installeur arrete", vm.sh(f"pgrep -af 'wineserver|bwrap|msiexec' || echo RI''EN; ls {DISQUES}"), "RIEN", sans=("putty",))
    confie("putty.exe", "d-putty"); time.sleep(35); vm.capture("d-putty-3-ouvert-directement"); vm.touches("alt", "f4"); time.sleep(12); vm.capture("d-putty-4-rien-ajoute")
    vm.clique(BLEU); attend("d-putty gardee", f"test -s {NOTES}/putty*.json", 2); time.sleep(3); vm.capture("d-putty-5-gardee")
    note("fiches", vm.sh(f"ls {NOTES} /home/user/.local/share/applications /home/user/Bureau; cat {NOTES}/putty*.json"))

# 3. Android.
base = libre(); t0 = confie("calculatrice.apk", "e-calc"); time.sleep(4)
if "DEMANDE" in vm.sh("pgrep -f polkit-agent-helper >/dev/null && echo DEM''ANDE"):  # le compte d'essai d'une cle USB n'en demande pas
    vm.capture("e-calc-3-mot-de-passe"); vm.ecrit("live"); vm.touches("ret")
vus = set()
la = attend("e-calc installee", f"test -s {NOTES}/org.fossify.math.json || journalctl -b --no-pager -o cat | grep -q '^boutique : zone externe : android'", 25, lambda t: t // 120 in vus or (vus.add(t // 120), vm.capture(f"e-calc-4-{t // 60}min")))
note(f"calculatrice installee en {round(time.time() - t0)} s", vm.sh(f"cat {NOTES}/org.fossify.math.json; cat /home/user/.local/share/applications/waydroid.org.fossify.math.desktop; du -sm /var/lib/waydroid/images /home/user/.local/share/waydroid; tail -30 /var/lib/waydroid/waydroid.log; ls /usr/local/share/applications"))
ETEINT = "! systemctl is-active waydroid-container; ! pgrep -f 'waydroid (session|app)'; ! pgrep -x surfaceflinger"
if la:
    vm.capture("e-calc-5-installee"); time.sleep(10)
    exige("Android dort apres l'installation", vm.sh("systemctl is-active waydroid-container; pgrep surfaceflinger || echo ETE''INT"), "ETEINT"); eteint = libre()
    exige("nom francais", vm.sh(f"grep nom {NOTES}/org.fossify.math.json"), "Calculatrice")
    # Comme un clic dans le panneau des applis : la fenetre d'attente, puis la vraie, sans ecran noir entre les deux.
    vm.user("desktop-file-edit --set-key=Keywords --set-value='fossi;' /home/user/.local/share/applications/waydroid.org.fossify.math.desktop"); time.sleep(3)  # l'autre calculatrice porte le meme nom
    vm.touches("meta_l"); time.sleep(3); vm.ecrit("fossi"); time.sleep(2); vm.capture("e-calc-5-tiroir")
    t0 = time.time(); vm.touches("ret"); vm.film("e-calc-ouverture", 12, 6); time.sleep(3); vm.capture("e-calc-5-attente"); vm.film("e-calc-arrivee", 24, 60, sombre=(800, 170))
    attend("Android demarre", "test \"$(runuser -u user -- env XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus waydroid prop get sys.boot_completed)\" = 1", 5)
    t = round(time.time() - t0); time.sleep(20); vm.capture("e-calc-6-ouverte"); note("chiffres d'Android", f"pret en {t} s, RAM prise {eteint - libre()} Mo")
    note("fenetre d'attente", vm.sh("journalctl -b --no-pager | grep ESSAI-ATTENTE | tail -20"))
    vm.touches("7"); vm.touches("ret"); time.sleep(2); vm.capture("e-calc-7-touches"); note("son", vm.user("wpctl status | head -40"))
    vm.touches("alt", "f4"); time.sleep(40); vm.capture("e-calc-8-fermee")
    exige("Android s'eteint avec sa derniere fenetre", vm.sh("systemctl is-active waydroid-container; pgrep -a surfaceflinger || echo ETE''INT"), "ETEINT"); note("RAM rendue", f"avant {eteint} Mo libres, apres {libre()} Mo")
    confie("F-Droid.apk", "f-fdroid"); attend("f-fdroid installee", f"test -s {NOTES}/org.fdroid.fdroid.json", 6); time.sleep(4); vm.capture("f-fdroid-4-installee"); time.sleep(8)
    # Le clavier : Android le croit americain si on ne lui dit rien.
    vm.ouvre_avec("waydroid app intent android.intent.action.INSERT content://com.android.contacts/contacts"); time.sleep(60); vm.capture("h-contact"); vm.ecrit("azerty"); time.sleep(3); vm.capture("h-contact-azerty")
    exige("clavier francais", vm.sh("waydroid shell grep 'map key 16' /system/usr/keychars/Generic.kcm; waydroid shell getprop persist.sys.locale; waydroid shell -- logcat -d 2>/dev/null | grep -i KeyCharacterMap | head -5; waydroid shell uiautomator dump /data/local/tmp/x.xml; waydroid shell cat /data/local/tmp/x.xml | grep -o ' text=\"[^\"]*\"' | head -20", 90), "map key 16 A", "fr-FR", sans=("Expected", "Duplicate"))
    vm.touches("alt", "f4"); time.sleep(40)

# 4. Le panneau des applis, la liste, puis desinstaller.
vm.touches("meta_l"); time.sleep(4); vm.capture("g-tiroir"); vm.touches("esc"); time.sleep(2)
vm.lancer("teraoctet-boutique installees"); time.sleep(6); vm.capture("g-installees"); vm.touches("alt", "f4"); time.sleep(2)


for cle, nom in (("exe:7-zip", "b-7zip"), ("exe:notepad", "c-npp"), ("exe:putty-suite", "d-putty"), ("apk:org.fdroid.fdroid", "f-fdroid"), ("apk:org.fossify.math", "e-calc")):
    if "LA" in vm.sh(f"test -e {NOTES}/{cle.split(':')[1]}.json && echo L''A"):
        retire(cle, nom)
time.sleep(20)
exige("il ne reste rien", vm.sh(f"ls -A {NOTES} {DISQUES} /home/user/.local/share/applications; ls /var/lib/waydroid/images /usr/bin/waydroid; flatpak list --columns=application | sed s/org.winehq/RESTE''-/"), sans=("7-zip", "putty", "org.fossify", "org.fdroid", "system.img", "RESTE-"))
note("journal du systeme", vm.sh("journalctl -b --no-pager -o cat | grep -E '^boutique|Traceback|JS ERROR|Gtk-CRITICAL|waydroid|ESSAI-' -A5 | tail -120"))
vm.fin()
print("RATE :", rate or "rien")
sys.exit(bool(rate))
