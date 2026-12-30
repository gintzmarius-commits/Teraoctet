#!/bin/sh
# Fabrique l'outil « arc » pour l'ISO. A lancer en root dans Debian trixie, apres apt-get update.
# arc.exe, qui sert a signer ses applis sous Windows, est fabrique par .github/workflows/arc.yml.
set -e
cd "$(dirname "$0")/../arc"
apt-get install -y --no-install-recommends cargo gcc libc6-dev ca-certificates
cargo build --release --locked
mkdir -p ../config/includes.chroot/usr/bin
cp target/release/arc ../config/includes.chroot/usr/bin/arc
sh ../outils/licences.sh arc .
