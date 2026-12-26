# crates

Cascade's code, one crate for each job.

| Crate | What it does |
| --- | --- |
| `app/` | The program itself (`cascade-engine.exe`): the launcher, which keeps it up to date, and the editor it starts in a window of its own; and the player (`cascade-player.exe`), which plays a game with neither. |
| `game/` | The running game, apart from the editor and from drawing: entities, levels, input, collisions, clips, tile maps, undo, and the bridge game code calls the engine through. |
| `pack/` | A finished game's files in one: written by an export, read by the player. |
| `sound/` | Sound: WAV and Ogg Vorbis files read within limits, sounds made from a few numbers, the sound card (or silence without one), previews, and the game's sounds and music. |
| `physics/` | Bodies that fall, stack, roll, swing and break, worked out by Cascade's own engine, apart from entities and Cas. |
| `render/` | Draws the 2D world: sprites, seen through a camera, into an off-screen picture the window shows. |
| `updater/` | Finding, downloading and checking new builds of Cascade on GitHub, and starting their installer. Used only by `app`. |
