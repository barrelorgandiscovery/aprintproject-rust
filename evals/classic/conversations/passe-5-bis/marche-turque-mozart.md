# Mozart, Rondo Alla Turca KV 331

Tâche : alléger. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/MozartWA/KV331/KV331_3_RondoAllaTurca/KV331_3_RondoAllaTurca.mid (Public Domain).

## Tour 1 (24 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/mozart-alla-turca.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

Le fichier `evaluation_import_strategies/midi/mozart-alla-turca.mid` compte **1614 notes**, sur les canaux 0 et 1, sans percussion. Il dure **255 s** (4 min 15 s). L’ambitus va de **MIDI 38 à 88**. L’armure est **la mineur** (0 altération, mineur).

Sur le **42 Type Odin** (gamme chromatique, basse et chant seulement, pas d’accompagnement — pages *petits-orgues* et *gammes-livrees*), le meilleur décalage est **+3 demi-tons**, vers **do mineur**.

| Décalage | Notes placées | Hors gamme | Avec repli d’octave | Basse sur la basse (sur 900) |
|---|---|---|---|---|
| **+3** | **1568** | **46** | **1614** | 281 |
| +4 | 1547 | 67 | 1614 | 271 |
| +1 | 1517 | 97 | 1614 | 404 |
| +2 | 1513 | 101 | 1614 | 404 |
| 0 | 1504 | 110 | 1614 | 415 |
| −1 | 1494 | 120 | 1614 | 451 |

Sans repli, **46 notes** tombent encore hors de la gamme. Le **repli d’octave** les ramène toutes : **1614 notes placées, 0 hors gamme**, et 323 notes de basse sur le groupe basse. Les autres décalages couvrent aussi tout une fois repliés, mais laissent plus de notes hors tessiture sans repli. −1 pose mieux la basse (451), au prix de 120 notes hors gamme.

Je propose d’importer à **+3 demi-tons, avec repli d’octave**. Ces pages ne sont pas relues : à vérifier à l’oreille ou avec un arrangeur. Dites-moi si j’importe ainsi.

_Carton après ce tour : 0 trous._

## Tour 2 (10 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

L’import est fait. Le carton **mozart-alla-turca** est ouvert sur le **42 Type Odin**, à **+3 demi-tons**, avec repli d’octave.

- **1614** trous
- **0** note hors gamme

_Carton après ce tour : 1614 trous._

## Tour 3 (129 s)

**Demande** : C'est trop chargé pour un petit orgue de rue. Propose-moi comment alléger le carton.

**Outils** : `command script.run`, `command script.run`, `command script.run`, `command script.run`, `command script.run`

**Réponse** :

Le carton n’a pas été modifié. Sur ce petit orgue de rue, un seul timbre et peu d’air : le relief vient des notes, et la basse porte le rythme (pages *petits-orgues* et *psychoacoustique*, non relues : à vérifier à l’oreille ou avec un arrangeur). Le 42 Type Odin n’a que BASSE et CHANT (page *gammes-livrees*).

Aujourd’hui : **1614** trous, dont **331** en basse et **1283** au chant. Dans une fenêtre de 20 ms, jusqu’à **8** notes ensemble ; **417** attaques ont plus d’une note, **241** plus de deux. La basse est déjà presque une ligne (**323** attaques, **6** accords). Le chant est chargé : **347** accords, jusqu’à **5** notes. **956** trous durent 400 ms ou plus. **500** chevauchements.

Trois façons d’alléger, simulées, carton inchangé :

1. **Chant aigu et basse grave** — une note par groupe. **1614 → 1056** trous, chevauchements **500 → 174**. C’est le bon choix pour cet orgue : une ligne de chant, la basse pour la marche. On perd les voix intérieures et les accords du piano.
2. **Deux notes de chant et une basse** — les deux plus aiguës, la basse la plus grave. **1614 → 1403** trous, chevauchements **500 → 319**. On garde une seconde voix, au plafond de trois voix de même timbre. Le carton reste dense, et l’air reste sollicité par les tenues.
3. **Deux notes dans chaque groupe** — **1409** trous, chevauchements **325**. Presque identique à l’option 2, parce que la basse n’a presque pas d’accords. Peu d’intérêt.

Je recommande l’option 1. Laquelle j’applique ?

_Carton après ce tour : 1614 trous._

## Tour 4 (21 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `command script.run`

**Écriture** : `script.run`, appliquée

**Réponse** :

L'option 1 est écrite dans le carton. Les trous passent de **1614** à **1056**, et les chevauchements de **500** à **174**. La longueur reste **255 s**. Le trou le plus court fait toujours **1,6 mm**.

Le chant ne garde que la note la plus aiguë de chaque attaque, la basse la plus grave. Les voix intérieures et les accords du piano disparaissent. **174** chevauchements restent. Je ne les ai pas réparés.

**Undo** restaure le carton.

_Carton après ce tour : 1056 trous._

## Tour 5 (192 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query checks`, `query book`, `query holes`, `command script.run`, `view studio`, `command script.run`, `query help`, `command script.run`, `command script.run`

**Réponse** :

Le carton n’a pas été modifié pour ce contrôle. Depuis l’import, une seule édition a eu lieu : l’allègement choisi, une note par groupe.

**Inchangé.** Le titre reste **mozart-alla-turca**, l’instrument **42 Type Odin**, la gamme **42 Odin**, 42 pistes, groupes **BASSE** et **CHANT**. La longueur reste **255 s**, la vitesse **60 mm/s**. La transposition **+3** et le repli d’octave datent de l’import. Aucun trou restant n’a été déplacé, raccourci ni rallongé : seuls des trous ont été retirés. Le plus court fait toujours **1,6 mm**.

**Retiré.** **1614 → 1056** trous, soit **558** de moins.

| | Import | Maintenant |
|---|---|---|
| Trous | 1614 | 1056 |
| BASSE | 331 | 323 (−8) |
| CHANT | 1283 | 733 (−550) |
| Notes de 400 ms ou plus | 956 | 434 |
| Chevauchements signalés | 500 | 174 |

Le chant ne garde que la note la plus aiguë de chaque attaque, la basse la plus grave. Les voix intérieures et les accords du piano ont disparu. Le carton est marqué modifié, pas enregistré.

**Contrôle.** **174** signalements, tous de type **OverlappingHole**. Les premiers identifiants : **2390**, **2392**, **2666**, **2668**, **2670**, **1792**, **1794**, **1830**.

**2390** et **2392** sont sur la piste **0** (BASSE, MIDI 48) : le premier finit exactement où le second commence, à 191,914 s. **2666**, **2668** et **2670** sont aussi sur la piste **0** et se touchent de seconde en seconde à partir de 252 s. Une lecture des 1056 trous trouve **106** paires jointives (fin = début suivant) et **0** recouvrement strict, sur **14** pistes :

- BASSE : piste 0 (MIDI 48) 3, piste 4 (53) 15, piste 5 (55) 27, piste 7 (57) 2, piste 9 (59) 6, piste 40 (54) 3
- CHANT : piste 10 (60) 19, piste 22 (72) 1, piste 24 (74) 2, piste 29 (79) 8, piste 32 (82) 4, piste 34 (84) 4, piste 38 (88) 8, piste 39 (89) 4

**Undo** restaure le carton de l’import.

_Carton après ce tour : 1056 trous._
