# Chopin, Prelude Op. 28 No. 7

Tâche : garder la résonance de la pédale. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/ChopinFF/O28/Chop-28-7/Chop-28-7.mid (Public Domain).

## Tour 1 (14 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/chopin-prelude-op28-7.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

Le prélude de Chopin, op. 28 n° 7, tient dans le 42 Type Odin si on le monte de 3 demi-tons et qu’on replie les octaves.

**Fichier** : 168 notes, 2 canaux, 24 s, aucune percussion. Ambitus MIDI 33–85. Armure : 3 dièses, majeur (La majeur).

**Gamme** : 42 Odin, chromatique. Basse 48–59, chant 60–89. Toutes les classes sont jouables.

**Transpositions classées** (notes placées sans repli, puis écart le plus petit) :

| Demi-tons | Placées | Manquantes | Basse sur piste basse | Avec repli |
|---|---|---|---|---|
| **+3** | 162 | 6 | 19 / 49 | 168 |
| +4 | 162 | 6 | 19 / 49 | 168 |
| +8 | 161 | 7 | 5 / 49 | 168 |
| 0, −1, +1, −2, +2 | 160 | 8 | 24–26 / 49 | 168 |

**Proposition** : **+3 demi-tons**, avec repli d’octave. C’est le meilleur classement, à égalité de notes avec +4 mais avec le plus petit écart. Sans repli, 6 notes restent hors gamme (trop graves ou trop aiguës). Avec le repli, les 168 notes trouvent une piste : 0 manquante. La pièce passe de La majeur à Do majeur, confortable sur un 42 chromatique. Sur les 49 notes de basse, 19 tombent sur la piste basse ; le reste se replie dans le chant.

Je n’importe pas encore. Si vous acceptez **+3** et le repli, je crée le carton.

_Carton après ce tour : 0 trous._

## Tour 2 (14 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `query help`, `query catalog`, `command midi.import`, `command midi.import`, `query book`, `query checks`

**Écriture** : `midi.import`, refusée (confirmation demandée)

**Écriture** : `midi.import`, appliquée

**Réponse** :

Le prélude est importé sur le **42 Type Odin**.

- **Carton** : chopin-prelude-op28-7, 168 trous, 24 s, gamme 42 Odin, 42 pistes (basse et chant).
- **Transposition** : +3 demi-tons, repli d’octave. 168 notes placées, 0 hors gamme.
- **Contrôles** : 135 chevauchements de trous. Le carton n’est pas encore enregistré.

Annuler restaure l’état d’avant cet import.

_Carton après ce tour : 168 trous._

## Tour 3 (65 s)

**Demande** : Au piano, la pédale fait durer les accords. Sur l'orgue ça sonne sec. Que proposes-tu pour garder cette résonance ?

**Outils** : `query holes`, `query holes`

**Réponse** :

Sur le 42 Type Odin, il n’y a pas de pédale : un trou fermé, le tuyau se tait. La « résonance » se fait en allongeant les notes d’accord, pas en ajoutant un jeu. La page *Psychoacoustique : faire oublier l’attaque* (à vérifier à l’oreille : page non relue) dit de relier les notes pour adoucir les attaques, et de garder l’attaque franche seulement pour les accents. La page *Petits orgues de rue* rappelle aussi qu’un grand accord tenu vide la réserve d’air : ici, basse et chant seulement, donc on tient peu de voix à la fois.

Ce que j’entends dans le carton (Do majeur après +3) :

- Presque tout est en croches de 500 ms, ou en noires de 1 s. Les accords se referment avec la mélodie.
- Premier accord, 0,5–2 s : sol (basse 55) + fa, sol, si, ré (65, 67, 71, 74). C’est un sol 7. Il s’arrête à 3 s, puis un silence avant l’accord suivant.
- 3,5–6 s : do (basse 48) + do, sol, mi, do (60, 67, 76, 84), avec une broderie. Accord de do. La basse ne tient que 0,5 s.
- Même dessin ensuite, toutes les deux secondes environ. 135 chevauchements : des notes déjà écrites l’une sur l’autre, souvent la mélodie qui reprend la même piste.

Trois façons de garder la tenue, sans inventer de notes hors gamme :

1. **Tenir la basse jusqu’à l’accord suivant.** Chaque basse (sol 55, do 48, la 57, ré 50…) est allongée jusqu’au début de la basse suivante, moins un petit jour. C’est le plus proche de la pédale, et ça ne charge pas le chant. Coût : la basse ne se tait plus entre les temps ; les répétitions de sol (0,5 / 1 / 1,5 / 2 s) fusionnent en une seule tenue.
2. **Tenir basse + voix d’accord, laisser la mélodie courte.** On prolonge les notes d’harmonie (souvent 60, 64, 65, 67) jusqu’au changement d’accord, et on ne touche pas aux notes aiguës qui bougent (74 et au-dessus, broderies de 125 ms). L’oreille entend un accord tenu sous le chant. Coût : là où la mélodie reprend la même piste, on ne peut pas superposer ; il faudra couper la tenue juste avant la note suivante. Un peu plus d’air.
3. **Ne tenir que l’attaque de chaque mesure, en lié.** On allonge seulement la première note de chaque voix jusqu’à la suivante du même groupe, et on laisse les répétitions sèches. Moins de changement, attaques encore nettes sur les temps forts — ce que la page conseille pour un accent.

Je ne modifie pas le carton tant que vous n’avez pas choisi. Dites-moi l’option (1, 2 ou 3), et si la tenue doit aller jusqu’à l’accord suivant ou seulement un peu au-delà de la croche.

_Carton après ce tour : 168 trous._

## Tour 4 (171 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `query help`, `query holes`, `command script.run`, `command script.run`

**Écriture** : `script.run`, appliquée

**Réponse** :

La basse est tenue dans le carton. Annuler restaure le carton d’avant ce script.

La gamme ne donne pas d’écart minimum. J’ai pris **3 mm** (50 ms à 60 mm/s) : à confirmer pour votre poinçon.

**Avant** : 168 trous, 135 chevauchements. **Après** : 156 trous, 118 chevauchements. Le carton fait toujours 24 s. Le trou le plus court reste 3,4 mm, dans le chant, que je n’ai pas touché.

Les 25 trous de basse deviennent 13 tenues. 12 répétitions sont fusionnées, donc leur attaque disparaît. Exemples :

- sol 55 à 0,5 s, quatre frappes, tenu 2,95 s jusqu’au do ;
- do 48 à 3,5 s, tenu 2,95 s jusqu’au sol suivant ;
- sol 55 à 22 s, tenu 2 s jusqu’à la fin du carton (24 s).

Entre deux basses différentes, il reste 50 ms de papier. Le chant est inchangé (143 trous). Les 118 chevauchements qui restent sont ceux du chant, déjà là avant.

Coût musical : la basse ne se tait plus entre les temps, et les répétitions de sol ou de la ne s’entendent plus comme des frappes. C’est le prix de la tenue, proche de la pédale, sans charger le soufflet avec tout l’accord.

_Carton après ce tour : 156 trous._

## Tour 5 (75 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query checks`, `query holes`, `query holes`, `query holes`, `query holes`, `query book`

**Réponse** :

Contrôle du carton ouvert **chopin-prelude-op28-7** (42 Type Odin, gamme 42 Odin, 60 mm/s, 24 s, non enregistré).

**Contrôle actuel** : 118 problèmes, tous des chevauchements. Aucun trou trop court. Les huit premiers signalés sont les trous 169 à 176, tous sur la piste 10 (do 60, chant) : 169 chevauche 170, 170 chevauche 171, 172 chevauche 173, 173 chevauche 174, 175 chevauche 176. Même dessin ailleurs dans le chant (répétitions de croches qui se touchent). La basse n’apparaît pas dans ces chevauchements.

**Depuis l’import** (168 trous, +3 demi-tons, repli d’octave) : une seule modification, l’option 1. Le chant n’a pas bougé.

| | Import | Maintenant | Écart |
|---|---|---|---|
| Trous | 168 | 156 | −12 |
| dont basse | 25 | 13 | −12 |
| dont chant | 143 | 143 | 0 |
| Chevauchements | 135 | 118 | −17 |
| Durée | 24 s | 24 s | 0 |
| Pistes touchées | — | 0, 1, 5, 7 | basse seulement |

Les 12 trous en moins sont des répétitions de basse fusionnées. Les 13 tenues restantes, en millisecondes (midi, début, durée) :

- **do 48**, piste 0 : 3500–2950 ; 9500–450 ; 15500–1450 ; 21500–450
- **ré 50**, piste 1 : 18500–450
- **sol 55**, piste 5 : 500–2950 ; 6500–2950 ; 10000–2450 ; 12500–2950 ; 20000–1450 ; 22000–2000
- **la 57**, piste 7 : 17000–1450 ; 19000–950

À l’import, ces notes étaient des croches de 500 ms (parfois 450 ou 1000). Exemples de ce qui a changé, et seulement ça :

- sol 55 à 500 ms : quatre frappes de 500 ms → une tenue de 2950 ms, jusqu’à 50 ms avant le do de 3500 ms
- do 48 à 3500 ms : tenue 2950 ms, jusqu’au sol de 6500 ms
- sol 55 à 6500 ms : tenue 2950 ms, jusqu’au do de 9500 ms
- sol 55 à 10000 ms : tenue 2450 ms (la note d’origine faisait 1000 ms), jusqu’au sol de 12500 ms
- do 48 à 9500 ms : reste 450 ms, inchangé (le sol suivant commence à 10000 ms, le jour de 50 ms est déjà là)
- ré 50 à 18500 ms : reste 450 ms, inchangé
- do 48 à 21500 ms : reste 450 ms, inchangé
- sol 55 à 22000 ms : 500 ms → 2000 ms, jusqu’à la fin du carton (24000 ms), sans trou suivant

Entre deux basses différentes, il reste 50 ms de papier (3 mm). Le trou le plus court du carton est dans le chant (57 ms, do 72, piste 22), déjà présent à l’import.

_Carton après ce tour : 156 trous._
