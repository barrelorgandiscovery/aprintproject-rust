# Graph blocks

Working notes for a box on the model canvas. The behavior of the model editor is in [Scripts and search](functionnalities/scripts.md) (F-48). The Lua call itself is in [Script engine](05-script-engine.md). This document is which state a box has, and which part of that state is allowed to change what the box draws.

## Two phases

A box has a configuration and a runtime reading. They are not one enum.

```mermaid
flowchart LR
  placed["Placed"]
  configured["Configured"]
  running["Running"]
  placed -->|"Apply"| configured
  configured -->|"Apply again"| configured
  configured -->|"Run"| running
  running -->|"Run ends"| configured
```

Configuration is the `Kind` stored on the node. It is written in the `.model` file. Ports, the title, and the line inside the box are functions of that value and of the host (the open repository). Change the scale, the instrument, or the script, apply it, and the next frame draws the new pins and the new line.

Runtime is computed. It is not a field of `Kind` and it is not in the file. The canvas fades a box that `schedule_order` does not reach. After a run, a terminal box shows the last value in its title. The console holds the log. Closing the window drops all of that. Opening the file again restores the configuration only.

## What configuration changes on the box

`Kind::ports`, `Kind::configured`, and `Kind::block_name` are the three questions. The canvas asks them every frame. It does not cache the answer on the node.

| Kind | Saved fields | Title | Line inside the box | Pins |
|---|---|---|---|---|
| Midi file | none | fixed | none | file in, events out |
| Concentrator | `scale` | Concentrator, or Concentrator-scale | the scale name, or “Not set” | one input per track of that scale, plus the virtual-book output |
| Distributor | `scale` | Distributor, or Distributor-scale | the scale name, or “Not set” | virtual-book input, one output per track |
| Midi distributor | `first`, `last`, `channels` | fixed | the note range, then the channel list when it is not empty | midi in, one holes output per note from first to last |
| Open book | `instrument` | fixed | the instrument name, or “Not set” | virtual-book input |
| Terminal | `name`, `data`, `entry`, `text` | the name, or Terminal | the type, and the stored text when there is some | one port, out when `entry` is set, otherwise in |
| Script | `source` | `label()` from the script, or Script Box | the compile error, and nothing when the script compiles | whatever `ports()` returns |

An empty scale still draws the box. It has the book pin and no track pins. Applying a scale appends the track pins. Existing wires keep their pin index, so appending tracks does not retarget them. A wire whose index no longer exists is dropped (`prune_pins`). The stable identity of a pin is the port name, not the index. Beside that name, the pin shows its type in the editor language. A link is allowed when the input type accepts the output type. The same type always accepts itself. An input marked Book or holes also accepts a book or a list of holes.

A script that does not compile has no pins. The box stays. The error is the line inside it. Check does not report that box unless some real sink is downstream of it. An unscheduled box is not an error.

## What runtime may draw

| Reading | Where it comes from | Where it is drawn | Saved |
|---|---|---|---|
| Scheduled or not | `schedule_order` on the pipeline graph | faded stroke when the box is not on the way to a sink | no |
| Last value | the run report, for a terminal | appended to the title | no |
| Console | the same report | the console under the canvas | no |
| Check errors | `check`, before any box runs | the console, as `ERROR IN Model >> …` | no |

Do not store “configured”, “scheduled”, or the preview on `Kind`. Ask `configured()` and `schedule_order` again. A preview is keyed by the snarl node id for the open window only. The pipeline graph uses its own ids, so the editor keeps the map from the last run and throws it away with the window.

## Adding a line that depends on configuration

The body of the box is `SnarlViewer::show_body`. It reads `Kind` and may call the host. It must not read the preview map. The title is `block_name`, plus the preview when this window has one.

A new setting follows the same path as scale and instrument:

1. Add the field to `Kind`. That is the saved configuration.
2. Make `ports` and `configured` follow that field.
3. Make `config_line` in the model editor show it. Four languages, in the editor catalog.
4. On Apply, write the field and call `prune_pins`.

The file stays schema 1 for the fields that exist today. A new field needs a schema note in `document.rs` when older files must still open.
