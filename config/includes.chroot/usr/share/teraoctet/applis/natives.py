"""Les applis .arc, faites pour Teraoctet. Tout passe par l'outil « arc », qui verifie, installe et enleve."""
import os
import subprocess
import tomllib

LANCEURS = os.path.join(os.environ.get("XDG_DATA_HOME") or os.path.expanduser("~/.local/share"), "applications")


class Souci(Exception):
    """Un refus de l'outil, deja ecrit pour l'ecran."""


def _arc(*args):
    r = subprocess.run(["/usr/bin/arc", *args], capture_output=True, text=True, stdin=subprocess.DEVNULL)
    if r.returncode:
        raise Souci(r.stderr.strip())
    return r.stdout


def installees():
    return {"arc:" + a["identifiant"]: a for a in tomllib.loads(_arc("installees")).get("appli", [])}


def examine(chemin):
    """Un fichier avant de l'installer. Un fichier modifie, sans signature ou dangereux est refuse ici."""
    a = tomllib.loads(_arc("examine", chemin))
    return a | {"cle": "arc:" + a["identifiant"], "chemin": chemin, "icone": bytes.fromhex(a["icone"])}


def pose(a, permissions):
    """L'accord ne vaut que pour le fichier montre a l'ecran : s'il a change depuis, « arc » refuse."""
    _arc("installe", a["chemin"], "--accord", a["sceau"], *permissions)


def retire(ident):
    _arc("desinstalle", ident)


def lanceur(cle):
    nom = cle.removeprefix("arc:") + ".desktop"
    ici = os.path.join(LANCEURS, nom)
    return ici if os.path.exists(ici) else "/usr/share/applications/" + nom
