#!/bin/sh
# Construit l'ISO de Teraoctet. A lancer en root dans Debian trixie
# (le workflow GitHub le fait dans un conteneur Docker).
set -eu
cd "$(dirname "$0")"

# Git sous Windows perd le bit executable : on le remet.
chmod +x config/hooks/normal/*.hook.chroot

sh outils/ramene.sh
sh outils/arc.sh
sh outils/bureau.sh
# Les applis .arc viennent d'un autre conteneur (.github/workflows/build-iso.yml) : Slint demande un Rust plus recent.
test -s config/includes.chroot/usr/share/teraoctet/arc/applis/org.teraoctet.Horloge/contenu/horloge

lb clean --purge >/dev/null 2>&1 || true

# zstd : 5 % plus gros que xz, un peu plus rapide a relire (0,8 s au lieu de 1,2 pour Parametres). Les blocs de 1 Mo ont ete essayes : bureau en 42 s au lieu de 28.
O="hostname=teraoctet user-fullname=Teraoctet locales=fr_FR.UTF-8 keyboard-layouts=fr timezone=Europe/Paris"
lb config \
  --distribution trixie \
  --archive-areas "main contrib non-free non-free-firmware" \
  --debian-installer none \
  --apt-recommends false \
  --firmware-chroot true \
  --firmware-binary true \
  --iso-application "Teraoctet" \
  --iso-volume "Teraoctet" \
  --iso-publisher "Teraoctet" \
  --image-name teraoctet \
  --chroot-squashfs-compression-type zstd \
  --chroot-squashfs-compression-level 19 \
  --bootappend-live "boot=live components quiet splash loglevel=3 vt.global_cursor_default=0 noeject $O" \
  --bootappend-live-failsafe "boot=live components nomodeset vga=791 noeject teraoctet.gnome $O"

# Menu de demarrage de la cle USB a notre nom.
M=/usr/share/live/build/bootloaders
cp boot-menu.svg $M/splash.svg
grep -rlE "Live (system|Boot Menu)" $M /usr/lib/live/build | xargs sed -i "s/Live system/Teraoctet/; s/Live Boot Menu with GRUB/Teraoctet/"

# Le logo s'affiche directement. Une touche (F4) pendant les 2 premieres secondes ouvre le menu,
# avec un mode de secours pour les cartes graphiques mal reconnues.
sed -i "s/fail-safe mode/mode de secours/" $M/syslinux_common/live.cfg.in /usr/lib/live/build/binary_grub_cfg
sed -i "/^play /d; /^insmod play/d" $M/grub-pc/config.cfg
printf 'set timeout_style=hidden\nset timeout=2\nif [ -e /boot/grub/splash.png ]; then background_image /boot/grub/splash.png; fi\n' >> $M/grub-pc/config.cfg
sed -i "s/^timeout 0/timeout 20/" $M/isolinux/isolinux.cfg
sed -i "1i menu hidden\nmenu autoboot Teraoctet" $M/syslinux_common/menu.cfg
grep -q "^timeout 20" $M/isolinux/isolinux.cfg
grep -q "mode de secours" $M/syslinux_common/live.cfg.in
grep -q "mode de secours" /usr/lib/live/build/binary_grub_cfg

lb build
