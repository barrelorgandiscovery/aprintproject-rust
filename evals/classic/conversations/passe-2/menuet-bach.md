# Bach, Menuet en sol BWV Anh. 114

Tâche : enrichir l'accompagnement. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/BachJS/BWVAnh114/anna-magdalena-04/anna-magdalena-04.mid (Public Domain).

## Tour 1 (16 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/bach-minuet-g-major.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

Le fichier `bach-minuet-g-major.mid` tient entièrement sur le **42 Type Odin** avec un décalage de **+5 demi-tons**. Je n’importe pas encore : dites-moi si vous acceptez cette transposition.

**Fichier**
- 204 notes, canaux 0 et 1, aucune percussion
- Durée d’environ 41 s
- Étendue MIDI 43–83
- Armure : 1 dièse, majeur (sol majeur)

**Couverture sur le 42 Type Odin** (gamme chromatique, basse et chant seulement — page *Petits orgues de rue › Gammes courantes*, non relue : à vérifier à l’oreille ou avec un arrangeur)
- Meilleure transposition : **+5**
- 204 notes placées, **0** note hors gamme
- Aucune hauteur non couverte
- Le repli d’octave n’ajoute rien : 204 notes déjà placées sans repli
- Notes de basse : 138, dont 18 tombent sur la piste de basse

**Classement**
1. **+5** — 204/204, 0 manquante, 18 basses sur la basse
2. **+6** — 204/204, 0 manquante, seulement 13 basses sur la basse
3. **+3** et **+4** — 202/204, 2 manquantes, mais 30 basses sur la basse

Je propose **+5** : tout le fichier est couvert, et c’est le plus petit décalage parmi les transpositions complètes. Sol majeur devient do majeur. L’étendue passe de 43–83 à 48–88, ce qui colle au bas de la basse de l’Odin (48).

Si vous acceptez **+5**, j’importe le carton et vous pourrez le retravailler.

_Carton après ce tour : 0 trous._

## Tour 2 (6 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

L’import est fait. Le carton **bach-minuet-g-major** est ouvert sur le **42 Type Odin**, transposé de **+5** demi-tons.

- 204 trous
- 0 note hors gamme
- pas de repli d’octave

Le carton n’est pas encore enregistré. Vous pouvez le retravailler ; **Annuler** rétablit le carton.

_Carton après ce tour : 204 trous._

## Tour 3 (237 s)

**Demande** : La basse est maigre. Propose-moi des façons d'enrichir l'accompagnement des 8 premières mesures, sans rien écrire pour l'instant.

**Outils** : `query holes`, `query holes`, `query holes`, `query holes`

**Réponse** :

Rien n'est écrit. Sur les huit premières mesures, la basse ne joue qu'une croche de sol3, au temps 2 de la mesure 8 (trou 46). Tout le reste est au CHANT. Synthèse : le rythme se groupe en 3/4, la noire vaut environ 429 ms.

| Mesure | Ce qui sonne | Lecture |
|---|---|---|
| 1 | do4, mi4, sol4 (temps 1–2) ; sol5, do5, ré5 ; au temps 3, ré4, mi5, fa5 | Do majeur aux temps 1–2. Le temps 3 (ré, fa) est un passage, pas un accord net. |
| 2 | mi4 tenu ; sol5, do5, do5 | Do majeur. La fondamentale n'est qu'au chant. |
| 3 | fa4 tenu ; la5, fa5, sol5, la5, si5 | Fa majeur (fa+la). Le do manque. Le si5 final est une sensible, pas une basse. |
| 4 | mi4 tenu ; do6, do5, do5 | Do majeur incomplet : sol absent. |
| 5 | ré4 tenu ; fa5, sol5, fa5, mi5, ré5 | Deux lectures proches : Sol7 (ré+fa, si absent) ou ré mineur (la absent). |
| 6 | do4 tenu ; mi5, fa5, mi5, ré5, do5 | Do majeur. Sol absent. |
| 7 | temps 1 : sol4+si4 ; temps 2–3 : mi4, do5, ré5, do4, mi5 | Deux lectures proches : Sol au temps 1, puis Do ; ou pédale de sol. Deux notes finales sont trop courtes pour porter un accord. |
| 8 | ré5 tenu ; sol4 ; sol3 (croche) ; fa4, mi4, ré4 | Sol. Le do n'y est pas. |

L'échelle ouverte confirme un petit orgue de rue : BASSE chromatique do3–si3, CHANT do4–fa6, pas de groupe d'accompagnement. On varie les notes, on ne plaque pas des masses. Page *Petits orgues de rue › Méthode › 4. Écrire la basse* et *› Ce que l'instrument impose* (non relue : à vérifier à l'oreille ou avec un arrangeur) : fondamentale d'abord, quinte ensuite, tierce en dernier ; un gros accord tenu vide la réserve d'air.

La gamme peut jouer tous les degrés ci-dessous. Elle ne peut pas descendre sous do3, ni fournir une seconde octave de basse, ni un registre d'accompagnement.

**Option 1 — une fondamentale à la BASSE, temps fort.** Le chant ne bouge pas. C'est le plus proche de l'orgue de rue.
- M1 : do3, temps 1–2 seulement. Rien au temps 3.
- M2 : do3. M3 : fa3 (pas sol3 : il heurterait le fa4 tenu). M4 : do3.
- M5 : sol3 si Sol7, ré3 si ré mineur.
- M6 : do3. M7 : sol3 au temps 1.
- M8 : sol3 en croche au temps 1, avec un blanc avant le trou 46. On ne le recouvre pas.

**Option 2 — fondamentale au temps 1, quinte au temps 3, toujours à la BASSE, jamais ensemble.**
- M1 : do3 seul (pas de quinte au temps 3).
- M2 : do3, puis sol3. M3 : fa3, puis do3. Pas de si3.
- M4 : do3, puis sol3 (la quinte manque : on la complète).
- M5 : sol3 puis ré3, ou ré3 puis la3 si vous lisez ré mineur.
- M6 : do3, puis sol3.
- M7 : sol3 au temps 1 ; do3 au temps 3 seulement si vous choisissez la résolution.
- M8 : sol3 au temps 1, comme en option 1. Le ré5 est déjà tenu : on laisse la quinte au chant.

**Option 3 — même classe, une octave plus bas, sans rien ajouter.** On déplace vers la BASSE la note intérieure, pas le chant aigu.
- M1 : do4 → do3. On laisse mi4 et sol4.
- M2 et M4 : la note grave du chant est la tierce (mi4). La descendre mettrait la tierce à la basse : on la laisse.
- M3 : fa4 → fa3. M5 : ré4 → ré3. M6 : do4 → do3.
- M7 : sol4 → sol3. On laisse si4.
- M8 : sol4 du temps 1 → sol3, plus court que la noire, pour ne pas toucher le trou 46.
La mélodie (sol5, do6, la5, etc.) reste en haut. Cette option n'ajoute pas la quinte qui manque aux mesures 4 et 6.

Je ne transpose pas ces basses : do3–sol3 est déjà le bas du groupe. Une octave plus bas n'existe pas ; une octave plus haut retombe dans le CHANT.

Laquelle gardez-vous, sur quel groupe, et est-ce que ces hauteurs restent telles quelles ? Pour l'option 1 ou 2, dites aussi la lecture de la mesure 5 (Sol7 ou ré mineur) et de la mesure 7 (résolution au do, ou sol seulement).

_Carton après ce tour : 204 trous._

## Tour 4 (62 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `query help`, `command hole.add_many`

**Écriture** : `hole.add_many`, appliquée

**Réponse** :

L'option 1 est écrite : 8 fondamentales, groupe BASSE seulement. La mesure 5 est en Sol7 (sol3).

- M1 : do3, temps 1–2
- M2 : do3
- M3 : fa3
- M4 : do3
- M5 : sol3
- M6 : do3
- M7 : sol3 au temps 1
- M8 : sol3 en croche au temps 1, avant le trou déjà là

Le carton a maintenant 212 trous. Annuler rétablit le carton.

_Carton après ce tour : 212 trous._

## Tour 5 (40 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query holes`, `view studio`

**Réponse** :

Le contrôle ne signale **aucun défaut** : 0 chevauchement, 0 trou trop court, 0 écart trop court.

Depuis l'import, une seule chose a changé : **8 trous ajoutés**, de 204 à **212**. Titre, instrument (**42 Type Odin**), gamme (**42 Odin**), vitesse (60 mm/s) et durée (41 142 816 µs) sont inchangés. Le carton n'est toujours pas enregistré. Le trou importé 46 (sol3, mesure 8, temps 2) est toujours là, intact.

| Trou | Mesure | Piste | Note | Début (µs) | Durée (µs) |
|---|---|---|---|---|---|
| 205 | 1, temps 1–2 | 0 BASSE | do3 (48) | 0 | 857 142 |
| 206 | 2 | 0 BASSE | do3 (48) | 1 285 713 | 1 285 713 |
| 207 | 3 | 4 BASSE | fa3 (53) | 2 571 426 | 1 285 713 |
| 208 | 4 | 0 BASSE | do3 (48) | 3 857 139 | 1 285 713 |
| 209 | 5 | 5 BASSE | sol3 (55) | 5 142 852 | 1 285 713 |
| 210 | 6 | 0 BASSE | do3 (48) | 6 428 565 | 1 285 713 |
| 211 | 7, temps 1 | 5 BASSE | sol3 (55) | 7 714 278 | 428 571 |
| 212 | 8, temps 1 | 5 BASSE | sol3 (55) | 8 999 991 | 214 285 |

Dans les huit premières mesures, les trous de CHANT importés ont les mêmes identifiants, hauteurs et durées qu'avant cet ajout. Le trou 212 se termine à 9 214 276 µs ; le trou 46 commence à 9 428 562 µs : un blanc d'une croche, pas de recouvrement.

_Carton après ce tour : 212 trous._
