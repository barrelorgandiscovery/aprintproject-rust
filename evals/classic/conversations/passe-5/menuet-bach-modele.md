# Bach, Menuet en sol BWV Anh. 114

Tâche : transformer dans l'éditeur de modèle. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/BachJS/BWVAnh114/anna-magdalena-04/anna-magdalena-04.mid (Public Domain).

## Tour 1 (13 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/bach-minuet-g-major.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

Le menuet de Bach tient entièrement sur le 42 Type Odin à +5 demi-tons, sans note hors gamme. Je n’importe pas encore : dites-moi si je prends cette transposition.

Fichier : `evaluation_import_strategies/midi/bach-minuet-g-major.mid`  
Instrument : 42 Type Odin (gamme 42 Odin)

- 204 notes, canaux 0 et 1, aucune percussion
- Durée : environ 41,1 s
- Étendue : MIDI 43 à 83
- Armure : 1 dièse, mode majeur (sol majeur)

Couverture de la gamme : basse et chant chromatiques, aucune classe absente. Le pliage d’octave ne change rien : les 204 notes tiennent déjà sans pliage.

Classement (plus de notes placées, puis plus petit décalage) :

| Demi-tons | Notes placées | Manquantes | Notes de basse sur la piste basse |
|---|---|---|---|
| +5 | 204 | 0 | 18 / 138 |
| +6 | 204 | 0 | 13 / 138 |
| +3 | 202 | 2 | 30 / 138 |
| +4 | 202 | 2 | 30 / 138 |

Proposition : **+5 demi-tons** (sol majeur vers do majeur). Les 204 notes sont sur la gamme, aucune hauteur ne manque, et le pliage d’octave n’est pas nécessaire. +6 est aussi complet, mais place moins de basses sur la piste basse. +3 et +4 en placent davantage (30), au prix de 2 notes hors gamme.

Je n’ai pas encore écrit le carton. Si vous acceptez +5, je l’importe et vous pourrez ensuite le travailler. Undo n’existe qu’après cette écriture.

_Carton après ce tour : 0 trous._

## Tour 2 (6 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

Le carton est importé.

- Titre : bach-minuet-g-major
- Instrument : 42 Type Odin
- Transposition : +5 demi-tons
- 204 trous, 0 note hors gamme
- Pliage d’octave : non

Le carton est prêt à être travaillé.

_Carton après ce tour : 204 trous._

## Tour 3 (15 s)

**Demande** : Dans l'éditeur de modèle, construis une transformation qui raccourcit de 20 % les notes de la mélodie et ouvre le résultat dans un nouveau carton. La basse ne doit pas changer.

**Outils** : `command model.build`, `command model.run`

**Écriture** : `model.run`, appliquée

**Réponse** :

La transformation est construite et exécutée dans l’éditeur de modèle. Le carton d’origine, **bach-minuet-g-major**, n’a pas changé.

- Les notes du groupe **CHANT** sont ramenées à 80 % de leur longueur (raccourcies de 20 %).
- Les notes du groupe **BASSE** gardent leur longueur.
- Un nouveau carton s’ouvre sur **42 Type Odin** : 204 trous, durée 41,1 s, trou le plus court 2,3 mm, aucun problème signalé.

Le modèle peut être relancé depuis l’éditeur. L’annulation ne s’applique pas ici : le premier carton est intact, et le nouveau peut être fermé.

_Carton après ce tour : 204 trous._

## Tour 4 (16 s)

**Demande** : Finalement 20 % c'est trop. Corrige la boîte pour raccourcir de 10 % et relance.

**Outils** : `query model`, `command model.script`, `command model.run`

**Écriture** : `model.run`, appliquée

**Réponse** :

La boîte est corrigée et le modèle a été relancé. Le carton d'origine, **bach-minuet-g-major**, n'a pas changé.

- Les notes du groupe **CHANT** sont ramenées à 90 % de leur longueur (raccourcies de 10 %).
- Les notes du groupe **BASSE** gardent leur longueur.
- Un nouveau carton s'ouvre sur **42 Type Odin** : 204 trous, durée 41,1 s, trou le plus court 2,6 mm, aucun problème signalé.

L'annulation ne s'applique pas ici : le premier carton est intact, et le nouveau peut être fermé.

_Carton après ce tour : 204 trous._
