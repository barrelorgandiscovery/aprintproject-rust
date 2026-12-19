# Instruments and scales

[Index](README.md). The scale file and the instrument bundle are defined in [Objects and files](objects.md). Editing a scale is [Scales and instruments](scales.md). The screens that show this definition are described in [Construction de l'interface](../ux-construction.md).

A mechanical instrument is known by two things that travel together. The **scale** is the format of the carton and the capabilities of the machine that reads it. The **instrument** is that scale, plus the name, the description, the picture, and the sounds used to hear a book. A screen that needs an instrument shows this definition. It does not ask the person to type the paper, the tracks, or the hole limits again.

## What the scale already knows

The `.gamme` text, and the same text inside an instrument bundle, is the definition. Nothing extra is stored for the screens below. The kernel counts the facts with `Scale::profile`.

| Fact | Where it lives | What it tells |
|---|---|---|
| Width, first-track axis, distance between tracks, perforation width | Scale geometry, millimetres | The format of the paper strip |
| Speed | Scale, millimetres per second | How fast the carton moves |
| Track count, and how many tracks are notes, percussion, registers, or empty | Track list | How many rows the carton has, and what each row does |
| Lowest and highest note, and the range of each pipe-stop group | Note tracks | The pitch range the instrument can play, and which jeu plays which notes |
| Pipe-stop groups, and the stops a register can latch | Pipe-stop list | The jeux, and which of them the carton can turn on or off |
| Percussion notes, and how many tracks play each one | Percussion tracks | Which drums the carton can strike |
| Minimum hole length and minimum gap | Constraints | The hole limits the book window checks |

A scale with no note tracks, no pipe-stop groups, or no hole limits says so. A missing limit is not treated as zero.

The instrument bundle adds the name a person chooses, the description, and the picture. Those identify the machine. They do not change the carton format.

## Where the definition is shown

The same facts appear wherever an instrument or a scale is chosen.

**New book.** File → New book asks for the instrument first. Each instrument is a card. The name comes first. When the bundle has a picture, it sits under the name. Under that, a labelled drawing shows the carton seen across its width: the paper, one band per track, and track 0 on the marked edge. The cards share one scale, so a wider carton draws a longer strip. The width in millimetres is written beside the word Paper. The rest of the card is the track count, the speed, one bar per pipe-stop group from the lowest note to the highest, the names of the groups, the percussion notes, and the hole limits. A filter keeps the cards whose name contains the typed text. Choosing a card shows the full definition: the picture when the bundle has one, the paper measures, the speed, the kinds of tracks, the same note bars, each stop marked when the book can switch it, the register commands, the percussion notes, and the description. The book fields come after that. **Create book** copies the instrument’s scale onto the new book. The instrument file stays as it is. Changing the paper or the tracks is the scale editor, not this dialog.

**Capture and recognition.** A narrower panel keeps a list of names. Under the current choice, the same definition is drawn, so the tracks placed on the film or on the picture are the tracks of that scale.

**Instrument editor.** The general page shows the same definition of the scale stored in the bundle, then the samples and the scripts.

The scale editor remains the place that changes the definition ([F-39](scales.md), [scale editor component](scale-editor.md)). A new book, a capture, and a recognition read the definition. They do not edit it.

## What this is not

This definition does not add a new file format. An existing `.gamme` and an existing `.instrumentbundle` already carry it. A shipped catalogue of named organ families is not part of this. The personal folder of instruments is the list the screens offer ([F-15](workstation.md)).
