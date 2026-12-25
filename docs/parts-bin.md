# Moving parts from Solis to Cascade, as cheaply as possible

*Written before the rebuild began. Some parts it leaves behind have come since: the launcher and updater, the scale check, and the user guide's builder.*

The earlier engine, Solis, is about 230,000 lines of code (and 100,000 of tests) in 18 crates. This note says, part by part, whether to **copy it**, **copy and cut it down**, **rebuild it with the old one beside you**, or **leave it behind**, and how to do each cheaply.

## Two findings that decide most of the cost

**1. Solis's data files are written in the old Lust.** Tile maps, tilesets, tags, languages, clips and modules are all Lust files, read through the old Lust compiler (the `level` crate's `lust_data.rs`). Cascade's language is new, so none of those readers can come across as they are.
- **The cheapest way out:** give Cascade one plain text format for its data files from the start, with no language behind it, and write each reader small when its feature arrives.
- Solis already has a plain format for settings (`key = value;`, in `level/src/settings.rs`) that doesn't need Lust. It can be the model, or a standard format such as TOML (Solis already uses it for some files) can do the job.
- Levels themselves (`level/src/text.rs`) use their own text, not Lust, so they can come across.

**2. Almost everything sits on `reflect`.** `reflect` holds Solis's component descriptions, file versions and upgraders, checksums, and test helpers. It's built for promises Cascade has dropped for now: old files always opening, and the same game on every PC.
- **The cheapest way out:** don't bring it. When a copied part leans on it, replace that lean with a plain Rust struct and `serde`, or a few lines of Cascade's own.
- This one choice is what turns "copy and fix" from painful into easy for most crates.

## Part by part

The 2D/3D column matters until you've chosen: 3D-only parts are worth nothing if Cascade stays 2D.

| Part (Solis crate) | Size | What it is | 2D/3D | Move it by | Notes |
|---|---|---|---|---|---|
| Text layout (`ui`) | 7,000 | Words wrapped, shaped and aligned in fonts; screens' text | Both | **Copy** | Depends on nothing else in Solis. Bring it whole when screens need text. |
| Input (`input`) | 2,800 | Keys, mouse, gamepads, actions | Both | **Copy, cut `reflect`** | Small and clean. Actions-as-names come back with the language. |
| Picture loading (`assets`) | 4,800 | Reading pictures (and 3D models) | Both | **Copy and cut** | Keep the picture path; leave model import and mesh packing behind. |
| Project and files (`asset_db`) | 6,200 | Projects, stable IDs, watching files change, the bin | Both | **Copy and cut** | Keep IDs and file watching; leave upgrades and backups. |
| Drawing (`render`) | 7,600 | The renderer: sprites, pixels, screens, picking, 3D models and light | Both | **Copy and cut** | For 2D, keep `sprites`, `pixel`, `ui`, `pick`, `target` and the frame; leave `gpu_model`, `lighting` and `environment`. The 2D lights can come back later from the same files. |
| Sprites and animation (`animation`) | 3,700 | Clips, frames, directions, looks, events, animators | Both | **Copy and cut** | Clips are read from Lust files: new small readers. |
| Tiles (`tiles`) | 4,200 | Tile maps, tilesets, painting rules | 2D | **Copy and cut** | Same: the logic comes across, the file readers are rewritten small. |
| Sound (`sound`) | 5,800 | Playing sounds, sound events, the mixer | Both | **Copy and cut** | Start with "play a sound"; the mixer and reverb later. |
| The level (`level`) | 16,900 | Entities, reversible edits and undo, levels as text, modules | Both | **Copy the core, rebuild the rest** | `document`, `edit` and `history` (undo) are some of the best code Solis has: copy them. Modules, tables and the Lust readers come later or are rebuilt. |
| The running world (`world`) | 5,700 | Entities while playing, on several cores | Both | **Rebuild** | Built for determinism on several cores. Cascade's is much simpler: one core, a plain list of entities. Use the old one as a reference. |
| Physics (`physics`) | 3,700 | A 3D physics engine in its strict, same-on-every-PC mode | Mostly 3D | **Rebuild** | For 2D, the cheapest is often simple boxes and tile collisions written for Cascade, or a 2D physics library. The old code shows how the pieces connected. |
| Game code (`script`) | 23,600 | Lust 2 running on Luau, the engine's calls, states, timers | Both | **Rebuild** | Tied to the old Lust everywhere. Keep as references: the list of engine calls and the design rules for them, and how timers, states and events worked. |
| Translations (`translations`) | 1,600 | Languages and translated lines | Both | **Copy later** | Self-contained; needed with dialogue. |
| The editor (`editor`) | 101,400 | Every panel, tool and window | Both | **Rebuild the shell, copy the parts** | See below. |
| The program (`app`) | 20,200 | Starting up, the window, play mode, the command line | Both | **Rebuild** | Start tiny: a window that runs the editor. Copy pieces (`--play`, `--check-project`) when wanted. |
| 3D shapes (`mesh`) | 8,800 | Brushes, shape editing, 3D meshes | 3D | **Leave behind** | Only if Cascade goes 3D. |
| Updater (`updater`) | 1,300 | Updating the program | Both | **Leave behind for now** | Later, when the game is shared with others. |
| Descriptions (`reflect`) | 2,300 | Component descriptions, versions, checksums | Both | **Leave behind** | See finding 2. |

### The editor, the biggest piece

At 101,000 lines, the editor can't move whole, and shouldn't. The cheapest route:
1. **Rebuild the shell** on the same UI library Solis uses, laid out to the project lead's G layout design (`docs/design/g-layout/`, which comes across as the reference).
2. **Copy the shared parts first:** `editor/src/widgets` (3,700 lines) holds the one button, text box, number box, rename, dropdown with search and the facing pad. They're the uniformity rule already built, and they make every later panel cheaper.
3. **Then copy panels one at a time**, each as a feature when it's asked for, cut down to that feature: the viewport, Properties (`inspector.rs`, 1,000 lines), the Library (3,700), tile painting, the frames tab, the atlas cut.

## How to move one part (the routine)

For each feature the project lead asks for:
1. **Find it** through Solis's READMEs: each crate's and each folder's says what every file does.
2. **Copy only the files that feature needs** into the right Cascade crate.
3. **Cut until it builds.** Make it compile by deleting what the feature doesn't need (`reflect`, checksums, several cores, upgraders, 3D), not by adding code. Replace what's still needed with the smallest plain version.
4. **Bring the tests that prove the feature**, cut the same way, and leave the rest.
5. **Write the folder's `description.md`**, then the project lead tries it.

Each copied part should come out at well under half its old size. Most of what's cut is determinism, versioning, Lust and 3D.

## Leave behind entirely, for now

Determinism (the two-PC check and checksums), the scale check, file upgrades and backups, the user guide's generator and pictures, the launcher and updater, the Rust and Lua game languages, and everything 3D. They stay in Solis's repo, ready to be copied when a game needs them.

## What the first features would copy

| Feature | From Solis |
|---|---|
| A window with one sprite | `app`'s window setup (cut to nothing else), `render`'s sprite path, `assets`' picture loading |
| The camera | `render`'s frame and target; the 2D camera from `world` as a reference |
| Input | `input`, nearly whole |
| Cutting pictures from a sheet | `editor`'s atlas cut, with a new small file reader |
| Tile maps | `tiles`' logic, `render`'s tile drawing, a new small reader |
| The editor shell | The G layout design and `editor/src/widgets` |
