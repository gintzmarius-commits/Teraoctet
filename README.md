# Teraoctet

Un Linux léger et beau, basé sur Debian 13 et GNOME, avec son propre bureau.

- **Bureau** : dock en verre qui s'efface en plein écran, panneau des applis, toutes les fenêtres d'un geste, animations à ressorts entre l'icône et la fenêtre
- **Fenêtres** blanches (ou noires), coins ronds, boutons rouge, jaune et vert en haut à gauche partout
- **Applis maison** : Boutique (Flathub et fichiers `.deb`), Paramètres, Photos
- **Installeur** Calamares avec ses propres pages
- Tourne sur PC 64 bits, anciens ou récents (4 Go de RAM conseillés) ; sur un vieux PC le dock se passe de flou

## Construire l'ISO

L'ISO est construite automatiquement par GitHub Actions à chaque push sur `main` ou `4.3`
(ou via l'onglet **Actions** > **Construire l'ISO** > **Run workflow**).
Comptez 30 à 60 minutes, puis téléchargez `teraoctet-iso` en bas de la page du run.

> Le dépôt doit être **public** : l'ISO (~2 Go) dépasse le quota gratuit des dépôts privés.

En local (Debian trixie, en root) : `sh ./build.sh`

Chaque construction est ensuite essayée dans une machine virtuelle (`tests/`) : photos du bureau, installation, démarrage BIOS et UEFI, Boutique,
fonctions essentielles (accents, Wi-Fi, son, impression, veille, deux écrans) et consommation. Les chiffres de chaque version sont dans [MESURES.md](MESURES.md).

Un push sur `atelier` greffe les fichiers sur la dernière ISO et la photographie, sans tout reconstruire (`tests/atelier.py`).

## Structure

Tout ce qui finit dans le système est sous `config/includes.chroot/`.

| Fichier | Rôle |
|---|---|
| `build.sh` | Options de construction (live-build) |
| `config/package-lists/teraoctet.list.chroot` | Paquets installés ; `build.sh` refuse les paquets « recommandés », donc tout est écrit là |
| `config/hooks/normal/0500-teraoctet.hook.chroot` | Démarrage, Flathub, nom du système |
| `usr/share/teraoctet/preparer.sh` | Fabrique icônes, images et styles, règle l'installeur |
| `usr/share/teraoctet/icones.py` | Dessine toutes les icônes |
| `usr/share/teraoctet/interface.css` | Style des fenêtres GTK 4 (`usr/share/themes/Teraoctet` pour GTK 3) |
| `usr/share/teraoctet/applis/` | Boutique, Paramètres, Photos |
| `usr/share/gnome-shell/extensions/teraoctet@teraoctet/` | Dock, panneau des applis, barre, animations ; `feuille.css` pour les couleurs |
| `usr/share/glib-2.0/schemas/org.teraoctet.gschema.xml` | Réglages propres à Teraoctet |
| `etc/dconf/db/local.d/00-teraoctet` | Réglages par défaut du bureau |
| `etc/calamares/branding/teraoctet/` | Pages de l'installeur |
| `etc/systemd/zram-generator.conf.d/`, `etc/sysctl.d/90-teraoctet.conf`, `etc/tmpfiles.d/` | RAM compressée et réglages de la mémoire |
| `usr/libexec/teraoctet-memoire` | Quand la RAM est pleine, ferme l'appli la plus lourde avant que le PC se bloque (earlyoom) |

La police Figtree est sous licence SIL OFL 1.1 (`usr/share/fonts/truetype/figtree/OFL.txt`).
