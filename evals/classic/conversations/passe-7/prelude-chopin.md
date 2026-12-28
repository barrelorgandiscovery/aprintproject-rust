# Chopin, Prelude Op. 28 No. 7

Tâche : garder la résonance de la pédale. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/ChopinFF/O28/Chop-28-7/Chop-28-7.mid (Public Domain).

## Tour 1 (7 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/chopin-prelude-op28-7.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

Le fichier `chopin-prelude-op28-7.mid` est analysé, rien n’est importé.

- **168 notes**, canaux 0 et 1, durée 24 s, aucune percussion.
- **Étendue :** 33–85 (La2–Do♯7).
- **Armure :** 3 dièses, majeur — lecture **La majeur**.
- **Gamme 42 Type Odin :** basse 12 notes (48–59), chant 30 notes (60–89), chromatique.

**Proposition : +3 demi-tons** (La majeur → Do majeur).

- Sans repli d’octave : **162** notes couvertes, **6** hors gamme.
- Avec repli d’octave : **168/168**, **0** note manquante, **168** trous.
- Basse : 49 notes de basse, dont 19 tombent sur la piste basse (25 avec le repli proposé).

Les décalages voisins (+4, +8, 0) couvrent moins bien, ou placent moins bien la basse. +3 est le meilleur choix : plus de notes couvertes, puis le plus petit décalage.

Si vous acceptez **+3** avec repli d’octave, je l’importe sur le 42 Type Odin.

_Carton après ce tour : 0 trous._

## Tour 2 (6 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

L’import est fait. Le carton **chopin-prelude-op28-7** est ouvert sur le **42 Type Odin**, avec **+3** demi-tons et le repli d’octave.

- **168** trous, **0** note hors gamme.
- Titre : chopin-prelude-op28-7. Le carton n’est pas encore enregistré sous un chemin.

_Carton après ce tour : 168 trous._

## Tour 3 (19 s)

**Demande** : Au piano, la pédale fait durer les accords. Sur l'orgue ça sonne sec. Que proposes-tu pour garder cette résonance ?

**Outils** : `query music`, `query checks`

**Réponse** :

Le 42 Type Odin n’a que la basse et le chant, sans registre ni percussion. Une pédale de piano n’existe pas : une note sonne tant que le trou est ouvert, puis elle s’arrête. La gamme est chromatique, donc les notes des accords sont jouables. L’air, lui, est limité. Un grand accord tenu le vide. Les pages *Petits orgues de rue* et *Psychoacoustique* ne sont pas relues : à vérifier à l’oreille ou avec un arrangeur.

Le carton est en 3/4, à 120 à la noire. La tonalité estimée est **Do majeur** (seconde lecture : Sol majeur). Les accords estimés sont surtout G7, C, F7, Dm, avec des passages diminués. La basse est déjà souvent bout à bout sur le sol4 (55, G4) : 135 jonctions, pas des recouvrements.

Trois façons de tenir l’harmonie, sans tout lier :

1. **Tenir seulement la basse** jusqu’à la fin de la mesure, et laisser le chant tel quel. C’est le plus proche d’une pédale, et le moins gourmand en air. Groupe BASSE. Le chant reste détaché, donc il ressort.

2. **Étaler l’accord** : garder les notes, mais décaler leurs attaques de quelques dizaines de millisecondes, de la basse vers le chant. L’oreille réunit l’harmonie sans un bloc de tuyaux au même instant (*Psychoacoustique*). On garde les attaques franches aux reprises et aux accents.

3. **Tenir basse et notes intérieures du chant** sur la mesure, et ne laisser piqué que le haut du chant. Plus de résonance, plus d’air, et les voix du milieu se confondent avec la mélodie. Sur ce type d’orgue, c’est le risque principal.

Je ne peux pas juger à l’oreille. Un aperçu est possible pour l’option que vous choisissez, sans écrire le carton.

Laquelle préférez-vous, et sur tout le morceau ou seulement les mesures d’ouverture ?

_Carton après ce tour : 168 trous._

## Tour 4 (79 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `query holes`, `command script.run`, `command script.run`

**Écriture** : `script.run`, appliquée

**Réponse** :

La première option est écrite. Annuler restaure le carton.

Sur les 25 notes de basse, **2** seulement ont été allongées. Les autres arrivaient déjà jusqu’à la note de basse suivante, donc jusqu’à la fin de mesure ou au-delà. Les allonger davantage les aurait fait se recouvrir.

- **do4** (48, C4), à 3,5 s : 500 ms → 1 000 ms, jusqu’à la barre de mesure à 4,5 s. La basse suivante est à 6,5 s.
- **do4** (48, C4), à 15,5 s : 500 ms → 1 000 ms, jusqu’à la barre à 16,5 s. La basse suivante est à 17 s.

Avant et après : **168** trous, **135** notes qui se touchent bout à bout, aucun recouvrement. Le chant n’a pas changé.

Le silence de basse qui reste, entre 4,5 s et 6,5 s, est une mesure sans basse. Le tenir aurait dépassé la mesure. Je peux faire écouter le carton si vous voulez.

_Carton après ce tour : 168 trous._

## Tour 5 (16 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query checks`, `query holes`

**Réponse** :

Le contrôle porte sur tout le carton : 168 trous, et la basse est lue en entier (25 trous). Le chant n’a pas été relu note par note. L’allongement n’y a rien écrit.

Depuis l’import, deux trous seulement ont changé, tous deux en basse, piste do4 (48, C4). Leur début est le même. Seule la durée passe de 500 ms à 1 000 ms.

- Trou 169, à 3,5 s : il finit maintenant à 4,5 s, sur la barre de mesure.
- Trou 171, à 15,5 s : il finit maintenant à 16,5 s, sur la barre de mesure.

Le reste est identique à l’import : 168 trous, même longueur de carton (24 s), mêmes attaques. Les 23 autres basses ont encore la durée d’origine (500 ms ou 1 000 ms).

Le contrôle trouve 135 endroits où deux notes se touchent bout à bout, surtout le sol4 (55, G4) de la basse. Ce n’est pas un recouvrement : une note finit où la suivante commence. Répartition : 50 dans les 10 premières secondes, 63 entre 10 et 20 s, 22 après 20 s. Ces 135 jonctions étaient déjà là à l’import. L’allongement n’en a ajouté aucune, et aucun trou ne recouvre un autre.

_Carton après ce tour : 168 trous._
