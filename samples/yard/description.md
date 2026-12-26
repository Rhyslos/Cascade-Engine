# The sample yard

A yard to play in, with everything the physics does in one level. Open it in the editor with File › Open (or `cascade-engine samples/yard`), and press Play: A and D run, Space jumps, E picks the nearest loose thing up and throws it, Q falls down limp, and the mouse drags anything loose.

**The way through:** over the pyramid of crates and the ball; off the seesaw, which throws the iron block; along the hanging bridge over the pool, or through the water; into the fan's wind and up to the hill; take a bomb, push the cart down the slope and throw the bomb at the brick wall; past the swinging axe, or not; to the blue flag.

**Played by a test:** `playthrough.txt` is that way through as input; `crates/app/src/editor/headless.rs` plays it. By hand: `cascade-engine --play samples/yard --inputs samples/yard/playthrough.txt`.

| File or folder | What it's for |
| --- | --- |
| `Yard.cge` | The project: 400 by 225 pixels, 16 to a unit; the tags Player, Loose and Axe; six materials; the actions Move, Jump, Grab, Flop and Drag. |
| `level.clevel` | The level: crates, a ball, a seesaw, a bridge of joined planks, water, wind, a cart, bombs, a wall whose bricks break, glass, an axe, a lift, a chain, grass and flags. |
| `art/` | The pictures, the hero's skeleton, and the ground's tiles. |
| `effects/` | A bomb's puff of smoke. |
| `moments/` | What a bomb is seen and felt by. |
| `code/` | The game code. |
| `tools/` | The script that makes the pictures, skeleton, tiles, project file and level. |
| `playthrough.txt` | The way through, as input to `--play`. |
| `.gitignore` | Leaves out what the editor keeps beside a project (`.reports/`, `.saves/`) and Python's caches. |
