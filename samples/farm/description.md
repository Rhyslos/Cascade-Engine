# The sample farm

Milestone 5's farming game, growing slice by slice: a small farm, a town beside it, and a mine under that. Open it in the editor with File › Open (or `cascade-engine samples/farm`), and press Play: W, A, S and D walk, E (or Space) uses what's held on the cell in front and talks, or swings the pick down the mine, Q swaps between the hoe, the seeds and the watering can, M lists the saved mornings to load, L loads the last, and O opens the options.

**The way through:** dig a cell of grass, plant it and water it, and sleep at the house's door. The night grows what was watered and saves the morning; watered three days, a turnip is ripe. Some days it rains, which waters the field, and in the winter it snows and nothing grows. A season is a week, so a year is 28 days. The road east leads to the town: Mira looks after the flowers and takes a turnip a day, and Tom buys turnips and sells seeds in his shop, from 9 to 17 on every day but Sunday. Both go about their day by the timetable, finding their own way, round the flower bed.

**The mine** is at the road's east end: ten dark floors, made afresh each day. Dig through the rock, strike the slimes before they leap, take the gems shining in it (Tom buys them), and find the ladder down; the one up leads back to the town.

**Played by tests:** `playthrough.txt` is a week of the farm as input, `year.txt` a year, and `mine.txt` the ten floors; `crates/app/src/editor/headless.rs` plays them all and checks what happened came in order. By hand: `cascade-engine --play samples/farm --inputs samples/farm/playthrough.txt`.

| File or folder | What it's for |
| --- | --- |
| `Farm.cge` | The project: 320 by 180 pixels, 16 to a unit, 60 ticks a second; its tags, actions and speakers. |
| `Farm.clevel` | The farm: the ground, what's built and grown on it, the farmer, the bed and the gate to the town. The fence is one rail and one corner, turned. |
| `Town.clevel` | The town: Mira, Tom, the places they go, and the doors. |
| `Shop.clevel` | The inside of Tom's shop. |
| `Mine.clevel` | The mine: its edges and ladders. Game code digs out every floor in it. |
| `Gem.centity`, `Slime.centity` | What the mine's floors are made with. |
| `Timetable.ctable` | Where Mira and Tom are, by day and hour. |
| `code/` | The game code. |
| `art/` | The pictures, the sprite sheet, the tile map and the clips. |
| `effects/` | Rain, its splashes, and snow, over the whole view. |
| `screens/` | What's drawn over the game. |
| `sounds/` | Each place's tune, and the sounds of its people and its air. |
| `talk/` | The conversations. |
| `tools/` | The scripts that make the rest, and the play-through. |
| `playthrough.txt`, `year.txt`, `mine.txt` | The week, the year, and the way down the mine, as input to `--play`. |
| `.gitignore` | Leaves out what the editor keeps beside a project (`.reports/`, `.saves/`) and Python's caches. |
