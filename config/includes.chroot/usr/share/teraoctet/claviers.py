"""Les noms des claviers dans la langue de l'installeur : Calamares ne les donne qu'en anglais."""
import gettext
import json
import re

noms, section = [], ""
for l in open("/usr/share/X11/xkb/rules/base.lst", encoding="utf-8"):
    if l.startswith("!"):
        section = l.split()[1]
    elif section in ("layout", "variant") and l.strip():
        noms.append(re.sub(r"^\S+: ", "", l.split(None, 1)[1].strip()) if section == "variant" else l.split(None, 1)[1].strip())
t = {}
for langue in ("fr", "es", "de", "it", "pt"):
    tr = gettext.translation("xkeyboard-config", "/usr/share/locale", [langue], fallback=True)
    t[langue] = {n: tr.gettext(n) for n in dict.fromkeys(noms) if tr.gettext(n) != n}
assert t["fr"]["French"].lower() == "français", t["fr"].get("French")
with open("/etc/calamares/branding/teraoctet/claviers.js", "w", encoding="utf-8") as f:
    f.write(".pragma library\nvar noms = " + json.dumps(t, ensure_ascii=False) + "\n")
