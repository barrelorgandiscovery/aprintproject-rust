# Préférences

Les réglages du studio et de l’éditeur d’instrument autonome tiennent dans un seul document JSON. Le code est `crates/aprint-studio/src/preferences.rs`. La fenêtre du carton et l’éditeur d’instrument appellent `preferences::begin_session` avant la première image.

## Où c’est stocké, sur le bureau

En mode desktop, le fichier est :

```text
$XDG_CONFIG_HOME/aprint-studio/preferences.json
```

Si `XDG_CONFIG_HOME` est absent ou vide, le studio utilise :

```text
$HOME/.config/aprint-studio/preferences.json
```

Sur cette machine, cela donne en général :

```text
/home/<utilisateur>/.config/aprint-studio/preferences.json
```

Le même calcul sert sous Linux, et aussi lorsque `HOME` est défini sous macOS ou Windows. Le dossier est créé à la première écriture. Un lancement qui ne change rien n’écrit pas le fichier.

Les clés d’API de l’assistant ne sont pas dans ce fichier. Elles sont dans `ai-secrets.json`, à côté de `preferences.json`. La variable `APRINT_AI_API_KEY` passe avant ce fichier. Sur Unix, `ai-secrets.json` est écrit en mode `0600`.

Dans le navigateur, le même JSON est dans `localStorage`, sous la clé `aprint-studio.preferences`.

## Lecture et écriture

Le document est un objet JSON. Une clé absente, ou une valeur de mauvaise forme, rend le défaut de ce réglage. La valeur stockée reste en place jusqu’à ce qu’un setter la remplace.

Un setter n’insère que sa propre clé. Les autres clés, y compris celles que cette version ne connaît pas, restent dans l’objet et sont réécrites. Un fichier qui n’est pas un objet JSON, ou qui ne peut pas être lu, n’est pas modifié. La session continue avec les défauts.

`schema` compte les migrations déjà appliquées. Ajouter une clé avec un défaut ne change pas `schema`. Une forme ancienne qui ne peut plus être lue ajoute une migration et augmente `schema` de un. Un `schema` plus grand que celui de cette version, ou qui n’est pas un entier, est laissé tel quel.

La langue est enregistrée sous le code `en`, `fr`, `nl` ou `de`. `--language` remplace la langue pour ce lancement et est réécrit dans le fichier.

## Clés

| Clé | Défaut | Rôle |
|---|---|---|
| `language` | `en` sur le bureau sans fichier | Langue de l’interface |
| `command_labels` | vrai | Libellés des commandes |
| `tool_labels` | vrai | Libellés des outils |
| `reference_edge` | vrai | Trait de référence au début du carton |
| `toolbar_exports` | vrai | Exports Ogg, film et PDF sur la barre d’outils |
| `reload_last_instrument_folder` | vrai | Rouvrir au démarrage le dernier dossier d’instruments |
| `score_shown` | vrai | Partition sous le carton |
| `score_folded` | faux | Partition repliée |
| `score_height` | hauteur par défaut | Hauteur de la partition |
| `recent_books` | liste vide | Dix derniers cartons, le plus récent en premier |
| `recent_instrument_folders` | liste vide | Dix derniers dossiers d’instruments |
| `recent_instruments` | liste vide | Dix derniers `.instrumentbundle` |
| `last_book_folder` | absent | Dossier du dernier carton choisi dans la fenêtre d’ouverture ou d’enregistrement |
| `last_midi_folder` | absent | Dossier du dernier MIDI choisi dans la fenêtre d’import |
| `last_export_folder` | absent | Dossier du dernier export WAV, Ogg, film ou PDF |
| `ai_enabled` | faux | Assistant allumé |
| `ai_provider` | `off` | Fournisseur de l’assistant |
| `ai_model` | vide | Modèle |
| `ai_base_url` | vide | URL de base |
| `ai_send_book_summary` | vrai | Envoyer le résumé du carton |
| `ai_send_hole_list` | faux | Envoyer la liste des trous |
| `ai_max_steps` | 24 | Tours d’outils avant une réponse, borné de 4 à 64 |

`reload_last_instrument_folder` ne s’applique qu’au bureau. Au démarrage, le studio prend le premier chemin encore présent dans `recent_instrument_folders`. `--repository` gagne pour ce lancement.

`last_book_folder`, `last_midi_folder` et `last_export_folder` ne s’appliquent qu’au bureau. La fenêtre de choix s’ouvre dans ce dossier. S’il est absent ou n’existe plus, le système choisit le dossier de départ.

## Préférences dans la fenêtre

**Fichier → Préférences** ouvre le document. **Appliquer** écrit les clés modifiées. **Annuler** ferme sans écrire.

Les onglets desktop sont Libellés, Barre d’outils, Démarrage et Assistant. Démarrage porte le rechargement du dernier dossier d’instruments. Assistant porte le fournisseur, le modèle, l’URL, la clé, et la limite d’actions.
