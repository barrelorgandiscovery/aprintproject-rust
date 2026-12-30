# Utiliser MCP avec APrint Studio NG

MCP est le protocole qui permet à un modèle de lire le studio et de lancer les mêmes commandes que les menus. Le modèle ne clique pas dans la fenêtre et ne lit pas les trous sur une capture d’écran.

Il y a deux usages.

| Usage | Quand | Port |
|---|---|---|
| Assistant dans le studio | Toujours, dès que l’assistant est activé | Aucun. Le canal reste dans le programme. |
| Hôte externe, par exemple Cursor | Si la case MCP des préférences est cochée, ou si le studio est lancé avec `--mcp` | `http://127.0.0.1:9090/mcp` |
| Hôte externe, sans fenêtre | L’hôte lance lui-même `aprint-studio --mcp-stdio` | Aucun |

Sans la case ni `--mcp`, rien n’écoute sur le port 9090. L’assistant intégré fonctionne quand même. Pour le brancher, voir [Configurer l’assistant](../assistant/configuration.md).

## Ce que MCP sait faire

Trois outils suffisent.

| Outil | Rôle |
|---|---|
| `query` | Lire la session, le bureau, le carton, la gamme, les trous, l’harmonie, les contrôles, la justesse d’un instrument, la bibliothèque, un MIDI, le catalogue ou l’aide |
| `command` | Lancer une commande du catalogue, par exemple `book.open`, `edit.merge` ou `play.start` |
| `view` | Montrer une fenêtre, déplacer la lecture, ou mettre un contrôle en évidence |

Une image confirme la fenêtre. Le nombre de trous, les contrôles et la gamme viennent de `query`.

Une modification du carton est une étape d’annulation. **Annuler** restaure les trous précédents. Un carton modifié, une fermeture ou un écrasement demandent une confirmation.

## Brancher un hôte externe

1. Dans **Fichier → Préférences… → Assistant**, cochez **Démarrer le serveur MCP avec le studio**, puis **Appliquer**. Le serveur démarre tout de suite, et à chaque lancement. Pour une seule séance, lancez plutôt :

```bash
aprint-studio --mcp --repository data/repository
```

2. La page des préférences donne l’adresse et dit si le serveur est en marche, ou pourquoi il n’a pas démarré. Avec `--mcp`, le terminal affiche `MCP listening on http://127.0.0.1:9090/mcp`.
3. Dans l’hôte, ajoutez un serveur MCP Streamable HTTP à cette adresse.
4. Demandez d’abord de lire le bureau, sans modifier le carton :

> Lis le bureau APrint. Quelle fenêtre est active, quel outil est choisi, et un carton est-il ouvert ?

`--mcp-port 9091` change le port. Les menus restent utilisables pendant que le serveur tourne.

Ce dépôt pointe déjà Cursor vers cette adresse dans `.cursor/mcp.json`. Démarrez le serveur MCP du studio avant d’activer le serveur `aprint-studio` dans Cursor.

## Premières demandes

> Décris le carton ouvert : instrument, pistes, trous, durée. Ne modifie rien.

> Liste les problèmes du carton. Ne fusionne rien.

> Montre l’outil Créer, laisse le carton inchangé, et dis-moi comment dessiner un trou.

## Travailler sur un dossier de cartons

L’assistant peut lire et contrôler des cartons sans les ouvrir : vos onglets ne bougent pas.

> Contrôle tous les cartons de ce dossier et dis-moi lesquels ont des trous trop courts.

> Exporte ces cartons en Ogg dans `/tmp/ecoute`. Préviens-moi si un fichier est joué sans les vrais tuyaux.

> Convertis ces cartons au format 2010 dans un autre dossier.

Une série se fait en arrière-plan. L’assistant suit l’avancement et peut l’arrêter. Un fichier illisible est signalé et n’arrête pas les autres. Un fichier déjà présent n’est remplacé qu’après confirmation.

Le tutoriel plus technique, avec les captures et le script de validation, est dans le [guide MCP](README.md).
