# The sample playground

A 3D yard with everything the physics does, seen through your own eyes. Open it from the launcher's Samples page (or with `cascade-engine samples/playground`), press Play and click the game.

W A S D goes, Shift runs, Space jumps, C crouches, and the mouse looks round. **Left click** throws a heavy ball where the dot is, and **G** a bomb that goes off after a moment. **Right click, held,** takes hold of anything loose and carries it out in front; let go while turning, it's thrown. **F** slices what the dot is on, and **Q** slows the world down for three seconds.

Ahead is a wall of bricks and a house whose walls come apart where they're hit, with panes and a shelf of tins to its right. To the left is a pool with a raft and barrels. Round behind are dominoes, a seesaw, a tower with a ball on a chain beside it, a fan with balls dancing over it, logs held back by a board, a hanging bridge, and three sacks to hit.

**Tried by a test:** `crates/game/src/bodies3_tests.rs` lets it all come to rest, and has a ball go through the wall.

| File or folder | What it's for |
| --- | --- |
| `Playground.cge` | The project: in 3D, 60 ticks a second, with the buttons for throwing, holding and slicing. |
| `main.clevel` | The level: each thing to play with in a group of its own. |
| `Ball.centity`, `Bomb.centity` | What's thrown. |
| `code/` | What the hero's hands do, and what the ball and the bomb do. |
| `screens/` | The dot in the middle, and the keys along the bottom. |
| `tools/` | The script that writes the level, the ball and the bomb. |
| `.gitignore` | Leaves out what the editor keeps beside a project (`.reports/`, `.saves/`). |
