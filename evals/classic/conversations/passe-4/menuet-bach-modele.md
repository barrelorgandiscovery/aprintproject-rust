# Bach, Menuet en sol BWV Anh. 114

Tâche : transformer dans l'éditeur de modèle. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/BachJS/BWVAnh114/anna-magdalena-04/anna-magdalena-04.mid (Public Domain).

## Tour 1 (22 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/bach-minuet-g-major.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

Le fichier `bach-minuet-g-major.mid` contient **204 notes**, sur les canaux 0 et 1, sans percussion. L’étendue va du **MIDI 43 au 83**, et la tonalité d’origine est **sol majeur** (une altération à la clé). La durée est d’environ 41 secondes.

Sur le **42 Type Odin** (gamme 42 Odin, chromatique, basse et chant seulement), la meilleure transposition est **+5 demi-tons** : les **204 notes** tombent sur la gamme, **aucune hauteur ne manque**. Le menuet passe alors en **do majeur**. Replier les octaves n’ajoute rien : tout est déjà couvert.

| Demi-tons | Notes couvertes | Manquantes | Basse sur piste de basse |
|---|---|---|---|
| **+5** | **204** | **0** | 18 / 138 |
| +6 | 204 | 0 | 13 / 138 |
| +3 | 202 | 2 | 30 / 138 |
| +4 | 202 | 2 | 30 / 138 |
| +7 | 202 | 2 | 13 / 138 |
| +8 | 202 | 2 | 10 / 138 |
| +1 | 201 | 3 | 39 / 138 |
| +2 | 201 | 3 | 39 / 138 |

Je retiens **+5** : couverture complète, plus petit décalage que +6, et un peu plus de basses sur les pistes de basse. +3 ou +1 placent davantage de basses au bon endroit, mais laissent 2 ou 3 notes hors gamme.

D’après la page *Petits orgues de rue › Gammes courantes*, le 42 type Odin joue toutes les tonalités (basse et chant seulement). Cette page n’est pas relue : à vérifier à l’oreille ou avec un arrangeur.

Si vous acceptez **+5**, j’importe le carton.

_Carton après ce tour : 0 trous._

## Tour 2 (12 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

Le carton **bach-minuet-g-major** est importé sur le **42 Type Odin**, transposé de **+5 demi-tons** (sol majeur vers do majeur).

- **204** trous écrits
- **0** note hors gamme
- pas de repli d’octave

Le carton est ouvert : on peut l’écouter ou le retravailler.

_Carton après ce tour : 204 trous._

## Tour 3 (23 s)

**Demande** : Dans l'éditeur de modèle, construis une transformation qui raccourcit de 20 % les notes de la mélodie et ouvre le résultat dans un nouveau carton. La basse ne doit pas changer.

**Outils** : `command model.build`, `command model.run`

**Écriture** : `model.run`, appliquée

**Réponse** :

La transformation est en place dans l’éditeur de modèle et elle a tourné.

La boîte **Raccourcir le chant** lit le carton ouvert, ramène les notes du groupe **CHANT** à **80 %** de leur longueur, et recopie la **BASSE** telle quelle. Elle est reliée à une boîte qui ouvre le résultat sur le **42 Type Odin**.

Un nouveau carton s’est ouvert : **204** trous, instrument **42 Type Odin**, aucun contrôle en erreur. Le carton **bach-minuet-g-major** n’a pas changé. Le modèle se relance depuis la fenêtre de l’éditeur ; vous pouvez l’y enregistrer.

_Carton après ce tour : 204 trous._

## Tour 4 (27 s)

**Demande** : Finalement 20 % c'est trop. Corrige la boîte pour raccourcir de 10 % et relance.

**Outils** : `command model.script`, `query model`, `command model.script`, `command model.run`

**Écriture** : `model.run`, appliquée

**Réponse** :

La boîte **Raccourcir le chant** ne coupe plus que **10 %** : les notes du **CHANT** passent à **90 %** de leur longueur, la **BASSE** reste inchangée.

Le modèle a été relancé sur **bach-minuet-g-major**. Un nouveau carton s’est ouvert : **204** trous, instrument **42 Type Odin**, aucun contrôle en erreur. Le carton d’origine n’a pas changé.

_Carton après ce tour : 204 trous._
