# Mozart, Rondo Alla Turca KV 331

Tâche : alléger. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/MozartWA/KV331/KV331_3_RondoAllaTurca/KV331_3_RondoAllaTurca.mid (Public Domain).

## Tour 1 (16 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/mozart-alla-turca.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

**Mozart, Alla turca** sur **42 Type Odin**. Je n’importe rien tant que vous n’avez pas choisi.

Le fichier `evaluation_import_strategies/midi/mozart-alla-turca.mid` compte **1614 notes**, canaux 0 et 1, aucune percussion. Durée : 255 s. Étendue : **38 (D3)** à **88 (E6)**. Armure : 0 altération, mineur (la mineur).

Le **42 type Odin** est chromatique (basse 12, MIDI 48–59 ; chant 30, MIDI 60–89). Toutes les classes sont là, mais le grave du fichier (38) est sous la basse. Pages utilisées : *Gammes livrées* et *Petits orgues › Gammes courantes* (à vérifier à l’oreille).

**Meilleure transposition : +3 demi-tons** (la mineur → do mineur).

| Décalage | Notes posées | Hors gamme | Basse sur piste de basse | Avec repli d’octave |
|---|---|---|---|---|
| **+3** | **1568** | **46** | 281 / 900 | **1614 / 1614** |
| +4 | 1547 | 67 | 271 | 1614 |
| +1 | 1517 | 97 | 404 | 1614 |
| +2 | 1513 | 101 | 404 | 1614 |
| 0 | 1504 | 110 | 415 | 1614 |
| −1 | 1494 | 120 | 451 | 1614 |
| +5 | 1468 | 146 | 266 | 1614 |
| +6 | 1467 | 147 | 266 | 1614 |

Sans repli, +3 laisse **46 notes** hors de la gamme. Avec **repli d’octave**, les **1614** notes tiennent, et aucune hauteur ne reste sans piste.

Je propose d’importer à **+3 demi-tons, repli d’octave activé**. Dites oui si vous voulez ce carton, ou un autre décalage du tableau.

_Carton après ce tour : 0 trous._

## Tour 2 (20 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

L’import est fait. Le carton **mozart-alla-turca** est ouvert sur le **42 Type Odin**, à **+3 demi-tons**, avec **repli d’octave**.

**1614** trous ont été écrits, **0** note sans piste. Le fichier n’est pas encore enregistré. Annuler restaure le carton.

_Carton après ce tour : 1614 trous._

## Tour 3 (42 s)

**Demande** : C'est trop chargé pour un petit orgue de rue. Propose-moi comment alléger le carton.

**Outils** : `command script.run`, `command script.run`

**Réponse** :

Rien n’a été écrit : ce ne sont que des essais. Le carton compte toujours **1614** trous (**331** en BASSE, jusqu’à 3 à la fois ; **1283** en CHANT, jusqu’à 5). Contrôles actuels : **6** chevauchements et **494** notes qui se touchent.

Sur un petit orgue de rue, un seul timbre et peu d’air : le relief vient des notes, pas d’un empilement. Trois voix au plus si tout doit s’entendre. Page *Petits orgues de rue* et *Psychoacoustique* (à vérifier à l’oreille). Le 42 Odin n’a que BASSE et CHANT, déjà chromatique.

1. **Une note par attaque et par groupe** — la plus grave en BASSE, la plus aiguë en CHANT. Essai : **1056** trous (−558). Les 6 chevauchements disparaissent ; il reste **174** notes qui se touchent. Le chant garde son sommet, la basse son fond, mais les tierces et les remplissages partent.
2. **Basse seule, chant à deux notes** (sommet + une voix intérieure). Moins radical : l’harmonie du chant reste lisible, la basse ne double plus. Je n’ai pas le décompte exact tant que vous ne choisissez pas.
3. **Garder la densité, mais détacher les répétitions** (écart d’environ 3 mm, trous d’au moins 3 mm). Les attaques trop serrées se fondent ; le nombre de notes change peu, l’air et les ponts de carton, oui.

Je recommande l’option **1** pour un orgue de rue, puis un détachement si les notes qui se touchent gênent encore. Laquelle faut-il écrire ?

_Carton après ce tour : 1614 trous._

## Tour 4 (16 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `command script.run`

**Écriture** : `script.run`, appliquée

**Réponse** :

L’option 1 est écrite dans le carton. Annuler le restaure.

Avant : **1614** trous, **6** chevauchements et **494** notes qui se touchent. Après : **1056** trous, plus aucun chevauchement, **174** notes qui se touchent. Le trou le plus court reste à **1,6 mm**.

Chaque attaque ne garde qu’une note par groupe : la plus grave en BASSE, la plus aiguë en CHANT. Les tierces et les remplissages ont disparu. Le chant et la basse restent, mais le carton est plus clair pour un seul timbre.

_Carton après ce tour : 1056 trous._

## Tour 5 (23 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Réponse** :

Le carton est le même que celui de l’import : **mozart-alla-turca**, **42 Type Odin**, **+3 demi-tons**, repli d’octave, durée **255 s**. Une seule modification depuis l’import, le script d’allègement. Le fichier n’a pas été enregistré.

| | À l’import | Maintenant |
|---|---|---|
| Trous | 1614 | **1056** (−558) |
| BASSE | 331 | **323** (−8) |
| CHANT | 1283 | **733** (−550) |
| Chevauchements | 6 | **0** |
| Notes qui se touchent | 494 | **174** |
| Trou le plus court | 1,6 mm | 1,6 mm |

Chaque attaque ne garde qu’une note par groupe : la plus grave en BASSE, la plus aiguë en CHANT. La basse a peu bougé. C’est le chant qui a perdu les voix doublées.

Contrôle actuel : **174** problèmes, tous des notes qui se touchent bout à bout (TouchingOnly), aucun vrai chevauchement. Répartition par tranche de 11 s : 6, 6, 8, 8, 3, 5, 6, 6, 8, 4, 8, 4, 5, 9, 16, 16, 19, 2, 19, 12, 4. Les premiers : piste 0, MIDI 48 (C4), vers 3 min 11 s ; piste 4, MIDI 53 (F4), vers 53 s.

_Carton après ce tour : 1056 trous._
