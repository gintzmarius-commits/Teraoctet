#!/usr/bin/env python3
"""Remplace les icones de la page des disques de l'installeur.

Calamares les garde dans sa bibliotheque et ne propose aucun reglage : chaque dessin y est une case
« longueur (4 octets), dessin compresse ou non ». On remet le notre a la meme place, il doit donc etre plus petit."""
import math
import pathlib
import re
import struct
import subprocess


def forme(n=3.3, a=50, c=50):  # la meme que icones.py
    p = []
    for i in range(72):
        t = i / 72 * 2 * math.pi
        p.append(" ".join(f"{c + a * math.copysign(abs(v) ** (2 / n), v):.1f}" for v in (math.cos(t), math.sin(t))))
    return "M" + "L".join(p) + "Z"


def st(d, c, w):
    return f'<path d="{d}" fill="none" stroke="{c}" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round"/>'


DISQUE = ('<path d="M33 24h34q5 0 6.500 5l7 27H19.500l7-27q1.500-5 6.500-5z" fill="#fff" fill-opacity=".62"/>'
          '<path d="M19 53h62v16q0 8-8 8H27q-8 0-8-8z" fill="#fff"/>')
GRIS, BLEU = ("#8d99ad", "#5b677b"), ("#4cb4ff", "#0b57e6")

# Nom inscrit dans le dessin d'origine : couleurs du fond, notre dessin.
ICONES = {
    "reinstall": (("#ff7a6b", "#ea3b34"), DISQUE + st("M31 65h16", "#ea3b34", 5) + '<circle cx="67" cy="65" r="4" fill="#ea3b34"/>'),
    "replace": (BLEU, '<rect x="18" y="33" width="64" height="34" rx="11" fill="#fff" fill-opacity=".4"/><rect x="42" y="25" width="40" height="50" rx="11" fill="#fff"/>' + st("M62 38v22M53.500 52l8.500 8.500 8.500-8.500", BLEU[1], 5.4)),
    "resize": (("#34d3b0", "#0f9f8c"), '<rect x="18" y="28" width="29" height="44" rx="10" fill="#fff" fill-opacity=".55"/><rect x="53" y="28" width="29" height="44" rx="10" fill="#fff"/>' + st("M67.500 42v16M59.500 50h16", "#0f9f8c", 5.4)),
    "DSE": (GRIS, st("M22 36h30M74 36h4M22 64h6M50 64h28", "#fff", 6.5) + '<g fill="none" stroke="#fff" stroke-width="6.5"><circle cx="63" cy="36" r="9"/><circle cx="39" cy="64" r="9"/></g>'),
    "kr_diskusage": (GRIS, '<g fill="#fff"><rect x="22" y="25" width="56" height="14" rx="6"/><rect x="22" y="43" width="56" height="14" rx="6" fill-opacity=".7"/><rect x="22" y="61" width="56" height="14" rx="6" fill-opacity=".45"/></g>'),
    "Harddrive": (BLEU, DISQUE + st("M31 65h16", BLEU[1], 5) + f'<circle cx="67" cy="65" r="4" fill="{BLEU[1]}"/>'),
    "partition": (BLEU, '<rect x="18" y="32" width="64" height="36" rx="11" fill="#fff" fill-opacity=".45"/><path d="M29 32h22v36H29q-11 0-11-11V43q0-11 11-11z" fill="#fff"/>'),
    "run-build": (GRIS, st("M50 24v24M35 33a24 24 0 1 0 30 0", "#fff", 7)),
}


def dessin(couleurs, traits):
    haut, bas = couleurs
    return ('<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1">'
            f'<stop offset="0" stop-color="{haut}"/><stop offset="1" stop-color="{bas}"/></linearGradient></defs><path d="{forme()}" fill="url(#g)"/>{traits}</svg>').encode()


def zstd(*options, entree):
    return subprocess.run(["zstd", "-q", "-c", *options], input=entree, capture_output=True, check=True).stdout


if __name__ == "__main__":
    fichier, = pathlib.Path("/usr/lib/x86_64-linux-gnu").glob("libcalamaresui.so.*.*.*")
    octets, faites = bytearray(fichier.read_bytes()), set()
    for debut in (b"\x28\xb5\x2f\xfd", b"<?xml"):  # compressee, ou telle quelle
        i = 0
        while (i := octets.find(debut, i + 1)) > 0:
            place, = struct.unpack(">I", octets[i - 4:i])
            if place > 100_000:
                continue
            case, serre = bytes(octets[i:i + place]), debut != b"<?xml"
            nom = re.search(rb'docname="([A-Za-z_-]+)\.svg"', zstd("-d", entree=case) if serre else case)
            nom = nom and nom[1].decode()
            if nom in ICONES:
                neuf = dessin(*ICONES[nom])
                # Qt lit la taille dans l'en-tete : sans elle, il n'affiche rien.
                neuf = zstd("-19", f"--stream-size={len(neuf)}", entree=neuf) if serre else neuf
                assert len(neuf) <= place, f"{nom} : {len(neuf)} octets pour {place}"
                octets[i - 4:i + len(neuf)] = struct.pack(">I", len(neuf)) + neuf
                faites.add(nom)
    # Deuxieme passage (atelier d'essai) : nos dessins n'ont plus de nom, il n'y a rien a refaire.
    print("Icones de l'installeur :", ", ".join(sorted(faites)) or "deja en place")
    assert not faites or faites == set(ICONES), f"introuvables : {set(ICONES) - faites}"
    if faites:
        neuf = fichier.with_suffix(".neuf")
        neuf.write_bytes(octets)
        neuf.chmod(0o644)
        neuf.replace(fichier)
