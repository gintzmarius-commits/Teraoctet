# Plan de Teraoctet 5.0

Ce document prépare la suite. **Rien de ce qu'il décrit n'est codé**, sauf le petit banc de mesure (`tests/comparatif.py`).

## En bref

- **Moteur recommandé : Smithay, en Rust.** C'est la base de COSMIC, de niri et du futur bureau d'Xfce.
- **Point de départ recommandé :** notre propre bureau, en reprenant de niri les parties qu'on ne voit pas (écrans, tactile, partage d'écran, accessibilité).
- **Boîte à outils recommandée pour le dock, les menus et les `.arc` : Slint, en Rust.**
- **Gain possible sur la RAM : réel, mais pas magique.** Le bureau est le plus gros programme (351 Mo). Un moteur Smithay nu en prend 71 à 110 dans le même test, sans dock ni menus.
- **C'est long.** Le format `.arc` rapportera plus tôt, et il n'a pas besoin du nouveau bureau. Je conseille de commencer par lui.

## 1. Pourquoi changer de bureau

Sur la 4.3, au repos, le PC utilise 846 Mo de RAM. À lui seul, GNOME Shell en prend **351 Mo**. C'est de loin le plus gros programme : le deuxième n'en prend que 17.
Le reste a déjà été allégé en 4.3. Pour aller plus loin, il faut donc remplacer GNOME Shell.

Ce que ça ne changera **pas** : la RAM prise par les applis. Un onglet de navigateur pèsera toujours pareil.

## 2. Ce qu'il faudra refaire

GNOME fait beaucoup de choses qu'on ne voit pas. Un nouveau bureau n'est prêt que lorsque **toute** cette liste marche.

| Déjà à nous (à traduire) | Fait par GNOME aujourd'hui (à refaire) |
|---|---|
| dock, barre du haut, panneau des applis | placer, déplacer, agrandir les fenêtres, plein écran |
| toutes les fenêtres, vols d'icônes, rebonds | écrans multiples, taille de l'interface, rotation, 60 à 144 images par seconde |
| feu tricolore, coins ronds | applis anciennes (X11), copier-coller, glisser-déposer |
| Boutique, Paramètres, Photos : gardées telles quelles | écran de connexion, verrouillage, mise en veille |
| | réglages rapides : Wi-Fi, Bluetooth, son, luminosité, batterie |
| | notifications, demandes de mot de passe, clés USB |
| | clavier (accents, dispositions), pavé tactile, écran tactile, stylet, clavier à l'écran |
| | captures et vidéos de l'écran, partage d'écran en visio |
| | accessibilité : lecteur d'écran, loupe, gros curseur |
| | éclairage nocturne, couleurs de l'écran |

Sur un PC à écran tactile qui se retourne, comme le Lenovo 500w, la rotation, le stylet et le clavier à l'écran sont indispensables.

## 3. Les technologies possibles

Un bureau Wayland a deux moitiés : le **moteur**, qui parle à la carte graphique et range les fenêtres, et l'**interface**, le dock et les menus.

### Le moteur

| | Langage | Déjà utilisé par | Pour | Contre |
|---|---|---|---|---|
| **Smithay** | Rust | COSMIC (Pop!_OS), niri, futur bureau d'Xfce | très libre, ce qu'il faut pour nos animations ; Rust évite une grande famille de plantages et de failles | il faut écrire plus de choses soi-même |
| wlroots | C | Sway, labwc, Wayfire | le plus ancien, léger | en C, une erreur de mémoire fait tomber tout le bureau |
| Mir | C++ | Ubuntu Frame, Miracle | fenêtres et écrans déjà gérés | porté surtout par une seule entreprise |
| libmutter | C | GNOME | garderait nos réglages | c'est la moitié de ce qu'on veut quitter, et elle change tous les six mois |

Mesuré dans la même machine virtuelle, sans carte graphique. GNOME Shell occupait tout l'écran ; les autres étaient ouverts dans une de ses fenêtres :

| | RAM | Ce qu'il sait déjà faire |
|---|---|---|
| GNOME Shell (Teraoctet 4.3) | 345 à 352 Mo | tout, avec notre dock et nos animations |
| niri (Smithay) | 110 Mo | un vrai bureau utilisé tous les jours, sans dock ni réglages |
| smallvil (Smithay, l'exemple le plus simple) | 71 Mo ; 75 Mo avec 5 fenêtres | presque rien : placer des fenêtres |
| labwc (wlroots) | pas mesuré : il n'a pas démarré dans ce test | |

**À lire avec prudence :** GNOME fait bien plus de choses que les autres. Notre bureau se placera entre les deux. Ces chiffres disent seulement que l'essai vaut la peine.

### Partir de zéro, ou d'un bureau existant ?

| | Avantage | Inconvénient |
|---|---|---|
| Tout écrire sur Smithay | exactement ce qu'on veut | il faut refaire les écrans multiples, le tactile, le partage d'écran, la veille… Ce sont les parties où l'on se trompe le plus |
| Modifier COSMIC | fenêtres libres, déjà complet | c'est leur bureau, avec leur façon de faire ; il faudrait le suivre à chaque version |
| Modifier niri | léger, très soigné, accessibilité déjà là | ses fenêtres se rangent en colonnes qui défilent : l'inverse du nôtre |
| **Le nôtre, avec les parties invisibles de niri** | notre façon de ranger et d'animer, sur des fondations déjà éprouvées | notre bureau doit alors prendre la même licence libre que niri (GPL 3) |

Je recommande la dernière ligne. À décider avant de commencer : le dépôt de Teraoctet n'a **aucune licence** aujourd'hui. Il lui en faudra une, et ce sera la GPL 3 pour cette partie.

### L'interface et les applis .arc

La même boîte à outils servira pour le dock, les menus et les applis `.arc` : un seul style, un seul code à entretenir.
Le banc ouvre la même fenêtre (l'heure et trois boutons) dans chaque technologie :

| | RAM | Première ouverture | Ouvertures suivantes |
|---|---|---|---|
| **Dessin par le processeur** | | | |
| Slint (Rust) | **8 Mo** | **0,38 s** | **0,08 s** |
| iced (Rust) | 6 Mo | 1,07 s | 0,14 s |
| GTK 4 (C) | 18 Mo | 0,85 s | 0,10 s |
| Horloges de GNOME, l'appli complète | 30 Mo | 1,02 s | 0,15 s |
| **Dessin par la carte graphique, ici imitée par le processeur** | | | |
| Slint (Rust) | 85 Mo | 0,66 s | 0,15 s |
| GTK 4 (C) | 100 Mo | 1,17 s | 0,19 s |
| GTK 4 (Python), comme la Boutique | 117 Mo | 1,63 s | 0,38 s |
| Horloges de GNOME, l'appli complète | 114 Mo | 1,35 s | 0,25 s |
| Qt Quick (C++) | 132 Mo | 1,61 s | 0,17 s |

RAM : la part de l'appli, quand un morceau est partagé entre plusieurs. Milieu de 6 ouvertures ; la « première » se fait disque vidé de la mémoire.

**Ce que ça dit vraiment :**

- Le plus gros écart (environ 80 Mo) ne vient pas du langage. Il vient de la **façon de dessiner** : la carte graphique, imitée ici, coûte cher à chaque appli. Sur un vrai PC l'écart sera différent ; il faut le mesurer sur le Lenovo.
- À façon de dessiner égale, Slint prend un peu plus de 2 fois moins de RAM que GTK (8 contre 18 Mo), et s'ouvre 2 fois plus vite la première fois.
- Une petite appli comme l'Horloge peut se dessiner avec le processeur. Pour Photos, avec de grandes images qui bougent, la carte graphique restera sans doute nécessaire.

**Pourquoi Slint et pas iced**, pourtant aussi léger : Slint fonctionne avec les lecteurs d'écran, iced pas encore, et ses auteurs le disent expérimental. Slint décrit aussi ses fenêtres dans un petit langage simple, plus facile à suivre dans un guide.

**Pourquoi pas GTK :** c'est le choix de secours. Si l'Horloge en Slint ne bat pas nettement celle de GNOME, garder GTK et le régler pour dessiner avec le processeur coûterait beaucoup moins d'efforts.

**Licence de Slint :** gratuite pour une appli libre (GPL 3), et aussi pour une appli fermée si elle affiche « fait avec Slint ».

## 4. L'écran de connexion

GDM lance un GNOME Shell complet rien que pour demander le mot de passe. Il serait remplacé par **greetd**, un petit programme éprouvé, avec notre propre écran dessiné par le nouveau moteur.
La vérification du mot de passe reste faite par **PAM**, le composant standard de Linux. On n'écrit rien à nous pour ça.

## 5. Le format .arc

Un `.arc` est **un seul fichier**, qui contient dans l'ordre :

1. `fiche.toml` : nom, version, identifiant, auteur, permissions demandées, version minimale de Teraoctet ;
2. l'icône ;
3. `contenu.tar.zst` : le programme compilé et ses images, compressés ;
4. `signature` : elle couvre tout ce qui précède.

La fiche et l'icône se lisent sans décompresser le reste : la fenêtre d'installation s'ouvre tout de suite.

| Besoin | Brique choisie | Pourquoi |
|---|---|---|
| Compression | zstd | se décompresse très vite, déjà dans Debian |
| Signature | minisign (Ed25519) | petit, connu, fait pour signer des fichiers ; aucune cryptographie maison |
| Isolation | bubblewrap, celui de Flatpak | déjà utilisé par notre zone externe depuis la 4.4 |
| Ouvrir un fichier, caméra, liens | portails du bureau | l'appli ne reçoit que ce que tu choisis |
| Mise en pause | systemd (gel du groupe de processus) | déjà là, réversible d'un coup |

### La signature et les auteurs

- Fichier modifié, signature absente ou fausse : **refusé**, sans bouton pour passer outre.
- Auteur connu (sa clé est dans la liste signée par Teraoctet) : installation normale.
- Auteur inconnu mais signature juste : fenêtre d'avertissement, à toi de choisir.
- Une mise à jour doit être signée par la **même clé** que la version installée.

**Ta clé privée** est ce qui prouve qu'une appli vient de toi. Elle ne va jamais sur GitHub, même dans ses « secrets ». Elle vit dans un fichier protégé par un mot de passe, sur ton PC, avec deux copies : une clé USB rangée ailleurs, et une version imprimée. Si tu la perds, tu ne peux plus mettre à jour tes applis. Si quelqu'un la vole, il peut signer à ta place.

### Les permissions

Par défaut, une appli `.arc` ne voit que ses propres fichiers. Elle peut demander :

| Permission | Comment c'est tenu |
|---|---|
| Internet | sans elle, l'appli n'a pas de carte réseau du tout |
| Documents, Images… | dossier par dossier ; sinon elle passe par la fenêtre « ouvrir un fichier » |
| Caméra | par le portail, avec ta réponse gardée |
| Micro | **point difficile** : aujourd'hui Linux donne le son et le micro ensemble. Il faudra une règle dans PipeWire, à essayer avant de promettre quoi que ce soit |
| Notifications, alarmes | par le système, jamais en direct |

### Installer, mettre à jour, enlever

- L'appli est dépliée **une fois**, à l'installation. À l'ouverture, il n'y a donc rien à décompresser.
- Une mise à jour se prépare à côté, puis remplace l'ancienne d'un seul coup. Si le PC s'éteint au milieu, l'ancienne version est intacte.
- Désinstaller enlève le programme, son icône et ses alarmes. Ses réglages vont dans la corbeille.
- L'installation se fait dans ton dossier personnel, sans mot de passe administrateur.

### La pause en arrière-plan

Une appli dont toutes les fenêtres sont cachées depuis 30 secondes est **gelée** : elle ne consomme plus de processeur, et sa RAM peut être compressée. Elle n'est pas gelée si elle joue du son, télécharge ou annonce un travail en cours.

Deux points à essayer tôt, car ils peuvent faire échouer l'idée : le bureau doit accepter qu'une fenêtre gelée ne réponde plus, et le dégel doit être invisible quand tu reviens dessus.

Une alarme ne dépend jamais de l'appli : c'est le système qui la garde, puis réveille ou ouvre l'appli à l'heure dite.

## 6. L'ordre des travaux

Chaque étape finit par une mesure. Si le gain n'est pas là, on s'arrête et on le dit.

| | Étape | On continue seulement si |
|---|---|---|
| A | Le nouveau bureau dans une fenêtre de GNOME : fenêtres, dock, animations | la RAM mesurée est nettement sous les 351 Mo de GNOME Shell |
| B | Il démarre seul sur un vrai PC, au choix sur l'écran de connexion. GNOME reste le bureau par défaut | le Lenovo l'affiche sans défaut : image, tactile, veille |
| C | La liste du chapitre 2, une ligne à la fois, avec un essai automatique par ligne | tous les essais existants passent |
| D | Il devient le bureau par défaut. GNOME reste installable en secours | deux semaines d'utilisation sans blocage |
| E | GNOME Shell et GDM quittent l'ISO | plus rien n'en dépend, y compris `gnome-control-center` |

Le format `.arc` n'attend pas le nouveau bureau : il marche d'abord sur le bureau actuel.

## 7. Les risques, sans détour

- **C'est le plus gros chantier du projet.** Les bureaux comparables ont demandé des années à plusieurs personnes. L'étape C sera la plus longue.
- **Une seule vraie machine d'essai** : le Lenovo. Les cartes NVIDIA et les vieux PC ne seront testés que par d'autres.
- **L'accessibilité** est souvent oubliée par les nouveaux bureaux. Elle est dans la liste, donc elle bloque l'étape D.
- **La sécurité du verrouillage** : si le bureau plante, l'écran doit rester verrouillé. À tester exprès.
- **Le gain peut décevoir** : le bureau n'est qu'une partie de la RAM. D'où une mesure dès l'étape A, avant d'investir plus.
