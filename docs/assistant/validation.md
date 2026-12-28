# Validation de l’assistant

Studio `--mcp`, fournisseur Cursor. Les commandes passent par le catalogue. Les prompts passent par le même trio `query` / `command` / `view` que l’assistant.

## Commandes

| Contrôle | Résultat | Détail |
|---|---|---|
| `catalog` | ok | ok |
| `book.open name=52 Limonaire` | ok | {"active": 2, "books": [{"active": false, "dirty": false, "index": 0, "path": null, "title": "Bach, Ich ruf zu dir BWV 639 (best, -1, repli)"}, {"active": false, "dirty": true, "in |
| `query book` | ok | instrument=52 Limonaire Fournier holes=971 |
| `query checks` | ok | issues=202 |
| `view.score` | ok | shown |
| `instrument.select` | ok | {"books": [{"instrument": "", "name": "52-surprise-fox.book", "path": "/home/use/aprintproject-rust/data/52-surprise-fox.book"}, {"instrument": "112 Gavioli Pre |
| `query capabilities` | ok | uncovered=0 |
| `guide.highlight` | ok | Create tool |

## Prompts

| Id | Résultat | Outils | Réponse |
|---|---|---|---|
| `open-52` | ok | command | Le fichier book de 52 Limonaire est ouvert : « Bach, Ich ruf zu dir BWV 639 (best, -1, repli) ». |
| `describe-book` | ok | — | Le carton ouvert est « Bach, Ich ruf zu dir BWV 639 (best, -1, repli) ».  - Instrument : 52 Limonaire Fournier - Pistes : 52 - Trous : 971 - Durée : 119,361 s (environ 1 min 59 s)  Rien n’a été modifié. |
| `checks` | ok | query, query, query | Le premier problème est sur la piste 7 : type OverlappingHole (trou 55).  Les problèmes listés sont des chevauchements de trous (OverlappingHole), notamment les trous 55, 56, 60, 61, 74, 75, 101, 102, 107, 108, 120, 121, |
| `score` | ok | command | La partition est affichée sous le carton. Les trous n’ont pas été modifiés. |
| `capabilities` | échec | command, query, query, query, query, query, query, query, query, query, query, query, query, query, view, query, query, query, query, query, query, query, query, query, query, query, query, query, query, query, query, view, query, query, query, view, query, query, query, query, query, query, query, query, query, query, query, command, query | too many tool steps |
| `guide` | ok | command | L’outil Create tool est mis en surbrillance. Le carton n’a pas été modifié de mon côté.  Pour dessiner un trou vous-même : activez l’outil Create, placez le pointeur sur la piste voulue, puis glissez le long de cette pis |

