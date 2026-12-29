#!/bin/sh
# Fabrique l'outil « arc » pour l'ISO. Avec « windows », fabrique aussi arc.exe, qui sert a signer ses applis sous Windows.
# A lancer en root dans Debian trixie, apres apt-get update.
set -e
cd "$(dirname "$0")/../arc"
apt-get install -y --no-install-recommends cargo gcc libc6-dev ca-certificates
cargo build --release --locked
mkdir -p ../config/includes.chroot/usr/bin
cp target/release/arc ../config/includes.chroot/usr/bin/arc
if [ "$1" = windows ]; then
    apt-get install -y --no-install-recommends libstd-rust-dev-windows gcc-mingw-w64-x86-64-posix
    export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc-posix CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc-posix
    cargo build --release --locked --target x86_64-pc-windows-gnu
fi
