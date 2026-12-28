# Traditional, Greensleeves

Tâche : ajouter un contrechant. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/Traditional/greensleeves/greensleeves.mid (Public Domain).

## Tour 1 (36 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/traditional-greensleeves.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

Le fichier `traditional-greensleeves.mid` tient entièrement sur le **42 Type Odin**. Je ne l’importe pas tant que vous n’avez pas choisi la transposition.

**Fichier**
- 235 notes, canaux 0 et 1, aucune percussion
- Durée 48 s
- Étendue MIDI 45 (la3) à 74 (ré6)
- Armure : 1 dièse, lecture majeure (sol majeur)

**Gamme**
- 42 Type Odin, chromatique : basse 12 notes (MIDI 48–59), chant 30 notes (60–89)
- Page utilisée : *Gammes livrées avec APrint Studio* (à vérifier à l’oreille ou avec un arrangeur)

**Transpositions classées** (notes placées, puis plus petit décalage ; le pliage d’octave n’ajoute rien : 235 partout)

| Décalage | Notes placées | Manquantes | Basse sur la piste basse |
|---|---|---|---|
| **+3** | 235 | 0 | 57 / 74 |
| +4 | 235 | 0 | 57 / 74 |
| +5 | 235 | 0 | 49 / 74 |
| +6 | 235 | 0 | 46 / 74 |
| +7 à +10 | 235 | 0 | de 46 à 15 / 74 |

Aucun pitch hors gamme après +3. Les 17 notes de basse qui ne tombent pas sur la piste basse sont au-dessus de la basse (elles iront au chant).

**Proposition** : **+3 demi-tons**. Sol majeur devient si♭ majeur, tonalité confortable, et c’est le plus petit décalage qui place toutes les notes tout en gardant le plus de fondamentales sur la basse (57 sur 74).

Dites oui pour importer à +3, ou indiquez un autre décalage.

_Carton après ce tour : 0 trous._

## Tour 2 (5 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

Import terminé : **traditional-greensleeves** sur le **42 Type Odin**, à **+3 demi-tons**.

- 235 trous, aucune note hors gamme, aucun groupe en doublon
- Carton nouveau, pas encore enregistré

Vous pouvez le travailler ou l’enregistrer.

_Carton après ce tour : 235 trous._

## Tour 3 (36 s)

**Demande** : Propose-moi un contrechant sous la première phrase de la mélodie.

**Outils** : `query music`, `query holes`

**Réponse** :

La première phrase couvre les mesures 1 à 4, de 0 à 12 s, en 6/8. Le tempo est celui du carton : 60 à la noire. La tonalité estimée est ré mineur, avec sol mineur comme seconde lecture, très proche. Les accords estimés sont Gm7, Dm7, Cm7, puis D.

Le chant reste en haut du groupe CHANT (sol5 à ré6). La basse, déjà écrite, porte le rythme. Un contre-chant doit donc rester dans le bas du CHANT, tenir ou bouger lentement, et entrer pendant les tenues, à au moins 6 mm des attaques du chant (Müller, page *Petits orgues de rue › Méthode › 7. Contre-chant et ornements*). Cette page n’est pas relue : à vérifier à l’oreille ou avec un arrangeur. Le si♭4 n’existe que dans BASSE, pas dans CHANT : je ne l’utilise pas pour le contre-chant.

**Option 1 — notes tenues, une par accord** (groupe CHANT)  
- 0,2–2,8 s : ré5 (62), quinte de Gm7  
- 3,2–5,8 s : fa5 (65), tierce de Dm7  
- 6,2–8,8 s : mi♭5 (63), tierce de Cm7  
- mesure 4 : silence, la phrase répond dans la tenue du chant  

**Option 2 — ligne lente par degrés conjoints** (CHANT)  
do5 (60), ré5 (62), do5, fa5 (65), mi♭5 (63), ré5, puis silence sur la cadence D. Même principe d’entrées décalées.

**Option 3 — ne rien ajouter** sous cette phrase, et garder le contre-chant pour les silences du refrain (plus conforme à un petit orgue de rue, un seul timbre).

Je ne peux pas juger le rendu : un aperçu est possible sans écrire le carton. Dites quelle option garder, et si le groupe CHANT vous convient. Rien n’est écrit tant que vous n’avez pas choisi.

_Carton après ce tour : 235 trous._

## Tour 4 (13 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `command hole.add_many`, `query checks`

**Écriture** : `hole.add_many`, appliquée

**Réponse** :

Les trois notes tenues de l’option 1 sont écrites dans le groupe CHANT.

- 0,2–2,8 s : ré5 (62)
- 3,2–5,8 s : fa5 (65)
- 6,2–8,8 s : mi♭5 (63)

La mesure 4 reste sans contre-chant, comme convenu. Avant, le carton comptait 235 trous, dont 8 recouvrements et 125 notes qui se touchent. Après, il en compte 238, dont 18 recouvrements et 119 notes qui se touchent. Les dix recouvrements en plus sont dans les dix premières secondes : ces tenues croisent des notes déjà présentes sur les mêmes pistes. Annuler restaure le carton.

_Carton après ce tour : 238 trous._

## Tour 5 (16 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query checks`, `query holes`

**Réponse** :

J’ai relu les contrôles sur tout le carton, et les trous de 0 à 12 s (63 lignes, liste complète). Le reste du carton n’a pas été relu trou par trou.

**Depuis l’import** (235 trous, rien d’autre n’a été ouvert ni enregistré), une seule écriture : les trois tenues du contre-chant, groupe CHANT.

| Id | Note | Début | Durée |
|---|---|---|---|
| 236 | ré5 (62) | 0,2 s | 2,6 s |
| 237 | fa5 (65) | 3,2 s | 2,6 s |
| 238 | mi♭5 (63) | 6,2 s | 2,6 s |

Le carton passe de 235 à 238 trous. Titre, instrument, longueur (48 s) et gamme n’ont pas changé.

**Contrôles, avant cette écriture puis maintenant**

- Avant : 8 recouvrements, 125 notes qui se touchent bout à bout.
- Maintenant : 18 recouvrements, 119 notes qui se touchent bout à bout (137 signalements au total).

Les dix recouvrements en plus sont dans les dix premières secondes : les trois tenues recouvrent des notes déjà là sur la même piste (ré5 dès 0 s et à 0,5 s ; plusieurs fa5 entre 3,5 s et 5 s ; mi♭5 à 6 s). Ce ne sont pas de simples contacts bout à bout.

Les premiers signalements listés par le studio (ré4, piste basse, à 9,5 s, 11 s, puis 20 s, 21 s, 33,5 s, 34,5 s, 35 s et 44 s) sont des notes qui se touchent seulement, pas des recouvrements. Ils étaient déjà là avant le contre-chant. Annuler restaure le carton d’avant ces trois trous.

_Carton après ce tour : 238 trous._
