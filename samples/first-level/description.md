# The first level

The level the manual's first chapter makes (`docs/manual/first-level.md`), made by following it in the editor: a player that runs and jumps, a slime that walks back and forth and hurts, coins, and a door to a cave. Tests hold its code to the chapter's, and play it (`crates/app/src/editor/headless.rs`), so change the two together.

| File or folder | What it's for |
| --- | --- |
| `Hollow.cge` | The project, as New project makes it, with the tag Player. |
| `main.clevel`, `Cave.clevel` | The first level and the cave its door leads to. |
| `Ground.cmap` | The tile map both levels are painted with. |
| `Player.centity`, `Slime.centity`, `Coin.centity` | The saved entities, each started from its template. |
| `Hud.cscreen` | How many coins were found, at the top left. |
| `Hero.cas` | Turns the player and keeps its hearts. |
| `Hurts.cas` | On the slime: hurts the hero that touches it. |
| `Door.cas` | Takes the player to another level. |
| `art/` | The pictures and the tiles' sprite sheet. |
| `playthrough.txt` | The way through, as input to `--play`. |
| `.gitignore` | Leaves out what the editor keeps beside a project. |
