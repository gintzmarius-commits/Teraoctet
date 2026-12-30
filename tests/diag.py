"""Un essai court : le faux 12 pouces de seul.py, tout depuis l'ouverture de session et a froid, en boucle."""
import ast

source = open("tests/seul.py").read(); arbre = ast.parse(source).body; lignes = source.splitlines()
ou = lambda mots: next(i + 1 for i, l in enumerate(lignes) if mots in l)


def joue(noeuds):
    exec(compile(ast.Module(list(noeuds), []), "seul.py", "exec"), globals())


debut, douze, icones = ou("vm.pret(); time.sleep(60)"), ou("# Un 12 pouces tactile"), ou('icone(4, .9); time.sleep(1); vm.capture("c1-menu-icone")')
for n in arbre:
    if n.lineno < debut - 1 or douze <= n.lineno < icones:
        joue([n])
    elif n.lineno < douze and isinstance(n, (ast.FunctionDef, ast.Import, ast.ImportFrom)):
        joue([n])
pose("/usr/local/bin/gnome-text-editor", "#!/bin/sh\nWAYLAND_DEBUG=client exec /usr/bin/gnome-text-editor \"$@\" 2>>/tmp/texte.log\n"); vm.sh("chmod 755 /usr/local/bin/gnome-text-editor")
perdus = joues = 0; fin = time.time() + 55 * 60; i = -1
while time.time() < fin and perdus < 2:
    i += 1
    if i:
        vm.sh("pkill -f gnome-text-edito[r]; rm -rf /tmp/texte.log /home/user/.local/share/org.gnome.TextEditor /home/user/.cache/mesa_shader_cache*; echo 3 > /proc/sys/vm/drop_caches"); reconnecte()
    vm.sh("touch /tmp/texte.log; chmod 666 /tmp/texte.log")
    icone(4, .9); time.sleep(1); doigt(100, 500); time.sleep(1); doigt(100, 400, tenu=.9); time.sleep(1); doigt(1000, 500); time.sleep(1)
    icone(4); time.sleep(12); vm.capture("d-ouverte"); ouverte = blanc("d-ouverte", 768, 600)
    doigt(768, 216, (600, 420)); time.sleep(1); vm.capture("d-place"); doigt(600, 600); time.sleep(.5)
    for c in "bonjour":
        vm.touches(c)
    time.sleep(1); vm.capture("d-tape"); vm.sh("echo '#### VERT' >> /tmp/texte.log"); doigt(320, 421); time.sleep(3); vm.capture("d-grand"); grand = blanc("d-grand", 1400, 900)
    doigt(768, 957, (768, 860)); time.sleep(1.5); vm.capture("d-dock"); vm.sh("echo '#### TIRE' >> /tmp/texte.log"); doigt(1000, 62, (800, 400)); time.sleep(3); vm.capture("d-tire"); reste = blanc("d-tire", 1400, 900)
    joues += grand; print(i, "ouverte", ouverte, "agrandie", grand, "reste grande", reste, flush=True)
    TRACE = "sed -n '/#### VERT/,$p' /tmp/texte.log | grep -aE '####|configure|unset_|set_max|\\.move|geometry|touch|preferred|destination|wl_egl|xdg_|popup' | cut -c1-170 | head -260"
    NOUS = "journalctl -b --no-pager -o short-precise -t teraoctet-bureau | grep 'DIA[G]' | tail -40 | cut -c1-220"
    if grand and not reste and not globals().get("reussi"):
        reussi = True; note("UN TOUR REUSSI", vm.sh(TRACE, 60)); note("un tour reussi, notre cote", vm.sh(NOUS))
    if grand and reste:
        note(f"CONVERSATION {i}", vm.sh(TRACE, 60)); note(f"NOTRE COTE {i}", vm.sh(NOUS))
        perdus += 1; vm.capture(f"d-rate-{i}")
        note(f"RATE au tour {i}", vm.sh("sed -n '/#### VERT/,$p' /tmp/texte.log | grep -aE '####|xdg_|frame|commit|offset|set_window|done|configure|popup|leave|enter|preferred|release|attach' | grep -av delete_id | cut -c1-150 | tail -400", 60))
        note("notre cote", vm.sh("journalctl -b --no-pager -o cat -t teraoctet-bureau | grep 'DIA[G]' | tail -12"))
        time.sleep(4); vm.capture(f"d-rate-{i}-apres"); vm.touches("a"); time.sleep(1.5); vm.capture(f"d-rate-{i}-tape")
        note("apres une touche", f"reste grande {blanc(f'd-rate-{i}-tape', 1400, 900)}\n" + vm.sh("tail -60 /tmp/texte.log | cut -c1-150; for p in $(pgrep -f bin/gnome-text-edito[r]); do cat /proc/$p/wchan; echo; grep State /proc/$p/status; done", 30))
note("il a fallu redemander", vm.sh("journalctl -b --no-pager -o short-precise -t teraoctet-bureau | grep 'DIAG insist[e]' | tail -40; echo TOTAL $(journalctl -b --no-pager -o cat -t teraoctet-bureau | grep -c 'DIAG insist[e]')"))
note("BILAN", f"{perdus} rates en {joues} tours")
