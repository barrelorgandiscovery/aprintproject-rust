# Console du carton

Le panneau Scripts exécute `scripts/*.lua` depuis le dépôt d'instruments. Cette page est ce contrat. `book:holes()`, `book:scale()`, les méthodes de gamme et `holes_merge` sont enregistrés, donc une boîte de script peut les appeler. `title()`, `parameters()`, `selection`, `instrument` et les clés de retour `replace_holes` et `replace_selection` appartiennent à cette console. Une boîte de script ne les reçoit pas. Le tutoriel [Transformer un carton](../tutorial/transform.md) montre une boîte que vous pouvez exécuter maintenant et le fichier que la console exécutera.

Les fonctions et méthodes de [Fonctions](functions.md) et d'[Objets](objects.md) restent disponibles. Cette page est ce que la console ajoute.

## Entrée

Un état neuf est construit pour `title()`, pour `parameters()`, et de nouveau pour `run()`.

| Fonction | Requis | Résultat |
|---|---|---|
| [`title`](#title) | non | Titre. Absent ou vide, le nom de fichier sans `.lua` est utilisé. |
| [`parameters`](#parameters) | non | Tableau de tables de paramètres. Absent signifie aucun champ. |
| `run(book, parameters)` | oui | Une table de résultat, ou rien quand le script ne fait qu'imprimer ou n'appelle que `window_open`. |

## `title`

```lua
function title()
    return "Shift holes"
end
```

Facultatif. La chaîne est le titre du script ouvert. Une fonction absente, ou une chaîne vide, utilise le nom de fichier sans `.lua`.

## `parameters`

```lua
function parameters()
    return {
        { name = "shift_us", label = "Shift", type = "integer", default = 1000000 },
    }
end
```

Facultatif. Renvoie les champs que le panneau montre. Une fonction absente signifie que le panneau ne montre aucun champ. La valeur renvoyée est un tableau Lua. L'indice 1 est le premier champ. Une table de clés nommées ne produit aucun champ.

`run` est toujours appelé comme `run(book, parameters)`. Une fonction écrite `function run(book)` s'exécute tout de même. `parameters` est une table vide quand le script n'en déclare pas.

### Table de paramètre

| Champ | Sens |
|---|---|
| `name` | Clé dans la table `parameters`. |
| `type` | `integer`, `decimal`, `text`, `bool` ou `instrument`. |
| `default` | Valeur de départ. |
| `label` | Légende du champ. Par défaut, `name`. |

`parameters()` renvoie un tableau Lua. L'indice 1 est le premier champ.

`instrument` est un nom choisi dans le dépôt. Un défaut inconnu est montré vide. Exécuter avec ce champ encore vide échoue avant `run`.

Quand les champs déclarés changent, le premier Exécuter les reconstruit et ne touche pas le carton. L'Exécuter suivant utilise les champs.

## Noms posés pour `run`

| Nom | Valeur |
|---|---|
| `book` | Le carton ouvert. La même valeur que le premier argument. |
| `parameters` | Les valeurs des champs. La même table que le second argument. |
| `selection` | Tableau Lua des trous sélectionnés, ordonnés par piste, puis début. Vide quand rien n'est sélectionné. |
| `instrument` | Le nom d'instrument lié à cette fenêtre, ou `nil`. |

Une boîte de script ne voit ni `selection` ni `instrument`.

## Méthodes sur le carton et la gamme

Elles sont sur les emballages d'[Objets](objects.md). Elles ne font que lire. Une boîte de script peut les appeler.

### `holes`

```lua
book:holes()
```

Renvoie un tableau Lua de valeurs trou, l'indice 1 en premier, ordonné par piste, puis début, puis id. C'est la liste qu'une transformation parcourt avec `ipairs`. Ce n'est pas la valeur holes de `book_holes`, qui n'a que `count()`.

### `scale`

```lua
book:scale()
```

Renvoie la gamme du carton. Les méthodes de gamme déjà branchées, et les deux ci-dessous, s'y appliquent.

### `track`

```lua
scale:track(index)
```

`index` est l'indice de piste du noyau, à partir de 0. Renvoie une table.

| Champ | Valeur |
|---|---|
| `kind` | `silent`, `note`, `percussion`, `register_start` ou `register_reset` |
| `midi` | Numéro MIDI, ou `nil` quand la piste n'en a pas |
| `group` | Groupe de jeu, ou `nil` |
| `stop` | Jeu, ou `nil` |

Un indice hors de la gamme fait échouer l'appel.

### `mm_to_time`

```lua
scale:mm_to_time(mm)
```

`mm` est un nombre de millimètres. Renvoie des microsecondes, un entier. La conversion tronque vers zéro.

### `time_to_mm`

```lua
scale:time_to_mm(us)
```

`us` est des microsecondes. Renvoie des millimètres.

`note:track()`, `note:start()` et `note:length()` sont les méthodes de trou déjà branchées. `book:holes()` est ce qui les rend accessibles pour les trous qui existent déjà.

## `holes_merge`

```lua
holes_merge(book:holes())
```

Accepte une valeur holes ou un tableau Lua de trous. Renvoie une valeur holes. Sur chaque piste, les trous qui se chevauchent ou se touchent deviennent un trou du début le plus tôt à la fin la plus tardive. Les autres pistes restent séparées. Le carton ouvert est inchangé jusqu'à ce que le script renvoie cette valeur comme `replace_holes`.

## Clés de retour

La table a au plus une de ces clés. Une seconde clé est une erreur. Pas de table, ou une table vide, laisse le carton inchangé. `print` est conservé dans les deux cas.

## `replace_holes`

Un tableau Lua de trous, ou une valeur holes. Remplace chaque trou. Les événements, le titre et les métadonnées restent. La sélection est vidée. Un pas d'annuler.

## `replace_selection`

Un tableau Lua de trous, ou une valeur holes. Retire les trous sélectionnés au début de l'exécution et ajoute ceux-ci. Les autres trous restent. Les nouveaux trous deviennent la sélection. Un pas d'annuler. Une sélection vide est une erreur et le carton reste inchangé.

Chaque trou est vérifié avant toute édition. Une piste hors de la gamme du carton, ou une longueur inférieure à 1 microseconde, rejette le résultat entier. Le début peut être négatif.

`window_open(holes, instrument)` demande toujours un nouveau carton. La fenêtre qui a exécuté le script reste telle quelle, sauf si le script a aussi renvoyé un remplacement. Une exécution échouée écarte les appels `window_open` faits pendant cette exécution. Les messages, et ce qu'une boîte de script fait du même échec, sont dans [Erreurs](../tutorial/errors.md).

## Fichiers

`scripts/*.lua` dans le dépôt qui tient les paquets d'instruments. Enregistrer crée le dossier. Le nom est le radical du fichier : lettres, chiffres, espaces et traits d'union. Un nom qui sort de `scripts/` est refusé.

Les règles produit du panneau, du pas d'annuler et des trois fichiers d'exemple sont dans `specs/07-book-scripts.md`.
