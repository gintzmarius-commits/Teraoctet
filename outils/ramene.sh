#!/bin/sh
# Fabrique ramene.exe, a lancer en root avant de construire l'ISO (Debian ou Ubuntu).
set -e
cd "$(dirname "$0")"
apt-get install -y --no-install-recommends gcc-mingw-w64-x86-64-win32
x86_64-w64-mingw32-gcc-win32 -Os -s -mwindows -Wall -o ../config/includes.chroot/usr/share/teraoctet/applis/ramene.exe ramene.c
