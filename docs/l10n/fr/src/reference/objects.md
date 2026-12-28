# Objets

Un script ne reçoit jamais les types du noyau. Chaque valeur ci-dessous est un emballage. Les méthodes sont toute la surface. Aucune n'écrit. Appelez-les avec un deux-points : `note:start()`.

Les numéros de piste sur un trou sont l'indice du noyau. La piste 0 est la première. La fenêtre du carton étiquette cette piste comme 1.

Les temps sont des entiers de microsecondes.

## hole

Créé par [`hole`](functions.md). Trois méthodes.

### `track`

```lua
note:track()
```

Renvoie l'indice de piste comme un entier.

### `start`

```lua
note:start()
```

Renvoie l'instant de début en microsecondes.

### `length`

```lua
note:length()
```

Renvoie la longueur en microsecondes.

Pour déplacer ou redimensionner, construisez un autre trou :

```lua
hole(note:track(), note:start() + 1000000, note:length())
```

Une liste holes venant de [`book_holes`](functions.md) ne rend pas ces objets. `book:holes()`, sur le carton ci-dessous, le fait : c'est un tableau Lua de valeurs trou.

## holes

Créé par [`holes`](functions.md) ou par [`book_holes`](functions.md). Une méthode.

### `count`

```lua
notes:count()
```

Renvoie le nombre de trous comme un entier. Il n'y a pas de `notes[i]` ni d'itérateur sur cette valeur.

## book

Créé par [`book_read`](functions.md) ou [`book_active`](functions.md), ou reçu sur une entrée `book`. Six méthodes.

### `title`

```lua
book:title()
```

Renvoie le titre du carton comme une chaîne. Un carton sans titre renvoie une chaîne vide.

### `hole_count`

```lua
book:hole_count()
```

Renvoie le nombre de trous comme un entier. Les événements ne sont pas inclus.

### `holes`

```lua
book:holes()
```

Renvoie un tableau Lua de valeurs trou, l'indice 1 en premier, ordonné par piste, puis début, puis id. `ipairs` le parcourt. Ce n'est pas la valeur holes de [`book_holes`](functions.md), qui n'a que `count()`.

Une boîte de script peut l'appeler aujourd'hui.

### `tempos`

```lua
book:tempos()
```

Renvoie un tableau Lua de tables, dans l'ordre du temps. `start` est des microsecondes. `crotchet` est des microsecondes par noire. Un carton sans événement de tempo renvoie un tableau vide : donnez au script un paramètre de tempo pour ce cas.

### `signatures`

```lua
book:signatures()
```

Renvoie un tableau Lua de tables, dans l'ordre du temps. `start` est des microsecondes. `numerator` et `denominator` sont la métrique, donc 6 et 8 font 6/8. Un carton sans métrique renvoie un tableau vide.

### `scale`

```lua
book:scale()
```

Renvoie la gamme du carton. Les méthodes de gamme suivent.

## scale

Créé par [`repository_scale`](functions.md), [`repository_instrument_scale`](functions.md), ou `book:scale()`. Cinq méthodes.

### `name`

```lua
scale:name()
```

Renvoie le nom de la gamme. [`scale_name`](functions.md) renvoie la même chaîne.

### `track_count`

```lua
scale:track_count()
```

Renvoie le nombre de pistes comme un entier. Les indices de piste qui existent vont de `0` à `track_count() - 1`.

### `track`

```lua
scale:track(index)
```

`index` commence à 0. Renvoie une table. `kind` est `silent`, `note`, `percussion`, `register_start` ou `register_reset`. `midi` est le numéro MIDI, ou absent quand la piste n'en a pas. `group` est le groupe de jeu, ou absent. `stop` est le jeu, ou absent. Un indice hors de la gamme échoue avec `track {index} is outside the scale`. Un indice négatif échoue avec `track does not fit`.

Ce `track` est la méthode de gamme. [`note:track()`](#track) est la méthode de trou et renvoie un entier.

### `mm_to_time`

```lua
scale:mm_to_time(mm)
```

`mm` est un nombre de millimètres. Renvoie des microsecondes comme un entier. La conversion tronque vers zéro. Tout ce qui n'est pas un nombre échoue avec `expected a number`.

### `time_to_mm`

```lua
scale:time_to_mm(us)
```

`us` est un nombre entier de microsecondes. Renvoie des millimètres. Une valeur qui n'est pas un nombre entier échoue avec `expected an integer`.

## midi

Créé par [`midi_read`](functions.md) ou [`midi_lyrics`](functions.md), ou reçu sur une entrée `midi`. La même valeur vient du bloc Lecture de fichier MIDI. Dix méthodes. Aucune n'écrit. Une boîte de script peut les appeler aujourd'hui.

`.mid`, `.midi` et `.kar` sont un seul conteneur. KAR stocke les paroles comme des événements texte et des événements lyric. Une ligne de paroles peut être plusieurs événements. Les en-têtes d'un fichier soft-karaoke sont des événements texte dont le texte commence par `@`.

### `title`

```lua
song:title()
```

Renvoie la première ligne `@T` avec `@T` retiré, puis rognée. `@THello` est `Hello`. Quand aucune ligne `@T` n'a de texte, le résultat est le nom de la première piste. Quand le fichier n'a ni l'un ni l'autre, le résultat est une chaîne vide.

### `note_count`

```lua
song:note_count()
```

Renvoie le nombre de notes comme un entier. Un note-on de vélocité 0 est un note-off et n'est pas compté. Un note-off sans note-on est ignoré.

### `lyric_count`

```lua
song:lyric_count()
```

Renvoie le nombre d'événements texte et lyric comme un entier. Les en-têtes karaoké sont inclus.

### `karaoke`

```lua
song:karaoke()
```

Renvoie `true` quand le fichier a un événement lyric, ou un événement texte dont le texte commence par `@K`. `@KMIDI KARAOKE FILE` est cet en-tête. Sinon renvoie `false`.

### `format`

```lua
song:format()
```

Renvoie le format SMF comme un entier : `0` une piste, `1` des pistes parallèles, `2` des pistes séquentielles.

### `track_count`

```lua
song:track_count()
```

Renvoie le nombre de pistes SMF comme un entier. La piste 0 est la première. Ce n'est pas le nombre de pistes d'une gamme. [`scale:track_count()`](#track_count) est ce nombre.

### `notes`

```lua
song:notes()
```

Renvoie un tableau Lua de tables, l'indice 1 en premier, dans l'ordre où les notes se ferment. Chaque table a :

| Champ | Sens |
|---|---|
| `channel` | 0 à 15. Le canal 9 est la percussion quand [`midi_holes`](functions.md) place la note. |
| `key` | Numéro MIDI, 0 à 127. |
| `name` | Le nom de note du studio. La touche 60 est `C5`. |
| `start` | Instant de début en microsecondes. |
| `length` | Longueur en microsecondes. |
| `velocity` | La vélocité du note-on, 1 à 127. |
| `track` | Indice de piste SMF, à partir de 0. C'est la piste du note-on. |

### `lyrics`

```lua
song:lyrics()
```

Renvoie un tableau Lua de tables, l'indice 1 en premier. L'ordre est celui du fichier : la piste 0 depuis le début de cette piste, puis la piste 1. [`midi_lyrics`](functions.md) remplace l'indice 1 par la première chaîne, puis la suivante.

| Champ | Sens |
|---|---|
| `start` | Temps en microsecondes. |
| `text` | Le texte de l'événement. Les octets qui ne sont pas de l'UTF-8 deviennent `U+FFFD` dans cette chaîne. Le fichier garde ces octets jusqu'à ce que la chaîne soit changée. |
| `kind` | `text` ou `lyric`. |
| `track` | Indice de piste SMF, à partir de 0. |

### `tempos`

```lua
song:tempos()
```

Renvoie un tableau Lua de tables. `start` est des microsecondes. `crotchet` est des microsecondes par noire. Deux événements de tempo au même tick n'en font qu'un, et l'événement plus tardif dans le fichier l'emporte. Un fichier sans événement de tempo renvoie un tableau vide. Les temps des notes utilisent encore 500000 microsecondes par noire jusqu'au premier tempo.

### `signatures`

```lua
song:signatures()
```

Renvoie un tableau Lua de tables. `start` est des microsecondes. `numerator` et `denominator` sont la métrique, donc 4 et 4 font 4/4. Un dénominateur que le lecteur ne peut pas stocker est omis.
