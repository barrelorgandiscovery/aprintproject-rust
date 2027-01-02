# Catalogue

Les noms branchés sont enregistrés dans `crates/aprint-pipeline/src/script.rs`. Les titres de [Fonctions](functions.md) et d'[Objets](objects.md) sont cette liste. Un test échoue quand les deux divergent.

Le point d'entrée d'un script de carton est spécifié dans [Console du carton](book-console.md). `title()`, `parameters()` et les clés de retour ne sont pas des fonctions Lua.

## Fonctions branchées aujourd'hui

| Appel | Renvoie |
|---|---|
| [`repository_scales()`](functions.md) | tableau de noms de gammes |
| [`repository_scale(name)`](functions.md) | gamme |
| [`repository_instruments()`](functions.md) | tableau de noms d'instruments |
| [`repository_instrument_scale(name)`](functions.md) | gamme |
| [`book_read(path)`](functions.md) | carton |
| [`book_active()`](functions.md) | carton |
| [`book_holes(book)`](functions.md) | trous |
| [`scale_name(scale)`](functions.md) | chaîne |
| [`hole(track, start, length)`](functions.md) | trou |
| [`holes({ hole, ... })`](functions.md) | trous |
| [`holes_merge(notes)`](functions.md) | trous |
| [`window_open(value, instrument)`](functions.md) | rien |
| [`midi_read(path)`](functions.md) | midi |
| [`midi_holes(song, scale, semitones)`](functions.md) | trous, et un tableau de notes sans piste |
| [`midi_lyrics(song, texts)`](functions.md) | midi |
| [`midi_write(song, path)`](functions.md) | rien |
| [`print(...)`](functions.md) | rien |

## Méthodes branchées aujourd'hui

| Valeur | Méthodes |
|---|---|
| trou | [`track`](objects.md), [`start`](objects.md), [`length`](objects.md) |
| trous | [`count`](objects.md) |
| carton | [`title`](objects.md), [`hole_count`](objects.md), [`holes`](objects.md), [`scale`](objects.md) |
| gamme | [`name`](objects.md), [`track_count`](objects.md), [`track`](objects.md), [`mm_to_time`](objects.md), [`time_to_mm`](objects.md) |
| midi | [`title`](objects.md), [`note_count`](objects.md), [`lyric_count`](objects.md), [`karaoke`](objects.md), [`format`](objects.md), [`track_count`](objects.md), [`notes`](objects.md), [`lyrics`](objects.md), [`tempos`](objects.md), [`signatures`](objects.md) |

## Fenêtre du carton

Ces noms sont le point d'entrée d'un script de carton. Ce ne sont pas des fonctions Lua dans `script.rs`. Une boîte de script ne les voit pas. Le panneau Scripts les appelle.

| Nom | Rôle |
|---|---|
| `title()` | Titre du fichier ouvert. Facultatif. |
| `parameters()` | Champs que le panneau montre avant Exécuter. Facultatif. |
| `run(book, parameters)` | La transformation. |
| `replace_holes` | Clé de retour. Remplace chaque trou. Un annuler. |
| `replace_selection` | Clé de retour. Remplace la sélection. Un annuler. |
| `selection` | Tableau des trous sélectionnés pour cet appel. |
| `instrument` | Nom d'instrument de cette fenêtre, ou `nil`. |

## Outils de canevas

Ces noms sont le point d'entrée d'un outil de canevas. Ce ne sont pas des fonctions Lua dans `script.rs`. Une boîte de script et un script de carton ne reçoivent pas les rappels de pointeur. La fenêtre Outils Lua les charge.

| Nom | Rôle |
|---|---|
| `title()` | Titre de l'outil ouvert. Facultatif. |
| `mouse_released(event)` | Endroit habituel pour poinçonner ou reboucher. |
| `paint()` | Formes de surimpression. |
| `add_and_merge` | Clé de retour. Poinçonne ces trous. Un annuler. |
| `cut` | Clé de retour. Remplit ces plages. Un annuler. |
