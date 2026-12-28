# Bach, Menuet en sol BWV Anh. 114

Tâche : enrichir l'accompagnement. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/BachJS/BWVAnh114/anna-magdalena-04/anna-magdalena-04.mid (Public Domain).

## Tour 1 (11 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/bach-minuet-g-major.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

Le fichier `bach-minuet-g-major.mid` est prêt pour le 42 Type Odin. Je ne l’importe pas encore.

**Fichier**
- 204 notes, 2 canaux, aucune percussion
- étendue MIDI 43–83
- tonalité : Sol majeur (1 dièse)
- durée : environ 41,1 s

**Gamme**
Le 42 Type Odin est chromatique : basse 48–59, chant 60–89. Le fichier descend sous la basse (43). Le repli d’octave place les 204 notes sur la gamme.

**Transpositions** (plus de notes placées, puis plus petit décalage)
| Demi-tons | Placées | Manquantes | Basse sur la basse | Avec repli |
|---|---|---|---|---|
| **+5** | **204** | **0** | 18 / 138 | 204 |
| +6 | 204 | 0 | 13 / 138 | 204 |
| +3 | 202 | 2 | 30 / 138 | 204 |
| +4 | 202 | 2 | 30 / 138 | 204 |
| +7 | 202 | 2 | 13 / 138 | 204 |
| +8 | 202 | 2 | 10 / 138 | 204 |

**Proposition**
**+5 demi-tons**, sans repli forcé : les 204 notes tombent sur la gamme, aucune hauteur ne manque. Le menuet passe de Sol majeur en Do majeur, tonalité complète sur cette gamme (basse et chant chromatiques).

+6 place aussi tout, mais moins de notes de basse tombent sur le groupe BASSE (13 contre 18). +3 et +4 en placent davantage sur la basse (30), mais laissent 2 notes hors gamme.

La basse du fichier est très présente (138 notes) : même à +5, seulement 18 tombent dans le registre BASSE. Le reste montera au chant. On pourra le retravailler après l’import.

Dites oui pour importer à +5, ou indiquez un autre décalage.

_Carton après ce tour : 0 trous._

## Tour 2 (13 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

Le menuet est importé sur le **42 Type Odin**, transposé de **+5 demi-tons** (Sol majeur vers Do majeur).

- **204** trous, aucune note hors gamme
- pas de repli d’octave
- carton : *bach-minuet-g-major*

La basse du fichier reste surtout dans le chant : seulement une partie tombe sur le groupe BASSE. On peut la revoir ensuite, si vous voulez.

_Carton après ce tour : 204 trous._

## Tour 3 (134 s)

**Demande** : La basse est maigre. Propose-moi des façons d'enrichir l'accompagnement des 8 premières mesures, sans rien écrire pour l'instant.

**Outils** : `query holes`, `query scale`, `query holes`, `query book`

**Réponse** :

Les huit premières mesures vont de 0 à 10,3 s (noire de 428 571 µs, mesure à 3/4). Rien n’est écrit. Le 42 Type Odin n’a que BASSE (do3–si3, chromatique) et CHANT (do4–fa6) : pas de registre d’accompagnement. C’est un petit orgue de rue, à confirmer. La page *Petits orgues de rue* n’est pas relue : à vérifier à l’oreille ou avec un arrangeur. Elle rappelle que la basse porte le rythme, qu’un gros accord tenu vide l’air, et — c’est une déduction de cette page, pas un fait sourcé — qu’on varie la densité plutôt que le timbre.

Dans ce passage, une seule note de BASSE : sol3, croche, 2e temps de la mesure 8. Le reste de « l’accompagnement » est tenu dans le chant.

| Mesure | Déjà là | Lecture |
|---|---|---|
| 1 | do4, mi4, sol4, chant sol5–fa5 | do majeur, basse absente |
| 2 | mi4 tenu, sol5, do5, do5 | do majeur, 1er renversement |
| 3 | fa4 tenu, chant la5…si5 | fa majeur ; le si5 final est de passage |
| 4 | mi4 tenu, do6, do5 | comme la mesure 2 |
| 5 | ré4 tenu, fa5–sol5–fa5–mi5–ré5 | deux lectures proches : ré mineur (le la manque) ou sol7 (le si manque) |
| 6 | do4 tenu, chant qui redescend | do majeur |
| 7 | sol4+si4, puis mi4+do5, puis do4 | sol majeur au 1er temps, do ensuite |
| 8 | sol4+ré5, sol3 déjà en croche, puis fa4–mi4–ré4 | sol, ou sol7 à cause du fa |

La gamme peut jouer toutes ces classes. Elle ne peut pas descendre sous do3, ni séparer l’accord du chant par un autre timbre.

**1. Fondamentales à la BASSE, une par mesure.** Groupe BASSE seulement. Mesures 1, 2, 4 et 6 : do3 (piste 0). Mesure 3 : fa3 (piste 4). Mesure 5 : ré3 (piste 1) si on lit ré mineur. Mesure 7 : sol3 au 1er temps (piste 5), do3 au 3e. Mesure 8 : sol3 sur le temps, arrêté avant le sol3 déjà présent. On laisse les tierces déjà au chant. Léger, la basse marque le pas. C’est le choix le plus adapté à ce petit orgue.

**2. Fondamentale et quinte à la BASSE, en noires.** Même basses, plus sol3 aux mesures 1, 2, 4 et 6, la3 (piste 7) à la mesure 3, la3 à la mesure 5 si ré mineur, ré3 avec le sol3 des mesures 7 et 8. Plus plein, mais deux tuyaux graves en plus : à tenir court pour l’air.

**3. Ne rien ajouter à la BASSE.** Compléter seulement au CHANT les degrés absents, en valeurs plus courtes que le chant : la4 à la mesure 5, si3 ou si4 n’est pas nécessaire au chant (le si4 est déjà là mesure 7). Le timbre ne distingue pas l’accord de la mélodie. Je le déconseille ici.

Pour les mesures 2 et 4, do3 (état fondamental) ou mi3 (piste 3, on garde le renversement) sont tous deux jouables. Pas de transposition utile : le carton est déjà en do, et cette gamme est chromatique.

Quelle option, do ou mi aux mesures 2 et 4, et ré mineur ou sol7 à la mesure 5 ?

_Carton après ce tour : 204 trous._

## Tour 4 (31 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `command hole.add_many`

**Écriture** : `hole.add_many`, appliquée

**Réponse** :

L’option 1 est écrite : **9** trous ajoutés à la BASSE, le carton passe de 204 à **213** trous. Le chant n’a pas bougé. Annuler restaure le carton.

| Mesure | Note | Piste | Départ |
|---|---|---|---|
| 1, 2, 4, 6 | do3 | 0 | temps 1 |
| 3 | fa3 | 4 | temps 1 |
| 5 | ré3 | 1 | temps 1 (ré mineur) |
| 7 | sol3, puis do3 | 5, puis 0 | temps 1 et temps 3 |
| 8 | sol3 | 5 | temps 1, arrêté avant le sol3 déjà là |

Chaque note dure une noire, sauf le sol3 de la mesure 8, un peu plus court pour ne pas chevaucher le trou existant. Les mesures 2 et 4 sont en état fondamental (do3, pas mi3).

_Carton après ce tour : 213 trous._

## Tour 5 (265 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query checks`, `query book`, `query holes`, `query holes`, `query holes`, `view studio`, `query holes`, `query holes`, `query holes`

**Réponse** :

Depuis l'import, une seule chose a changé : **9** trous de basse ajoutés. Le carton est passé de 204 à **213** trous. Le titre, l'instrument, la gamme, la vitesse (60 mm/s) et la durée (41 142 816 µs) sont inchangés. Les 204 trous importés, numéros 1 à 204, sont toujours là. Annuler retire ces 9 trous.

| Id | Mesure | Note | Piste | Départ (µs) | Durée (µs) |
|---|---|---|---|---|---|
| 205 | 1 | do3 | 0 | 0 | 428 571 |
| 206 | 2 | do3 | 0 | 1 285 713 | 428 571 |
| 207 | 3 | fa3 | 4 | 2 571 426 | 428 571 |
| 208 | 4 | do3 | 0 | 3 857 139 | 428 571 |
| 209 | 5 | ré3 | 1 | 5 142 852 | 428 571 |
| 210 | 6 | do3 | 0 | 6 428 565 | 428 571 |
| 211 | 7, temps 1 | sol3 | 5 | 7 714 278 | 428 571 |
| 212 | 7, temps 3 | do3 | 0 | 8 571 420 | 428 571 |
| 213 | 8, temps 1 | sol3 | 5 | 8 999 991 | 378 571 |

Le sol3 de la mesure 8 s'arrête à 9 378 562 µs, soit 50 000 µs (3 mm) avant le sol3 importé n° 46. Aucun des 9 trous ne touche un trou déjà présent.

**Contrôle : 16 chevauchements**, tous au chant, tous venus de l'import. Ce sont 8 paires collées (la fin de l'un est le début de l'autre, écart 0). Aucun des trous 205 à 213 n'y figure. Le premier cité, le 155, est affiché.

| Piste | Note | Trous | Départ du second (µs) |
|---|---|---|---|
| 22 | do5 | 11 et 12 | 2 142 855 |
| 22 | do5 | 21 et 22 | 4 714 281 |
| 22 | do5 | 60 et 62 | 12 428 559 |
| 22 | do5 | 73 et 76 | 14 999 985 |
| 14 | mi4 | 155 et 158 | 31 714 254 |
| 15 | fa4 | 162 et 165 | 32 999 967 |
| 24 | ré5 | 127 et 129 | 25 714 260 |
| 29 | sol5 | 150 et 152 | 30 857 112 |

Le contrôle nomme d'abord 155, 158, 162, 165, 11, 12, 21 et 22. Les huit autres sont les paires du même type lues dans les trous. Rien n'a été fusionné.

_Carton après ce tour : 213 trous._
