# Beethoven, Fur Elise WoO 59

Tâche : notes répétées. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/BeethovenLv/WoO59/fur_Elise_WoO59/fur_Elise_WoO59.mid (Public Domain).

## Tour 1 (31 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/beethoven-fur-elise.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

**Für Elise** tient sur le 42 Type Odin avec **+10 demi-tons** et le repli d’octaves. Sans ce repli, 45 notes restent hors gamme.

Le fichier `evaluation_import_strategies/midi/beethoven-fur-elise.mid` compte **905 notes**, sur les canaux 0 et 1, sans percussion. Il dure environ **2 min 10 s** (130 416 614 µs). L’ambitus va du **MIDI 33 au 100**. L’armure est **la mineur** (aucune altération, mode mineur).

Sur la gamme **42 Odin** (basse MIDI 48–59, chant 60–89, chromatique), le meilleur décalage est **+10 demi-tons** : plus de notes posées, puis le plus petit décalage. Cela mène en **sol mineur**.

| Décalage | Notes posées | Hors gamme | Avec repli d’octaves | Basse sur la basse |
|---|---|---|---|---|
| **+10** | **860** | **45** | **905** | 144 / 663 |
| +8 | 856 | 49 | 905 | 133 / 663 |
| +9 | 855 | 50 | 905 | 139 / 663 |
| +5 | 847 | 58 | 905 | 166 / 663 |
| +3 | 845 | 60 | 905 | 188 / 663 |
| +4 | 845 | 60 | 905 | 175 / 663 |
| +6 | 841 | 64 | 905 | 166 / 663 |
| +11 | 840 | 65 | 905 | 144 / 663 |

Le repli d’octaves place les **905** notes. Sans lui, **45** notes manquent encore. La proposition retenue est donc **+10**, repli activé, **0** note hors gamme, **905** trous. Seulement **147** des **663** notes de basse tombent alors sur le groupe basse : le reste est replié dans le chant. Ce n’est pas un défaut de tonalité — la gamme est chromatique — mais une question de tessiture (page *Gammes livrées avec APrint Studio*, et *Petits orgues de rue*).

Ces deux pages ne sont pas relues : à vérifier à l’oreille ou avec un arrangeur. Le 42 n’a que basse et chant, pas d’accompagnement.

Je n’importe pas tant que vous n’avez pas dit oui. Voulez-vous le carton à **+10** avec repli d’octaves ?

_Carton après ce tour : 0 trous._

## Tour 2 (12 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

Le carton **beethoven-fur-elise** est importé sur le **42 Type Odin**.

- Transposition : **+10** demi-tons
- Repli d’octaves : oui
- Trous : **905**
- Notes hors gamme : **0**

Le carton n’a pas encore de chemin d’enregistrement. Undo restaure le carton.

_Carton après ce tour : 905 trous._

## Tour 3 (150 s)

**Demande** : Est-ce que les notes répétées seront bien détachées sur le papier ? Trouve les endroits à problème et propose-moi des corrections.

**Outils** : `query checks`, `query holes`, `query scale`, `command script.run`

**Réponse** :

Non. Sur le papier, les notes répétées ne seront pas détachées : beaucoup se touchent, et certaines se recouvrent. Le carton n'a pas été modifié.

Le contrôle trouve **208 chevauchements** (`OverlappingHole`). Le trou le plus court fait **1,3 mm**. À 60 mm/s, un pont de 3 mm vaut 50 000 µs. Or la plupart des répétitions durent **208 333 µs** (12,5 mm) et repartent tout de suite : l'écart est **0**. La soupape ne se referme pas, donc pas de nouvelle attaque. C'est le cas typique d'un carton issu d'un MIDI, où la note MIDI dure jusqu'à la suivante (pages *Écart minimum entre deux trous* et *Cartons issus d'un fichier MIDI*). Ces pages ne sont pas relues : à vérifier à l'oreille ou avec un arrangeur.

Les gros paquets, surtout dans la basse :

| Endroit | Piste | Note | Mesure | Notes collées |
|---|---|---|---|---|
| 75,0 s → 84,6 s | 5 | sol 55, basse | écart 0, pas 12,5 mm | 46 |
| 85,0 s → 90,0 s | 5 | sol 55, basse | superpositions, écart jusqu'à −12,5 mm | 25 |
| 90,0 s → 93,8 s | 6 | sol♯ 56, basse | écart 0 | 18 |
| 81,3 s | 0 | do 48, basse | écart 0 | 6 |
| 82,5 s | 41 | do♯ 49, basse | écart 0 | 6 |
| 83,8 s | 1 | ré 50, basse | écart 0 | 6 |
| 93,8 s | 7 | la 57, basse | écart 0 | 6 |
| toute fin, 130,0 s | 5 | sol 55 | deux trous au même départ | 2 |

Au chant, ce sont de courtes répétitions de 2 à 4 notes, écart 0, sur le thème : pistes 17 (sol 67), 20 (si♭ 70), 22 (do 72), 24 (ré 74), 27 (fa 77), 29 (sol 79), 36 (ré 86), 37 (ré♯ 87), entre autres vers 15 s, 39–43 s, 63 s, 79–84 s, 92–95 s et 98–102 s.

Sur un 42 (basse et chant seulement), ce trémolo de basse doit rester articulé. Le lier en une tenue changerait la pièce.

Trois corrections possibles, même principe : laisser un pont, garder le trou assez long, et ne lier que s'il n'y a pas la place pour les deux. Les attaques liées sont perdues.

1. **Pont 3 mm, trou mini 3 mm.** 163 trous raccourcis, **2** attaques liées, **903** trous. Les répétitions à 12,5 mm restent des attaques (trou d'environ 9,5 mm). Les 2 pertes sont des superpositions, pas le trémolo. C'est le bon défaut pour ce carton.
2. **Pont 4 mm, trou mini 3 mm.** 161 raccourcis, **4** liées, **901** trous. Pont plus large, deux attaques de plus perdues.
3. **Pont 5 mm, trou mini 4 mm.** 161 raccourcis, **4** liées, **901** trous. Plus de papier entre les coups, articulation un peu plus sèche.

Je conseille la **1**. Dites-moi laquelle appliquer.

_Carton après ce tour : 905 trous._

## Tour 4 (24 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `command script.run`

**Écriture** : `script.run`, appliquée

**Réponse** :

C'est écrit dans le carton. Undo restaure le carton.

| | Avant | Après |
|---|---|---|
| Trous | 905 | **903** |
| Chevauchements | 208 | **0** |
| Trou le plus court | 1,3 mm | **3,0 mm** |
| Durée | 130 416 614 µs | inchangée |

Le script a lié **2** trous au précédent : deux attaques perdues, des superpositions qui n'avaient pas la place d'un trou de 3 mm et d'un pont de 3 mm. Les autres répétitions, dont le trémolo de basse sur le sol, gardent leur attaque, avec 3 mm de papier entre deux coups.

_Carton après ce tour : 903 trous._

## Tour 5 (246 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query holes`, `query midi`, `query checks`, `query help`, `query holes`, `command script.run`, `query help`, `command script.run`, `command script.run`, `command script.run`, `command script.run`, `command script.run`, `command script.run`

**Réponse** :

Le contrôle ne signale rien : **0** problème, aucune piste, aucun trou à montrer.

Depuis l'import (+10 demi-tons, repli d'octaves, 905 notes posées), un seul geste a touché le carton : le détachage, pont **3 mm**, trou mini **3 mm**. Rien d'autre n'a bougé.

**Inchangé**
- Titre `beethoven-fur-elise`, instrument **42 Type Odin**, gamme **42 Odin**, 42 pistes.
- Durée **130 416 614 µs**.
- Aucun départ déplacé, aucune note changée de piste. Les hauteurs sont celles de l'import.

**Changé**

| | Import | Maintenant |
|---|---|---|
| Trous | 905 | **903** |
| Chevauchements | 208 | **0** |
| Trou le plus court | 1,3 mm | **3,0 mm** |
| Plus petit pont mesuré | 0, des recouvrements | **3,00 mm** |

- **2** attaques ont été liées au trou précédent, donc perdues comme coups séparés. Ce sont les deux cas où un trou de 3 mm et un pont de 3 mm ne tenaient pas. Leur durée a été absorbée par le trou d'avant, sur la même piste. Je n'ai pas leur départ : le script n'a imprimé que le nombre, et `midi_holes` ne rejoue pas cet import (0 trou renvoyé), donc je ne les invente pas.
- **131** répétitions qui faisaient 12,5 mm (208 333 µs) font maintenant **9,5 mm**, avec un pont de **3,00 mm** juste derrière. L'attaque est gardée, le papier aussi. Exemple : piste 0, do 48, départ 81 249 967 µs, longueur 158 333 µs, pont 3,00 mm.
- **3** trous trop courts ont été portés à **3,00 mm** (50 000 µs), et ils ont de la place après :
  - piste 25, mi 75, départ 29 904 501 µs
  - piste 29, sol 79, départ 29 952 244 µs
  - piste 30, sol♯ 80, départ 34 559 447 µs
- **487** trous sont encore à 12,5 mm : ils n'étaient pas collés au suivant.
- **282** autres longueurs (tenues de mélodie, et des coupures faites sur des notes plus longues que 12,5 mm). L'essai à blanc, juste avant l'écriture, en comptait **163** dont la longueur changeait. Je ne peux pas en redonner la liste trou par trou sans rejouer le MIDI.

Répartition des **131** ponts de 9,5 mm :

| Piste | Note | Groupe | Raccourcis |
|---|---|---|---|
| 0 | do 48 | BASSE | 5 |
| 1 | ré 50 | BASSE | 5 |
| 5 | sol 55 | BASSE | 68 |
| 6 | sol♯ 56 | BASSE | 17 |
| 7 | la 57 | BASSE | 5 |
| 40 | fa♯ 54 | BASSE | 1 |
| 41 | do♯ 49 | BASSE | 5 |
| 20 | si♭ 70 | CHANT | 2 |
| 24 | ré 74 | CHANT | 3 |
| 27 | fa 77 | CHANT | 6 |
| 29 | sol 79 | CHANT | 1 |
| 32 | si♭ 82 | CHANT | 2 |
| 34 | do 84 | CHANT | 2 |
| 36 | ré 86 | CHANT | 7 |
| 37 | ré♯ 87 | CHANT | 2 |

Le gros du papier retiré est le trémolo de basse sur le sol, piste 5. Undo restaure le carton d'un pas, donc l'import avec les notes collées.

_Carton après ce tour : 903 trous._
