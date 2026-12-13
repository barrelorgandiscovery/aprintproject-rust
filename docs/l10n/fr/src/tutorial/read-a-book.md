# Lire un carton

`book_read` charge un fichier `.book`. `book_active` est le carton ouvert dans le studio, quand il y en a un. Les deux renvoient un [carton](../reference/objects.md). Le carton retient son titre et le nombre de trous. La copie des trous est une valeur distincte, celle de `book_holes`.

```lua
function label()
    return "Count holes"
end

function ports()
    return {
        { name = "file", direction = "in", type = "file", optional = false },
        { name = "count", direction = "out", type = "integer", optional = false },
    }
end

function run(inputs)
    local book = book_read(inputs.file)
    local notes = book_holes(book)
    print(book:title(), notes:count())
    return { count = book:hole_count() }
end
```

`book:hole_count()` et `book_holes(book):count()` sont le même nombre. `notes` est une valeur holes. Cette valeur a `count()` et rien d'autre. Il n'y a ni indice ni boucle dessus.

`book:holes()` est le tableau. L'indice 1 est le premier, et chaque élément a `track()`, `start()` et `length()`. Une boîte de script peut l'appeler. Le panneau Scripts réécrit les trous quand `run` renvoie `replace_holes`. Les règles de retour sont dans la [console du carton](../reference/book-console.md).

Un port fichier arrive comme un chemin, une chaîne. `book_read` est le moyen de l'ouvrir. Le bac à sable n'a pas de bibliothèque `io`.

```lua
function run(inputs)
    local book = book_active()
    print("studio book", book:title())
    return {}
end
```

`book_active()` lève `no active book` quand le studio n'en a pas. Dans l'éditeur de modèle autonome, c'est le cas habituel. Utilisez `book_read`, ou une entrée carton, là. Attraper cette erreur, et les autres messages qu'un appel peut lever, est dans [Erreurs](errors.md).

Un nom de gamme est une chaîne venant de `repository_scales()`. La valeur gamme est `repository_scale(name)` ou `repository_instrument_scale(name)`.

```lua
function run(inputs)
    for index, name in ipairs(repository_instruments()) do
        local scale = repository_instrument_scale(name)
        print(index, name, scale:name(), scale:track_count())
    end
    return {}
end
```

`ipairs` commence à 1. `repository_scales()` et `repository_instruments()` sont des tableaux dans cet ordre. `scale_name(scale)` est le même texte que `scale:name()`.
