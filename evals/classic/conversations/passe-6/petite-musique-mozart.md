# Mozart, Eine kleine Nachtmusik I KV 525

Tâche : réduire un orchestre. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/MozartWA/KV525/eine-kleine-nachtmusik-mvt1/eine-kleine-nachtmusik-mvt1.mid (Public Domain).

## Tour 1 (11 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/mozart-eine-kleine-nachtmusik-1.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

**Mozart, *Eine kleine Nachtmusik* (1er mouvement)** — `evaluation_import_strategies/midi/mozart-eine-kleine-nachtmusik-1.mid`, pour le **42 Type Odin**. Rien n’est importé.

| | |
|---|---|
| Notes | 5390 (4 canaux, pas de percussion) |
| Durée | environ 5 min 20 |
| Ambitus | MIDI 43–88 (G2–E6) |
| Armure | 1 dièse, majeur → **Sol majeur** |
| Gamme | 42 Odin : basse 12 notes (48–59), chant 30 (60–89), chromatique |

**Transposition proposée : +3 demi-tons** (Sol → **Si♭ majeur**).

- Sans repli d’octave : 5345 notes sur la gamme, **45 hors gamme**.
- Avec repli d’octave : **5390 / 5390**, aucune note perdue. C’est le meilleur classement (plus de notes placées, puis le plus petit décalage).
- Basse : 709 des 1786 notes de basse tombent sur la piste basse (753 avec le repli). Le reste est replié vers le chant, ce qui est normal : l’Odin n’a que 12 notes de basse (C4–B4).

Les suivantes (+2, +1, 0) laissent plus de notes hors gamme (95, 96, 115). Le repli les rattrape aussi, mais +3 reste le premier choix.

Si vous acceptez **+3 avec repli d’octave**, j’importe le carton. Dites-le clairement.

_Carton après ce tour : 0 trous._

## Tour 2 (33 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

Le carton **mozart-eine-kleine-nachtmusik-1** est importé sur le **42 Type Odin**.

- Transposition : **+3** demi-tons (Sol majeur → Si♭ majeur)
- Repli d’octave : oui
- Trous : **5390**
- Notes hors gamme : **0**

Le carton n’est pas encore enregistré. Dites-moi si vous voulez l’enregistrer ou le travailler.

_Carton après ce tour : 5390 trous._

## Tour 3 (32 s)

**Demande** : C'est écrit pour un quatuor. Propose-moi une réduction qui sonne sur un 42 touches : mélodie, basse et un peu d'accompagnement.

**Outils** : `query music`

**Réponse** :

C’est un carton de quatuor trop chargé pour un petit orgue de rue. Sur le **42 Type Odin** (basse + chant seulement, chromatique, pas de groupe d’accompagnement), la fiche *Petits orgues de rue* et le tableau *42 type Odin* disent de varier les notes, pas de tenir des masses : la basse porte le rythme, et cinq notes à la fois au plus. Le conseil de cette fiche n’est pas relu : à vérifier à l’oreille. Rien n’est écrit.

Le carton est en **Si♭ majeur**, 4/4, noire à 144, 192 mesures. Aujourd’hui : **883** trous de basse (jusqu’à 4 en même temps) et **4507** de chant (jusqu’à 8). La gamme va de **48** (C4) à **59** (B4) en basse, et de **60** (C5) à **89** (F7) au chant.

Trois réductions jouables :

1. **Mélodie et basse seulement.** Au chant, la note la plus aiguë de chaque attaque. En basse, la plus grave. Le reste part. Très clair, mais les voix du milieu disparaissent.
2. **Mélodie, une voix d’accompagnement, basse.** Deux notes au chant (la plus aiguë, puis une en dessous) et une basse. Un peu de quatuor, sans accord plein. C’est le meilleur compromis pour cet orgue.
3. **Comme 2, mais l’accompagnement seulement sur les temps.** La mélodie et la basse restent ; la deuxième voix du chant ne garde que les attaques proches du début de mesure. Moins de frottement, un peu plus sec.

La gamme peut tout jouer en hauteur. Ce qu’elle ne peut pas, c’est un vrai plan d’accompagnement séparé du chant.

Laquelle je garde : **1**, **2** ou **3** ?

_Carton après ce tour : 5390 trous._

## Tour 4 (43 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `command script.run`, `command script.run`

**Écriture** : `script.run`, appliquée

**Réponse** :

La réduction est écrite dans le carton. **Annuler** le restaure.

| | Avant | Après |
|---|---|---|
| Trous | 5390 | 2502 |
| Chevauchements | 883 | 68 |
| Notes qui se touchent | 2792 | 884 |

Au chant, seule la note la plus aiguë de chaque attaque reste. En basse, seule la plus grave. Les voix du milieu du quatuor ont disparu : le carton est plus clair, mais plus mince. Les 68 chevauchements et les 884 contacts viennent des durées d’origine, pas de notes ajoutées.

_Carton après ce tour : 2502 trous._

## Tour 5 (33 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query checks`

**Réponse** :

Le carton ouvert n'a pas été modifié pendant ce contrôle.

**Depuis l'import** (carton `mozart-eine-kleine-nachtmusik-1`, 42 Type Odin, +3 demi-tons, repli d'octave) :

| | À l'import | Maintenant |
|---|---|---|
| Trous | 5390 | 2502 |
| Notes hors gamme | 0 | 0 |
| Chevauchements | 883 | 68 |
| Notes qui se touchent | 2792 | 884 |
| Longueur | 319582822 µs | identique |
| Trou le plus court | 3,1 mm | identique |

La seule écriture depuis l'import est la réduction choisie (option 1) : au chant, la note la plus aiguë de chaque attaque ; en basse, la plus grave. **2888** trous d'accompagnement ont disparu. Les contrôles ont baissé avec eux, mais il en reste.

**Contrôle actuel** : 952 problèmes, tous sur des notes qui se suivent de trop près. Aucun trou trop court n'est signalé.

- **884** se touchent bout à bout (TouchingOnly).
- **68** se recouvrent (Overlapping).

Les premiers signalés sont sur la piste basse **0**, note **48** (C4), et `touch_only` est vrai : ils se touchent, ils ne se recouvrent pas. Exemples : trous 5757, 5758, 5761, 5763 vers 0:43–0:44, puis 5932, 5934, 5935, 5938 vers 1:09–1:10.

Répartition par tranches de 14 s : 0:00 → 50, 0:14 → 33, 0:28 → 94, 0:42 → 25, 0:56 → 26, 1:10 → 26, 1:24 → 14, 1:38 → 64, 1:52 → 74, 2:06 → 47, 2:20 → 23, 2:34 → 29, 2:48 → 31, 3:02 → 9, 3:16 → 26, 3:30 → 14, 3:44 → 63, 3:58 → 83, 4:12 → 37, 4:26 → 44, 4:40 → 32, 4:54 → 18, 5:08 → 90.

Je n'ai pas fusionné. **Annuler** remet le carton d'avant la réduction, pas celui de l'import s'il y a eu d'autres pas.

_Carton après ce tour : 2502 trous._
