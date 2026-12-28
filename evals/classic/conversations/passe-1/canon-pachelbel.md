# Pachelbel, Canon in D

Tâche : varier une reprise. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/PachelbelJ/CanonInD/CanonInD.mid (Public Domain).

## Tour 1 (24 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/pachelbel-canon-d.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

Le fichier `pachelbel-canon-d.mid` tient entièrement sur le **42 Type Odin** sans transposition.

**Fichier**
- 138 notes, canal 1, pas de percussion
- Étendue MIDI 54–78 (fa♯3–fa♯5)
- Tonalité : ré majeur (2 dièses)
- Durée : 2 min 56 s

**Couverture**
Les notes sont uniquement celles de ré majeur (ré, mi, fa♯, sol, la, si). Aucune hauteur hors gamme : `unmatched_pitches` est vide. Le pliage d’octave n’ajoute rien : 138 notes déjà couvertes, avec ou sans pliage.

**Transpositions classées** (toutes à 138/138, 0 note manquante)

| Demi-tons | Notes placées | Basse sur la basse |
|---|---|---|
| **0** | 138 | 34 |
| −1 | 138 | 34 |
| +1 | 138 | 23 |
| −2 | 138 | 45 |
| +2 | 138 | 23 |
| −3 | 138 | 55 |
| +3 | 138 | 10 |
| −4 | 138 | 55 |

**Proposition :** **0 demi-ton**. C’est le meilleur choix : couverture complète, puis le plus petit décalage. Le canon reste en ré majeur, tonalité d’origine, et la gamme chromatique du 42 (basse + chant) la joue telle quelle.

Si vous préférez plus de notes sur le jeu de basse, −2 en place 45 (au lieu de 34), toujours sans note perdue, mais ce n’est pas le classement retenu.

Dites oui pour importer à 0 demi-ton (ou indiquez un autre décalage). Je n’écris le carton qu’après votre accord.

_Carton après ce tour : 0 trous._

## Tour 2 (6 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

Le carton **pachelbel-canon-d** est importé sur le **42 Type Odin**, à **0 demi-ton**.

- 138 trous, 0 note hors gamme
- Tonalité d’origine conservée (ré majeur)
- Le carton n’est pas encore enregistré sur disque

Annuler restaure le carton. Dites-moi si vous voulez l’enregistrer, l’écouter ou l’arranger.

_Carton après ce tour : 138 trous._

## Tour 3 (195 s)

**Demande** : La mélodie se répète beaucoup. Propose-moi une petite variation ornementale pour un passage, en restant jouable.

**Outils** : `query holes`, `query holes`, `query holes`, `query holes`, `query holes`

**Réponse** :

Le 42 Type Odin n’a que BASSE et CHANT, sans registres : je le traite comme un petit orgue de rue, où l’on varie les notes plutôt que les masses. Les pages utilisées, *Petits orgues de rue › 7. Contre-chant et ornements* et *Construire la forme sans registres*, ne sont pas relues : à vérifier à l’oreille ou avec un arrangeur.

Passage retenu : la cellule de croches **61,5–64 s**, qui recopie **56,5–59 s**. Rien d’autre ne sonne. Notes déjà là, toutes au CHANT :

- 61,5 fa♯4, 62,0 mi4, 62,5 sol4, 63,0 fa♯4, 63,5 mi4 (0,5 s chacune)
- 64,0 ré4, tenu 1 s

Sans basse, deux lectures voisines : fragment de ré majeur, le sol étant note de passage, ou simple gamme. La première fois resterait nue. La gamme peut jouer toutes les notes ci-dessous ; elle ne peut pas refaire la même hauteur sans un écart, et je ne coupe pas les trous déjà écrits.

1. **Tierces diatoniques au CHANT**, sur la deuxième fois seulement : la4, sol4, si4, la4, sol4, puis fa♯4 sur l’attaque du ré4 (0,5 s). Le sol4 du chant reçoit une tierce, pas une seconde.
2. **Contre-chant tenu, si4 au CHANT**, de 61,5 à 64,5 s. Quarte, quinte, tierce puis sixte avec la cellule : une seule note lente, comme le conseille Müller.
3. **Même cellule à l’octave supérieure au CHANT** : fa♯5, mi5, sol5, fa♯5, mi5, ré5, mêmes durées. Plus plein, toujours sans note hors gamme.

Les trois restent dans le groupe CHANT. Dites-moi l’option, le groupe si vous en voulez un autre, et si vous voulez le tout une octave plus haut. Je n’écris rien avant votre choix.

_Carton après ce tour : 138 trous._

## Tour 4 (13 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `query help`, `command hole.add_many`

**Écriture** : `hole.add_many`, appliquée

**Réponse** :

Les six tierces sont écrites au CHANT, sur la deuxième cellule seulement (61,5–64 s).

- 61,5 s : la4
- 62,0 s : sol4
- 62,5 s : si4
- 63,0 s : la4
- 63,5 s : sol4
- 64,0 s : fa♯4, sur l’attaque du ré4

Chaque trou dure 0,5 s. Le carton passe de 138 à 144 trous. La première énonciation (56,5–59 s) reste nue. Annuler restaure le carton.

_Carton après ce tour : 144 trous._

## Tour 5 (103 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query book`, `query holes`, `query holes`, `view studio`, `query holes`, `query help`

**Réponse** :

Depuis l'import, un seul changement : six trous ajoutés au CHANT. Rien n'a été déplacé ni effacé. Le carton **pachelbel-canon-d** reste sur le **42 Type Odin**, gamme **42 Odin**, 176 s, 60 mm/s, non enregistré. Il passe de 138 à 144 trous.

| Id | Instant | Note | Piste |
|---|---|---|---|
| 139 | 61,5 s | la4 | 19 |
| 140 | 62,0 s | sol4 | 17 |
| 141 | 62,5 s | si4 | 21 |
| 142 | 63,0 s | la4 | 19 |
| 143 | 63,5 s | sol4 | 17 |
| 144 | 64,0 s | fa♯4 | 16 |

Chaque trou dure 0,5 s. Ce sont les tierces de la deuxième cellule.

**Contrôle :** 24 chevauchements, aucun trou trop court, aucun écart trop court. Le nombre et le type sont les mêmes qu'à l'import. Ces 24 trous n'ont pas été touchés par la variation. Le contrôle ne donne que les 8 premiers identifiants, tous à la BASSE, là où deux notes de même hauteur se suivent sans écart :

- piste 9, si3 : trous 73 et 74 (94 s et 95 s)
- piste 7, la3 : trous 75 et 76 (96 s et 97 s)
- piste 5, sol3 : trous 77 et 78 (98 s et 99 s)
- piste 7, la3 : trous 79 et 80 (100 s et 101 s)

Les six trous ajoutés ne figurent pas dans cette liste. Je n'ai pas fusionné.

_Carton après ce tour : 144 trous._
