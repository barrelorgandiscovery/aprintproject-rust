# Ports et exécution

Une boîte de script apprend ses broches depuis `ports()`. L'éditeur de modèle n'invente pas de broches pour un script. La console du carton n'utilise pas `ports()`. Ses champs viennent de `parameters()`, documenté dans [Console du carton](book-console.md).

## `ports`

```lua
function ports()
    return {
        {
            name = "file",
            direction = "in",
            type = "file",
            optional = false,
            label = "Book file",
        },
        {
            name = "book",
            direction = "out",
            type = "book",
            optional = false,
        },
    }
end
```

| Champ | Requis | Valeurs |
|---|---|---|
| `name` | oui | Clé d'entrée et clé de sortie. |
| `direction` | oui | `in` ou `out`. Tout le reste est `unknown port direction`. |
| `type` | oui | Un [type de port](types.md). Un type inconnu est `unknown port type on {name}`. |
| `optional` | non | Une entrée est requise par défaut. Une sortie est facultative par défaut. |
| `label` | non | Légende de la broche. Par défaut, `name`. |

La valeur renvoyée est un tableau Lua. Le premier port a l'indice 1.

`ports()` s'exécute dans son propre état Lua, avant `run`. Il peut appeler les fonctions de l'hôte. Il ne devrait en général pas. Un échec ici signifie que la boîte ne s'exécute pas.

## `label`

```lua
function label()
    return "Read book"
end
```

Facultatif. La chaîne est le titre de la boîte. Absent, vide, ou un échec laisse le titre « Boîte de script ». `label` s'exécute dans son propre état.

## `run`

```lua
function run(inputs)
    local book = book_read(inputs.file)
    return { book = book }
end
```

`inputs` est une table. Chaque entrée connectée qui porte une valeur est `inputs[name]`. Utilisez `inputs["in"]` quand le nom est un mot-clé Lua ou que vous préférez les crochets. Une clé absente est `nil`.

La valeur renvoyée est une table du nom de sortie vers la valeur. Les noms qui ne sont pas des sorties sont ignorés. Une sortie facultative peut être absente ou `nil`. Une sortie requise absente échoue avec `output {name} was not returned`.

Une boîte sans sortie peut ne rien renvoyer, ou renvoyer une table. Une boîte qui a des sorties doit renvoyer une table. Sinon l'erreur est `run must return a table of output names`.

Un état neuf est construit pour `run`. Les globales assignées dans `ports()` ne sont pas visibles. `inputs` est la seule table que le moteur remplit avant le corps de votre fonction, à part les [fonctions](functions.md).

## Ordre

Le graphe exécute une boîte après les boîtes qui l'alimentent. Un script avec des entrées et sans sortie est un puits : le graphe l'exécute pour les appels `print` et `window_open`. Un script vers lequel rien ne mène, et qui ne mène nulle part, est sauté. Ce saut n'est pas une erreur.

## Erreurs que la boîte montre

| Situation | Message |
|---|---|
| Source vide | `the script is empty` |
| Pas de `ports` | `the script does not define ports()` |
| Pas de `run` | `the script does not define run()` |
| Erreur Lua | Le message Lua, y compris le nom de script `script` |

La source tapée reste dans le dialogue. Appliquer est ce qui l'écrit sur la boîte. Jouer une boîte dont `ports()` échoue ne démarre pas le graphe : la console dit que l'étape n'est pas configurée, et la phrase des ports reste sur le dialogue. Un échec dans `run`, et les messages qu'un appel peut lever, sont dans [Erreurs](../tutorial/errors.md).
