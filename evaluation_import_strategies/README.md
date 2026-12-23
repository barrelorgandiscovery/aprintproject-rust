# Evaluation des strategies d'import MIDI

Ce repertoire mesure comment l'import APrint pose des fichiers MIDI publics sur la **52 Limonaire Fournier**, et quelles transpositions ou quels replis d'octave gardent le mieux les notes et les rythmes.

Le chemin demande `/evaluation_import_strategies` n'est pas accessible en ecriture a la racine du disque. L'evaluation est donc ici, a la racine du projet.

## Contenu

| Chemin | Role |
|---|---|
| `midi/` | Corpus Mutopia, plus le temoin `controle-52-limonaire-example.mid` |
| `sources.json` | Provenance et licence de chaque fichier |
| `download.sh` | Retelecharge le corpus |
| `src/main.rs` | Evaluateur, branche sur `scan_midi`, `fit_midi`, `rank_transpositions` |
| `results/report.md` | Rapport lisible |
| `results/report.json` | Memes chiffres, pour relecture |
| `books/best/` | Cartons de la meilleure strategie, repli compris |
| `books/contour/` | Cartons de la meilleure transposition sans repli |
| `books/index.md` | Correspondance piece → carton |

Chaque carton ouvre TROMBONE, VIOLONS, CLARINETTE et FLUTE avant la premiere note.

## Relancer

```bash
cd evaluation_import_strategies
./download.sh
cargo run --release
```

## Scores

- **Notes** : hauteur entendue contre hauteur transposee. Un repli d'octave baisse le score. Une note omise vaut 0.
- **Contour** : intervalles de la voix superieure.
- **Rythme** : attaques et durees conservees. L'import ne deplace pas les temps ; une note posee garde son rythme.
- **Similarite generale** : `0,40 × notes + 0,25 × contour + 0,35 × rythme`.

Deux classements sont produits : sans repli, pour garder le contour ; avec repli, pour poser le plus de notes.
