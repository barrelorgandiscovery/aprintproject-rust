# Repository catalog

The studio, the model editor, and Lua scripts all need the names and scales of the open repository. Those lookups stay in memory. Samples, pictures, bundle scripts, and the SoundFont are loaded only when one instrument is heard, shown, or edited.

The files themselves are [Objects and files](functionnalities/objects.md). The folder layout is [Workstation](functionnalities/workstation.md).

## The three layers

```mermaid
flowchart TB
  folder["Folder on disk<br/>bundles, .gamme, scales/, instruments/, scripts/"]
  catalog["Catalog in memory<br/>names, descriptions, paths, scales"]
  full["Full bundle, one instrument<br/>samples, picture, bundle scripts, SoundFont"]

  folder -->|"load once when the repository opens"| catalog
  folder -->|"load when that instrument is heard, shown, or edited"| full
  catalog -->|"scale and name lookups"| screens["Lists, model editor, Lua repository_*"]
  full --> hear["Playback, picture, instrument editor"]
```

| Layer | What it holds | Where it lives |
|---|---|---|
| Folder | `.instrumentbundle` files, loose `.gamme` files, `scales/`, `instruments/`, `scripts/` | Disk, or the browser’s downloaded bundle bytes |
| Catalog | Instrument name, description, bundle path, and the scale of each instrument; loose scales | Memory, for as long as that repository is open |
| Full bundle | WAV samples, picture, MIDI import and export scripts, generated SoundFont | Loaded for one instrument, on demand |

A paint, a combo box, a model-editor pin, and `repository_scales()` read the catalog. They do not open a zip.

## What the catalog keeps

For each instrument:

- the name and description from `instrument.properties`
- the scale stored in the bundle
- the path or file name of the bundle

Loose `.gamme` files and `scales/*.gamme` are catalog entries too. A scale name that appears twice is kept once: loose scales first, then instrument scales.

The catalog does not keep sample bytes, picture bytes, bundle scripts, or SoundFont bytes.

A bundle whose scale cannot be read is left out of the catalog. A missing picture or a missing sample does not remove the instrument from the list. The error is reported when that picture or those samples are asked for.

## When each load happens

```mermaid
flowchart TD
  start["A screen or a script needs repository data"]
  need{"What is needed?"}
  catalog["Read the in-memory catalog"]
  scaleFile["Read that .gamme file"]
  samples["Read samples of that one instrument"]
  picture["Read image.jpg of that one instrument"]
  scripts["Read the bundle MIDI scripts"]
  font["Reuse the cached SoundFont, or build it from those samples"]

  start --> need
  need -->|"names, descriptions, scales"| catalog
  need -->|"scale editor opens a .gamme"| scaleFile
  need -->|"play, WAV, Ogg, movie"| samples --> font
  need -->|"show a picture"| picture
  need -->|"instrument editor sounds or scripts"| samples
  need -->|"MIDI import or flat export"| scripts
```

### Catalog load

The folder is read into the catalog only when:

- the studio opens a repository, or reloads it after an import, a save, or a restore
- the standalone model editor starts with `--repository`
- a host is pointed at a repository folder (`FolderHost::new`, `set_repository`)
- the browser studio finishes receiving a bundle and adds it to `MemoryLibrary`

```mermaid
sequenceDiagram
  participant App as Studio or model editor
  participant Folder as Repository folder
  participant Catalog as In-memory catalog
  participant UI as Lists, pins, scripts

  App->>Folder: open or reload
  Folder-->>Catalog: names, descriptions, paths, scales
  UI->>Catalog: scale names, one scale, instrument names
  Catalog-->>UI: values from memory
  Note over UI,Catalog: a frame, a script call, and a graph run do not rebuild the catalog
```

`InMemoryModel` is that snapshot for the pipeline hosts. The studio keeps the same snapshot in `scales` and `instruments`, and copies it into `SessionBinding` before the model editor draws.

The catalog is replaced as a whole when the repository is reloaded.

### Scale load

A scale is read from disk in two cases:

- as part of the catalog load
- when the scale editor opens a standalone `.gamme`

Every later use of that scale — new book, book window, concentrator ports, distributor ports, `repository_scale`, `repository_instrument_scale` — clones or borrows the catalog copy.

The model editor never needs samples or pictures. A concentrator or a distributor asks the host for one scale by name.

### Full bundle load

One instrument’s full bundle is opened when the application needs more than the catalog.

| Need | What is read | When |
|---|---|---|
| Hear a book, export WAV, Ogg, or a movie | Samples, then the SoundFont built from them, or the cached `.cache` bank | The instrument is chosen for playback or export |
| Show a picture | `image.jpg` inside that bundle | New book cards, the instrument definition, the instrument editor |
| Edit sounds or scripts | Samples and the bundle scripts | The instrument editor opens that bundle |
| MIDI import or flat export | The import or export script stored in the bundle | That conversion runs |

```mermaid
sequenceDiagram
  participant Book as Book window
  participant Catalog as In-memory catalog
  participant Bundle as One instrument bundle
  participant Cache as SoundFont cache
  participant Player as Playback

  Book->>Catalog: scale of the chosen instrument
  Catalog-->>Book: scale
  Book->>Cache: bank for that bundle digest
  alt cache hit
    Cache-->>Player: SoundFont bytes
  else cache miss
    Book->>Bundle: read samples
    Bundle-->>Book: WAV samples
    Book->>Cache: store the bank built from those samples
    Cache-->>Player: SoundFont bytes
  end
```

The SoundFont cache beside the repository is reused when the bundle digest still matches. Building the bank again reads the samples of that one instrument.

`Library::read_samples`, `read_picture`, and `read_soundfont` are the full-bundle calls. `MemoryLibrary` keeps the downloaded zip bytes and uses the same split: catalog fields at insert, samples and picture when asked.

## Who reads which layer

```mermaid
flowchart LR
  catalog["Catalog"]
  full["Full bundle"]

  studio["Studio lists, new book, capture"] --> catalog
  studio -->|"picture on a card"| full
  play["Playback and audio export"] --> catalog
  play --> full
  editor["Instrument editor"] --> catalog
  editor --> full
  model["Model editor"] --> catalog
  lua["Lua repository_*"] --> catalog
  gamme["Scale editor on a .gamme"] --> gammeFile["That .gamme file"]
```

| Caller | Catalog | Full bundle |
|---|---|---|
| Studio instrument list, new book scale, capture, recognition | Yes | Picture, when the card or the definition shows it |
| Book playback and audio export | Scale from the catalog | Samples and SoundFont of the chosen instrument |
| Instrument editor | Name, description, scale | Picture, samples, scripts of the open bundle |
| Standalone model editor, studio model editor | Yes, through `InMemoryModel` or `SessionBinding` | Never |
| Lua `repository_*` | Yes | Never |
| Scale editor on a `.gamme` | The opened file | Never |

## Catalog read

A catalog load opens each bundle and reads `instrument.properties` and the `.scale` entry. It does not decompress WAV samples, the picture, or the scripts.

```mermaid
flowchart LR
  zip["instrumentbundle zip"]
  props["instrument.properties"]
  scale[".scale"]
  skip["samples, picture, scripts"]

  zip --> props
  zip --> scale
  zip -.->|"left unread until a full-bundle call"| skip
```

`read_bundle_from` today still walks every zip entry and decompresses it, then keeps only the properties and the scale. The catalog snapshot in `InMemoryModel` stops the model editor from repeating that walk on every pin. The remaining cost is paid once per catalog load. The next change to the repository reader is to skip those unused entries, so opening a repository costs the catalog and not the samples.

## Refresh

Saving an instrument, importing a bundle, or restoring shipped files reloads the catalog. The instrument being heard then rebuilds or reuses its SoundFont from the new bundle.

A file dropped into the folder by another program appears after the next reload. The open catalog is the list the windows use until then.
