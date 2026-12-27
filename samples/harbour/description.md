# The sample harbour

A 3D level of water that's only so much, and runs. Open it in the editor with File › Open (or `cascade-engine samples/harbour`), press Play and click the game: W A S D goes, Space jumps, and the mouse looks round.

Ahead is a ship that floats by the air in its two holds. Go aboard over the gangway and down the ladder: it's dry in there, under the sea's level. **E** opens a leak in its side, or shuts it: water comes in, runs through the doorway between the holds, floats the cargo, and sinks the ship once there's enough of it. **P**, held, pumps it out again. To the right a cistern on posts runs out into a trough of ducks, by turns.

**Tried by a test:** `crates/game/src/tanks3_tests.rs` floats the ship, sinks it and pumps it out.

| File or folder | What it's for |
| --- | --- |
| `Harbour.cge` | The project: in 3D, 60 ticks a second, with a Pump button. |
| `main.clevel` | The level: the sea, a quay, the cistern and its trough, and the ship with its holds, cargo and leak. |
| `code/` | What opens and shuts openings, and the pump. |
| `tools/` | The script that writes the level. |
| `.gitignore` | Leaves out what the editor keeps beside a project (`.reports/`, `.saves/`). |
