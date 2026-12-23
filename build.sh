#!/bin/sh
# Construit l'ISO de Teraoctet. A lancer en root dans Debian trixie
# (le workflow GitHub le fait dans un conteneur Docker).
set -eu
cd "$(dirname "$0")"

# Git sous Windows perd le bit executable : on le remet.
chmod +x config/hooks/normal/*.hook.chroot

lb clean --purge >/dev/null 2>&1 || true

lb config \
  --distribution trixie \
  --archive-areas "main contrib non-free non-free-firmware" \
  --debian-installer none \
  --firmware-chroot true \
  --firmware-binary true \
  --iso-application "Teraoctet" \
  --iso-volume "Teraoctet" \
  --iso-publisher "Teraoctet" \
  --image-name teraoctet \
  --bootappend-live "boot=live components quiet splash hostname=teraoctet user-fullname=Teraoctet locales=fr_FR.UTF-8 keyboard-layouts=fr"

# Menu de demarrage de la cle USB a notre nom.
M=/usr/share/live/build/bootloaders
cp boot-menu.svg $M/splash.svg
grep -rlE "Live (system|Boot Menu)" $M /usr/lib/live/build | xargs sed -i "s/Live system/Teraoctet/; s/Live Boot Menu with GRUB/Teraoctet/"

lb build
