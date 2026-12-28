# Traditional, Greensleeves

Tâche : ajouter un contrechant. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/Traditional/greensleeves/greensleeves.mid (Public Domain).

## Tour 1 (24 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/traditional-greensleeves.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

**Greensleeves** tient sur le **42 Type Odin** sans aucune note perdue, avec un décalage de **+3 demi-tons**.

Le fichier `traditional-greensleeves.mid` compte **235 notes**, canaux 0 et 1, sans percussion, sur **48 s**. L’étendue va de **45 à 74** (la2–ré5). La signature est **1 dièse, majeur** : **sol majeur**.

Le **42 Type Odin** (gamme **42 Odin**) est chromatique : basse **48–59**, chant **60–89**. Toutes les classes sont jouables. À **+3**, les **235 notes** tombent sur la gamme, **0** hors échelle, et le pliage d’octave n’en place pas davantage (**235** aussi). **57** des **74** notes de basse restent dans le groupe basse. L’étendue devient **48–77**, juste à la limite grave de l’orgue.

| Décalage | Tonalité | Notes couvertes | Hors gamme | Basse sur la basse |
|---|---|---|---|---|
| **+3** | **si♭ majeur** | **235 / 235** | **0** | **57 / 74** |
| +4 | si majeur | 235 / 235 | 0 | 57 / 74 |
| +5 | do majeur | 235 / 235 | 0 | 49 / 74 |
| +6 | do♯ majeur | 235 / 235 | 0 | 46 / 74 |

Je propose **+3** (sol majeur → **si♭ majeur**) : même couverture que les autres, plus petit décalage, et la note la plus grave tombe exactement sur le **do3** de la basse. **+4** est aussi complet, avec autant de basse bien placée, si vous préférez **si majeur**.

Dites-moi si j’importe avec **+3** (ou un autre décalage). Le carton n’est pas encore écrit.

_Carton après ce tour : 0 trous._

## Tour 2 (8 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

L'import est fait. **traditional-greensleeves** est sur le **42 Type Odin**, transposé de **+3** demi-tons (sol majeur vers si♭ majeur).

- **235** trous, **0** note hors gamme
- pliage d'octave non utilisé
- le carton n'est pas encore enregistré

Annuler restaure le carton.

_Carton après ce tour : 235 trous._

## Tour 3 (501 s)

**Demande** : Propose-moi un contrechant sous la première phrase de la mélodie.

**Outils** : `query holes`, `query scale`, `query holes`

**Réponse** :

La première phrase est les **4 mesures de 0 à 8 s** : elle arrive sur sol, et le do mineur de 8 s ouvre déjà la suite. Le carton sonne en **sol mineur**, pas en si♭ majeur. La signature du fichier (1 dièse) plus le décalage de +3 donnent bien sol mineur, et l’oreille le confirme : sol–si♭–ré à l’attaque comme à la cadence.

| Temps | Notes présentes | Basse probable | Accord |
|---|---|---|---|
| 0–1,5 s | sol3, si♭3, ré4, sol4, puis si♭4 | sol3 | **sol mineur**, complet |
| 1,5–2 s | la3, do4, fa4, do5 | la3 (1er renversement) | **fa majeur**, complet |
| 2–3,5 s | si♭3, fa4, ré5, mi♭5 (broderie), ré4, si♭4 | si♭3 | **si♭ majeur**. Lecture voisine : sol mineur 7 sans la fondamentale — les mêmes si♭–ré–fa |
| 3,5–6 s | fa3, fa4, la4, do5, puis do4, la3 | fa3 | **fa majeur**. À 5–5,75 s il manque le do |
| 6–6,5 s | fa♯3, do4, mi♭4, la4 | fa♯3 | **fa♯ diminué 7**. Lecture voisine : dominante de ré sans la fondamentale |
| 6,5–8 s | sol3, si♭3, ré4, sol4, si♭4, puis seulement ré4–sol4 | sol3, puis plus de basse | **sol mineur**. La tierce si♭ manque sur le dernier temps |

Le 42 Type Odin n’a que **BASSE** (do3–si3) et **CHANT** (do4–fa6), chromatiques. Rien ne manque dans cet ambitus, et rien ne se joue sous do3. Un seul timbre : une seconde collée à une note déjà ouverte s’entend mal. L’accord est déjà plein presque partout, donc un contrechant note à note en tierces n’a pas de place. La page *Petits orgues de rue* (non relue) conseille une ligne brève, qui tient ou bouge lentement, et qui répond dans les silences. Le décalage d’au moins 6 mm après l’attaque du chant vient de *Psychoacoustique* : c’est une **synthèse**, pas un fait sourcé. À vérifier à l’oreille, ou avec un arrangeur.

**Option 1 — deux tierces sous les tenues, groupe CHANT.** On garde tout. On n’ajoute que là où une tierce est libre :
- si♭4, de 2,3 à 2,8 s, sous le ré5 tenu (tierce de si♭) ;
- ré4, de 5,2 à 5,65 s, tierce sous le fa4 (sixte ajoutée à fa : un peu de couleur).

On laisse le début et la cadence : toute note de CHANT y forme une seconde avec ré4, sol4 ou si♭4. Ce n’est pas une vraie ligne, plutôt deux réponses. La gamme peut les jouer ; ce qui bloque, ce sont les notes déjà ouvertes.

**Option 2 — ré–do–ré dans la basse, groupe BASSE.** C’est le plus lisible sur ce petit orgue : notes courtes, après la basse, jamais avec elle.
- ré3, 0,4–0,9 s, quinte de sol mineur ;
- do3, 1,65–1,9 s, quinte de fa, coupé avant le si♭3 ;
- ré3, 2,4–2,65 s, tierce de si♭, coupé avant le mi♭5 ;
- do3, 4,0–4,4 s, quinte de fa sous le do5 tenu.

Do3 et ré3 sont libres sur toute la phrase. On n’ajoute rien sur l’accord de sensible (déjà quatre sons, et mi♭4 est à une seconde de ré), ni sur le sol mineur de 6,5 s (cinq sons, la réserve d’air est courte). La basse rythmique reste en place ; ce contrechant peut un peu l’épaissir.

**Option 3 — monter d’abord la mélodie d’une octave, groupe CHANT.** Le sommet mi♭5 monte à mi♭6 (87), encore sur la gamme, jusqu’au fa6. Rien à abandonner. Ensuite seulement, un contrechant lent en sixtes peut chanter dans le registre libéré, sur les tenues. Deux gestes, pas un seul : d’abord le déplacement, ensuite les trous.

Je ne perce rien tant que vous n’avez pas choisi. Laquelle de ces trois options, sur quel groupe, et faut-il transposer ?

_Carton après ce tour : 235 trous._

## Tour 4 (8 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `command hole.add_many`

**Écriture** : `hole.add_many`, appliquée

**Réponse** :

C’est écrit. Deux trous dans le groupe CHANT, carton à 237 trous.

- **si♭4**, piste 20, de 2,3 à 2,8 s, sous le ré5 tenu
- **ré4**, piste 12, de 5,2 à 5,65 s, tierce sous le fa4

Annuler restaure le carton.

_Carton après ce tour : 237 trous._

## Tour 5 (175 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query holes`, `query holes`, `query holes`, `view studio`

**Réponse** :

Depuis l'import, le carton est passé de **235 à 237 trous**. Rien d'autre n'a bougé : même titre, même **42 Type Odin**, même gamme, même vitesse de 60 mm/s, même durée de 48 s. Les deux trous ajoutés sont les seuls nouveaux.

- **236**, CHANT, piste 20, si♭4 (70), de 2,3 à 2,8 s
- **237**, CHANT, piste 12, ré4 (62), de 5,2 à 5,65 s

Le contrôle signale **133 chevauchements** (OverlappingHole), et aucun trou trop court. Ces 133 étaient déjà là à l'import : les trous 236 et 237 n'y figurent pas. Les huit premiers, tous sur la piste 1 (BASSE, ré3), sont les trous **57**, **60**, **110**, **115**, **172**, **175**, **179** et **223**. Chacun se termine à la microseconde où le suivant commence. La tête de lecture est sur le trou 57. Rien n'a été fusionné.

_Carton après ce tour : 237 trous._
