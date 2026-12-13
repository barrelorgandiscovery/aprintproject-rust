# Workstation

[Index](README.md).

The studio keeps an application folder named `aprintstudio` in the user home (`aprintstudio-beta` for a beta build). The properties file sits beside that folder. The folder is created the first time the studio runs. It holds:

- **The repository.** A flat directory of `.instrumentbundle` files. When no path is stored, that directory is `private` inside the application folder. Each bundle is one instrument and contains the scale, the samples, the picture, the name, the description, and the MIDI import and export scripts, as defined in [Objects and files](objects.md).
- **The SoundFont cache.** A sibling of the repository, named with the repository folder’s name plus `.cache`. Each generated SoundFont in that folder is named from its bundle and its digest.
- **Public instruments.** Bundles downloaded into `bwebrepository`, a different folder from `private`. Extra warehouse addresses, when configured, land under `additionalrepositories`.
- **Quick scripts.** `quickscripts/*.aprintbookgroovyscript`, the book scripts of [Scripts and search](scripts.md). A preference can point this folder elsewhere. This studio stores its Lua book scripts in `scripts/` inside the repository, beside the instrument bundles, as [Book scripts](../07-book-scripts.md) specifies. It does not read `quickscripts`.
- **Search index.** `searchindex`, once a work folder has been chosen for [F-47](scripts.md).

The scale editor still opens and saves standalone `.gamme` files. Those files are imported into a bundle; they are not the listing of the repository. For every loaded instrument the studio adds a translation named `Midi vers` plus the scale name. That translation is computed from the scale when the instrument is loaded. It is the translator [F-32](hearing.md) uses.

The instrument list can be filtered by name. On the cover-flow chooser every space-separated word must appear in the name. In the management window one substring is enough. Matching ignores case. A bundle whose samples cannot be read is left out of the list.

The original studio opens one window per book. Several books can be open, each with its own view, selection, playhead, and undo. Each book’s view is specified in [Book window](book.md).

Language, window appearance, and the MIDI output are chosen in Options. Changing the language or the appearance asks for a restart. The MIDI output takes effect for the next playback.

| Id | Function | Slice |
|---|---|---|
| F-14 | Remember the repository folder of instrument bundles, create `private` when no path is stored, and keep the bundles, the SoundFont cache, the quick scripts, and the warehouse copies under the application folder | First cut |
| F-15 | List the instruments in the repository and in the warehouse folder, each with the scale inside its bundle, and filter the list by name. A bundle whose samples cannot be read is left out | First cut |
| F-16 | Restore scales shipped inside the application | Absent |
| F-17 | Keep several books open, each with its own selection, playhead, and undo | First cut |
| F-18 | Choose the language (English, French, German, Italian, Spanish, or the machine default), the appearance, and the MIDI port | Later |
| F-19 | Download public instrument bundles from the online warehouse into `bwebrepository`. The first launch asks. The warehouse address shipped with this version is the Barrel Organ Discovery instrument list | Later |

This version’s menus do not offer a command to change the repository folder or to restore a set of shipped scales. No scale archive is loaded at startup. [Availability](availability.md) records that.
