# Erreurs

Un appel qui ne peut pas faire son travail lève. Il ne renvoie pas `nil` plus un message. `error("...")` lève de la même façon. La console et le dialogue montrent une seule chaîne. Ce que cette chaîne fait au carton, au graphe et à `print` dépend de si vous l'attrapez, et de quelle fonction tournait.

## La forme du message

Trois formes apparaissent.

Une phrase du moteur, sans pile. `ports()`, `parameters()` et la vérification d'une valeur de retour utilisent cette forme. `output count was not returned` en est une.

`runtime error:` suivi de la phrase, puis `stack traceback:`. Un refus de l'hôte est la phrase seule :

```text
runtime error: no active book
stack traceback:
	[C]: in function 'book_active'
	[string "script"]:1: in function 'run'
```

`error("nope")` et une erreur Lua ajoutent le morceau et la ligne : `runtime error: [string "script"]:1: nope`. Le nom du morceau est `script` pour chaque script.

Un échec de conversion, avec une pile et sans le préfixe `runtime error:`. `bad argument #1: error converting Lua string to i64 (expected number or string coercible to number)`. Une valeur du mauvais genre nomme l'emballage : `LuaHole` est un trou, `LuaBook` est un carton, `LuaScale` est une gamme. `error converting Lua string to userdata (expected userdata of type 'LuaHole')` signifie que `holes` a reçu une chaîne.

`pcall` attrape les trois. Le premier résultat est `false`. Le second est toute cette chaîne, pile comprise. Cherchez-y la phrase. Le texte est plus long que `no active book` tout seul.

## En attraper une

Attrapez un échec que vous pouvez dépasser : un fichier manquant, un studio sans carton ouvert, un nom de gamme qui n'est pas dans le dépôt. Laissez un échec non attrapé quand la boîte doit s'arrêter. La console montre alors le message d'origine, à la ligne qui a levé.

```lua
function ports()
    return {
        { name = "file", direction = "in", type = "file", optional = true },
        { name = "count", direction = "out", type = "integer", optional = true },
    }
end

function run(inputs)
    if inputs.file == nil or inputs.file == "" then
        print("no file")
        return {}
    end
    local ok, book = pcall(book_read, inputs.file)
    if not ok then
        print(book)
        return {}
    end
    return { count = book:hole_count() }
end
```

`count` est facultatif, donc `{}` est un retour valide. Une sortie requise que vous omettez fait encore échouer la boîte, avec `output count was not returned`, après que vous avez attrapé la lecture. Attraper garde ce `run` en vie. Les ports restent en vigueur.

Une entrée manquante est `nil` jusqu'à ce que vous l'utilisiez. `book:title()` sur `nil` est `attempt to index a nil value`. Testez `nil` avant l'appel, comme dans [Une boîte de script](script-box.md).

Les méthodes prennent un deux-points. `book.hole_count()` échoue avec `bad argument self to LuaBook.hole_count`, parce que le carton n'a pas été passé comme `self`.

`window_open` demande à l'hôte quand l'appel revient. Une erreur ultérieure, attrapée ou non, ne retire pas cette demande.

`error("count must be at least 1")` arrête l'exécution avec votre phrase. Appeler `error` sur une chaîne déjà attrapée par `pcall` l'enveloppe une seconde fois, donc la console montre votre nouvelle ligne et le texte d'origine dessous.

`string`, `pcall` et `error` sont dans le [bac à sable](../reference/sandbox.md). Un fichier manquant est le message de `book_read`.

## Une boîte de script

| Fonction | Quand elle lève |
|---|---|
| `label()` | Le titre devient « Boîte de script ». La boîte peut encore s'exécuter. |
| Le morceau, ou `ports()` | Appliquer garde la source et montre ce message. Jouer ne démarre pas le graphe. La console dit `Step {title} is not configured`. La phrase de `ports()` reste sur le dialogue. |
| `run()` | La console d'exécution montre le message et le graphe s'arrête. Les boîtes suivantes ne s'exécutent pas. Les boîtes déjà finies restent finies, y compris une fenêtre qu'elles ont ouverte. Cette boîte ne produit aucune sortie. Les lignes `print` de cet appel sont écartées. Le carton du studio reste tel quel : une boîte de script ne l'édite pas. |

Arrêter dans l'éditeur de modèle est vérifié entre les boîtes. Un `run` qui a commencé tourne jusqu'à ce qu'il revienne ou lève. Une boîte de script n'a pas de limite de temps. Une boîte vers laquelle rien ne mène est sautée, et ce saut n'est pas une erreur. Les deux sont dans [Ports et exécution](../reference/ports.md) et [Bac à sable](../reference/sandbox.md).

Une boîte sans sortie peut ne rien renvoyer. Une boîte avec des sorties doit renvoyer une table. Ces vérifications courent après le retour de `run`, et elles arrêtent le graphe comme une erreur Lua.

## Un script de carton

La session n'écrit des trous que quand `run` renvoie un résultat qu'elle accepte. Une erreur, un résultat rejeté, ou un `run` absent laisse le carton tel quel. Chaque trou renvoyé est vérifié avant qu'aucun trou soit écrit, donc une mauvaise piste ou une longueur courte rejette la liste entière. `print` d'un appel échoué est écarté avec l'erreur. `print` d'un appel qui revient est conservé, y compris quand le retour ne change rien.

Ne rien renvoyer, ou `{}`, est un succès et ne change rien. Renvoyer un nombre ou une chaîne est `run must return a table`.

Un `title()` qui lève devient un titre vide. La vérification réussit tout de même, et un titre vide utilise le nom de fichier. Un `parameters()` qui lève fait échouer la vérification, donc le script ne s'exécute pas.

La [console du carton](../reference/book-console.md) écarte les demandes `window_open` d'une exécution échouée. Une boîte de script garde une demande qui est déjà revenue. La limite de cinq secondes et Arrêter à l'intérieur d'un script de carton sont spécifiés et ne sont pas actifs dans le moteur aujourd'hui.

Renvoyer `replace_selection` quand rien n'était sélectionné réussit dans le moteur aujourd'hui. Le contrat de la console du carton traite ce cas comme une erreur et laisse le carton inchangé.

## Messages

La phrase au milieu de la chaîne est la partie à reconnaître. L'enveloppe et la pile changent avec la forme ci-dessus.

### Charger une boîte de script

| Message | Cause |
|---|---|
| `the script is empty` | La source est vide. |
| `syntax error: [string "script"]:…` | Le morceau n'a pas compilé. Le numéro de ligne est dans le message. |
| `the script does not define ports()` | Pas de `ports`. |
| `port is missing name` | La même forme pour `direction` et `type`. |
| `unknown port direction …` | La direction n'est ni `in` ni `out`. |
| `unknown port type on {name}` | Le type n'est pas un [type de port](../reference/types.md). |

### Charger un script de carton

| Message | Cause |
|---|---|
| `the script is empty` | La source est vide. |
| `syntax error: [string "script"]:…` | Le morceau n'a pas compilé. |
| `the script does not define run()` | Pas de `run`. |
| `a parameter is missing name` | Une table de paramètre n'a pas de `name`. |
| `unknown parameter type …` | Le type n'est pas `integer`, `decimal`, `text`, `bool` ou `instrument`. |
| `a bool parameter default must be true or false` | Le défaut est une autre valeur. |
| `a text parameter default must be a string` | Un défaut `text` ou `instrument` n'est pas une chaîne. Un nombre est accepté et stocké comme texte. |
| `runtime error: expected an integer` | Un défaut `integer` n'est pas un nombre entier. Pas de pile : le défaut est vérifié après le retour de `parameters()`. |
| `runtime error: expected a number` | Un défaut `decimal` n'est pas un nombre. Même moment. |

### Appels

Ceux-ci sont levés à l'intérieur de l'appel, donc la chaîne a une pile.

| Phrase | Appel |
|---|---|
| `no active book` | `book_active()` sans carton de studio. C'est le cas habituel dans l'éditeur de modèle autonome. |
| `scale {name} not found` | `repository_scale`. |
| `instrument {name} not found` | `repository_instrument_scale`, et `window_open` avec un nom que le dépôt n'a pas. |
| `no instrument selected` | `window_open` avec un nom d'instrument vide. |
| `Could not read {path}: …` | `book_read` ou `midi_read` n'a pas pu ouvrir le chemin. Le texte système suit les deux-points. |
| `Could not write {path}: …` | `midi_write` n'a pas pu écrire le chemin. |
| `SMPTE MIDI timing is not supported` | `midi_read`. Le fichier utilise le temps SMPTE. |
| `midi pulses per quarter is 0` | `midi_read`. |
| `midi tempo is 0` | `midi_read`. |
| `semitones do not fit` | `midi_holes`. Le décalage ne tient pas dans un entier 32 bits. |
| `lyric list has {n} lines and the file has {m}` | `midi_lyrics`. La longueur du tableau n'est pas `lyric_count()`. |
| `track does not fit` | `hole` : la piste est négative ou ne tient pas dans un entier non signé de 16 bits. |
| `window_open expects a book or holes` | Le premier argument n'est ni l'un ni l'autre. |
| `track {index} is outside the scale` | `scale:track`. L'indice commence à 0. |
| `expected a number` | `scale:mm_to_time`. |
| `expected an integer` | `scale:time_to_mm`. Un nombre entier écrit comme un flottant est accepté. `1.5` ne l'est pas. |

Un fichier qui s'ouvre et n'est pas un carton échoue avec la phrase du lecteur, toujours sous `runtime error:`. Deux d'entre elles sont `root element is not virtualBook` et `book is missing scale`.

`repository_scales()` et `repository_instruments()` renvoient un tableau vide quand l'hôte n'a rien. Ce n'est pas une erreur.

`window_open` saute un trou dont la piste est hors de la gamme de l'instrument. Une valeur holes vide n'ouvre aucune fenêtre. Aucun des deux cas ne lève.

`book:holes()`, `book:scale()`, `scale:track`, `scale:mm_to_time` et `scale:time_to_mm` sont sur les valeurs qu'une boîte de script tient déjà, donc ces erreurs de piste et de nombre peuvent arriver dans une boîte de script comme dans un script de carton.

Un mauvais type d'argument est une erreur de conversion. `hole` veut trois nombres. `holes` veut un tableau Lua de valeurs trou. `book_holes` veut un carton. `scale_name` veut une gamme. `midi_holes` veut une valeur midi, une gamme et un entier. Le nom userdata dans le message est `LuaHole`, `LuaBook`, `LuaScale` ou `LuaMidi`.

### Ce qu'une boîte de script renvoie

Vérifié après le retour de `run`. Pas de pile. Le graphe s'arrête comme pour une erreur Lua.

| Message | Cause |
|---|---|
| `run must return a table of output names` | La boîte a des sorties, et `run` a renvoyé autre chose qu'une table, y compris rien. |
| `output {name} was not returned` | Une sortie requise est absente ou `nil`. Une sortie facultative peut manquer. |
| `returned value is not {type}` | La valeur ne correspond pas au port. `{type}` est `text`, `integer`, `decimal`, `bool`, `file`, `scale`, `book`, `holes`, `midi` ou `book_or_holes`. Un flottant n'est pas un entier. Un entier est un décimal valide. `1` et `0` ne sont pas des booléens. Une sortie `midi` veut la valeur de `midi_read`, de `midi_lyrics`, ou d'une entrée `midi`. |

Une boîte sans sortie ignore ce que `run` renvoie. Un `run` qui lève échoue tout de même.

### Ce qu'un script de carton renvoie

Vérifié après le retour de `run`. Pas de pile. Le carton reste inchangé.

| Message | Cause |
|---|---|
| `run must return a table` | Le retour n'est ni une table ni `nil`. |
| `run returned both replace_holes and replace_selection` | La table a les deux clés. Une seule clé est l'édition. |
| `returned value is not holes` | La valeur n'est ni une valeur holes ni un tableau de trous. |
| `track {n} is outside the scale` | La piste d'un trou n'est pas sur ce carton. La liste entière est rejetée. |
| `a hole length must be at least 1 microsecond` | Une longueur est 0 ou négative. Le début peut être négatif. `hole` lui-même accepte une longueur courte ; cette vérification est ce qui la rejette. |

`hole` avec une piste de `70000` ou `-1` n'atteint jamais cette table. Il lève `track does not fit` d'abord.
