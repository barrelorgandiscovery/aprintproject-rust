# Construction de l'interface

Ce document décrit l'existant : les composants mis en commun entre les fenêtres, les règles d'interface déjà appliquées, et la façon dont le programme accompagne la personne qui l'utilise. Il photographie le code et les textes tels qu'ils sont. Les règles de conception du noyau restent dans [Règles](00-rules.md).

## Les interfaces

| Interface | Programme | Ce que la personne y fait |
|---|---|---|
| Fenêtre du carton | `aprint-studio` | Ouvrir, éditer, écouter, contrôler, enregistrer, exporter |
| Éditeur d'instrument | `aprint-studio`, fenêtre propre ou panneau du studio | Nom, image, gamme, sons, percussions, scripts du paquet |
| Nouveau carton | Dialogue du studio | Choisir un instrument d'après sa définition, puis le titre et les métadonnées |
| Console Lua | Dock sous le carton | Écrire, enregistrer et lancer un script sur le carton ouvert |
| Reconnaissance | `aprint-recognize-gui`, et **Outils → Reconnaissance** | Lire une image de carton et en faire des trous |
| Capture | Fenêtre du studio | Voir le carton défiler sous une vidéo, placer la fenêtre de prise, et écrire l'image du carton. ceci pour reconstruire la vision globale du carton à partir des images dynamiques de la video |
| Éditeur de modèle | `aprint-model-editor`, et **Outils → Model Editor** | Composer un graphe, lancer les boîtes, lire la console |
| Ligne de commande | `aprint`, `aprint-recognize` | Contrôler, jouer, exporter, reconnaître, sans fenêtre |
| Studio dans le navigateur | Build web de `aprint-studio` | Ouvrir un carton et le voir. Les exports de fichier restent sur le bureau |

Le carton, les trous, les pistes, la règle et la tête de lecture sont le dessin du livre. Ils gardent leurs propres encres. Le reste de la fenêtre est le chrome : menus, barres, dialogues, libellés.

## Ce qui est mis en commun

### Dans `aprint-studio`

Quatre modules portent le chrome de toutes les fenêtres de ce crate.

| Module | Rôle |
|---|---|
| `theme.rs` | Couleurs, écarts, typographie, installation du thème clair. `theme::install` est appelé au démarrage du studio et au démarrage de l'éditeur d'instrument autonome. |
| `icons.rs` | Une police, Phosphor Regular. Un rôle, un glyphe. Le même rôle garde le même glyphe dans le menu, la barre et l'onglet. |
| `editor_ui.rs` | Les contrôles partagés : section, indication, boutons, barre d'outils, onglets, erreur, progression, statut, nom de note, libellé d'état. |
| `i18n.rs` | Tout texte visible, en anglais, français, néerlandais et allemand. `i18n::t()` est lu au moment du dessin. |
| `preferences.rs` | Un document de préférences. Langue, libellés de barre, commandes d'export sur la barre, talon. |
| `instrument_pick.rs` | Cartes et définition d'un instrument : format du carton, pistes, notes, jeux, contrôles des trous. |
| `scale_view.rs` | Dessin de la gamme : le papier à sa taille en millimètres, une bande par piste, le survol, le clic, et le zoom. |

Ces modules servent la fenêtre du carton, l'éditeur d'instrument, l'éditeur de gamme, le dialogue de nouveau carton, la console Lua, la reconnaissance et la capture. `aprint-recognize-gui` ouvre la même fenêtre de reconnaissance, donc le même chrome.

Les contrôles partagés, et leur emploi :

| Contrôle | Emploi |
|---|---|
| `section` | Un bloc titré, une phrase sous le titre, puis le contenu. Marge intérieure 12. |
| `hint_line` | Une indication courte, en petit texte faible. |
| `primary_button` / `primary_command` | La seule action remplie du groupe. Le libellé est un verbe. |
| `danger_button` | Une action destructive, en couleur d'erreur, jamais remplie. |
| `command_button` / `menu_command` / `enabled_command` | Une commande avec icône et mot. Le raccourci s'affiche à droite dans le menu. |
| `tool_button` | Un mode. Le mode actif prend le fond de sélection et le trait d'accent. |
| `toolbar` | Une rangée de groupes. Un groupe qui ne tient plus passe à la ligne suivante, avec ses boutons et ses mots. |
| `tab_bar` | Les cartons ouverts, et les pages de l'instrument. L'onglet courant porte un trait d'accent. |
| `error_banner` | L'erreur au-dessus du formulaire qu'elle concerne. |
| `progress_bar` | Un export long, avec le pourcentage à côté. |
| `status_line` | Le résultat de la dernière action, dans la même vue. |
| `note_text` | Une note écrite `C5 (60)`. |
| `state_label` | Un code stocké montré par un mot : `INPROGRESS` devient « In progress ». |
| `column_count` / `columns_for` | Plusieurs cartes quand la fenêtre est assez large, trois au plus. |
| `instrument_pick::picker` | Cartes d'instrument pour le nouveau carton. Chaque carte montre le nom, la photo du paquet quand elle existe, le papier, et les faits de la gamme. |
| `instrument_pick::choice` | Liste de noms, puis la même définition, dans un panneau étroit. |
| `instrument_pick::facts` / `definition` | Largeur, vitesse, pistes, barres de notes par jeu, tuyaux, percussions, contrôles. Lecture seule. |
| `scale_view::ScaleView` | Papier à l'échelle, pistes étiquetées, talon, sens de défilement. Le clic choisit une piste. |

`theme::floating` ouvre un dialogue avec une barre de titre plus courte que le corps de la fenêtre.

### Dans l'éditeur de modèle

`aprint-model-editor` est un crate à part, pour que la ligne de commande et le studio puissent l'ouvrir sans dépendre l'un de l'autre. Il reprend les mêmes valeurs : fond clair, accent bleu, écarts 4, 8, 12 et 16, police Phosphor lue dans `aprint-studio/assets/icons/Phosphor.ttf`, quatre langues, section, indication, erreur, commande, action principale, action destructive.

Les fonctions vivent dans son propre `theme.rs`, `icons.rs` et `i18n.rs`. Ouvert depuis le studio, l'éditeur reçoit le code de langue du studio à chaque image. Ouvert seul, il lit `--language`. Il n'écrit pas le fichier de préférences du studio.

### Ce qui reste propre à une interface

- Le dessin du carton, les couleurs de hauteur, et l'affichage tête haute.
- Les messages de `aprint` et de `aprint-recognize` : anglais, sur la sortie d'erreur. Le studio place ce texte dans une phrase traduite, sous `{err}`.
- La console de l'éditeur de modèle, qui traduit les lignes du moteur de graphe dans son catalogue.

## Règles d'interface

Le chrome est un bureau clair, plat. Un remplissage et un trait de 1 px. Pas de dégradé, pas de relief, pas d'ombre sur un bouton, un champ ou une section. Les fenêtres flottantes gardent l'ombre courte d'egui.

Un contrôle se reconnaît au repos. Le survol confirme. Les champs sont creux : fond blanc, trait fin, libellé hors du champ. Les boutons secondaires ont un fond d'un cran au-dessus du panneau. Le rayon est 2 sur les contrôles, 4 sur une section et sur le bandeau d'erreur.

Les couleurs et les écarts viennent de `theme.rs`. Un écart est 4, 8, 12, 16 ou 24. L'écart montre la priorité : ce qui appartient à une décision est plus serré, la décision suivante est plus loin.

| Écart | Entre |
|---|---|
| 4 | Un libellé et son champ, ou une icône et son mot |
| 8 | Le titre et l'indication, et les contrôles d'une même tâche |
| 12 | Le bord de la section et son contenu. Au-dessus de la rangée d'actions, quand des champs précèdent |
| 16 | La section suivante. Une action destructive et les actions sûres |
| 24 | Un groupe qui n'est pas cette tâche. Le jeton existe. Aucun panneau ne l'emploie encore |

Dans une section, de haut en bas : l'information à voir d'abord, les champs qui la changent, puis une action principale. Les actions secondaires partagent cette rangée, après la principale. L'action destructive n'y est pas.

Les guides sont des mots, et un format commun :

| Guide | Où |
|---|---|
| Titre de fenêtre | Chaque fenêtre, y compris l'éditeur d'instrument |
| Titre de section et une phrase | `section`. La phrase dit à quoi sert le groupe, ou l'étape suivante |
| Libellé de champ | Chaque saisie. Un nombre montre son unité. Un code montre son nom |
| Statut | L'outil courant, la lecture, l'enregistrement, dans la vue du travail |
| Icône | Avant le mot, sur un menu, une barre, un onglet |
| Action principale | Un bouton rempli par section ou par dialogue. Sur une barre, `primary_command` |
| Action secondaire | Un bouton ordinaire |
| Action destructive | Un bouton en couleur d'erreur, après l'action sûre |
| État vide | Une ligne qui nomme l'action suivante |
| Erreur | `error_banner`. Ce qui a échoué, puis quoi faire. Les valeurs saisies restent |

Une barre d'outils et un onglet sont deux contrôles. La barre porte un mode ou une commande sur le travail en cours. L'onglet dit quel document, ou quelle page. Une fenêtre large tient sur une rangée. Quand la rangée est pleine, le groupe suivant passe à la ligne. Les boutons gardent leur taille et leur mot.

Les dix-huit critères de Bastien et Scapin (INRIA RT-0156) servent de revue : incitation, groupement, feedback, lisibilité, concision, actions minimales, densité, action explicite, contrôle, flexibilité, expérience, protection, qualité des messages, correction, cohérence, signifiance des codes, compatibilité. Le détail est dans la référence du système de design. L'incitation est le mot. Le bouton rempli est le groupement par le format. Les deux vont ensemble.

La langue suit les mêmes mots dans chaque fenêtre : carton d'orgue, gamme, piste, trou, jeu, paquet. Le sélecteur montre le nom de la langue dans cette langue. Au premier lancement sur le bureau, sans fichier et sans `--language`, la langue est l'anglais. Dans le navigateur, sans langue enregistrée, la page suit la locale du navigateur parmi l'anglais, le français, le néerlandais et l'allemand. `--language` l'emporte pour ce lancement et est réécrit. Le menu Langue enregistre le même choix.

## Accompagnement

L'accompagnement est écrit sur l'écran. Il n'y a pas de visite guidée, pas de flèches, pas de marques de coach.

**Premier écran.** Sans carton ouvert, la barre de statut dit la première action. Sur le bureau : créer un carton par le menu Fichier, ou ouvrir un carton ou un dossier d'instruments. Dans le navigateur : la page charge les instruments livrés, puis on ouvre un carton par le menu Fichier, ou on dépose un fichier `.book`.

**Nouveau carton.** L'instrument se choisit d'abord. Chaque carte porte le nom, puis la photo du paquet quand elle existe, puis le dessin du carton vu en travers : le papier, une bande par piste, la piste 0 sur le bord marqué. Les cartes partagent une même échelle, pour qu'un carton plus large se voie plus long. La largeur en millimètres est écrite à côté du mot Papier. Sous le papier, chaque carte montre une barre par jeu, de la note grave à la note aiguë, puis les percussions. La définition complète suit la carte choisie, avec la même photo, les tuyaux de chaque jeu, et les ordres de registre du carton. Le carton copie cette gamme. L'éditeur de gamme reste l'endroit où l'on change le papier ou les pistes. Le détail est dans [Instruments et gammes](functionnalities/instruments.md).

**Pendant le travail.** Chaque section a un titre et une phrase. Un champ a son libellé et son unité. Un outil de barre garde son indication au survol. Une commande indisponible reste visible, grisée, et le survol dit pourquoi : ouvrir un carton d'abord, ouvrir un dossier d'abord, la fenêtre de fichier est déjà ouverte. **Préférences** peut masquer les mots des barres. Le mot reste alors au survol, et les menus gardent toujours le mot.

**Partition.** Sous le carton, la partition est une lecture en portées des mêmes trous, peinte en Rust. GUIDOLib n'est pas liée. Le temps va vers la droite. Le carton reste la vue de fabrication. Un clic sur une note sélectionne le même trou. **Ce carton d'orgue** porte le titre, l'auteur, l'arrangeur, le genre, l'instrument et la description. La description est le brief d'arrangement. Les commandes **Octave aiguë**, **Octave grave**, **Notes piquées** et **Liaisons** s'appliquent à la sélection, chacune en une étape d'annulation. Le détail est dans [Staff score](10-staff-score.md).

**Capture.** La vue du haut est le film : l'image courante, et la fenêtre de prise posée dessus. La vue du bas est la reconstruction du carton entier : chaque image gardée est redressée, puis posée sur la bande selon l'avancement. C'est là que l'on voit le carton défiler sous la vidéo, et que l'on juge si les tranches se rejoignent. Une seule image redressée ne donne pas cette vue. Pendant cette construction, un indicateur et **Construction du carton** restent à côté du titre de la bande, avec le nombre d'images déjà posées. La bande se remplit au fur et à mesure : la première image gardée apparaît sur toute la longueur, puis les suivantes s'ajoutent jusqu'à la dernière. Un changement de poignée, de chevauchement ou de pas d'image abandonne cette reconstruction et la relance. On peut encore bouger le film et les poignées pendant qu'elle tourne. **Écrire l'image de livre** reconstruit ensuite la bande entière. **Détection auto**, à côté de Lecture, place l'origine, l'avancement et la largeur d'après le mouvement du carton, puis mesure le chevauchement sur les images redressées ; les poignées restent ensuite à glisser. À droite, avec la gamme et l'avancement, la jonction montre seulement la bande commune : on glisse jusqu'à ce que les trous se rejoignent, ou l'on règle **−1 px** et **+1 px**. **Focus jonction** donne cette bande à la colonne des images, à la place du film et de la bande. **Quitter le focus** les rend. **Détecter le chevauchement** mesure plusieurs paires, garde l'avancement du milieu, montre le plus petit et le plus grand, puis la bande se reconstruit. Les pistes de la gamme se dessinent sur la bande et sur le film, dans la fenêtre de prise. **Caler sur les trous** place Origin et Width pour que la première et la dernière rangée de trous tombent sur la première et la dernière piste. **Caler deux trous** demande un clic sur chacune de ces rangées. **Focus grille** donne le film à la colonne des images, avec les pistes et les poignées. Changer le pas d'image garde la vitesse du carton et met à jour le chevauchement. Deux poignées permettent d'élargir les images ou les paramètres, selon la taille de la fenêtre.

**Quand quelque chose échoue.** Le bandeau nomme le problème et la correction, au formulaire concerné. L'export PDF d'un carton trop large pour la page dit la largeur, la place disponible, et la page plus haute à prendre. La liste **Issues** nomme le trou trop court, l'écart trop court, ou le chevauchement, et dit quoi faire : allonger, déplacer, fusionner. Un clic sur la ligne amène ces trous à l'écran.

**États vides.** Une ligne nomme l'action suivante : peindre d'abord une étiquette, ouvrir d'abord une vidéo, glisser un bloc de Standard sur le graphe, choisir un échantillon.

**Mémoire.** La langue, les libellés de barre, les commandes d'export et le talon sont relus au lancement suivant. Un fichier illisible laisse le programme démarrer avec les valeurs par défaut.

**Textes hors de la fenêtre.**

| Texte | Ce qu'il accompagne |
|---|---|
| [CHANGELOG](../CHANGELOG.md) | Le passage depuis le studio Java : installation, menus, barres, scripts, PDF à 100 % |
| [README](../README.md) | Ce que le studio montre, la construction depuis les sources, et les commandes `aprint` |
| Guide de script, [français](https://barrelorgandiscovery.github.io/aprintproject-rust/) en premier, puis anglais, allemand, néerlandais | Le tutoriel Lua et la référence des noms |
| Pages d'accueil du site, dans les quatre langues | Le carton et la partition, l’essai dans le navigateur, et les exports en ligne de commande |

**Aide dans la fenêtre.** **À propos → Aide** ouvre `https://www.barrel-organ-discovery.org`. Le survol de la commande montre cette adresse. Le guide de script est lié depuis le changelog. La page d'accueil du guide de script dit encore que le dock Lua n'est pas dans le studio. Le changelog et la barre du carton décrivent ce dock : **Script** l'ouvre sous le carton.

## Écarts visibles dans l'existant

Ces points sont l'état actuel, pas une liste de travaux demandés.

- Le chrome du studio et celui de l'éditeur de modèle portent les mêmes valeurs dans deux copies.
- L'éditeur de modèle ouvert seul ne lit pas les préférences du studio. Sa langue vient de `--language`, sinon l'anglais.
- L'aide de la fenêtre ouvre le site de l'association. Le guide de script est un autre site.
- La page d'accueil du guide de script et le changelog ne disent pas la même chose sur le dock Lua.
- Les programmes en ligne de commande parlent anglais. Le studio traduit la phrase qui entoure leur erreur.
- L'écart 24 est défini dans le thème du studio et n'est encore posé par aucun panneau.
