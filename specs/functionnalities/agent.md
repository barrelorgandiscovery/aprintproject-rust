# Agent, help, and limits

[Index](README.md).

## Agent access

A program outside the studio can call operations on the open session and read the studio desk. The original server stays off unless the process is started with the switch that enables it. It listens on the local machine, HTTP on port 9090, or on the standard input and output when that mode is requested. The port can be changed with a switch. The menus remain available while the server is on.

| Id | Function | Slice |
|---|---|---|
| F-57 | With the server enabled, list and read scales, instruments, and open books; open, edit, check, save, play, and stop a book; run a script; search the library; list the named windows and the desk; focus a window; highlight a named control or hole; and return a picture of a named window | Later |
| F-58 | With the server left disabled, nothing listens. A preference, off by default, starts it with the studio | Later |

Search answers only once [F-47](scripts.md) exists. Script commands answer only once [F-46](scripts.md) exists. Punch, scan, recognition, and the model editor join the catalog when those windows exist.

The original server also walked Swing controls and read their values. [Rules](../00-rules.md) keep that widget walk out. The reimplementation exposes the session and the desk: named windows, focus, the active tool, the selection, the playhead, and the status line. A picture of a named window confirms what the person sees. The layout is [Agent access](../09-agent-access.md).

The original server does not save a book, open a search hit, punch, scan, recognize, or run the model editor. Hole edits go through a script on the book. The reimplementation saves, opens a search hit, and runs the other catalog commands the studio already offers. Punch, scan, recognition, and the model editor wait until those windows exist.

## Help and options

| Id | Function | Slice |
|---|---|---|
| F-59 | Open help and an About window | Later |
| F-60 | Send a defect report, or save that report locally | Later |
| F-61 | Edit translations of the labels from Options | Later |

Help opens the documentation site in the browser. About shows the version and the history of changes. A sent report uploads the session log and the version file. Saving a report writes that log to a file the user chooses. The translator steps through the labels, edits the current language, and saves an override that applies on the next launch. It can also show the raw label keys, or delete the override.

Language, appearance, and the MIDI port are [F-18](workstation.md).

## Not part of this product

These are absent from the original version that this specification describes. The reimplementation does not add them in order to match that version.

- A Windows installer.
- The alternate synthesizer plugin (`aprint-synth-plugin`), which is outside the original build. Hearing uses the instrument SoundFont.
- The recognition entry point that the original startup list does not load.
- A server that opens a port by itself, with no explicit request.
- A command to restore a set of shipped scales, or to change the repository folder from the menus. [F-16](workstation.md) records the first of those.
- An MP3 file. The encoder of this version refuses, and the export toolbar has no MP3 button. [F-36](hearing.md) is the Ogg export of the same performance.
