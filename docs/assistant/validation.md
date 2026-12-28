# Validation de l’assistant

Studio `--mcp`, fournisseur Cursor. Les commandes passent par le catalogue. Les prompts passent par le même trio `query` / `command` / `view` que l’assistant.

## Commandes

| Contrôle | Résultat | Détail |
|---|---|---|
| `catalog` | ok | ok |
| `book.open name=52 Limonaire` | ok | {"active": 5, "books": [{"active": false, "dirty": false, "index": 0, "path": null, "title": "Pachelbel, Canon in D (contour, -2)"}, {"active": false, "dirty": false, "index": 1, " |
| `query book` | ok | instrument=52 Limonaire Fournier holes=142 |
| `query checks` | ok | issues=22 |
| `view.score` | ok | shown |
| `instrument.select` | ok | {"books": [{"instrument": "", "name": "52-surprise-fox.book", "path": "/home/use/aprintproject-rust/data/52-surprise-fox.book"}, {"instrument": "112 Gavioli Pre |
| `query capabilities` | ok | uncovered=0 |
| `guide.highlight` | ok | Create tool |

## Prompts

| Id | Résultat | Outils | Réponse |
|---|---|---|---|
| `open-52` | échec | book.open, command, command, command, query, 52 Limonaire, query, command, query, query, command, command, query, query, command | too many tool steps |
| `describe-book` | ok | — | Le carton ouvert est **Bach, Ich ruf zu dir BWV 639 (best, -1, repli)**.  - Instrument : **52 Limonaire Fournier** - Pistes : **52** - Trous : **971** - Durée : **119,361 s** (1 min 59,361 s)  Rien n’a été modifié. |
| `checks` | échec | query, query, view, query, query, query, query, query, query, query, query, query, query, query, query, query, query, query, query, query, query, query, view, query, query, query, query, query, query, query, query, query, query, query, view, query, query, query, query | too many tool steps |
| `score` | ok | query, query, view, view, query, query, query, query, query, command, command, command, query | La partition est affichée sous le carton : la couche des hauteurs est visible. Les trous n’ont pas été modifiés (971 trous). |
| `capabilities` | échec | query, query, query, query, query, query, query, query, query, query, command, command, command, query, query, command, command, command, query, query, command, query, view | too many tool steps |
| `guide` | ok | query, command, command, view, command, command, command, query, command, command, command, query, query, view, view, command, command | L’outil **Créer** est mis en évidence. Le carton n’a pas été modifié.  Pour dessiner un trou vous-même, glissez sur une piste : le début du glisser fixe le départ du trou, et la longueur du glisser fixe sa durée. |

