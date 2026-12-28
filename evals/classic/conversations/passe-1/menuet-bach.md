# Bach, Menuet en sol BWV Anh. 114

Tâche : enrichir l'accompagnement. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/BachJS/BWVAnh114/anna-magdalena-04/anna-magdalena-04.mid (Public Domain).

## Tour 1 (24 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/bach-minuet-g-major.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

Le fichier `bach-minuet-g-major.mid` convient au **42 Type Odin** sans note manquante, avec une transposition de **+5 demi-tons**.

**Fichier.** 204 notes, canaux 0 et 1, aucune percussion. Durée environ 41,1 s. Étendue MIDI 43–83. Armure : 1 dièse, majeur (sol majeur).

**Couverture sur le 42 Type Odin** (gamme 42 Odin, basse + chant, chromatique). Transpositions classées :

| Demi-tons | Notes placées | Manquantes | Basse sur piste de basse |
|---|---|---|---|
| **+5** | **204** | **0** | 18 / 138 |
| +6 | 204 | 0 | 13 / 138 |
| +3 | 202 | 2 | 30 / 138 |
| +4 | 202 | 2 | 30 / 138 |
| +7 | 202 | 2 | 13 / 138 |
| +8 | 202 | 2 | 10 / 138 |
| +1 | 201 | 3 | 39 / 138 |
| +2 | 201 | 3 | 39 / 138 |

Le repli d’octave ne place pas plus de notes : à +5, les 204 sont déjà sur la gamme. Aucune hauteur ne reste hors échelle.

**Proposition.** **+5 demi-tons** (sol majeur vers do majeur). C’est le meilleur score (204/204), puis le plus petit décalage parmi les transpositions complètes, et il met plus de basses sur la piste de basse que +6 (18 contre 13). L’étendue devient MIDI 48–88, dans la basse (48–59) et le chant (60–89) de cet orgue. Pages utilisées : *Petits orgues de rue › Gammes courantes* et *Gammes livrées › Gammes utilisables comme repère* (non relues : à vérifier à l’oreille ou avec un arrangeur).

Je n’importe pas tant que vous n’avez pas accepté. Voulez-vous que j’importe à **+5** ?

_Carton après ce tour : 0 trous._

## Tour 2 (7 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

L'import est fait. Le carton **bach-minuet-g-major** est ouvert sur le **42 Type Odin**, transposé de **+5** demi-tons.

- 204 trous écrits, autant que de notes du fichier
- 0 note hors gamme
- pas de repli d'octave

Le carton n'est pas encore enregistré (pas de chemin). Dites-moi si vous voulez l'enregistrer, l'écouter, ou le travailler.

_Carton après ce tour : 204 trous._

## Tour 3 (178 s)

**Demande** : La basse est maigre. Propose-moi des façons d'enrichir l'accompagnement des 8 premières mesures, sans rien écrire pour l'instant.

**Outils** : `query holes`, `query scale`, `query holes`, `query holes`, `query holes`, `query holes`

**Réponse** :

Sur les huit premières mesures, la basse est presque vide : un seul trou du groupe BASSE, un sol3 croche au 2e temps de la mesure 8. Le reste de l’accompagnement est une tenue isolée dans le grave du CHANT. Rien n’est écrit.

Le carton est en do majeur après le +5. Le 42 Type Odin n’a que BASSE (do3–si3, chromatique) et CHANT (do4–mi6). Pas de groupe d’accompagnement. Pages utilisées : *Petits orgues de rue › Ce que l’instrument impose*, *› Méthode › 4. Écrire la basse*, *› Gammes courantes*. Ces pages ne sont pas relues : à vérifier à l’oreille ou avec un arrangeur.

**Ce qui sonne déjà**

| Mesure | Notes présentes | Lecture |
|---|---|---|
| 1 | do4, mi4, sol4 (temps 1–2), puis ré4 (temps 3) ; chant sol5–fa5 | Do majeur. Le ré du temps 3 peut rester une note de passage. |
| 2 | mi4 tenu ; chant sol5, do5, do5 | Do majeur. Seule la tierce est tenue. |
| 3 | fa4 tenu ; chant la5–si5 | Fa majeur (IV), plus probable que ré mineur : le fa est la note tenue, et la mesure 4 revient à do. |
| 4 | mi4 tenu ; chant do6, do5 | Do majeur, sans fondamentale en basse. |
| 5 | ré4 tenu ; chant fa5–ré5 | Ré mineur (ii). Un sol (V) serait possible, mais aucun sol ni si ne sonne. |
| 6 | do4 tenu ; chant mi5–do5 | Do majeur. |
| 7 | sol4+si4, puis mi4, puis do4 | Sol (V) au temps 1, do (I) au temps 3. Le mi du temps 2 est de passage. |
| 8 | sol4, ré5 tenu, sol3 croche, puis fa–mi–ré | Sol septième (sol, ré, fa). Le fa peut n’être qu’une croche de passage : les deux lectures sont proches. |

La gamme peut jouer toutes ces classes en BASSE. Elle ne peut pas descendre sous do3, ni monter au-dessus de mi6, ni ouvrir un troisième jeu.

**Trois façons d’enrichir, sans empiler un grand accord tenu** (la réserve d’air est limitée ; fondamentale d’abord, quinte ensuite, tierce en dernier).

1. **Fondamentales seules, groupe BASSE.** Une note par mesure, la basse porte le rythme, les tenues du CHANT restent. do3 (mes. 1, 2, 4, 6), fa3 (mes. 3), ré3 (mes. 5), sol3 puis do3 (mes. 7), sol3 au temps 1 (mes. 8, en plus de la croche déjà là). On laisse les tierces de côté. Rien de cela ne manque à la gamme.

2. **Fondamentale et quinte, groupe BASSE, rythme de menuet** (temps 1 et 3). Mêmes fondamentales, plus sol3 sous le do, do3 sous le fa, la3 sous le ré, ré3 sous le sol. On ne rajoute pas la tierce : elle sonne déjà dans le CHANT (mi4, fa4, si4). Le si3 de la mesure 8, tierce du sol, peut être ajouté ou laissé de côté.

3. **Descendre les tenues d’une octave vers la BASSE, sans les doubler.** do4→do3, mi4→mi3, fa4→fa3, ré4→ré3, sol4→sol3. Le chant aigu se détache, et on n’ajoute pas de notes : on déplace la même classe. La mesure 2 ne garderait alors que mi3, la tierce ; pour cette mesure, mieux vaut la traiter comme l’option 1 (do3) plutôt que de déplacer le mi.

Je ne transpose pas ces ajouts : ils sont déjà dans l’octave de basse de l’orgue. Un octave plus bas est impossible.

Laquelle gardez-vous, 1, 2 ou 3 ? Uniquement le groupe BASSE, ou aussi des quintes au CHANT grave ? Et pour le temps 3 de la mesure 1, on reste sur do, ou on ajoute le ré de passage ?

_Carton après ce tour : 204 trous._

## Tour 4 (78 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `query help`, `command hole.add_many`

**Écriture** : `hole.add_many`, appliquée

**Réponse** :

L'option 1 est écrite : 9 trous au groupe BASSE, fondamentales seules. Le carton passe de 204 à 213 trous. Annuler restaure le carton.

- Mesure 1 : do3, un peu raccourci pour laisser un écart avant le do suivant. Pas de ré de passage.
- Mesure 2 : do3.
- Mesure 3 : fa3.
- Mesure 4 : do3.
- Mesure 5 : ré3.
- Mesure 6 : do3.
- Mesure 7 : sol3 sur les temps 1–2, puis do3 au temps 3.
- Mesure 8 : sol3 au temps 1, raccourci pour ne pas toucher le sol3 déjà présent au temps 2.

Les tierces et les quintes n'ont pas été ajoutées.

_Carton après ce tour : 213 trous._

## Tour 5 (183 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query checks`, `query holes`, `query help`, `query holes`, `view studio`, `query holes`, `query holes`, `view studio`

**Réponse** :

Le contrôle signale **16 chevauchements**, et rien d’autre : pas de trou trop court, pas d’écart trop court. Aucun des 9 trous ajoutés n’y figure. La tête de lecture est sur le premier, le trou **155**.

**Depuis l’import, seuls 9 trous ont été ajoutés.** Le carton passe de 204 à 213 trous. Les 204 trous importés sont inchangés : mêmes pistes, mêmes hauteurs, mêmes instants. Titre, instrument, longueur (41 142 816 µs) et transposition +5 n’ont pas bougé. Ces 9 trous sont le dernier pas d’édition : Annuler les retire et restaure le carton importé.

Tous sont au groupe **BASSE** :

| Trou | Piste | Note | Début (µs) | Durée (µs) |
|---|---|---|---|---|
| 205 | 0 | do3 | 0 | 1 269 046 |
| 206 | 0 | do3 | 1 285 713 | 1 285 713 |
| 207 | 4 | fa3 | 2 571 426 | 1 285 713 |
| 208 | 0 | do3 | 3 857 139 | 1 285 713 |
| 209 | 1 | ré3 | 5 142 852 | 1 285 713 |
| 210 | 0 | do3 | 6 428 565 | 1 285 713 |
| 211 | 5 | sol3 | 7 714 278 | 857 142 |
| 212 | 0 | do3 | 8 571 420 | 428 571 |
| 213 | 5 | sol3 | 8 999 991 | 411 904 |

Le 213 finit à 9 411 895 µs, juste avant le sol3 déjà importé (trou 46, piste 5, début 9 428 562). Pas de contact.

**Les 16 chevauchements viennent de l’import.** Ce sont 8 paires du CHANT qui se touchent : l’un finit à la microseconde où le suivant commence.

- Piste 14, mi4 : trous **155**, **158**
- Piste 15, fa4 : trous **162**, **165**
- Piste 22, do5 : trous **11**, **12** ; **21**, **22** ; **60**, **62** ; **73**, **76**
- Piste 24, ré5 : trous **127**, **129**
- Piste 29, sol5 : trous **150**, **152**

Je n’ai rien fusionné.

_Carton après ce tour : 213 trous._
