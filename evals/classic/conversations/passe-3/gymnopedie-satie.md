# Satie, Gymnopedie No. 1

Tâche : faire oublier les attaques. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/SatieE/gymnopedie_1/gymnopedie_1.mid (Public Domain).

## Tour 1 (33 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/satie-gymnopedie-1.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

La *Gymnopédie n° 1* tient sur le 42 Type Odin, surtout avec un repli d’octave. Je n’ai pas encore importé le fichier.

**Fichier.** `evaluation_import_strategies/midi/satie-gymnopedie-1.mid` : 282 notes, canaux 0 et 1, aucune percussion, durée 141 s. Étendue MIDI 33–81 (la1–la5). Armure : 2 dièses, mineur (si mineur).

**Gamme.** Le 42 Type Odin est chromatique : basse 12 notes (MIDI 48–59), chant 30 notes (60–89), pas de groupe d’accompagnement. Page *Gammes livrées avec APrint Studio* (non relue : à vérifier à l’oreille ou avec un arrangeur).

**Meilleure transposition : +10 demi-tons** (une septième mineure plus haut ; le si mineur devient la mineur).

| Décalage | Notes posées | Hors gamme | Avec repli d’octave | Basse sur la basse |
|---|---|---|---|---|
| **+10** | **276 / 282** | **6** | **282 / 282** | 50 / 112 |
| +11 | 271 | 11 | 282 | 50 |
| +12 | 265 | 17 | 282 | 46 |
| +13 | 264 | 18 | 282 | 46 |
| +8 | 259 | 23 | 282 | 32 |

Sans repli, six notes tombent hors de 48–89 (l’étendue transposée va de 43 à 91). Le logiciel ne liste pas ces hauteurs. Avec repli d’octave, les 282 notes se posent, et 53 des 112 notes de basse tombent sur le groupe basse.

Je propose d’importer à **+10 demi-tons, avec repli d’octave**. Dites-moi si vous acceptez, ou si vous préférez un autre décalage du tableau.

_Carton après ce tour : 0 trous._

## Tour 2 (14 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

Le carton **satie-gymnopedie-1** est ouvert sur le **42 Type Odin**.

- Transposition : **+10 demi-tons**, avec repli d’octave
- **282** trous importés
- **0** note hors gamme
- Le carton n’est pas encore enregistré

_Carton après ce tour : 282 trous._

## Tour 3 (57 s)

**Demande** : Les attaques sont trop franches, trop brutales pour ce morceau. Comment les faire oublier ? Propose-moi des solutions.

**Outils** : `query holes`

**Réponse** :

Sur ce carton, la basse et le chant s'ouvrent souvent ensemble, et presque toutes les notes durent 1 à 3 secondes. Sur un petit orgue d'un seul timbre, sans nuance, chaque accord sonne comme un coup. Les pages ci-dessous ne sont pas relues : à vérifier à l'oreille ou avec un arrangeur.

D'après *Psychoacoustique : faire oublier l'attaque*, on fait oublier l'attaque en étalant l'accord du grave vers l'aigu, pas en mettant tout en legato. Un tuyau grave parle déjà plus tard qu'un aigu (ordre de grandeur : environ 90 ms au do3, 45 ms au do4). Et d'après *Petits orgues de rue*, la basse porte le rythme, et un grand accord tenu vide la réserve d'air. Il faut donc garder quelques attaques franches, sinon plus rien ne ressort.

Trois façons de le faire, sans quitter les pistes déjà là :

1. **Étaler seulement le chant, basse sur le temps.** Pas d'environ 40 ms, du grave vers l'aigu. Les fins de notes ne bougent pas. La basse reste le pouls, l'accord du chant s'ouvre en douceur. C'est le plus proche de ce morceau.

2. **Même idée, pas plus large (environ 80 ms), sauf aux reprises.** Vers 60 s et 114 s, les accords restent alignés, pour qu'il reste un accent. Ailleurs, l'arpège serré. Risque : un peu « harpe » si le pas est trop grand partout.

3. **Ne pas tout étaler.** Garder les ouvertures alignées, raccourcir un peu la note d'avant pour accentuer (Müller), et détacher le chant un peu plus que la basse pour le faire sortir (Gingras). Moins doux, mais le chant se distingue sans autre timbre.

Je pencherais pour la 1. Laquelle voulez-vous que j'applique ?

_Carton après ce tour : 282 trous._

## Tour 4 (130 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `query holes`, `command script.run`, `query help`, `command script.run`, `command script.run`, `command script.run`

**Écriture** : `script.run`, appliquée

**Réponse** :

L'option 1 est écrite dans le carton. Annuler restaure le carton.

Le script a décalé **128** trous du groupe **CHANT** de **40 ms** chacun, du grave vers l'aigu. Les notes qui partaient ensemble s'étalent, et la fin de chaque note n'a pas bougé. La **BASSE** est restée sur le temps. Le plus court trou passe de **60 mm** à **50,4 mm**.

Avant : **282** trous, **46** chevauchements. Après : **282** trous, **34** chevauchements. Il en reste 34, non réparés. Le morceau perd un peu de tenue sur les notes décalées, environ 40 ms par rang, mais l'attaque d'accord est moins sèche.

La gamme ne donne pas de minimum de trou. J'ai pris **3 mm**, largement respecté. Confirmez cette valeur pour votre poinçon.

_Carton après ce tour : 282 trous._

## Tour 5 (319 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query checks`, `query holes`, `view studio`, `query holes`, `query holes`, `query holes`, `query holes`, `query holes`, `query holes`

**Réponse** :

Le contrôle trouve **34** chevauchements, tous du type `OverlappingHole`. Depuis l'import, un seul geste a eu lieu : l'étalement du **CHANT**. Annuler revient à l'import.

**Inchangé.** 282 trous, aucune hauteur, aucune piste, aucune fin de trou. Tout le groupe **BASSE**. Durée 141 s. Transposition +10, repli d'octave.

**Changé.** 128 trous du **CHANT** commencent plus tard, de 40 ms par rang au-dessus de la note la plus grave de l'accord : +40, +80, +120 ou +160 ms. La durée baisse d'autant. Chevauchements : 46 à l'import, 34 maintenant. Trou le plus court : 60,0 mm, puis 50,4 mm (une note de 1 s reculée de 160 ms).

Exemples lus dans le carton :

- à 1,000 s, le sol4 (69) reste ; le do5 (72) part à 1,040 s ; le mi5 (76) à 1,080 s
- à 70,000 s, le do4 (60) reste ; puis 70,040 s, 70,080 s, 70,120 s et 70,160 s

La tête de lecture est sur le premier défaut, le trou **292**, à 66 s. Les huit premiers signalés sont **292 à 299**, piste 0, **BASSE**, do3. Ils se touchent : la fin de l'un est le début du suivant, de 66 s à 90 s. Ces trous de basse n'ont pas bougé : ces huit défauts viennent de l'import. Les 26 autres ne sont pas nommés par le contrôle. Je ne les répare pas tant que vous ne le demandez pas.

_Carton après ce tour : 282 trous._
