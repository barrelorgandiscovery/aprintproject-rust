# Debussy, Clair de lune

Tâche : réparer les notes perdues. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/DebussyC/L75/debussy_Ste_Bergamesq_Clair/debussy_Ste_Bergamesq_Clair.mid (Public Domain).

## Tour 1 (36 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/debussy-clair-de-lune.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

Le fichier `debussy-clair-de-lune.mid` tient sur le **42 Type Odin** si on le monte de **4 demi-tons** et qu’on replie les octaves. Je n’importe rien tant que vous n’avez pas accepté.

**Fichier.** 1 468 notes, canaux 1 et 2, pas de percussion, durée environ 5 min 23 s. Tessiture MIDI 27–97. Armure : 5 bémols, majeur — **ré♭ majeur**.

**Orgue.** Gamme 42 Odin, chromatique : basse 48–59 (12 notes), chant 60–89 (30 notes). D’après la fiche *Gammes livrées avec APrint Studio* (à vérifier à l’oreille ou avec un arrangeur), c’est basse et chant seulement, sans accompagnement. Toutes les classes de hauteur existent, mais le carton ne joue que de 48 à 89 : le morceau dépasse largement en dessous et au-dessus.

**Meilleure transposition : +4 demi-tons** (ré♭ majeur vers **fa majeur**).

| | sans repli | avec repli d’octaves |
|---|---|---|
| notes posées | 1 383 | **1 468** |
| notes hors gamme | 85 | **0** |
| notes de basse sur la basse | 187 | 227 sur 763 |

Le classement retient d’abord le plus de notes placées, puis le plus petit décalage. Avec le repli, les huit premières transpositions couvrent aussi les 1 468 notes, parce que la gamme est chromatique. Sans repli, +4 reste en tête :

- **+4** : 1 383 placées, 85 manquantes, 187 basses sur la basse
- 0 : 1 355, 113 manquantes, 226 basses sur la basse
- −1 : 1 351, 117 manquantes, 242 basses sur la basse
- +2 : 1 350, 118 manquantes
- +5 : 1 347, 121 manquantes

Le logiciel ne liste pas de hauteurs isolées encore hors gamme une fois le repli appliqué : avec +4 et le repli, il n’en reste aucune.

**Proposition.** Importer à **+4 demi-tons, repli d’octaves activé** : 1 468 trous, couverture complète. Le prix du repli, c’est que beaucoup de graves et d’aigus changent d’octave, et que seulement 227 des 763 notes de basse tombent sur le registre de basse.

Vous validez ce +4 avec repli, ou vous préférez une autre ligne du classement (par exemple 0 ou −1, un peu plus de basses sur la basse, mais moins de notes sans repli) ?

_Carton après ce tour : 0 trous._

## Tour 2 (10 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

L'import est fait. Le carton **debussy-clair-de-lune** est ouvert sur le **42 Type Odin**, transposé de **+4 demi-tons** (ré♭ majeur vers fa majeur), avec le repli d'octaves.

- **1 468** trous, autant de notes que dans le fichier.
- **0** note hors gamme.
- Le carton n'est pas encore enregistré (pas de chemin).

Vous pouvez l'écouter, le retravailler, ou l'enregistrer.

_Carton après ce tour : 1468 trous._

## Tour 3 (116 s)

**Demande** : Des notes n'ont pas trouvé leur place dans la gamme. Lesquelles, à quels moments, et comment réparer les passages abîmés ?

**Outils** : `query checks`, `query book`, `query midi_fit`, `query help`, `query holes`, `query help`, `query help`, `query help`, `query catalog`

**Réponse** :

Aucune note n’a été laissée hors gamme. Après l’import à +4 avec repli d’octaves, le rapport compte **1 468 notes placées et 0 note sans piste**. La liste des hauteurs non couvertes est vide : je ne peux donc pas vous citer des notes manquantes, il n’y en a pas.

Ce qui abîme le carton, ce sont les **chevauchements** : **513** signalements, tous du type *OverlappingHole*. Le repli a posé sur la même piste des notes qui étaient à des octaves différentes. Deux trous sur la même piste au même moment, c’est la même anche : le second n’a pas de place à lui.

Le contrôle ne renvoie que les huit premiers, et la liste des trous est tronquée. Voici ceux que je peux dater d’après ces données, pas les 513.

| Moment | Piste | Note posée | Trous | Ce qui se passe |
|---|---|---|---|---|
| 1:21,0 (81,0 s) | 0, basse | 48, do | 319 et 322 | deux trous identiques, 3,0 s |
| 1:30,0 (90,0 s) | 1, basse | 50, ré | 387 et 388 | deux trous identiques, 3,0 s |
| 1:34,5 (94,5 s) | 0, basse | 48, do | 430 et 431 | deux trous identiques, 3,0 s |
| 1:39,0 (99,0 s) | 4, basse | 53, fa | 452 et 456 | deux trous identiques, 3,0 s |
| 1:57,5 (117,5 s) | 4, basse | 53, fa | 551 et 547 | le court trou tombe dans le long |
| 2:02,0 (122,0 s) | 4, basse | 53, fa | 573 et 569 | même cas |
| 4:21,0 (261,0 s) | 0, basse | 48, do | 1280 et 1282 | le second commence à la microseconde où le premier finit ; pour le contrôle, c’est déjà un chevauchement |

La basse n’a qu’une piste par hauteur. Deux octaves de la même note y tombent forcément l’une sur l’autre. Le chant a deux ou trois pistes par classe : il encaisse mieux, mais pas sans limite.

**Réparation.** `edit.merge` fond les trous qui se chevauchent sur une même piste en un seul trou, la réunion de leurs durées. Un doublon exact (319/322, 387/388, 430/431, 452/456) disparaît sans rien changer à ce qu’on entend. Un chevauchement partiel devient une seule tenue : les deux voix repliées ne redeviennent pas deux notes, l’orgue n’a pas la piste d’octave d’origine. C’est un seul pas d’annulation : **Annuler** restaure le carton.

Je ne lance pas la fusion tant que vous ne me le demandez pas. Vous voulez que je fusionne les 513 chevauchements ?

_Carton après ce tour : 1468 trous._

## Tour 4 (16 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `query book`, `command edit.merge`, `query book`

**Écriture** : `edit.merge`, appliquée

**Réponse** :

La fusion est écrite dans le carton **debussy-clair-de-lune** (42 Type Odin).

- Avant : **1 468** trous.
- Après : **1 126** trous.
- **342** trous ont été absorbés : chaque chevauchement sur une même piste est devenu un seul trou, la réunion des durées.

Un doublon exact ne change pas ce qu’on entend. Un chevauchement partiel devient une seule tenue : les deux voix repliées ne redeviennent pas deux notes.

**Annuler** restaure le carton.

_Carton après ce tour : 1126 trous._

## Tour 5 (26 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query book`

**Réponse** :

Le contrôle est propre : **0 problème**. Aucun trou trop court, aucun intervalle trop court, aucun chevauchement.

Depuis l'import, une seule modification a été écrite : la fusion des chevauchements. Le reste du carton n'a pas bougé.

| | À l'import (+4, repli) | Maintenant |
|---|---|---|
| Trous | 1 468 | **1 126** |
| Chevauchements | 513 | **0** |
| Notes hors gamme | 0 | 0 |
| Durée | 322,5 s | 322,5 s |
| Instrument / gamme | 42 Type Odin / 42 Odin | identique |
| Pistes | 42, BASSE et CHANT | identique |
| Vitesse | 60 mm/s | identique |
| Titre | debussy-clair-de-lune | identique |
| Enregistré | non | non, carton encore modifié |

**342** trous ont été absorbés (1 468 − 1 126). Chaque paire en conflit sur une même piste est devenue un seul trou, la réunion des durées. Les doublons exacts (par exemple 1:21, 1:30, 1:34,5 et 1:39 sur la basse) n'ont rien changé à ce qu'on entend. Les chevauchements partiels, dont la jonction à 4:21, sont devenus une seule tenue : les deux voix repliées ne sont pas redevenues deux notes.

Aucune hauteur n'a été ajoutée, retirée de la gamme, ni retransposée. **Annuler** remet les 1 468 trous de l'import.

_Carton après ce tour : 1126 trous._
