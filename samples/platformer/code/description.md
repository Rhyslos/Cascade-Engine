# code

The sample platformer's game code. Most is the manual's recipes (docs/recipes.md), copied unchanged but for importing from `code/health`; the rest is this game's own.

| File | What it's for |
| --- | --- |
| `health.cas`, `hazard.cas`, `checkpoint.cas`, `coin.cas`, `door.cas` | The recipes: Health and Died, Hazard (the spikes, and the slime's touch), Checkpoint, Player and Respawn, Coin and the Purse, Key, Keyring and Door. |
| `hero.cas` | The hero: its clip as it stands, runs, jumps and swings, mirrored the way it runs; Attack swings the sword, and what its hitbox strikes is hurt. The ready-made character does the running and jumping. |
| `slime.cas` | The slime: it goes when its Health runs out. Its path and its Hazard do the rest. |
| `goal.cas` | The goal: reaching it says the level is complete, with how many coins were found. |
