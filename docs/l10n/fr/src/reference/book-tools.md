# Outils du carton

La fenêtre Outils Lua édite `tools/*.lua` dans le dépôt d'instruments. Cette page est ce contrat. Un script de carton reste dans `scripts/*.lua` et utilise toujours `run(book, parameters)`. Une boîte de script ne reçoit pas ces rappels.

Les fonctions et méthodes de [Fonctions](functions.md) et d'[Objets](objects.md) restent disponibles. Cette page est ce qu'un outil de canevas ajoute.

## Entrée

Le moteur charge le morceau une fois et garde cet état tant que l'outil est l'outil courant du canevas. Les locales survivent d'un événement au suivant.

| Fonction | Requis | Résultat |
|---|---|---|
| [`title`](#title) | non | Titre. Absent ou vide : le nom du fichier sans `.lua`. |
| [`activated`](#activated) | non | Appelé quand l'outil devient courant. |
| [`unactivated`](#unactivated) | non | Appelé quand un autre outil est choisi. |
| [`mouse_moved`](#mouse_moved) | non | Le pointeur a bougé. |
| [`mouse_pressed`](#mouse_pressed) | non | Bouton enfoncé. |
| [`mouse_dragged`](#mouse_dragged) | non | Le pointeur a bougé, bouton enfoncé. |
| [`mouse_released`](#mouse_released) | non | Bouton relâché. Un outil poinçon modifie en général ici. |
| [`key_typed`](#key_typed) | non | Une touche. `event.key` est le caractère. |
| [`paint`](#paint) | non | Formes de surimpression pour cette image. |

## `title`

```lua
function title()
    return "Punch"
end
```

Facultatif. La chaîne est le titre de l'outil ouvert.

## Événement de pointeur

`mouse_moved`, `mouse_pressed`, `mouse_dragged` et `mouse_released` reçoivent une table.

| Champ | Sens |
|---|---|
| `x_mm` | Pointeur le long du carton, en millimètres. |
| `y_mm` | Pointeur en travers du carton, en millimètres. |
| `track` | Piste sous le pointeur. La piste 0 est la première. `nil` hors des pistes. |
| `start_us` | Temps à `x_mm`, en microsecondes. |
| `button` | `"left"`, `"right"`, `"middle"`, ou `nil` pendant un déplacement. |
| `shift`, `ctrl`, `alt` | `true` ou `false`. |

## `key_typed`

```lua
function key_typed(event)
    if event.key == "+" then
        size_mm = size_mm + 1
    end
end
```

`event.key` est le caractère tapé. Plus et moins sont `"+"` et `"-"`.

## Clés de retour

Un rappel peut renvoyer une table avec au plus une clé d'édition.

| Clé | Effet |
|---|---|
| `add_and_merge` | Tableau de trous, ou une valeur holes. Poinçonne et fusionne les chevauchements. Un annuler. |
| `cut` | Tableau de trous, ou une valeur holes. Remplit ces plages. Un annuler. |
| `replace_holes` | Remplace chaque trou. Un annuler. |
| `replace_selection` | Remplace la sélection. Un annuler. |
| `select` | Sélectionne les trous déjà présents qui correspondent. |
| `status` | Ligne d'état. Peut accompagner une édition. |

Pas de table, ou une table vide, laisse le carton inchangé.

## `paint`

```lua
function paint()
    return {
        { kind = "hole", track = 0, start_us = 0, length_us = 50000, label = "5 mm" },
    }
end
```

Renvoie un tableau. Une surimpression `hole` demande `track`, `start_us` et `length_us`. Une surimpression `label` demande `kind = "label"`, `x_mm`, `y_mm` et `text`. Une surimpression `line` demande `x1_mm`, `y1_mm`, `x2_mm` et `y2_mm`. Une surimpression `rect` demande `x_mm`, `y_mm`, `w_mm` et `h_mm`. Une surimpression `circle` demande `x_mm`, `y_mm` et `r_mm`. Les millimètres suivent le carton : `x` le long de la bande, `y` en travers. Le canevas dessine le contour. L'outil ne reçoit pas de contexte graphique.

## Noms posés pendant un rappel

| Nom | Valeur |
|---|---|
| `book` | Le carton ouvert. |
| `selection` | Tableau des trous sélectionnés. |
| `instrument` | Nom d'instrument, ou `nil`. |

## Temps

Un rappel qui dure plus de 50 millisecondes est arrêté. Le carton reste inchangé.

## Exemple

Le fichier `data/repository/tools/Punch.lua` est un poinçon. Le clic gauche poinçonne. Le clic droit rebouche. Plus et moins changent la largeur.
