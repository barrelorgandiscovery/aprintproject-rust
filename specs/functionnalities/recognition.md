# Recognition

[Index](README.md). Punch and scan stay in [Punch, scan, recognition](machines.md). How an extension is linked is [F-09](objects.md) and [Rules](../00-rules.md). The book window that shows the image and still edits holes is [Book window](book.md).

Source reviewed: `aprint-recognition-extension` in `/home/use/aprintproject`, version **2022.12.1384**. Two entry points load at startup: disk recognition and book recognition, both from the welcome screen, plus a dock on the open carton (the cardboard book). A third entry point, a recognition-project browser, is listed and not loaded. It is not a target. The algorithm that classifies pixels is Fiji Trainable Weka Segmentation: two classes, a balanced random forest, the plugin’s default local filters. Fiji, ImageJ, and Weka do not become dependencies. The replacement and the bake-off that chooses it are [Libraries](#library) and [Validation before the recognizer](#validation-before-the-recognizer).

The pictures are photographs of that carton. The scan wizard ([F-53](machines.md), [F-54](machines.md)) is one way to produce them. A video of the same carton is another ([F-78](#video-to-book-image)). This extension reads a picture that already exists, shows it on the book, and lets the person mark holes and paper while the book’s own holes stay editable.

| Id | Function | Slice |
|---|---|---|
| F-73 | Show a strip image behind the holes. Selecting, editing, hearing, and undo keep working | Later |
| F-74 | Decode and draw only the tiles under the window | Later |
| F-55 | Recognize a disk from the welcome screen and open an empty book with the unwrapped picture | Later |
| F-75 | Mark the edges of a carton photograph and open an empty book with the straightened strip | Later |
| F-56 | On the open book, mark samples, run recognition, and see candidate holes without changing the book | Later |
| F-76 | Keep candidates at least as long as the minimum width, as one undo step. Events stay | Later |
| F-77 | Recognize holes on the book image a video was straightened into, and edit those holes | Later |
| F-78 | See the carton scroll under a video, place the capture window, and write a normalized book image on a scale | Later |

## The strip image

A `.bookimage` file is a zip. Each entry is a JPEG named `image_0000.jpg`, `image_0001.jpg`, and so on, four digits. Tile `i` is a square whose side is the height of the strip in pixels. Along the carton, tile `i` covers the pixel span `[i · side, (i + 1) · side)`. The last tile may be only partly filled; the rest of that square is white. The image’s horizontal axis is time. Its vertical axis is the width of the scale. A `.bookimage` is normally already aligned to that scale: the two long edges of the carton have been matched to the scale width, so the top and bottom of the strip are those edges. One pixel is `scale width in millimetres / tile side in pixels`.

A recognition folder sits beside a source picture and is named `{picture name}.tiled`. Files are `{index}.jpg` and `{index}_{family}.jpg`. The family `renormed` is the strip after the edges have been straightened. The family `recognized_inline` is the classifier’s label image. The book window’s background command opens a `.bookimage` or a recognition folder on the `renormed` family. A plain picture file is refused by that command. The recognition dock also accepts a PNG or JPEG, and tiles it into squares of side equal to the picture’s height.

The book file does not store the image. Closing the image removes it from the window and leaves the holes and the events as they are.

## Video

[F-77](#video). Hole recognition on a film starts from the book image [F-78](#video-to-book-image) wrote. It does not place the capture window again, and it does not search for edges on every frame. The result is a [`StripGeometry`](../../crates/aprint-kernel/src/imagery.rs) and a list of holes. The person edits those holes with the book tools. The film itself is not a layer on the book.

The studio does not link ffmpeg or OpenCV. Those libraries do not build for the wasm studio.

| Piece | Where it runs | Crate |
|---|---|---|
| Read the MP4: video size, timescale, and each encoded sample | Native and wasm. Pure Rust, no codec | `mp4` |
| Decode H.264 samples to pixels | Native studio and the native trainer. `openh264` is built from source, so the build does not download Cisco’s binary | `openh264` (BSD) |
| Decode the same samples in the browser | Not linked in this cut. When a wasm window needs pixels, the browser WebCodecs `VideoDecoder` uses the codec string and the `avcC` record the demuxer already read. The wasm binary contains no codec | `web-sys` |

The native decoder returns one frame shape: index, presentation time in seconds, width, height, and packed pixels. Edge detection and the rest of the pipeline call that shape and do not know which decoder ran. The contribution clips that were checked are H.264 (`valdo/video/SIUS LE CIEL DE PARIS.mp4` is 640×480). A file whose video codec is not H.264 is refused with the codec name. Audio is ignored. [F-78](#video-to-book-image) calls this native decoder.

WebCodecs is asynchronous and exists only in the browser. It is the wasm path, and this cut does not call it: the wasm build parses the container and stops. The native trainer uses `openh264` so a test can decode a frame without a window. A pure-Rust decoder that also claims wasm (`threers-codec`) was set aside: it is a 0.1 crate and it asks for a Rust version this workspace does not use.

## Video to a book image

[F-78](#video-to-book-image). The native studio does this. Tools → Book image opens one window, not a wizard. The wasm studio does not offer it.

The carton moves under a fixed camera. Each kept frame sees only one slice of that carton. The window has two views of the same capture, so the person can place that slice and still see the carton as it scrolls.

The upper view is the film. It shows the current frame, and the capture window drawn on that frame. Play and the scrubber choose which kept frame is on screen. That is where the handles are placed.

The join sits on the right, with the scale and the advance. It shows only the shared band: the trailing edge of the current kept frame laid over the leading edge of the next, shifted by the current advance. Dragging that band slides the next slice until the holes coincide, and the drag distance becomes the overlap. **−1 px** and **+1 px** change that advance by one source pixel. **Focus join** gives that band the picture column, in place of the film and the strip. **Leave focus** returns those two views. The scrubber stays, so another kept frame can be checked without leaving the band.

The lower view is the reconstruction of the whole carton. Each kept frame is turned so travel is horizontal and the carton width is vertical, then laid on the strip at its advance, averaged where frames overlap. Time runs to the right. A line marks the current frame. The strip fills the height of its pane. If the carton is longer than the pane, dragging pans it. This is the global view of the carton passing under the video: the person judges whether the slices join, whether the tracks stay straight, and whether a hole continues from one frame to the next. One warped frame alone is not that view. While that reconstruction is running, a spinner and **Building the carton** sit beside the strip title, with how many kept frames are already on the strip. The strip itself grows as those frames arrive: the first kept frame appears on the full length, then the next ones fill the rest, until the last frame is averaged in.

The pictures and the parameters share the window. A handle between them gives more room to the film and the strip, or to the parameters. A second handle, between the film and the strip, does the same for those two views. Both picture panes grow when the window grows.

The decisions sit on the right, top to bottom: the window, the scale and the advance, then the write. Labels are English, French, Dutch, and German.

**Open video** reads one file. The tool reads the container index, decodes the first frame, and shows that frame before any later frame is decoded. A codec other than H.264 is refused with the codec name. Audio is ignored. A frame step, default 5 and at least 1, keeps sample 0 and then every step-th sample. Play walks those stepped frames from the current one and stops on the last. Stop leaves the current frame and fills the strip. Rewind returns to the first frame. The scrubber moves through the same frames and shows which one is on screen. **Autodetect** sits with those transport commands.

Until a mapping is opened, the first frame carries a starting window: the origin near the upper left, travel along that row toward the right, and the width handle below the origin. The overlap starts at 52 source pixels. The person then moves the handles.

**Autodetect** reads the current kept frame and the next one. Blocks that move together give the carton direction and the advance. The moving band gives the carton width. Origin, Travel, and Width are placed on that band, and the overlap is set to the measured advance. The handles stay on the frame, so the person can drag any of them afterwards. A pair whose motion is not clear leaves the handles as they were and says so. After the handles are placed, the window measures the warped frames the same way as **Detect overlap**, then searches a short distance around that guess for the sharpest join.

Three handles sit on the frame. **Origin** is one corner of the capture window. **Travel** is the direction the carton advances, and its length is how much carton one frame contributes, in source pixels. **Width** is the carton width in source pixels. The window drawn on the frame is the rectangle perpendicular to travel, with that width as its height, and an arrow from Travel toward Origin, in the direction the carton advances. It is not a free quadrilateral. Which side of the travel vector the width handle sits on flips the strip. **Flip** moves the width handle to the other side of that vector, which is the same choice as dragging it across. Scroll zooms the frame about the pointer. Dragging the picture pans it. Dragging a handle redraws the rectangle and the arrow on the current frame. The paint path does not average pixels.

Each kept frame is turned so travel is horizontal and the width side points down. A source pixel is copied from the nearest pixel inside that rectangle. A sample that falls outside the frame is not painted. The next frame starts one overlap further along the strip. Where two frames cover the same output pixel, the colour is the mean of the samples that landed there. An output pixel no frame covers is white. The last tile is a full square, and the unused part of it is white.

The overlap is a distance in source pixels along travel: how far the carton advances between two kept frames. The frame step and the overlap both show their unit. The carton speed is that overlap divided by the frame step, in pixels per sample. Changing the frame step keeps that speed and updates the overlap. The scale section shows that advance first, against the travel-handle length, and the pixels the two frames share. Once a scale is chosen, the same three lengths are also shown in millimetres: `pixels × scale width / tile side`. When the advance is at least as long as the window, consecutive frames leave a white gap: the section says so, and **Write book image** stays disabled until the overlap is shorter or Travel is longer.

**Detect overlap** measures that advance from several pairs of kept frames, including the current pair and pairs spread along the film. Both frames of each pair are warped with the current window, so travel is horizontal. The advance of a pair is the horizontal translation, found by phase correlation on the gray pictures, then checked on the overlapping rectangle, then nudged a few pixels around that guess to the shift whose overlap agrees best. The overlap is set to the middle of the pairs that succeeded. The section shows the smallest and largest of those advances. The reconstruction then rebuilds, so the effect of that number is visible on the join and on the whole carton. The person can still change the overlap by hand or drag the join, and watch the same strip. If no pair shares a clear advance, the overlap stays as it was and the window says so.

The person picks an instrument from the open folder. The strip draws that scale’s tracks, and the same tracks are drawn on the film inside the capture window. Changing the instrument does not resample the pixels. The inverted-view flag does what the book window does with it, which is to move the reference edge and leave the track axis where the scale put it. It does not mirror the JPEG. Image flip is only **Flip**.

**Fit to holes** reads the current frame inside the capture window, finds the first and last hole rows, and moves Origin and Width so those rows sit on the first and last tracks. **Fit two holes** asks for a click on a hole of the first track, then a hole of the last track, and does the same placement. The handles stay draggable afterwards. **Focus grid** gives the film the picture column, with the tracks and the handles, so that placement can be judged and corrected. **Leave focus** returns the film and the strip.

The normalized strip has time horizontal and the carton width vertical. The tile side is the width-handle length in pixels, rounded, and at least 1. One pixel is `scale width / tile side`, from [`StripGeometry`](../../crates/aprint-kernel/src/imagery.rs). A status line shows that side, the millimetres per pixel, and the length implied by the stepped frames and the overlap.

A tile side above 800 pixels asks before writing, the same threshold as [F-75](#book-edges). **Reduce to 800** is the primary answer. **Keep this height** writes the strip at the width-handle length. Cancel writes nothing. Reducing multiplies travel, overlap, and tile side by one factor, `800 / tile side`, so a pixel stays square and one pixel is still `scale width / tile side` on the new side.

The handles, the rectangle, and the arrow are drawn on the frame the screen already has. Moving them does not decode the film again. While they move, the lower view is that one frame warped into its place, at about the height of the preview rather than the full tile. That live warp is only a stand-in. Once the handles have stopped, a worker replaces it with the reconstruction of every kept frame, averaged the same way as the written image, at the height of the strip pane. That reconstruction is shown as it is built: each kept frame is laid on the strip as soon as it is decoded. A newer change of the handles, the overlap, or the frame step abandons a reconstruction that has not finished and starts it again. The person can keep moving the film and the handles while it runs. **Write book image** is the full strip at the tile side, and that write runs to the end.

**Write book image** is the one primary action. It stays disabled, with the reason, until the video, the first frame, the three handles, and an instrument are set. No instrument in the folder is its own reason. The person chooses a path. The file is a `.bookimage`; the extension is added when it is missing. The tool writes every stepped frame into square JPEG tiles, then writes a `.book` of the same name on that instrument, with the file stem as the title, the instrument name on the book, and no holes. It opens that book. The paper is at least `tile count × scale width` long, so the whole strip is on the page. Each tile is one scale-width square, drawn under the track lanes and under the holes, and only the tiles in view are decoded ([F-74](#background-on-the-open-book)). Each of those tiles counts as one shape. The book file does not contain the JPEG. The strip stays with that book: another open book does not show it. A command that attaches an existing `.bookimage` to a book the person already has is still [F-73](#background-on-the-open-book).

The handles, frame step, overlap, flip, video path, and instrument are stored beside the `.bookimage`, in `{name}.bookimage.capture`, so the tool can reopen them. The file is text, version 1, one field on each line: `origin_x`, `origin_y`, `travel_x`, `travel_y`, `width_x`, `width_y`, `overlap_px`, `frame_step`, `flipped` (`0` or `1`), then `video` and `instrument` as the rest of their lines. **Open mapping** reads that file, selects the instrument by name, and opens the video. **Save mapping** writes it and does not build the strip. It is not a second primary action.

Cancel, and closing the window during a write, stop the write and delete the partial zip. That file is not opened.

Camera capture and merging a folder stay [F-53](machines.md) and [F-54](machines.md). A four-corner keystone is not this function. The old scanner measured the advance with keypoints. This window measures the horizontal translation of two warped kept frames, and does not link OpenCV.

## What the editor reuses

Recognition does not grow a second hole editor. Strokes, candidates, and the book are all [`Hole`](../../crates/aprint-kernel/src/book.rs) values in millimetres and microseconds. The canvas keeps using `hole_rect_mm` and `hit_hole`. Validate is one [`Edit`](../../crates/aprint-kernel/src/command.rs), so undo and redo are the stack the book already has.

The types live in `aprint-kernel` (`imagery`). They hold no pixels and open no files, so the wasm build and the native trainer call the same functions.

| Type | Role |
|---|---|
| `StripGeometry` | Tile side, tile count, millimetres per pixel, which tiles cover a view |
| `CaptureWindow` | Origin, travel, and width handles, the frame step, and the overlap. No pixels. Flip is which side of travel the width handle is on |
| `track_band_percent` | Training band (perforation width) or reader band (inter-track slot), flipped when the scale is inverted |
| `StripEdges` | The two edge polylines, in strip millimetres, and the reverse-reference flag. `across_at` interpolates both edges |
| `Sample` / `SampleSet` | A stroke is a `Hole`. A rectangle is a millimetre box. `can_train` requires one paper sample and one hole sample. The stroke-length label sums strokes only |
| `ColumnReader` | One column of per-track averages. A hole that stays on across a tile boundary is one hole. `finish` runs at the end of the strip |
| `keep_long_enough` | Drops holes shorter than the minimum. Equal to the minimum stays |
| `replace_all_holes` | Removes the book’s holes and adds the kept ones. Events are not in the edit |

Edge finding and the warp that fills a tile from those polylines stay in the recognition crate. They consume frames or tiles and they write pixels. The kernel only stores the marks and reads columns of numbers.

## Background on the open book

[F-73](#background-on-the-open-book) is a command on the book window and the same picture the recognition dock loads. The photograph is a layer under the holes. The usual tools still hit-test holes: create, cut, select, delete, paste, space, scale, the playhead, and play-at-time. The image does not become a hole and it is not written into the `.book`.

The scale’s inverted-view flag flips the vertical axis of the picture, the same way a hole’s track is flipped. Zoom, pan, and fit move the picture with the strip. Fit still sizes the strip to the window height, as [F-20](book.md) states, and time is scrolled.

[F-74](#background-on-the-open-book) is the index that makes a long carton cheap to show. The visible time span, widened the same way the hole query is widened while the view is dragged, maps to a range of tile indices. Only those JPEGs are decoded. Tiles outside the window stay on disk. A small cache keeps the tiles just off screen so a short pan does not read them again. Recognition walks the same index and processes the visible tiles first, then the rest. Stopping recognition drops the work that has not finished. Tiles already drawn stay.

On the canvas each visible tile is one textured rectangle, counted in the shape total the display HUD already records. The paint path does not clone the book and does not decode a tile that the index left out.

## Disk

[F-55](#disk). From the welcome screen the person picks a photograph and an instrument. The wizard then asks for geometry, in this order:

1. At least five points around the center hole.
2. Several points on the outer rim.
3. The ellipse of the first track, inside the rim.
4. One point on the line where the music starts.

Finish opens a new book on that instrument. The book has no holes. A 500 by 500 crop of the photograph is the cover. The photograph is unwrapped into a strip: angle zero is the start point, the inner ellipse is the first track, the outer ellipse is the far edge, and that strip is attached as the background for [F-56](#on-the-open-book). The person can edit holes on that image immediately. The wizard does not invent holes.

The Java unwrap multiplies the measured radius by `0.6` to choose the pixel size. That factor is checked in the validation fixtures. It is not frozen until a fixture disk unwraps onto the scale’s width without stretching a known hole.

## Book edges

[F-75](#book-edges). From the welcome screen the person picks a photograph and an instrument, then marks the two long edges of the carton. Each edge is a polyline. A control reverses which edge is the reference. A TIFF is stored as a `.bookimage` with the carton turned so time runs horizontally. A picture taller than 800 pixels may be reduced to a height of 800 before that, and the person is asked. A `.bookimage` is used as it is: its edges have already been matched to the scale width.

Finish opens a new empty book on that instrument. Each tile is warped so the band between the two polylines fills the tile height. The inverted-view flag of the scale and the reverse-reference control together decide whether the strip is flipped. The straightened tiles are the `renormed` family, attached as the background. Hole editing works on that empty book the same way as [F-73](#background-on-the-open-book).

## On the open book

[F-56](#on-the-open-book). A dock on the book window, titled Book recognition. It has four pages: load, recognition, result, and display.

**Load.** Opens a `.bookimage`, a recognition folder, or a PNG or JPEG, as [The strip image](#the-strip-image) states. Close image clears the picture, the candidate holes, and the training samples. The book is unchanged.

**Samples.** Two classes. A hole sample is drawn in green. A paper sample is drawn in red. Each class has a stroke tool and a rectangle tool. The stroke tool uses the create gesture of [F-62](book.md): a drag along a track, ignored when it is shorter than two screen pixels. The rectangle tool stores a rectangle in millimetres on the strip. The labels show the total length of each class in millimetres, summed from the strokes. Rectangles count toward the picture the trainer sees and are not part of that millimetre total. While a sample tool is the current tool, the book’s own create and select tools are off. Choosing a book tool again leaves the samples on screen. The book’s holes are drawn in yellow on top of the samples while the overlays are visible.

**Models.** Two methods.

- Machine learning, selected by default. The person marks at least one paper sample and one hole sample. Launch trains on those regions and then classifies every tile. A saved model from this studio can be loaded instead of training again. A Weka `.model` file from the Java studio is not a file this program reads.
- Grey threshold, for a high-contrast scan. The person sets a threshold from 0 to 255, step 5, default 127. A pixel at or above that grey level is the hole class. The same run-length reader used by the learned method turns that mask into holes.

Launch asks for both classes when the learned method has no paper sample or no hole sample, and it does not start. The book’s holes are not an input of the classifier unless the person has drawn them again as samples.

**Reader.** The classifier paints a label image. The hole class is bright and the paper class is dark. For each column and each track, the reader averages the label across the track’s slot (one inter-track height, centered on the track axis, flipped when the scale is inverted). The slot is a hole while that average stays above 50, on the 0–255 label image. A run of such columns is one hole: start at the first column, length through the last. Time per pixel is the scale conversion of `scale width / tile side`. A hole that crosses a tile boundary stays one hole. The Java reader closed the hole at the edge of each tile and opened another; that split is a defect and is not the result.

**Overlay.** Candidate holes are blue. They are not book holes. Launch clears the previous candidates and fills the overlay as tiles finish. The visible tiles are classified first. A progress label shows the percent done, or “not running”. Stop aborts the rest. Display of the overlays starts off. Loading, a sample tool, or launch turns it on. One slider fades the photograph against the label image. Another fades the book’s own holes. Hiding the overlays leaves the book editable on the plain strip.

The learned method’s training regions are the hole strokes, the paper strokes, and the rectangles, mapped to pixels with the track width (half a track width each side of the axis), not the wider slot the reader uses. Inverted view flips that band.

## Validate

[F-76](#validate). Copies the candidate holes into the book. A spinner sets the minimum length in millimetres, from 0 to 10, step 0.1, default 3. A candidate shorter than that minimum is dropped. Equal to the minimum is kept. The copy removes every current hole and adds the kept candidates, as one undo step. Events stay. Redo restores that book. The overlay is left as it was, so a second validation with another minimum replaces the holes again and is a second undo step.

## What this version does that we do not copy

- The recognition-project browser (new project, open project, a folder of pictures) is not loaded at startup. [Availability](availability.md) already lists it. It is not built.
- A Weka `.model` is not loaded. The model file this studio saves is the one [Library](#library) names.
- Holes are not split at tile boundaries.
- Fiji, ImageJ, and the trainable-segmentation plugin are not linked.

## Crate

`aprint-recognition` is added when [F-55](#disk), [F-56](#on-the-open-book), [F-75](#book-edges), and [F-76](#validate) are implemented, as a default feature of `aprint-app`, under [Rules](../00-rules.md). It does not depend on egui. The dock and the wizards are panels in `aprint-app`.

The crate owns:

- unwrap a disk photograph into a strip, given the center, the two ellipses, and the start angle;
- warp a tile between two edge polylines;
- turn a tile or a video frame into one grey average per track;
- the threshold method and the learned method chosen by the bake-off.

It calls `ColumnReader`, `keep_long_enough`, and `replace_all_holes` in the kernel. It does not keep a second copy of that math.

It does not own the window, the undo stack, or the JPEG bytes of a `.bookimage`.

### Imagery in the kernel

The types in [What the editor reuses](#what-the-editor-reuses) are already in `aprint-kernel`. Reading the zip is still `aprint-formats`: open a `.bookimage`, report `StripGeometry` from the first tile’s side and the entry count, and return one JPEG by index (`image_{index:04}.jpg`). Writing a `.bookimage` from a single photograph (the TIFF path of [F-75](#book-edges)) lives there too. The studio decodes the JPEGs the index names, caches a few textures, and paints them in `paint_book` under the holes. A tile the index did not name is not decoded.

Video demux and native H.264 decode are `aprint-frames`. It returns frames and does not depend on the kernel. Opening a file reads the sample index and does not decode a picture. A later call decodes only the sample it names, from the previous keyframe when the decoder is not already sitting on that sample. [F-78](#video-to-book-image) is `aprint-scan`: it turns those frames into square tiles and reads and writes the capture file. It does not depend on egui. `aprint-formats` owns the zip, including a writer that adds one JPEG at a time and deletes the file if it is dropped before it finishes. The native studio calls both crates. They are not features of `aprint-app`. The wasm build of `aprint-frames` parses the same container and does not decode. WebCodecs is still the decoder for a browser window, and it is not linked in this cut. The kernel does not depend on either crate. `aprint-video` remains the scrolling-book movie export and does not decode carton clips.

[F-73](#background-on-the-open-book) and [F-74](#background-on-the-open-book) can land before `aprint-recognition` exists. They are the part the book uses with no model.

## Library

The Java method is a balanced random forest on local pixel filters (Trainable Weka Segmentation’s defaults: Gaussian blur, Sobel, Hessian, difference of Gaussians, membrane projections), two classes, class balance on, then the run-length reader above. The panel does not enable the rest of the Fiji filter list.

| Role | Library | Why |
|---|---|---|
| Bake-off, not shipped | `scikit-learn` `RandomForestClassifier` and `scikit-image` filters | Same kind of model as the Weka forest. Trains outside the studio. Writes ONNX |
| Shipped runtime, if that forest wins the gate | `ort` (ONNX Runtime, MIT) inside `aprint-recognition` only | Loads the ONNX file. The kernel and the studio do not depend on it |
| Shipped runtime, if a native library is refused | `smartcore` random forest (Apache-2.0) | The same features, trained in Rust. Slower to fit. No Python in the product |
| Threshold method | `image`, already allowed for instrument pictures | Grey level and the run-length reader. No model |
| Video container | `mp4`, pure Rust, MIT | Demux on native and on wasm. No pixels |
| Video pixels, wasm | WebCodecs through `web-sys` | The browser decodes the H.264 samples. No codec in the wasm binary. Not linked in this cut |
| Video pixels, native | `openh264`, BSD, built from source | The standalone trainer and the native studio. The build does not download Cisco’s binary |
| Held back | A small U-Net, also exported to ONNX and run with `ort` | Tried only when the forest loses the gate on the hard fixtures |
| Left out | Fiji, ImageJ, Weka, OpenCV, ffmpeg | The first three are the Java stack. OpenCV and ffmpeg do not build for the wasm studio |

The model file is an `.onnx` document produced by the bake-off, or a `smartcore` forest if that runtime is the one that shipped. It is not a Weka `.model`.

## Validation before the recognizer

The recognizer crate and the learned model are not started until the gate below accepts a method. The kernel types, the background image, and the standalone trainer do not wait on that gate.

### Synthetic fixtures

Small `.bookimage` files committed with the tests, each with the hole list that painted it. These are the F1 gate. They do not depend on a machine.

| Fixture | What it checks |
|---|---|
| Clean | Dark rectangles on light paper, one scale, several tracks, lengths from 2 mm to a few centimetres |
| Low contrast | The same holes with noise and a weak edge |
| Light holes | Holes lighter than the paper, the high-contrast scan case |
| Inverted view | The scale’s inverted-view flag set, holes on known tracks |
| Tile boundary | One hole whose time span crosses a tile edge. The truth is one hole |
| Short hole | A hole under 3 mm. The overlay must contain it. [F-76](#validate) with the default minimum must drop it |
| Disk unwrap | A synthetic ring with one known hole. After unwrap, that hole sits on the expected track and time |
| One-frame MP4 | A tiny H.264 file committed with `aprint-frames`. Demux reports one video sample. Native decode returns the painted size. The wasm build parses the same bytes and stops before WebCodecs |

### Contribution library

`/home/use/aprint_contributions` holds real carton pictures and clips. It is not copied into this repository, and a test that needs it is ignored unless `APRINT_CONTRIBUTIONS` is set to that directory. `cargo test --workspace` stays green without it. Nothing in the suite hardcodes the path.

| Set under that directory | Use |
|---|---|
| `bob/*.bookimage` and the `.tiled` folders beside them | Tile count, JPEG entry names, open one tile by index. `jevaisvalser.bookimage` is the first strip |
| `reginald/Ampico 57135 Concert Waltz.tif.bookimage` | A pianoroll scan. `reginald/cis_mirror` is the high-contrast case |
| `plf/2021-04_numerisations/<tune>/` | A clip and a `.bookimage` of the same carton (Constantinople, Les pantins, A Barbizon, Au son des mandolines) |
| `valdo/video/*.mp4` | H.264, 640×480. Demux and one decoded frame |
| `tests/test_movies/` | Short clips for the video-input smoke test |

A contribution file that has a `.book` beside it is scored with the metrics below. A file with no hole list is a smoke test: the zip opens, the tile count matches `image_NNNN.jpg`, a video demuxes, and the reader returns a finite hole list. A smoke test does not decide the gate.

### Standalone trainer

`aprint-recognize` is the terminal player. It stays open: `threshold`, `decision`, `min`, and `polarity` read the same picture again, and a line of marks shows where the kept holes sit. `holes` and `tracks` list them. `save` writes a `.book`. It calls `ColumnReader` and `keep_long_enough`.

```text
aprint-recognize --contributions "$APRINT_CONTRIBUTIONS" \
  --image bob/jevaisvalser.bookimage --gamme some.gamme
aprint-recognize carton.bookimage --tracks 27 --once --tiles 2
aprint-recognize --preset numerisations
```

The terminal plays the grey-threshold method. `--model` is accepted and ignored, with a note that a learned model is not loaded yet. `--truth some.book` prints precision, recall, F1, and the median length error. `--min-f1` exits with status 1 when that F1 is lower. `--save` writes the kept holes. A video path waits for `aprint-frames`. The wasm studio does not ship this binary.

`aprint-recognize-gui` is the window on the same pictures. **Open book image…** reads a `.bookimage`, or a PNG or JPEG. A `.book` beside that file supplies the scale and the truth holes when it is there. The left panel is five tabs, in the order of the work: Picture, Scale, Labels, Train, Book. The person paints hole and paper labels (or stamps the truth holes and fills the unmarked track bands with paper), then **Train and read** fits a small pixel network by backpropagation. The learn panel offers four models. The default is 5×5 contrast: the centre, the inner mean, the window mean, and the change across five pixels, because a faint hole is wider than one pixel and only slightly lighter than the paper. The other choices are 3×3 contrast, a 3×3 patch of grey samples, and a 5×5 patch. `HoleModel` is what a fit is for: a probability image. `HoleTrainer` is the fit itself. Weights are `f32`. The fit reads the probability image with the same column reader. The picture can show the pixels above the decision, the track columns the scale accepts, or the holes kept, so a flood of holes can be traced to the labels or to that column reader. The score is precision, recall, F1, and the median length error, using truth holes that overlap the loaded tiles. `--preset numerisations` opens Les pantins from `2021-04_numerisations` and loads every tile of the book image, joined into one strip. The studio toolbar pans and zooms that strip, and training uses labels anywhere on it. `--tiles` keeps a shorter prefix. The carton list and scoring every carton stay off unless `--test-cartons` is passed, or that preset is used. The fit stays in memory. Tools → Recognition opens an empty window, and the person opens a book image. A gamme from a `.gamme` or an instrument bundle places the tracks, and an inverted gamme flips track 0 to the other edge for both the reader and the holes drawn on the carton. Scanned from the end reverses the strip along its length: the first tile of the file moves to the right, and the beginning of the carton is on the left. Paint and the book holes stay on the same paper. Truth holes stay in the book's own time. The `.bookimage` file has no flag for this; the choice is on the recognition window and applies to every carton opened while it is on. Save book writes those holes and that gamme. It does not write the ONNX file the bake-off owns. The window is the `aprint-recognize-gui` binary of the studio crate, and Tools → Recognition opens the same one. In that embedded window, Open in the book window copies the current book into the main window, so the usual tools edit those holes. The standalone trainer has no main window and does not show that button. The wasm studio does not ship this window.

### Metrics

Match a predicted hole to a ground-truth hole on the same track when the intersection of the two time spans divided by their union is at least 0.5. Unmatched predictions are false positives. Unmatched truth is a false negative. Report precision, recall, and F1 on that matching, and the median absolute error of the length in millimetres. A truth hole that crosses a tile and is returned as two holes counts as a miss, even when the two pieces would have matched.

The threshold method is the baseline. It may use a polarity flag (dark holes or light holes) chosen once per fixture, because the person sets that threshold by eye. The learned method does not get a polarity flag: the samples are the only hint.

### Gate

Train the forest on a handful of paper rectangles and hole rectangles taken from the clean fixture, the way the dock does, and apply it to every fixture. Accept it when all of these hold:

- on Clean, Tile boundary, and Inverted view, its F1 is at least the baseline’s;
- on Low contrast and Light holes, its F1 is strictly higher than the baseline’s;
- Tile boundary is one hole in the prediction;
- Short hole is present before the 3 mm filter and absent after it.

If the forest fails, train the U-Net on the same samples and the same gate. If that also fails, [F-56](#on-the-open-book) ships the threshold method only, and the learned page stays out until a later gate passes. The numbers of the run that decided this are written under this heading when the bake-off is done.

### Order of work

1. Kernel imagery. Done. `cargo test -p aprint-kernel` covers the visible tiles, the inverted training band, a hole that crosses a tile, `finish` at the end of the strip, the minimum length, `replace_all_holes` leaving events in place, and edge interpolation.
2. `aprint-frames`. In place for the native decoder. Opening a file reports the sample count before any picture is decoded. Native decode returns the painted size of the sample that was asked for. The wasm build parses the same container and does not call a decoder. An ignored test decodes one frame of `valdo/video` when `APRINT_CONTRIBUTIONS` is set. WebCodecs is the browser decoder when a wasm window needs pixels, and it is not linked yet.
3. `aprint-formats` reads and writes a `.bookimage`. The writer can add one tile at a time and removes the file if the write does not finish. `aprint-scan` stitches three synthetic frames, writes them, and reads tile 1 back through that reader. An ignored test opens `bob/jevaisvalser.bookimage` from the contribution library.
4. The book window paints the strip [F-78](#video-to-book-image) just wrote, under the track lanes and under the holes ([F-74](#background-on-the-open-book)). Tiles are decoded off the paint timer, and the HUD counts one shape per visible tile. Hit-testing and undo still apply to the book. A command that opens any `.bookimage` on a book the person already has is still [F-73](#background-on-the-open-book). Sample strokes and candidate holes go through `hole_rect_mm` and `hit_hole`.
5. `aprint-recognize`, the standalone trainer. The grey-threshold player is in place: a terminal session retunes the cutoff on one picture, and `--once` prints a single result. The window `aprint-recognize-gui`, a binary of the studio crate, paints labels, fits a pixel network by backpropagation, and scores the loaded tiles. Synthetic fixtures with `--truth` and `--min-f1` are next, then the ignored contribution commands.
6. The bake-off, outside the workspace crates. The gate is recorded here.
7. `aprint-recognition`: threshold, the accepted model, disk unwrap, edge warp, and video frames fed through the same reader. Tests use the fixtures and do not open a window.
8. The dock and the two wizards. [F-78](#video-to-book-image) already writes the book image from the native studio. [F-77](#video) recognizes that strip. Validate is one undo step, events unchanged, and a candidate under the minimum stays out of the book.
