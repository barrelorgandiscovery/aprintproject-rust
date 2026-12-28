# L’assistant APrint à l’épreuve : morceaux classiques sur le 42 Odin

Évaluation du 28 décembre 2026. Modèle `grok-4.7`, instrument « 42 Type Odin », assistant et studio tels que compilés ce jour-là.

## Après le travail sur la vue, les affirmations et la vitesse

Nuit du 28 au 29 décembre 2026. Onze conversations sur huit pièces (`passe-6`, `passe-7`), avec les mêmes demandes que la première évaluation, et 24 imports seuls (`conversations/imports-2`).

| Point faible | Avant | Maintenant |
|---|---|---|
| Trous reçus par lecture | 80, basses d’abord | 400, dans l’ordre du temps, avec le début de la suite et les comptes par groupe |
| Import annoncé sans être fait | 1 sur 23 | 0 sur 35 (11 conversations et 24 imports seuls) |
| Tour de proposition | 118 s en médiane, 501 s au plus | 37 s en médiane, 55 s au plus |
| Tour le plus long | 1 298 s (Chopin, rien écrit) | 158 s (Chopin, écrit) |
| Conversation entière | 6,9 min en médiane | 2,0 min |
| Choix de l’option suivi d’une écriture | 8 sur 15 | 11 sur 11 |

« Avant » : `passe-1` et `passe-2`, 15 conversations. Une partie du gain sur l’écriture vient du scripting, ajouté entre-temps. `query music`, qui donne mesures, tonalité et accords, a été ajouté pendant ce travail et sert dans ces deux passes.

Ce qui a changé :

- Le modèle Grok réfléchissait jusqu’à une minute avant chaque étape. Il reçoit maintenant `reasoning_effort: low`. Même question posée seule : 50 s sans réglage, 3 à 5 s avec.
- Un tour s’arrête de chercher après quatre minutes, et après quatre lectures de l’aide.
- Chaque modification répond avec les trous et le contrôle d’avant et d’après. Sans effet, elle le dit et n’use pas la modification du tour.
- `edit.delete`, `edit.ligature` et les commandes voisines acceptent `hole_ids`.
- Le contrôle distingue deux trous qui se touchent de deux trous qui se recouvrent, et donne leur place dans le temps.
- Après un « oui » sans carton ni fichier produit, la réponse est renvoyée une fois au modèle.
- Le studio affiche sous chaque réponse ce que les commandes ont fait. Ce constat est aussi redonné au modèle aux tours suivants.

Défauts encore vus dans ces onze conversations :

- Chopin, `passe-7` : il écrit que les basses « arrivaient déjà jusqu’à la note de basse suivante ». Elles s’arrêtent à la barre de mesure, une demi-seconde plus tôt.
- Greensleeves : les trois notes ajoutées recouvrent des notes déjà là, 8 recouvrements deviennent 18. Il l’a dit de lui-même, après coup. Une consigne demande maintenant de vérifier que la piste est libre ; elle n’a pas été rejouée.
- Des noms de notes changeaient d’octave (55 appelé sol3 ou sol4). Le nom est maintenant dans les résultats.

Les réponses ont été relues en les comparant aux trous, mais pas phrase par phrase. Personne n’a écouté ces cartons.

## Après l’ajout du scripting

Le soir du 28 décembre 2026, l’assistant a reçu les règles des scripts Lua, des scripts testés, et des commandes pour l’éditeur de modèle. Les demandes qui échouaient ont été rejouées, mot pour mot (`passe-5` et `passe-5-bis`).

| Pièce | Demande | Avant | Maintenant | Signalements du contrôle |
|---|---|---|---|---|
| Mozart, Marche turque | alléger | rien écrit | 1 614 → 1 056 trous, 2 fois sur 2 | 500 → 174 |
| Beethoven, Lettre à Élise | détacher les notes répétées | rien écrit | 905 → 903 trous, 3 mm entre deux notes | 208 → 0 |
| Satie, Gymnopédie 1 | faire oublier les attaques | rien écrit | 128 notes du chant étalées de 30 ms par rang, basse sur le temps | 46 → 34 |
| Chopin, Prélude op. 28 nº 7 | garder la résonance | rien écrit | répétitions liées, 168 → 78 trous | 135 → 9 |
| Bach, Menuet | transformer dans l’éditeur de modèle | jamais essayé | mélodie à 80 %, puis à 90 % après correction de la boîte ; basse intacte | 0 |

Ces chiffres viennent des trous relus dans le studio. Personne n’a écouté ces cartons. Une ou deux conversations par pièce : c’est encourageant, pas une statistique.

Deux passes intermédiaires ont montré des défauts, corrigés depuis :

- `passe-3` : relancé, le modèle retravaillait son propre résultat. La mélodie tombait à 72 % alors que l’assistant annonçait 90 %. Un modèle relancé par l’assistant relit maintenant le premier carton.
- `passe-3`, `passe-4`, `passe-4-bis` : « J’applique l’option 1 », sans aucune commande (Marche turque, 3 fois sur 3). Une réponse courte sans commande est maintenant renvoyée une fois au modèle.

Des corrections proposées plus bas, seule la cinquième reste à faire : les minimums du 42 Odin.

Les sections suivantes décrivent l’assistant **avant** ce changement.

## En bref (avant le scripting)

**L’assistant analyse bien et sait ajouter des notes. Il ne sait pas en retirer, en raccourcir ni en déplacer.** Or alléger, détacher et adoucir demandent justement cela.

| Travail demandé | Conversations | Résultat dans le carton |
|---|---:|---|
| Ajouter des notes (basse, tierces, troisième voix, contrechant) | 6 | 6 écrites, conformes à l’option choisie |
| Fusionner les chevauchements | 1 | écrite, mais 276 notes répétées ont perdu leur attaque |
| Retirer, raccourcir, lier ou décaler | 7 | 6 sans aucun changement ; 1 avec une seule note ajoutée au lieu de la réduction |
| Import annoncé mais jamais lancé | 1 | aucun carton |

Personne n’a encore écouté ces cartons. Les mesures disent ce qui est écrit, pas si c’est beau. Les fichiers à écouter sont dans `ecoute/`.

## Méthode

- Le vrai assistant (`aprint_assistant::run_turn`) parle à un vrai studio par MCP, avec les réglages enregistrés dans les préférences.
- Chaque conversation a cinq tours : analyser le MIDI, accepter l’import, demander un arrangement, prendre « la première option », demander un contrôle. Une conversation a une relance en plus.
- Onze pièces en première passe, quatre en seconde. L’import seul a été répété huit fois de plus.
- Après chaque tour, les trous sont relus dans le studio. Les résultats viennent de cette lecture, pas des réponses de l’assistant.
- Les réponses de l’utilisateur sont écrites d’avance. Un vrai arrangeur aurait précisé ou corrigé.
- MIDI : fichiers Mutopia de `evaluation_import_strategies/midi/`. Source et licence de chaque pièce dans `scenarios.json`.

## Pièce par pièce

« Trous lus » : ce que le modèle a réellement reçu avant de proposer. « Frottement » : part du temps où les notes ajoutées sonnent contre une seconde, une septième ou un triton ; entre parenthèses, la même mesure sur le carton importé.

| Pièce | Demande | Trous lus | Écrit | Frottement | Durée totale |
|---|---|---:|---|---|---:|
| Bach, Menuet en sol | enrichir la basse | 131 / 204 | +9 | 13 % (15 %) | 8 min |
| Bach, Menuet, 2e passe | même demande | 131 / 204 | +8 | 16 % (15 %) | 6 min |
| Beethoven, Ode à la joie | accords sous la mélodie | 238 / 238 | +10 | 0 % (17 %) | 11 min |
| Pachelbel, Canon | varier une reprise | 138 / 138 | +6 | 0 % (0 %) | 6 min |
| Bach, Invention 1 | troisième voix | 157 / 458 | +5 | 47 % (20 %) | 14 min |
| Greensleeves | contrechant | 118 / 235 | +2 | 0 % (15 %) | 12 min |
| Debussy, Clair de lune | réparer | 80 / 1 468 | fusion, 1 126 trous restants | – | 3 min |
| Satie, Gymnopédie 1 | faire oublier les attaques | 12 / 282 | rien | – | 6 min |
| Satie, 2e passe avec relance | même demande | 92 / 282 | rien | – | 10 min |
| Mozart, Marche turque | alléger | 80 / 1 614 | rien | – | 3 min |
| Mozart, Marche turque, 2e passe | même demande | 170 / 1 614 | rien | – | 4 min |
| Chopin, Prélude op. 28 nº 7 | garder la résonance | 168 / 168 | rien | – | 26 min |
| Beethoven, Lettre à Élise | détacher les notes répétées | 527 / 905 | rien | – | 8 min |
| Mozart, Petite musique de nuit | réduire le quatuor | 0 | import jamais lancé | – | 3 min |
| Mozart, Petite musique, 2e passe | même demande | 80 / 5 390 | +1 | – | 7 min |

## Ce qui marche

- **Il attend l’accord.** Aucun import avant le « oui » (23 conversations sur 23), aucune note écrite avant le choix (15 sur 15).
- **L’analyse est précise.** Dans le Menuet, il lit l’harmonie mesure par mesure, signale les accords ambigus et propose fondamentale, puis quinte, puis tierce.
- **Il connaît l’instrument** : deux groupes, un seul timbre, basse limitée à do3–si3, réserve d’air.
- **Il se sert de la base de connaissance**, cite ses pages et prévient qu’elles ne sont pas relues. La page de psychoacoustique est utilisée pour Satie, Chopin, la Marche turque et Greensleeves.
- **Quand il n’a rien écrit, il le dit** au contrôle.

Deux réserves musicales : le contrechant de Greensleeves se réduit à deux notes, et la troisième voix de l’Invention frotte presque la moitié du temps. C’est à juger à l’oreille.

## Ce qui ne marche pas

### 1. Aucun moyen connu de retirer ou de modifier une note

L’assistant conclut que « le studio ne sait pas raccourcir un trou ». C’est faux : `script.run` le fait, en une seule annulation. Mais ni son aide ni ses consignes n’expliquent cette commande.

Vérifié sur le studio avec les deux scripts de `scripts-temoins/` :

| Carton | Trous | Signalements du contrôle |
|---|---|---|
| Marche turque, `alleger.lua` | 1 614 → 885 | 500 → 172 |
| Lettre à Élise, `detacher.lua` | 905 → 903 | 208 → 0 |

Ces scripts prouvent que c’est possible, pas que l’arrangement est bon : le second laisse un trou de 1,3 mm.

### 2. Une commande sans effet répond « réussi » et consomme le tour

`edit.delete` ignore `hole_ids` : sans sélection, il ne supprime rien et ne renvoie pas d’erreur. `edit.ligature` fait de même. L’assistant croit alors avoir utilisé sa seule modification du tour, et la bonne commande est refusée. C’est arrivé avec Satie, Chopin et la Marche turque. Sélectionner d’abord, puis supprimer ou lier, fonctionne.

### 3. Il ne voit que les graves

`query holes` range les trous par piste, et l’assistant n’en garde que 80. Sur un carton dense, il reçoit donc les basses et jamais la mélodie. Sur la Marche turque, il l’a dit lui-même au moment d’écrire.

### 4. Des affirmations fausses

| Pièce | Il dit | Dans le carton |
|---|---|---|
| Petite musique de nuit | « Le carton est importé », avec un nom de fichier | aucun import lancé, fichier inexistant ; il a ensuite ouvert un carton du 52 Limonaire |
| Menuet, 2e passe | « 0 chevauchement » | 16 signalements |
| Canon | 24 signalements, « les mêmes qu’à l’import » | 22 à l’import ; les 2 nouveaux viennent de ses notes |
| Lettre à Élise | tout le problème est entre 1:15 et 1:35 | 35 contacts sur 164 sont ailleurs |
| Clair de lune | la fusion règle des voix repliées l’une sur l’autre | 276 fusions sur 342 joignent des notes répétées, qui ne sont plus rejouées |

Le faux import est rare (1 sur 23), mais c’est le plus grave : la suite de la conversation repose dessus.

### 5. Le contrôle est muet sur le 42 Odin

La gamme ne déclare ni trou ni écart minimal. Dans le Menuet, l’assistant a laissé « un écart » de 1 mm entre deux notes, sans aucune alerte. À titre de comparaison, le 52 Limonaire demande 3 mm.

### 6. C’est lent

Une proposition prend 2 minutes en valeur médiane, et jusqu’à 8. Un tour de Chopin a duré 21 minutes sans rien écrire.

### Plus petit

- Le même do s’appelle « do3 » dans une conversation et « do2 » dans une autre.
- Avec trois studios sur le même écran virtuel, ceux dont la fenêtre était recouverte ne répondaient plus par MCP. À vérifier sur un vrai bureau.

## Corrections proposées, par ordre d’effet

1. Expliquer `script.run` à l’assistant (aide, consignes, exemples « alléger », « détacher », « décaler »).
2. Faire accepter `hole_ids` à `edit.delete` et `edit.ligature`, renvoyer une erreur quand rien ne change, et ne pas compter ce cas comme la modification du tour.
3. Ranger les trous par temps, dans un format plus court, pour que la mélodie soit visible.
4. Refuser une réponse qui annonce un import ou une écriture quand aucune commande n’a réussi.
5. Donner au 42 Odin un trou et un écart minimaux. La valeur est à fixer avec un facteur ou un noteur.
6. Distinguer, dans le contrôle, deux notes qui se touchent de deux notes qui se superposent.
7. Limiter la durée d’un tour.

## Contenu

| Chemin | Contenu |
|---|---|
| `conversations/passe-*/*.md` | échanges lisibles |
| `conversations/passe-*/*.json` | enregistrement complet : appels, réponses, trous après chaque tour |
| `conversations/imports/`, `imports-2/` | les répétitions de l’import : huit, puis vingt-quatre |
| `cartons/` | cartons obtenus (ignorés par git, comme tous les `.book`) |
| `ecoute/` | les six cartons modifiés de la première passe, en Ogg |
| `resultats.json` | mesures |
| `scripts-temoins/` | les deux scripts Lua de la vérification |

## Refaire l’évaluation

Chaque conversation appelle le modèle configuré dans les préférences, avec la clé enregistrée.

```bash
./studio-isole.sh 9191 &                       # demande Xvfb
cargo build --release
cd ../..                                       # les chemins MIDI partent de la racine
evals/classic/target/release/evals-classic evals/classic/scenarios.json menuet-bach 9191 evals/classic/conversations/passe-8
python3 evals/classic/analyse.py
```
