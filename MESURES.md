# Mesures de Teraoctet

Machine virtuelle : 8 Go de RAM, 4 cœurs, sans carte graphique. Relevé 2 minutes après l'ouverture du bureau.
Chaque chiffre est le milieu de 3 démarrages du système **installé**. Pour refaire les mesures : `tests/mesures.py`.

« Essai allégé » n'est pas une version : c'est la 4.2 installée, dont on a retiré les paquets inutiles, pour savoir ce que ça rapporte.

## Avant / après

| Au repos | 4.2 | Essai allégé |
|---|---|---|
| RAM utilisée | 973 Mo | 804 Mo |
| Programmes en route | 91 | 70 |
| Services en route (système + session) | 66 | 56 |
| Paquets installés | 1409 | 1137 |
| Place sur le disque | 4637 Mo | 3885 Mo |
| Démarrage jusqu'à l'écran de connexion * | 5,9 s | 6,6 s |
| Du mot de passe au bureau * | 2,3 s | 2,9 s |
| Taille de l'ISO | 1810 Mo | pas construite |
| RAM utilisée depuis la clé USB | 998 Mo | non mesurée |

\* Le serveur de test change d'une fois à l'autre : la même 4.2 a donné 5,9 s un jour et 7,9 s un autre. Un écart de moins de 2 secondes ne prouve rien.
`systemd-analyze` annonce 24,5 s, parce qu'il compte notre vérification de l'heure, qui continue en arrière-plan sans rien ralentir.

| Beaucoup d'applis (4.2) | |
|---|---|
| RAM utilisée avec 9 applis et 8 onglets | 2965 Mo |
| Réponse du bureau pendant les ouvertures | 1 ms en général, 128 ms au pire |

| RAM pleine (4.2) : on ajoute des applis fictives de 300 Mo | Stockage soudé (eMMC) | Vieux disque dur |
|---|---|---|
| Applis fictives avant le premier blocage de plus de 5 s | 41 | 16 |
| Plus long blocage du bureau | 20 s | plus de 3 min 30, jusqu'à la fin de l'essai |
| Applis perdues | Firefox | aucune, mais le PC est inutilisable |

Les deux stockages sont imités en ralentissant le disque de la machine virtuelle (4000 et 120 accès par seconde).

## Les 20 programmes les plus gourmands (4.2)

| | Programme | RAM | Rôle |
|---|---|---|---|
| 1 | gnome-shell | 315,2 Mo | le bureau (dock, barre, fenêtres, animations) |
| 2 | mutter-x11-fram | 45,9 Mo | cadres des anciennes applis X11 |
| 3 | evolution-alarm | 26,4 Mo | alarmes de l'agenda |
| 4 | gsd-xsettings | 26,2 Mo | réglages des anciennes applis X11 |
| 5 | Xwayland | 25,5 Mo | compatibilité avec les anciennes applis X11 |
| 6 | unattended-upgr | 19,5 Mo | attend l'extinction du PC pour protéger une mise à jour |
| 7 | evolution-sourc | 18 Mo | comptes de l'agenda et des contacts |
| 8 | xdg-desktop-por | 14,9 Mo | fenêtres « ouvrir un fichier » des applis |
| 9 | ibus-extension- | 14,5 Mo | clavier pour le chinois, le japonais… |
| 10 | systemd-journal | 12,7 Mo | journal du système |
| 11 | localsearch-3 | 12,2 Mo | recherche de fichiers |
| 12 | evolution-addre | 10,1 Mo | contacts |
| 13 | gjs | 9,7 Mo | économiseur d'écran et notifications |
| 14 | gjs | 9,6 Mo | économiseur d'écran et notifications |
| 15 | python3 | 9 Mo | notre outil de mesure |
| 16 | evolution-calen | 8,4 Mo | calendriers |
| 17 | NetworkManager | 8 Mo | réseau |
| 18 | gnome-shell-cal | 6,8 Mo | événements dans l'horloge |
| 19 | wireplumber | 6,7 Mo | son |
| 20 | xdg-desktop-por | 6,6 Mo | fenêtres « ouvrir un fichier » des applis |

## Services actifs (4.2)

**Système (21, plus notre console de mesure) :** accounts-daemon, avahi-daemon, colord, cron, dbus, gdm, ModemManager, NetworkManager, polkit, power-profiles-daemon, rtkit-daemon, switcheroo-control, systemd-journald, systemd-logind, systemd-timesyncd, systemd-udevd, udisks2, unattended-upgrades, upower, user@1000, wpa_supplicant

**Session (44) :** dbus, evolution-addressbook-factory, evolution-calendar-factory, evolution-source-registry, filter-chain, gcr-ssh-agent, gnome-keyring-daemon, gnome-session-manager@gnome, gnome-session-monitor, gvfs-afc-volume-monitor, gvfs-daemon, gvfs-goa-volume-monitor, gvfs-gphoto2-volume-monitor, gvfs-metadata, gvfs-mtp-volume-monitor, gvfs-udisks2-volume-monitor, localsearch-3, mpris-proxy, org.freedesktop.IBus.session.GNOME, org.gnome.SettingsDaemon.A11ySettings, org.gnome.SettingsDaemon.Color, org.gnome.SettingsDaemon.Datetime, org.gnome.SettingsDaemon.Housekeeping, org.gnome.SettingsDaemon.Keyboard, org.gnome.SettingsDaemon.MediaKeys, org.gnome.SettingsDaemon.Power, org.gnome.SettingsDaemon.PrintNotifications, org.gnome.SettingsDaemon.Rfkill, org.gnome.SettingsDaemon.ScreensaverProxy, org.gnome.SettingsDaemon.Sharing, org.gnome.SettingsDaemon.Smartcard, org.gnome.SettingsDaemon.Sound, org.gnome.SettingsDaemon.UsbProtection, org.gnome.SettingsDaemon.Wacom, org.gnome.SettingsDaemon.XSettings, org.gnome.Shell@wayland, pipewire, pipewire-pulse, wireplumber, xdg-desktop-portal, xdg-desktop-portal-gnome, xdg-desktop-portal-gtk, xdg-document-portal, xdg-permission-store

