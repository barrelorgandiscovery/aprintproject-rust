# Bach, Invention 1 BWV 772

Tâche : ajouter une troisième voix. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/BachJS/BWV772/bach-invention-01/bach-invention-01.mid (CC BY-SA 3.0).

## Tour 1 (22 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/bach-invention-01-c-major.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

Le fichier `bach-invention-01-c-major.mid` compte **458 notes**, sur les canaux 1 et 2, sans percussion. L’étendue va du MIDI **36 au 84** (environ 66 s). Aucune armure n’est indiquée. Le **42 Type Odin** (gamme 42 Odin, chromatique : basse 48–59, chant 60–89) couvre toutes les classes de hauteur ; le problème est l’étendue, pas une note absente.

**Meilleure transposition : +5 demi-tons** (Do majeur vers Fa majeur).

| Décalage | Notes posées | Manquantes | Avec repli d’octave |
|---|---|---|---|
| **+5** | **456** | **2** | **458** |
| +6 | 454 | 4 | 458 |
| +3 | 452 | 6 | 458 |
| +4 | 452 | 6 | 458 |
| +7 | 451 | 7 | 458 |
| +8 | 451 | 7 | 458 |
| +1 | 449 | 9 | 458 |
| +2 | 449 | 9 | 458 |

Sans repli, **2 notes** restent hors gamme. Avec le repli d’octave, les **458** se posent. Sur les 335 notes de basse, 60 tombent sur la piste de basse (+5 seul) ; 62 avec le repli. Le reste monte au chant : la basse du 42 ne descend pas sous le MIDI 48.

Je propose d’importer à **+5 demi-tons, avec repli d’octave**, pour n’en perdre aucune. Dites-moi si vous acceptez, et j’écris le carton.

_Carton après ce tour : 0 trous._

## Tour 2 (7 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

L'import est fait. Le carton **bach-invention-01-c-major** est ouvert sur le **42 Type Odin**, à **+5 demi-tons** avec repli d'octave.

- **458** trous
- **0** note hors gamme
- le carton n'est pas encore enregistré (pas de chemin)

Vous pouvez le travailler ou l'enregistrer. Undo rétablit le carton.

_Carton après ce tour : 458 trous._

## Tour 3 (338 s)

**Demande** : Propose-moi une troisième voix discrète pour les 4 premières mesures, sans gêner les deux autres.

**Outils** : `query holes`, `query scale`, `query holes`, `query holes`, `query holes`, `query holes`, `query holes`

**Réponse** :

Les quatre premières mesures se comptent à partir de la première note, Fa4 à 187 500 µs. Le carton a une double-croche de silence avant cela. Une mesure de 4/4 fait 3 000 000 µs. Rien n’est écrit : voici la lecture, puis trois options.

Ce qui sonne déjà (déduction, pas une page) :

- **Mesure 1** (187 500–3 187 500). Temps 1–2, chant seul : Fa4, Sol4, La4, Sib4, puis Sol4, La4, Fa4, Do5. Basse probable Fa, accord Fa majeur. Temps 3–4, la deuxième voix entre déjà à la basse : Fa3, Sol3, La3, Sib3, Sol3, La3, Fa3, avec Do5, Fa5, Mi5, Fa5. Rien à ajouter là : la piste est prise, et c’est déjà la basse.
- **Mesure 2** (3 187 500–6 187 500). Do3 est déjà écrit en croche, puis Do4–Fa4 et, au-dessus, Sol5, Do6, Sib5, Do6. Lecture : Do, puis Do7 (Do, Mi, Sol, Sib). Le Fa4 en croche à 6 000 000 ramène vers Fa. Deux lectures proches seulement sur le dernier temps : Do7 qui bascule, ou déjà Fa.
- **Mesure 3** (6 187 500–9 187 500). Pas de basse écrite. Temps 1 : Fa, La, Do, avec Sib et Ré — Fa, ou Sib, les deux se défendent. Temps 2 : Sol, Sib, Ré — sol mineur, ou Sib. Temps 3 : La et Do — la mineur ; le Fa n’y est plus. Temps 4 : Mi, Sol, Sib, le Do manque — Do7 incomplet.
- **Mesure 4** (9 187 500–12 187 500). La3 puis Si3 sont déjà à la basse, et la ligne monte La–Si–Do. Temps 1 : Fa/La. Temps 2 : cette montée, à ne pas couvrir. Temps 3 : Ré, Mi, Fa, Do, pas d’accord net. Temps 4 : Fa4 tenu longtemps, avec un Si étranger (triton). Ne pas doubler ce Si.

La gamme ouverte ne descend pas sous Do3 et ne monte pas au-dessus de Fa6. Il n’y a que BASSE et CHANT, sans jeu doux à part. Une troisième voix vraiment piano n’existe pas : elle sera discrète seulement par le rythme et le registre. La page 42-type-odin ne donne pas la famille, et elle n’est pas relue : à vérifier à l’oreille ou avec un arrangeur. Aucune page ne décrit une troisième voix pour cette invention. D’après familles-orgue, la densité dépend de la famille (rue : varier ; foire : masses ; danse : changer de soliste) — et ici on ne peut pas changer de soliste.

**Option 1, la plus discrète — groupe BASSE, sans transposition.** Cinq tenues, seulement sur les accords nets. On laisse vides les temps ambigus et la montée La–Si–Do.

- Fa3, piste 4, 187 500 µs, durée 1 312 500 — s’arrête une double-croche avant le Fa3 déjà percé.
- Do3, piste 0, 3 750 000, durée 2 250 000 — prolonge le Do déjà écrit, sans le recouvrir, et lève avant le Fa4.
- Fa3, piste 4, 6 187 500, durée 750 000.
- Do3, piste 0, 8 437 500, durée 750 000 — le Do qui manquait au Do7.
- Fa3, piste 4, 9 187 500, durée 750 000 — la fondamentale sous le Fa/La déjà écrit.

**Option 2 — même groupe BASSE, un peu plus parlante.** L’option 1, plus deux noires en mesure 3 : Sol3, piste 5, à 6 937 500 (lecture sol mineur ; l’autre lecture serait Sib3, piste 8, au même endroit), et La3, piste 7, à 7 687 500 (la mineur). Le temps 3 de la mesure 4 reste vide.

**Option 3 — groupe CHANT, minimum.** Seulement les tons manquants, mais le même timbre que les deux voix, donc plus gênant. Do5, piste 22, à 187 500, durée 1 312 500, qui s’arrête quand le Do5 écrit commence ; et Do5, piste 22, à 8 437 500, durée 750 000. Je ne monte pas à Fa6 : la gamme le peut, mais cela couvrirait les deux voix.

Je recommande l’option 1, groupe BASSE, sans transposition. Laquelle gardez-vous, et veut-on Sol ou Sib si vous prenez l’option 2 ?

_Carton après ce tour : 458 trous._

## Tour 4 (11 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `query help`, `command hole.add_many`

**Écriture** : `hole.add_many`, appliquée

**Réponse** :

Les cinq tenues de l'option 1 sont dans le carton, groupe BASSE, sans transposition. Le carton passe de 458 à 463 trous.

- Fa3, piste 4, à 187 500 µs, durée 1 312 500
- Do3, piste 0, à 3 750 000 µs, durée 2 250 000
- Fa3, piste 4, à 6 187 500 µs, durée 750 000
- Do3, piste 0, à 8 437 500 µs, durée 750 000
- Fa3, piste 4, à 9 187 500 µs, durée 750 000

Undo rétablit le carton.

_Carton après ce tour : 463 trous._

## Tour 5 (450 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query checks`, `query book`, `query holes`, `query holes`, `view studio`, `query holes`, `query holes`, `query holes`, `query holes`, `query help`, `query holes`, `query holes`, `query holes`, `query holes`, `query holes`, `query holes`, `query holes`

**Réponse** :

Depuis l'import, un seul changement : les cinq tenues de l'option 1. Le carton est passé de 458 à 463 trous. Le titre, l'instrument 42 Type Odin, la gamme 42 Odin, la longueur de 66 s et la vitesse de 60 mm/s n'ont pas bougé. Les 458 trous importés sont intacts. Le carton n'est toujours pas enregistré. Undo retire ces cinq trous.

- Trou 459, BASSE, Fa3, piste 4, 187 500 µs, durée 1 312 500. Il s'arrête à 1 500 000, avant le Fa3 importé (trou 9, à 1 687 500).
- Trou 460, BASSE, Do3, piste 0, 3 750 000 µs, durée 2 250 000.
- Trou 461, BASSE, Fa3, piste 4, 6 187 500 µs, durée 750 000.
- Trou 462, BASSE, Do3, piste 0, 8 437 500 µs, durée 750 000.
- Trou 463, BASSE, Fa3, piste 4, 9 187 500 µs, durée 750 000.

Le contrôle ne signale que des chevauchements : 14, pas de trou trop court, pas d'écart trop court. Un seul vient de l'ajout. Le trou 24, Do3 importé, piste 0, finit à 3 750 000 µs, et le trou 460 commence à la même microseconde. Le studio compte ça comme un chevauchement, même sans recouvrement. La tête de lecture est sur cette jointure. Les quatre autres trous ajoutés ne touchent rien.

Les six autres paires sont dans les trous importés, numéros 1 à 458, non modifiés :

- 457 et 458, piste 4, Fa3, tous deux de 63 000 000 à 66 000 000 µs, identiques.
- 130 et 133, piste 5, Sol3 : 130 finit à 17 625 000, 133 commence à 17 625 000.
- 269 et 270, piste 19, La4, tous deux de 37 312 500 à 37 500 000 µs, identiques.
- 132 et 134, piste 22, Do5 : 132 finit à 18 000 000, 134 commence à 18 000 000.
- 312 et 314, piste 24, Ré5 : 312 finit à 42 000 000, 314 commence à 42 000 000.
- 426 et 428, piste 27, Fa5 : 426 finit à 60 000 000, 428 commence à 60 000 000.

La liste du contrôle ne nommait que huit trous (24, 460, 457, 458, 130, 133, 269, 270). Les trois dernières paires viennent de la lecture des trous : même piste, fin égale au début, ou trou identique. Cela fait bien 14. Rien d'autre n'a été fusionné ni déplacé.

_Carton après ce tour : 463 trous._
