# Beethoven, Fur Elise WoO 59

Tâche : notes répétées. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/BeethovenLv/WoO59/fur_Elise_WoO59/fur_Elise_WoO59.mid (Public Domain).

## Tour 1 (15 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/beethoven-fur-elise.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

Le fichier `evaluation_import_strategies/midi/beethoven-fur-elise.mid` est prêt pour le **42 Type Odin**. Rien n’est importé.

**Fichier.** 905 notes, canaux 0 et 1, aucune percussion. Durée environ 2 min 10. Étendue MIDI 33–100 (la2–mi7). Armure : la mineur (0 altération, mineur).

**Gamme.** 42 Odin, chromatique : basse 12 notes (48–59), chant 30 notes (60–89). Toutes les classes sont présentes. Page *Gammes livrées* : les majeures sont complètes, basse comprise pour tonique, sous-dominante et dominante. Conseil à vérifier à l’oreille ou avec un arrangeur.

**Meilleure transposition : +10 demi-tons** (la mineur → sol♯ mineur / la♭ mineur).
- Sans repli d’octave : 860 notes placées, 45 hors gamme.
- Avec repli d’octave : **905/905**, aucune note hors gamme. C’est aussi le meilleur classement (plus de notes placées, puis le plus petit décalage utile).
- Basse : 144 notes de basse tombent sur la piste basse (663 notes marquées basse dans le fichier).

**Suivantes, sans repli.** +8 : 856 placées, 49 manquantes. +9 : 855, 50 manquantes. +5 : 847 placées, mais 166 basses sur la piste basse. Avec repli, toutes ces transpositions couvrent aussi les 905 notes. Le repli est donc ce qui fait la différence, pas un trou de gamme.

Je propose d’importer à **+10 demi-tons avec repli d’octave**. Dites oui si c’est celui-là, ou un autre décalage, et j’écris le carton.

_Carton après ce tour : 0 trous._

## Tour 2 (24 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `query help`, `query catalog`, `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

Le carton **beethoven-fur-elise** est importé sur le **42 Type Odin**.

- Transposition : **+10 demi-tons**, avec repli d’octave.
- **905 trous**, aucune note hors gamme.
- Le carton n’est pas encore enregistré (pas de chemin).

_Carton après ce tour : 905 trous._

## Tour 3 (55 s)

**Demande** : Est-ce que les notes répétées seront bien détachées sur le papier ? Trouve les endroits à problème et propose-moi des corrections.

**Outils** : `query checks`, `command script.run`, `command script.run`

**Réponse** :

Non. Sur le papier, les notes répétées ne sont pas détachées partout.

**Contrôles du carton** (905 trous, rien n’a été écrit) :
- **204** paires se touchent bout à bout (le second trou commence exactement à la fin du premier).
- **4** se recouvrent vraiment (2 paires, la seconde note commence avant la fin de la première).
- **3** trous plus courts que 3 mm (le plus court : 1,3 mm).
- Répartition : un peu partout, surtout **1:10–1:40** (33, puis 81, puis 45).

Les 204 « touchers » du contrôle correspondent à 162 paires qui se suivent sur la même piste (un trou peut être signalé des deux côtés). Les deux vrais chevauchements sont sur la piste 5 (sol4, MIDI 55) : à 85,0 s et à 130,0 s.

**Correction proposée** (essai à blanc, carton inchangé) : laisser **3 mm** de papier avant la note suivante de la même piste, et allonger tout trou plus court que **3 mm**.
- 905 → **903** trous : **2 attaques perdues** (les deux chevauchements, joints faute de place pour les deux).
- Plus aucun trou trop court, plus aucun contact ni chevauchement.
- Contrôles après l’essai : aucun.

Dites oui pour 3 mm / 3 mm, ou un autre écart, et j’applique. Annuler rétablira le carton.

_Carton après ce tour : 905 trous._

## Tour 4 (13 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `command script.run`

**Écriture** : `script.run`, appliquée

**Réponse** :

C’est écrit dans le carton **beethoven-fur-elise**.

- Avant : **905** trous, 204 contacts bout à bout, 4 vrais recouvrements, trou le plus court **1,3 mm**.
- Après : **903** trous, plus aucun contact ni recouvrement, plus aucun trou trop court (minimum **3,0 mm**).
- Coût : **2 attaques perdues**, les deux paires trop serrées sur sol4 (piste 5), jointes faute de place pour un écart de 3 mm.

Annuler rétablit le carton.

_Carton après ce tour : 903 trous._

## Tour 5 (8 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query checks`

**Réponse** :

Le carton ouvert est propre : aucun problème signalé.

Depuis l’import (+10 demi-tons, repli d’octave, 905 trous, aucune note hors gamme) :

- Trous : **905 → 903**. Deux attaques ont disparu, les deux paires trop serrées sur sol4 (piste 5, vers 85 s et 130 s), jointes faute de place pour un écart de 3 mm.
- Contacts bout à bout : **204 → 0**.
- Recouvrements : **4 → 0**.
- Trou le plus court : **1,3 mm → 3,0 mm**.
- Durée inchangée : 130 416 614 µs.

Annuler rétablit le carton d’import.

_Carton après ce tour : 903 trous._
