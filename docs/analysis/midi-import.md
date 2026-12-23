# Import MIDI : analyse, correspondance, outil générique

Cette note prépare un outil générique d’import MIDI vers une gamme d’instrument limitée. Elle décrit l’existant, ce qu’une analyse doit produire, une vision de correspondance, des fenêtres, et un plan. C’est un document de travail. Elle ne change pas [Hearing and exchange](../../specs/functionnalities/hearing.md) (F-32).

Les mesures viennent des paquets de `data/repository`, de `Clairm1.mid` (tutoriel APrint), de `01.mid` déjà écrit pour une 49 Limonaire, et du prélude de Bach en do majeur. La numérotation APrint est celle du noyau : MIDI 60 s’écrit `C5`.

## Pourquoi l’import n’est pas un placement de hauteurs

Un fichier MIDI décrit une exécution : pistes, canaux, programmes, tempi, parfois une armure et des paroles. Un carton décrit une machine : pistes de notes groupées en jeux, percussions, registres, trous minimaux. Faire entrer le premier dans le second demande de décider quelles notes garder, où les poser, et ce que l’on accepte de perdre.

L’import actuel place chaque note sur la première piste de même hauteur MIDI, après une transposition globale et un repli d’octave optionnel. Ce placement suffit quand le fichier est déjà écrit pour la machine. Il laisse sans réponse les cas où la gamme n’a pas toutes les classes de hauteur, où un jeu n’a qu’une partie de l’octave, ou où le fichier porte plusieurs voix qu’il faut répartir entre basse, accompagnement et chant.

Trois faits lus sur les gammes livrées :

| Instrument | Notes | Classes présentes | Ce qui manque souvent |
|---|---|---|---|
| 52 Limonaire Fournier | 41, MIDI 48–89 | les douze, sur l’ensemble | la basse (`BASSE`, MIDI 48–59) n’a ni `C#`, ni `D#`, ni `F#`, ni `G#` ; l’accompagnement n’a pas de `G#` |
| 49 Limonaire | 46, MIDI 48–84 | `C C# D E F F# G A B` | `D#`, `G#`, `A#` absents de toute la gamme |
| 20 John Smith | 20, MIDI 53–86 | `C D D# E F G A A#` | `C#`, `F#`, `G#`, `B` |
| Ariston 24 touches | 24, MIDI 41–82 | `C D D# E F G A A# B` | `C#`, `F#`, `G#` |
| 52 Bruder 107 | 44, MIDI 36–89 | `C C# D E F F# G A A# B` | `D#`, `G#` ; chaque jeu a encore moins de classes |

Une 52 dite chromatique reste incomplète dès que l’on regarde un jeu. Une 49, une Ariston, une Bruder demandent un arrangement, pas seulement un décalage.

`Clairm1.mid` le montre. 1 046 notes, trois canaux, étendue MIDI 44–89, armure de cinq bémols, estimation en si bémol mineur. Sans transposition :

| Gamme | Notes qui trouvent une piste | Part |
|---|---|---|
| 52 Limonaire | 983 / 1 046 | 94 % |
| 49 Limonaire | 567 / 1 046 | 54 % |
| Ariston 24 | 607 / 1 046 | 58 % |
| 20 John Smith | 659 / 1 046 | 63 % |

Le classement actuel des transpositions (`rank_transpositions`, ±12 demi-tons, sans repli) donne −1 demi-ton sur la 52 (1 023 notes) et sur la 49 (905 notes), et −3 sur l’Ariston (881) et le John Smith (850). Le compte de notes posées monte. Il ne dit pas si la basse reste une basse, si l’accord de dominante a encore sa tierce, ni si le chant a été replié d’une octave au milieu d’une phrase.

Le fichier `01.mid` déjà préparé pour une 49 tient 3 722 notes sur 3 877, aussi bien sur la 49 que sur la 52 : les classes `D#`, `G#` et `A#` n’y figurent pas. L’analyse sert d’abord à reconnaître ce cas : fichier déjà dans la gamme, ou fichier à arranger.

## Ce que l’import fait aujourd’hui

Deux lecteurs MIDI coexistent.

`aprint-formats` (`scan_midi`, `fit_midi`, `import_midi_with`) alimente la fenêtre **Importer un MIDI**. Il retient les notes fermées (canal, touche, début, durée), les tempi et les signatures. Il ignore la vélocité, le numéro de piste SMF, le programme, l’armure, les noms de piste et les paroles. Une note encore ouverte en fin de fichier est omise. Le temps par défaut, sans événement de tempo, est 500 000 µs par noire (120 à la noire).

`aprint-pipeline` (`midi_read`) alimente les scripts et le graphe. Il retient en plus la vélocité, la piste SMF, les paroles KAR, le titre, le format et le nombre de pistes. L’armure est lue pour réécrire le fichier ; elle n’est pas exposée comme résultat d’analyse. `midi_holes` rappelle `import_midi` : même placement, transposition entière, pas de repli d’octave.

La fenêtre actuelle, 960 × 720, enchaîne quatre blocs : fichier, instrument, tenue sur la gamme, transposition. Elle affiche le nombre de notes, l’étendue, la durée, les hauteurs sans piste, la meilleure transposition, et le gain du repli. **Importer** écrit un nouveau carton. Le fichier MIDI reste tel quel.

Écarts utiles avec le studio Java (F-32), à garder en vue pour l’outil générique :

- le Java pose d’abord les notes sur une gamme virtuelle de 256 pistes, puis un traducteur `Midi vers {gamme}` ;
- plusieurs pistes de même hauteur reçoivent les trous à tour de rôle ; le Rust actuel garde la première piste ;
- le retard et la longueur standard d’une percussion s’appliquent à l’import Java ;
- chaque note omise devient une marque de note manquante sur le carton ;
- le Java suppose 60 à la noire tant qu’aucun tempo n’est lu ; le Rust suppose 120 ;
- un script du paquet peut remplacer le traducteur et demander des paramètres.

Le graphe a déjà un geste de correspondance manuelle : le distributeur MIDI découpe les notes par hauteur et par canal, le concentrateur les reçoit piste par piste sur une gamme. L’outil générique peut reprendre cette idée sans obliger à câbler 52 fils.

## Ce que l’outil générique doit permettre

Un même moteur sert la fenêtre du studio, un script, et plus tard une boîte du graphe. La personne voit l’analyse, choisit un mode, voit la correspondance, puis importe. Le carton produit reste un carton ordinaire : trous, tempi, signatures. Les paroles restent hors du `.book`, comme en F-32, sauf décision contraire.

Quatre familles de fichiers, reconnues plutôt que demandées d’emblée :

1. **Déjà pour cette machine.** Presque chaque note a une piste. Le travail est de vérifier, éventuellement fusionner les recouvrements, et importer.
2. **Même musique, autre hauteur ou autre octave.** Une transposition, un repli, ou les deux, font tenir l’essentiel. La 52 sur `Clairm1` est proche de ce cas.
3. **Gamme incomplète.** Des classes manquent, souvent par jeu. Il faut transposer vers l’armure de la machine, réduire des accords, ou déplacer une note vers la classe voisine encore musicale.
4. **Partition large.** Orchestre, piano chargé, percussions General MIDI, seize canaux. Il faut choisir les voix, les poser sur les jeux, et laisser le reste de côté.

Le mode n’est pas un assistant qui cache les chiffres. C’est un jeu de règles nommées, prérempli par l’analyse, que l’on peut changer avant d’importer.

## Analyse proposée

L’analyse se fait en trois couches. Chaque couche a un résultat stable, affichable, et utilisable par le placement. Une couche plus haute peut rester vide sans bloquer l’import : un fichier de cinq notes n’a pas besoin d’accords pour être posé.

### 1. Inventaire du fichier

Lu dès l’ouverture, sans gamme.

- format SMF 0, 1 ou 2, nombre de pistes, PPQ, durée ;
- pistes : nom, canaux, programmes, nombre de notes, étendue, densité ;
- canaux 0–15, canal 9 à part ;
- carte de tempo, signatures, armures (`KeySignature` : nombre d’altérations, majeur ou mineur) ;
- histogramme des hauteurs et des classes, notes de percussion à part ;
- vélocités, si l’on s’en sert plus tard pour préférer une voix ;
- paroles et titre KAR, pour le nom du carton.

Cette couche existe déjà en partie dans le pipeline. L’import studio devrait lire le même inventaire, pour que la fenêtre, le script et le graphe parlent des mêmes pistes et des mêmes canaux.

### 2. Profil de la gamme

Lu sur `Scale::profile`, plus le détail par jeu que le profil actuel ne donne pas encore : pour chaque groupe, l’ensemble des classes présentes, octave par octave.

À calculer pour l’import :

- classes présentes sur toute la gamme, et classes absentes ;
- pour chaque jeu, étendue, classes, trous d’octave (une classe présente en haut et absente en bas) ;
- pistes qui partagent une même hauteur, dans l’ordre où le Java les fait tourner ;
- codes de percussion présents, et codes General MIDI du fichier sans destination ;
- pistes de registre, laissées vides par le placement des notes, utiles plus tard si un programme ou une vélocité doit changer de jeu.

Le profil répond à : cette machine peut-elle jouer cette classe, dans ce jeu, à cette octave.

### 3. Analyse musicale

Elle aide à choisir le mode. Elle ne réécrit pas le fichier toute seule.

**Tonalité.** Trois sources, montrées ensemble, avec leur accord ou leur désaccord :

- l’armure du fichier, quand elle existe (`Clairm1` : cinq bémols) ;
- une estimation sur l’histogramme des classes, hors percussion (Krumhansl-Schmuckler ou équivalent), avec le second candidat ;
- la même estimation sur la seule ligne de basse, souvent plus nette.

Une tonalité unique pour tout le fichier est une moyenne. Quand le second candidat est proche, ou quand l’armure et l’estimation divergent, la fenêtre le dit et laisse la transposition au jugement de la personne. Une ligne de tonalité par sections (quelques mesures) vient ensuite, pour les fichiers qui modulent.

**Basse.** Candidats, du plus sûr au plus interprété :

- une piste ou un canal dont le nom, le programme (contrebasse, tuba, violoncelle) ou l’étendue désigne la basse ;
- à chaque fenêtre de temps, la note la plus grave hors percussion, tenue assez longtemps pour ne pas suivre un ornement ;
- sur un fichier déjà écrit pour orgue de Barbarie, les notes qui tomberont dans le jeu `BASSE` après placement.

La basse sert à trois décisions : où poser le jeu grave, quelle fondamentale garder dans un accord réduit, et si une transposition garde la marche harmonique.

**Accords.** Fenêtres calées sur la mesure quand une signature existe, sinon sur la noire ou la blanche selon le tempo. Pour chaque fenêtre : classes sonnantes, basse, nom d’accord quand deux classes au moins forment un accord reconnaissable, sinon « notes simultanées » sans nom forcé. La mélodie très ornée élargit l’accord ; l’affichage peut alors séparer voix supérieure et reste.

Les accords servent à voir ce qu’une gamme incomplète casse. Sur une 49, un accord de mi bémol majeur (`D#`) n’a pas de fondamentale. Transposer d’un demi-ton peut rendre l’accord jouable ; réduire l’accord en gardant quinte et tierce restante est une autre décision, visible dans la correspondance.

**Rôle des voix.** Proposition, jamais une vérité du fichier :

| Indice | Rôle proposé |
|---|---|
| canal 9 | percussion |
| piste ou canal grave, peu de notes simultanées | basse |
| notes simultanées, même rythme, milieu de l’étendue | accompagnement |
| voix supérieure, souvent monodique | chant |
| nom de piste `BASSE`, `CHANT`, `melody` | le nom, s’il est cohérent avec l’étendue |

Sur `Clairm1`, les trois canaux portent le même programme 10 et des noms `Track 1`… : le rôle se lit alors sur l’étendue et la polyphonie, pas sur le nom.

**Ce que l’analyse ne fait pas dans ce premier outil.** Pas de génération d’une nouvelle basse, pas de réharmonisation, pas de quantification qui déplace les débuts. Les temps du MIDI restent les temps du carton, comme aujourd’hui. Une quantification éventuelle serait un mode plus tard, avec aperçu.

## Modes d’import

Chaque mode est une règle de placement, empilable dans un ordre fixe. L’analyse propose un empilement ; la personne en change un cran.

Ordre proposé :

1. **Filtrer.** Pistes, canaux, percussion oui ou non, étendue utile.
2. **Répartir.** Correspondance voix → jeu, ou laisser toutes les notes mélodiques chercher n’importe quelle piste de même hauteur (comportement actuel).
3. **Transposer.** Décalage global en demi-tons. Le classement actuel reste, avec deux scores : notes posées, et notes posées dans le jeu prévu.
4. **Octave.** Repli vers une autre octave de la même classe, déjà présent. Ajouter : repli seulement hors du jeu, ou seulement pour la basse.
5. **Classe voisine.** Quand la classe manque sur la gamme, poser la classe diatonique la plus proche dans la tonalité retenue, ou omettre. Jamais en silence : chaque déplacement est une ligne de correspondance.
6. **Réduire.** Dans une fenêtre d’accord, garder au plus N notes (basse, chant, puis une note d’accompagnement), selon le nombre de pistes du jeu à cet instant.
7. **Percussion.** Code exact, ou table code fichier → code de la gamme (caisse claire 38 vers 40, par exemple).
8. **Contraintes machine.** Après placement, lister trous trop courts, silences trop courts, recouvrements. Fusionner les recouvrements reste une action explicite, comme aujourd’hui sur le carton.

Modes nommés, pour le premier écran de choix :

| Mode | Quand l’analyse le propose | Règles |
|---|---|---|
| Tenue directe | presque toutes les notes ont une piste, sans transposition | 1, 8 |
| Transposer | une transposition augmente nettement la tenue, tonalité stable | 1, 3, 8 |
| Transposer et replier | l’étendue dépasse la gamme, les classes tiennent | 1, 3, 4, 8 |
| Arranger pour gamme incomplète | des classes du fichier manquent sur la gamme | 1, 2, 3, 4, 5, 6, 8 |
| Choisir les voix | plus de canaux ou de polyphonie que la machine n’en porte | 1, 2, 3, 6, 7, 8 |

`Clairm1` vers la 52 : mode Transposer, éventuellement repli pour les notes sous MIDI 48. Vers la 49 : mode Arranger, parce que 479 notes n’ont pas de piste à la hauteur d’origine, et que −1 demi-ton en laisse encore 141.

Le score d’une proposition n’est pas seulement le nombre de notes posées. Trois nombres, toujours les trois :

- notes posées à la hauteur demandée, après transposition ;
- notes posées après repli ou classe voisine ;
- notes omises, dont celles dont le rôle était basse ou chant.

Une transposition qui pose plus de notes en envoyant la basse dans le chant est un moins bon arrangement qu’une tenue un peu plus basse qui garde les rôles.

## Vision de correspondance

La correspondance est le dessin où l’on voit, pour une note ou une classe, d’où elle vient et où elle irait. C’est la pièce centrale de l’outil. Les listes de hauteurs sans piste restent un résumé ; elles ne montrent pas le temps, ni le jeu, ni l’accord.

### Ce qu’une correspondance relie

À gauche, un élément MIDI. À droite, une destination de gamme. Au milieu, la règle qui a produit le lien.

| Élément MIDI | Destination | Lien |
|---|---|---|
| note (piste, canal, hauteur, début, durée) | piste de note ou de percussion | hauteur exacte, transposée, repliée, classe voisine, ou omise |
| classe de hauteur, toutes octaves | pistes de cette classe, par jeu | couverture : présente, absente, présente dans un autre jeu |
| voix ou canal | jeu (`BASSE`, `ACCOMPAGNEMENT`, `CHANT`, …) | répartition |
| code de percussion | piste `p35`, `p40`, … | table de batterie |
| fenêtre d’accord | ensemble des pistes tenues à cet instant | accord joué, accord réduit, accord cassé |

Chaque note importée garde la trace de son lien. Le carton n’a pas besoin de stocker cette trace dans le `.book` pour le premier outil : elle vit dans la fenêtre d’import, et dans le rapport après import (notes omises, notes déplacées).

### Dessin principal : deux portées de temps

Une vue unique, le temps de gauche à droite, comme le carton.

- **Bande haute : le MIDI.** Piano roll des notes retenues, couleur par voix proposée (basse, accompagnement, chant, percussion). Les notes omises restent visibles, en trait d’erreur.
- **Bande médiane : accords et basse.** Un nom d’accord par fenêtre, la fondamentale, la note de basse. Un changement de tonalité y figure s’il est détecté.
- **Bande basse : la gamme.** Les pistes de l’instrument, groupées comme sur le dessin de gamme déjà utilisé à l’écran (`scale_view`). Un trou prévu à l’endroit où la note serait perforée. La tête de lecture est commune aux trois bandes.

Cliquer une note MIDI allume sa destination. Cliquer une piste de gamme allume les notes qui s’y posent. Survol : hauteur d’origine, hauteur après règle, jeu, raison si la note est omise (`hors MIDI`, `percussion sans piste`, `hors étendue`, `absente de la gamme`, `écartée par la réduction`).

### Dessin de couverture : classes × jeux

Une grille, indépendante du temps, pour décider d’une transposition avant de lire toute la pièce.

- colonnes : les douze classes, dans l’ordre `C` … `B`, ou dans l’ordre de la tonalité retenue ;
- lignes : chaque jeu, puis la gamme entière ;
- case : nombre de pistes de cette classe dans ce jeu, ou vide ;
- par-dessus, en marques : combien de notes du fichier, après la transposition courante, demandent cette classe.

On voit d’un coup que la basse de la 52 n’a pas de `F#`, alors que le chant l’a. On voit qu’une 49 n’a pas de `D#` nulle part. Changer la transposition décale les marques du fichier sous les colonnes de la gamme.

### Dessin de tenue : avant / après

Pour chaque mode proposé, une ligne : notes posées, notes déplacées, notes omises, et le même trio restreint à la basse et au chant. La meilleure tenue actuelle (`+0 · 983`) devient une de ces lignes, avec le détail par jeu.

### Ce que la correspondance n’est pas

Ce n’est pas l’éditeur de carton. On n’y crée pas de trou à la main. Ce n’est pas le graphe : on n’y câble pas 52 sorties. Le graphe reste le moyen d’un arrangement entièrement manuel. La fenêtre d’import produit le même genre de résultat, avec des règles visibles.

## Fenêtres proposées

Chrome : thème clair, sections, un seul bouton principal par fenêtre, comme le reste du studio. Textes dans les quatre langues le jour où l’écran sera construit. Ici, les libellés sont en français pour la revue.

Priorité, dans toute fenêtre d’import : d’abord la tenue du fichier sur la machine choisie, ensuite la règle qui change cette tenue, ensuite le détail. L’action principale est **Importer**, et seulement quand un fichier et une gamme sont là.

### Fenêtre A — Import (parcours court)

Pour un fichier déjà proche de la machine. C’est l’actuelle fenêtre, élargie de la couverture et du mode.

```
Importer un MIDI                                          [fichier] [instrument]
─────────────────────────────────────────────────────────────────────────────
Fichier     Clairm1.mid · 1 046 notes · G#3 à F7 · 3 canaux · si bémol mineur
Instrument  52 Limonaire Fournier · 41 notes · C4 à F7 · jeux BASSE ACC CHANT

Tenue       983 posées · 63 sans piste          Mode proposé : Transposer
            [grille classes × jeux, marques du fichier]

Mode        ( ) Tenue directe  (•) Transposer  ( ) Replier  ( ) Arranger
Transposition  [ −1 ]     Repli d’octave [ ]

[Importer]   [Correspondance…]   [Annuler]
```

**Correspondance…** ouvre la fenêtre B sans importer. **Importer** reste possible depuis A quand la tenue suffit.

Ordre de lecture : fichier et instrument, puis le compte de tenue, puis le mode. Le bouton rempli est **Importer**.

### Fenêtre B — Correspondance

La fenêtre de travail. Assez large pour les trois bandes (MIDI, accords, gamme).

```
Correspondance · Clairm1.mid → 49 Limonaire
Tonalité  armure 5 bémols · estimation si bémol mineur · second fa mineur
Mode      Arranger     Transposition −1     Réduction : garder basse + chant + 1

[ piano roll MIDI, voix en couleurs          tête de lecture ]
[ accords : Bbm | Gb | …     basse : Bb  F  … ]
[ pistes de gamme, trous prévus, notes omises en marque ]

Note choisie  Track 2 · canal 1 · D#5 · 12,40 s · 0,31 s
Lien          transposée D5 · jeu CHANT · piste 12 · classe voisine : non

[Importer]   [Revenir à l’import]   [Écouter la sélection]
```

Filtres au-dessus du piano roll : voix, canal, seulement les notes omises, seulement les notes déplacées. **Écouter** joue le placement prévu, pas le fichier brut, pour entendre l’arrangement.

### Fenêtre C — Voix et jeux

Ouverte depuis B, ou depuis le mode Arranger / Choisir les voix. Une ligne par piste ou canal MIDI.

```
Voix MIDI                         Jeu de destination
Track 1  canal 0  131 notes  G#3–C5     →  BASSE
Track 2  canal 1  437 notes  C4–F6      →  ACCOMPAGNEMENT
Track 3  canal 2  478 notes  F4–F7      →  CHANT
canal 9  percussion                     →  table des codes…

[Appliquer la répartition]
```

La proposition suit l’analyse des rôles. Changer une ligne recalcule la tenue. Les pistes de registre restent hors de cette table.

### Fenêtre D — Table de percussion

Seulement si le fichier a un canal 9 ou des codes hors notes. Lignes : code fichier, nom General MIDI, nombre de coups, destination sur la gamme (code présent, autre code, omettre).

### Fenêtre E — Rapport après import

Le carton s’ouvre, comme aujourd’hui. Un rapport reste disponible : notes posées, déplacées, omises, recouvrements, trous trop courts. Les marques de notes manquantes du Java peuvent revenir ici, sur la piste la plus proche, si l’on décide de les rétablir.

### Fenêtre F — Même moteur, autres portes

- Script : `midi_scan`, `midi_analyze`, `midi_fit` rendent les mêmes tables que la fenêtre, avant `midi_holes`.
- Graphe : une boîte **Analyse MIDI** (tonalité, voix, accords) et une boîte **Correspondance** (règles, aperçu), à côté du distributeur actuel.
- Ligne de commande : `aprint import-midi --analyze` écrit le rapport sans ouvrir de carton.

Le parcours court (fenêtre A) reste le chemin de **Fichier → Importer un MIDI…**. La correspondance s’ouvre quand on la demande, ou quand l’analyse propose Arranger ou Choisir les voix.

## Plan

Chaque étape laisse l’import actuel utilisable. Rien n’exige de changer le format `.book`.

### Étape 0 — Décisions

Trancher les questions en fin de note. Écrire ensuite la conception dans `specs/functionnalities/hearing.md` seulement pour ce qui devient le comportement du produit.

### Étape 1 — Un inventaire commun

Un seul relevé de fichier, partagé par formats, pipeline et studio : pistes, canaux, programmes, armure, vélocité, noms. La fenêtre actuelle affiche pistes et canaux. Aucun nouveau mode de placement.

Livrable : `scan` enrichi, tests sur un format 1 à plusieurs pistes, KAR inchangé.

### Étape 2 — Profil d’import de la gamme

Classes par jeu, pistes de même hauteur, codes de percussion. La grille classes × jeux s’affiche dans la fenêtre actuelle, sans encore déplacer de notes.

Livrable : profil, grille, tests sur 52 Limonaire, 49 Limonaire, Ariston 24.

### Étape 3 — Analyse musicale minimale

Tonalité (armure + estimation + second candidat), ligne de basse par fenêtre de temps, accords nommés quand ils sont stables. Affichage dans la fenêtre A, sous la tenue. Aucune note n’est encore déplacée par l’analyse.

Livrable : résultats stables sur `Clairm1`, prélude de Bach, `01.mid` de 49. Un fichier trop court affiche « trop peu de notes pour une tonalité ».

### Étape 4 — Correspondance en lecture

Fenêtre B : piano roll, accords, pistes de gamme, lien d’une note vers une piste, avec les règles actuelles (transposition, repli). Toujours pas de classe voisine ni de réduction.

Livrable : clic MIDI → piste, clic piste → notes, notes omises visibles dans le temps.

### Étape 5 — Modes et règles nouvelles

Répartition voix → jeu, classe voisine, réduction d’accord, table de percussion. Score à trois nombres. Modes proposés par l’analyse, modifiables.

Livrable : `Clairm1` vers 49 avec un arrangement dont la tenue et les omissions sont visibles avant import. Tests de placement déterministes.

### Étape 6 — Rapport, scripts, graphe

Rapport après import. Fonctions Lua d’analyse et de tenue. Boîtes de graphe si le studio en a encore besoin une fois la fenêtre en place. Aligner tempo par défaut, rotation des pistes de même hauteur, retard de percussion, avec F-32, si ces écarts sont encore ouverts.

### Étape 7 — Hors premier outil

Quantification, registration automatique, paroles sur le carton, réécriture du MIDI arrangé, import par lot. À n’ouvrir qu’après usage réel des étapes 1 à 6.

## Questions pour la prochaine décision

1. L’analyse musicale (tonalité, accords, basse) doit-elle seulement proposer un mode, ou aussi préremplir la transposition dès l’ouverture du fichier ?
2. Sur une gamme incomplète, la classe voisine est-elle un mode acceptable, ou toute note sans piste exacte doit-elle rester omise, comme aujourd’hui ?
3. La répartition voix → jeu est-elle dans le premier outil, ou le placement continue-t-il de chercher n’importe quelle piste de même hauteur, tous jeux confondus ?
4. Le score qui classe les transpositions reste-t-il le nombre de notes posées, ou passe-t-il aux trois nombres (posées, déplacées, omises) avec un poids plus fort sur basse et chant ?
5. Le tempo par défaut sans événement MIDI reste-t-il 120 à la noire (Rust actuel) ou revient-il à 60 (Java, F-32) ?
6. Les marques de notes manquantes sur le carton doivent-elles revenir, comme dans le Java ?
7. Plusieurs pistes de même hauteur doivent-elles à nouveau recevoir les trous à tour de rôle ?
8. La correspondance est-elle une seconde fenêtre, ou le bas de la fenêtre d’import actuelle ?
9. Un fichier déjà dans la gamme (comme `01.mid` pour une 49) doit-il sauter le choix de mode et n’afficher que la tenue directe ?
10. L’outil écrit-il seulement un carton, ou aussi un MIDI arrangé, pour retravailler le fichier hors d’APrint ?

## Sources

- `crates/aprint-studio/src/midi_import.rs` : fenêtre actuelle, transposition, repli, classement.
- `crates/aprint-formats/src/midi.rs` : lecture, placement, `fit_midi`, `rank_transpositions`.
- `crates/aprint-pipeline/src/midi_events.rs` : lecture riche (piste, vélocité, paroles, armure pour réécriture).
- `crates/aprint-kernel/src/profile.rs` : faits de gamme déjà comptés, sans classes par jeu.
- `specs/functionnalities/hearing.md` : F-32, traducteur Java, marques, tempo 60.
- `data/models/midi-to-52-limonaire.model` : distributeur MIDI et concentrateur, correspondance câblée.
- Gammes : `data/repository/*.instrumentbundle`.
- MIDI : tutoriel `Clairm1.mid`, `rd2/out/limonaire49/scores/01.mid`, prélude de Bach.
