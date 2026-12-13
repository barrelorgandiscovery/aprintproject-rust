# Créer des trous

Un trou est trois entiers. La piste est l'indice du noyau : `0` est la première piste. L'info-bulle de la fenêtre du carton montre cette piste comme 1. Le début et la longueur sont en microsecondes. Une longueur de `1000000` est une seconde.

```lua
local note = hole(0, 0, 500000)
print(note:track(), note:start(), note:length())
```

`hole` renvoie un trou. `holes` rassemble un tableau de trous en une valeur holes que le graphe peut porter. Le tableau commence à l'indice 1. Un élément qui n'est pas une valeur trou est une erreur.

```lua
function label()
    return "Four notes"
end

function ports()
    return {
        { name = "instrument", direction = "in", type = "text", optional = false },
        { name = "out", direction = "out", type = "holes", optional = false },
    }
end

function run(inputs)
    local made = {}
    for i = 1, 4 do
        local start = (i - 1) * 500000
        made[i] = hole(0, start, 400000)
    end
    local notes = holes(made)
    print("built", notes:count())
    window_open(notes, inputs.instrument)
    return { out = notes }
end
```

`window_open` demande à l'hôte de montrer un carton sur cet instrument. Le studio ouvre une fenêtre. Un éditeur autonome garde le carton et la console dit qu'aucune fenêtre n'est attachée. Le nouveau carton utilise la gamme de l'instrument. Les trous dont la piste est hors de cette gamme sont écartés. Les événements et le titre ne sont pas copiés, parce que la valeur passée n'est que des trous.

Un nom d'instrument vide échoue avec `no instrument selected`. Un nom inconnu échoue avec `instrument {name} not found`. Une valeur holes vide n'ouvre aucune fenêtre.

Vous pouvez aussi passer un carton à `window_open`. L'hôte construit tout de même un nouveau carton à partir des trous de celui-ci et de la gamme de l'instrument nommé.

```lua
window_open(book_read(inputs.file), inputs.instrument)
```

Une sortie renvoyée de type `holes` accepte la valeur holes ou un tableau de valeurs trou :

```lua
return { out = { hole(0, 0, 1000), hole(1, 0, 1000) } }
```

Il n'y a pas de `Book.new` ni de `Scale.new`. [Créer des valeurs](../reference/creation.md) liste les seuls appels qui produisent chaque objet. Un trou reçu est en lecture seule : construisez-en un autre avec `hole` quand le début ou la longueur doit différer.
