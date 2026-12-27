# The sample wall

A 3D level to try the physics in. Open it in the editor with File › Open (or `cascade-engine samples/wall`) and press Play: a heavy ball flies into a brick wall, and a log rolls off a ramp. Pick the ball and change how fast it **Sets off**, how **Heavy** it is or its size, and play again.

**Tried by a test:** `crates/game/src/bodies3_tests.rs` runs the level until everything rests.

| File or folder | What it's for |
| --- | --- |
| `Wall.cge` | The project: in 3D, 60 ticks a second. |
| `main.clevel` | The level: a floor, a wall of 84 bricks, a ball and what stops it, two barrels, a ramp, a log and an egg. |
| `tools/` | The script that writes the level. |
| `.gitignore` | Leaves out what the editor keeps beside a project (`.reports/`, `.saves/`). |
