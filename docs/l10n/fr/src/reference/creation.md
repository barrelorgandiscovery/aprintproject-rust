# Créer des valeurs

Chaque objet a une seule entrée. Un script ne peut pas construire un carton ou une gamme à partir de champs. Il ne peut pas changer une valeur qu'il tient. Il en crée une nouvelle et la transmet.

| Il vous faut | Appel | Vous obtenez |
|---|---|---|
| Un trou | `hole(track, start, length)` | trou |
| Une liste que le graphe peut porter | `holes({ hole(...), ... })` | trous |
| Les trous d'un carton, comme un compte | `book_holes(book)` | trous |
| Un carton depuis un fichier | `book_read(path)` | carton |
| Le carton ouvert du studio | `book_active()` | carton |
| Une gamme par son nom | `repository_scale(name)` | gamme |
| La gamme d'un instrument | `repository_instrument_scale(name)` | gamme |
| La liste de ces noms | `repository_scales()`, `repository_instruments()` | tableau de chaînes |
| Un fichier MIDI ou KAR | `midi_read(path)` | midi |
| Le même fichier avec de nouvelles paroles | `midi_lyrics(song, texts)` | midi |

Une entrée du graphe est l'autre source. Le type du port décide la valeur Lua. Voir [Types de port](types.md). Une entrée sans rien dessus est omise, donc la clé est `nil`.

## Trou

```lua
hole(0, 0, 1000000)          -- track 0, from the start, one second
hole(2, -500000, 250000)     -- may start before the origin
```

Piste, début et longueur sont des entiers. La piste doit tenir dans 16 bits.

## Trous

```lua
local notes = holes({
    hole(0, 0, 400000),
    hole(0, 500000, 400000),
})
```

La table est un tableau. L'indice 1 est le premier trou. `notes:count()` vaut `2`.

Une sortie `holes` peut renvoyer ce tableau sans l'appel `holes()`. `window_open` accepte le tableau, la valeur holes, ou un carton.

## Carton

`book_read` et `book_active` sont les constructeurs. `window_open` ne renvoie pas le carton qu'il a demandé à l'hôte de montrer. Le script continue avec les valeurs qu'il a déjà.

Une entrée carton sur une boîte de script est le même emballage que `book_read`. `book:title()`, `book:hole_count()`, `book:holes()` et `book:scale()` marchent sur les deux.

## Gamme

`repository_scale` et `repository_instrument_scale` sont les constructeurs. `book:scale()` renvoie le même emballage. Une entrée `scale` est aussi cet emballage. `scale:name()`, `scale:track_count()`, `scale:track`, `scale:mm_to_time` et `scale:time_to_mm` marchent sur tous.

Les noms viennent des tableaux :

```lua
local names = repository_scales()
local scale = repository_scale(names[1])
```

`names[1]` est `nil` quand le tableau est vide. N'appelez `repository_scale` que quand le nom est une chaîne.

## MIDI et KAR

```lua
local song = midi_read(inputs.file)
local punched, missed = midi_holes(song, scale, 0)
```

`midi_read` et `midi_lyrics` sont les constructeurs. Une entrée `midi` est la même valeur, y compris la sortie Événements de Lecture de fichier MIDI. `midi_holes` renvoie des trous, pas une valeur midi. `midi_write` écrit un chemin et ne renvoie rien.

`midi_holes` place le fichier sur la gamme. Passez ces trous à `window_open` avec le nom de l'instrument et l'hôte ouvre un carton. Les étapes sont dans [Lire un fichier MIDI ou KAR](../tutorial/read-a-midi.md).

Les paroles sont `song:lyrics()`. Changez-les en passant un nouveau tableau à `midi_lyrics`. L'appel renvoie un nouveau fichier. Le fichier que vous tenez déjà est inchangé.

## Ce que vous ne pouvez pas créer

| Appel absent | À la place |
|---|---|
| Un carton à partir d'un titre et d'une liste de trous | `window_open` sur les trous, avec un nom d'instrument |
| Une gamme à partir d'un nombre de pistes | `repository_scale` ou `repository_instrument_scale` |
| Un trou modifié | `hole(note:track(), new_start, new_length)` |
| Un trou relu depuis `book_holes` | `book:holes()`, qui est un tableau Lua, ou construisez les trous vous-même |
| Un fichier MIDI construit depuis des trous | `midi_read`, puis `midi_holes` pour placer ce fichier sur une gamme |
