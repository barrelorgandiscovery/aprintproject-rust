# Evaluation des strategies d'import MIDI — 52 Limonaire

Bilan des capacites de transposition et d'ajustement de l'import APrint, mesure sur des fichiers MIDI publics, par similarite generale des notes et des rythmes.

## Instrument

- Gamme : **52 Limonaire**, 41 pistes de notes, etendue C4–F7.
- Classes sur toute la gamme : C C# D D# E F F# G G# A A# B.
- Jeu **CHANT** : C C# D D# E F F# G G# A A# B.
- Jeu **ACCOMPAGNEMENT** : C C# D D# E F F# G A A# B.
- Jeu **BASSE** (basse) : C D E F G A A# B.
- Groupe de basse detecte : `BASSE`.
- Doublures possibles : ACCOMPAGNEMENT (4 hauteurs communes), BASSE (4 hauteurs communes). La doublure ajoute des trous ; elle ne change pas la similarite des notes ni des rythmes.

## Methode

Le moteur est celui de `aprint-formats` : `scan_midi`, `fit_midi`, `rank_transpositions`. Les temps MIDI sont conserves. Une note posee garde son debut et sa duree.

| Score | Definition |
|---|---|
| Similarite des notes | 1 si la hauteur entendue est la hauteur transposee ; 0,72 / 0,52 / 0,38 si le repli d'octave deplace d'1, 2 ou 3 octaves ; 0 si la note est omise. |
| Contour | Part des pas de la voix superieure dont l'intervalle est conserve. |
| Rythme | Moyenne de la part des attaques conservees et de la part des durees conservees. |
| Similarite generale | `0,40 × notes + 0,25 × contour + 0,35 × rythme`. |

Strategies comparees : tenue directe, repli seul, classement studio (`rank_transpositions`, ±24, sans repli), meilleure transposition ±24 sans repli, meilleure avec repli, puis le meilleur des deux. A similarite presque egale (moins de 0,4 point), la plus petite transposition l'emporte, puis l'absence de repli.

Le rythme mesure ici la conservation des attaques et des durees. L'import ne quantifie pas : des qu'une note est posee, son temps est celui du MIDI. Un rythme a 100 % veut donc dire que toutes les notes ont trouve une piste, pas que l'arrangement a ete reecrit.

## Bilan

- Corpus public : **16** fichiers Mutopia, plus un temoin machine.
- Similarite moyenne en tenue directe : **88.9 %**.
- Similarite moyenne apres meilleure transposition, sans repli : **96.0 %**.
- Similarite moyenne apres meilleure transposition, avec repli : **98.7 %**.
- Similarite moyenne de la meilleure strategie : **98.7 %**.
- La transposition ameliore nettement 15 fichier(s) sur 16.
- Le repli d'octave est retenu dans la meilleure strategie pour 14 fichier(s) sur 16.
- Le classement studio (nombre de notes posees) coincide avec la meilleure similarite sans repli dans 12 cas sur 16.

## Meilleures transcriptions, contour conserve

Classement sans repli d'octave : la transposition peut changer le ton, les intervalles restent ceux du fichier.

| Rang | Piece | Notes | Directe | Transposition | Similarite | Notes | Contour | Rythme | Plus petite ≥ 99 % |
|---:|---|---:|---:|---|---:|---:|---:|---:|---|
| 1 | Pachelbel, Canon in D | 138 | 97.1 % | -2 | 100.0 % | 100.0 % | 100.0 % | 100.0 % | -2 |
| 2 | Bach, Menuet en sol BWV Anh. 114 | 204 | 96.5 % | +5 | 100.0 % | 100.0 % | 100.0 % | 100.0 % | +5 |
| 3 | Beethoven, Ode to Joy | 238 | 94.7 % | +10 | 100.0 % | 100.0 % | 100.0 % | 100.0 % | +5 |
| 4 | Traditional, Greensleeves | 235 | 93.6 % | +10 | 100.0 % | 100.0 % | 100.0 % | 100.0 % | +5 |
| 5 | Bach, Invention 1 BWV 772 | 458 | 95.1 % | +5 | 99.4 % | 99.6 % | 100.0 % | 98.7 % | +5 |
| 6 | Bach, Prelude II BWV 847 | 1090 | 86.5 % | +14 | 98.7 % | 98.9 % | 96.9 % | 99.6 % | — |
| 7 | Chopin, Prelude Op. 28 No. 7 | 168 | 96.4 % | +3 | 98.1 % | 96.4 % | 100.0 % | 98.5 % | — |
| 8 | Mozart, Eine kleine Nachtmusik I | 5390 | 97.2 % | 0 | 97.2 % | 95.6 % | 99.4 % | 97.3 % | — |
| 9 | Bach, Prelude I BWV 846 | 549 | 90.1 % | +7 | 96.9 % | 98.2 % | 96.9 % | 95.5 % | — |
| 10 | Bach, Ich ruf zu dir BWV 639 | 967 | 92.4 % | +4 | 95.6 % | 94.7 % | 94.5 % | 97.3 % | — |
| 11 | Satie, Gymnopedie No. 1 | 282 | 80.3 % | +10 | 95.0 % | 96.8 % | 89.2 % | 97.2 % | — |
| 12 | Mozart, Alla Turca KV 331 | 1614 | 87.0 % | +3 | 93.8 % | 94.9 % | 89.2 % | 95.8 % | — |
| 13 | Beethoven, Fur Elise WoO 59 | 905 | 81.7 % | +5 | 92.6 % | 91.2 % | 92.6 % | 94.2 % | — |
| 14 | Joplin, Maple Leaf Rag | 2566 | 76.8 % | +4 | 91.2 % | 90.0 % | 90.4 % | 93.2 % | — |
| 15 | Debussy, Clair de lune | 1468 | 75.5 % | +4 | 91.1 % | 93.3 % | 85.0 % | 92.9 % | — |
| 16 | Chopin, Nocturne Op. 9 No. 2 | 1242 | 82.0 % | +2 | 86.9 % | 87.4 % | 83.5 % | 88.7 % | — |

## Meilleures transcriptions, couverture maximale

Classement de la meilleure strategie, repli compris. Le rythme monte quand le repli pose des notes hors etendue ; le contour baisse si une octave saute au milieu d'une phrase.

| Rang | Piece | Notes | Directe | Meilleure strategie | Similarite | Notes | Contour | Rythme |
|---:|---|---:|---:|---|---:|---:|---:|---:|
| 1 | Pachelbel, Canon in D | 138 | 97.1 % | -2 | 100.0 % | 100.0 % | 100.0 % | 100.0 % |
| 2 | Bach, Menuet en sol BWV Anh. 114 | 204 | 96.5 % | +5 | 100.0 % | 100.0 % | 100.0 % | 100.0 % |
| 3 | Controle, 52-limonaire-example | 5 | 80.3 % | +13 | 100.0 % | 100.0 % | 100.0 % | 100.0 % |
| 4 | Bach, Invention 1 BWV 772 | 458 | 95.1 % | +5, repli | 100.0 % | 99.9 % | 100.0 % | 100.0 % |
| 5 | Beethoven, Ode to Joy | 238 | 94.7 % | +5, repli | 99.9 % | 99.8 % | 100.0 % | 100.0 % |
| 6 | Traditional, Greensleeves | 235 | 93.6 % | +3, repli | 99.7 % | 99.2 % | 100.0 % | 100.0 % |
| 7 | Chopin, Prelude Op. 28 No. 7 | 168 | 96.4 % | +3, repli | 99.6 % | 99.0 % | 100.0 % | 100.0 % |
| 8 | Bach, Prelude II BWV 847 | 1090 | 86.5 % | +7, repli | 99.4 % | 99.6 % | 98.4 % | 100.0 % |
| 9 | Mozart, Eine kleine Nachtmusik I | 5390 | 97.2 % | 0, repli | 99.4 % | 98.8 % | 99.4 % | 100.0 % |
| 10 | Bach, Prelude I BWV 846 | 549 | 90.1 % | +7, repli | 99.1 % | 99.5 % | 97.1 % | 100.0 % |
| 11 | Bach, Ich ruf zu dir BWV 639 | 967 | 92.4 % | -1, repli | 98.9 % | 97.3 % | 100.0 % | 100.0 % |
| 12 | Beethoven, Fur Elise WoO 59 | 905 | 81.7 % | +7, repli | 98.0 % | 97.5 % | 96.1 % | 100.0 % |
| 13 | Chopin, Nocturne Op. 9 No. 2 | 1242 | 82.0 % | +2, repli | 97.4 % | 96.3 % | 95.3 % | 100.0 % |
| 14 | Mozart, Alla Turca KV 331 | 1614 | 87.0 % | +3, repli | 97.2 % | 98.5 % | 91.2 % | 100.0 % |
| 15 | Joplin, Maple Leaf Rag | 2566 | 76.8 % | +4, repli | 97.0 % | 97.1 % | 92.8 % | 100.0 % |
| 16 | Satie, Gymnopedie No. 1 | 282 | 80.3 % | +10, repli | 96.9 % | 99.1 % | 89.2 % | 100.0 % |
| 17 | Debussy, Clair de lune | 1468 | 75.5 % | +4, repli | 96.0 % | 98.1 % | 87.1 % | 100.0 % |

## Detail par fichier

| Piece | Famille | Etendue | Armure | Directe | Repli seul | Studio | Transpo. | Transpo. + repli | Gain transpo. | Gain repli | Basse |
|---|---|---|---|---:|---:|---|---:|---:|---:|---:|---:|
| Pachelbel, Canon in D | cordes, canon | F#4–F#6 | 2 dieses, majeur | 97.1 % | 98.7 % | -2 (100.0 %) | -2 (100.0 %) | -2, repli (100.0 %) | +2.9 | +0.0 | 10/138 |
| Bach, Menuet en sol BWV Anh. 114 | clavier, piece courte | G3–B6 | 1 dieses, majeur | 96.5 % | 99.0 % | +5 (100.0 %) | +5 (100.0 %) | +5, repli (100.0 %) | +3.5 | +0.0 | 4/138 |
| Controle, 52-limonaire-example | temoin machine | B2–C6 | — | 80.3 % | 89.9 % | +13 (100.0 %) | +13 (100.0 %) | +13, repli (100.0 %) | +19.7 | +0.0 | 1/5 |
| Bach, Invention 1 BWV 772 | clavier, deux voix | C3–C7 | — | 95.1 % | 98.5 % | +5 (99.4 %) | +5 (99.4 %) | +5, repli (100.0 %) | +4.3 | +0.6 | 18/335 |
| Beethoven, Ode to Joy | choeur SATB | G3–D6 | 1 dieses, majeur | 94.7 % | 98.4 % | +10 (100.0 %) | +10 (100.0 %) | +5, repli (99.9 %) | +5.3 | -0.1 | 8/68 |
| Traditional, Greensleeves | melodie accompagnee | A3–D6 | 1 dieses, majeur | 93.6 % | 98.8 % | +10 (100.0 %) | +10 (100.0 %) | +3, repli (99.7 %) | +6.4 | -0.3 | 25/74 |
| Chopin, Prelude Op. 28 No. 7 | piano, piece courte | A2–C#7 | 3 dieses, majeur | 96.4 % | 99.1 % | +3 (98.1 %) | +3 (98.1 %) | +3, repli (99.6 %) | +1.7 | +1.5 | 5/49 |
| Bach, Prelude II BWV 847 | clavier, do mineur | C3–G#6 | 3 bemols, mineur | 86.5 % | 96.1 % | +9 (97.9 %) | +14 (98.7 %) | +7, repli (99.4 %) | +12.1 | +0.8 | 23/619 |
| Mozart, Eine kleine Nachtmusik I | quatuor a cordes | G3–E7 | 1 dieses, majeur | 97.2 % | 99.4 % | +3 (97.5 %) | 0 (97.2 %) | 0, repli (99.4 %) | +0.0 | +2.2 | 212/1786 |
| Bach, Prelude I BWV 846 | clavier, do majeur | C3–A6 | — | 90.1 % | 96.5 % | +7 (96.9 %) | +7 (96.9 %) | +7, repli (99.1 %) | +6.8 | +2.1 | 20/545 |
| Bach, Ich ruf zu dir BWV 639 | orgue, choral | D3–F7 | 3 bemols, mineur | 92.4 % | 97.5 % | +4 (95.6 %) | +4 (95.6 %) | -1, repli (98.9 %) | +3.2 | +3.3 | 75/400 |
| Beethoven, Fur Elise WoO 59 | piano, la mineur | A2–E8 | 0 dieses, mineur | 81.7 % | 94.8 % | +7 (92.8 %) | +5 (92.6 %) | +7, repli (98.0 %) | +10.9 | +5.4 | 104/663 |
| Chopin, Nocturne Op. 9 No. 2 | piano, orne | G#2–D#8 | 3 bemols, majeur | 82.0 % | 95.5 % | +2 (86.9 %) | +2 (86.9 %) | +2, repli (97.4 %) | +4.9 | +10.5 | 99/572 |
| Mozart, Alla Turca KV 331 | piano, la mineur | D3–E7 | 0 dieses, mineur | 87.0 % | 94.5 % | +3 (93.8 %) | +3 (93.8 %) | +3, repli (97.2 %) | +6.8 | +3.4 | 139/900 |
| Joplin, Maple Leaf Rag | piano, ragtime | G#2–G#7 | 4 bemols, majeur | 76.8 % | 91.9 % | +9 (89.5 %) | +4 (91.2 %) | +4, repli (97.0 %) | +14.4 | +5.8 | 139/1005 |
| Satie, Gymnopedie No. 1 | piano, lent | A2–A6 | 2 dieses, mineur | 80.3 % | 92.1 % | +10 (95.0 %) | +10 (95.0 %) | +10, repli (96.9 %) | +14.8 | +1.9 | 42/112 |
| Debussy, Clair de lune | piano, large et chromatique | D#2–C#8 | 5 bemols, majeur | 75.5 % | 88.5 % | +4 (91.1 %) | +4 (91.1 %) | +4, repli (96.0 %) | +15.6 | +4.9 | 90/763 |

## Pertes restantes, meilleure strategie

| Piece | Posees | Omises | Exactes | Repliees | Trous | Attaques | Durees | Hors etendue | Hors gamme | Percussion |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Pachelbel, Canon in D | 138 | 0 | 138 | 0 | 138 | 100.0 % | 100.0 % | 0 | 0 | 0 |
| Bach, Menuet en sol BWV Anh. 114 | 204 | 0 | 204 | 0 | 204 | 100.0 % | 100.0 % | 0 | 0 | 0 |
| Controle, 52-limonaire-example | 5 | 0 | 5 | 0 | 5 | 100.0 % | 100.0 % | 0 | 0 | 0 |
| Bach, Invention 1 BWV 772 | 458 | 0 | 456 | 2 | 458 | 100.0 % | 100.0 % | 0 | 0 | 0 |
| Beethoven, Ode to Joy | 238 | 0 | 236 | 2 | 238 | 100.0 % | 100.0 % | 0 | 0 | 0 |
| Traditional, Greensleeves | 235 | 0 | 228 | 7 | 235 | 100.0 % | 100.0 % | 0 | 0 | 0 |
| Chopin, Prelude Op. 28 No. 7 | 168 | 0 | 162 | 6 | 168 | 100.0 % | 100.0 % | 0 | 0 | 0 |
| Bach, Prelude II BWV 847 | 1090 | 0 | 1074 | 16 | 1090 | 100.0 % | 100.0 % | 0 | 0 | 0 |
| Mozart, Eine kleine Nachtmusik I | 5390 | 0 | 5154 | 236 | 5390 | 100.0 % | 100.0 % | 0 | 0 | 0 |
| Bach, Prelude I BWV 846 | 549 | 0 | 539 | 10 | 549 | 100.0 % | 100.0 % | 0 | 0 | 0 |
| Bach, Ich ruf zu dir BWV 639 | 967 | 0 | 880 | 87 | 967 | 100.0 % | 100.0 % | 0 | 0 | 0 |
| Beethoven, Fur Elise WoO 59 | 905 | 0 | 828 | 77 | 905 | 100.0 % | 100.0 % | 0 | 0 | 0 |
| Chopin, Nocturne Op. 9 No. 2 | 1242 | 0 | 1085 | 157 | 1242 | 100.0 % | 100.0 % | 0 | 0 | 0 |
| Mozart, Alla Turca KV 331 | 1614 | 0 | 1532 | 82 | 1614 | 100.0 % | 100.0 % | 0 | 0 | 0 |
| Joplin, Maple Leaf Rag | 2566 | 0 | 2309 | 257 | 2566 | 100.0 % | 100.0 % | 0 | 0 | 0 |
| Satie, Gymnopedie No. 1 | 282 | 0 | 273 | 9 | 282 | 100.0 % | 100.0 % | 0 | 0 | 0 |
| Debussy, Clair de lune | 1468 | 0 | 1369 | 99 | 1468 | 100.0 % | 100.0 % | 0 | 0 | 0 |

## Courbes de transposition, similarite sans repli

Pour chaque fichier public, similarite generale selon le decalage, sans repli. Le pic indique le ton le plus tenable.

| Piece | Pic | −12 | −7 | −5 | −2 | 0 | +2 | +5 | +7 | +12 |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Pachelbel, Canon in D | -2 (100.0 %) | 52.2 % | 87.3 % | 78.7 % | 100.0 % | 97.1 % | 97.1 % | 100.0 % | 100.0 % | 99.0 % |
| Bach, Menuet en sol BWV Anh. 114 | +5 (100.0 %) | 72.8 % | 92.3 % | 86.4 % | 98.1 % | 96.5 % | 95.7 % | 100.0 % | 98.3 % | 89.5 % |
| Bach, Invention 1 BWV 772 | +5 (99.4 %) | 71.8 % | 86.0 % | 83.7 % | 93.4 % | 95.1 % | 92.5 % | 99.4 % | 97.0 % | 90.8 % |
| Beethoven, Ode to Joy | +10 (100.0 %) | 74.4 % | 87.0 % | 85.0 % | 97.0 % | 94.7 % | 93.6 % | 99.5 % | 99.8 % | 100.0 % |
| Traditional, Greensleeves | +10 (100.0 %) | 43.7 % | 75.0 % | 71.7 % | 95.6 % | 93.6 % | 90.1 % | 99.3 % | 97.7 % | 100.0 % |
| Chopin, Prelude Op. 28 No. 7 | +3 (98.1 %) | 75.7 % | 89.1 % | 87.3 % | 97.4 % | 96.4 % | 88.3 % | 94.5 % | 94.9 % | 81.6 % |
| Bach, Prelude II BWV 847 | +14 (98.7 %) | 44.0 % | 63.4 % | 72.9 % | 76.0 % | 86.5 % | 94.1 % | 93.9 % | 97.7 % | 97.6 % |
| Mozart, Eine kleine Nachtmusik I | 0 (97.2 %) | 78.5 % | 92.9 % | 90.2 % | 97.6 % | 97.2 % | 94.1 % | 93.8 % | 88.8 % | 69.9 % |
| Bach, Prelude I BWV 846 | +7 (96.9 %) | 51.3 % | 74.1 % | 74.6 % | 80.9 % | 90.1 % | 88.5 % | 96.1 % | 96.9 % | 97.2 % |
| Bach, Ich ruf zu dir BWV 639 | +4 (95.6 %) | 76.2 % | 85.9 % | 91.3 % | 89.1 % | 92.4 % | 93.8 % | 85.5 % | 80.8 % | 68.8 % |
| Beethoven, Fur Elise WoO 59 | +5 (92.6 %) | 65.8 % | 74.6 % | 74.9 % | 80.3 % | 81.7 % | 77.9 % | 92.6 % | 92.8 % | 84.3 % |
| Chopin, Nocturne Op. 9 No. 2 | +2 (86.9 %) | 64.2 % | 69.6 % | 82.1 % | 76.8 % | 82.0 % | 86.9 % | 80.3 % | 82.3 % | 65.4 % |
| Mozart, Alla Turca KV 331 | +3 (93.8 %) | 63.7 % | 77.2 % | 76.6 % | 86.9 % | 87.0 % | 75.8 % | 82.5 % | 71.3 % | 63.3 % |
| Joplin, Maple Leaf Rag | +4 (91.2 %) | 52.6 % | 66.5 % | 71.5 % | 73.0 % | 76.8 % | 89.5 % | 80.3 % | 82.6 % | 71.3 % |
| Satie, Gymnopedie No. 1 | +10 (95.0 %) | 55.6 % | 75.3 % | 71.5 % | 79.7 % | 80.3 % | 79.5 % | 86.6 % | 86.3 % | 90.7 % |
| Debussy, Clair de lune | +4 (91.1 %) | 49.0 % | 62.9 % | 70.4 % | 73.1 % | 75.5 % | 81.5 % | 74.9 % | 78.5 % | 69.1 % |

## Lecture

La transcription publique la plus proche est **Pachelbel, Canon in D** (100.0 %, -2). La plus eloignee est **Debussy, Clair de lune** (96.0 %).

La 52 Limonaire porte les douze classes sur l'ensemble de la gamme. Les pertes viennent surtout de l'etendue (C4–F7 en numerotation APrint), des trous de la basse (pas de C#, D#, F#, G#), de l'absence de D#7 au chant, et du piano grave sous C4. Le repli recupere des notes hors etendue au prix du contour. Le classement studio maximise les notes posees ; il peut choisir un autre demi-ton que la similarite generale. La premiere piste de meme hauteur l'emporte, du chant vers la basse : une note grave du piano tombe souvent hors du jeu BASSE, meme quand elle est posee.

## Sources

- MIDI : Mutopia Project, domaine public ou CC BY-SA, voir `sources.json`.
- Temoin : `data/models/52-limonaire-example.mid`.
- Gamme : `data/repository/52_limonaire_fournier_-226381177.instrumentbundle`.
- Relancer : `cargo run --release` depuis `evaluation_import_strategies`.
