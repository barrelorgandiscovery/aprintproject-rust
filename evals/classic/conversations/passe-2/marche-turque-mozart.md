# Mozart, Rondo Alla Turca KV 331

Tâche : alléger. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/MozartWA/KV331/KV331_3_RondoAllaTurca/KV331_3_RondoAllaTurca.mid (Public Domain).

## Tour 1 (25 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/mozart-alla-turca.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

Le fichier `mozart-alla-turca.mid` tient sur le **42 Type Odin** avec un décalage de **+3 demi-tons** et le repli d’octave. Je n’importe rien tant que vous n’avez pas accepté.

**Fichier**
- 1614 notes, canaux 0 et 1, pas de percussion
- Étendue MIDI 38–88 (ré2–mi6)
- Armure : 0 altération, mineur → **la mineur**
- Durée : 4 min 15 s

**Gamme 42 Odin** (pages *Gammes courantes* et *Gammes livrées*) : chromatique, basse 48–59 et chant 60–89, aucune classe absente. Toutes les tonalités sont jouables ; il n’y a pas de groupe d’accompagnement. Ces pages ne sont pas relues : à vérifier à l’oreille ou avec un arrangeur.

**Classement** (notes posées, puis plus petit décalage)

| Décalage | Posées | Hors gamme | Avec repli | Basse sur la basse |
|---|---|---|---|---|
| **+3** | **1568** | **46** | **1614** | 281 |
| +4 | 1547 | 67 | 1614 | 271 |
| +1 | 1517 | 97 | 1614 | 404 |
| +2 | 1513 | 101 | 1614 | 404 |
| 0 | 1504 | 110 | 1614 | 415 |
| −1 | 1494 | 120 | 1614 | 451 |
| +5 | 1468 | 146 | 1614 | 266 |
| +6 | 1467 | 147 | 1614 | 266 |

Les hauteurs hors gamme ne sont pas des classes manquantes : la gamme est chromatique. Ce sont des notes trop graves ou trop aiguës (après +3, l’étendue devient 41–91, hors 48–89). Le repli d’octave les ramène toutes.

**Proposition :** +3 demi-tons, de la mineur vers **do mineur**, avec repli d’octave. Les 1614 notes se posent, 0 reste dehors, et 323 notes de basse tombent sur la basse (un peu plus qu’en +3 sans repli). +1 ou 0 mettent plus de basses sur la basse, mais laissent 97 à 110 notes hors gamme sans repli.

Dites-moi si j’importe avec **+3** et le repli d’octave.

_Carton après ce tour : 0 trous._

## Tour 2 (6 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

L’import est fait. Le carton **mozart-alla-turca** est ouvert sur le **42 Type Odin**, avec **+3 demi-tons** et le repli d’octave.

- 1614 trous, 0 note hors gamme
- Tonalité d’arrivée : do mineur
- Le carton n’est pas encore enregistré (pas de chemin)

Annuler restaure le carton si vous voulez revenir en arrière. Je peux l’enregistrer, l’écouter, ou l’exporter.

_Carton après ce tour : 1614 trous._

## Tour 3 (91 s)

**Demande** : C'est trop chargé pour un petit orgue de rue. Propose-moi comment alléger le carton.

**Outils** : `query holes`, `query scale`, `query holes`, `query holes`, `query checks`

**Réponse** :

Le carton est une partition de piano posée sur deux rangs du même timbre. Rien n’est écrit : voici ce que montrent les trous, et trois façons de l’alléger.

**Ce qui charge.** 1614 trous, et 500 chevauchements. Dans les 8 premières secondes, 46 trous, tous au chant : la mélodie en haut, un do4 sur les temps, et une tierce mi♭4–sol4 (pistes 13 et 17) répétée en croches. Autour de 47–53 s, la basse entre, mais en accords plaqués à l’octave (do2 + do3 + do4 ensemble) et en picotage d’environ 26 ms, trop court pour parler, et c’est lui qui chevauche les tenues. La mélodie y est aussi doublée à l’octave (do4/do5, ré4/ré5, mi4/mi5).

**Pourquoi c’est trop pour cet orgue.** Le 42 Odin n’a que basse et chant, pas de groupe d’accompagnement (pages *Gammes courantes* et *Gammes livrées*). Sur un petit orgue de rue, un seul timbre : le relief vient des notes, pas d’une masse, et un grand accord tenu vide la réserve d’air (*Petits orgues de rue*). Au-delà de trois voix de même timbre, on ne les suit plus ; des attaques alignées fusionnent en un seul coup (*Psychoacoustique*). Ces pages ne sont pas relues : à vérifier à l’oreille ou avec un arrangeur.

**Trois options, toutes sur les pistes déjà là.**

1. **Chant seul.** On ne garde que la note la plus aiguë à chaque instant. La marche reste lisible, la basse disparaît. Le plus léger, un peu nu pour un Odin qui a pourtant une basse.

2. **Mélodie et basse, sans remplissage.** On garde la ligne du haut au chant, et à la basse seulement la note la plus grave sur les temps. On retire la tierce répétée, les doublures d’octave et le picotage de 26 ms. C’est l’écriture de cet orgue : la basse porte le rythme, le chant varie, deux voix au plus.

3. **Nettoyage mécanique seulement.** On ne retire que les 500 chevauchements et les trous d’environ 26 ms. Le piano reste en place : toujours trop de voix pour l’air et pour un seul timbre.

Je recommande la **2**. Dites-moi laquelle garder. Je ne touche pas au carton avant votre choix.

_Carton après ce tour : 1614 trous._

## Tour 4 (106 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `command edit.delete`, `query help`, `query help`, `query catalog`, `query catalog`, `query catalog`, `query help`, `query holes`, `query holes`, `query holes`, `query holes`, `query holes`, `query holes`, `query holes`, `query holes`, `command edit.delete`, `query help`, `query catalog`

**Écriture** : `edit.delete`, appliquée

**Réponse** :

Le carton n’a pas changé. La suppression a été refusée : une seule modification du carton est permise par tour, et je n’avais encore rien de sélectionné.

L’option 1 reste à écrire : ne garder, à chaque instant, que la note la plus aiguë, et retirer basse, tierces et doublures. Dites **continue** et je le fais en une seule étape. Annuler n’a rien à restaurer pour l’instant.

_Carton après ce tour : 1614 trous._

## Tour 5 (18 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query checks`, `query book`, `query session`, `view studio`

**Réponse** :

Rien n'a changé dans le carton depuis l'import. Le contrôle le confirme.

- **Titre :** mozart-alla-turca, instrument 42 Type Odin, gamme 42 Odin
- **Trous :** 1614, comme à l'import (+3 demi-tons, repli d'octave)
- **Durée :** 255 s, vitesse 60 mm/s, groupes BASSE et CHANT
- **Contrôle :** 500 chevauchements, rien d'autre. Les premiers sont les trous 1200 et 1201 (piste basse, vers 191 s), puis 1598, 1603, 1611, 1604, 1612 et 303
- **État :** pas sale, pas enregistré (aucun chemin)

L'option 1 n'a pas été écrite. La suppression a été refusée avant toute modification. La tête de lecture est seulement allée au trou 1200 : ce n'est pas une modification du carton.

_Carton après ce tour : 1614 trous._
