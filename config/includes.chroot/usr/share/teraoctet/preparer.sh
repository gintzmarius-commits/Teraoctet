#!/bin/sh
# Fabrique les images et le plan de Logiciels. Lance pendant la construction, et par l'atelier d'essai.
set -ex
B=/etc/calamares/branding/teraoctet
T=/usr/share/teraoctet
rsvg-convert -w 256 -h 256 "$B/logo.svg" -o "$B/logo.png"
rsvg-convert "$B/panneau.svg" -o "$B/panneau.png"
rsvg-convert "$B/accueil.svg" -o "$B/accueil.png"
# Photo de profil : le logo sans ses coins ronds, pour remplir le cercle.
sed 's|<rect x="16" y="16" width="480" height="480" rx="112"|<rect width="512" height="512"|' "$B/logo.svg" | rsvg-convert -w 256 -h 256 -o "$T/profil.png"
cp --remove-destination "$T/profil.png" /etc/skel/.face

L=$T/logiciels
S=/usr/bin/gnome-software
[ -e $S.origine ] || dpkg-divert --local --rename --divert $S.origine --add $S
mkdir -p $L/plan
gresource extract $S.origine /org/gnome/Software/gs-shell.ui | python3 $L/plan.py > $L/plan/gs-shell.ui
test -s $L/plan/gs-shell.ui
dpkg-query -W -f '${Version}' gnome-software > $L/version
install -m 755 $L/lancer $S

# Outil technique sans interet dans la grille d'applications.
for f in $(grep -lE '^Name[^=]*=GNOME-GTK-T' /usr/share/applications/*.desktop); do
  cat "$f"
  grep -q '^NoDisplay=' "$f" || sed -i '/^\[Desktop Entry\]/a NoDisplay=true' "$f"
done
