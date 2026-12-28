# Beethoven, Ode to Joy

Tâche : ajouter des accords sur tout le morceau. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/BeethovenLv/ode/ode.mid (Public Domain).

## Tour 1 (12 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/beethoven-ode-to-joy.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

**Beethoven, Ode à la joie** — 238 notes, canaux 1 et 2, 38,4 s. Étendue MIDI 43–74. Armure : 1 dièse, majeur (Sol majeur). Aucune percussion. Instrument visé : **42 Type Odin** (gamme 42 Odin, chromatique : basse et chant seulement).

**Couverture.** Les 12 classes sont présentes dans le fichier. La gamme du 42 les couvre toutes (basse : 1 piste par classe ; chant : 2 ou 3). Aucune hauteur n’est hors échelle après transposition.

**Transpositions classées** (notes couvertes, puis notes de basse réellement sur la basse) :

| Demi-tons | Notes couvertes | Basse sur piste de basse | Non couvertes |
|---|---|---|---|
| **+5** | 238 / 238 | **40 / 68** | 0 |
| +6 | 238 / 238 | 36 / 68 | 0 |
| +7 | 238 / 238 | 34 / 68 | 0 |
| +8 | 238 / 238 | 30 / 68 | 0 |
| +9 | 238 / 238 | 28 / 68 | 0 |
| +10 | 238 / 238 | 8 / 68 | 0 |
| +11 | 238 / 238 | 8 / 68 | 0 |
| +12 | 238 / 238 | 6 / 68 | 0 |

Le pliage d’octave ne change rien : 238 notes déjà couvertes sans pliage.

**Proposition.** +5 demi-tons. C’est le seul décalage qui place les 238 notes, et celui qui met le plus de basses sur les pistes de basse (40 sur 68). Les autres décalages couvrent aussi tout, mais la basse tombe moins souvent sur la voix de basse. Aucune hauteur ne manque.

Je n’importe pas tant que vous n’avez pas accepté. Dites oui pour **+5**, ou indiquez un autre décalage.

_Carton après ce tour : 0 trous._

## Tour 2 (6 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

Import terminé. Le carton **beethoven-ode-to-joy** est ouvert sur le **42 Type Odin**, transposé de **+5** demi-tons.

- 238 trous écrits, aucun note hors gamme.
- Pas de pliage d’octave.
- Le carton n’est pas encore enregistré.

**Annuler** restaure le carton. Vous pouvez maintenant l’écouter ou l’enregistrer.

_Carton après ce tour : 238 trous._

## Tour 3 (237 s)

**Demande** : Je voudrais des accords d'accompagnement sous la mélodie, sur tout le morceau. Qu'est-ce que tu proposes ?

**Outils** : `query holes`, `query scale`, `query holes`, `query holes`, `query holes`, `query holes`

**Réponse** :

Le carton est déjà harmonisé, pas une mélodie seule. Après le +5, l'Ode est en do majeur. Le chant porte la mélodie en haut (mi–sol, parfois ré–sol) et, presque à chaque temps, deux ou trois voix plus graves. La basse (groupe BASSE, do3–si3) n'entre que par endroits. Elle manque notamment à l'ouverture, aux mesures en do des phrases, et sur plusieurs temps de sol. À la fin, do2 est tenu avec do et mi. Le sol de l'accord final n'est pas tenu jusqu'au bout.

La gamme 42 Odin joue les douze classes dans les deux groupes. La basse n'a qu'une octave (do3–si3). Un deuxième do plus grave n'existe pas. Rien à transposer pour les accords. Les tiers et les quintes de do, sol, fa et ré sont jouables. Ce n'est pas la gamme qui les interdit.

C'est un petit orgue de rue (deux groupes, pas de registres). Comme le timbre ne change pas, on varie la densité, pas la masse. Page utilisée : Petits orgues de rue › Méthode › 5. Ajouter l'accompagnement (non relue : à vérifier à l'oreille ou avec un arrangeur). Les accords restent courts, plus graves que le chant, et cinq notes simultanées au plus, surtout si elles sont tenues. La basse porte le rythme.

Trois options, sans rien écrire tant que vous n'avez pas choisi.

1. **Basse de fondamentale seulement** (groupe BASSE). Sur les temps forts où aucune basse ne sonne, j'ajoute la fondamentale, un temps, sans toucher au chant. Do2 (piste 0) sous les temps de do, sol2 (piste 5) sous les temps de sol qui n'ont pas encore de basse. On laisse de côté la tierce et la quinte à la basse. Elles sont déjà dans le chant. C'est le plus sûr pour l'air.

2. **Basse puis accord court.** Même basse, puis deux sons d'accord dans le bas du CHANT (do4–si4), plus graves que la mélodie, seulement sur une piste libre. On saute le temps si la piste est déjà prise, pour ne pas superposer un trou. Densité plus forte aux cadences, basse seule ailleurs.

3. **Le minimum.** Seulement les vides les plus utiles : do2 à l'ouverture et aux reprises des phrases, sol2 sur les deux temps de sol sans basse, et un sol pour compléter l'accord final si la piste est libre. Le reste du carton reste tel quel.

Je ne transpose pas davantage. Laquelle gardez-vous, et sur quels groupes ?

_Carton après ce tour : 238 trous._

## Tour 4 (219 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `query help`, `command hole.add_many`

**Écriture** : `hole.add_many`, appliquée

**Réponse** :

C’est écrit. Dix fondamentales de basse, un temps chacune, sans rien ajouter au chant.

- **Do2**, piste 0 : 0 s, 3,6 s, 4,8 s, 9,6 s, 13,2 s, 14,4 s, 28,8 s et 32,4 s.
- **Sol2**, piste 5 : 6,0 s et 15,6 s.

Le carton passe de 238 à 248 trous. **Annuler** restaure le carton.

_Carton après ce tour : 248 trous._

## Tour 5 (184 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query checks`, `query book`, `query holes`, `query holes`, `query holes`, `view studio`, `query holes`

**Réponse** :

Le contrôle est le même qu’à l’import. Rien de ce qui a été ajouté n’est signalé.

**Contrôle.** 142 problèmes, tous des chevauchements. Aucun trou trop court, aucun écart trop court. La gamme n’a pas de minimum. Les huit premiers signalés, avec la piste lue dans le carton :

| Trous | Piste | Note | Début |
|---|---|---|---|
| 210, 215 | 4, BASSE | fa2 | 33,0 s et 33,6 s |
| 50, 54, 57 | 5, BASSE | sol2 | 7,2 s, 8,1 s et 8,4 s |
| 107, 112 | 5, BASSE | sol2 | 16,8 s et 17,4 s |
| 119 | 5, BASSE | sol2 | 19,2 s |

La tête de lecture est sur le trou 210. Ces trous viennent de l’import. Aucun des dix ajoutés (239 à 248) n’y figure.

**Depuis l’import**, uniquement ces dix fondamentales, 600 ms chacune. Le chant n’a pas changé. Titre, instrument 42 Type Odin, gamme 42 Odin et longueur 38,4 s non plus.

- Do2, piste 0 : 0 s (239), 3,6 s (240), 4,8 s (241), 9,6 s (243), 13,2 s (244), 14,4 s (245), 28,8 s (247), 32,4 s (248).
- Sol2, piste 5 : 6,0 s (242), 15,6 s (246).

238 trous à l’import, 248 maintenant. Le carton n’est pas enregistré.

_Carton après ce tour : 248 trous._
