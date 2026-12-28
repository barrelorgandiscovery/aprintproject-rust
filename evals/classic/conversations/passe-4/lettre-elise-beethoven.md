# Beethoven, Fur Elise WoO 59

Tâche : notes répétées. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/BeethovenLv/WoO59/fur_Elise_WoO59/fur_Elise_WoO59.mid (Public Domain).

## Tour 1 (43 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/beethoven-fur-elise.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

Le fichier `beethoven-fur-elise.mid` contient 905 notes, sur les canaux 0 et 1, sans percussion. Il dure environ 2 min 10 s (130 417 ms). L’étendue va du MIDI 33 au MIDI 100, et l’armure indique la mineur.

Le 42 Type Odin est chromatique : basse 48–59, chant 60–89, sans groupe d’accompagnement (page « Gammes livrées », non relue : à vérifier à l’oreille ou avec un arrangeur). Toutes les classes de hauteur existent, mais pas sur toute l’étendue du fichier.

**Meilleure transposition : +10 demi-tons** (la mineur → sol mineur, équivalent à −2).

| Décalage | Notes posées | Hors gamme | Avec repli d’octave | Basse sur la basse |
|---|---|---|---|---|
| **+10** | **860 / 905** | **45** | **905 / 905** | 144 (147 avec repli) |
| +8 | 856 | 49 | 905 | 133 |
| +9 | 855 | 50 | 905 | 139 |
| +5 | 847 | 58 | 905 | 166 |
| +3 | 845 | 60 | 905 | 188 |

Après +10, l’étendue devient 43–110. Les 45 notes manquantes tombent sous 48 ou au-dessus de 89. Le repli d’octave les ramène toutes dans la gamme : 0 note perdue. C’est le meilleur choix (plus de notes posées, puis plus petit décalage). +3 place un peu mieux la basse (188 contre 144), mais laisse 60 notes dehors avant repli.

Je propose d’importer à **+10 demi-tons, avec repli d’octave**. Dites-moi si je lance l’import ainsi, ou si vous préférez un autre décalage.

_Carton après ce tour : 0 trous._

## Tour 2 (17 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

L’import est fait. Le carton **beethoven-fur-elise** est ouvert sur le **42 Type Odin**, à **+10 demi-tons** (sol mineur), avec le repli d’octave.

- **905** trous importés
- **0** note hors gamme
- aucun doublon de groupe

Le carton n’est pas encore enregistré sur le disque. Dites-moi si vous voulez l’enregistrer, l’écouter, ou travailler l’arrangement.

_Carton après ce tour : 905 trous._

## Tour 3 (182 s)

**Demande** : Est-ce que les notes répétées seront bien détachées sur le papier ? Trouve les endroits à problème et propose-moi des corrections.

**Outils** : `query checks`, `query holes`, `command script.run`, `command script.run`

**Réponse** :

Non. Sur le papier, une note répétée ne reprend que s'il reste un pont de carton entre les deux trous de la même piste. Ici, ce pont manque presque partout : la note tenue ne se redétachera pas. Le carton n'a pas été modifié.

Le studio signale **208** chevauchements. Mesuré sur les pistes, à 60 mm/s :

- **165** paires successives ont moins de 3 mm d'écart, sur **20** pistes
- **162** se touchent (écart 0)
- **2** se recouvrent vraiment
- **3** trous font moins de 3 mm (le plus court : **1,3 mm**)
- un trou courant fait environ **12,5 mm**

Les endroits les plus serrés :

| Endroit | Piste | Note | Groupe | Paires | Écart |
|---|---|---|---|---|---|
| 75,0 s à 84,6 s (4 500 mm) | 5 | 55 | BASSE | 45 | 0 |
| 85,0 s à 90,0 s | 5 | 55 | BASSE | 24 | jusqu'à −208 ms |
| 90,0 s | 6 | 56 | BASSE | 17 | 0 |
| 81,25 s (4 875 mm) | 0 | 48 | BASSE | 5 | 0, trous 552 à 567 |
| 83,75 s | 1 | 50 | BASSE | 5 | 0, trous 587 et 590 |
| 82,5 s | 41 | 49 | BASSE | 5 | 0 |
| 130,0 s | 5 | 55 | BASSE | 1 | −417 ms |

Le chant est moins chargé : surtout les pistes 36 (note 86), 27 (77), 20 (70) et 24 (74), par paquets de 1 à 3, écart 0. La page « Techniques communes aux cartons » rappelle qu'il faut un pont assez large pour que la note reparle. Cette page n'est pas relue : à vérifier à l'oreille ou avec un arrangeur.

J'ai simulé la correction habituelle, sans écrire le carton : pont de **3 mm**, trou d'au moins **3 mm**. S'il n'y a pas la place pour les deux, les trous sont joints.

- **905 → 903** trous
- **2** attaques jointes, donc perdues (les deux vrais recouvrements)
- **0** problème restant
- trou le plus court : **1,3 mm → 3,0 mm**

Le coût musical est faible : la tenue qui précède chaque répétition perd 3 mm, soit 50 ms, et presque toutes les attaques restent. Seules 2 sont fondues dans le trou d'avant.

Deux options :

1. Appliquer ce réglage (3 mm / 3 mm). C'est celui que je recommande.
2. Ne rien changer, et réécouter d'abord les passages de basse vers 75 s et 85 s.

Dites-moi si j'applique l'option 1. Annuler restaurera le carton.

_Carton après ce tour : 905 trous._

## Tour 4 (17 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `command script.run`

**Écriture** : `script.run`, appliquée

**Réponse** :

C'est écrit dans le carton. Annuler restaure le carton.

- **905 → 903** trous
- **208** chevauchements → **0**
- trou le plus court : **1,3 mm → 3,0 mm**
- **2** attaques jointes au trou précédent, donc perdues

Les notes répétées ont maintenant un pont de 3 mm. La tenue qui précède chaque répétition est raccourcie d'autant (50 ms à 60 mm/s). Le carton reste non enregistré.

_Carton après ce tour : 903 trous._
