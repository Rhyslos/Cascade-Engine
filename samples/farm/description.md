# The sample farm

Milestone 5's first slice: a few days on a small farm. Open it in the editor with File › Open (or `cascade-engine samples/farm`), and press Play: W, A, S and D walk, E (or Space) uses what's held on the cell in front, Q swaps between the hoe, the seeds and the watering can, M lists the saved mornings to load, and L loads the last.

**The way through:** dig a cell of grass, plant it and water it. Sleep at the house's door (E): the night grows what was watered, dries the soil and saves the morning. Watered three days, a turnip is ripe on the fourth: E picks it, whatever is held.

**Played by a test:** `playthrough.txt` is four days of that as input; `crates/app/src/editor/headless.rs` plays it, checks three turnips are picked, then the last morning loaded and picked again. By hand: `cascade-engine --play samples/farm --inputs samples/farm/playthrough.txt`.

| File or folder | What it's for |
| --- | --- |
| `Farm.cge` | The project: 320 by 180 pixels, 16 to a unit, 60 ticks a second; its tags and its actions. |
| `level.clevel` | The level: the ground, what's built and grown on it (three tile maps), the farmer, the bed's zone, the day and the camera. The fence is one rail and one corner, turned. |
| `code/` | The game code. |
| `art/` | The pictures, the sprite sheet, the tile map and the clips. |
| `screens/` | What's drawn over the game. |
| `tools/` | The script that makes everything but the code and the play-through. |
| `playthrough.txt` | The way through, as input to `--play`. |
| `.gitignore` | Leaves out what the editor keeps beside a project (`.reports/`, `.saves/`) and Python's caches. |
