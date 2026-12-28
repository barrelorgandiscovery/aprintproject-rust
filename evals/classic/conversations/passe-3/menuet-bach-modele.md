# Bach, Menuet en sol BWV Anh. 114

Tâche : transformer dans l'éditeur de modèle. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/BachJS/BWVAnh114/anna-magdalena-04/anna-magdalena-04.mid (Public Domain).

## Tour 1 (28 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/bach-minuet-g-major.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

Le fichier `bach-minuet-g-major.mid` tient entièrement sur le **42 Type Odin** en **+5 demi-tons**. Rien n’est importé pour l’instant.

**Fichier**
- 204 notes, canaux 0 et 1, aucune percussion
- étendue MIDI 43–83
- armure : 1 dièse, majeur (sol majeur)
- durée : environ 41,1 s

**Couverture du 42 Type Odin**
Gamme chromatique, basse et chant seulement. Avec **+5**, les 204 notes tombent sur la gamme (48–88), aucune hauteur ne manque. Le repli d’octaves n’ajoute rien : 204 notes aussi, donc inutile.

**Transpositions classées**

| Décalage | Notes couvertes | Manquantes | Basse sur la basse (sur 138) |
|---|---|---|---|
| **+5** | **204** | **0** | 18 |
| +6 | 204 | 0 | 13 |
| +3 | 202 | 2 | 30 |
| +4 | 202 | 2 | 30 |
| +7 | 202 | 2 | 13 |
| +8 | 202 | 2 | 10 |
| +1 | 201 | 3 | 39 |
| +2 | 201 | 3 | 39 |

**Proposition : +5** (sol majeur vers do majeur). C’est le meilleur classement : tout est couvert, et le décalage est plus petit que +6, qui couvre aussi tout mais place moins de basses sur le jeu de basse. Le grave du fichier arrive juste sur la note la plus basse de l’orgue (MIDI 48), l’aigu reste dans le chant (88, le chant va jusqu’à 89).

À savoir : seulement 18 des 138 notes de basse tombent sur le jeu de basse. +3 ou +4 en mettent 30, mais laissent 2 notes hors gamme. La page *Gammes livrées avec APrint Studio* indique que le 42 type Odin est chromatique et que sa basse a tonique, sous-dominante et dominante dans toutes les tonalités. Cette page n’est pas relue : à vérifier à l’oreille ou avec un arrangeur.

Si vous acceptez **+5**, j’importe le carton. Vous pouvez aussi choisir un autre décalage du tableau.

_Carton après ce tour : 0 trous._

## Tour 2 (10 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

Le carton **bach-minuet-g-major** est importé sur le **42 Type Odin**, à **+5** demi-tons.

- **204** trous écrits, **0** note hors gamme
- pas de repli d’octaves
- le carton est ouvert, pas encore enregistré

_Carton après ce tour : 204 trous._

## Tour 3 (17 s)

**Demande** : Dans l'éditeur de modèle, construis une transformation qui raccourcit de 20 % les notes de la mélodie et ouvre le résultat dans un nouveau carton. La basse ne doit pas changer.

**Outils** : `command model.build`, `command model.run`

**Écriture** : `model.run`, appliquée

**Réponse** :

La transformation est construite et exécutée dans l’éditeur de modèle. Le carton d’origine n’a pas changé.

Un nouveau carton s’ouvre sur le **42 Type Odin** :

- **204** trous, comme l’original
- les notes du groupe **CHANT** sont à **80 %** de leur longueur (raccourcies de 20 %)
- les notes du groupe **BASSE** gardent leur longueur
- durée inchangée : environ 41,1 s
- trou le plus court : **2,3 mm**
- aucun problème signalé

La boîte s’appelle « Raccourcir le chant », reliée à l’ouverture d’un carton. Vous pouvez enregistrer le modèle depuis la fenêtre de l’éditeur. Annuler restaure le carton.

_Carton après ce tour : 204 trous._

## Tour 4 (30 s)

**Demande** : Finalement 20 % c'est trop. Corrige la boîte pour raccourcir de 10 % et relance.

**Outils** : `command model.script`, `query model`, `command model.script`, `command model.run`

**Écriture** : `model.run`, appliquée

**Réponse** :

La boîte **Raccourcir le chant** est corrigée et le modèle a été relancé. Le carton d’origine n’a pas changé.

Un nouveau carton s’ouvre sur le **42 Type Odin** :

- **204** trous
- les notes du groupe **CHANT** sont à **90 %** de leur longueur (raccourcies de 10 %)
- les notes du groupe **BASSE** restent inchangées
- durée : environ 41,1 s
- trou le plus court : **2,1 mm**
- aucun problème signalé

Annuler restaure le carton.

_Carton après ce tour : 204 trous._
