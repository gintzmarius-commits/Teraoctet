#!/bin/sh
# Fabrique le bureau de la 5.0 pour l'ISO. A lancer en root dans Debian trixie, apres apt-get update.
set -e
cd "$(dirname "$0")/../bureau"
apt-get install -y --no-install-recommends cargo gcc libc6-dev ca-certificates pkg-config libxkbcommon-dev libwayland-dev libudev-dev libinput-dev libgbm-dev libdrm-dev libseat-dev libsystemd-dev libpam0g-dev
cargo test --release --locked
cargo build --release --locked
mkdir -p ../config/includes.chroot/usr/bin
cp target/release/teraoctet-bureau ../config/includes.chroot/usr/bin/teraoctet-bureau
