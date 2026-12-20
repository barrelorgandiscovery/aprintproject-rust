# Fonctions

Ces noms sont globaux dans chaque état de script. Ce sont les seuls services de l'application qu'un script peut appeler. En ajouter un est un changement de `script.rs`, puis un titre sur cette page. Un service qui utilise la session ouverte est aussi une méthode de `PipelineHost`. `midi_read` et `midi_write` restent dans le pipeline, avec le bloc de fichier MIDI.

Les arguments sont positionnels. Un mauvais type fait échouer le script. Le carton est laissé inchangé parce qu'une boîte de script n'édite pas le carton ouvert, et un script de carton n'applique son résultat qu'après le retour de `run`.

## `repository_scales`

```lua
repository_scales()
```

Renvoie un tableau Lua de noms de gammes, l'indice 1 en premier. Les noms sont les gammes que l'hôte utilise : l'instantané du studio, ou le dossier du dépôt donné à l'éditeur de modèle autonome. Une source vide renvoie un tableau vide, dans lequel `ipairs` n'entre pas.

## `repository_scale`

```lua
repository_scale(name)
```

`name` est une chaîne. Renvoie cette [gamme](objects.md). L'erreur est `scale {name} not found`.

## `repository_instruments`

```lua
repository_instruments()
```

Renvoie un tableau Lua de noms d'instruments, l'indice 1 en premier. Un paquet que le dépôt n'a pas pu lire est absent.

## `repository_instrument_scale`

```lua
repository_instrument_scale(name)
```

`name` est une chaîne. Renvoie la [gamme](objects.md) stockée sur cet instrument. L'erreur est `instrument {name} not found`.

## `book_read`

```lua
book_read(path)
```

`path` est une chaîne. Renvoie le [carton](objects.md) lu depuis ce fichier. C'est le moyen de lire un carton. Il n'y a pas de bibliothèque `io`. Un chemin illisible, ou un fichier qui n'est pas un carton, fait échouer le script avec le message du lecteur.

## `book_active`

```lua
book_active()
```

Renvoie le carton ouvert dans le studio. L'erreur est `no active book`. L'éditeur de modèle autonome n'a pas de carton de studio, donc cet appel y échoue sauf si un hôte en a reçu un. La valeur est une copie. Les éditions ultérieures dans la fenêtre ne sont pas visibles dans cette valeur.

## `book_holes`

```lua
book_holes(book)
```

`book` est une valeur carton. Renvoie une valeur [holes](objects.md) qui tient une copie de chaque trou, ordonnée par piste, puis début, puis id. La valeur holes expose `count()`. Elle n'expose pas les trous un à un. `book:holes()` renvoie ces trous comme un tableau Lua.

## `scale_name`

```lua
scale_name(scale)
```

`scale` est une valeur gamme. Renvoie son nom comme une chaîne. `scale:name()` est le même texte.

## `hole`

```lua
hole(track, start, length)
```

Crée un [trou](objects.md). Les trois arguments sont des entiers.

| Argument | Sens |
|---|---|
| `track` | Indice de piste à partir de 0. Doit tenir dans un entier non signé de 16 bits. Sinon l'erreur est `track does not fit`. |
| `start` | Instant de début en microsecondes. Peut être négatif. |
| `length` | Longueur en microsecondes. |

Le trou est une nouvelle valeur. Rappeler `hole` avec d'autres nombres est la façon de changer un début ou une longueur. Il n'y a pas de mutateur.

## `holes`

```lua
holes({ hole, ... })
```

L'argument est un tableau Lua de valeurs trou, l'indice 1 en premier. Renvoie une valeur [holes](objects.md) que le graphe peut porter sur un port `holes` et que `window_open` accepte. Les clés nommées sont ignorées. Un élément qui n'est pas un trou fait échouer l'appel.

Un port de sortie de type `holes` accepte aussi ce tableau directement, sans l'envelopper dans `holes`.

## `holes_merge`

```lua
holes_merge(notes)
```

`notes` est une valeur holes ou un tableau Lua de trous. Renvoie une valeur [holes](objects.md). Sur chaque piste, les trous qui se chevauchent ou se touchent deviennent un trou du début le plus tôt à la fin la plus tardive. Les autres pistes restent séparées. Le carton ouvert est inchangé. Un script de carton applique la liste en la renvoyant comme `replace_holes`. Une valeur qui n'est ni l'une ni l'autre forme échoue avec `returned value is not holes`.

Une boîte de script peut l'appeler aujourd'hui.

## `window_open`

```lua
window_open(value, instrument)
```

Demande à l'hôte d'ouvrir un carton sur `instrument`.

| Argument | Sens |
|---|---|
| `value` | Un carton, une valeur holes, ou un tableau Lua de trous. |
| `instrument` | Le nom de l'instrument. Un nom vide échoue avec `no instrument selected`. Un nom inconnu échoue avec `instrument {name} not found`. |

L'hôte construit un nouveau carton sur la gamme de cet instrument et copie les trous dont la piste existe sur la gamme. Une piste hors de la gamme est sautée. Le titre est vide. Les événements ne sont pas copiés.

Une valeur holes vide n'ouvre aucune fenêtre. Un carton n'est pas vide seulement parce qu'il n'a pas de trou. L'hôte demande tout de même d'ouvrir ce carton.

Le script ne choisit pas la fenêtre. Dans le studio, l'hôte en montre une. Dans l'éditeur autonome, l'hôte stocke le carton et la console signale qu'aucune fenêtre n'est attachée.

## `midi_read`

```lua
midi_read(path)
```

`path` est une chaîne. Renvoie le fichier [midi](objects.md) à ce chemin. `.mid`, `.midi` et `.kar` sont le même conteneur. L'extension n'est pas vérifiée. C'est le moyen de lire un fichier MIDI ou KAR. Il n'y a pas de bibliothèque `io`.

Un chemin qui ne s'ouvre pas échoue avec `Could not read {path}: …`. Un fichier qui n'est pas du MIDI échoue avec le message du lecteur. `SMPTE MIDI timing is not supported`, `midi pulses per quarter is 0` et `midi tempo is 0` sont trois de ces messages.

Une boîte de script peut l'appeler aujourd'hui.

## `midi_holes`

```lua
local punched, missed = midi_holes(song, scale, semitones)
```

Place les notes du fichier sur `scale` et renvoie deux valeurs. Dans une liste qui ne garde qu'une valeur, comme un champ de table, seul `punched` est gardé.

| Argument | Sens |
|---|---|
| `song` | Une valeur midi. |
| `scale` | Une valeur gamme. |
| `semitones` | Un entier ajouté à chaque touche avant le choix d'une piste. `0` laisse la touche telle quelle. Un nombre hors de l'intervalle 32 bits échoue avec `semitones do not fit`. |

`punched` est une valeur [holes](objects.md). Les temps sont les temps des notes en microsecondes. La carte de tempo du fichier est déjà appliquée. Un fichier sans événement de tempo utilise 500000 microsecondes par noire, soit 120 noires par minute. Le canal 9 correspond à une piste de percussion. Tout autre canal correspond à une piste de note. La première piste qui correspond l'emporte.

`missed` est un tableau Lua des notes qui n'ont trouvé aucune piste. Il peut être vide. Chaque entrée a `key`, `start` et `length`. `key` est le nombre après le décalage quand ce nombre est encore de 0 à 127. Quand le décalage sort de cet intervalle, `key` est le nombre d'origine.

`window_open` accepte `punched`. Les temps des trous sont l'exécution. Les événements de tempo et de métrique ne sont pas copiés sur le carton.

Une boîte de script peut l'appeler aujourd'hui.

## `midi_lyrics`

```lua
midi_lyrics(song, texts)
```

Renvoie une nouvelle valeur [midi](objects.md). `texts` est un tableau Lua de chaînes, l'indice 1 en premier, une chaîne par parole dans `song:lyrics()`. Une longueur différente échoue avec `lyric list has {n} lines and the file has {m}`. Un élément qui n'est pas une chaîne fait échouer l'appel.

Une chaîne égale au texte courant laisse les octets d'origine de cet événement, y compris des octets qui ne sont pas de l'UTF-8. Une chaîne différente remplace cet événement et est écrite en UTF-8. Les notes, le tempo et tous les autres événements restent. `title()` suit la première ligne `@T` quand il en reste une.

Une boîte de script peut l'appeler aujourd'hui.

## `midi_write`

```lua
midi_write(song, path)
```

Écrit `song` vers `path`. Un fichier dont les paroles n'ont pas changé est les mêmes octets que ceux qui ont été lus. Une parole changée est écrite avec le reste du fichier autour. Un fichier déjà présent à `path` est remplacé. Un chemin qui ne peut pas être écrit échoue avec `Could not write {path}: …`.

Une boîte de script peut l'appeler aujourd'hui.

## `print`

```lua
print(...)
```

Pendant `run`, chaque appel devient une ligne de console. Les arguments sont transformés en texte et joints par une tabulation. `nil` est le texte `nil`. Un trou ou un carton est le texte Lua par défaut de cet userdata, qui n'est pas un dump de ses champs. Imprimez les méthodes qui vous intéressent : `note:start()`, `book:title()`.

Pendant `label` et `ports`, `print` est écarté. Un script de carton suivra le même partage : `print` pendant `title` et `parameters` est écarté, et `print` pendant `run` est conservé.
