# Lire un fichier MIDI ou KAR

`.mid`, `.midi` et `.kar` sont une seule sorte de fichier. Un fichier KAR est un fichier MIDI dont les paroles sont des événements texte, calés sur les notes. `midi_read` renvoie une valeur [midi](../reference/objects.md). Le bac à sable n'a pas de bibliothèque `io`.

Un script transforme ce fichier en carton en trois appels. `midi_read` ouvre le fichier. `midi_holes` place chaque note sur une piste de la gamme d'un instrument et renvoie des trous. `window_open` demande à l'hôte d'ouvrir un carton à partir de ces trous. Une boîte de script peut appeler les trois aujourd'hui.

## Lire le fichier

Un port fichier arrive comme une chaîne de chemin. `midi_read` ouvre ce chemin. L'extension n'est pas vérifiée.

```lua
local song = midi_read(inputs.file)
```

`song:title()` est la première ligne `@T`, `@T` retiré, puis rognée. Quand aucune ligne `@T` n'a de texte, le résultat est le nom de la première piste. Quand le fichier n'a ni l'un ni l'autre, le résultat est une chaîne vide. `song:note_count()` est le nombre de notes. `song:notes()` est cette liste, indice 1 en premier, dans l'ordre où les notes se ferment. Chaque entrée a `channel`, `key`, `name`, `start`, `length`, `velocity` et `track`. La touche 60 a le nom `C5`. `channel` va de 0 à 15. `track` ici est la piste SMF du note-on, à partir de 0. Une piste de gamme est un autre nombre, choisi ensuite par `midi_holes`.

`start` et `length` sont des microsecondes. La carte de tempo du fichier est déjà appliquée. Un fichier sans événement de tempo utilise 500000 microsecondes par noire, soit 120 noires par minute. `song:tempos()` et `song:signatures()` sont ces événements. Un note-on de vélocité 0 est un note-off et n'est pas compté. Un note-off sans note-on est ignoré.

Un chemin qui ne s'ouvre pas échoue avec `Could not read {path}: …`. Un fichier qui n'est pas du MIDI échoue avec le message du lecteur. `SMPTE MIDI timing is not supported`, `midi pulses per quarter is 0` et `midi tempo is 0` sont trois de ces messages.

La même valeur midi arrive sur une entrée `midi`. La sortie Événements de Lecture de fichier MIDI est cette valeur, paroles comprises. Quand ce port est relié, utilisez l'entrée à la place de `midi_read`.

## Placer les notes sur une gamme

Un trou est une piste, un début et une longueur. La piste est un indice sur la gamme de l'instrument. `repository_instrument_scale` charge cette gamme par le nom de l'instrument. Les noms sont `repository_instruments()`. `midi_holes` choisit une piste pour chaque note.

```lua
local scale = repository_instrument_scale(inputs.instrument)
local punched, missed = midi_holes(song, scale, 0)
```

Le troisième argument est un entier ajouté à chaque touche avant le choix d'une piste. `0` laisse la touche telle quelle. `2` place chaque note deux demi-tons plus haut. Un nombre hors de l'intervalle 32 bits échoue avec `semitones do not fit`.

Le canal 9 correspond à une piste de percussion dont le numéro MIDI est la touche décalée. Tout autre canal correspond à une piste de note avec ce numéro MIDI. La première piste qui correspond l'emporte. Les pistes de jeu et les pistes muettes restent vides.

`punched` est une valeur [holes](../reference/objects.md). `punched:count()` est le nombre de notes qui ont trouvé une piste. Les temps des trous sont les temps des notes. `missed` est un tableau Lua des notes qui n'ont rien trouvé. Il peut être vide. Chaque entrée a `key`, `start` et `length`. `key` est le nombre après le décalage quand ce nombre est encore de 0 à 127. Quand le décalage sort de cet intervalle, `key` est le nombre d'origine.

Gardez les deux valeurs renvoyées. Un champ de table ne garde que `punched`. Un nom d'instrument inconnu échoue avec `instrument {name} not found`.

## Ouvrir le carton

`window_open` demande à l'hôte d'ouvrir un carton sur cet instrument et copie les trous. Cette boîte est toute la conversion. `file` est le chemin MIDI ou KAR. `instrument` est le nom de l'instrument.

```lua
function label()
    return "Import MIDI"
end

function ports()
    return {
        { name = "file", direction = "in", type = "file", optional = false },
        { name = "instrument", direction = "in", type = "text", optional = false },
    }
end

function run(inputs)
    local song = midi_read(inputs.file)
    local scale = repository_instrument_scale(inputs.instrument)
    local punched, missed = midi_holes(song, scale, 0)
    print(song:title(), punched:count(), #missed)
    window_open(punched, inputs.instrument)
    return {}
end
```

L'hôte construit un nouveau carton sur la gamme de l'instrument. Une piste hors de cette gamme est écartée. Le titre est vide. Les événements de tempo, les événements de mesure et les paroles restent sur la valeur midi. Les temps des trous incluent déjà le tempo, donc les durées du carton sont l'exécution. Une valeur holes vide n'ouvre aucune fenêtre. Un nom d'instrument vide échoue avec `no instrument selected`.

L'appel ne renvoie rien. Dans le studio, l'hôte montre une fenêtre. Enregistrer cette fenêtre est l'enregistrement du studio : aucun appel de script n'écrit un chemin `.book`. Dans l'éditeur autonome, l'hôte garde le carton et la console dit qu'aucune fenêtre n'est attachée.

Vous pouvez aussi renvoyer `punched` sur une sortie `holes`. Le bloc d'ouverture de carton accepte des trous et ouvre le carton depuis le graphe. [Créer des valeurs](../reference/creation.md) est la liste des appels qui produisent une valeur midi, une liste de trous ou un carton.

## Paroles d'un fichier KAR

La section ci-dessus construit des trous. Les paroles sont un passage à part, et elles restent dans un fichier MIDI. Les paroles KAR sont un événement par syllabe ou en-tête. Un en-tête commence par `@`. `@T` est le titre. `@K` marque un fichier karaoké. Laissez ces lignes telles quelles quand vous traduisez les paroles. Dans cette boîte, `file` est le chemin source et `out` le chemin de destination, un port texte.

```lua
function run(inputs)
    local song = midi_read(inputs.file)
    local lines = {}
    for i, line in ipairs(song:lyrics()) do
        if line.text:sub(1, 1) == "@" then
            lines[i] = line.text
        else
            lines[i] = line.text:upper()
        end
    end
    midi_write(midi_lyrics(song, lines), inputs.out)
    return {}
end
```

`midi_lyrics` renvoie un nouveau fichier. Une chaîne que vous renvoyez inchangée garde les octets d'origine. Une chaîne que vous changez est écrite en UTF-8. `midi_write` remplace le chemin. Les notes restent. `song:lyrics()` est le tableau que `midi_lyrics` remplace, l'indice 1 en premier.
