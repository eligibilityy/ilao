# File Search keeps its own index when Everything isn't running

File Search used to need Everything, so a new user had to install another app first. Now, when Everything isn't running, ilao reads the user's home folder and the other built-in drives itself and keeps the names in memory, inside its own process. It skips folders full of files nobody looks for by name, such as `AppData` and `node_modules`. Windows tells it about later changes. When Everything is running, ilao asks it instead and keeps no index.

## Considered Options

- **Windows' search index:** nothing to build, and it's what Vicinae does on Windows. On the PC we measured, finding text in the middle of a name took 1.2 to 15 seconds.
- **Reading the drive's master file table:** Raycast does this, and it reads a whole drive in seconds. It needs admin rights, and it's only worth it for whole drives. Without the skipped folders there are few enough files to read them normally.
- **A separate indexing process or a database:** Raycast and Vicinae have one or both. Our index takes about 11 MB for 177,000 items. A search takes under 1 ms for a word and less than 20 ms for a single letter, so neither pays for itself.
- **Saving the index to disk:** it would be ready at once, but it can be out of date. Reading again took between 0.4 and 8 seconds.

## Consequences

- File Search doesn't cover the whole PC without Everything. The user can add folders in Settings.
- Both sources share the skipped folders, the matching and the order, so results are alike with and without Everything.
- Besides "settings changed" (ADR-0007), the core now tells a Plugin when it's turned on or off, because a disabled File Search must stop reading files. TypeScript Plugins aren't told, since none needs it yet.
- Windows doesn't report changes reliably on USB and network drives, and watching one would keep it from being ejected. ilao reads those again when the user searches, at most once a minute.
- Right after ilao starts, results can be incomplete, and Search Files says so.
