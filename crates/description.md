# crates

Cascade's code, one crate for each job.

| Crate | What it does |
| --- | --- |
| `app/` | The program itself (`cascade-engine.exe`): the launcher, which keeps it up to date, and the editor it starts in a window of its own; and the player (`cascade-player.exe`), which plays a game with neither. |
| `game/` | The running game, apart from the editor and from drawing: entities, levels, input, collisions, clips, tile maps, undo, and the bridge game code calls the engine through. |
| `pack/` | A finished game's files in one: written by an export, read by the player. |
| `sound/` | Sound: WAV and Ogg Vorbis files read within limits, sounds made from a few numbers, the sound card (or silence without one), previews, and the game's sounds and music. |
| `physics/` | Bodies that fall, stack, roll, swing and break, worked out by Cascade's own engine, apart from entities and Cas. |
| `blocks/` | Shapes a level is drawn out of: made of flat faces, pulled about, cut out of each other and joined. |
| `models/` | 3D models read from glTF and OBJ files into triangles, materials and pictures. |
| `physics3d/` | The same in 3D, by an engine of its own that shares only plain sums with 2D's. |
| `render/` | Draws a level into an off-screen picture the window shows: 2D's sprites, seen through a camera, and 3D's solid shapes in the light of a sun. |
| `updater/` | Finding, downloading and checking new builds of Cascade on GitHub, and starting their installer. Used only by `app`. |
