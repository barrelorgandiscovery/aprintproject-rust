# Configurer l’assistant

L’assistant est un chat optionnel dans le studio desktop. Il n’est pas dans la version navigateur. Il utilise le même MCP que le studio : il lit le carton, lance une commande, puis répond.

Il n’a pas besoin de `--mcp`. Ce drapeau sert seulement à un hôte externe.

## Réglages communs

Ouvrez **Fichier → Préférences → Assistant**.

| Réglage | Rôle |
|---|---|
| **Activer l’assistant** | Affiche le chat. Décoché, l’assistant reste éteint. |
| **Fournisseur** | Aucun, OpenAI, Anthropic, Google Gemini, Mistral, Ollama, Compatible OpenAI, ou Cursor. |
| **Modèle** | Nom du modèle chez ce fournisseur. |
| **URL de base** | Visible pour Ollama, Cursor et Compatible OpenAI. |
| **Clé API** | Demandée sauf pour Aucun et Ollama. |
| **Envoyer le résumé du carton d’orgue ouvert** | Envoie titre, instrument, pistes, trous et durée. Coché par défaut. |
| **Envoyer la liste des trous** | Envoie chaque trou. Décoché par défaut. |
| **Limite d’actions** | Tours d’outils avant une réponse. 24 par défaut, de 4 à 64. |
| **Tester la connexion** | Vérifie que le fournisseur répond. |

**Appliquer** enregistre les réglages. La clé n’est pas écrite dans `preferences.json`. Elle va dans `ai-secrets.json`, à côté de ce fichier. Voir [Préférences](../implementation/preferences.md).

Un abonnement ChatGPT ou Claude n’est pas une clé API. L’assistant appelle l’API du fournisseur. Créez une clé dans la console API, puis collez-la dans **Clé API**.

## Ouvrir le chat

1. **Appliquer** après avoir activé l’assistant.
2. Le bouton **Assistant** de la barre d’outils, ou **Outils → Assistant**, affiche le chat.
3. **Entrée** envoie. **Maj+Entrée** passe à la ligne. **Arrêter** interrompt le tour.

**Dictée** dépend du fournisseur. OpenAI, Gemini, Mistral, Ollama et Compatible OpenAI peuvent transcrire. Anthropic et l’ancienne API Cursor n’ont pas de dictée : le bouton reste visible et grisé.

## Tutoriel pas à pas

Faites d’abord les étapes communes, puis celles du fournisseur choisi.

### Étapes communes

1. Lancez le studio desktop.
2. Ouvrez **Fichier → Préférences → Assistant**.
3. Cochez **Activer l’assistant**.
4. Choisissez le **Fournisseur**.
5. Laissez le modèle proposé, ou tapez un autre nom de modèle.
6. Si le champ **Clé API** apparaît, collez la clé.
7. Cliquez **Tester la connexion**. Attendez *Le fournisseur a répondu.*
8. Cliquez **Appliquer**.
9. Ouvrez le chat et demandez : *Décris le bureau. Ne modifie rien.*

Si le test échoue, vérifiez la clé, le modèle, l’URL, et que la machine atteint le fournisseur.

### OpenAI

1. Créez une clé API sur [platform.openai.com](https://platform.openai.com).
2. Fournisseur : **OpenAI**.
3. Modèle proposé : `gpt-4.1`. Vous pouvez en mettre un autre, par exemple `gpt-4.1-mini`.
4. L’URL de base n’apparaît pas : le studio appelle `https://api.openai.com/v1`.
5. Collez la clé, testez, appliquez.

La dictée utilise `gpt-transcribe`.

### Anthropic

1. Créez une clé API sur [console.anthropic.com](https://console.anthropic.com).
2. Fournisseur : **Anthropic**.
3. Modèle proposé : `claude-sonnet-4-20250514`.
4. L’URL de base n’apparaît pas : le studio appelle `https://api.anthropic.com`.
5. Collez la clé, testez, appliquez.

La dictée n’est pas disponible chez Anthropic.

### Google Gemini

1. Créez une clé API Google Gemini.
2. Fournisseur : **Google Gemini**.
3. Modèle proposé : `gemini-2.5-pro`.
4. Collez la clé, testez, appliquez.

La dictée utilise le modèle choisi.

### Mistral

1. Créez une clé API Mistral.
2. Fournisseur : **Mistral**.
3. Modèle proposé : `mistral-large-latest`.
4. Collez la clé, testez, appliquez.

La dictée utilise `voxtral-mini-transcribe-3`.

### Ollama

1. Installez Ollama et lancez-le sur cette machine.
2. Téléchargez un modèle, par exemple `ollama pull llama3.2`.
3. Fournisseur : **Ollama**.
4. URL de base proposée : `http://127.0.0.1:11434/v1`.
5. Modèle proposé : `llama3.2`.
6. Aucune clé n’est demandée. Testez, puis appliquez.

La dictée appelle la transcription d’Ollama avec le modèle choisi, ou `gemma4:e2b` si le modèle est vide.

### Cursor

1. Fournisseur : **Cursor**.
2. URL de base proposée : `https://api.grok.com/v1`.
3. Modèle proposé : `grok-4.7`.
4. Collez la clé API Cursor, testez, appliquez.

Une ancienne URL `https://api.cursor.com` est ramenée vers `https://api.grok.com/v1`.

### Compatible OpenAI

1. Fournisseur : **Compatible OpenAI**.
2. Tapez l’URL de base du service, par exemple `https://exemple.test/v1`.
3. Tapez le nom du modèle attendu par ce service.
4. Collez la clé si le service en demande une.
5. Testez, puis appliquez.

La dictée utilise le modèle choisi, ou `whisper-1` si le modèle est vide.

## Après la configuration

Demandez une lecture avant une modification :

> Décris le carton ouvert. Ne modifie rien.

> Liste les problèmes du carton. Ne fusionne rien.

Les exemples de questions sont dans le [guide de l’assistant](README.md). Le fonctionnement de MCP est dans [Utiliser MCP](../mcp/utilisateur.md).
