#!/usr/bin/env python3
"""Dessine les icones de Teraoctet : une forme commune, une couleur franche, un dessin simple.

Usage : icones.py [DOSSIER_ICONES [DOSSIER_PARTAGE]]
Trois themes, un par forme : Teraoctet, Teraoctet-ronde, Teraoctet-carree.
"""
import json, math, pathlib, sys

BASE = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "/usr/share/icons")
FORMES = {"Teraoctet": 3.3, "Teraoctet-ronde": 2.6, "Teraoctet-carree": 5.0}


def forme(n, a=50, c=50):
    p = []
    for i in range(96):
        t = i / 96 * 2 * math.pi
        p.append(" ".join(f"{c + a * math.copysign(abs(v) ** (2 / n), v):.2f}" for v in (math.cos(t), math.sin(t))))
    return "M" + "L".join(p) + "Z"


def roue():
    p = []
    for i in range(160):
        t = i / 160 * 2 * math.pi
        r = 25.5 + 3.6 * math.tanh(2.2 * math.cos(8 * t))
        p.append(f"{50 + r * math.cos(t):.2f} {50 + r * math.sin(t):.2f}")
    return "M" + "L".join(p) + "Z"


def st(d, c, w):
    return f'<path d="{d}" fill="none" stroke="{c}" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round"/>'


GRILLE = "".join(f'<circle cx="{x}" cy="{y}" r="6.2" fill="{"#ff9d0a" if x == y == 50 else "#1f6bff"}"/>' for y in (30, 50, 70) for x in (30, 50, 70))
JOURS = "".join(f'<circle cx="{26 + 12 * c}" cy="{49 + 13 * r}" r="4.1" fill="{"#ff7a3d" if (r, c) == (1, 2) else "#16202f"}" fill-opacity="{1 if (r, c) == (1, 2) else .82}"/>'
                for r in range(3) for c in range(5) if (r, c) not in ((0, 0), (2, 4)))
DAMIER = "".join(f'<path d="M{33 + c * 11} {25 + r * 11}h11v11h-11z"/>' for r in range(3) for c in range(4) if not (r + c) % 2)
PELLICULE = "".join(f'<path d="M{x} {y}h7v6h-7z"/>' for x in (26, 67) for y in (35, 47, 59))
HELICE = "".join(f'<path transform="rotate({a} 50 50)" d="M50 50a12 12 0 1 1 11-17" fill="none" stroke="#fff" stroke-width="6" stroke-linecap="round"/>' for a in (0, 120, 240))

# noms : (couleur haut, couleur bas, dessin). Le premier nom est le fichier, les autres sont des liens.
APPLIS = {
    "org.gnome.Nautilus system-file-manager file-manager": ("#ffc02e", "#ff9d0a", '<path d="M23 35q0-6 6-6h12.500q3.200 0 5 2.400l3.500 4.600h21q6 0 6 6v8H23z" fill="#fff" opacity=".62"/><path d="M22.500 45h55q3.600 0 3 3.600l-3 19.500q-.9 5.400-6.200 5.400H28.700q-5.300 0-6.200-5.400l-3-19.500q-.6-3.600 3-3.600z" fill="url(#gw)"/>'),
    "firefox-esr firefox org.mozilla.firefox web-browser": ("#28c3ff", "#0b6cf4", '<circle cx="50" cy="50" r="28" fill="url(#gw)"/><g fill="none" stroke="#1583f8" stroke-width="4.6"><ellipse cx="50" cy="50" rx="11.5" ry="28"/><path d="M23.500 41h53M23.500 59h53"/></g>'),
    "org.teraoctet.Boutique system-software-install org.gnome.Software": ("#8a6bff", "#5b34ee", st("M38 43v-8a12 12 0 0 1 24 0v8", "#fff", 5.6) + '<path d="M29.500 39.500h41q4 0 4.500 4l3 25.500q.8 7-6 7H28q-6.800 0-6-7l3-25.500q.5-4 4.500-4z" fill="url(#gw)"/>' + st("M50 49v16M42.500 58l7.500 7.500 7.500-7.500", "#5b34ee", 5.2)),
    "org.teraoctet.Photos": ("#ffffff", "#eef3fa", '<circle cx="66" cy="35" r="9.5" fill="#ffb11a"/><path d="M0 100V78L34 41q4-4.300 8 0L84 88v12z" fill="#22c3a2"/><path d="M34 100L64 61q4-4.600 8 0l28 32v7z" fill="#1473f5"/>'),
    "org.gnome.TextEditor accessories-text-editor": ("#ff8a4c", "#f4511e", '<rect x="27" y="22" width="46" height="56" rx="10" fill="url(#gw)"/>' + st("M37 37h26M37 48h26M37 59h12", "#ffb799", 5) + '<path d="M58 71l2-8 17-17 6 6-17 17z" fill="#3b2016"/>'),
    "org.gnome.Calculator accessories-calculator": ("#3a4150", "#1f242e", '<g fill="#fff" fill-opacity=".14"><rect x="21" y="21" width="27" height="27" rx="10"/><rect x="52" y="21" width="27" height="27" rx="10"/><rect x="21" y="52" width="27" height="27" rx="10"/></g><rect x="52" y="52" width="27" height="27" rx="10" fill="#ff9a1f"/>' + st("M34.500 28.500v12M28.500 34.500h12M59.500 34.500h12M30.300 61.300l8.500 8.500M38.800 61.300l-8.500 8.500M59.500 62h12M59.500 69h12", "#fff", 4.4)),
    "org.teraoctet.Parametres org.gnome.Settings preferences-system": ("#8d99ad", "#5b677b", f'<path d="{roue()}M50 40.500a9.500 9.500 0 1 0 0 19 9.500 9.500 0 0 0 0-19z" fill="url(#gw)" fill-rule="evenodd"/>'),
    "org.gnome.Console utilities-terminal": ("#2b3344", "#0f131c", st("M28 35l15 15-15 15", "#58e39a", 7.5) + st("M51 66h21", "#fff", 7.5)),
    "org.gnome.Calendar x-office-calendar": ("#ffffff", "#eef2f8", '<rect width="100" height="33" fill="#12b3a4"/>' + st("M33 13v11M67 13v11", "#fff", 5.5) + JOURS),
    "org.gnome.clocks": ("#dfe5ee", "#b9c3d3", '<circle cx="50" cy="50" r="33" fill="#fff"/>' + st("M50 52L37 40", "#16202f", 5.5) + st("M50 52L66 31", "#1f6bff", 4) + '<circle cx="50" cy="52" r="4" fill="#16202f"/>'),
    "user-trash user-trash-full": ("#f6f8fb", "#d3dae6", st("M29 35h42M43 35v-5q0-3 3-3h8q3 0 3 3v5", "#5b677b", 5.4) + '<path d="M32.500 41.500h35l-2.600 29q-.5 6-6.400 6h-17q-5.900 0-6.400-6z" fill="#5b677b"/>' + st("M45 50l.8 17M55 50l-.8 17", "#dfe5ee", 4)),
    "teraoctet-applis view-app-grid": ("#ffffff", "#e9eff8", GRILLE),
    "teraoctet calamares install-debian start-here distributor-logo": ("#4cb4ff", "#0b57e6", '<path d="M27 28.500h46M50 28.500V73" stroke="#fff" stroke-width="12.5" stroke-linecap="round" fill="none"/>'),
    "org.gnome.Loupe": ("#34d3b0", "#0f9f8c", '<rect x="21" y="27" width="58" height="46" rx="11" fill="url(#gw)"/><circle cx="62" cy="41" r="5" fill="#ffb11a"/><path d="M27 67l14-17q3-3.400 6 0l8 9.500 4-4.500q3-3.200 6 0l9 12z" fill="#0f9f8c"/>'),
    "org.gnome.Papers org.gnome.Evince": ("#ff6b6b", "#dc2f3c", '<path d="M33 20h24l16 16v36q0 8-8 8H33q-8 0-8-8V28q0-8 8-8z" fill="url(#gw)"/><path d="M57 20l16 16H62q-5 0-5-5z" fill="#f7b5b9"/>' + st("M37 47h26M37 57h26M37 67h14", "#e8505b", 4.6)),
    "org.gnome.SystemMonitor utilities-system-monitor": ("#2b3344", "#0f131c", st("M19 53h13l8-22 13 42 9-27 5 7h14", "#3fd0ff", 6)),
    # Applis courantes de la Boutique, redessinees dans la meme forme.
    "org.videolan.VLC vlc": ("#ffffff", "#f1f3f7", '<path d="M45.500 20h9L70 66H30z" fill="#ff8a00"/><path d="M41.200 33h17.600l3.300 9.500H37.900zM35 51.500h30l3 9H32z" fill="#fff"/><path d="M26 65h48l5 12q1.300 4-3 4H24q-4.300 0-3-4z" fill="#ff7300"/>'),
    "org.libreoffice.LibreOffice org.libreoffice.LibreOffice.startcenter libreoffice-startcenter": ("#2fc34a", "#0e9130", '<path d="M31 20h25l16 16v38q0 6-6 6H31q-6 0-6-6V26q0-6 6-6z" fill="url(#gw)"/><path d="M56 20l16 16H60q-4 0-4-4z" fill="#0e9130" opacity=".55"/>' + st("M36 48h26M36 58h26M36 68h15", "#2fae47", 4.6)),
    "org.libreoffice.LibreOffice.writer libreoffice-writer": ("#4aa3ff", "#1a63e0", '<path d="M31 20h25l16 16v38q0 6-6 6H31q-6 0-6-6V26q0-6 6-6z" fill="url(#gw)"/>' + st("M36 48h26M36 58h26M36 68h15", "#2b73ea", 4.6)),
    "org.libreoffice.LibreOffice.calc libreoffice-calc": ("#38c96a", "#0f8f43", '<rect x="24" y="24" width="52" height="52" rx="9" fill="url(#gw)"/>' + st("M24 42h52M24 59h52M42 24v52", "#17984b", 4)),
    "org.libreoffice.LibreOffice.impress libreoffice-impress": ("#ff9a52", "#e0561b", '<rect x="20" y="27" width="60" height="42" rx="8" fill="url(#gw)"/>' + st("M50 69v10M38 80h24", "#fff", 5) + '<path d="M34 60V48h8v12zM46 60V38h8v22zM58 60V44h8v16z" fill="#e0561b"/>'),
    "org.kde.krita krita": ("#343a48", "#1b1f29", st("M22 70q8-34 38-40", "#ff4f9a", 9) + st("M27 79q10-29 36-34", "#ffc531", 9) + st("M39 82q10-18 27-22", "#2fd0ff", 9) + '<path d="M62 27l14-9q4-2 5.500 1.500T79 26l-12 12z" fill="#fff"/>'),
    "org.audacityteam.Audacity audacity": ("#3a5bff", "#1530b8", st("M20 47v6M30 38v24M40 25v50M50 40v20M60 30v40M70 41v18M80 47v6", "#ffc531", 6)),
    "org.telegram.desktop telegram": ("#45bdf5", "#1c8fdc", '<path d="M20 49l56-23q5-2 4 3.500L71 74q-1 5-5.500 2L51 65l-8 8q-2.500 2.200-3-1.500L38 57z" fill="url(#gw)"/><path d="M38 57l30-21-23 24.500-2 12z" fill="#b9dff5"/>'),
    "org.inkscape.Inkscape inkscape": ("#ffffff", "#e8ecf3", '<path d="M50 20q3 0 5.500 2.500l24 24q5 5-1 7.500-5 2-12 3 5 3 2 6-4 3-12 3.500 1 6-6.500 12.500-7.500-6.500-6.500-12.500-8-.5-12-3.500-3-3 2-6-7-1-12-3-6-2.500-1-7.500l24-24Q47 20 50 20z" fill="#1a2130"/><path d="M50 26l13 13-6 4-6-4-7 5-7-5z" fill="#fff"/>'),
    "org.kde.kdenlive kdenlive": ("#4f8dff", "#2456d6", f'<rect x="20" y="29" width="60" height="42" rx="9" fill="url(#gw)"/><g fill="#2f66e4">{PELLICULE}<path d="M44 41.500q0-3 2.600-1.500L59 47.500q2.600 1.600 0 3.200L46.600 58q-2.600 1.500-2.600-1.500z"/></g>'),
    "net.supertuxkart.SuperTuxKart supertuxkart": ("#ff5a4d", "#d81f2e", st("M30 24v56", "#fff", 6) + f'<path d="M33 25h44v33H33z" fill="#fff"/><g fill="#1a2130">{DAMIER}</g>'),
    "com.spotify.Client spotify": ("#2be36f", "#14b850", st("M25 40q27-9 51 5M29 53.500q23-7 42 4.500M33 66q18-5 32 3.500", "#0b1f12", 7)),
    "com.obsproject.Studio obs": ("#4a505e", "#22262f", '<circle cx="50" cy="50" r="29" fill="none" stroke="#fff" stroke-width="5"/>' + HELICE),
}

DEFS = ('<linearGradient id="gw" x2="0" y2="1"><stop stop-color="#fff"/><stop offset="1" stop-color="#e3eaf6"/></linearGradient>'
        '<linearGradient id="gs" x2="0" y2="1"><stop stop-color="#fff" stop-opacity=".34"/><stop offset=".16" stop-color="#fff" stop-opacity="0"/>'
        '<stop offset=".8" stop-color="#04102a" stop-opacity="0"/><stop offset="1" stop-color="#04102a" stop-opacity=".2"/></linearGradient>')


def appli(n, haut, bas, dessin):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 100 100"><defs><clipPath id="c"><path d="{forme(n)}"/></clipPath>{DEFS}'
            f'<linearGradient id="g" x2="0" y2="1"><stop stop-color="{haut}"/><stop offset="1" stop-color="{bas}"/></linearGradient></defs>'
            f'<g clip-path="url(#c)"><rect width="100" height="100" fill="url(#g)"/>{dessin}<rect width="100" height="100" fill="url(#gs)"/></g></svg>\n')


# Petits traits, 24 x 24 (les memes que dans la Boutique et les Parametres).
TRAITS = {
    "maison": "M4 11l8-7 8 7v8a1.500 1.500 0 0 1-1.500 1.500h-13A1.500 1.500 0 0 1 4 19z",
    "heure": "M12 7v5l3.500 2M12 3.500a8.500 8.500 0 1 0 0 17 8.500 8.500 0 0 0 0-17z",
    "doc": "M7 3.500h7L19 8.500V19a1.500 1.500 0 0 1-1.500 1.500h-10A1.500 1.500 0 0 1 6 19V5a1.500 1.500 0 0 1 1-1.500zM13.500 4v5H19",
    "image": "M5 4.500h14A1.500 1.500 0 0 1 20.500 6v12a1.500 1.500 0 0 1-1.500 1.500H5A1.500 1.500 0 0 1 3.500 18V6A1.500 1.500 0 0 1 5 4.500zM4 17l5-5 4 4 2.500-2.500L20 17M15.500 9h.01",
    "bas": "M12 4v11M7.500 11l4.500 4.500 4.500-4.500M5 20h14",
    "note": "M9 17.500V6l10-2v11.500M9 17.500a2.500 2.500 0 1 1-5 0 2.500 2.500 0 0 1 5 0zM19 15.500a2.500 2.500 0 1 1-5 0 2.500 2.500 0 0 1 5 0z",
    "film": "M5 5h14a1.500 1.500 0 0 1 1.500 1.500v11A1.500 1.500 0 0 1 19 19H5a1.500 1.500 0 0 1-1.500-1.500v-11A1.500 1.500 0 0 1 5 5zM10 9.500v5l4.500-2.500z",
    "bac": "M5 7h14M10 7V4.500h4V7M7 7l.8 12.500h8.400L17 7",
    "loupe": "M10.500 4.500a6 6 0 1 0 0 12 6 6 0 0 0 0-12zM15 15l5 5",
    "retour": "M14.500 5.500L8 12l6.500 6.500",
    "suite": "M9.500 5.500L16 12l-6.500 6.500",
    "coche": "M5 12.500l4.500 4.500L19 7.500",
    "wifi": "M3 9.500a13 13 0 0 1 18 0M6.200 13a8.500 8.500 0 0 1 11.600 0M9.500 16.500a4 4 0 0 1 5 0",
    "lune": "M19.500 14.500A8 8 0 0 1 9.500 4.500a8 8 0 1 0 10 10z",
    "cloche": "M6 16.500V11a6 6 0 0 1 12 0v5.500l1.500 1.500h-15zM10 20.500h4",
    "verrou": "M7 11V8a5 5 0 0 1 10 0v3M6.500 11h11A1.500 1.500 0 0 1 19 12.500v6a1.500 1.500 0 0 1-1.500 1.500h-11A1.500 1.500 0 0 1 5 18.500v-6A1.500 1.500 0 0 1 6.500 11z",
    "soleil": "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 3v1.500M12 19.500V21M3 12h1.500M19.500 12H21M5.600 5.600l1 1M17.400 17.400l1 1M18.400 5.600l-1 1M6.600 17.400l-1 1",
    "fen": "M5 5h14a1.500 1.500 0 0 1 1.500 1.500v11A1.500 1.500 0 0 1 19 19H5a1.500 1.500 0 0 1-1.500-1.500v-11A1.500 1.500 0 0 1 5 5zM3.500 9.500h17",
    "dock": "M4 15h16v4.500H4zM7 11.500h2M15 11.500h2",
    "vite": "M4 17c3-9 7-12 16-12-1 8-5 12-12 13zM4 20l5-5",
    "info": "M12 11v5.500M12 7.500h.01M12 3.500a8.500 8.500 0 1 0 0 17 8.500 8.500 0 0 0 0-17z",
    "reglages": "M4 7.500h9M17.500 7.500H20M4 16.500h2.500M11 16.500h9M15.250 5.250a2.250 2.250 0 1 0 0 4.500 2.250 2.250 0 0 0 0-4.500zM8.750 14.250a2.250 2.250 0 1 0 0 4.500 2.250 2.250 0 0 0 0-4.500z",
    "fenetres": "M4.500 8.500h9A1.500 1.500 0 0 1 15 10v8a1.500 1.500 0 0 1-1.500 1.500h-9A1.500 1.500 0 0 1 3 18v-8a1.500 1.500 0 0 1 1.500-1.500zM8.500 5h11A1.500 1.500 0 0 1 21 6.500V16",
    "dossier": "M5 5h4.500l2 2.500H19A1.500 1.500 0 0 1 20.500 9v9a1.500 1.500 0 0 1-1.500 1.500H5A1.500 1.500 0 0 1 3.500 18V6.500A1.500 1.500 0 0 1 5 5z",
    "etoile": "M12 4l2.400 5 5.600.700-4.100 3.800 1.100 5.500-5-2.700-5 2.700 1.100-5.500L4 9.700 9.600 9z",
    "monde": "M12 3.500a8.500 8.500 0 1 0 0 17 8.500 8.500 0 0 0 0-17zM3.500 12h17M12 3.500c5 5 5 12 0 17M12 3.500c-5 5-5 12 0 17",
    "disque": "M4.500 13.500L7 5.500h10l2.500 8M4.500 13.500h15v5h-15zM16.500 16h.01",
    "ecran": "M5 4.500h14A1.500 1.500 0 0 1 20.500 6v9a1.500 1.500 0 0 1-1.500 1.500H5A1.500 1.500 0 0 1 3.500 15V6A1.500 1.500 0 0 1 5 4.500zM9 20h6M12 16.500V20",
    "partage": "M9 11a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM3.500 19a5.500 5.500 0 0 1 11 0M16 5.300a3 3 0 0 1 0 5.400M17.500 14a5.500 5.500 0 0 1 3 5",
}
LIEUX = {
    "maison": "user-home", "heure": "document-open-recent", "doc": "folder-documents", "image": "folder-pictures", "bas": "folder-download",
    "note": "folder-music", "film": "folder-videos", "bac": "user-trash user-trash-full", "dossier": "folder folder-open folder-visiting folder-drag-accept folder-new", "etoile": "starred",
    "monde": "network-workgroup network-server folder-remote network-computer", "disque": "drive-harddisk", "ecran": "user-desktop", "partage": "folder-publicshare",
}


def trait(nom, taille=16):
    # GNOME ne recolore que les surfaces pleines, jamais les traits : le trait decoupe donc un carre plein.
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{taille}" height="{taille}" viewBox="0 0 24 24"><mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="24" height="24"><path style="fill:none !important" '
            f'd="{TRAITS[nom]}" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></mask><rect width="24" height="24" fill="#2e3436" mask="url(#m)"/></svg>\n')


def dossier(k=None):
    signe = (f'<g transform="translate(34 32) scale(1.17)" fill="none" stroke="#fff" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="{TRAITS[k]}"/></g>' if k else "")
    return ('<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 -9 96 96"><path d="M6 14q0-8 8-8h19q4 0 6.500 3l4.500 5.500h38q8 0 8 8V40H6z" fill="#ef8f00"/>'
            '<path d="M6 27q0-7 7-7h70q7 0 7 7v36q0 9-9 9H15q-9 0-9-9z" fill="#ffb524"/><path d="M6 28q0-8 8-8h68q8 0 8 8v1.500q0-7-8-7H14q-8 0-8 7z" fill="#ffd77d"/>' + signe + "</svg>\n")


DOSSIERS = {None: "folder inode-directory folder-open folder-visiting folder-drag-accept", "maison": "user-home", "doc": "folder-documents", "image": "folder-pictures",
            "bas": "folder-download", "note": "folder-music", "film": "folder-videos", "ecran": "user-desktop", "partage": "folder-publicshare",
            "monde": "folder-remote network-workgroup network-server", "fen": "folder-templates", "etoile": "folder-favorites"}


def feuille(mot, couleur, signe=None):
    bas = (f'<g transform="translate(33 33) scale(1)" fill="none" stroke="{couleur}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="{TRAITS[signe]}"/></g>' if signe else
           f'<rect x="{45 - 7.5 - 3.6 * len(mot):.1f}" y="47" width="{15 + 7.2 * len(mot):.1f}" height="16" rx="5.5" fill="{couleur}"/><text x="45" y="58.6" font-family="Figtree" font-size="10" font-weight="700" text-anchor="middle" fill="#fff">{mot}</text>' if mot else "")
    return ('<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="-3 -9 96 96"><path d="M26 4h30l16 16v46q0 8-8 8H26q-8 0-8-8V12q0-8 8-8z" fill="#fff" stroke="#ccd5e3" stroke-width="1.5"/>'
            '<path d="M56 4l16 16H61q-5 0-5-5z" fill="#dfe6f1"/>' + bas + "</svg>\n")


FICHIERS = {
    "text-x-generic text-plain empty unknown application-octet-stream application-x-generic": ("TXT", "#8d99ad"),
    "application-pdf": ("PDF", "#ef4444"), "x-office-document": ("DOC", "#1f6bff"), "x-office-spreadsheet text-csv": ("TAB", "#12a150"),
    "x-office-presentation": ("PRES", "#f0701e"), "application-x-cd-image application-x-iso": ("ISO", "#5b677b"),
    "package-x-generic application-zip application-x-compressed-tar": ("ZIP", "#b7791f"), "application-vnd.debian.binary-package application-x-deb": ("DEB", "#d81f5a"),
    "text-html": ("WEB", "#17a5f5"), "text-x-script application-x-shellscript text-x-python": ("CODE", "#2b3344"), "application-x-executable": ("EXE", "#5b677b"),
    "image-x-generic": ("", "#22b39a", "image"), "audio-x-generic": ("", "#7a5cff", "note"), "video-x-generic": ("", "#f0446a", "film"), "font-x-generic": ("Aa", "#16202f"),
}


def ecrire(dossier_, noms, svg, suffixe=""):
    dossier_.mkdir(parents=True, exist_ok=True)
    premier, *autres = noms.split()
    (dossier_ / f"{premier}{suffixe}.svg").write_text(svg, encoding="utf-8")
    for n in autres:
        lien = dossier_ / f"{n}{suffixe}.svg"
        lien.unlink(missing_ok=True)
        lien.symlink_to(f"{premier}{suffixe}.svg")


for theme, n in FORMES.items():
    T = BASE / theme
    principal = theme == "Teraoctet"
    for noms, (haut, bas, dessin) in APPLIS.items():
        ecrire(T / "scalable/apps", noms, appli(n, haut, bas, dessin))
    # Le carreau blanc pose sous les icones des autres applis.
    ecrire(T / "scalable/apps", "teraoctet-carreau", f'<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 100 100"><defs><linearGradient id="g" x2="0" y2="1"><stop stop-color="#fff"/><stop offset="1" stop-color="#edf1f8"/></linearGradient></defs><path d="{forme(n)}" fill="url(#g)"/></svg>\n')
    ecrire(T / "scalable/places", "user-trash user-trash-full", appli(n, *APPLIS["user-trash user-trash-full"]))
    sections = ["scalable/apps:Applications", "scalable/places:Places"]
    if principal:
        for k, noms in DOSSIERS.items():
            ecrire(T / "scalable/places", noms, dossier(k))
        for noms, v in FICHIERS.items():
            ecrire(T / "scalable/mimetypes", noms, feuille(*v))
        for k, noms in LIEUX.items():
            ecrire(T / "symbolic/places", noms, trait(k), "-symbolic")
        for k in TRAITS:
            ecrire(T / "symbolic/actions", f"teraoctet-{k}", trait(k), "-symbolic")
        ecrire(T / "symbolic/actions", "teraoctet-t", '<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path d="M3.200 2.200h9.600a1.500 1.500 0 0 1 0 3H9.500v7.300a1.500 1.500 0 0 1-3 0V5.200H3.200a1.500 1.500 0 0 1 0-3z" fill="#2e3436"/></svg>\n', "-symbolic")
        sections += ["scalable/mimetypes:MimeTypes", "symbolic/places:Places", "symbolic/actions:Actions"]
    index = f"[Icon Theme]\nName={theme}\nComment=Icones de Teraoctet\nInherits={'' if principal else 'Teraoctet,'}Adwaita,hicolor\nDirectories={','.join(s.split(':')[0] for s in sections)}\n"
    for s in sections:
        d, c = s.split(":")
        index += f"\n[{d}]\nSize={16 if 'symbolic' in d else 128}\nMinSize=8\nMaxSize=512\nType=Scalable\nContext={c}\n"
    (T / "index.theme").write_text(index, encoding="utf-8")
print("icones :", sum(1 for _ in BASE.glob("Teraoctet*/**/*.svg")))

# Pour le dock et les animations : les deux couleurs de chaque icone, et son dessin sans le fond.
ICI = pathlib.Path(sys.argv[2] if len(sys.argv) > 2 else "/usr/share/teraoctet")
(ICI / "motifs").mkdir(parents=True, exist_ok=True)
couleurs = {}
for noms, (haut, bas, dessin) in APPLIS.items():
    premier = noms.split()[0]
    couleurs |= {n: [haut, bas, premier] for n in noms.split()}
    (ICI / f"motifs/{premier}.svg").write_text(f'<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 100 100"><defs>{DEFS}</defs>{dessin}</svg>\n', encoding="utf-8")
(ICI / "couleurs.json").write_text(json.dumps(couleurs), encoding="utf-8")
# Photo de profil : le logo sans coins ronds, GNOME la decoupe en cercle.
haut, bas, dessin = APPLIS[next(k for k in APPLIS if k.split()[0] == "teraoctet")]
(ICI / "profil.svg").write_text(f'<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256" viewBox="0 0 100 100"><defs>{DEFS}<linearGradient id="g" x2="0" y2="1"><stop stop-color="{haut}"/><stop offset="1" stop-color="{bas}"/></linearGradient></defs><rect width="100" height="100" fill="url(#g)"/><g transform="translate(50 50) scale(.82) translate(-50 -50)">{dessin}</g></svg>\n', encoding="utf-8")
