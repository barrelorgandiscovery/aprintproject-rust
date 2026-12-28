# Beethoven, Fur Elise WoO 59

Tâche : notes répétées. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/BeethovenLv/WoO59/fur_Elise_WoO59/fur_Elise_WoO59.mid (Public Domain).

## Tour 1 (39 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/beethoven-fur-elise.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

**Pour la gamme 42 Type Odin, le décalage le plus favorable est de +10 demi-tons, avec repli d’octaves.**

Le fichier `beethoven-fur-elise.mid` contient 905 notes sur les canaux 0 et 1, dure environ 2 min 10 s, et ne comporte aucune percussion. L’armure est en la mineur (0 altération). L’ambitus va du MIDI 33 au MIDI 100. La gamme du 42 Type Odin est chromatique : basse MIDI 48–59, chant 60–89, sans accompagnement (pages *Petits orgues de rue › Gammes courantes* et *Gammes livrées › Gammes utilisables comme repère*, non relues : à vérifier à l’oreille ou avec un arrangeur).

| Décalage | Notes placées | Hors gamme | Avec repli | Basse sur la basse | Tonalité |
|---|---|---|---|---|---|
| **+10** | **860** | **45** | **905** | 144 / 663 | sol mineur |
| +8 | 856 | 49 | 905 | 133 | fa mineur |
| +9 | 855 | 50 | 905 | 139 | fa♯ mineur |
| +5 | 847 | 58 | 905 | 166 | ré mineur |
| +3 | 845 | 60 | 905 | 188 | do mineur |
| +4 | 845 | 60 | 905 | 175 | do♯ mineur |
| +6 | 841 | 64 | 905 | 166 | ré♯ mineur |
| +11 | 840 | 65 | 905 | 144 | sol♯ mineur |

Le +10 place le plus de notes (860), puis le repli d’octaves fait entrer les 45 restantes : 905 trous, 0 note hors gamme, 147 notes de basse sur le jeu de basse. Sans repli, l’ambitus 43–110 dépasse le 48–89 de l’orgue.

Le +3 met plus de basse sur la basse (188), mais laisse 60 notes dehors. Je ne recommande pas ce choix si l’on veut d’abord tout faire tenir.

Je n’ai pas importé. Si ce décalage vous convient, je crée le carton en **+10 demi-tons, repli d’octaves activé**.

_Carton après ce tour : 0 trous._

## Tour 2 (12 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

Le carton **beethoven-fur-elise** est ouvert sur le **42 Type Odin**, transposé de **+10 demi-tons** (sol mineur), avec repli d’octaves.

- **905** trous
- **0** note hors gamme
- pas encore enregistré (aucun chemin)

Dites-moi si vous voulez l’enregistrer, l’écouter, ou retravailler les parties.

_Carton après ce tour : 905 trous._

## Tour 3 (111 s)

**Demande** : Est-ce que les notes répétées seront bien détachées sur le papier ? Trouve les endroits à problème et propose-moi des corrections.

**Outils** : `query checks`, `query holes`, `command script.run`

**Réponse** :

Non. Sur le papier, ces répétitions ne seront pas détachées : le carton n’a pas été modifié.

Le contrôle trouve **208 chevauchements** (`OverlappingHole`). Sur **905** trous, le plus court fait **1,3 mm**. Entre deux trous de la même piste, j’ai mesuré :

- **2** paires qui se recouvrent vraiment (jusqu’à **12,5 mm**)
- **162** paires qui se touchent (**0 mm** de papier)
- **1** paire avec moins de **3 mm**
- **704** paires déjà séparées d’au moins **3 mm**

Cela fait **45** paquets de notes répétées collées. Les plus longs sont dans la basse, vers 1:15–1:35 :

| Endroit | Jeu | Note | Piste | Notes collées | Écart mini |
|---|---|---|---|---|---|
| 1:15–1:25 | BASSE | sol (55) | 5 | 46 | 0 mm |
| 1:25–1:30 | BASSE | sol (55) | 5 | 25 | −12,5 mm |
| 1:30–1:34 | BASSE | sol♯ (56) | 6 | 18 | 0 mm |
| 1:21–1:23 | BASSE | do (48) | 0 | 6 | 0 mm |
| 1:22–1:24 | BASSE | do♯ (49) | 41 | 6 | 0 mm |
| 1:24–1:25 | BASSE | ré (50) | 1 | 6 | 0 mm |
| 1:34–1:35 | BASSE | la (57) | 7 | 6 | 0 mm |
| 0:39 et 0:42 | CHANT | fa (77) | 27 | 4 + 4 | 0 mm |
| 1:28–1:31 | CHANT | do (84) et ré♯ (87) | 34 et 37 | 4 + 4 | 0 mm |
| 1:32–1:35 | CHANT | ré (75) | 25 | 4 | 0 mm |

Chaque trou fait environ **12,5 mm**, soit juste l’écart entre deux attaques : le pont disparaît, et la flute reste ouverte.

**Correction proposée** (écart **3 mm**, trou d’au moins **3 mm**) : **163** trous raccourcis pour laisser le papier, **2** joints parce qu’il n’y a pas la place pour les deux. On passerait de **905** à **903** trous. Coût musical : les tenues deviennent un peu plus sèches, et **2** attaques de la basse (le paquet qui se chevauche de 12,5 mm) sont perdues.

Je peux aussi ne détacher que la basse, ou élargir l’écart à 4 mm — je mesurerais avant d’écrire. Laquelle voulez-vous ?

_Carton après ce tour : 905 trous._

## Tour 4 (40 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `command script.run`, `query help`, `command script.run`, `command script.run`

**Écriture** : `script.run`, refusée (runtime error: [string "script"]:3: attempt to index a nil value (global 'book')
stack traceback:
	[C]: in metamethod 'index'
	[string "script"]:3: in main chunk)

**Écriture** : `script.run`, appliquée

**Réponse** :

C’est écrit dans le carton. Annuler restaure le carton.

- Avant : **905** trous, **208** chevauchements, trou le plus court **1,3 mm**.
- Après : **903** trous, **aucun** contrôle en défaut, trou le plus court **3,0 mm**.
- Durée inchangée : **130 416 614 µs**.
- **2** trous ont été joints au précédent : ces deux attaques sont perdues. Les autres répétitions sont raccourcies pour laisser **3 mm** de papier.

_Carton après ce tour : 903 trous._

## Tour 5 (60 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query book`

**Réponse** :

Le contrôle est vide : **0** problème. Depuis l’import, un seul changement a été écrit.

À l’import (**+10** demi-tons, repli d’octaves, 42 Type Odin) le carton avait **905** trous, **0** note hors gamme, et **208** chevauchements. Le trou le plus court faisait **1,3 mm**.

Le script de détaché (3 mm de papier, trou d’au moins 3 mm) a fait ceci :

- **905 → 903** trous : **2** trous joints au précédent, donc **2** attaques perdues.
- Les répétitions trop collées ont été raccourcies pour laisser **3 mm** de papier. L’essai à blanc du même script en comptait **163**.
- Trou le plus court : **1,3 mm → 3,0 mm**.
- Chevauchements : **208 → 0**. Le contrôle actuel le confirme.

Inchangé : titre *beethoven-fur-elise*, gamme 42 Odin, **42** pistes, vitesse **60 mm/s**, durée **130 416 614 µs**. Le carton n’est pas enregistré (`dirty`). Annuler restaure l’import.

_Carton après ce tour : 903 trous._
