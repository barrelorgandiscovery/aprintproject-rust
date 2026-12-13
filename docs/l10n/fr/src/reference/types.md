# Types de port

`ports()` met `type` à l'un de ces noms. Ce sont les types du graphe. Un script qui renvoie une valeur d'une autre forme fait échouer cette sortie. Une entrée arrive comme la valeur Lua de la dernière colonne, ou comme `nil` quand l'entrée est vide.

## `text`

Une chaîne Lua. Le même type qu'un nom d'`instrument` que vous passez à `window_open` quand le nom vient d'un port texte plutôt que de `repository_instruments`.

## `integer`

Un entier Lua. Un flottant ne satisfait pas une sortie entière. `hole_count()` et `count()` renvoient des entiers.

## `decimal`

Un nombre Lua, ou un entier. Les deux sont acceptés en sortie. Le moteur stocke une sortie entière de ce type comme un décimal.

## `bool`

`true` ou `false`. Les entiers `1` et `0` ne sont pas des booléens ici.

## `file`

Un chemin, une chaîne. `book_read` est la façon dont ce chemin devient un carton. Le port n'ouvre pas le fichier tout seul.

## `scale`

Une valeur [gamme](objects.md). Produisez-en une avec `repository_scale` ou `repository_instrument_scale`, ou transmettez l'entrée.

## `book`

Une valeur [carton](objects.md). Produisez-en une avec `book_read` ou `book_active`, ou transmettez l'entrée. Un script ne peut pas construire un carton avec `hole`.

## `holes`

Une valeur [holes](objects.md), ou un tableau Lua de valeurs trou. `holes()` produit la valeur holes. Un tableau de trous est accepté quand vous renvoyez ce type ou quand vous appelez `window_open`.

## `book_or_holes`

Soit un carton, soit des trous. Utilisez-le sur une entrée qui doit accepter les deux, comme le fait le bloc d'ouverture de carton. Renvoyer l'une ou l'autre forme satisfait la sortie.

## `midi`

Une valeur [midi](objects.md). `midi_read` en produit une. La sortie Événements du bloc Lecture de fichier MIDI est la même valeur, paroles comprises. Transmettez l'entrée, ou renvoyez la valeur de `midi_read` ou de `midi_lyrics`. Une valeur d'une autre forme échoue avec `returned value is not midi`.

Les noms de type sont analysés dans `DataType::parse` de `crates/aprint-pipeline/src/model.rs`. Un nouveau nom là demande un titre sur cette page.
