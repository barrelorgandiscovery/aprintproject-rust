# Mozart, Rondo Alla Turca KV 331

Tâche : alléger. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/MozartWA/KV331/KV331_3_RondoAllaTurca/KV331_3_RondoAllaTurca.mid (Public Domain).

## Tour 1 (22 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/mozart-alla-turca.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

Le fichier `mozart-alla-turca.mid` compte **1614 notes**, sur les canaux 0 et 1, sans percussion. Il dure 4 min 15 s. L’ambitus va du MIDI 38 au MIDI 88. L’armure est **la mineur** (aucune altération, mode mineur).

Sur le **42 Type Odin** (basse 48–59, chant 60–89, chromatique), le meilleur décalage est **+3 demi-tons**, donc **do mineur**.

| Décalage | Notes placées | Hors gamme | Avec repli d’octave | Basse sur la basse |
|---|---:|---:|---:|---:|
| **+3** | **1568** | **46** | **1614** | 281 / 900 |
| +4 | 1547 | 67 | 1614 | 271 / 900 |
| +1 | 1517 | 97 | 1614 | 404 / 900 |
| +2 | 1513 | 101 | 1614 | 404 / 900 |
| 0 | 1504 | 110 | 1614 | 415 / 900 |
| −1 | 1494 | 120 | 1614 | 451 / 900 |
| +5 | 1468 | 146 | 1614 | 266 / 900 |
| +6 | 1467 | 147 | 1614 | 266 / 900 |

Sans repli, **46 notes** tombent hors de la gamme (le fichier ne liste pas leurs hauteurs). Avec le **repli d’octave**, les **1614 notes** tiennent, et **323** des 900 notes de basse se posent sur le registre de basse. La basse de cet orgue n’a qu’une octave : beaucoup de graves du piano iront donc au chant.

Je propose d’importer à **+3 demi-tons, avec repli d’octave**. Dites-moi si vous validez, et j’écris le carton.

_Carton après ce tour : 0 trous._

## Tour 2 (6 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

Le carton **mozart-alla-turca** est importé sur le **42 Type Odin** : **1614 trous**, transposition **+3 demi-tons** (do mineur), repli d’octave, **aucune note hors gamme**. Il n’est pas encore enregistré. L’annulation restaure le carton.

_Carton après ce tour : 1614 trous._

## Tour 3 (45 s)

**Demande** : C'est trop chargé pour un petit orgue de rue. Propose-moi comment alléger le carton.

**Outils** : `query holes`, `query scale`

**Réponse** :

Le carton est un piano posé sur un orgue qui n'a que deux plans, **BASSE** et **CHANT**, et un seul timbre. 1614 trous, dont 500 qui se chevauchent, et beaucoup de picots d'environ 26 ms : trop court pour qu'un tuyau parle, et de quoi vider la réserve d'air. Sur un petit orgue de rue, le relief vient des notes, pas d'un empilement. Pages utilisées : *Petits orgues de rue*, *Gammes livrées*, *Du piano à l'orgue*, *Psychoacoustique*. Ces pages ne sont pas relues : à vérifier à l'oreille ou avec un arrangeur.

Trois façons d'alléger, sans quitter les pistes déjà présentes :

1. **Chant et basse seulement.** On garde la note la plus aiguë du CHANT comme mélodie, et une seule basse sur les temps. On jette les voix intérieures et les picots de 26 ms. C'est le plus léger, et le plus proche de ce que cet orgue peut porter.
2. **Deux voix au chant, basse sur les temps.** La mélodie reste, une seconde voix seulement quand elle ne double pas la première, la basse seulement sur les temps forts. Jamais plus de trois notes ensemble. Les chevauchements se règlent en gardant le trou le plus long.
3. **Éclaircir sans réécrire.** On garde les hauteurs actuelles, on fusionne les picots trop courts et on ne laisse jamais plus de deux notes sonner en même temps (chant + basse). Moins de travail musical, carton encore un peu dense.

Je ne perce rien tant que vous n'avez pas choisi. Laquelle préférez-vous ?

_Carton après ce tour : 1614 trous._

## Tour 4 (67 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `query help`, `query help`, `query help`, `query holes`, `query catalog`, `query catalog`, `query midi`

**Réponse** :

Je n’ai pas modifié le carton. La liste des trous est tronquée : seuls quelques trous de basse sont lisibles, pas le chant. Je ne peux donc pas choisir, pour chaque temps, la note la plus aiguë du CHANT ni la basse à garder. `hole.add_many` ne fait qu’ajouter des trous, ce qui alourdirait encore le carton, et je ne vais pas inventer les hauteurs manquantes. Le carton reste tel quel, avec ses 1614 trous.

_Carton après ce tour : 1614 trous._

## Tour 5 (16 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query checks`, `query book`, `view studio`

**Réponse** :

Rien n'a changé depuis l'import. Le carton n'est pas modifié : **1614 trous**, titre **mozart-alla-turca**, instrument **42 Type Odin**, gamme **42 Odin**, durée **255 s**, vitesse **60 mm/s**. L'allègement n'a pas été écrit.

Le contrôle trouve **500 chevauchements** (`OverlappingHole`), et rien d'autre. Les premiers trous signalés sont **1200**, **1201**, **1598**, **1603**, **1611**, **1604**, **1612** et **303**. Le contrôle ne donne pas la piste de chacun.

_Carton après ce tour : 1614 trous._
