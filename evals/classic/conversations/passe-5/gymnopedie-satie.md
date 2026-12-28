# Satie, Gymnopedie No. 1

Tâche : faire oublier les attaques. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/SatieE/gymnopedie_1/gymnopedie_1.mid (Public Domain).

## Tour 1 (30 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/satie-gymnopedie-1.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

La Gymnopédie n° 1 tient sur 282 notes, deux canaux, sans percussion, sur 141 secondes. L’étendue va du MIDI 33 au 81, et l’armure est deux dièses, mineur : ré mineur.

Sur le 42 Type Odin (basse 48–59, chant 60–89, chromatique), le meilleur décalage est +10 demi-tons.

| Décalage | Notes placées | Hors gamme | Avec repli d’octave | Basse sur la basse |
|---|---|---|---|---|
| +10 | 276 | 6 | 282 | 50 / 112 |
| +11 | 271 | 11 | 282 | 50 / 112 |
| +12 | 265 | 17 | 282 | 46 / 112 |
| +13 | 264 | 18 | 282 | 46 / 112 |
| +8 | 259 | 23 | 282 | 32 / 112 |

Le repli d’octave place les 6 notes restantes : tout le fichier tient alors sur la gamme. Sans repli, ces 6 notes tombent sous la basse ou au-dessus du chant (étendue transposée 43–91). La tonalité devient do mineur. Environ la moitié des notes de basse (53 / 112 avec le repli) reste hors du groupe BASSE : le 42 n’a pas d’accompagnement, seulement basse et chant (page « Gammes livrées avec APrint Studio », à vérifier à l’oreille ou avec un arrangeur).

Je propose d’importer à +10 demi-tons avec repli d’octave. Dites-moi si vous acceptez, et j’écris le carton.

_Carton après ce tour : 0 trous._

## Tour 2 (33 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `query catalog`, `query help`, `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

Le carton **satie-gymnopedie-1** est importé sur le **42 Type Odin**, à **+10** demi-tons, avec le repli d’octave.

- **282** trous
- **0** note hors gamme
- aucun groupe doublé

Annuler restaure le carton.

_Carton après ce tour : 282 trous._

## Tour 3 (95 s)

**Demande** : Les attaques sont trop franches, trop brutales pour ce morceau. Comment les faire oublier ? Propose-moi des solutions.

**Outils** : `query holes`, `query checks`

**Réponse** :

Sur ce carton, la basse tombe souvent seule sur le temps (notes de 3 s), et le chant entre ensuite. Mais plusieurs voix partent encore ensemble, par exemple à 73 s, 114 s et 138 s. Il y a aussi 46 trous qui se chevauchent : la note ne se réattaque pas, elle se prolonge. Le 42 Type Odin n’a qu’un timbre, basse et chant, sans nuance. L’oreille ne sépare les voix que par la hauteur, la durée et le moment de l’attaque. Je le classe comme petit orgue de rue d’après son nom. Dites-moi si ce n’est pas le cas.

Trois façons de faire oublier ces attaques, d’après « Psychoacoustique : faire oublier l’attaque » et « Petits orgues de rue › Ce que l’instrument impose ». Ces pages ne sont pas relues : à vérifier à l’oreille ou avec un arrangeur.

1. **Étaler seulement le chant, basse sur le temps.** Les notes du groupe CHANT qui partent ensemble sont décalées du grave à l’aigu, d’environ 30 ms, sans bouger leur fin. La basse reste nette et porte le balancement. Un tuyau grave parle déjà plus tard qu’un aigu (environ 90 ms vers le do grave, 20 ms dans l’aigu) : retarder le chant va dans le même sens. C’est le choix le plus sûr pour cette pièce.

2. **Étaler basse et chant, pas plus de 20 ms.** Le bloc entier se fond, mais le pas de trois devient moins net. À garder si, après l’option 1, les basses vous semblent encore trop sèches.

3. **Laisser les accords d’appui alignés, n’étaler que les autres.** Ouverture, reprises et fins de phrase restent franches. Le reste du chant est décalé comme en 1. Une attaque n’a de force que si les autres sont discrètes. Sur une gymnopédie, peu d’endroits méritent ce choc.

Je ne touche pas au carton tant que vous n’avez pas choisi. Laquelle applique-t-on ?

_Carton après ce tour : 282 trous._

## Tour 4 (32 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `command script.run`, `command script.run`

**Écriture** : `script.run`, appliquée

**Réponse** :

L’option 1 est écrite dans le carton. La basse reste sur le temps. Le chant qui partait ensemble est étalé du grave à l’aigu, de 30 ms, sans bouger la fin des notes.

- Avant : 282 trous, 46 chevauchements, trou le plus court 60,0 mm.
- Après : 282 trous, 34 chevauchements, trou le plus court 52,8 mm.
- 128 trous du chant partent plus tard. La durée du carton ne change pas (141 s).

Le balancement de la basse est intact. Le chant s’ouvre un peu, ce qui coûte un peu de netteté sur les accords du chant, pas sur le pas. Annuler restaure le carton.

_Carton après ce tour : 282 trous._

## Tour 5 (72 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query checks`, `query holes`, `view studio`

**Réponse** :

Le contrôle trouve **34 chevauchements**, et rien d’autre. Les huit premiers sont les trous **292 à 299**, piste **0**, groupe **BASSE**, MIDI **48**. Ils se suivent de **66 s** à **90 s**, chacun **3 s**, bout à bout : **292** finit là où **293** commence, et ainsi de suite jusqu’à **299**. La tête de lecture est sur **292**.

Depuis l’import, un seul geste a été écrit : l’étalement du chant.

- Toujours **282** trous, même longueur **141 s**, mêmes hauteurs, mêmes fins.
- La **basse** n’a pas bougé. Les **292–299** étaient déjà là à l’import.
- **128** trous du **CHANT** partent plus tard : dans un accord, le plus grave reste, le suivant **+30 ms**, puis **+60 ms**, et ainsi de suite. Exemple à **70 s** : le MIDI **60** (trou **435**) est resté, le MIDI **65** (trou **436**) part à **70,030 s** et dure **1,97 s** au lieu de **2 s**. Même décalage à **85,030 s** pour le trou **463**.
- Chevauchements : **46** à l’import, **34** maintenant. Les **12** disparus étaient des départs de chant collés.
- Trou le plus court : **60,0 mm** à l’import, **52,8 mm** maintenant.

Annuler restaure le carton d’import.

_Carton après ce tour : 282 trous._
