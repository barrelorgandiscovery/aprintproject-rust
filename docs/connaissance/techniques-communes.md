# Techniques communes

Relecture : à faire.

Ces points valent pour toutes les familles. Leur importance change : la note absente domine sur un 20 notes, la registration domine sur un orgue de danse.

## Penser par fonctions

Séparez les voix dès le début : mélodie, basse, accompagnement, contre-chant, ornements ([Müller][muller-rem]). Gardez-les séparées jusqu’à la fin ; on corrige alors une voix sans abîmer les autres ([Venable][venable20]).

## Choisir la tonalité

1. Vérifiez la note la plus grave de la gamme. Le même orgue peut être décrit une octave plus haut ou plus bas selon le logiciel.
2. Essayez les tonalités confortables de la gamme.
3. Comptez les notes absentes **de la mélodie**, puis celles de la basse sur les temps forts, puis le reste.
4. Vérifiez que la basse possède les fondamentales des accords de tonique, sous-dominante et dominante.
5. Écoutez la meilleure proposition et la suivante. Le compte ne remplace pas l’oreille.

Tester plusieurs transpositions et lire les erreurs est aussi la méthode de [Venable avec MIDIBoek][midiboek].

Les logiciels ne nomment pas tous les octaves de la même façon. En cas de doute, comparez les **numéros MIDI**.

## Traiter une note absente

Du plus discret au plus lourd, d’après [Müller][muller] et [Venable][venable20] :

| Solution | Convient à |
|---|---|
| L’omettre | fin d’un trait rapide, note intérieure d’un accord |
| La suggérer par une quinte ou une octave | accompagnement |
| Prendre une autre note du même accord | basse, accompagnement ; risqué dans le chant |
| La remplacer par un ornement autour d’elle | note de passage du chant |
| Prendre la note naturelle voisine | note de passage brève |
| Déplacer la phrase entière d’une octave | chant trop grave ou trop aigu |
| Réécrire la phrase ou changer de tonalité | note de temps fort ou de cadence |

Traitez chaque occurrence séparément. Une note remplacée dans la basse passe souvent inaperçue ; dans la mélodie, elle s’entend.

## Longueurs et articulation

Un tuyau garde le même volume tant que le trou est ouvert. Deux notes identiques collées n’en font qu’une. Le relief vient donc des silences.

- Venable raccourcit au départ toutes les notes à environ 90 % de leur durée écrite, en gardant la mélodie un peu plus longue que les autres voix ([Venable][venable20]).
- Pour accentuer une note, raccourcissez la précédente ([Müller][muller]).
- Un accompagnement court dégage le chant.
- Pour adoucir les attaques (étaler un accord, recouvrir, relayer une note), voir [Psychoacoustique](psychoacoustique.md).

## Répétition et ponts

Deux valeurs différentes portent le nom d’« écart » :

| Valeur | Rôle |
|---|---|
| **Pont** | petit reste de carton dans une note longue, pour la solidité ; l’orgue ne doit pas l’entendre |
| **Écart de répétition** | silence entre deux notes identiques ; l’orgue doit l’entendre |

Valeurs publiées :

| Source | Note continue | Notes séparées |
|---|---|---|
| [Manivelles occitanes][mo-lim2] | sous 1,2 mm | au-delà de 2,5 mm |
| [Müller][muller] | | environ 4 mm, plus 3 mm de trou |
| [Carton-musique][bitran] | | 4 mm |

Ces valeurs dépendent de l’orgue et de son réglage. Entre 1,2 et 2,5 mm, le résultat est incertain.

La répétition la plus rapide se calcule ainsi :

`durée minimale = (trou minimal + écart minimal) / vitesse du carton`

| Gamme livrée | Trou | Écart | Vitesse | Répétition minimale |
|---|---|---|---|---|
| 27/29 générique | 3,3 mm | 4,0 mm | 60 mm/s | 122 ms |
| 52 Limonaire Fournier | 5,0 mm | 3,0 mm | 60 mm/s | 133 ms |

À 120 à la noire, une double croche dure 125 ms : le 27/29 passe tout juste, le 52 ne passe pas. (**Mesuré** à partir des fichiers de gamme.)

## Registres

- Vérifiez si le trou doit être **court**, avec une annulation, ou **continu**.
- Une annulation ferme tout. Ce qui doit rester se perfore à nouveau en même temps, avec un trou plus long que celui de l’annulation ([Relais de registres][relais]).
- Le registre s’ouvre légèrement avant la première note qui en a besoin.
- Changez entre deux phrases.
- Écrivez le plan des registres avant de perforer.

## Percussion

Chaque instrument met son propre temps à frapper. On perfore donc en avance, d’une valeur mesurée sur l’orgue. Vérifiez aussi les instruments couplés et la vitesse de répétition ([Venable][venable-perc]).

Un praticien néerlandais déconseille deux pistes de tambour voisines : les dents de carton entre elles sont fragiles. Il place un registre entre les deux ([forum][fora]).

## Air et accords

Un grand accord tenu consomme beaucoup d’air. Avant d’alléger la basse, qui donne l’assise, raccourcissez ou retirez des aigus ([conseil de Pierre Charial][mo-lim2]).

## Passer d’un orgue à un autre

Une transposition de gamme à gamme déplace des notes. Elle ne fait pas un arrangement.

| De | Vers | À réécrire |
|---|---|---|
| Petit orgue | Foire | ajouter des plans, une percussion, un contre-chant, des reprises contrastées |
| Petit orgue | Danse | écrire la section rythmique, distribuer les solos |
| Foire | Petit orgue | garder chant et basse, reconstruire un accompagnement léger |
| Foire | Danse | remplacer les masses par des solistes, refaire toute la registration |
| Danse | Foire | réduire les couleurs, renforcer le chant |
| Danse | Petit orgue | fondre les deux solistes en une seule ligne |

(**Synthèse**.)

## Contrôle final

1. La mélodie s’entend-elle seule, du début à la fin ?
2. La basse s’écoute-t-elle seule ?
3. Aucun chevauchement sur une même piste ?
4. Aucune répétition plus rapide que l’orgue ?
5. Chaque registre ouvert est-il fermé au bon moment ?
6. Y a-t-il un changement audible à chaque reprise ?
7. Le carton a-t-il été écouté au moins une fois sans regarder l’écran ?

[muller]: https://www.haraldmmueller.de/arrco_en.html
[muller-rem]: https://www.haraldmmueller.de/arrrm_en.htm
[venable20]: https://www.wallace-venable.name/mechanical-music/Princeton-Arranging/Arranging_in_the_Carl_Frei_20-Note_Scale,%20Wally_Venable%20_%2356%20crank%20organ%20music.pdf
[midiboek]: https://www.coaa.us/index_archive/Issues_41_to_50/Using%20MIDIBoek%20as%20an%20Analytic%20Tool%20in%20Arranging,%20Wally%20Venable%20_49%20music%20band%20crank%20organ%20rolls%20MIDI.pdf
[mo-lim2]: http://www.manivelles-occitanes.fr/MO-Arrangements/limites%20techniques/Limites_techniques2.html
[bitran]: https://www.carton-musique.fr/
[relais]: https://orguedepp.fr/Doc/Relais_registres.pdf
[venable-perc]: https://www.wallace-venable.name/mechanical-music/Princeton-Arranging/Arranging_for_Percussion-Venable.pdf
[fora]: https://hobbydraaiorgel.nl/schaduwforum/schaduwforum/f1-t890.html
