#!/usr/bin/env python3
"""Traduit les phrases que Calamares affiche encore en anglais dans un systeme en francais.

Il lit un fichier de traduction Qt (.qm) dans notre dossier. L'outil qui en fabrique demande tout Qt : ces quelques octets suffisent."""
import pathlib
import struct

PHRASES = {
    ("CreatePartitionDialog", "Filesystem is prohibited for use on this mountpoint. Consider selecting a different filesystem or mountpoint."):
        "Ce format ne convient pas à un système : coche « Formater » et choisis ext4.",
}


def empreinte(texte):
    h = 0
    for o in texte.encode():
        h = (h << 4) + o
        g = h & 0xF0000000
        h = (h ^ g >> 24) & ~g
    return h or 1


def case(marque, octets):
    return struct.pack(">BI", marque, len(octets)) + octets


def qm(phrases):
    messages, places = b"", []
    for (page, source), traduction in phrases.items():
        places.append((empreinte(source), len(messages)))
        messages += case(3, traduction.encode("utf-16-be")) + case(6, source.encode()) + case(7, page.encode()) + b"\1"
    table = b"".join(struct.pack(">II", *p) for p in sorted(places))
    return bytes.fromhex("3cb86418caef9c95cd211cbf60a1bddd") + case(0x42, table) + case(0x69, messages)


if __name__ == "__main__":
    dossier = pathlib.Path("/etc/calamares/branding/teraoctet/lang")
    dossier.mkdir(exist_ok=True)
    (dossier / "calamares-teraoctet_fr.qm").write_bytes(qm(PHRASES))
