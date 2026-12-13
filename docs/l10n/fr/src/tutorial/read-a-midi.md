# Lire un fichier MIDI ou KAR

`.mid`, `.midi` et `.kar` sont une seule sorte de fichier. Un fichier KAR est un fichier MIDI dont les paroles sont des événements texte, calés sur les notes. `midi_read` renvoie une valeur [midi](../reference/objects.md). Le bac à sable n'a pas de bibliothèque `io`.

Cette boîte place les notes sur un instrument et ouvre ce carton. Les notes sans piste sont comptées. Les temps des trous sont déjà en microsecondes.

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

`midi_holes` renvoie les trous, puis les notes qui n'ont rien trouvé. `0` est le décalage en demi-tons. Le canal 9 correspond à la percussion. Tout autre canal correspond à une piste de note. `window_open` copie les trous. Il ne copie pas les événements de tempo. Les temps incluent déjà le tempo du fichier.

Un port fichier peut alimenter le bloc Lecture de fichier MIDI à la place. La sortie Événements de ce bloc est la même valeur midi, paroles comprises. Une boîte de script peut prendre ce port, changer les paroles et transmettre le fichier.

Les paroles KAR sont un événement par syllabe ou en-tête. Un en-tête commence par `@`. `@T` est le titre. `@K` marque un fichier karaoké. Laissez ces lignes telles quelles quand vous traduisez les paroles. Dans cette boîte, `file` est le chemin source et `out` le chemin de destination, un port texte.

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

`midi_lyrics` renvoie un nouveau fichier. Une chaîne que vous renvoyez inchangée garde les octets d'origine. Une chaîne que vous changez est écrite en UTF-8. `midi_write` remplace le chemin. Les notes restent.

`song:notes()` est le tableau derrière `note_count()`. Chaque entrée a `channel`, `key`, `name`, `start`, `length`, `velocity` et `track`. La touche 60 a le nom `C5`. `song:lyrics()` est le tableau que `midi_lyrics` remplace, l'indice 1 en premier.
