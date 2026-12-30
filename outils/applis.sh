#!/bin/sh
# Fabrique les applis .arc livrees avec Teraoctet : applis.sh, en root dans rust:1.95-trixie, apres apt-get update.
# Slint demande un Rust plus recent que celui de Debian. Le reste du systeme n'en depend pas.
# Il faut l'outil « arc » (outils/arc.sh) dans config/includes.chroot/usr/bin.
set -e
cd "$(dirname "$0")/../applis"
apt-get install -y --no-install-recommends pkg-config libfontconfig-dev libxkbcommon-dev libwayland-dev python3 librsvg2-bin

# L'image envoyee au bureau garde sa transparence (voir Cargo.toml).
V=0.4.8 SOMME=aac18da81ebbf05109ab275b157c22a653bb3c12cf884450179942f81bcbf6c3
rm -rf softbuffer softbuffer.tgz
curl -fsSL "https://static.crates.io/crates/softbuffer/softbuffer-$V.crate" -o softbuffer.tgz
echo "$SOMME  softbuffer.tgz" | sha256sum -c -
tar xzf softbuffer.tgz && mv softbuffer-$V softbuffer && rm softbuffer.tgz
B=softbuffer/src/backends/wayland/buffer.rs
[ "$(grep -c 'Format::Xrgb8888' $B)" = 2 ]
sed -i 's/Format::Xrgb8888/Format::Argb8888/' $B

[ -e Cargo.lock ] || cargo generate-lockfile # une premiere fois seulement : il se range ensuite avec le code
cargo test --release --locked
cargo build --release --locked

RACINE=$PWD/../config/includes.chroot
ARC=$RACINE/usr/bin/arc
ICONES=$(mktemp -d)
python3 "$RACINE/usr/share/teraoctet/icones.py" "$ICONES" "$ICONES/partage"
mkdir -p "$RACINE/usr/share/teraoctet/arc/applis" "$RACINE/usr/share/applications" ../sortie
for d in */fiche.toml; do
  a=${d%/*}
  champ() { sed -n "s/^$1 = \"\(.*\)\"/\1/p" "$a/fiche.toml"; }
  i=$(champ identifiant)
  # Le paquet, pas encore signe : verifie par l'outil, puis donne a son auteur.
  p=target/paquets/$a; rm -rf "$p"; mkdir -p "$p/contenu"
  cp "$a/fiche.toml" "$p/"; cp "target/release/$(champ programme)" "$p/contenu/"
  icone=$a/icone.svg; [ -e "$icone" ] || icone=$ICONES/Teraoctet/scalable/apps/$i.svg
  rsvg-convert -w 256 -h 256 "$icone" -o "$p/icone.png"
  "$ARC" cree "$p" "../sortie/$(champ nom).arc"
  case $i in org.teraoctet.*) ;; *) continue ;; esac # le modele, et les applis des autres, ne vont pas dans l'ISO
  # La meme, deja rangee dans le systeme : la confiance vient de l'ISO, comme pour tout le reste de /usr.
  r=$RACINE/usr/share/teraoctet/arc/applis/$i; rm -rf "$r"; cp -r "$p" "$r"
  l=$(sed -n 's/^permissions = //p' "$a/fiche.toml")
  printf 'cle = ""\ndemandees = %s\naccordees = %s\n' "$l" "$l" > "$r/installee.toml"
  printf '[Desktop Entry]\nType=Application\nVersion=1.0\nName=%s\nComment=%s\nIcon=%s\nExec=/usr/bin/arc ouvre %s\nTerminal=false\nStartupNotify=true\n' \
    "$(champ nom)" "$(champ resume)" "$i" "$i" > "$RACINE/usr/share/applications/$i.desktop"
done
ls -l ../sortie target/release/horloge
sh ../outils/licences.sh applis .
