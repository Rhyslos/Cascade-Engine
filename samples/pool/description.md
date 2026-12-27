# The sample pool

A 3D level to try water in. Open it in the editor with File › Open (or `cascade-engine samples/pool`) and press Play: cork, wood and ice float each as deep as they should, brick and stone sink, and planks dropped on their edges lie down. Pick the water and change how **Heavy** or **Thick** it is, or have it **Flow**, and play again.

**Tried by a test:** `crates/game/src/areas3_tests.rs` runs the level until everything rests.

| File or folder | What it's for |
| --- | --- |
| `Pool.cge` | The project: in 3D, 60 ticks a second. |
| `main.clevel` | The level: a pool with its water, four crates of different weights, six planks, a buoy, a log and a stone. |
| `tools/` | The script that writes the level. |
| `.gitignore` | Leaves out what the editor keeps beside a project (`.reports/`, `.saves/`). |
