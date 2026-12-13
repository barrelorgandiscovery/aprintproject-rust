# Transformer un carton

Une transformation lit des trous et en écrit d'autres. Une boîte de script peut les lire avec `book:holes()` et peut construire une nouvelle liste. Écrire cette liste sur le carton ouvert est la console du carton : les clés de retour ci-dessous ne sont pas appliquées par une boîte de script.

## Ce qu'une boîte de script peut faire maintenant

Construire une nouvelle liste à partir de nombres que vous avez déjà, puis la transmettre. Cette boîte transforme un compte et un écart en une rangée de trous sur la piste 0. Elle ne regarde pas un carton existant.

```lua
function label()
    return "Row of holes"
end

function ports()
    return {
        { name = "count", direction = "in", type = "integer", optional = false },
        { name = "gap_us", direction = "in", type = "integer", optional = false },
        { name = "out", direction = "out", type = "holes", optional = false },
    }
end

function run(inputs)
    local made = {}
    for i = 1, inputs.count do
        local start = (i - 1) * inputs.gap_us
        made[i] = hole(0, start, math.floor(inputs.gap_us / 2))
    end
    return { out = holes(made) }
end
```

`math` est disponible. `math.floor` tronque vers moins l'infini, ce qui, pour ces longueurs positives, est l'entier voulu.

Compter un carton existant est l'autre moitié de ce qui marche aujourd'hui. Voir [Lire un carton](read-a-book.md). `book_holes` ne livre pas les trous à `ipairs`.

## Ce que le panneau Scripts exécute

Un script de carton est un fichier tel que `scripts/Shift holes.lua`. Le panneau passe le carton ouvert et les champs de paramètres. Le script renvoie `replace_holes`. La session applique cette liste comme un seul annuler. Les événements, le titre et les métadonnées restent.

Ce fichier est la transformation de décalage. Vérifier le compile et nomme la ligne quand Lua le refuse. Exécuter l'applique. Le moteur accepte le retour, comme [Erreurs](errors.md) le décrit.

```lua
function title()
    return "Shift holes"
end

function parameters()
    return {
        { name = "shift_us", label = "Shift", type = "integer", default = 1000000 },
    }
end

function run(book, parameters)
    local shifted = {}
    for _, note in ipairs(book:holes()) do
        shifted[#shifted + 1] = hole(
            note:track(),
            note:start() + parameters.shift_us,
            note:length()
        )
    end
    return { replace_holes = shifted }
end
```

`book:holes()` est un tableau Lua ordonné par piste, puis par début. Chaque élément est un trou, donc `:track()`, `:start()` et `:length()` sont les méthodes de cette valeur. Le nouveau trou est une nouvelle valeur. L'ancien est inchangé.

Deux autres formes appartiennent à la même console :

- `return { replace_selection = shifted }` remplace les trous qui étaient sélectionnés au début de l'exécution. `selection` est cette liste. Une sélection vide est une erreur et le carton reste tel quel.
- `window_open(holes(shifted), instrument)` ouvre un nouveau carton et laisse la fenêtre courante inchangée. `instrument` est le nom lié à la fenêtre.

Un script qui échoue ne s'applique pas. Les règles de retour complètes, les types de paramètres et `holes_merge` sont dans la [référence de la console du carton](../reference/book-console.md).

La fusion, écrite de la même façon :

```lua
function title()
    return "Merge overlaps"
end

function run(book)
    return { replace_holes = holes_merge(book:holes()) }
end
```

Sur chaque piste, les trous qui se chevauchent ou se touchent deviennent un trou du début le plus tôt à la fin la plus tardive. `holes_merge` renvoie la liste. Il n'édite pas le carton. La renvoyer comme `replace_holes` est l'édition.
