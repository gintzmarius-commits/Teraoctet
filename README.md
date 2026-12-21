# Teraoctet

Un Linux léger et beau, façon macOS, basé sur Debian 13 et GNOME.

- Thème WhiteSur (fenêtres, icônes, curseurs), dock en bas, police Inter
- Installeur graphique Calamares aux couleurs de Teraoctet
- Tourne sur PC 64 bits, anciens ou récents (4 Go de RAM conseillés)

## Construire l'ISO

L'ISO est construite automatiquement par GitHub Actions à chaque push sur `main`
(ou via l'onglet **Actions** > **Construire l'ISO** > **Run workflow**).
Comptez 30 à 60 minutes, puis téléchargez `teraoctet-iso` en bas de la page du run.

> Le dépôt doit être **public** : l'ISO (~2 Go) dépasse le quota gratuit des dépôts privés.

En local (Debian trixie, en root) : `sh ./build.sh`

## Structure

| Fichier | Rôle |
|---|---|
| `build.sh` | Options de construction (live-build) |
| `config/package-lists/teraoctet.list.chroot` | Paquets installés |
| `config/hooks/normal/0500-teraoctet.hook.chroot` | Thème, installeur, nom du système |
| `config/includes.chroot/etc/dconf/db/local.d/00-teraoctet` | Réglages GNOME par défaut (dock, thème, polices) |
| `config/includes.chroot/etc/calamares/branding/teraoctet/` | Logo et couleurs de l'installeur |
| `config/includes.chroot/usr/share/backgrounds/teraoctet/` | Fond d'écran |
