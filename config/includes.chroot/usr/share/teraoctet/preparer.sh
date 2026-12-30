#!/bin/sh
# Fabrique tout ce qui se calcule : icones, images, styles, raccourcis, reglages.
# Lance pendant la construction de l'ISO, et par l'atelier d'essai : on peut le relancer sans risque.
set -ex
B=/etc/calamares/branding/teraoctet
T=/usr/share/teraoctet
I=/usr/share/icons/Teraoctet/scalable/apps
W=/usr/share/backgrounds/teraoctet

# --- Icones ---
fc-cache -f
python3 $T/icones.py
python3 $T/sonnerie.py
for t in Teraoctet Teraoctet-ronde Teraoctet-carree; do gtk-update-icon-cache -q -f /usr/share/icons/$t; done
cp --remove-destination $I/teraoctet.svg "$B/logo.svg"
install -D -m 644 $I/teraoctet.svg /usr/share/icons/hicolor/scalable/apps/teraoctet.svg

# --- Images de l'installeur et de la connexion ---
rsvg-convert -w 256 -h 256 $I/teraoctet.svg -o "$B/logo.png"
for v in fichiers=org.gnome.Nautilus boutique=org.teraoctet.Boutique parametres=org.teraoctet.Parametres; do
  rsvg-convert -w 256 -h 256 "$I/${v#*=}.svg" -o "$B/vignette-${v%%=*}.png"
done
rsvg-convert -w 256 -h 256 $T/profil.svg -o $T/profil.png
cp --remove-destination $T/profil.png /etc/skel/.face
rsvg-convert -h 72 $I/teraoctet.svg -o $T/logo-connexion.png
# Le menu de demarrage ne lit pas toutes les photos JPEG : une copie en PNG.
echo '<svg xmlns="http://www.w3.org/2000/svg" width="1920" height="1200"><image href="connexion.jpg" width="1920" height="1200"/></svg>' > $W/cadre.svg
rsvg-convert $W/cadre.svg -o $W/connexion.png
rm $W/cadre.svg

# --- Style du bureau, clair et sombre ---
S=/usr/share/gnome-shell/extensions/teraoctet@teraoctet
couleurs() { # fichier nom=couleur...
  f=$1; shift; e=
  for c; do e="$e;s/@${c%%=*}@/${c#*=}/g"; done
  sed "$e" $S/feuille.css > "$f"
  ! grep -n '@[a-z0-9]*@' "$f"
}
couleurs $S/stylesheet-light.css blanc=#ffffff encre=#10182a encre2=#566178 creux=#f3f5f9 creux2=#e7ebf3 ligne=#e9edf3 puce=#dde3ee 'fil=rgba(11,27,64,0.07)' choix=#e6efff choixt=#0d4fce temoin=#1a2540 'socle=rgba(26,37,64,0.13)'
couleurs $S/stylesheet-dark.css blanc=#1d1d20 encre=#f2f4f8 encre2=#a3abba creux=#29292e creux2=#36363c ligne=#303036 puce=#3d3d45 'fil=rgba(255,255,255,0.09)' choix=#1f3560 choixt=#a9c8ff temoin=#ffffff 'socle=rgba(255,255,255,0.14)'
glib-compile-schemas /usr/share/glib-2.0/schemas
# Les applis Flathub ne voient pas les themes du systeme : elles lisent ceux du dossier personnel.
mkdir -p /etc/skel/.themes
cp -r /usr/share/themes/Teraoctet /usr/share/themes/Teraoctet-sombre /etc/skel/.themes/

# --- Applis de Teraoctet, et noms simples pour les autres ---
for a in boutique parametres photos; do
  printf '#!/bin/sh\nexec python3 /usr/share/teraoctet/applis/%s.py "$@"\n' $a > /usr/bin/teraoctet-$a
  chmod 755 /usr/bin/teraoctet-$a
done
printf '#!/bin/sh\nexec /usr/bin/python3 -I /usr/share/teraoctet/applis/externe.py ouvre "$@"\n' > /usr/bin/teraoctet-externe
chmod 755 /usr/bin/teraoctet-externe
python3 -m compileall -q $T/applis
update-mime-database /usr/share/mime
python3 $T/raccourcis.py
update-desktop-database -q /usr/share/applications || true

# --- Installeur : nos pages a la place de celles de Debian ---
sed -i 's/^branding:.*/branding: teraoctet/; s/^\( *- \)\(welcome\|locale\|keyboard\|users\|summary\|finished\)$/\1\2q/' /etc/calamares/settings.conf
grep -q '^branding: teraoctet' /etc/calamares/settings.conf
test "$(grep -c '^ *- [a-z]*q$' /etc/calamares/settings.conf)" = 9
# Un controle avant la copie, et un apres.
grep -q teraoctet-disque /etc/calamares/settings.conf || sed -i 's/^\( *- \)mount$/\1teraoctet-disque\n&/; s/^\( *- \)unpackfs$/&\n\1teraoctet-disque/' /etc/calamares/settings.conf
test "$(grep -c teraoctet-disque /etc/calamares/settings.conf)" = 2
python3 $T/icones-installeur.py
python3 $T/phrases-installeur.py
sed -i 's|^pkexec calamares$|. /usr/share/teraoctet/installeur.sh|' /usr/bin/calamares-install-debian
grep -q teraoctet/installeur.sh /usr/bin/calamares-install-debian

python3 $T/claviers.py
# Ce lanceur pose une icone inutile dans un dossier "Desktop", en double de "Bureau".
rm -f /etc/xdg/autostart/calamares-desktop-icon.desktop
# systemd lancerait le lecteur d'ecran sans regarder s'il est allume (60 Mo) : notre bureau s'en charge (reglages.rs).
grep -q '^NotShowIn=Teraoctet' /etc/xdg/autostart/orca-autostart.desktop || echo 'NotShowIn=Teraoctet;' >> /etc/xdg/autostart/orca-autostart.desktop
cp "$B/logo.png" /usr/share/pixmaps/install-debian.png

# --- Ecran de connexion ---
G=/etc/gdm3/greeter.dconf-defaults
sed -i '/^# Teraoctet$/,$d' $G
cat >> $G <<'F'
# Teraoctet
[org/gnome/shell]
enabled-extensions=['teraoctet@teraoctet']
[org/gnome/login-screen]
logo='/usr/share/teraoctet/logo-connexion.png'
[org/gnome/desktop/interface]
cursor-theme='WhiteSur-cursors'
icon-theme='Teraoctet'
font-name='Figtree 11'
F
ln -sf /run/teraoctet-ecran.xml /etc/xdg/monitors.xml
chmod 755 /usr/libexec/teraoctet-lance-direct /usr/libexec/teraoctet-graphismes /usr/libexec/teraoctet-ecran /usr/libexec/teraoctet-applis /usr/libexec/teraoctet-heure /usr/libexec/teraoctet-fenetres /usr/libexec/teraoctet-manettes /usr/libexec/teraoctet-externe /usr/libexec/teraoctet-memoire /usr/lib/live/config/9990-teraoctet-trousseau /etc/NetworkManager/dispatcher.d/50-teraoctet-heure
rm -f /etc/dconf/db/local.d/50-leger
dconf update
