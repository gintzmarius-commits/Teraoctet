#!/bin/sh
# Fabrique le bureau de la 5.0 pour l'ISO. A lancer en root dans Debian trixie, apres apt-get update.
set -e
cd "$(dirname "$0")/../bureau"
apt-get install -y --no-install-recommends cargo gcc libc6-dev ca-certificates pkg-config libxkbcommon-dev libwayland-dev libudev-dev libinput-dev libgbm-dev libdrm-dev libseat-dev libsystemd-dev libpam0g-dev \
  git clang libxcb1-dev libxcb-cursor-dev
cargo test --release --locked
cargo build --release --locked
mkdir -p ../config/includes.chroot/usr/bin
cp target/release/teraoctet-bureau ../config/includes.chroot/usr/bin/teraoctet-bureau

# Le pont des applis X11 (xwayland-satellite, licence MPL-2.0), avec notre barre de titre et notre police.
VERSION=v0.8.1 COMMIT=536bd32efc935bf876d6de385ec18a1b715c9358
rm -rf target/pont
git -c advice.detachedHead=false clone -q --depth 1 -b $VERSION https://github.com/Supreeeme/xwayland-satellite target/pont
[ "$(git -C target/pont rev-parse HEAD)" = $COMMIT ]
git -C target/pont apply ../../x11/teraoctet.patch
cp ../config/includes.chroot/usr/share/fonts/truetype/figtree/Figtree-SemiBold.ttf target/pont/OpenSans-Regular.ttf
CARGO_TARGET_DIR="$PWD/target/pont-fait" cargo build --release --locked --manifest-path target/pont/Cargo.toml
mkdir -p ../config/includes.chroot/usr/libexec
cp target/pont-fait/release/xwayland-satellite ../config/includes.chroot/usr/libexec/xwayland-satellite
sh ../outils/licences.sh bureau . target/pont
