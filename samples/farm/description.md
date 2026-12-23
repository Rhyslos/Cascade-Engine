# The sample farm

Milestone 5's farming game, growing slice by slice: a small farm, and a town beside it. Open it in the editor with File › Open (or `cascade-engine samples/farm`), and press Play: W, A, S and D walk, E (or Space) uses what's held on the cell in front and talks, Q swaps between the hoe, the seeds and the watering can, M lists the saved mornings to load, and L loads the last.

**The way through:** dig a cell of grass, plant it and water it, and sleep at the house's door. The night grows what was watered and saves the morning; watered three days, a turnip is ripe. The road east leads to the town: Mira looks after the flowers and takes a turnip a day, and Tom buys turnips and sells seeds in his shop, from 9 to 17 on every day but Sunday. Both go about their day by the timetable, finding their own way, round the flower bed.

**Played by a test:** `playthrough.txt` is a week of that as input; `crates/app/src/editor/headless.rs` plays it and checks what happened came in order. By hand: `cascade-engine --play samples/farm --inputs samples/farm/playthrough.txt`.

| File or folder | What it's for |
| --- | --- |
| `Farm.cge` | The project: 320 by 180 pixels, 16 to a unit, 60 ticks a second; its tags, actions and speakers. |
| `Farm.clevel` | The farm: the ground, what's built and grown on it, the farmer, the bed and the gate to the town. The fence is one rail and one corner, turned. |
| `Town.clevel` | The town: Mira, Tom, the places they go, and the doors. |
| `Shop.clevel` | The inside of Tom's shop. |
| `Timetable.ctable` | Where Mira and Tom are, by day and hour. |
| `code/` | The game code. |
| `art/` | The pictures, the sprite sheet, the tile map and the clips. |
| `screens/` | What's drawn over the game. |
| `sounds/` | Each place's tune. |
| `talk/` | The conversations. |
| `tools/` | The scripts that make the rest, and the play-through. |
| `playthrough.txt` | The way through, as input to `--play`. |
| `.gitignore` | Leaves out what the editor keeps beside a project (`.reports/`, `.saves/`) and Python's caches. |
