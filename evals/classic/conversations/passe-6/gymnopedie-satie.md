# Satie, Gymnopedie No. 1

Tâche : faire oublier les attaques. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/SatieE/gymnopedie_1/gymnopedie_1.mid (Public Domain).

## Tour 1 (8 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/satie-gymnopedie-1.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

Le fichier `satie-gymnopedie-1.mid` est lu : 282 notes, canaux 0 et 1, durée 141 s, ambitus 33–81 (la2–la5). Armure : 2 dièses, mode mineur, donc si mineur. Le 42 Type Odin est chromatique (basse 48–59, chant 60–89), donc la tonalité d’arrivée est jouable.

Classement des transpositions, sans repli d’octave :

| Demi-tons | Notes posées | Manquantes | Basses tombant sur la piste basse |
|---|---|---|---|
| +10 | 276 | 6 | 50 / 112 |
| +11 | 271 | 11 | 50 / 112 |
| +12 | 265 | 17 | 46 / 112 |
| +13 | 264 | 18 | 46 / 112 |

Avec repli d’octave, +10 place les 282 notes (0 manquante). C’est le meilleur choix : plus de notes posées, puis le plus petit décalage.

Je propose **+10 demi-tons, avec repli d’octave** : si mineur devient ré mineur. Les 112 notes de basse ne tiennent pas toutes sur les 12 pistes de basse (53 seulement) ; le reste monte au chant. On pourra les retravailler ensuite.

Dites-moi si j’importe avec +10 et le repli d’octave.

_Carton après ce tour : 0 trous._

## Tour 2 (7 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

Importé : **satie-gymnopedie-1**, 42 Type Odin, **+10 demi-tons** avec repli d’octave, **282 trous**, aucune note hors gamme. Le carton n’est pas encore enregistré. Undo restaure le carton vide.

_Carton après ce tour : 282 trous._

## Tour 3 (15 s)

**Demande** : Les attaques sont trop franches, trop brutales pour ce morceau. Comment les faire oublier ? Propose-moi des solutions.

**Réponse** :

Les pages *Psychoacoustique : faire oublier l’attaque* et *Petits orgues de rue* (non relues : à vérifier à l’oreille) indiquent que, sur un petit orgue de rue à un seul timbre, l’oreille oublie l’attaque si les accords ne partent pas tous ensemble, et qu’il faut garder une attaque nette seulement pour les accents. Un legato partout ou un détaché partout fait tout sonner pareil.

Trois façons de le faire, sans sortir des pistes BASSE et CHANT déjà au carton :

1. **Étaler le chant, garder la basse sur le temps.** Les notes du CHANT qui partent ensemble se décalent de 20 ms, grave vers aigu, sans bouger la fin. La BASSE reste nette : c’est elle qui porte le rythme. Environ 20 ms, c’est l’ordre de grandeur du temps de parole d’un tuyau autour du do5 (MIDI 60).
2. **Étaler les deux groupes.** Même décalage de 20 ms partout. Plus doux, mais la basse perd son appui : moins adapté à une danse, acceptable pour une Gymnopédie.
3. **Étaler davantage le chant, 40 ms.** L’arpège s’entend clairement. Les trous trop courts pour garder 3 mm après le décalage ne bougent pas.

Je recommande la 1. Laquelle voulez-vous ?

_Carton après ce tour : 282 trous._

## Tour 4 (32 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `command script.run`, `command script.run`

**Écriture** : `script.run`, appliquée

**Réponse** :

L’étalement est écrit dans le carton. **128 trous du CHANT** partent plus tard, de 20 ms en 20 ms, du grave vers l’aigu. La fin de chaque trou ne bouge pas. La **BASSE** reste sur le temps.

| | Avant | Après |
|---|---|---|
| Trous | 282 | 282 |
| TouchingOnly | 46 | 34 |
| Trou le plus court | 60,0 mm | 55,2 mm |

Aucun trou n’a été supprimé : ceux trop courts pour garder 3 mm n’ont pas bougé. Les 34 TouchingOnly qui restent sont des notes qui se touchent bout à bout, pas des chevauchements. Le prix musical : le chant s’arpège un peu, la basse garde l’appui. Undo restaure le carton.

_Carton après ce tour : 282 trous._

## Tour 5 (21 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query checks`, `view studio`

**Réponse** :

Le carton **satie-gymnopedie-1** (42 Type Odin, gamme 42 Odin) compte toujours **282 trous**, sur **141 s**. Rien n’a été ajouté ni retiré depuis l’import. La tête de lecture est à 1:06, sur le premier contact.

**Contrôle.** 34 signalements, tous **TouchingOnly** : deux notes se touchent bout à bout, aucune ne se recouvre. Tous sont sur la piste 0, MIDI 48 (C4). Les huit premiers portent les identifiants 292 à 299, à 66 s, 69 s, 72 s, 75 s, 78 s, 81 s, 84 s et 87 s. Répartition par tranche de 10 s : 0:20 (2), 0:50 (2), 1:00 (2), 1:10 (5), 1:20 (4), 1:30 (2), 1:40 (5), 1:50 (3), 2:00 (4), 2:10 (5).

**Depuis l’import.** L’import avait posé 282 trous, aucune note hors gamme, et **46 TouchingOnly**. Le script d’étalement a seulement retardé **128 attaques du CHANT**, de 20 ms en 20 ms, grave vers aigu, sans bouger les fins. La BASSE n’a pas bougé. Résultat : **46 → 34 TouchingOnly**, trou le plus court **60,0 mm → 55,2 mm**. Douze contacts ont disparu parce que le chant ne part plus en même temps que la note précédente. Le carton n’est pas enregistré. Undo restaure l’état d’avant ce script.

_Carton après ce tour : 282 trous._
