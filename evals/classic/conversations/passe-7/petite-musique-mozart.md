# Mozart, Eine kleine Nachtmusik I KV 525

Tâche : réduire un orchestre. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/MozartWA/KV525/eine-kleine-nachtmusik-mvt1/eine-kleine-nachtmusik-mvt1.mid (Public Domain).

## Tour 1 (12 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/mozart-eine-kleine-nachtmusik-1.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

Le fichier `evaluation_import_strategies/midi/mozart-eine-kleine-nachtmusik-1.mid` compte **5390 notes**, sur les canaux 1 à 4, sans percussion. L’étendue va de **43 (sol2)** à **88 (mi6)**. La signature est **1 dièse, majeur** : **sol majeur** estimé. La durée est d’environ **320 s**.

Le **42 Type Odin** est chromatique : basse **48–59**, chant **60–89**. Toutes les classes existent ; ce qui manque, c’est surtout le grave sous la basse.

**Proposition : +3 demi-tons** (sol majeur → **si♭ majeur**).

| Transposition | Notes sur la gamme | Hors gamme | Basse tombée sur la basse | Avec repli d’octave |
|---|---|---|---|---|
| **+3** | **5345 / 5390** | **45** | 709 / 1786 | **5390 / 5390** |
| +2 | 5295 | 95 | 782 | 5390 |
| +1 | 5294 | 96 | 788 | 5390 |
| 0 | 5275 | 115 | 869 | 5390 |
| +4 | 5267 | 123 | 699 | 5390 |

+3 est le meilleur compte de notes, et le plus petit décalage parmi les bons. Le repli d’octave place les **45** notes restantes : plus rien ne manque. Sans repli, 45 notes restent hors de 48–89.

+2 met un peu plus de basses sur la piste de basse (782 contre 709), mais laisse 95 notes dehors. Je ne le prends pas en premier.

Je n’importe pas encore. Si vous acceptez **+3 avec repli d’octave**, je crée le carton ; on pourra ensuite retravailler les basses qui montent dans le chant.

_Carton après ce tour : 0 trous._

## Tour 2 (6 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

L'import est fait. Le carton **mozart-eine-kleine-nachtmusik-1** est ouvert sur le **42 Type Odin**, à **+3 demi-tons** avec repli d'octave.

- **5390** trous, autant que de notes du fichier
- **0** note hors gamme
- aucun groupe en double

La pièce est donc en **si♭ majeur** estimé, basse sur 48–59 et chant sur 60–89. On peut maintenant retravailler les basses qui sont montées dans le chant.

_Carton après ce tour : 5390 trous._

## Tour 3 (41 s)

**Demande** : C'est écrit pour un quatuor. Propose-moi une réduction qui sonne sur un 42 touches : mélodie, basse et un peu d'accompagnement.

**Outils** : `query music`, `command script.run`

**Réponse** :

Le carton est encore le quatuor importé : **5390** trous, jusqu’à **8** notes ensemble au chant et **4** à la basse. Rien n’a été écrit. La lecture harmonique est une estimation : **si♭ majeur**, seconde lecture **fa majeur** (marge faible), **4/4** et **144** noires par minute, 192 mesures. C’est un **42 Type Odin** (basse et chant seulement, chromatique) : fiche **Petits orgues de rue**, à vérifier à l’oreille. Sur ce format on varie les notes, on ne fait pas de masse ; l’accompagnement reste court, plus grave que le chant, et on évite les gros accords tenus.

Trois réductions jouables, toutes sur la gamme actuelle :

1. **Mélodie et basse seulement.** Au chant, la note la plus haute de chaque attaque ; à la basse, la plus grave. Le quatuor disparaît, le thème et la marche restent. C’est le plus clair, et le plus sec.
2. **Mélodie, une voix d’accompagnement, basse.** Deux notes les plus hautes du chant, plus la basse grave. Simulation sans écriture : **3958** trous (**753** basse, **3205** chant), au lieu de 5390. Les notes qui se recouvrent passent de 883 à 495, celles qui se touchent de 2792 à 1739. C’est le compromis que je recommande.
3. **Comme 2, mais basse plus légère.** Une basse seulement sur les temps forts (environ une par noire), chant inchangé. Moins de bourdon, plus d’air ; le rythme de la basse se perd un peu.

Je n’entends pas le résultat : après votre choix, vous pourrez lancer la lecture. Dites **1**, **2** ou **3**. Je n’écris les trous qu’ensuite. Annuler restaurera le carton.

_Carton après ce tour : 5390 trous._

## Tour 4 (35 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `command script.run`, `command script.run`

**Écriture** : `script.run`, appliquée

**Réponse** :

La première option est écrite dans le carton. À chaque attaque, le chant ne garde que la note la plus haute et la basse que la plus grave.

| | Avant | Après |
|---|---|---|
| Trous | 5390 | **2502** |
| Notes qui se recouvrent | 883 | **68** |
| Notes qui se touchent bout à bout | 2792 | **884** |

La longueur reste d’environ 320 s. Les voix intérieures du quatuor ont disparu : il reste le chant et la marche de basse, plus sec, plus clair sur un 42 touches. **Annuler** restaure le carton.

_Carton après ce tour : 2502 trous._

## Tour 5 (17 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query checks`

**Réponse** :

Le carton ouvert est toujours **mozart-eine-kleine-nachtmusik-1** sur le **42 Type Odin**. Depuis l’import, une seule écriture a eu lieu.

**À l’import** (+3 demi-tons, repli d’octave) : **5390** trous, **0** note hors gamme, longueur inchangée d’environ **320 s**. Contrôle d’alors : **883** notes qui se recouvrent, **2792** qui se touchent bout à bout.

**Après la réduction** (chant : note la plus haute ; basse : note la plus grave) : **2502** trous, soit **2888** de moins. La longueur n’a pas bougé. Contrôle actuel, relu à l’instant : **952** remarques — **68** notes qui se recouvrent, **884** qui se touchent seulement bout à bout. Rien n’a été réparé.

Les premières notes qui se touchent sont toutes le **do4** (MIDI 48), piste basse 0, trous **5757**, **5758**, **5761**, **5763** vers 0:43, puis **5932**, **5934**, **5935**, **5938** vers 1:09. Ce ne sont pas des recouvrements : elles se suivent bout à bout.

Répartition des 952 remarques, par tranches de 14 s : 0:00 → 50, 0:14 → 33, 0:28 → 94, 0:42 → 25, 0:56 → 26, 1:10 → 26, 1:24 → 14, 1:38 → 64, 1:52 → 74, 2:06 → 47, 2:20 → 23, 2:34 → 29, 2:48 → 31, 3:02 → 9, 3:16 → 26, 3:30 → 14, 3:44 → 63, 3:58 → 83, 4:12 → 37, 4:26 → 44, 4:40 → 32, 4:54 → 18, 5:08 → 90.

**Annuler** ramène le carton d’import (5390 trous), pas le fichier MIDI.

_Carton après ce tour : 2502 trous._
