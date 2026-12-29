# Lu par calamares-install-debian, a la place de "pkexec calamares".
# GNOME ouvre tout seul les cles et disques USB. L'installeur les croit alors occupes et n'y propose plus "Effacer le disque".
gsettings set org.gnome.desktop.media-handling automount false
findmnt -rno SOURCE,TARGET | grep -E ' (/run)?/media/' | cut -d' ' -f1 | sort -u | while read -r p; do udisksctl unmount --no-user-interaction -b "$p"; done
# Ses messages d'erreur n'ont pas de fenetre parente : le style doit venir de la commande.
pkexec calamares -stylesheet=/etc/calamares/branding/teraoctet/stylesheet.qss
gsettings reset org.gnome.desktop.media-handling automount
