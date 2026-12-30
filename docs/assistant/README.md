# Utiliser l’assistant d’APrint Studio NG

L’assistant est un chat optionnel dans le studio. Il lit le carton ouvert, lance les mêmes commandes que les menus, et peut montrer une fenêtre ou un contrôle. Il ne clique pas dans l’interface et ne lit pas les trous sur une capture d’écran.

L’assistant intégré parle au studio par un canal MCP interne, sans port. Le serveur HTTP (`--mcp`) n’est ouvert que pour Cursor ou un autre hôte externe. Les deux chemins utilisent la même surface : `query`, `command`, `view`.

Le branchement de chaque fournisseur, OpenAI, Anthropic et les autres, est dans [Configurer l’assistant](configuration.md). Le fonctionnement de MCP est dans [Utiliser MCP](../mcp/utilisateur.md).

## Activer l’assistant

1. Ouvrez **Préférences**.
2. Cochez **Activer l’assistant**.
3. Choisissez un fournisseur, par exemple **Cursor**.
4. Pour Cursor, laissez l’URL `https://api.grok.com/v1`, collez la clé API, puis **Tester la connexion**.
5. Validez avec **Appliquer**.

La clé reste dans un fichier séparé, pas dans les préférences.

Le bouton **Assistant** de la barre d’outils, ou **Outils → Assistant**, affiche ou masque le chat. Au survol : *Affiche ou masque l’assistant.*

Le chat s’ancre en bas. **Ouvrir en fenêtre** le détache. **Ancrer en bas** le ramène. **Entrée** envoie. **Maj+Entrée** passe à la ligne. **Arrêter** interrompt le tour en cours.

**Dictée** enregistre le microphone, puis envoie l’enregistrement à l’API du fournisseur choisi. **Arrêter la dictée** termine la prise. Le texte arrive dans le champ ; relisez-le, puis **Envoyer**. OpenAI utilise `gpt-transcribe`. Mistral utilise `voxtral-mini-transcribe-3`. Gemini transcrit avec le modèle choisi. Ollama appelle `/v1/audio/transcriptions` avec le modèle choisi, ou `gemma4:e2b` si le modèle est vide. Une URL compatible OpenAI utilise le modèle choisi, ou `whisper-1`. Anthropic et l’API Cursor n’ont pas de transcription : **Dictée** reste visible, grisé, et le survol dit que la dictée n’est pas disponible chez ce fournisseur.

Une modification du carton est une étape d’annulation. **Annuler** restaure les trous précédents.

Sous chaque réponse, une ligne dit ce que les commandes ont vraiment fait : carton modifié avec le nombre de trous avant et après, carton créé ou ouvert, fichier écrit, ou **Carton d’orgue inchangé**. Elle vient du studio, pas du modèle. Si elle contredit la réponse, c’est elle qui a raison.

## Ce que l’assistant peut faire

| Intention | Exemple de question | Commandes habituelles |
|---|---|---|
| Savoir où l’on est | Décris le bureau : fenêtres, outil, carton ouvert. | `query` desk, session |
| Ouvrir un carton | Ouvre un carton 52 Limonaire. | `book.open` avec `path` ou `name` |
| Lire le carton | Combien de trous, quel instrument, quelle durée ? | `query` book |
| Contrôler | Liste les trous trop courts, les écarts trop courts et les chevauchements. Ne modifie rien. | `query` checks |
| Réparer | Fusionne les chevauchements. Dis-moi le nombre de trous avant et après. | `edit.merge`, `edit.undo` |
| Éditer | Ajoute un trou sur la piste 0 à 2 secondes, longueur 0,4 seconde. Puis annule. | `hole.add`, `edit.undo` |
| Sélection | Sélectionne tous les trous. Puis efface la sélection. | `edit.select_all`, `edit.clear_selection` |
| Travailler sur la sélection | Quels accords dans ce passage ? Allège ces pistes. | `query` holes avec `selected`, `query` music, `script.run` |
| Transposer | Transpose le carton d’un demi-ton vers le haut. | `edit.transpose` |
| Lecture | Joue le carton, puis arrête. | `play.start`, `play.stop` |
| Vue | Montre la partition sous le carton. Ajuste la hauteur du papier. | `view.score`, `view.fit` |
| Bibliothèque | Liste les instruments et les cartons disponibles. | `query` library |
| Instrument | Sélectionne 52 Limonaire Fournier. Quelles notes n’ont pas de sample ? | `instrument.select`, `query` capabilities |
| Construire un instrument | Crée un instrument, ajoute un groupe de jeux et des notes, puis enregistre. | `instrument.new`, `scale.add_group`, `scale.add_notes`, `instrument.save` |
| Sons | Ajoute ce WAV et mappe-le sur le jeu CHANT. | `sample.add`, `sample.map` |
| Modifier par script | Allège ce carton : garde la mélodie et la basse. Détache les notes répétées. | `script.run` |
| Modèle | Dans l’éditeur de modèle, raccourcis les notes de 20 % et ouvre le résultat. | `model.build`, `model.run` |
| Fenêtres | Ouvre les scripts. Ouvre l’éditeur de modèle. | `window.scripts`, `window.model` |
| Montrer un geste | Je veux dessiner un trou moi-même. Montre l’outil Créer, sans modifier le carton. | `guide.highlight` |
| Importer un MIDI | Importe ce MIDI pour 52 Limonaire. | `midi.scan`, `midi.fit`, puis `midi.import` après accord |
| Exporter | Exporte le WAV du carton ouvert. | `export.wav` |
| Analyser la musique | Quelle est la tonalité, et quel accord dans chaque mesure ? | `query` music |
| Arranger | Propose un accord jouable sur cette gamme. | `query` music, `chord.voice`, puis `hole.add_many` après choix |
| Écouter une idée | Fais-moi entendre Ré mineur 7, Sol 7, Do avant de l’écrire. | `play.preview` |
| Justesse | L’instrument est-il juste ? Quels jeux battent entre eux ? | `query` tuning |

`query` `library` liste les instruments, les cartons récents et les fichiers `.book` trouvés. Si aucun instrument n’est chargé, le studio ouvre `data/repository` par rapport au répertoire courant. `book.new` accepte un nom d’instrument, même raccourci s’il est unique. `book.open` accepte un chemin, ou un nom tel que `52 Limonaire`. `query` `help` avec un `topic` décrit la commande.

L’assistant voit la sélection au moment où vous envoyez la question. Glissez une plage de temps, des pistes, ou un rectangle, puis dites « ce passage », « ces notes » ou « ces pistes ». Une ligne au-dessus du champ de saisie rappelle ce qu’il voit. Une plage sans trou compte aussi : vous pouvez demander de la remplir. `edit.transpose` déplace tout le carton. Pour une partie, l’assistant passe par un script.

Pour un MIDI, l’assistant lit le fichier, classe les transpositions, et propose la meilleure pour que l’on puisse ensuite travailler le carton. Il n’importe qu’après un oui. Un export écrit le fichier, à côté du carton si le chemin est omis. Un fichier déjà présent, une fermeture de carton modifié, ou un import MIDI demandent une confirmation. Une analyse d’accords propose des arrangements jouables sur la gamme, pose des questions, puis écrit les trous en une seule fois. La tonalité et les accords sont des estimations : l’assistant donne la seconde lecture quand elle est proche. Il n’entend rien. `play.preview` joue une idée sans modifier le carton, et c’est à vous de juger. `query` tuning mesure les enregistrements de l’instrument, pas les tuyaux de l’orgue réel.

Pour une question sur un orgue ou un arrangement, l’assistant s’appuie aussi sur le dossier [Connaître les instruments](../connaissance/README.md). Il distingue petit orgue de rue, orgue de rue néerlandais, orgue de foire et orgue de danse. La famille vient de la question, sinon du nom de l’instrument ouvert. S’il ne la connaît pas, il doit la demander. Les pages pas encore relues sont signalées comme telles.

## Exemples de prompts

Copiez une phrase dans le champ **Demander à l’assistant**. Les formulations proches fonctionnent aussi.

### 1. Ouvrir un carton

> Ouvre un fichier book de 52 Limonaire.

Attendu : un carton 52 Limonaire s’ouvre. L’assistant donne le titre ou le nom de fichier.

### 2. Décrire le carton

> Décris le carton ouvert : instrument, nombre de pistes, nombre de trous, durée. Ne modifie rien.

Attendu : des chiffres lus sur le carton, pas inventés.

### 3. Contrôler sans modifier

> Liste les problèmes du carton ouvert. Pour le premier problème, dis la piste et le type. Ne fusionne rien.

Attendu : trous trop courts, écarts trop courts, ou chevauchements. Le carton reste inchangé.

### 4. Fusionner, puis rappeler l’annulation

> Fusionne les trous qui se chevauchent. Donne le nombre de trous avant et après. Rappelle que Annuler restaure le carton.

Attendu : une seule étape d’annulation. **Annuler** remet les trous.

### 5. Partition et lecture

> Affiche la partition sous le carton avec view.score. Ne modifie pas les trous.

Attendu : la partition apparaît. La lecture demande un instrument avec des samples.

### 6. Capacités de l’instrument

> Sélectionne l’instrument 52 Limonaire Fournier. Lis query capabilities. Si uncovered_notes est vide, dis qu’aucune note de la gamme n’est sans sample.

Attendu : la liste vient de `capabilities`. L’assistant n’invente pas une note hors gamme.

### 7. Enseigner un geste

> Je veux dessiner un trou moi-même. Utilise guide.highlight avec le nom Create tool, laisse le carton inchangé, et dis-moi comment glisser sur une piste.

Attendu : une bannière de guide. Aucun trou n’est ajouté.

### 8. Bibliothèque

> Quels cartons et quels instruments puis-je ouvrir ? Ne change rien.

Attendu : des noms issus de la bibliothèque.

## Limites

- L’assistant n’est pas dans la version navigateur.
- Il faut l’activer et choisir un fournisseur.
- Un carton sale, une fermeture ou un écrasement demandent une confirmation.
- La liste des trous n’est envoyée d’office que si **Envoyer la liste des trous** est coché. Sans cela, l’assistant peut quand même lire des trous avec `query` holes pour répondre.
- `query` holes donne au modèle 400 trous au plus à la fois, dans l’ordre du temps, avec le début de la suite. **Envoyer le résumé du carton d’orgue ouvert** ajoute les comptes par groupe : trous, étendue, attaques, notes simultanées.
- Après quatre minutes, l’assistant n’a plus d’outils et doit répondre avec ce qu’il a.
- Avec le fournisseur Cursor, l’assistant demande un effort de réflexion court (`reasoning_effort` à `low`).
- Une image confirme la fenêtre. Les comptes de trous viennent de `query`.
- Cursor passe par l’API Grok compatible OpenAI (`https://api.grok.com/v1`), avec la même clé.
- La dictée suit le fournisseur. Une prise dure au plus une minute. Le texte n’est pas envoyé tout seul.

## Valider les commandes et les prompts

Pour valider depuis un hôte externe, studio doit tourner avec `--mcp` :

```bash
cargo run -p aprint-studio --bin aprint-studio -- --mcp --repository data/repository --language fr
```

Puis :

```bash
python3 docs/assistant/validate.py
```

Le script vérifie d’abord les commandes du catalogue sur le studio ouvert. Ensuite il envoie les prompts d’exemple au même fournisseur Cursor que l’assistant, avec les outils `query`, `command` et `view`. Il écrit le compte-rendu dans `docs/assistant/validation.md`.

Dernière passe complète : les commandes du catalogue ont réussi. Les prompts d’ouverture, de description, de contrôle, de partition et de geste ont répondu en français. Le prompt sur les samples a tourné en rond (`too many tool steps`) : la réponse `capabilities` est longue. Relisez `uncovered_notes` ; une liste vide veut dire que chaque note de la gamme a un sample.
