#!/usr/bin/env python3
"""L'Horloge en .arc : ses alarmes sonnent appli fermee, en pause, ecran verrouille ou PC en veille ; sans la permission, jamais.
Puis elle est comparee a celle de GNOME (gnome-clocks) : temps d'ouverture, RAM, taille. Les chiffres sont ecrits tels quels."""
import base64, json, pathlib, re, statistics, subprocess, sys, time

from PIL import Image, ImageChops

from vm import SORTIE, VM, charger, greffe

I = "org.teraoctet.Horloge"
ALARMES, SYSTEME = f"/home/user/.local/share/teraoctet-arc/reveils/{I}", f"/usr/share/teraoctet/arc/applis/{I}"
journal, rates = [], []


def note(titre, texte):
    journal.append(f"===== {titre}\n{texte}"); print(journal[-1], flush=True)
    (SORTIE / "journal.txt").write_text("\n".join(journal).replace("\r", ""))


def exige(titre, texte, *mots, sans=()):
    note(titre, texte)
    if manque := [m for m in mots if m not in texte] + [f"trop : {m}" for m in sans if m in texte]:
        rates.append(f"{titre} {manque}"); print("RATE", titre, manque, flush=True)


vm = VM("horloge", ram="8G", neuf=True, options=[*greffe(), "-audiodev", "none,id=son", "-device", "intel-hda", "-device", "hda-duplex,audiodev=son"])
if "greffe" in sys.argv:  # une ISO plus vieille : on y pose les fichiers du projet
    vm.neuf = False; vm.pret(); time.sleep(20); note("greffe", vm.sh(charger("vda"), 600))
    vm.sh("systemctl --global enable teraoctet-son@arc.socket teraoctet-son@arc-micro.socket teraoctet-reveils.service teraoctet-reveils.path; "
          "busctl call org.freedesktop.Accounts /org/freedesktop/Accounts/User1000 org.freedesktop.Accounts.User SetSession s teraoctet; loginctl terminate-user user; sleep 3; systemctl restart gdm", 90)
    vm.neuf = True
vm.pret(); time.sleep(40)
exige("en place", vm.sh(f"ls -l {SYSTEME} {SYSTEME}/contenu /usr/share/sounds/teraoctet/alarme.wav /usr/bin/notify-send") + vm.user("systemctl --user --no-pager --plain list-units --all 'teraoctet-reveil*'"),
      "contenu:", "horloge", "alarme.wav", "active   waiting")

note("ce qui occupe la memoire", vm.sh("free -m | sed -n 2p; for p in /proc/[0-9]*; do awk -v n=\"$(cat $p/comm 2>/dev/null) $(stat -c %U $p 2>/dev/null)\" '/^Pss:/{printf \"%.1f Mo %s\\n\", $2/1024, n}' $p/smaps_rollup 2>/dev/null; done | sort -rn | head -45"))
note("ce qui occupe la memoire du bureau", vm.sh("awk '/^[0-9a-f]+-/{n=$6?$6:\"sans nom\"} /^Pss:/{t[n]+=$2} END{for(n in t) printf \"%.1f Mo %s\\n\", t[n]/1024, n}' /proc/$(pgrep -u user -x teraoctet-burea)/smaps | sort -rn | head -25"))

# --- 1. L'appli ---
vm.lancer(f"arc ouvre {I}"); time.sleep(5); vm.capture("a1-heure")
exige("elle s'ouvre", vm.sh("pgrep -u user -ax horloge; journalctl -b --no-pager -o cat _UID=1000 | grep -iE 'horloge|slint|pani[c]k' | tail"), "horloge", sans=("panick", "nom de l'appli"))


def onglet(n, nom):
    """Les onglets sont dans la barre de titre. On les trouve par leur dessin : voir ui.slint."""
    vm.clic(960 + (n - 1.5) * ECART, HAUT); time.sleep(1); vm.capture(nom)


image = Image.open(SORTIE / "a1-heure.png").convert("RGB")
blancs = [(x, y) for y in range(40, 960, 4) for x in range(200, 1720, 4) if image.getpixel((x, y)) == (255, 255, 255)]
x0, x1, y0, y1 = min(p[0] for p in blancs), max(p[0] for p in blancs), min(p[1] for p in blancs), max(p[1] for p in blancs)
note("sa fenetre", f"de {x0}, {y0} a {x1}, {y1}"); HAUT, ECART = y0 + 27, 108
for n, nom in enumerate(("a2-heure", "a3-alarmes", "a4-minuteur", "a5-chronometre")):
    onglet(n, nom)
vm.touches("meta_l", "up"); time.sleep(2); vm.capture("a6-agrandie"); vm.touches("meta_l", "down"); time.sleep(2)
vm.user("gsettings set org.gnome.desktop.interface color-scheme prefer-dark"); time.sleep(2); vm.capture("a7-sombre")
vm.user("gsettings reset org.gnome.desktop.interface color-scheme"); time.sleep(1)
vm.lancer(f"arc ouvre {I}"); time.sleep(3); exige("une seule a la fois", "NOMBRE " + vm.sh("echo N=$(pgrep -u user -cx horloge)"), "N=1")
vm.touches("alt", "f4"); time.sleep(2); exige("fermee, il n'en reste rien", vm.sh("pgrep -u user -af 'horloge|bwrap|dbus-proxy' || echo PLUS''RIEN"), "PLUSRIEN")

# --- 2. Les alarmes ---
SONNE = "echo PREVUES=$(systemctl --user --no-pager --plain list-units 'teraoctet-reveil-*.timer' | grep -c waiting); pgrep -u user -af 'arc sonn[e]|pw-pla[y]' || echo SILEN''CE; pactl list sink-inputs 2>/dev/null | grep -i media.name"
sonne = lambda: vm.sh("runuser -u user -- env XDG_RUNTIME_DIR=/run/user/1000 sh -c '" + SONNE.replace("'", "'\\''") + "'")


def confie(dans, titre="Les pâtes", plus=""):
    """Comme l'appli : une ligne dans son fichier."""
    vm.sh(f"runuser -u user -- sh -c 'mkdir -p $(dirname {ALARMES}); printf \"1\\t%s\\t{titre}\\n{plus}\" $(($(date +%s)+{dans})) > {ALARMES}'")


def bleu(nom, x, y):
    p = Image.open(SORTIE / f"{nom}.png").convert("RGB").getpixel((x, y)); return p[2] - p[0] > 150


confie(12); time.sleep(4); exige("elle est prevue", sonne(), "PREVUES=1", "SILENCE")
time.sleep(11); vm.capture("b1-sonne"); exige("elle sonne, appli fermee", sonne(), "arc sonne", "pw-play")
note("banniere", vm.sh("journalctl -b --no-pager -o cat -t teraoctet-bureau | tail -4"))
vm.touches("esc"); time.sleep(1)
i = Image.open(SORTIE / "b1-sonne.png").convert("RGB"); note("ses boutons", f"point de la banniere {i.getpixel((1700, 48))}")
vm.clic(1625, 139); time.sleep(2); vm.capture("b2-arretee"); exige("un clic l'arrete", sonne(), "SILENCE", sans=("arc sonne",))
confie(6); time.sleep(10); vm.capture("b3-encore"); vm.clic(1790, 139); time.sleep(2)
exige("encore 5 minutes", sonne() + vm.sh("cat /home/user/.local/share/teraoctet-arc/reveils-etat; date +%s"), "SILENCE", "encore", "PREVUES=1")
vm.sh(f"runuser -u user -- sh -c ': > {ALARMES}; rm /home/user/.local/share/teraoctet-arc/reveils-etat; touch {ALARMES}'"); time.sleep(2)

# Appli ouverte mais reduite, donc en pause.
vm.lancer(f"arc ouvre {I}"); time.sleep(4); vm.touches("meta_l", "h"); time.sleep(14)
note("en pause", vm.sh("for p in $(pgrep -u user -x horloge); do echo ETAT $(ps -o stat= -p $p); cat /sys/fs/cgroup$(cut -d: -f3 /proc/$p/cgroup)/cgroup.freeze; done"))
confie(5); time.sleep(9); exige("elle sonne, appli en pause", sonne(), "arc sonne"); vm.capture("b4-pause"); vm.clic(1625, 139); time.sleep(1); vm.sh("pkill -x horloge"); time.sleep(1)

# Ecran verrouille : il se rallume, et on l'arrete sans mot de passe.
vm.user("gsettings set org.gnome.desktop.lockdown disable-lock-screen false"); vm.user("gsettings set org.gnome.desktop.screensaver lock-enabled true"); vm.sh("echo user:soleil | chpasswd"); time.sleep(1)
confie(10); vm.sh("loginctl lock-sessions"); time.sleep(4); vm.capture("c1-verrou"); time.sleep(10); vm.capture("c2-sonne"); exige("elle sonne, ecran verrouille", sonne(), "arc sonne")
r = 1080 * .15 + 218; exige("ses boutons sont sur l'ecran verrouille", f"bleu {bleu('c2-sonne', 960 - 170 + 30, int(r) + 88)}", "bleu True")
vm.clic(960 - 170 + 91, int(r) + 88); time.sleep(1.5); vm.capture("c3-arretee"); exige("un clic l'arrete, toujours verrouille", sonne() + vm.sh("journalctl -b --no-pager -o cat -t teraoctet-bureau | grep -E 'cran (verr|ouv)' | tail -1"), "SILENCE", "verrouill")
confie(5); time.sleep(9); vm.touches("spc"); time.sleep(1); vm.capture("c4-touche"); exige("une touche aussi", sonne(), "SILENCE")
vm.ecrit("soleil"); vm.touches("ret"); time.sleep(3); vm.capture("c5-ouvert")
vm.user("gsettings set org.gnome.desktop.lockdown disable-lock-screen true"); vm.sh("loginctl unlock-sessions")
# Manquee : le PC etait eteint. Ici, l'etat dit que le dernier passage date d'une heure.
vm.sh(f"runuser -u user -- sh -c 'cd /home/user/.local/share/teraoctet-arc; printf \"1\\t%s\\tLe train\\n\" $(($(date +%s)-900)) > {ALARMES}; touch -d \"2 hours ago\" {ALARMES}; echo $(($(date +%s)-3600)) > reveils-etat'")
vm.user("systemctl --user start teraoctet-reveils.service"); time.sleep(2); vm.capture("c6-manquee"); exige("une alarme manquee est dite, sans sonner", sonne() + vm.sh("journalctl -b --no-pager -o cat _UID=1000 | grep -c manquee"), "SILENCE")

# --- 3. La permission refusee, la mise a jour par-dessus celle du systeme, la desinstallation ---
toi = lambda cmd, d=60: vm.sh("runuser -u user -- env -C /home/user HOME=/home/user LANG=fr_FR.UTF-8 XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-1 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus "
                              "bash -c \"$(echo " + base64.b64encode(cmd.encode()).decode() + " | base64 -d)\" </dev/null", d)
exige("elle fait partie du systeme", toi(f"arc desinstalle {I}"), "fait partie de Teraoctet")
note("une cle jetable, dite de Teraoctet", toi(f"rm -rf neuve cle; cp -r {SYSTEME} neuve; rm neuve/installee.toml; sed -i 's/^version = .*/version = \"1.1\"/' neuve/fiche.toml; printf 'quatre mots au hasard\\nquatre mots au hasard\\n' | arc cle cle; "
     "arc cree neuve neuve.arc && printf 'quatre mots au hasard\\n' | arc signe neuve.arc cle/cle-secrete.txt")
     + vm.sh("cp /usr/share/teraoctet/arc/auteurs.toml /tmp/auteurs; printf '[[auteur]]\\nnom = \"Teraoctet\"\\ncle = \"%s\"\\n' \"$(cat /home/user/cle/cle-publique.txt)\" > /usr/share/teraoctet/arc/auteurs.toml"))
exige("mise a jour, sans la permission des alarmes", toi("arc installe neuve.arc --accord $(arc examine neuve.arc | sed -n 's/^sceau = \"\\(.*\\)\"/\\1/p'); arc installees | grep -E 'version|accordee|systeme'"), "1.1", "accordee = false", "systeme = false")
confie(4); time.sleep(8); exige("permission refusee : elle ne sonne pas", sonne(), "SILENCE", sans=("arc sonne",))
vm.lancer(f"arc ouvre {I}"); time.sleep(4); vm.clic(960 - .5 * ECART, HAUT); time.sleep(1); vm.capture("d1-refusee")
exige("elle ne voit pas le fichier des alarmes", vm.sh("P=$(pgrep -u user -x horloge); tr '\\0' '\\n' < /proc/$P/environ | grep ARC_REVEILS || echo RIEN''VU; ls /proc/$P/root/run/arc 2>&1"), "RIENVU")
vm.sh("pkill -x horloge"); time.sleep(1)
exige("desinstallee, celle du systeme revient et les alarmes sont oubliees", toi(f"arc desinstalle {I}; arc installees | grep -E 'version|systeme'; ls {ALARMES}"), '"1.0"', "systeme = true", "Aucun fichier")
vm.sh("cp /tmp/auteurs /usr/share/teraoctet/arc/auteurs.toml"); toi("rm -rf cle neuve neuve.arc")

# --- 4. Face a gnome-clocks ---
avant = vm.sh("apt-get update -qq; LANG=C apt-get install --assume-no --no-install-recommends gnome-clocks | grep -E 'newly|space|Need|^  '", 120)
vm.sh("DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends gnome-clocks 2>&1 | tail -1; sync", 240)
note("gnome-clocks", avant + vm.sh("dpkg-query -W -f '${Package} ${Version} ${Installed-Size} Ko\\n' gnome-clocks libgnome-desktop-4-2t64 libgweather-4-0t64 geoclue-2.0 2>/dev/null"))
MESURE = r"""
import json, pathlib, re, sys, time
# Tous les programmes de l'appli : ceux de son groupe, l'enclos et le filtre des messages compris.
nom = sys.argv[1]; r = {}
def pids():
    for d in pathlib.Path("/proc").glob("[0-9]*"):
        try:
            if (d / "comm").read_text().strip() == nom[:15]: return [int(x) for x in pathlib.Path("/sys/fs/cgroup" + (d / "cgroup").read_text().strip().split(":", 2)[2] + "/cgroup.procs").read_text().split()]
        except OSError: pass
    return []
l = []
for p in pids():
    try: t = open(f"/proc/{p}/smaps_rollup").read()
    except OSError: continue
    v = lambda k: sum(int(x) for x in re.findall(rf"^{k}:\s+(\d+)", t, re.M)) / 1024
    l.append({"nom": open(f"/proc/{p}/comm").read().strip(), "pss": round(v("Pss"), 1), "a_elle": round(v("Private_Clean") + v("Private_Dirty"), 1), "tps": sum(int(x) for x in open(f"/proc/{p}/stat").read().rsplit(")", 1)[1].split()[11:13])})
print("MEMOIRE", json.dumps({"pss": round(sum(x["pss"] for x in l), 1), "a_elle": round(sum(x["a_elle"] for x in l), 1), "tps": sum(x["tps"] for x in l), "detail": l}))
"""
vm.sh("echo " + base64.b64encode(MESURE.encode()).decode() + " | base64 -d > /tmp/mesure.py")
APPLIS = {"Horloge": (f"arc ouvre {I}", "horloge"), "gnome-clocks": ("gnome-clocks", "gnome-clocks")}


def ouverture(commande, froid):
    """Du lancement a la premiere image de sa fenetre a l'ecran."""
    vm.souris(5, 700); time.sleep(1)
    vm.sh("sync; echo 3 > /proc/sys/vm/drop_caches; sleep 2" if froid else "sleep .5")
    vm.qmp("screendump", filename="/tmp/o.ppm"); vide = Image.open("/tmp/o.ppm").convert("L").crop((660, 300, 1260, 800)); vide.load()
    depart = time.time(); vm.s.sendall(f"runuser -u user -- env XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus systemd-run --user -q {commande}\n".encode())
    while time.time() - depart < 40:
        vm.qmp("screendump", filename="/tmp/o.ppm"); t = time.time()
        ecart = ImageChops.difference(vide, Image.open("/tmp/o.ppm").convert("L").crop((660, 300, 1260, 800))).point(lambda v: 255 if v > 24 else 0).histogram()[255]
        if ecart > 60000:  # un cinquieme du milieu de l'ecran
            return round((t - depart) * 1000)
    return None


def memoire(programme):
    for _ in range(4):
        lu = vm.sh(f"python3 /tmp/mesure.py {programme}", 30)
        if m := re.search(r"MEMOIRE (\{.*\})", lu):
            return json.loads(m[1])
        print("mesure illisible :", lu, flush=True); time.sleep(3)
    sys.exit(f"RATE : la memoire de {programme}")


mesures = {}
for tour in range(3):  # l'une puis l'autre : elles profitent autant l'une que l'autre de ce qui est deja lu
    for nom, (commande, programme) in (APPLIS.items() if tour % 2 == 0 else reversed(APPLIS.items())):
        m = mesures.setdefault(nom, {"froid_ms": [], "chaud_ms": [], "pss_mo": [], "a_elle_mo": [], "repos_centiemes_30s": []})
        for froid in (True, False, False):
            m["froid_ms" if froid else "chaud_ms"].append(ouverture(commande, froid))
            if froid or not m["pss_mo"] or len(m["pss_mo"]) <= tour:
                time.sleep(8); a = memoire(programme); time.sleep(30); b = memoire(programme)
                m["pss_mo"].append(b["pss"]); m["a_elle_mo"].append(b["a_elle"]); m["repos_centiemes_30s"].append(b["tps"] - a["tps"])
                if tour == 0:
                    note(f"memoire de {nom}", json.dumps(b["detail"])); vm.capture(f"e-{nom}")
            vm.sh(f"pkill -x {programme}"); time.sleep(2.5)
taille = lambda t: round(int(re.findall(r"T=(\d+)", vm.sh(f"echo T=$({t})"))[-1]) / 1e6, 2)
mesures["Horloge"]["taille_mo"] = taille(f"du -sb {SYSTEME} | cut -f1")
mesures["gnome-clocks"]["taille_mo"] = taille("dpkg-query -L gnome-clocks | while read f; do [ -f \"$f\" ] && stat -c %s \"$f\"; done | awk '{s+=$1} END{print s}'")
(SORTIE / "mesures.json").write_text(json.dumps(mesures, indent=1))
milieu = lambda l: statistics.median([x for x in l if x is not None] or [0])
note("BILAN", "\n".join(f"{nom} : a froid {milieu(m['froid_ms'])} ms, a chaud {milieu(m['chaud_ms'])} ms, RAM {milieu(m['pss_mo'])} Mo (a elle seule {milieu(m['a_elle_mo'])}), au repos {milieu(m['repos_centiemes_30s'])} centiemes en 30 s, taille {m['taille_mo']} Mo" for nom, m in mesures.items()) + "\n" + json.dumps(mesures))

# --- 5. La veille, en dernier ---
# L'alarme reveille le PC. La carte graphique de la machine virtuelle ne se rallume pas : on lit le journal.
vm.user("gsettings set org.gnome.desktop.lockdown disable-lock-screen false"); time.sleep(1)
confie(40, "Le réveil"); time.sleep(2); note("avant la veille", sonne()); vm.sh("date; systemctl suspend; sleep 45; date", 120)
exige("le PC en veille se reveille pour elle", vm.sh("journalctl -b --no-pager -o short -k | grep -E 'PM: suspend (entry|exit)' | tail -2") + sonne(), "suspend exit", "arc sonne")
vm.touches("spc"); time.sleep(2); exige("et on l'arrete", sonne(), "SILENCE")
vm.fin()
if rates:
    sys.exit("RATE : " + ", ".join(rates))
