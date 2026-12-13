# Lua

Les scripts d'APrint sont en Lua 5.4. Cette page est le langage : ce qu'il est, où les logiciels professionnels s'en servent, pourquoi le studio l'embarque, et en quoi il diffère de JavaScript. Lire un carton ou un fichier MIDI commence à [Où un script s'exécute](where.md).

## Un langage pour un hôte

Lua est un petit langage fait pour vivre dans un autre programme. Cet autre programme est l'hôte. L'hôte crée un état Lua, enregistre les fonctions que le script peut appeler, exécute le script, puis jette l'état. APrint est cet hôte. Le script ne lance pas le studio, et il ne voit pas la fenêtre.

Le langage a été écrit en 1993 à PUC-Rio par Roberto Ierusalimschy, Luiz Henrique de Figueiredo et Waldemar Celes. Le nom est le mot portugais pour lune. L'implémentation est une bibliothèque C. Ce studio embarque Lua 5.4.

Un script ici est un seul morceau de texte. Le moteur appelle `label`, `ports` ou `run`, chacun dans un état neuf. Un nom rangé dans une globale a disparu à l'appel suivant.

## Dans les logiciels professionnels

Lua est la partie qu'une personne peut changer sans reconstruire le produit. Le produit reste en C, en C++, en Rust, ou dans un autre langage système. Le script décrit une règle, un écran, un filtre ou un niveau. L'hôte garde les fichiers, les appareils et la fenêtre.

| Domaine | Ce que Lua y fait |
|---|---|
| Jeux | Les extensions de World of Warcraft, Factorio et Garry's Mod s'adressent à un hôte Lua. Roblox utilise Luau, un dialecte de Lua. |
| Serveurs et réseaux | Redis exécute des scripts côté serveur en Lua. nginx fait de même par OpenResty. Les passerelles Kong et Apache APISIX sont bâties dessus. Le moteur de scripts de Nmap est Lua. HAProxy exécute des actions Lua. |
| Applications | Adobe Lightroom, les dissecteurs de Wireshark, Neovim et les extensions de VLC sont en Lua. |
| Édition | Wikipédia exécute Lua sur MediaWiki (Scribunto). LuaTeX embarque Lua dans TeX. Les filtres Pandoc sont en Lua. |

Ces produits embarquent leur propre Lua, souvent Lua 5.1 ou LuaJIT, et leurs propres fonctions. Un fragment copié de l'un d'eux ne s'exécute pas dans une boîte de script. Ce qui reste commun, c'est la forme du langage : les tables, `local`, et l'appel avec deux-points. La division entière avec `//`, et les entiers comme sorte de nombre, appartiennent à Lua 5.3 et 5.4. Ce studio est en 5.4.

## Pourquoi le studio l'embarque

Les scripts de ce studio sont courts. Ils nomment les broches d'une boîte, lisent un carton ou un fichier MIDI, construisent des trous, et parfois demandent à l'hôte d'ouvrir un carton. Lua est fait pour ce rôle d'invité, et le moteur s'en sert ainsi.

- L'hôte possède le processus. Chacun de `label`, `ports` et `run` reçoit un état neuf, puis l'état est jeté. [Où un script s'exécute](where.md) est ce contrat.
- L'hôte choisit les bibliothèques. Les bibliothèques chargées sont `table`, `string`, `math`, `utf8` et la bibliothèque de base. `io`, `os`, `package` et `debug` restent dehors : un script n'a pas de système de fichiers général et ne peut pas lancer un processus. Les cartons passent par `book_read`. Les fichiers MIDI et KAR passent par `midi_read` et `midi_write`. La liste est le [bac à sable](../reference/sandbox.md).
- Une seule structure, la table, est à la fois la liste et l'enregistrement. `ports()` renvoie un tableau de tables. `run` renvoie une table de noms de sortie. Les listes de trous sont des tableaux qui commencent à 1.
- Une fonction peut renvoyer plusieurs valeurs. `local punched, missed = midi_holes(song, scale, 0)` garde les trous et les notes qui n'ont trouvé aucune piste.
- Un carton, une gamme, un trou et un fichier MIDI sont des valeurs de l'hôte. Le script appelle `book:holes()` et lit le résultat. Il ne réécrit pas la valeur qu'on lui a donnée.
- Un script de carton peut être arrêté. Son `run` pose un crochet d'instructions, et un budget de cinq secondes annule l'appel. Le [bac à sable](../reference/sandbox.md) dit quels appels posent ce crochet.

## À côté de JavaScript

JavaScript est le langage d'une page et de Node. On peut l'embarquer, et l'hôte porte alors un gros moteur et une grosse bibliothèque par défaut. Lua est l'invité plus petit : l'hôte décide quelles bibliothèques existent. Les deux langages sont typés dynamiquement, tous deux traitent les fonctions comme des valeurs, et tous deux récupèrent la mémoire inutilisée. Les lignes ci-dessous sont les différences qui changent un script.

| | Lua | JavaScript |
|---|---|---|
| Premier indice | `1`. `notes[1]` est le premier trou. `for i = 1, 4 do` inclut `4`. | `0`. `notes[0]` est le premier élément. `i < 4` s'arrête avant `4`. |
| Contenant | Une table est le tableau et le dictionnaire. `{ name = "file" }` utilise `=`. | Les tableaux, les objets, `Map` et `Set` sont distincts. `{ name: "file" }` utilise `:`. |
| Absent | `nil`. Un champ manquant est `nil`. | `undefined` pour un champ manquant, `null` pour un vide explicite. |
| Valeurs fausses | `nil` et `false`. Le nombre `0` et `""` passent un `if`. | `undefined`, `null`, `0`, `""`, `NaN` et `false` sont fausses. |
| Égalité | `==` et `~=`. `"1" == 1` est faux. | `===` et `!==` sont la paire usuelle. `==` convertit. |
| Logique | `and`, `or`, `not` | `&&`, `\|\|`, `!` |
| Blocs | `function` … `end`, `then`, `do` | Accolades |
| Commentaire | `--` jusqu'à la fin de la ligne | `//` jusqu'à la fin de la ligne |
| Coller du texte | `..` | `+`, ou une chaîne modèle |
| `//` | Division entière. `7 // 2` vaut `3`. | Un commentaire. Le `7` est toute l'expression. |
| Appel de méthode | `book:holes()` passe le carton comme `self`. `book.holes()` ne le passe pas. | `book.holes()` règle `this` quand on l'appelle ainsi. |
| Retour | Plusieurs valeurs. `local a, b = f()` | Une valeur. Plusieurs résultats sont un tableau ou un objet. |
| Noms | `local n = 1` est local. Un `n = 1` nu est global. | `let` et `const`. Une affectation nue est une erreur en mode strict. |
| Nombres | Les entiers et les flottants sont des nombres. | Un seul type nombre, plus `BigInt`. |
| Modules | Ce moteur ne charge ni `package` ni `require`. Le script est un seul morceau. | `import` / `export`, ou `require`. |
| Attente | Le moteur exécute l'appel jusqu'à ce qu'il revienne. | Les promesses et `async` / `await` sur une boucle d'événements. |
| Échec | `error` et `pcall`. Un appel à l'hôte qui échoue lève un message. | `throw` et `try` / `catch`. |

Sur un port entier, un flottant est une erreur. `1` est un entier. `1.5` n'en est pas un. `math.floor` est disponible. La règle du port est dans [Types de port](../reference/types.md).

Un compte de quatre trous, dans la forme que chaque langage attend. Le moteur exécute le Lua.

```lua
local made = {}
for i = 1, 4 do
    local start = (i - 1) * 500000
    made[i] = hole(0, start, 400000)
end
```

```javascript
const made = [];
for (let i = 0; i < 4; i++) {
    const start = i * 500000;
    made[i] = hole(0, start, 400000);
}
```

`print(...)` est la console de l'éditeur de modèle pendant `run`. Il n'y a pas de `console`, ni de `fetch`, ni de `document`. Les fonctions qu'un script peut appeler sont la [référence](../reference/functions.md). Un appel qui échoue, et `pcall`, sont dans [Erreurs](errors.md).
