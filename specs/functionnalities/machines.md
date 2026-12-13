# Punch, scan, and recognition

[Index](README.md). These functions are extensions. How an extension is linked is [F-09](objects.md) and [Rules](../00-rules.md).

## Punch and laser

Added on the book window. The wizard has three steps.

| Id | Function | Slice |
|---|---|---|
| F-49 | Build a punch plan from the book and the machine parameters, and show the tool path | Later |
| F-50 | Write laser G-code and a CAD export of the book | Later |
| F-51 | Send the plan to a GRBL machine over a serial port, and read the machine status | Later |
| F-52 | Do F-49 through F-51 in a separate window, without opening the studio (PerfoCommander) | Later |

**Machine.** The user picks a machine. The shipped machines are a GRBL punch (a serial port), a GRBL laser (a port, a maximum speed, a maximum power), a generic laser (maximum speed, maximum power, and the command text, with no port), plus a mock punch and a mock laser. A previously saved plan can be opened here.

**Plan.** The user picks a strategy. Punch machines offer a returning path, a path that does not return, and a genetic path. Laser machines offer a path ordered along the strip. When the book has holes that are shorter than the tool, the user is asked whether to enlarge them. The plan is then drawn on the book: punch marks in black, laser cuts in magenta.

**Run.** A summary of the plan is shown. Export writes a `.gcode` file. Punch opens a window that sends the plan and draws each command, turning a finished command yellow.

A plan is an ordered list: home the machine, travel to a point, punch at a point, or cut to a point with a power factor and a speed factor. The origin of those coordinates is the top left. GRBL punch writes absolute moves and a punch command, and refuses a cut. GRBL laser writes rapid moves and cutting moves with speed and power, and refuses a punch. The generic laser writes the user’s own command text. Homing is the GRBL home command.

CAD is a separate command on the book. It draws the book after overlapping holes have been merged, and it saves DXF or SVG. The user sets the start margin, extra folds, the hole shape, the longest cut before a bridge, the bridge size, a minimum length that skips the bridge, an optional hole width, and whether folds are exported.

Seeing that path on the open book is also [F-30](book.md).

PerfoCommander is its own program. Its screens are a greeting, the file to run, the parameters, the punch, and a jog of the machine. It runs a saved plan and does not open the studio.

## Scan

Added from the welcome screen. The result of a scan or a merge is an image of the strip.

| Id | Function | Slice |
|---|---|---|
| F-53 | Acquire book images from a camera, a folder of images, or a video input | Later |
| F-54 | Preview those images and merge them into one strip | Later |

The wizard starts by asking which of the three activities to run.

- **Merge a folder.** The user picks the images, sets the overlap, can detect the overlap, saves or loads those settings, picks an instrument, and writes the merged image.
- **Camera.** The user picks the folder that will receive the pictures, chooses the camera and the trigger, then starts, stops, and can erase the pictures.
- **Video.** The user picks a video file, then the same merge step as a folder.

## Recognition

| Id | Function | Slice |
|---|---|---|
| F-55 | Recognize a disk from the welcome screen and produce a book | Later |
| F-56 | Recognize holes from the open book window | Later |

Two commands are loaded with the extension.

**Disk.** The user selects a photograph and an instrument, marks at least five points around the center hole, marks the outer rim, adjusts the ellipse of the first track, and marks where the music starts. Finish opens a new book on that instrument. The book has no holes yet. A crop of the photograph is the cover, and the unwrapped image is attached to the book for the recognition tool.

**Book edges.** From the welcome screen the user selects a photograph and an instrument, then marks the edges of the strip. Finish opens a new empty book on that instrument and attaches the picture.

**On the open book.** A docked tool loads a background image, marks regions and hole samples, and trains. Launching recognition fills an overlay of candidate holes and does not edit the book. Validate keeps the candidates at least as long as the minimum width (default 3 mm) , pushes one undo step, removes the current holes, and adds the kept ones. Events stay.

The original package also contains a recognition entry point that is not loaded at startup. F-55 and F-56 are the two functions that do load. The book window’s command to set a background image accepts a book-image archive or a recognition folder, and refuses a plain picture file.
