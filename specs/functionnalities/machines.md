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
- **Video.** The user picks a video file. The upper view places the capture window on the film. The lower view projects those captures so the carton scrolling under the video can be judged as one strip. The window, the travel direction, the overlap, and the book image are [F-78](recognition.md). That tool is already on the native studio, under Tools → Book image. The scan wizard, when it exists, opens the same tool. Folder merge does not apply to that film.

## Recognition

Disk recognition, book-edge recognition, the background image, and recognition on the open book are [Recognition](recognition.md) (F-55, F-56, F-73 through F-77). A video becomes a book image in [F-78](recognition.md). The entry point that startup does not load stays out.
