# Mozart, Rondo Alla Turca KV 331

Tâche : alléger. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/MozartWA/KV331/KV331_3_RondoAllaTurca/KV331_3_RondoAllaTurca.mid (Public Domain).

## Tour 1 (23 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/mozart-alla-turca.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

Le fichier `mozart-alla-turca.mid` compte **1614 notes**, sur les canaux 0 et 1, sans percussion. Il dure 255 secondes, va du MIDI 38 au MIDI 88, et sa signature est **la mineur**.

Sur le **42 Type Odin** (basse 48–59, chant 60–89, chromatique, basse et chant seulement — page *Gammes courantes*, non relue : à vérifier à l’oreille ou avec un arrangeur), le meilleur décalage est **+3 demi-tons**, vers **do mineur**.

| Décalage | Notes placées | Manquantes | Basse sur la basse | Avec repli d’octave |
|---|---|---|---|---|
| **+3** | **1568 / 1614** | **46** | 281 / 900 | **1614 / 1614** |
| +4 | 1547 | 67 | 271 | 1614 |
| +1 | 1517 | 97 | 404 | 1614 |
| +2 | 1513 | 101 | 404 | 1614 |
| 0 | 1504 | 110 | 415 | 1614 |
| −1 | 1494 | 120 | 451 | 1614 |

Sans repli, 46 notes tombent hors de la gamme. Avec le **repli d’octave**, les 1614 notes se posent, et 323 notes de basse arrivent sur le groupe basse.

Le décalage 0 place plus de basses sur les tuyaux de basse (415), mais laisse 110 notes dehors. Le compte de notes placées l’emporte : **+3, avec repli d’octave**.

Je n’importe pas encore. Dites-moi si je crée le carton ainsi, ou si vous préférez un autre décalage.

_Carton après ce tour : 0 trous._

## Tour 2 (9 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

Le carton **mozart-alla-turca** est importé sur le **42 Type Odin**.

- Transposition : **+3 demi-tons** (do mineur)
- Repli d’octave : oui
- Trous : **1614**
- Notes sans piste : **0**

Le carton n’est pas encore enregistré. Dites-moi si vous voulez l’écouter, le vérifier ou l’enregistrer.

_Carton après ce tour : 1614 trous._

## Tour 3 (78 s)

**Demande** : C'est trop chargé pour un petit orgue de rue. Propose-moi comment alléger le carton.

**Outils** : `query holes`, `command script.run`, `command script.run`

**Réponse** :

Le carton n’a pas été modifié. Sur 1614 trous, le chant en porte 1283 et la basse 331. Il y a 1056 attaques, dont 167 à trois notes ou plus (jusqu’à cinq). Pour un petit orgue sans registre, ces voix intérieures ne font qu’épaissir un seul timbre et vident la réserve d’air. Pages utilisées : *Petits orgues de rue*, *Techniques communes*, *Psychoacoustique* (non relues : à vérifier à l’oreille ou avec un arrangeur).

Trois façons de garder le chant et la basse, en ne conservant que les notes les plus aiguës du chant et la plus grave de la basse :

1. **Une note de chant et une basse** — 733 + 323 = **1056 trous**. C’est la marche turque et le rythme. Le plus juste pour cet orgue.
2. **Deux notes de chant et une basse** — 1080 + 323 = **1403 trous**. Un peu d’harmonie reste, mais c’est encore chargé pour un seul timbre.
3. **Une note de chant, basse intacte** — 733 + 331 = **1064 trous**. Presque comme la première : la basse est déjà simple.

Je conseille la première. Laquelle voulez-vous ?

_Carton après ce tour : 1614 trous._

## Tour 4 (19 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `command script.run`

**Écriture** : `script.run`, appliquée

**Réponse** :

C’est écrit. Le carton passe de **1614** à **1056** trous : **733** de chant (la plus aiguë de chaque attaque) et **323** de basse (la plus grave). Les voix intérieures du piano disparaissent ; il reste la marche et le rythme.

Les chevauchements passent de **500** à **174**. Le trou le plus court reste à **1,6 mm**. Annuler restaure le carton.

_Carton après ce tour : 1056 trous._

## Tour 5 (48 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query holes`, `view studio`

**Réponse** :

Le carton ouvert est toujours **mozart-alla-turca**, sur le **42 Type Odin**, gamme **42 Odin**, 42 pistes, 255 s, 60 mm/s. Depuis l’import, une seule modification a eu lieu : l’allègement. Annuler le restaure.

| | Import | Maintenant |
|---|---|---|
| Trous | 1614 | **1056** (−558) |
| Chant | 1283 | **733** |
| Basse | 331 | **323** |
| Chevauchements | 500 | **174** |
| Trou le plus court | 1,6 mm | 1,6 mm |

L’import posait les 1614 notes à **+3** avec repli d’octave, aucune note hors gamme. L’allègement n’a gardé, à chaque attaque, que la note la plus aiguë du chant et la plus grave de la basse. Rien d’autre n’a changé : pas d’autre type de défaut, pas de fusion.

Le contrôle actuel signale **174** `OverlappingHole`, rien d’autre. Les premiers identifiants : **2390**, **2392**, **2666**, **2668**, **2670**, **1792**, **1794**, **1830**.

Les cinq premiers sont sur la piste **0** (basse, MIDI 48). Ils se touchent bout à bout, ce que le contrôle compte comme un chevauchement :

- **2390** commence à 191,000 s et dure 914 ms ; **2392** part à 191,914 s et dure 26 ms.
- **2666**, **2668** et **2670** s’enchaînent de 252 s à 255 s, chacun 1 s.

Je n’ai pas réparé.

_Carton après ce tour : 1056 trous._
