# Mesures de Teraoctet

Machine virtuelle : 8 Go de RAM, 4 cœurs, sans carte graphique. Relevé 2 minutes après l'ouverture du bureau.
Chaque chiffre est le milieu de 3 démarrages du système **installé**. Pour refaire les mesures : `tests/mesures.py`.

## Avant / après

| Au repos | 4.2 | 4.3 | 4.4 | 4.5 | 4.6 | 4.7 |
|---|---|---|---|---|---|---|
| RAM utilisée | 973 Mo | **846 Mo** | 846 Mo | 835 Mo | 840 Mo | 834 Mo |
| Programmes en route | 91 | 71 | 71 | 71 | 71 | 72 |
| Services en route (système + session) | 66 | 57 | 57 | 57 | 57 | 57 |
| Paquets installés | 1409 | 1249 | 1251 | 1261 | 1261 | 1261 |
| Place sur le disque | 4612 Mo | 4067 Mo | 4067 Mo | 4080 Mo | 4081 Mo | 4073 Mo |
| Démarrage jusqu'à l'écran de connexion * | 7,9 s | 7,8 s | voir * | 7,8 s | voir * | voir * |
| Du mot de passe au bureau * | 3,5 s | 2,9 s | voir * | 2,9 s | voir * | voir * |
| Taille de l'ISO | 1810 Mo | 1669 Mo | 1669 Mo | 1674 Mo | 1674 Mo | 1758 Mo |
| RAM utilisée depuis la clé USB (1 mesure) | 998 Mo | 843 Mo | 874 Mo | 856 Mo | 842 Mo | 861 Mo |

\* Le processeur du serveur de test change d'une fois à l'autre : la même 4.2 a donné de 5,9 à 7,9 s. On ne compare donc que des mesures prises sur le même processeur. Sur un AMD EPYC 7763, 4.2, 4.3 et 4.5 : les chiffres du tableau.
Sur un Intel Xeon 6975P-C, 4.2 et 4.4 : 5,9 s et 5,9 s jusqu'à l'écran de connexion, puis 2,3 s et 2,1 s jusqu'au bureau. Le démarrage n'est ni plus rapide ni plus lent.
La 4.6 est tombée sur un AMD EPYC 9V45, plus rapide, jamais vu avant : 6,4 s puis 2,1 s. Ça ne se compare à rien.
La 4.7 aussi, sur un AMD EPYC 9V74 : 6,8 s puis 2,5 s.

| Beaucoup d'applis : 9 applis et 8 onglets | 4.2 | 4.3 | 4.4 | 4.5 | 4.6 | 4.7 |
|---|---|---|---|---|---|---|
| RAM utilisée | 2965 Mo | 2840 Mo | 2866 Mo | 2825 Mo | 2858 Mo | 2853 Mo |
| Réponse du bureau, en général / au pire | 1 ms / 128 ms | 1 ms / 219 ms | 1 ms / 164 ms | 1 ms / 237 ms | 1 ms / 118 ms | 1 ms / 178 ms |

| RAM pleine | 4.2 (2 essais) | 4.3 | 4.4 | 4.5 | 4.6 | 4.7 |
|---|---|---|---|---|---|---|
| Stockage soudé (eMMC) : bureau bloqué au total | 10 à 26 s | **0 s** | **0 s** | **0 s** | **0 s** | **0 s** |
| Stockage soudé : revenir sur une appli, au pire | 9 à 11,5 s | 2,2 s | 0,1 s | 0,5 s | 1 s | 0,2 s |
| Vieux disque dur : bureau bloqué au total | 292 à 320 s | **4 s** | 8 s | 7 s | 8 s | 10 s |
| Vieux disque dur : revenir sur une appli, au pire | plus de 15 s | 0,2 s | 0,1 s | 3,7 s (une fois ; sinon 0,2 s) | 4 s | 1,3 s |
| Firefox après l'essai | fermé de force (soudé) | toujours ouvert | toujours ouvert | toujours ouvert | toujours ouvert | toujours ouvert |

La 4.4 et la 4.5 n'ont rien changé aux réglages de la mémoire : leurs écarts avec la 4.3 viennent de l'essai, fait une seule fois par version.
La 4.5 n'est donc pas plus légère que la 4.4, ni plus lourde. Pareil pour la 4.6 et la 4.7.
L'ISO de la 4.7 est plus grosse de 84 Mo : elle est compressée autrement, pour se relire un peu plus vite. Le programme en plus au repos garde les adresses des sites (1,6 Mo).

**Le prix à payer :** quand la RAM est pleine, Teraoctet ferme une appli gourmande plus tôt que la 4.2, au lieu de laisser tout le PC se figer. Depuis la 4.4, un message dit laquelle.

## Vitesse d'ouverture (4.7)

Temps en secondes, première ouverture puis suivantes. Clé très lente imitée : 6 Mo/s et 300 accès par seconde.

| | Installé (eMMC) | Depuis une clé très lente |
|---|---|---|
| Du début du chargement au bureau | | 28 |
| Fichiers | 1,6 puis 0,4 | 2,0 |
| Boutique | 0,5 puis 0,5 | moins de 1 |
| Firefox | 4,6 puis 0,8 | 11,9 puis 1,0 |
| Autres applis de Teraoctet | 0,3 à 0,5 | moins de 1 |

La 4.6 donne les mêmes temps, installée. RAM remplie d'applis sur un PC de 4 ou 8 Go : Firefox 11,4 s, les autres 3,3 s au plus.
**La lenteur d'une minute vue sur un vrai PC n'a donc pas été reproduite.** Le bouton « Mesurer » (Paramètres > À propos) sert à trouver sa cause.

**Une cause possible, corrigée :** certaines box perdent une question sur deux quand le PC demande l'adresse d'un site.

| Trouver l'adresse de 5 sites | Avant | 4.7 |
|---|---|---|
| Box normale | 0,7 s | moins de 0,1 s |
| Box qui a ce défaut | 10 s | moins de 0,1 s |

Chaque appli attendait à son tour. Rien ne dit que la box du PC d'essai a ce défaut.

**Wi-Fi toujours réveillé :** réglage ajouté sans mesure, une machine virtuelle n'a pas de Wi-Fi.

**Applis Flathub :** VLC en 25 s (570 Mo reçus), Discord en 26 s (699 Mo), sur un serveur très bien relié à Internet. À la maison, compte surtout la connexion. La première appli est la plus longue : elle apporte des morceaux que les suivantes partagent.

## Zone externe (4.4)

Rien n'est installé d'avance et rien ne tourne tant qu'aucune appli externe n'est ouverte : la RAM au repos ne bouge pas.

| Appli | Installée en | RAM prise, appli ouverte |
|---|---|---|
| Première appli `.deb`, avec le téléchargement du petit Debian | 29 s | |
| Google Chrome (`.deb`), arrêté sur ses conditions d'utilisation | 19 s | 119 Mo |
| Visual Studio Code (`.deb`) | 24 s | 985 Mo |
| KeePassXC (`.AppImage`) | 4 s | 30 Mo |
| draw.io (`.AppImage`) | 4 s | 311 Mo |

Le petit Debian prend 759 Mo avec notre appli d'essai, 2197 Mo avec Chrome et VS Code en plus. Il est effacé avec la dernière appli `.deb`.
Ces temps viennent d'un serveur très bien relié à Internet : à la maison, compte surtout le temps du téléchargement.

## Applis Windows et Android (4.5)

Rien n'est installé d'avance, et rien ne tourne quand aucune de ces applis n'est ouverte.

| Appli | Prête en | RAM prise, appli ouverte |
|---|---|---|
| Première appli Windows (7-Zip, `.exe`), avec le téléchargement de Wine | 45 à 66 s avant l'ouverture de son installeur | 85 à 127 Mo |
| Première appli Android (Calculatrice, `.apk`), avec le téléchargement d'Android | 70 s | 1190 à 1243 Mo, presque tout pour Android lui-même |

| | Place sur le disque |
|---|---|
| Wine et ce qu'il lui faut, partagés par toutes les applis Windows | environ 2,1 Go |
| Le faux disque C: de chaque appli Windows | environ 350 Mo |
| Android, partagé par toutes les applis Android | 2,3 Go |

La première appli Android met environ 40 à 50 secondes à s'ouvrir, le temps qu'Android démarre ; une fenêtre d'attente reste affichée. Android s'éteint avec sa dernière fenêtre, et sa RAM est rendue.
Ces temps viennent d'une machine virtuelle sans carte graphique, très bien reliée à Internet : à la maison, le téléchargement (environ 1 Go pour Android) sera plus long.

**Installeurs `.msi` :** avant correction, leur fenêtre restait invisible 6 fois sur 20. Après, elle s'est affichée 20 fois sur 20.

## Applis natives `.arc` (4.6)

Rien ne tourne quand aucune appli `.arc` n'est ouverte. L'outil `arc` pèse 1,3 Mo.

| Ce que coûte l'enclos | |
|---|---|
| Temps ajouté à l'ouverture d'une appli | 8 ms |
| RAM, tant qu'elle est ouverte | 1,2 Mo |
| RAM d'une petite fenêtre d'essai (Slint), à part | 9,2 Mo |
| Mise à jour d'une appli de 150 Mo | 0,7 s |

Une appli curieuse a essayé 46 choses, d'abord sans aucune permission, puis avec toutes. Chaque fois, elle n'a obtenu que ce qui était accordé.
Mise à jour coupée : 30 fois en arrêtant l'outil, 3 fois en coupant le courant de la machine. L'appli est toujours restée entière.
Ces chiffres ne disent pas encore si une appli `.arc` bat son équivalent : la comparaison se fera avec l'Horloge.

## RAM pleine : les réglages essayés

Même test pour tous : 9 applis et 8 onglets ouverts, puis des applis fictives de 300 Mo, une toutes les 3 secondes, en revenant à chaque fois sur une ancienne.
Les deux stockages sont imités en ralentissant le disque de la machine virtuelle (4000 et 120 accès par seconde). Un « blocage » dure plus d'une seconde.

| | Soudé (eMMC) : bloqué au total | Soudé : revenir sur une appli, au pire | Disque dur : bloqué au total | Disque dur : revenir, au pire | Première appli fermée (soudé / disque dur) |
|---|---|---|---|---|---|
| 4.2 | 30 s | 10,4 s | 274 s | plus de 15 s | 45e / 28e |
| RAM compressée (zram) seule | 12 s | 12,9 s | 363 s | plus de 15 s | aucune / 34e |
| zram + systemd-oomd | 7 s | 10,9 s | 58 s | plus de 15 s | 33e / 26e |
| zram + systemd-oomd + mémoire récente gardée | 6 s | 13,3 s | 39 s | plus de 15 s | aucune / 26e |
| zram + earlyoom, seuil tardif | 0 s | 11,4 s | 140 s | plus de 15 s | 26e / 28e |
| zram + earlyoom, seuil tardif + mémoire récente gardée | 0 s | 4,4 s | 36 s | plus de 15 s | 26e / 27e |
| **zram + earlyoom, avant que le disque serve** | **0 s** | **0,16 s** | **6 s** | **0,14 s** | **27e / 24e** |

## Paquets

`build.sh` refuse désormais les paquets « recommandés » par Debian : tout ce qui sert est écrit dans `config/package-lists/teraoctet.list.chroot`.
Par rapport à la 4.2, 190 paquets partent (532 Mo) et 30 arrivent (32 Mo : l'impression, la RAM compressée, la protection contre la RAM pleine).

**Remis exprès après comparaison des deux listes :** Wi-Fi et pilotes, son, Bluetooth, portails (ouvrir un fichier, partager l'écran), mots de passe enregistrés, miniatures, accessibilité, installeur, aperçu avec la barre d'espace, correcteurs d'orthographe, accès aux téléphones, page « Sécurité de l'appareil » des Paramètres.

**Partis :** Horloges, Agenda, Moniteur système, aide de GNOME, saisie du chinois et du japonais, serveur web Apache et partage de fichiers, partage de médias, bureau à distance, contrôle parental, réglages de KDE, reconnaissance vocale. Les règles des manettes Steam (`steam-devices`) sont proposées par la Boutique quand on installe Steam.

## Services : ce qui part, ce qui reste

| Service | RAM mesurée | Décision |
|---|---|---|
| Compatibilité avec les vieilles applis (Xwayland et ses aides) | 77 Mo | ne démarre plus tout seul, seulement quand une vieille appli en a besoin. C'est un module vidéo inutilisé qui le réveillait |
| Agenda et contacts (evolution-data-server) | 70 Mo | retiré avec l'Agenda |
| Saisie du chinois et du japonais (ibus) | 24 Mo | retirée ; les accents (é, ê, ë) marchent toujours, c'est testé |
| Gardien des mises à jour (unattended-upgrades) | 19,5 Mo | ne tourne que pendant une mise à jour |
| Impression (CUPS) | 2,3 Mo | démarre quand on imprime, s'arrête environ 2 minutes après |
| Comptes en ligne (goa-daemon) | 9 Mo | gardé : la page « Comptes en ligne » des Paramètres en dépend |
| Recherche de fichiers (localsearch) | 12 à 17 Mo | gardé : la recherche dans Fichiers en dépend |
| Clé 4G et modem (ModemManager) | 6 Mo | gardé : sans lui, pas de clé 4G |
| Couleurs de l'écran (colord), tablette graphique (gsd-wacom) | 11 et 5 Mo | gardés : l'éclairage nocturne et le stylet en dépendent |
| Découverte des imprimantes (avahi), carte graphique double (switcheroo) | moins de 1 Mo chacun | gardés |

Boutique fermée, plus rien ne tourne : le dernier service de Flatpak s'arrête tout seul au bout de 10 minutes.
Une appli Flathub ouverte pendant la session laisse une aide de Flatpak de 1 Mo jusqu'à la déconnexion.

## Idées essayées puis abandonnées

- **Copier la clé en RAM pendant l'essai (4.7)** : les premières ouvertures devenaient plus lentes (Fichiers en 8 s au lieu de 2,1).
- **Compresser l'ISO par blocs de 1 Mo (4.7)** : le bureau arrivait en 42 s au lieu de 28 depuis une clé très lente.
- **systemd-oomd** : le bureau se bloque moins que sur la 4.2, mais revenir sur une appli prend encore plus de 10 secondes. earlyoom fait mieux.
- **Garder en mémoire ce qui vient de servir (MGLRU)** : utile avec un seuil tardif, aucune différence mesurable avec le réglage choisi.
- **Garder de la RAM libre d'avance (watermark)** : aucune différence quand la RAM est pleine, et 293 Mo de RAM immobilisés au repos.
- **Retirer tout le paquet vidéo `gstreamer1.0-plugins-bad`** : même gain que d'écarter son seul module fautif, mais des vidéos ne se liraient plus.
- **Retirer la partition d'échange du disque (8,8 Go)** : aucune différence de fluidité. Elle reste, car elle sert à sauver le travail en cours quand la batterie est presque vide.

## Les 20 programmes les plus gourmands de la 4.3

| | Programme | RAM | Rôle |
|---|---|---|---|
| 1 | gnome-shell | 351,0 Mo | le bureau (dock, barre, fenêtres, animations) |
| 2 | localsearch-3 | 16,6 Mo | recherche de fichiers |
| 3 | systemd-journal | 11,6 Mo | journal du système |
| 4 | python3 | 11,2 Mo | notre outil de mesure |
| 5 | gjs | 9,9 Mo | économiseur d'écran et notifications |
| 6 | gjs | 9,9 Mo | économiseur d'écran et notifications |
| 7 | NetworkManager | 8,4 Mo | réseau |
| 8 | goa-daemon | 8,2 Mo | comptes en ligne |
| 9 | wireplumber | 6,8 Mo | son |
| 10 | gsd-media-keys | 6,3 Mo | touches du son et de la lumière |
| 11 | colord | 6,2 Mo | couleurs de l'écran |
| 12 | systemd | 6,1 Mo | démarre et surveille les services |
| 13 | udisksd | 5,9 Mo | clés USB et disques |
| 14 | ModemManager | 5,9 Mo | clé 4G |
| 15 | gsd-wacom | 5,7 Mo | stylet et tablette graphique |
| 16 | pipewire | 5,4 Mo | son |
| 17 | gsd-power | 5,3 Mo | batterie et veille |
| 18 | gsd-color | 5,0 Mo | éclairage nocturne |
| 19 | systemd | 4,9 Mo | démarre et surveille les services |
| 20 | systemd-udevd | 4,5 Mo | détecte le matériel |

## Services actifs de la 4.3

**Système (21, plus notre console de mesure) :** accounts-daemon, avahi-daemon, colord, cron, dbus, earlyoom, gdm, ModemManager, NetworkManager, polkit, power-profiles-daemon, rtkit-daemon, switcheroo-control, systemd-journald, systemd-logind, systemd-timesyncd, systemd-udevd, udisks2, upower, user@1000, wpa_supplicant

**Session (35) :** dbus, filter-chain, gcr-ssh-agent, gnome-keyring-daemon, gnome-session-manager@gnome, gnome-session-monitor, gvfs-afc-volume-monitor, gvfs-daemon, gvfs-goa-volume-monitor, gvfs-gphoto2-volume-monitor, gvfs-metadata, gvfs-mtp-volume-monitor, gvfs-udisks2-volume-monitor, localsearch-3, mpris-proxy, org.gnome.SettingsDaemon.A11ySettings, org.gnome.SettingsDaemon.Color, org.gnome.SettingsDaemon.Datetime, org.gnome.SettingsDaemon.Housekeeping, org.gnome.SettingsDaemon.Keyboard, org.gnome.SettingsDaemon.MediaKeys, org.gnome.SettingsDaemon.Power, org.gnome.SettingsDaemon.PrintNotifications, org.gnome.SettingsDaemon.Rfkill, org.gnome.SettingsDaemon.ScreensaverProxy, org.gnome.SettingsDaemon.Sharing, org.gnome.SettingsDaemon.Smartcard, org.gnome.SettingsDaemon.Sound, org.gnome.SettingsDaemon.UsbProtection, org.gnome.SettingsDaemon.Wacom, org.gnome.Shell@wayland, pipewire-pulse, pipewire, wireplumber, xdg-permission-store

## Les 20 programmes les plus gourmands de la 4.2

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

## Services actifs de la 4.2

**Système (21, plus notre console de mesure) :** accounts-daemon, avahi-daemon, colord, cron, dbus, gdm, ModemManager, NetworkManager, polkit, power-profiles-daemon, rtkit-daemon, switcheroo-control, systemd-journald, systemd-logind, systemd-timesyncd, systemd-udevd, udisks2, unattended-upgrades, upower, user@1000, wpa_supplicant

**Session (44) :** dbus, evolution-addressbook-factory, evolution-calendar-factory, evolution-source-registry, filter-chain, gcr-ssh-agent, gnome-keyring-daemon, gnome-session-manager@gnome, gnome-session-monitor, gvfs-afc-volume-monitor, gvfs-daemon, gvfs-goa-volume-monitor, gvfs-gphoto2-volume-monitor, gvfs-metadata, gvfs-mtp-volume-monitor, gvfs-udisks2-volume-monitor, localsearch-3, mpris-proxy, org.freedesktop.IBus.session.GNOME, org.gnome.SettingsDaemon.A11ySettings, org.gnome.SettingsDaemon.Color, org.gnome.SettingsDaemon.Datetime, org.gnome.SettingsDaemon.Housekeeping, org.gnome.SettingsDaemon.Keyboard, org.gnome.SettingsDaemon.MediaKeys, org.gnome.SettingsDaemon.Power, org.gnome.SettingsDaemon.PrintNotifications, org.gnome.SettingsDaemon.Rfkill, org.gnome.SettingsDaemon.ScreensaverProxy, org.gnome.SettingsDaemon.Sharing, org.gnome.SettingsDaemon.Smartcard, org.gnome.SettingsDaemon.Sound, org.gnome.SettingsDaemon.UsbProtection, org.gnome.SettingsDaemon.Wacom, org.gnome.SettingsDaemon.XSettings, org.gnome.Shell@wayland, pipewire, pipewire-pulse, wireplumber, xdg-desktop-portal, xdg-desktop-portal-gnome, xdg-desktop-portal-gtk, xdg-document-portal, xdg-permission-store
