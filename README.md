# Teraoctet

Un Linux léger et beau, basé sur Debian 13 et GNOME, avec son propre bureau.

- **Bureau** : dock en verre qui s'efface en plein écran, panneau des applis, toutes les fenêtres d'un geste, animations à ressorts entre l'icône et la fenêtre
- **Fenêtres** blanches (ou noires), coins ronds, boutons rouge, jaune et vert en haut à gauche partout
- **Applis maison** : Boutique (tout Flathub), Paramètres, Photos
- **Zone externe** : un `.deb`, un `.AppImage`, une appli Windows (`.exe`, `.msi`) ou Android (`.apk`) s'installe d'un double-clic, à part, sans toucher au système
- **Installeur** Calamares avec ses propres pages
- Tourne sur PC 64 bits, anciens ou récents (4 Go de RAM conseillés) ; sur un vieux PC le dock se passe de flou

## Construire l'ISO

L'ISO est construite automatiquement par GitHub Actions à chaque push sur `main` ou sur une branche de version (`4.4`…)
(ou via l'onglet **Actions** > **Construire l'ISO** > **Run workflow**).
Comptez 30 à 60 minutes, puis téléchargez `teraoctet-iso` en bas de la page du run.

> Le dépôt doit être **public** : l'ISO (~2 Go) dépasse le quota gratuit des dépôts privés.

En local (Debian trixie, en root) : `sh ./build.sh`

Chaque construction est ensuite essayée dans une machine virtuelle (`tests/`) : photos du bureau, installation, démarrage BIOS et UEFI, Boutique,
fonctions essentielles (accents, Wi-Fi, son, impression, veille, deux écrans), zone externe, applis Windows et Android, enclos des applis `.arc`, consommation. Les chiffres de chaque version sont dans [MESURES.md](MESURES.md).

Un push sur `atelier` greffe les fichiers sur la dernière ISO et la photographie, sans tout reconstruire (`tests/atelier.py`).

## Zone externe

| | `.deb` | `.AppImage` |
|---|---|---|
| Où va l'appli | dans un petit Debian à part (`/var/lib/teraoctet/externe`), téléchargé la première fois | dans le dossier personnel |
| Mot de passe | oui, à l'installation | non |
| Mises à jour | chaque jour, si l'éditeur en propose | à la main, avec le nouveau fichier |

L'appli tourne dans un enclos (`bubblewrap`, l'outil de Flatpak) créé à son ouverture et supprimé à sa fermeture : rien ne reste en route.
Elle voit les documents, les images, Internet, le son, la caméra et la carte graphique. Elle ne voit ni les fichiers cachés (mots de passe, profil de Firefox), ni les services du système.

Limites connues :

- les pilotes et les services système ne peuvent pas marcher dans la zone ; la Boutique le dit et propose, pour un pilote, de l'installer dans le système ;
- les applis de la zone s'affichent par X11 : l'une peut observer le clavier et l'écran des autres applis X11 ouvertes en même temps ;
- une appli ne peut écrire directement que dans les dossiers visibles ; un fichier posé à la racine du dossier personnel y arrive quand on la ferme.

## Applis Windows et Android

Rien n'est dans l'ISO : Wine ou Android se télécharge avec la première appli et s'en va avec la dernière.

| | Windows (`.exe`, `.msi`) | Android (`.apk`) |
|---|---|---|
| Ce qui la fait marcher | Wine, pris sur Flathub | Waydroid, pris chez Debian, et un Android 13 libre, sans Google |
| Où va l'appli | un faux disque C: par appli | un seul Android, partagé par toutes les applis Android |
| Ce qu'elle voit | Documents, Images, Musique, Vidéos, Téléchargements, Bureau, Internet, le son | Internet, le son et le micro ; ni les documents, ni les photos |
| Quand elle est fermée | rien ne tourne | Android s'éteint avec sa dernière fenêtre |
| Désinstaller | son disque C: va dans la corbeille | l'appli et ses données sont effacées |

La Boutique lit le fichier avant de l'installer et prévient quand ça ne peut pas marcher : pilote Windows, programme d'avant Windows 95, processeur différent,
appli Android faite seulement pour les téléphones, livrée en plusieurs morceaux ou pour un Android plus récent.
Elle prévient aussi quand une appli contient un anti-triche, ou dépend des services de Google. Aucune de ces protections n'est contournée.

## Applis natives (`.arc`)

Un seul fichier signé, avec une fiche, une icône et un programme compilé. L'outil `arc` le vérifie, demande chaque permission, l'installe sans mot de passe et l'ouvre dans un enclos.
Un double-clic ouvre la Boutique, qui montre l'auteur et les permissions. L'Horloge de Teraoctet est une appli `.arc`.
Le format, l'enclos et ses limites : [arc/FORMAT.md](arc/FORMAT.md). Faire la sienne : [applis/GUIDE.md](applis/GUIDE.md).

La clé secrète qui signe les applis n'est jamais dans ce dépôt.

## Structure

Tout ce qui finit dans le système est sous `config/includes.chroot/`.

| Fichier | Rôle |
|---|---|
| `build.sh` | Options de construction (live-build) |
| `arc/` | L'outil `arc` : fabrique, signe, vérifie, installe et ouvre les applis natives `.arc` ([le format](arc/FORMAT.md)) |
| `applis/` | Les applis `.arc` livrées avec Teraoctet, leur bibliothèque commune et un modèle à copier ([le guide](applis/GUIDE.md)) |
| `outils/ramene.c` | Petit programme Windows, compilé pendant la construction : ramène à l'écran la fenêtre d'un installeur `.msi` que Wine a rangée dehors |
| `config/package-lists/teraoctet.list.chroot` | Paquets installés ; `build.sh` refuse les paquets « recommandés », donc tout est écrit là |
| `config/hooks/normal/0500-teraoctet.hook.chroot` | Démarrage, Flathub, nom du système |
| `usr/share/teraoctet/preparer.sh` | Fabrique icônes, images et styles, règle l'installeur |
| `usr/share/teraoctet/icones.py` | Dessine toutes les icônes |
| `usr/share/teraoctet/interface.css` | Style des fenêtres GTK 4 (`usr/share/themes/Teraoctet` pour GTK 3) |
| `usr/share/teraoctet/applis/` | Boutique, Paramètres, Photos ; `externe.py`, `windows.py`, `android.py` : les applis qui ne viennent pas de Flathub |
| `usr/share/gnome-shell/extensions/teraoctet@teraoctet/` | Dock, panneau des applis, barre, animations ; `feuille.css` pour les couleurs |
| `usr/share/glib-2.0/schemas/org.teraoctet.gschema.xml` | Réglages propres à Teraoctet |
| `etc/dconf/db/local.d/00-teraoctet` | Réglages par défaut du bureau |
| `etc/calamares/branding/teraoctet/` | Pages de l'installeur |
| `etc/systemd/zram-generator.conf.d/`, `etc/sysctl.d/90-teraoctet.conf` | RAM compressée et réglages de la mémoire |
| `usr/libexec/teraoctet-memoire` | Quand la RAM est pleine, ferme l'appli la plus lourde avant que le PC se bloque (earlyoom) |

La police Figtree est sous licence SIL OFL 1.1 (`usr/share/fonts/truetype/figtree/OFL.txt`). Les licences des briques contenues dans nos programmes sont réunies par `outils/licences.sh` dans `/usr/share/doc/teraoctet/`.
