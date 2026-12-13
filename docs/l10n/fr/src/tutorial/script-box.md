# Une boîte de script

C'est la plus petite boîte qui s'exécute. Remplir le modèle dans le dialogue de script insère un proche parent de celle-ci.

```lua
function label()
    return "Script Box"
end

function ports()
    return {
        { name = "in", direction = "in", type = "book", optional = false },
        { name = "out", direction = "out", type = "holes", optional = true },
    }
end

function run(inputs)
    print("holes", inputs["in"]:hole_count())
    return { out = book_holes(inputs["in"]) }
end
```

`ports()` renvoie un tableau Lua. Le premier port a l'indice 1. Une table écrite `{ file = { ... }, book = { ... } }` ne produit aucun port, parce que ces clés sont des noms, pas `1` et `2`.

Chaque table de port a :

| Champ | Sens |
|---|---|
| `name` | La clé dans `inputs`, et la clé que vous renvoyez. Requis. |
| `direction` | `"in"` ou `"out"`. |
| `type` | L'un des [types de port](../reference/types.md). |
| `optional` | Faux par défaut sur une entrée, vrai par défaut sur une sortie. |
| `label` | Texte dessiné sur la broche. Par défaut, `name`. |

Appliquer écrit la source sur la boîte et reconstruit les broches. Un script qui ne se charge pas, ou dont `ports()` échoue, ne s'exécute pas. Le dialogue garde le texte et montre l'erreur.

`run` ne reçoit que les entrées connectées et porteuses d'une valeur. Une entrée absente est `nil`. Testez-la avant d'appeler une méthode :

```lua
function run(inputs)
    if inputs["in"] == nil then
        print("no book")
        return {}
    end
    return { out = book_holes(inputs["in"]) }
end
```

Renvoyez une table du nom de sortie vers la valeur. Une sortie facultative peut être omise. Une sortie requise absente fait échouer la boîte. Une boîte sans sortie peut ne rien renvoyer.

Les méthodes prennent un deux-points. `inputs["in"]:hole_count()` est la méthode du carton. `inputs["in"].hole_count()` ne l'est pas.

Ce qu'un échec fait au graphe, et les messages qu'un appel peut lever, sont dans [Erreurs](errors.md).
