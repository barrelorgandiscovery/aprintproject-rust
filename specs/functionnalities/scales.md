# Scales and instruments

[Index](README.md). The scale file and the instrument bundle are defined in [Objects and files](objects.md). The format and the capabilities a screen reads from that scale are [Instruments and scales](instruments.md). The application folder is [F-14](workstation.md).

| Id | Function | Slice |
|---|---|---|
| F-39 | Open a scale editor: see every track, the pipe stops, and the constraints, change them, and save version 6 | First cut |
| F-40 | Export a PDF of the scale drawing, at 100%, so the page can be printed | In place |
| F-41 | In the instrument editor, add and remove samples, set each sample’s root note, loop, and MIDI range, set the percussion samples, and save the bundle. The next load hears a SoundFont built again from what was saved | Later |
| F-71 | Edit the bundle’s scale with the [scale editor component](scale-editor.md), the same component [F-39](scales.md) opens for a `.gamme`. Saving the instrument writes the same version-6 text into the bundle | Later |
| F-72 | Associate each sample with a part of the scale: one pipe-stop group, and a MIDI range from a first note to a last note. The scale drawing shows the tracks of the current scale. Pointing at a note track marks that pitch on the range | Later |

The scale editor opens from the Tools menu. It edits a `.gamme` file. The panel is the [scale editor component](scale-editor.md). Save checks the scale and writes version 6. The file menu also opens a scale, saves it under a new name, and imports a scale described by a MIDI book. **Export scale PDF…** writes one page of the scale drawing at 100%: 1 mm on the page is 1 mm of the paper. A drawing larger than the page is refused, and the dialog names a page that still fits. The default page is A4 portrait. `--paper` and `--landscape` on `aprint export-scale-pdf` choose the same page. The right-to-left flag is kept in the file and has no control on this panel. The instrument editor offers the same PDF from File and from the Scale page.

The instrument editor opens from Tools, as the management of instruments and scales. In the Java studio it is the window used for New and Modify. It opens one `.instrumentbundle`. The same window imports a bundle into the personal repository. A shortcut on the Tools menu imports a bundle the same way.

The window has five pages.

- **General.** Name, description, and picture.
- **Scale editing.** The [scale editor component](scale-editor.md), on the scale stored in the bundle ([F-71](scales.md)). Importing a `.gamme`, or a scale described by a MIDI book, replaces that scale. The standalone scale editor remains [F-39](scales.md).
- **Sound mapping.** The pipe-stop group the samples belong to (`DEFAULT`, `{group}-DEFAULT`, or `{group}-{stop}`, as on the [instrument](objects.md)). The page lists the samples of that group, draws each sample as a range on a piano roll, and shows the scale drawing beside it. Dragging a range sets that sample’s first and last MIDI note. Adding a WAV asks for the name, the root note, and the optional loop, then places the sample on the current group. Clearing a mapping leaves the sample in the list and drops its range. Removing a sample drops it from the group. Loading and saving a sample file moves that definition in and out of the bundle. The group and the range are [F-72](scales.md). Adding, removing, the root note, and the loop are [F-41](scales.md).
- **Drums.** One sample for each percussion track of the scale. Assigning, editing, and clearing those samples is [F-41](scales.md).
- **Scripting.** The import and export scripts carried in the bundle. They are part of the instrument file ([Objects and files](objects.md)) and run as described in [Hearing and exchange](hearing.md).

The scale drawing on the mapping page is the scale component. It paints the tracks of the scale that the scale page is editing, at the millimetre size of that paper. A highlighted note track selects that MIDI note on the piano roll, so the range under the pointer is the part of the scale the sample will cover. A percussion track or an empty track clears that mark.

Saving writes the `.instrumentbundle`. The next load hears a SoundFont built again from these samples, ranges, loops, and percussion samples ([F-07](objects.md), [F-41](scales.md)). F-40 is the PDF of the scale drawing.
