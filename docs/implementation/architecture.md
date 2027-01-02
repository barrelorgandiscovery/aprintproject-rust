# Architecture

APrint Studio NG est un espace de travail Cargo. Chaque crate a un rôle. Les fenêtres egui vivent dans `aprint-studio`. Le reste du domaine ne dessine pas.

## Crates

| Crate | Rôle |
|---|---|
| `aprint-kernel` | Carton, gamme, trous, contrôles, éditions. Aucun fichier. |
| `aprint-formats` | Lecture et écriture des `.book`, `.gamme`, MIDI et images de carton. |
| `aprint-repository` | Dossier d’instruments : `.instrumentbundle`, gammes, scripts. |
| `aprint-playback` | Rendu WAV/Ogg, lecture, SoundFont, batterie GM. |
| `aprint-host` | Session des cartons ouverts, undo, catalogue de commandes, canal agent. |
| `aprint-studio` | Fenêtre du carton, éditeur d’instrument, préférences, assistant. |
| `aprint-cli` | Programme `aprint` : contrôle, lecture, exports. |
| `aprint-pipeline` | Graphe du model editor, scripts Lua et outils Lua. |
| `aprint-model-editor` | Fenêtre du graphe. |
| `aprint-mcp` | Serveur MCP : `query`, `command`, `view`. |
| `aprint-assistant` | Tour de chat : RAG sur `corpus/` et `docs/connaissance/`, Rig, appels d’outils. |
| `aprint-app` | Chargement des extensions à la compilation, démarrage MCP. |
| `aprint-print` | PDF du carton imprimé. |
| `aprint-recognize`, `aprint-scan` | Lecture d’une photo de carton. |
| `aprint-frames`, `aprint-video` | Capture d’un film et image de carton. |
| `aprint-theme` | Thème clair partagé. |

`aprint-studio` est le seul crate qui ouvre la fenêtre du carton. `aprint` et le studio partagent la session et le lecteur.

## Session et fenêtres

`Host` dans `aprint-host` tient les cartons ouverts, leur chemin, la pile d’undo et le tampon « modifié ». Une édition est une étape d’undo. Le studio ajoute le bureau : outil, sélection, lecture, bibliothèque d’instruments.

Au démarrage desktop, `preferences::begin_session` charge la langue. Si `--repository` est absent et que la préférence de rechargement est active, le studio rouvre le dernier dossier d’instruments encore présent. Voir [Préférences](preferences.md).

## MCP et assistant

Le studio crée toujours un canal mémoire `AgentClient` / `AgentInbox`. Le fil de l’interface traite les appels.

- L’assistant intégré parle à un serveur MCP dans le même processus, sans port.
- `--mcp` ouvre en plus `http://127.0.0.1:9090/mcp` pour un hôte externe.

Les trois outils sont `query`, `command` et `view`. Le catalogue des commandes est celui des menus. L’assistant lit le bureau, le carton, la gamme et la bibliothèque, puis appelle ces outils jusqu’à une réponse. La limite de tours se règle dans les préférences.

## Fichiers

Un carton est un `.book`. Une gamme et les samples d’un orgue voyagent dans un `.instrumentbundle`. Les pièces musicales ne sont pas publiées dans le dépôt : les `*.book` et `*.mid` restent locaux. Les bundles de `data/repository` restent suivis, parce qu’ils décrivent les instruments, pas un morceau.
