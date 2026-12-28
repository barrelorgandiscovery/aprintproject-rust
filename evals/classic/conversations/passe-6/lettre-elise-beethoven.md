# Beethoven, Fur Elise WoO 59

Tâche : notes répétées. Modèle : `grok-4.7`.
Source : https://www.mutopiaproject.org/ftp/BeethovenLv/WoO59/fur_Elise_WoO59/fur_Elise_WoO59.mid (Public Domain).

## Tour 1 (24 s)

**Demande** : Je voudrais mettre evaluation_import_strategies/midi/beethoven-fur-elise.mid sur mon 42 Type Odin. Analyse le fichier et propose-moi une transposition.

**Outils** : `command midi.scan`, `command midi.fit`

**Réponse** :

Le fichier `beethoven-fur-elise.mid` fait 905 notes, canaux 0 et 1, durée environ 130,4 s. Étendue MIDI 33–100 (la1–mi7). Armure : la mineur (aucune altération, mode mineur). Pas de percussion.

Le 42 Type Odin est chromatique : basse 48–59, chant 60–89. Sans repli d’octave, le fichier dépasse cette étendue.

**Meilleure transposition : +10 demi-tons**, avec repli d’octave.

| Décalage | Notes posées | Manquantes | Basse sur piste basse | Avec repli |
|---|---|---|---|---|
| **+10** | **860** | **45** | 144 / 663 | **905 / 905** |
| +8 | 856 | 49 | 133 | 905 |
| +9 | 855 | 50 | 139 | 905 |
| +5 | 847 | 58 | 166 | 905 |

+10 place le plus de notes (860), puis le plus petit écart parmi les meilleurs. Avec le repli d’octave proposé par le studio, les 905 notes tiennent : 0 note hors gamme. La tonalité devient do mineur (la mineur + 10), confortable sur un 42 chromatique. Page utilisée : *Gammes livrées* — le 42 type Odin n’a aucune note absente et toutes les fondamentales en basse. Cette page n’est pas relue : à vérifier à l’oreille.

Je n’importe pas encore. Si vous acceptez **+10 demi-tons avec repli d’octave**, je crée le carton.

_Carton après ce tour : 0 trous._

## Tour 2 (13 s)

**Demande** : Oui, importe avec la transposition que tu proposes.

**Outils** : `query help`, `query catalog`, `command midi.import`

**Écriture** : `midi.import`, appliquée

**Réponse** :

L’import est fait.

- Titre : beethoven-fur-elise
- Instrument : 42 Type Odin
- Transposition : +10 demi-tons, repli d’octave activé
- 905 trous, 0 note hors gamme

Le carton est ouvert et pas encore enregistré. Undo annule cet import.

_Carton après ce tour : 905 trous._

## Tour 3 (43 s)

**Demande** : Est-ce que les notes répétées seront bien détachées sur le papier ? Trouve les endroits à problème et propose-moi des corrections.

**Outils** : `query checks`, `query holes`, `command script.run`

**Réponse** :

Non : les répétitions ne seront pas bien détachées sur le papier. Le carton n’a pas encore été modifié.

**Contrôle (carton entier, 905 trous)**  
- 204 TouchingOnly : deux notes de la même piste se touchent bout à bout, sans pont de carton.  
- 4 Overlapping : elles se recouvrent.  
- Rien de « trou trop court » au sens du contrôle, mais le plus court mesure 1,3 mm.

**Où c’est le plus dense** (tranches de 10 s)  
- 1:20 : 81 cas  
- 1:30 : 45  
- 1:10 : 33  
- 0:30 : 10  

Le reste est plus léger (2 à 7 par tranche). La zone lue en détail, de 1:10 à 1:35, montre le motif : la basse répète la même note toutes les ~208 ms (un croche), sur la piste 5 (sol3, MIDI 55), puis la piste 0 (do4, 48), la piste 1 (ré4, 50) et la piste 6 (sol♯3, 56). Chaque trou fait 208 ms, soit 12,5 mm à 60 mm/s, et le suivant commence exactement à la fin du précédent : pas de pont.

**Proposition, simulée, carton inchangé**  
Écart de 3 mm entre deux trous de la même piste, longueur minimale 3 mm.  
- Avant : 905 trous, 204 TouchingOnly, 4 Overlapping, plus court 1,3 mm.  
- Après : 903 trous, plus aucun problème, plus court 3,0 mm.  
- Coût musical : 2 attaques perdues, fondues dans la note précédente parce qu’il n’y avait pas la place pour les deux. Les autres répétitions restent audibles, seulement un peu plus courtes (environ 9,5 mm au lieu de 12,5).

Je peux appliquer cet écart de 3 mm, ou un écart plus petit (2 mm) si vous voulez garder les notes plus longues. Dites-moi lequel. Undo restaurera le carton.

_Carton après ce tour : 905 trous._

## Tour 4 (15 s)

**Demande** : Je prends ta première option, écris-la dans le carton.

**Outils** : `command script.run`

**Écriture** : `script.run`, appliquée

**Réponse** :

C’est écrit dans le carton.

- Avant : 905 trous, 204 TouchingOnly, 4 Overlapping, plus court 1,3 mm.
- Après : 903 trous, aucun problème, plus court 3,0 mm.
- Coût : 2 attaques perdues, fondues dans la note précédente.

Undo restaure le carton.

_Carton après ce tour : 903 trous._

## Tour 5 (17 s)

**Demande** : Contrôle le carton et dis-moi exactement ce qui a changé depuis l'import.

**Outils** : `query checks`

**Réponse** :

Le carton est propre. Le contrôle ne signale aucun problème : ni notes qui se touchent, ni notes qui se recouvrent, ni trou trop court.

Depuis l'import de *beethoven-fur-elise* (+10 demi-tons, repli d'octave, 905 trous, 0 note hors gamme) :

- L'écart de 3 mm a été écrit. Deux attaques trop serrées ont été fondues dans la note précédente.
- Trous : 905 → 903 (basse 165, chant 738).
- Contrôle avant cette écriture : 204 TouchingOnly, 4 Overlapping, plus court 1,3 mm.
- Contrôle maintenant : 0 problème, plus court 3,0 mm.
- Durée inchangée : 130,4 s. Instrument et gamme inchangés : 42 Type Odin, 42 Odin.

Le carton est encore sale (non enregistré). Undo restaure l'état d'avant cette écriture, donc l'import.

_Carton après ce tour : 903 trous._
