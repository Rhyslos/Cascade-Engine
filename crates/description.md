# crates

Cascade's code, one crate for each job.

| Crate | What it does |
| --- | --- |
| `app/` | The program itself (`cascade-engine.exe`): the launcher, which keeps it up to date, and the editor it starts in a window of its own; and the player (`cascade-player.exe`), which plays a game with neither. |
| `game/` | The running game, apart from the editor and from drawing: entities, levels, input, collisions, clips, tile maps, undo, and the bridge game code calls the engine through. |
| `pack/` | A finished game's files in one: written by an export, read by the player. |
| `sound/` | Sound: WAV and Ogg Vorbis files read within limits (never crashing on a damaged one), the sound card (or silence when there's none), the Library's preview, and the game's sounds and music. Remade from the earlier engine's, keeping only what Cascade needs. |
| `render/` | Draws the 2D world: sprites, seen through a camera, into an off-screen picture the window shows. |
| `updater/` | Finding, downloading and checking new builds of Cascade on GitHub, and starting their installer. Used only by `app`. |
