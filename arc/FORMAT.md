# Le format .arc, version 1

Une appli native de Teraoctet : un seul fichier, signé, qui tourne dans un enclos.

## Le fichier

```
TERAOCTET-ARC 1            version du format
RWT...                     clé publique de l'auteur (« - » si l'appli n'est pas signée)
untrusted comment: ...     signature minisign (Ed25519), quatre lignes
RUT...
trusted comment: ...
LKD...
                           une ligne vide
(le reste du fichier)      archive tar compressée avec zstd
```

La signature couvre tout ce qui suit la ligne vide. Rien n'est décompressé avant qu'elle soit vérifiée. Avec la clé et les quatre lignes, l'outil officiel `minisign` donne le même résultat (les tests le vérifient).

L'archive contient, dans cet ordre : `fiche.toml`, `icone.png` (carrée, de 128 à 1024 points), puis `contenu/`. Seulement de vrais fichiers et dossiers. Un raccourci, un fichier spécial ou un chemin qui sort du dossier fait refuser l'appli.

## La fiche

```toml
nom = "Carnet"
identifiant = "fr.exemple.Carnet"   # unique, au moins trois mots
version = "1.0"
teraoctet-minimum = "4.6"
programme = "carnet"                # le fichier à lancer, dans contenu/
resume = "Prendre des notes"
permissions = ["internet", "images:lecture"]
```

Permissions : `internet`, `camera`, `micro`, `bureau`, `documents`, `telechargements`, `musique`, `images`, `videos`, `alarmes`, `carte-graphique`. Pour un dossier, `:lecture` interdit d'y changer quoi que ce soit. Une ligne ou une permission inconnue fait refuser l'appli.

## Ce qui est vérifié à l'installation

| Cas | Résultat |
|---|---|
| Fichier modifié, coupé ou rallongé | refusé |
| Pas de signature | refusé |
| Bonne signature, auteur inconnu | prévenu, tu choisis (non par défaut) |
| Auteur de la liste `/usr/share/teraoctet/arc/auteurs.toml` | installé sans avertissement |
| Clé bloquée dans cette liste | refusé |
| Mise à jour signée par une autre clé que l'appli installée | refusé |
| Version plus ancienne que celle installée | refusé |
| Identifiant d'une autre appli, ou `org.teraoctet.` par un inconnu | refusé |

Chaque permission est demandée une par une. L'appli s'installe même si tu les refuses toutes. Une mise à jour ne redemande que les nouvelles.

La nouvelle version est préparée à côté, écrite sur le disque, puis échangée d'un coup avec l'ancienne. Une coupure laisse l'une ou l'autre, entière.

## L'enclos

L'appli tourne avec bubblewrap, xdg-dbus-proxy, seccomp et Landlock. Sans permission, elle voit :

- le système (`/usr`), sans pouvoir l'écrire, et ses propres fichiers dans `/app` ;
- `/maison`, son dossier à elle ;
- l'écran par Wayland : ni les autres fenêtres, ni le clavier quand elle n'est pas devant ;
- le son, pour jouer seulement ;
- les portails du bureau : thème, liens, notifications, et la fenêtre « Ouvrir » qui ne lui donne que le fichier choisi.

Ce qu'il faut savoir :

- **Micro.** Linux donne le son et le micro ensemble. Les applis passent donc par un serveur de son à part (`teraoctet-son@arc`), qui refuse tout enregistrement, ou par un autre (`teraoctet-son@arc-micro`) si tu acceptes le micro. Cette permission laisse aussi entendre ce que le PC joue. Aucun des deux ne charge de module à la demande d'une appli : ce serait une sortie de l'enclos. Ils démarrent au premier son.
- **Internet.** La permission donne aussi accès aux services ouverts sur ce PC (imprimante...) et au réseau de la maison.
- **Liens.** Une appli sans Internet peut demander au bureau d'ouvrir une page dans le navigateur : ça se voit, mais ça existe.
- **Carte graphique.** Fermée par défaut : la fenêtre est alors dessinée par le processeur, ce qui prend moins de mémoire pour une appli simple. La permission `carte-graphique` l'ouvre, pour un jeu ou de la vidéo.

## Les alarmes

Avec la permission `alarmes`, l'appli trouve dans `$ARC_REVEILS` un fichier à elle. Elle y écrit une ligne par alarme : `numéro <tab> quand <tab> titre`. « Quand » est un nombre de secondes depuis 1970, ou `07:30 12345` (du lundi au vendredi). Le système lit ce fichier et fait sonner l'alarme, même si l'appli est fermée, en pause, ou si le PC est en veille. Il faut qu'une session soit ouverte.

## Les applis du système

Celles de `/usr/share/teraoctet/arc/applis` arrivent avec Teraoctet. Elles n'ont pas de signature : la confiance vient de l'ISO, comme pour le reste de `/usr`. Elles tournent dans le même enclos. Elles ne se désinstallent pas, mais une version signée par Teraoctet peut les remplacer pour un compte. L'identifiant `org.teraoctet.` leur est réservé : même un auteur connu ne peut pas s'en servir.

## En arrière-plan

Quand toutes les fenêtres d'une appli sont cachées depuis un moment (réduites, sur un autre bureau, ou derrière une fenêtre agrandie), le bureau la met en pause : elle ne calcule plus rien. Elle repart dès qu'une fenêtre revient. Elle n'est pas mise en pause tant que l'un de ces cas est vrai :

- elle joue du son, ou se sert du micro ou de la caméra ;
- elle reçoit ou envoie plus de 2 Ko par seconde par Internet ;
- elle utilise plus d'un dixième de processeur, ou écrit plus de 2 Ko par seconde dans des fichiers ;
- elle a demandé à continuer, par le portail `Inhibit` ;
- elle attend la touche « lecture » du clavier (MPRIS), une de ses notifications est encore affichée, ou c'est elle qui tient le dernier « copier ».

Une appli qui attend des messages sans rien faire d'autre est donc mise en pause, elle aussi : elle les reçoit au retour de sa fenêtre.

`arc ouvre` range chaque appli dans son propre groupe de processus. Le bureau lance `arc pause NUMÉRO` avec le numéro de n'importe lequel de ses processus ; cette commande surveille, met en pause, puis réveille l'appli dès que le bureau ferme son entrée. Si le bureau s'arrête, l'entrée se ferme aussi.

## Pour la Boutique

- `arc examine FICHIER.arc` vérifie tout, puis décrit l'appli en TOML : nom, auteur, permissions demandées, image, et `sceau`.
- `arc installe FICHIER.arc --accord SCEAU [PERMISSION...]` installe sans question, avec ces permissions seulement. Si le fichier n'a plus la même signature que celui qui a été montré, il est refusé.
- `arc installees` décrit en TOML les applis installées.

## Où tout est rangé

Dans `~/.local/share/teraoctet-arc` : `applis/` (jamais modifiées sur place), `donnees/` (les réglages de chaque appli), `verrous/`. Désinstaller enlève l'appli, met ses réglages à la corbeille, et efface ce que le bureau retenait d'elle : permissions, fichiers ouverts, notifications.

## Les clés

`arc cle` crée une clé secrète, protégée par un mot de passe, et une clé publique. La clé publique va dans `auteurs.toml`. **La clé secrète ne va jamais dans ce dépôt, ni ailleurs sur GitHub** : les applis sont fabriquées ici sans signature, puis signées sur le PC de l'auteur avec `arc.exe`.

Clé perdue : ses applis marchent toujours, mais ne peuvent plus être mises à jour. Clé volée : on ajoute `bloque = true` à son auteur dans la liste.
