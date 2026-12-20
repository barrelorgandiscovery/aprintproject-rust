# Recognition trainer

The terminal player in this crate retunes the grey threshold. The window lives in the studio crate, so it uses the same pan and zoom toolbar as the book. It is still its own program.

## Window

The window can start empty. **Open book image…** reads a `.bookimage`, or a PNG or JPEG. A `.book` beside that file supplies the scale and the truth holes when it is there. The left panel is five tabs: Picture, Scale, Labels, Train, and Book. `--preset numerisations` opens **Les pantins** from `plf/2021-04_numerisations`: the `.bookimage`, the `49 Limonaire` scale in `lespantins.book`, and that book as the truth. The whole book image loads as one strip: the tiles are joined. The toolbar is Pan, Zoom, Zoom in, Zoom out, and Fit. The wheel zooms about the pointer. Pan, or the middle button, moves along the strip. Arrow keys move along it too. `--tiles 4` keeps a shorter prefix. On this carton the music starts a little way in. The same window opens from the studio under Tools → Recognition. If the contributions folder is missing, that command still opens the window, and the person opens a book image.

```bash
cargo run --release -p aprint-studio --bin aprint-recognize-gui -- --preset numerisations
```

The contributions folder is `$APRINT_CONTRIBUTIONS` when that variable is set, otherwise `~/aprint_contributions`.

The carton list and **Score all cartons** stay off unless `--test-cartons` is passed, or `--preset numerisations` is used. Those two are for the test set. Choosing another tune then loads its picture, its scale, and its truth book. Paint green hole labels and red paper labels anywhere on the strip, or stamp the truth holes and fill the rest of each track with paper. Training uses those labels on the whole strip, including a stroke that crosses from one tile into the next. **Train and read** is the one action. The model list offers 3×3 and 5×5 windows, either as contrast (centre, mean, and the change across the window) or as the grey samples themselves. 5×5 contrast is selected: a faint hole is wider than one pixel. The weights are 32-bit, each epoch steps the network, then the strip is read into holes. The score and the loss graph sit with that action. The result shows precision, recall, F1, and the median length error for truth holes on the loaded book image. **Pixels** marks the network's pixels above the decision. **Tracks** marks the columns whose average on a scale track is above that decision. **Holes** draws the runs the reader kept. The two counts under those buttons separate a weak set of labels from the pixel-to-hole step.

The fit stays in memory. With `--test-cartons`, **Score all cartons** runs that same fit on every tune in the set and lists each F1. It does not write a model file.

**Open gamme…** reads a `.gamme` or the gamme inside an `.instrumentbundle`. The instrument list is the bundles in `data/repository`, or the folder given with `--repository`. An inverted gamme keeps that flag: track 0 is drawn on the other edge of the carton, and the reader uses the same flip. **Save book** writes the holes on the carton, with that gamme, as a `.book`. Edit holes to drag one, to add one on empty paper, or to delete the selected hole.

## Terminal

Grey-threshold player for a carton picture. A terminal session stays open so the cutoff, the slot decision, the polarity, and the minimum length can be changed on the same strip. A learned model is not loaded.

## 2021-04 numerisations

The set is `plf/2021-04_numerisations` under `~/aprint_contributions`. `--preset numerisations` opens **Les pantins**: the `.bookimage`, the `49 Limonaire` scale stored in `lespantins.book`, and that book as the truth for the score.

```bash
cargo run --release -p aprint-recognize -- --preset numerisations
```

The contributions folder is `$APRINT_CONTRIBUTIONS` when that variable is set, otherwise `~/aprint_contributions`. The first print is the hole count, the length summary, the score against `lespantins.book`, and a line of marks along the strip. Then:

| Command | Effect |
|---|---|
| `threshold 140` | Grey cutoff, 0 to 255. With `dark`, a pixel below the cutoff is a hole |
| `polarity light` | Light holes on dark paper |
| `decision 50` | How bright the track slot must be, on average, before a hole is open |
| `min 3` | Drop holes shorter than this many millimetres |
| `holes` | First kept holes, track and length |
| `tracks` | Hole count per track |
| `score` | Precision, recall, and F1 against the truth book |
| `save tune.book` | Write the kept holes |
| `quit` | Leave |

`--once` prints that result and exits. `--tiles 2` reads only the first tiles.

Another tune in the same set, still scored against its book:

```bash
cargo run --release -p aprint-recognize -- \
  --contributions ~/aprint_contributions \
  --image "plf/2021-04_numerisations/A Barbizon (Coup de soleil)/Abarbizon.bookimage" \
  --truth "plf/2021-04_numerisations/A Barbizon (Coup de soleil)/abarbizon.book"
```

The scale is the one stored in the truth book, unless `--gamme` or `--tracks` is passed.

| Tune | Picture | Truth book |
|---|---|---|
| Les pantins | `Les pantins/lespantins.bookimage` | `Les pantins/lespantins.book` |
| A Barbizon | `A Barbizon (Coup de soleil)/Abarbizon.bookimage` | `A Barbizon (Coup de soleil)/abarbizon.book` |
| Barcelonna | `Barcelonna/barcelona.bookimage` | `Barcelonna/barcelona (base).book` |
| Constantinople | `Constantinople/constantinople10.bookimage` | `Constantinople/constantinople assemblage 12 .book` |
| Au son des mandolines | `Au son des mandolines/ausondesmandolines2.bookimage` | `Au son des mandolines/ausondesmandolines2(enchainé)(bon sens).book` |
| Si tous les cocus | `Si tous les cocus/sitouslescocus.bookimage` | `Si tous les cocus/sitouslescocus (poncifs).book` |
| Nuits de Rio | `nuits de rio/nuitsderio2.bookimage` | `nuits de rio/nuitsderio2 (poncifs).book` |
| Place Blanche | `Place Blanche/Place blanche.bookimage` | `Place Blanche/place blanche.book` |
| Carillon printanier | `Carillon Printannier/carillonprintannier1.bookimage` | `Carillon Printannier/carillonprintannier1.book` |
| Rosina | `Rosina/rosina.bookimage` | `Rosina/rosina poncifs .book` |
| Boulègue pas lou bateau | `Boulegue pas lou bateau/bouleguepasloubateau.bookimage` | `Boulegue pas lou bateau/boulegue pas lou bateau(poncifs).book` |
| Dolorita | `Dolorita/dolorita.bookimage` | `Dolorita/dolorita(poncifs).book` |
| On ne peut pas quitter Paris | `On ne peut pas quitter Paris/Onnepeutpasquitterparis2.bookimage` | `On ne peut pas quitter Paris/onnepeutpasquitterparis2(poncifs) .book` |
| Venez avec moi | `Venez avec moi/Venezavecmoi.bookimage` | `Venez avec moi/venezavecmoi(poncifs).book` |
| Mon Paris | `Mon Paris/Monparis.bookimage` | `Mon Paris/Mon Paris 0.book` |
| Simple et jolie | `Simple et jolie (corrigé JC)/simpleetjolie1.bookimage` | `Simple et jolie (corrigé JC)/simpleetjolie(poncifs).book` |
| Au joyeux Tyrol | `Au joyeu Tyrol/Au joyeux Tyrol.bookimage` | `Au joyeu Tyrol/Au joyeux Tyrol.book` |

Paths are relative to the contributions folder. Several tunes also have a `.mp4` beside the picture. Video decoding is not in this player yet.

The book window of the studio opens the same Les pantins book:

```bash
cargo run --release -p aprint-studio -- --repository data/repository \
  "$HOME/aprint_contributions/plf/2021-04_numerisations/Les pantins/lespantins.book"
```
