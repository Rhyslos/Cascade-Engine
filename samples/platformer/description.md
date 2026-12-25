# The sample platformer

Alpha 1's Milestone 2 played through: a hero with a sword runs and jumps through two rooms, from the start to the goal. Open it in the editor with File › Open (or `cascade-engine samples/platformer`), and press Play: A and D run, Space jumps, J (or the mouse's left button) swings the sword.

**The way through:** run over the first coin and through the checkpoint flag, jump the pit of spikes (a platform moves across it too), cut down the slime on patrol, ride the lift up to the ledge for the third coin and the red key, drop down, and the door opens for the key; the blue flag is the goal.

**Played by a test:** `playthrough.txt` is that way through as input, a line a step; `crates/app/src/editor/headless.rs` plays it (and checks the door holds without the key), so the sample keeps working as the engine changes. By hand: `cascade-engine --play samples/platformer --inputs samples/platformer/playthrough.txt`.

| File or folder | What it's for |
| --- | --- |
| `Platformer.cge` | The project: 320 by 180 pixels, 16 to a unit, 60 ticks a second; the tag Player; the actions Move (an axis: A, D, the arrows; S and Down for dropping through), Jump (Space) and Attack (J, the mouse's left button). |
| `level.clevel` | The level: its two rooms (camera areas), the ground (a tile map that's its own collider), the hero and the camera following it, and the things in the rooms. |
| `art/` | The pictures and animations. |
| `effects/` | What flies: the slime's splat, its drips, and the goal's cheer. |
| `moments/` | What's felt: the slime cut down, and the goal reached. |
| `code/` | The game code. |
| `tools/` | The script that makes the pictures, animations, effects, moments, project file and level. |
| `playthrough.txt` | The way through, as input to `--play`. |
| `.gitignore` | Leaves out what the editor keeps beside a project (`.reports/`, `.saves/`) and Python's caches. |
