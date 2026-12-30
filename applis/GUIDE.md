# Faire une appli .arc

Une appli, c'est un dossier avec cinq petits fichiers. Le plus simple est de copier `modele/`.

| Fichier | Ce qu'il dit |
|---|---|
| `fiche.toml` | Le nom, l'identifiant, la version et les permissions |
| `icone.svg` | L'icône |
| `ui.slint` | Ce qu'on voit : les textes, les boutons, leur place |
| `src/main.rs` | Ce que l'appli fait |
| `Cargo.toml`, `build.rs` | Comment la fabriquer. Seul le nom change |

## Les étapes

1. **Copie** le dossier `modele`, et donne-lui le nom de ton appli, en minuscules et sans accent.
2. **Change la fiche.** L'identifiant doit être unique, en trois mots ou plus : `fr.tonnom.Recettes`. `org.teraoctet.` est réservé aux applis du système.
3. **Mets le nouveau nom** dans son `Cargo.toml` (`name`), dans sa fiche (`programme`), et ajoute-le à la ligne `members` de `applis/Cargo.toml`.
4. **Dessine la fenêtre** dans `ui.slint`. Les boutons, champs, interrupteurs et onglets de Teraoctet sont déjà prêts : ils suivent le thème clair ou sombre tout seuls.
5. **Envoie-la sur GitHub**, dans la branche `applis`. L'action « Outil arc et applis » la fabrique en quelques minutes. En bas de sa page, télécharge `applis` : ton fichier `.arc` est dedans.
6. **Signe-la sur ton PC** : fais glisser le fichier `.arc` sur `arc.exe`, puis tape le mot de passe de ta clé. La première fois, `arc.exe` crée la clé.
7. **Ouvre le fichier `.arc` dans Teraoctet**, d'un double-clic. La Boutique montre les permissions, tu choisis, c'est installé.

Pour une mise à jour : augmente `version` dans la fiche, puis refais les étapes 5 à 7 avec la même clé.

La clé secrète reste sur ton PC et sur une clé USB rangée. Elle ne va jamais sur GitHub.

## Les permissions

Demande seulement ce qui sert. L'appli doit marcher si on refuse.

| Permission | Ce qu'elle ouvre |
|---|---|
| `internet` | Internet et le réseau de la maison |
| `camera`, `micro` | La caméra, le micro |
| `documents`, `images`, `musique`, `videos`, `telechargements`, `bureau` | Ce dossier. Avec `:lecture`, sans rien pouvoir y changer |
| `alarmes` | Faire sonner une alarme même quand l'appli est fermée |
| `carte-graphique` | La carte graphique. Pour un jeu ou de la vidéo seulement |

Sans aucune permission, une appli peut déjà s'afficher, jouer du son, envoyer une notification, garder ses réglages, et ouvrir un fichier choisi par l'utilisateur.

## Ce que la bibliothèque fait pour toi

- `commun::commence()` : une seule fenêtre à la fois. À appeler en premier.
- `commun::garde("nom", texte)` et `commun::relit("nom")` : un réglage, qui résiste à une coupure de courant.
- `commun::reveils` : confier des alarmes au système. L'Horloge s'en sert.
- `commun::temps` : la date et l'heure d'ici.
- `teraoctet.slint` : `Fenetre`, `Bouton`, `Interrupteur`, `Champ`, `Segment`, `Pas`, `Rond`, `Chiffres`, et les couleurs dans `Theme`.

## Rester légère

- Ne redessine que ce qui a changé. Pas de minuterie qui tourne pour rien.
- Une image se charge à la taille où elle est montrée.
- Fenêtre cachée : le bureau met l'appli en pause tout seul. Rien à faire.
