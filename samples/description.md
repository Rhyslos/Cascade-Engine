# samples

Small games made with Cascade's own tools, as anyone would make them: each is a project the editor opens (File › Open, or `cascade-engine samples/<name>`), and each is played from start to end by a test, so a change to the engine that breaks one fails the checks. They're examples, never part of the engine. The program carries them all for the launcher's Samples page, which tells of each in `crates/app/src/samples.rs`: a new one goes there too.

| Folder | What it is |
| --- | --- |
| `first-level/` | The level the manual's first chapter makes: a player, a slime that hurts, coins, and a door to a cave. |
| `flow-level/` | The first level again, its code made with flows, played tick by tick beside the other. |
| `platformer/` | Two rooms to run and jump through with a sword. Its hero uses the ready-made character; a platform and a slime follow paths; the rooms are camera areas; the sword's hitbox is on its swing's frames; spikes, a checkpoint, coins, a key and its door come from the manual's recipes. |
| `town/` | A village green to walk, and two people to talk to through the dialogue box. Conversations with branches, choices (one locked until you carry seeds), conditions and effects in game code, portraits, and lines in English and Norsk. |
| `farm/` | A farming game: a farm to dig, plant and water, and a town with villagers who keep a timetable, a shop with its hours, a dark mine of ten floors to dig and fight through, and a year of seasons and weather, played through. The light follows the clock, each place has its tune, and every morning is a saved game to load. |
| `yard/` | A yard to play in, with everything the physics does: crates, a seesaw, a hanging bridge, water, wind, a cart, bombs, breaking bricks, an axe, and a hero who falls down limp. |
| `pool/` | A 3D level: crates, planks, a log and a stone dropped into a pool, floating or sinking by how heavy they are. |
| `harbour/` | A 3D level of water that's only so much: a ship that floats by the air in its holds, a leak to sink it, a pump, and a cistern that fills a trough. |
| `playground/` | A 3D yard with everything the physics does, seen through your own eyes: balls and bombs to throw at a wall of bricks, a house that comes apart, panes, dominoes, a pool, a bridge and more; anything loose can be held or sliced. |
| `course/` | A 3D level to walk: stairs of three heights, slopes, a beam, posts to jump between, things to push, ice, rough ground, and a pool to swim across. |
| `workshop/` | A 3D level of joined things: a door that swings shut, a hanging bridge, a ball on a chain, a windmill, a lift, a cart on sprung wheels, and three limp people. |
| `wall/` | A 3D level: a heavy ball flies into a wall of 84 bricks, a log rolls off a ramp, and barrels stand by. |
