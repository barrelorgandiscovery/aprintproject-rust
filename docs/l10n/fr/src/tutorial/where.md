# Où un script s'exécute

Un script ne voit pas la fenêtre. Il voit un état Lua neuf, les fonctions de la [référence](../reference/functions.md), et les valeurs que vous passez. `print` pendant `run` est la console d'exécution de l'éditeur de modèle : une ligne par appel, les arguments joints par une tabulation.

Deux points d'entrée partagent cet état.

## Éditeur de modèle

Double-cliquez une boîte de script. La source est le fichier que vous éditez dans cette boîte. Elle est stockée dans le graphe `.model`, pas dans le dépôt d'instruments.

Le moteur appelle trois fonctions, chacune dans un état neuf. Une globale posée dans un appel a disparu au suivant.

| Fonction | Quand |
|---|---|
| `label()` | Le titre de la boîte. Facultatif. Vide devient « Boîte de script ». |
| `ports()` | Les broches. Requis avant que la boîte puisse s'exécuter. |
| `run(inputs)` | Le graphe exécute la boîte. `inputs` est une table des noms d'entrée connectés. |

`print` pendant `label` ou `ports` est écarté. `print` pendant `run` est conservé.

## Console du carton

La fenêtre du carton éditera des fichiers dans `scripts/`, à côté des paquets d'instruments. Le nom du fichier, sans `.lua`, est le nom dans la liste. Le moteur appelle `title()`, `parameters()` et `run(book, parameters)`.

Le panneau n'est pas encore dans la fenêtre du studio. Le contrat est la [référence de la console du carton](../reference/book-console.md). Une boîte de script ne reçoit pas `book`, `parameters`, `selection` ni `instrument` comme globales.

## Ce que les deux peuvent appeler

Chaque fonction de [Fonctions](../reference/functions.md) est enregistrée pour une boîte de script et pour un script de carton. Les objets que ces fonctions renvoient sont en lecture seule. Un script construit une nouvelle liste de trous. Il ne modifie pas un trou qu'on lui a donné.
