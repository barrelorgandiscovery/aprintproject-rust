# Bac à sable

Chacun de `label`, `ports` et `run` reçoit un état Lua 5.4 neuf. L'état est abandonné quand l'appel revient. Rien de ce que vous stockez dans une globale ne survit à l'appel suivant. Le moteur ne garde pas d'état Lua sur la boîte.

## Bibliothèques

Chargées : `table`, `string`, `math`, `utf8`, et la bibliothèque de base (`pairs`, `ipairs`, `pcall`, `tostring`, `type`, `tonumber`, `load`, `select`, `error`).

Non chargées : `io`, `os`, `package`, `debug`.

Retirées une fois la bibliothèque de base présente : `dofile`, `loadfile`.

`load` d'une chaîne Lua est encore dans la bibliothèque de base. Un script qui ne devrait pas compiler un second morceau est une décision ouverte. Ne vous appuyez pas sur `load` pour une transformation.

Un script ne peut pas lire un fichier arbitraire, lancer un processus, ni charger un module C. Le fichier qu'il peut lire comme carton est `book_read`. Le fichier qu'il peut lire ou écrire comme MIDI ou KAR est `midi_read` et `midi_write`. Le dépôt qu'il peut interroger est les fonctions `repository_*`.

## Temps et annulation

Une boîte de script tourne jusqu'à ce qu'elle revienne ou lève. Arrêter dans l'éditeur de modèle annule entre les boîtes, pas à l'intérieur d'un script. Il n'y a pas encore de limite d'instructions sur une boîte de script.

Le `run` d'un script de carton pose un crochet d'instructions. Arrêter et un budget de 5 secondes annulent tous deux le script, et le carton reste inchangé. Une boîte de script ne pose pas ce crochet. Arrêter dans l'éditeur de modèle annule toujours entre les boîtes.

## Compilateur

mlua compile un morceau comme du texte Lua. L'erreur nomme le morceau et la ligne. Vérifier dans le panneau Scripts montre ce message. mlua n'inclut ni serveur de langage ni débogueur. La bibliothèque `debug` reste non chargée, donc un script ne peut pas poser de points d'arrêt ni parcourir la pile.

## Appels à l'hôte

Une fonction de l'hôte verrouille, copie la valeur qu'elle renvoie, et déverrouille avant que Lua continue. Le script ne doit pas supposer qu'il partage un carton vivant avec la fenêtre. `book_active()` est un instantané.

## `print`

`print` est remplacé par le moteur. Pendant `run` il enregistre une ligne. Pendant `label` et `ports` il ne fait rien. Ne remplacez pas `print` si vous voulez que la console voie le texte. Un remplacement ne dure que pour cet appel.
