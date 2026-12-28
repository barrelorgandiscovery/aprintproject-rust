# Bach, Menuet en sol BWV Anh. 114

Tâche : transformer dans l'éditeur de modèle. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/BachJS/BWVAnh114/anna-magdalena-04/anna-magdalena-04.mid (Public Domain).

## Tour 1 (10 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/bach-minuet-g-major.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

Le fichier `bach-minuet-g-major.mid` tient sur le **42 Type Odin** sans rien laisser de côté, avec un décalage de **+5 demi-tons**.

| | |
|---|---|
| Notes | 204 |
| Canaux | 0 et 1 |
| Durée | environ 41,1 s |
| Ambitus d’origine | MIDI 43–83 |
| Tonalité | 1 dièse, majeur — Sol majeur |
| Percussion | aucune |

La gamme est chromatique : basse 12 notes (48–59), chant 30 notes (60–89). Aucune classe n’est absente.

**Meilleure transposition : +5 demi-tons** (Sol majeur → Do majeur).

- 204 notes couvertes, 0 hors gamme
- Le pliage d’octave n’ajoute rien (déjà 204)
- 138 notes de basse, dont 18 tombent sur la piste de basse
- Hauteurs non couvertes : aucune

Les suivantes :

| Demi-tons | Couvert | Manquant | Basse sur piste basse |
|---|---|---|---|
| **+5** | **204** | **0** | 18 |
| +6 | 204 | 0 | 13 |
| +3 | 202 | 2 | 30 |
| +4 | 202 | 2 | 30 |

+5 l’emporte sur +6 : même couverture, plus de notes de basse sur la piste de basse, et décalage plus petit. +3 et +4 placent davantage de basses sur la piste basse, mais laissent 2 notes dehors.

Je n’importe pas encore. Si ce décalage vous convient, dites-le et j’ouvre le carton.

_Carton après ce tour : 0 trous._

## Tour 2 (8 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

Le carton **bach-minuet-g-major** est ouvert sur le **42 Type Odin**, transposé de **+5 demi-tons**.

- 204 trous importés
- 0 note hors gamme
- pas de pliage d’octave

_Carton après ce tour : 204 trous._

## Tour 3 (17 s)

**Demande** : Dans l'éditeur de modèle, construis une transformation qui raccourcit de 20 % les notes de la mélodie et ouvre le résultat dans un nouveau carton. La basse ne doit pas changer.

**Outils** : `command model.build`, `command model.run`

**Écriture** : `model.run`, appliquée

**Réponse** :

La transformation est en place dans l’éditeur de modèle et a été exécutée.

Le carton d’origine **bach-minuet-g-major** n’a pas changé. Un nouveau carton s’est ouvert sur le **42 Type Odin** :

- 204 trous, comme à l’origine
- durée inchangée, 41,1 s
- trou le plus court : 2,3 mm
- aucun contrôle en erreur

Le script raccourcit de 20 % les notes du groupe **CHANT** et recopie la **BASSE** telle quelle. Le modèle reste dans l’éditeur : vous pouvez le relancer ou l’enregistrer depuis la fenêtre.

_Carton après ce tour : 204 trous._

## Tour 4 (16 s)

**Demande** : Finalement 20 % c'est trop. Corrige la boîte pour raccourcir de 10 % et relance.

**Outils** : `query model`, `command model.script`, `command model.run`

**Écriture** : `model.run`, appliquée

**Réponse** :

La boîte « Raccourcir le chant » garde maintenant 90 % de la longueur des notes du groupe CHANT. La basse est recopiée telle quelle.

Le modèle a été relancé. Le carton d’origine **bach-minuet-g-major** n’a pas changé. Un nouveau carton s’est ouvert sur le **42 Type Odin** :

- 204 trous
- durée inchangée, 41,1 s
- trou le plus court : 2,6 mm
- aucun contrôle en erreur

_Carton après ce tour : 204 trous._
