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
  --bootappend-live "boot=live components quiet locales=fr_FR.UTF-8 keyboard-layouts=fr"

lb build
