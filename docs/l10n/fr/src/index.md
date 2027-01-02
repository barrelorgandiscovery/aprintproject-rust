# Scripts APrint

Les scripts sont en Lua 5.4. Le même moteur sert trois endroits.

| Endroit | Rôle du script | État |
|---|---|---|
| Boîte de script de l'éditeur de modèle | Une boîte du graphe. `ports()` nomme les broches. `run(inputs)` renvoie les sorties. | Branché dans le moteur. Le tutoriel s'en sert. |
| Console du carton | Un fichier `scripts/*.lua` dans le dépôt d'instruments. `run(book, parameters)` modifie le carton ouvert ou en ouvre un autre. | Le studio l'exécute depuis la fenêtre Scripts. |
| Outil de canevas | Un fichier `tools/*.lua`. Les rappels de pointeur et de touches modifient le carton tant que l'outil est courant. | Le studio le charge depuis Outils Lua. |

Commencez par [Lua](tutorial/lua.md), puis [Où un script s'exécute](tutorial/where.md), puis [Une boîte de script](tutorial/script-box.md). Quand un appel échoue, le message et ce qu'il change sont dans [Erreurs](tutorial/errors.md).

La référence est rangée selon ce que vous appelez et ce que vous tenez :

- [Fonctions](reference/functions.md) : les noms globaux, y compris les constructeurs `hole` et `holes`.
- [Objets](reference/objects.md) : les valeurs que ces fonctions renvoient, et les méthodes de chacune.
- [Créer des valeurs](reference/creation.md) : quel appel produit un trou, une liste de trous, un carton, une gamme ou un fichier MIDI.
- [Console du carton](reference/book-console.md) : le point d'entrée d'une transformation, et les méthodes qu'elle ajoutera.
- [Outils du carton](reference/book-tools.md) : le point d'entrée d'un outil de canevas.

La recherche couvre le tutoriel et la référence. Un titre est le nom Lua, donc une recherche de `book_read` ou de `track` ouvre cette entrée.

Le français est la version de référence de ce guide. L'anglais, l'allemand et le néerlandais suivent.
