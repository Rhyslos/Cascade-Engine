# The sample workshop

A 3D level with everything joints do. Open it in the editor with File › Open (or `cascade-engine samples/workshop`), press Play and click the game: W A S D goes, Space jumps, Shift sprints, E picks up what's in front of him and throws it, and the mouse looks round.

To the right are crates to carry and throw, the last heavy enough to slow him. Ahead is a door on hinges that swings shut behind him, and past it a gate that opens and shuts by itself: stood under, or with a crate thrown in, it goes red and waits. To the left a bridge of planks hangs between two banks; to the right a heavy ball on a chain hangs by a wall of tins, and a windmill turns. Behind the start a lift slides up and down, a cart drives there and back on sprung wheels, and three limp people fall down some steps.

**Tried by a test:** `crates/game/src/joints3_tests.rs` plays it.

| File or folder | What it's for |
| --- | --- |
| `Workshop.cge` | The project: in 3D, 60 ticks a second. |
| `main.clevel` | The level: the hero with his camera, and what's joined, in groups. |
| `code/` | What turns the lift's and the cart's motors round, what moves the gate, and the hero's hands. |
| `tools/` | The script that writes the level. |
| `.gitignore` | Leaves out what the editor keeps beside a project (`.reports/`, `.saves/`). |
