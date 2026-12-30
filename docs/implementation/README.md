# Implémentation d’APrint Studio NG

Ce répertoire décrit comment le dépôt Rust est construit. Il s’adresse à quelqu’un qui lit ou modifie le code. Les guides d’usage restent dans le [README](../../README.md), [Utiliser MCP](../mcp/utilisateur.md), le [guide MCP](../mcp/README.md), le [guide de l’assistant](../assistant/README.md) et [Configurer l’assistant](../assistant/configuration.md).

| Page | Contenu |
|---|---|
| [Architecture](architecture.md) | Crates, fenêtres, session, MCP et assistant |
| [Préférences](preferences.md) | Document JSON, stockage desktop, clés et règles d’écriture |

Le noyau, les formats et les éditions de trous sont les mêmes sur le bureau et dans le navigateur. Ce qui change est l’accès aux fichiers, au son et aux outils réservés au bureau. Ce partage est décrit dans [specs/online.md](../../specs/online.md).
