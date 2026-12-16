# crates

Cascade's code, one crate for each job.

| Crate | What it does |
| --- | --- |
| `app/` | The program itself (`cascade-engine.exe`): the launcher, which keeps it up to date, and the editor it starts in a window of its own. |
| `game/` | The running game, apart from the editor: its clock (fixed ticks, 60 a second unless the game's settings say otherwise, the same on every computer), its input as named actions, its entities, with parents and children, found by where they are through a grid, levels saved as text, undo and redo, sprites' clips, tile maps and colliders (on 16 layers), moving against them, data tables, components written in code, seeded random numbers, and the bridge game code calls the engine through. |
| `sound/` | Sound: WAV and Ogg Vorbis files read within limits (never crashing on a damaged one), the sound card (or silence when there's none), the Library's preview, and the game's sounds and music. Remade from the earlier engine's, keeping only what Cascade needs. |
| `render/` | Draws the 2D world: sprites, seen through a camera, into an off-screen picture the window shows. |
| `updater/` | Finding, downloading and checking new builds of Cascade on GitHub, and starting their installer. Used only by `app`. |
