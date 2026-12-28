# Satie, Gymnopedie No. 1

Tâche : faire oublier les attaques. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/SatieE/gymnopedie_1/gymnopedie_1.mid (Public Domain).

## Tour 1 (69 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/satie-gymnopedie-1.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

La Gymnopédie n° 1 tient sur le 42 Type Odin. Le meilleur décalage est **+10 demi-tons**, avec repli d’octave : les 282 notes passent. Sans repli, 6 notes restent dehors.

**Fichier** `evaluation_import_strategies/midi/satie-gymnopedie-1.mid`
- 282 notes, 2 pistes (canaux 0 et 1), aucune percussion
- durée 141 s (2 min 21 s)
- ambitus MIDI 33–81
- armature du fichier : 2 dièses, mineur (si mineur). Les hauteurs réelles ne suivent pas cette lecture : beaucoup de do (63), puis sol (45), ré (35), mi (34), la (32) ; mi♭ (10) et si♭ (20) sont là, do♯, fa♯ et sol♯ sont absents.

**Gamme** — pages *Gammes livrées avec APrint Studio* et *Petits orgues de rue* (non relues : à vérifier à l’oreille ou avec un arrangeur). Le 42 Type Odin est chromatique : basse MIDI 48–59, chant 60–89, pas de groupe d’accompagnement. Toutes les tonalités sont jouables ; le compte ne dit pas si la basse sonne bien.

**Classement** (notes couvertes / 282, sans repli) :

| Décalage | Couvertes | Dehors | Avec repli | Basse sur la basse |
|---|---|---|---|---|
| **+10** | **276** | **6** | **282** | 50 / 112 |
| +11 | 271 | 11 | 282 | 50 / 112 |
| +12 | 265 | 17 | 282 | 46 / 112 |
| +13 | 264 | 18 | 282 | 46 / 112 |
| +8 | 259 | 23 | 282 | 32 / 112 |

Le repli place partout les 282 notes. Sans lui, +10 envoie l’ambitus vers 43–91, donc hors de 48–89 : d’où les 6 notes non couvertes. Le fichier ne donne pas la liste de ces hauteurs.

**Proposition.** Importer à **+10 demi-tons avec repli d’octave** : 282 trous, 0 note perdue. Le morceau sonne alors en la mineur si l’armature du fichier est juste. Le prix : sur 112 notes de basse, 53 seulement restent sur le groupe BASSE ; le reste monte dans le chant. +11 couvre aussi tout avec le repli, mais laisse 11 notes dehors sans lui, pour le même appui de basse.

Je n’importe pas tant que vous n’avez pas choisi. Dites oui pour +10 avec repli, ou un autre décalage (avec ou sans repli).

_Carton après ce tour : 0 trous._

## Tour 2 (17 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

L'import est fait. Le carton **satie-gymnopedie-1** est ouvert sur le **42 Type Odin**.

- transposition : **+10 demi-tons**, repli d'octave
- **282** trous, **0** note hors gamme
- pas de groupes doublés

Le fichier n'est pas encore enregistré sur disque. Dites-moi si vous voulez l'enregistrer, l'écouter, ou revoir la basse montée dans le chant.

_Carton après ce tour : 282 trous._

## Tour 3 (91 s)

**Demande** : Les attaques sont trop franches, trop brutales pour ce morceau. Comment les faire oublier ? Propose-moi des solutions.

**Outils** : `query holes`

**Réponse** :

Les attaques sont franches parce que plusieurs tuyaux s’ouvrent au même instant. Sur ce petit orgue, un seul timbre : rien ne sépare le chant de la basse, sauf la hauteur et le moment où le trou commence. Les pages *Psychoacoustique : faire oublier l’attaque* et *Petits orgues de rue* ne sont pas relues : à vérifier à l’oreille, ou avec un arrangeur.

Le carton est lent (60 mm/s). Un décalage de 30 ms ne fait que 1,8 mm de papier : l’oreille entend un seul événement, pas une salve (Risset). Un tuyau grave parle plus tard qu’un aigu — environ 92 ms pour le do grave (MIDI 48), 23 ms pour le do du chant (MIDI 72), ordre de grandeur calculé, pas une mesure de cet Odin. Étaler du grave vers l’aigu compense un peu cela. Ce n’est pas une danse : pas besoin de laisser la basse claquer. Elle porte quand même le pouls, donc je ne la décale pas autant que le chant.

Trois façons, sans toucher au carton tant que vous n’avez pas choisi.

1. **Étaler seulement le CHANT**, basse sur le temps. Pas de 30 ms, du grave vers l’aigu, fin des notes inchangée. Le pouls reste net, les accords du chant s’ouvrent en arpège court. C’est le meilleur départ pour une Gymnopédie.

2. **Étaler basse et chant**, pas de 20 ms. Plus rien ne part ensemble, y compris la fondamentale. Le rythme devient plus flou ; sur cet orgue, la basse est le seul repère.

3. **Alléger plutôt qu’étaler.** Garder la basse et une ou deux notes aiguës de chaque accord du chant. Moins de tuyaux s’ouvrent d’un coup, et la réserve d’air souffre moins. L’harmonie y perd des voix.

Je laisserais le premier accord aligné seulement si vous voulez une entrée un peu plus nette ; partout ailleurs, le legato uniforme et le détaché uniforme ont le même défaut : plus rien ne ressort (Gingras).

Laquelle voulez-vous ?

_Carton après ce tour : 282 trous._

## Tour 4 (45 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `command script.run`, `command script.run`

**Écriture** : `script.run`, appliquée

**Réponse** :

C'est écrit dans le carton. Annuler restaure le carton.

- **128** trous du chant partent plus tard, par pas de 30 ms, du grave vers l'aigu. La fin de chaque note ne bouge pas.
- La basse reste sur le temps.
- Trous : **282** avant, **282** après. Durée inchangée, 141 s.
- Chevauchements : **46** avant, **34** après.
- Trou le plus court : **60 mm** avant, **52,8 mm** après, bien au-dessus des 3 mm demandés.

Le chant s'ouvre en petit arpège. La note la plus grave de chaque accord du chant reste sur le temps, les autres suivent. Le pouls de la basse n'a pas bougé.

_Carton après ce tour : 282 trous._

## Tour 5 (149 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query checks`, `query holes`, `query holes`, `query holes`, `query holes`, `view studio`

**Réponse** :

Le contrôle donne **34** problèmes, tous du type **OverlappingHole**. Aucun trou trop court. Les huit premiers sont les trous **292 à 299**, piste **0**, groupe **BASSE**, do (MIDI 48) : notes de 3 s qui se touchent de **66 s** à **90 s** (la fin de l’une est le début de la suivante, écart nul). La tête de lecture est sur 66 s, ces huit trous sont sélectionnés.

Depuis l’import, une seule modification : l’étalement du **CHANT**, pas de 30 ms, du grave vers l’aigu, fins inchangées. Le script a enregistré **128** départs plus tardifs. Le nombre de trous reste **282**, la durée **141 s**, les hauteurs et la basse n’ont pas bougé.

Vérifié sur les trous lus :

- Basse identique à l’import. Exemple : trou 317, mi (MIDI 53), toujours à 0 s pour 3 s ; trous 292–299, toujours à leurs départs d’import.
- Dans un accord du chant, la note la plus grave reste. Chaque note plus aiguë part 30 ms plus tard et dure d’autant moins. À 1,000 s : le la (338) reste ; le do (339) passe à 1,030 s et 1,970 s ; le mi (340) passe à 1,060 s et 1,940 s. À 4,000 s : le sol (341) reste ; le si (342) à 4,030 s ; le mi (343) à 4,060 s. À 70,000 s : le do (435) reste ; le fa (436) à 70,030 s. Le décalage va jusqu’à 120 ms (trou 514, à 111,120 s).

Les chevauchements sont passés de **46** juste après l’import à **34** maintenant : 12 ont disparu avec le décalage. Les 34 qui restent, dont la basse 292–299, étaient déjà là à l’import. Le trou le plus court est passé de **60 mm** à **52,8 mm**. Rien n’a été réparé.

_Carton après ce tour : 282 trous._
