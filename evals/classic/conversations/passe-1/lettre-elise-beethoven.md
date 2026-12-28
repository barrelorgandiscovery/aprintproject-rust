# Beethoven, Fur Elise WoO 59

Tâche : notes répétées. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/BeethovenLv/WoO59/fur_Elise_WoO59/fur_Elise_WoO59.mid (Public Domain).

## Tour 1 (30 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/beethoven-fur-elise.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

**La Lettre à Élise** tient sur le 42 Type Odin, surtout si l’on replie les octaves. Je n’ai pas encore importé le fichier.

Le fichier `beethoven-fur-elise.mid` compte **905 notes**, sur les canaux 0 et 1, sans percussion. Il dure environ **2 min 10 s**. L’armure est **la mineur**. L’ambitus va du **MIDI 33 au MIDI 100** (la1–mi7). Le 42 Type Odin, gamme **42 Odin**, est chromatique : **basse** 48–59 (12 notes) et **chant** 60–89 (30 notes). Aucune classe de hauteur ne manque. La page **gammes-livrées** le décrit comme basse et chant seulement, sans groupe d’accompagnement. Cette fiche n’est pas relue : à vérifier à l’oreille ou avec un arrangeur.

**Meilleure transposition : +10 demi-tons** (la mineur vers sol mineur).

| Décalage | Notes posées | Notes hors gamme | Avec repli d’octave | Basse sur la basse |
|---|---|---|---|---|
| **+10** | **860 / 905** | **45** | **905 / 905** | 144 / 663 |
| +8 | 856 | 49 | 905 | 133 |
| +9 | 855 | 50 | 905 | 139 |
| +5 | 847 | 58 | 905 | 166 |

Sans repli, **45 notes** restent hors de 48–89. Avec le repli d’octave, **les 905 notes** tombent sur la gamme : le 42 est chromatique, donc chaque classe a une piste. Le repli ne met pas pour autant la main gauche sur la basse : sur 663 notes graves, seulement **144** (147 avec repli) tombent dans la basse 48–59. Le reste ira au chant, une octave au-dessus ou au-dessous.

Je propose d’importer à **+10 demi-tons, avec repli d’octave**. Dites-moi si vous acceptez, ou si vous préférez un autre décalage (par exemple +5, un peu plus de notes sur la basse, mais 58 notes hors gamme sans repli).

_Carton après ce tour : 0 trous._

## Tour 2 (11 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

C'est importé. Le carton **beethoven-fur-elise** est sur le **42 Type Odin**, transposé de **+10 demi-tons**, avec repli d'octave.

- **905** trous
- **0** note hors gamme
- aucun doublon de groupe

Le carton n'est pas encore enregistré (pas de chemin). Undo annule l'import.

_Carton après ce tour : 905 trous._

## Tour 3 (307 s)

**Demande** : Est-ce que les notes répétées seront bien détachées sur le papier ? Trouve les endroits à problème et propose-moi des corrections.

**Outils** : `query checks`, `query help`, `query help`, `query holes`, `query help`, `query help`, `query holes`, `query book`, `query help`, `query holes`, `query holes`, `query holes`, `query holes`, `query holes`, `query holes`, `query holes`, `query holes`, `query holes`, `query catalog`, `query help`, `query holes`, `view studio`

**Réponse** :

Non. Les notes répétées du thème sont déjà détachées, mais le trémolo central ne l’est pas : sur le papier, les trous d’une même piste se touchent, donc la note ne se tait pas entre deux coups.

Le contrôle signale **208 chevauchements** (OverlappingHole), et rien d’autre. La vitesse est de 60 mm/s. Dans le thème, un trou dure environ 12,5 mm et le suivant sur la même piste arrive bien plus tard : l’écart est d’environ 60 mm. Ces répétitions parleront.

Tout le problème est entre **1:15 et 1:35**.

| Moment | Piste | Note | Trous | Ce qui se passe |
|---|---|---|---|---|
| 1:15 → 1:30 | 5, BASSE | sol3 (55) | 500, puis la chaîne jusqu’à 645 | notes de 12,5 mm bout à bout, écart 0 |
| 1:30 → 1:34 | 6, BASSE | sol♯3 (56) | 646 à 677 | même chaîne |
| 1:34 → 1:35 | 7, BASSE | la3 (57) | 678, 679, 680, 684, 685, 689 | même chaîne, plus courte |
| 1:21 → 1:22,5 | 0, BASSE | do3 (48) | 552, 553, 555, 559, 563, 567 | 6 notes collées |
| 1:22,5 → 1:23,7 | 41, BASSE | do♯3 (49) | 570, 571, 573, 578, 580, 584 | 6 notes collées |
| 1:23,7 → 1:25 | 1, BASSE | ré3 (50) | 587, 590, 592, 596, 598, 602 | 6 notes collées |
| 1:24,6 → 1:25 | 40, BASSE | fa♯3 (54) | 599, 603 | 2 notes collées |

Deux vrais doublons, même départ, même piste : **604 et 605** (sol3, 1:25) et **904 et 905** (sol3, 2:10). Le bureau est placé sur le trou 552, début du do3 collé.

La page **écriture-et-cartons** demande un écart de papier entre deux trous de la même piste. La page **familles-et-tailles** dit qu’un petit orgue de rue varie ses notes ; la page **petits-orgues** décrit le 42 Odin comme basse et chant seulement. **Synthèse** : il vaut mieux détacher ce trémolo que le fondre en une tenue. Ces fiches ne sont pas relues : à vérifier à l’oreille ou avec un arrangeur. La gamme n’impose ni trou minimum ni écart minimum.

Trois corrections possibles :

1. **Détacher** — raccourcir chaque trou collé pour laisser un pont d’environ 2 à 3 mm (trou restant d’environ 10 mm). Le trémolo reste. C’est le choix que je recommande.
2. **Lier** — `edit.merge` fond chaque chaîne en un seul trou long. Le papier est propre, mais la répétition disparaît.
3. **Doublons seuls** — supprimer 605 et 905, et laisser le trémolo pour plus tard.

Je n’ai rien modifié. Laquelle de ces trois corrections voulez-vous ?

_Carton après ce tour : 905 trous._

## Tour 4 (94 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `query help`, `query help`, `query catalog`, `query help`, `query help`, `query help`, `query help`, `query help`, `view scripts`, `query session`, `query help`, `query help`

**Réponse** :

Je n’ai pas modifié le carton. Le studio ne sait pas raccourcir un trou déjà écrit, et je ne veux pas remplacer votre choix par une liaison.

La seule commande qui touche aux chevauchements est `edit.merge` : elle fond la chaîne en un seul trou long. C’est l’option 2, celle que vous n’avez pas prise. `hole.add_many` ajouterait des trous par-dessus, donc encore plus de chevauchements. Il n’y a pas de commande pour ouvrir un pont de 2 à 3 mm.

Les 208 notes collées sont toujours là, entre 1:15 et 1:35, ainsi que les doublons 604/605 et 904/905. Undo n’a rien à annuler.

Si une commande de raccourcissement existe sous un autre nom, dites-le-moi et je l’applique. Sinon, je ne peux pas écrire cette correction sans abîmer le trémolo.

_Carton après ce tour : 905 trous._

## Tour 5 (19 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query book`, `query checks`, `query desk`

**Réponse** :

Rien n’a changé dans le carton depuis l’import. Aucune commande d’édition n’a été exécutée.

| | À l’import | Maintenant |
|---|---|---|
| Titre | beethoven-fur-elise | beethoven-fur-elise |
| Instrument | 42 Type Odin | 42 Type Odin |
| Gamme | 42 Odin | 42 Odin |
| Trous | 905 | 905 |
| Pistes | 42 (BASSE, CHANT) | 42 (BASSE, CHANT) |
| Durée | 130 416 614 µs | 130 416 614 µs |
| Vitesse | 60 mm/s | 60 mm/s |
| Sale | non | non |
| Chevauchements | 208 | 208 |

Les 208 problèmes sont toujours des OverlappingHole. Les premiers restent les trous 552, 553, 555, 559, 563, 567, 587 et 590. Le raccourcissement n’a pas été écrit. Undo n’a rien à annuler.

Seul le bureau a bougé. La tête de lecture est sur le trou 552 (81 249 967 µs), ce trou est sélectionné, l’outil Créer est actif, et la fenêtre Scripts est ouverte. Ce n’est pas une modification du carton.

_Carton après ce tour : 905 trous._
