"""Arrete l'installation avec un message clair, la ou Calamares echoue plus loin sans dire pourquoi.

Il accepte d'installer sur une partition FAT32, exFAT ou NTFS. Ces formats ne gardent pas les liens du systeme :
la copie est incomplete, il l'ignore, et la premiere commande lancee ensuite est introuvable."""
import subprocess

import libcalamares

MAUVAIS = {"fat12", "fat16", "fat32", "vfat", "exfat", "ntfs", "hfs", "hfsplus", "udf", "iso9660"}


def francais():
    return str((libcalamares.globalstorage.value("localeConf") or {}).get("LANG", "fr")).startswith("fr")


def pretty_name():
    return "Vérification du disque" if francais() else "Checking the disk"


def avant(fr):
    for p in libcalamares.globalstorage.value("partitions") or []:
        point, format_ = p.get("mountPoint") or "", str(p.get("fs") or "").lower()
        # La partition de demarrage, elle, doit etre en FAT32 ; les disques montes a part sont libres.
        if not point or point.startswith(("/boot/efi", "/efi", "/mnt", "/media")) or format_ not in MAUVAIS:
            continue
        nom = f"{p.get('device')} ({format_.upper()})"
        if fr:
            return ("Cette partition n'est pas au bon format",
                    f"{nom} est prévue pour ranger des fichiers, pas pour un système. Rien n'y a été copié.\n\n"
                    "Relance l'installation et choisis « Effacer le disque » ou « Remplacer une partition » : le bon format est mis tout seul.\n\n"
                    "Avec « Partitionnement manuel » : modifie la partition, coche « Formater » et choisis ext4. Tout ce qu'elle contient sera effacé.")
        return ("This partition has the wrong format",
                f"{nom} is made to store files, not a system. Nothing was copied to it.\n\n"
                "Start the installation again and choose “Erase disk” or “Replace a partition”: the right format is set for you.\n\n"
                "With “Manual partitioning”: edit the partition, tick “Format” and choose ext4. Everything on it will be erased.")


def apres(fr, racine):
    noyau = subprocess.run(["dmesg"], capture_output=True, text=True, errors="replace").stdout
    illisible = "SQUASHFS error" in noyau
    if not illisible and subprocess.run(["chroot", racine, "ln", "--version"], capture_output=True).returncode == 0:
        return None
    if illisible:
        return (("La clé USB a été mal lue", "Une partie de Teraoctet n'a pas pu être copiée. Refais la clé avec le même fichier ISO, ou prends une autre clé ou une autre prise USB, puis relance l'installation.")
                if fr else ("The USB drive could not be read", "Part of Teraoctet could not be copied. Write the drive again with the same ISO file, or try another drive or another USB port, then start the installation again."))
    return (("La copie est incomplète", "Le disque choisi n'a pas gardé tous les fichiers du système. Relance l'installation avec « Effacer le disque », ou choisis un autre disque.")
            if fr else ("The copy is incomplete", "The chosen disk did not keep all the system files. Start the installation again with “Erase disk”, or choose another disk."))


def run():
    racine = libcalamares.globalstorage.value("rootMountPoint")
    return apres(francais(), racine) if racine else avant(francais())
