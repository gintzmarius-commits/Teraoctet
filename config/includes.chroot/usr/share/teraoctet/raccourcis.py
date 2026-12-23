"""Des noms simples dans le panneau des applis. Les copies vont dans /usr/local : les mises a jour ne les effacent pas."""
import pathlib
import re

ICI, LA = pathlib.Path("/usr/share/applications"), pathlib.Path("/usr/local/share/applications")
NOMS = {"firefox-esr": ("Navigateur", "Browser"), "org.gnome.TextEditor": ("Notes", "Notes"), "org.gnome.SystemMonitor": ("Moniteur", "Monitor"), "org.gnome.Papers": ("Documents", "Documents"), "org.gnome.Settings": ("Tous les réglages", "All settings"),
        "calamares-install-debian": ("Installer Teraoctet", "Install Teraoctet")}
# Remplaces par nos applis, ou outils sans interet dans le panneau.
CACHES = {"org.gnome.Settings", "org.gnome.Loupe", "org.gnome.Extensions", "nm-connection-editor", "org.gnome.Software", "org.gnome.Tour", "yelp", "im-config", "software-properties-gtk",
          "org.freedesktop.MalcontentControl", "nm-applet", "firewall-config"}
LA.mkdir(parents=True, exist_ok=True)
for f in ICI.glob("*.desktop"):
    t, nom = f.read_text(encoding="utf-8"), f.stem
    if nom not in NOMS and nom not in CACHES and not re.search(r"^Name[^=]*=GNOME-GTK-T", t, re.M):
        continue
    tete, _, suite = t.partition("\n[")  # seulement le premier groupe, pas les actions
    if nom in NOMS:
        tete = re.sub(r"^(Name|GenericName|X-GNOME-FullName)(\[.*?\])?=.*\n?", "", tete, flags=re.M)
        fr, en = NOMS[nom]
        tete = tete.replace("[Desktop Entry]", f"[Desktop Entry]\nName={en}\nName[fr]={fr}", 1)
    if nom in CACHES:
        tete = re.sub(r"^NoDisplay=.*\n?", "", tete, flags=re.M).replace("[Desktop Entry]", "[Desktop Entry]\nNoDisplay=true", 1)
    (LA / f.name).write_text(tete + ("\n[" + suite if suite else ""), encoding="utf-8")
