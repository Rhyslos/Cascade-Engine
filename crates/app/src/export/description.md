# app/src/export

Making a finished game of a project.

| File | What it's for |
| --- | --- |
| `mod.rs` | A project read and checked for an export, choosing what goes in, and writing its pack. |
| `settings.rs` | How one of a project's exports is made. |
| `guess.rs` | About how big a game will be and what's left out, without making it. |
| `uses.rs` | Which of a project's files its game needs, found by the IDs, places and names in the others. |
| `pictures.rs` | Pictures made ready: their edges cut, and those seen together put on sheets. |
| `contents.rs` | What goes in: each kind of file as the player reads it, the code compiled, and what the game knows of itself. |
| `program.rs` | The game's program given its icon, name and version, and signed. |
| `trying.rs` | Trying a finished game: started by itself in each way of drawing it may use. |
| `making.rs` | The finished game: a folder, one file or a zip, made whole beside the last one, then put in its place. |
| `report.rs` | What making it did, in words, a line for each thing. |
| `tests.rs` | The tests. |
