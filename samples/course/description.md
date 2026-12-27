# The sample course

A 3D level to walk through, for trying how the ready-made character goes. Open it in the editor with File › Open (or `cascade-engine samples/course`), press Play and click the game: W A S D goes, Space jumps, C crouches, and the mouse looks round.

Ahead are three flights of stairs, low, middle and high, with a slope down behind; to the left of them slopes, the last too steep to climb, a beam between, and posts to jump along to a lookout. To the right are crates from light to too heavy, and a pool with a slope into it and a raft. Behind the start are walls to slide along, ice, and a roof to bump into, and far left rough ground. A lift goes up to the lookout, another across in front of the walls, and a turntable goes round: they take him along. By the turntable are a roof too low to walk under, and a block that presses what's in its way on a wall.

**Tried by a test:** `crates/game/src/character3_tests.rs` walks it.

| File or folder | What it's for |
| --- | --- |
| `Course.cge` | The project: in 3D, 60 ticks a second. |
| `main.clevel` | The level: the hero with his camera, and the course in groups. |
| `code/` | The lift, which the ferry and the presser go by too, and the turntable. |
| `tools/` | The script that writes the level. |
| `.gitignore` | Leaves out what the editor keeps beside a project (`.reports/`, `.saves/`). |
