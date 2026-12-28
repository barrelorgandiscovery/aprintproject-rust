# Bach, Menuet en sol BWV Anh. 114

Tâche : enrichir l'accompagnement. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/BachJS/BWVAnh114/anna-magdalena-04/anna-magdalena-04.mid (Public Domain).

## Tour 1 (12 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/bach-minuet-g-major.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

Le menuet de Bach en sol majeur (204 notes, canaux 0 et 1, environ 41 s) va de **G2 (43)** à **B5 (83)**. L’armure est un dièse : **sol majeur**. Le 42 Type Odin est chromatique (basse 48–59, chant 60–89), donc presque tout passe.

**Meilleure transposition : +5 demi-tons** (sol majeur → do majeur).

- 204 notes sur 204 couvertes, aucune hauteur hors gamme.
- Le pliage d’octave n’ajoute rien : déjà 204/204 sans pliage.
- La basse du fichier (138 notes) ne tombe que 18 fois sur la piste basse de l’orgue : le reste montera au chant. C’est le meilleur compromis parmi les transpositions complètes (+5 et +6). +6 laisse encore moins de basses en place (13).

Les pages *techniques-communes* et *petits-orgues* rappellent que le 42 type Odin joue toutes les tonalités ; Do est confortable. Ces pages ne sont pas relues : à vérifier à l’oreille.

Je n’importe pas tant que vous n’avez pas dit oui. Si vous acceptez **+5**, j’ouvre un carton neuf sur le 42 Type Odin.

_Carton après ce tour : 0 trous._

## Tour 2 (7 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

C'est importé. Le carton **bach-minuet-g-major** est ouvert sur le **42 Type Odin**, transposition **+5** demi-tons.

- 204 trous, aucune note hors gamme.
- Pas de pliage d'octave.

Le carton n'est pas encore enregistré. Vous pouvez l'écouter ou le sauver quand vous voulez.

_Carton après ce tour : 204 trous._

## Tour 3 (46 s)

**Demande** : La basse est maigre. Propose-moi des façons d'enrichir l'accompagnement des 8 premières mesures, sans rien écrire pour l'instant.

**Outils** : `query music`, `query holes`

**Réponse** :

J'ai lu les trous de 0 à 12 s (61 trous), ce qui couvre les huit premières mesures en 3/4, à 140 noires par minute, en do majeur. Rien n'a été écrit.

La basse du 42 Type Odin (do4 = 48 à si4 = 59) est presque vide sur ce passage. Un seul trou BASSE apparaît : sol4 (55), court, dans la mesure 8. Le « basse » des accords ci-dessous est en réalité la note la plus grave du CHANT. Le 42 Odin n'a que BASSE et CHANT, chromatique, sans groupe d'accompagnement. Page *petits-orgues* (non relue) : la basse porte le rythme, l'air est limité, on varie la densité plutôt que le timbre. À vérifier à l'oreille.

Ce qui sonne déjà :

| Mesure | Temps | Lecture | Déjà au chant |
|---|---|---|---|
| 1 | 0–1,29 s | Do | do5, mi5, sol5 tenus, chant sol6–do6–ré6 |
| 2 | 1,29–2,57 s | Do, basse mi | mi5 tenu, sol6 puis do6 |
| 3 | 2,57–3,86 s | Fa | fa5 tenu, la6–si6 |
| 4 | 3,86–5,14 s | Do, ou la mineur | mi5 tenu, do7 puis do6 |
| 5 | 5,14–6,43 s | Sol7, ou sol mineur 7 | ré5 tenu, fa6–ré6 |
| 6 | 6,43–7,71 s | Do | do5 tenu, mi6–do6 |
| 7 | 7,71–9,00 s | Do | sol5+si5, puis mi5, puis do5 |
| 8 | 9,00–10,29 s | Sol7 | sol5+ré6, sol4 court, fa5, mi5 |

Trois façons jouables, sans quitter les pistes existantes :

1. **Fondamentales tenues à la BASSE**, une par mesure : do4 (48), mi4 (52), fa4 (53), mi4 (52), ré4 (50), do4 (48), do4 (48), et allonger le sol4 (55) déjà là. Le chant ne bouge pas. Toutes ces notes sont sur la gamme. Coût : plus d'air, accords plus lourds. La mesure 4 en la mineur demanderait la4 (57) au lieu de mi4. La mesure 5 en sol demanderait sol4 (55) au lieu de ré4.

2. **Même ligne, en noires détachées** (trois trous courts par mesure, groupe BASSE). Moins d'air, rythme plus net, dans l'esprit d'un petit orgue de rue. Le sol4 de la mesure 8 est répété plutôt qu'allongé.

3. **Sans nouvelle basse** : compléter seulement les classes qui manquent au CHANT, sur les temps forts. Mesure 3 : do5 (60) et la5 (69). Mesure 5 : si5 (71). Mesure 8 : si5 (71) ou fa5 déjà présent, donc seulement si5. Le chant a déjà jusqu'à quatre notes ensemble. Cette option charge encore l'air et risque des chevauchements. Elle ne répare pas la basse maigre.

Je pencherais pour l'option 2. Dites-moi laquelle garder, et si la mesure 4 reste sur mi et la mesure 5 sur ré.

_Carton après ce tour : 204 trous._

## Tour 4 (74 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `command script.run`, `command script.run`

**Écriture** : `script.run`, appliquée

**Réponse** :

La basse tenue des huit premières mesures est écrite. Annuler restaure le carton.

- Avant : 204 trous, 16 TouchingOnly.
- Après : 211 trous, toujours 16 TouchingOnly. Le plus court trou reste à 2,9 mm. Ces contacts étaient déjà dans le chant, pas dans la basse ajoutée.

Huit fondamentales à la BASSE, chacune d'environ 1,24 s (mesure moins 50 ms, pour que les deux do4 des mesures 6 et 7 ne se touchent pas) :

- do4 (48), mi4 (52), fa4 (53), mi4 (52), ré4 (50), do4 (48), do4 (48), sol4 (55).

Le sol4 court de la mesure 8 a été retiré et remplacé par cette tenue. Le chant n'a pas bougé.

Côté musique : la basse porte enfin les mesures, mais huit notes tenues demandent plus d'air. Sur un petit orgue, mieux vaut écouter si le soufflet tient, surtout quand le chant est déjà plein.

_Carton après ce tour : 211 trous._

## Tour 5 (17 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query checks`, `query holes`

**Réponse** :

Le carton **bach-minuet-g-major** (42 Type Odin) compte **211 trous**. Depuis l’import (204 trous, transposition +5), un seul script a touché le carton : la basse des huit premières mesures.

**Contrôle.** 16 problèmes, tous **TouchingOnly** (deux notes qui se touchent bout à bout, pas un recouvrement). Répartition : 4 à 0:00, 4 à 0:10, 3 à 0:20, 5 à 0:30. Les premiers sont au chant : mi5 (64, piste 14, trous 257–258, vers 30,9 s et 31,7 s), fa5 (65, piste 15, trous 267–268, vers 32,1 s et 33,0 s), do6 (72, piste 22, trous 291–294, vers 1,7 s, 2,1 s, 4,3 s et 4,7 s). Aucun n’est dans la basse ajoutée. C’était déjà 16 TouchingOnly à l’import.

**Ce qui a changé.** Groupe BASSE seulement, mesures 1 à 8. Huit fondamentales tenues, chacune 1 235 713 µs :

- do4 (48), dès 0
- mi4 (52), dès 1 285 713 µs
- fa4 (53), dès 2 571 426 µs
- mi4 (52), dès 3 857 139 µs
- ré4 (50), dès 5 142 852 µs
- do4 (48), dès 6 428 565 µs
- do4 (48), dès 7 714 278 µs
- sol4 (55), dès 8 999 991 µs

Le sol4 court qui était à 9 428 562 µs (428 571 µs) a été retiré et remplacé par cette tenue. Le chant n’a pas bougé. Bilan : 204 → 211 trous (+8, −1). La basse passe de 18 à 25 trous. Les 17 autres trous de basse, à partir de 16,3 s, sont ceux de l’import. Annuler restaure le carton.

_Carton après ce tour : 211 trous._
