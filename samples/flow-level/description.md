# The first level, made with flows

The same game as `first-level/`, with its code files made as flows instead: open `Hero.cflow` to see what a small, whole one looks like. A test plays both side by side, tick by tick (`crates/app/src/editor/headless.rs`), so change the two together.

| File or folder | What it's for |
| --- | --- |
| `Hollow.cge` | The project, with the tag Player. |
| `main.clevel`, `Cave.clevel` | The first level and the cave its door leads to. |
| `Ground.cmap` | The tile map both levels are painted with. |
| `Player.centity`, `Slime.centity`, `Coin.centity` | The saved entities. The slime's walking and the coin's counting are still the built-in code of their templates. |
| `Hud.cscreen` | How many coins were found, at the top left. |
| `Hero.cflow` | Turns the player, keeps its hearts, and is hurt by what has the flow Hurts. |
| `Hurts.cflow` | On the slime: how many hearts it takes. |
| `Door.cflow` | Takes the player to another level. |
| `art/` | The pictures and the tiles' sprite sheet. |
| `playthrough.txt` | The way through, as input to `--play`. |
| `.gitignore` | Leaves out what the editor keeps beside a project. |
