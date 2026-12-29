#!/bin/sh
# Dans un conteneur Debian trixie avec Rust : /src = ce dossier, /sortie = les programmes. Un echec n'arrete pas les autres.
apt-get update -qq
apt-get install -y -qq --no-install-recommends clang pkg-config git libadwaita-1-dev qt6-declarative-dev libudev-dev libgbm-dev libxkbcommon-dev libegl1-mesa-dev libwayland-dev libinput-dev libdbus-1-dev libsystemd-dev libseat-dev libpipewire-0.3-dev libpango1.0-dev libdisplay-info-dev libpixman-1-dev libfontconfig-dev > /tmp/apt 2>&1 || tail -5 /tmp/apt
cp -r /src /tmp/src; cd /tmp/src || exit 1
cc -Os -s gtk.c -o /sortie/gtk-c $(pkg-config --cflags --libs libadwaita-1) || echo "RATE gtk-c"
g++ -Os -s -fPIC qt/main.cpp -o /sortie/qt $(pkg-config --cflags --libs Qt6Qml Qt6Gui) || echo "RATE qt"
cp gtk.py /sortie/
for x in slint iced; do (cd $x && cargo build -q --release && cp target/release/banc-$x /sortie/$x) || echo "RATE $x"; done
git clone -q --depth 1 -b v26.04 https://github.com/niri-wm/niri /tmp/niri && (cd /tmp/niri && cargo build -q --release && strip -o /sortie/niri target/release/niri) || echo "RATE niri"
git clone -q --depth 1 -b v0.7.1 https://github.com/Smithay/smithay /tmp/smithay && (cd /tmp/smithay/smallvil && cargo build -q --release && strip -o /sortie/smallvil "$(find /tmp/smithay -path '*release/smallvil' -type f | head -1)") || echo "RATE smallvil"
ls -l /sortie
