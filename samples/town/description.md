# The sample town

Milestone 3 played through: a strip of village green where you walk up to people and talk to them. Open it in the editor with File › Open (or `veer-game-engine samples/town`), and press Play: W, A, S and D walk, and Space (or E, or Enter) talks and moves a conversation on.

**The way through:** walk east to Mira by her roses and talk: she's glad of a new face. Offer to help in her garden. Walk on to Tom, who asks you to take Mira some seeds; say yes. Walk back to Mira: the seeds option, locked before, can be chosen now, and she's fonder of you for it. Each conversation's choices and branches are conditions and effects in game code (`Village`), and the lines are in English and Norsk.

**Played by a test:** `playthrough.txt` is that way through as input, a line a step; `crates/app/src/editor/headless.rs` plays it and checks the story came out right (Mira's hearts 3, the seeds given), so the sample keeps working as the engine changes. By hand: `veer-game-engine --play samples/town --inputs samples/town/playthrough.txt`.

| File or folder | What it's for |
| --- | --- |
| `Town.vge` | The project: 320 by 180 pixels, 16 to a unit, 60 ticks a second; the tag Player; the actions Move (A, D, W, S and the arrows) and Accept (Space, E, Enter); English and Norsk; the speakers Mira and Tom, each with a portrait. |
| `level.vlevel` | The level: the green and its fences (a tile map that's its own collider), the hero, the camera that follows them and stays inside the fences, and Mira and Tom, each with a zone to talk in. |
| `talk/` | The conversations. |
| `text/` | The lines in each language. |
| `art/` | The pictures. |
| `code/` | The game code. |
| `tools/` | The script that makes the pictures, project file and level. |
| `playthrough.txt` | The way through, as input to `--play`. |
| `.gitignore` | Leaves out what the editor keeps beside a project (`.reports/`, `.saves/`) and Python's caches. |
