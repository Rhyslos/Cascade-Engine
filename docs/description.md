# docs

Notes about building Cascade.

| File | What it's for |
| --- | --- |
| `manual/` | The manual: the user guide's chapters, from a first level to every part of the editor and Cas. |
| `design/` | Mock-ups the project lead signed off, one folder each (`design/description.md`). |
| `alpha-1.md` | The roadmap from 2026-12-10 (Alpha 1): eight milestones, from Firefight to the farming and life game, then visual scripting, sound and game feel, each feature with why a game needs it. |
| `rebuild.md` | Roadmap alpha, the first roadmap, kept as it ended (pull request 205): the order Cascade was rebuilt in, feature by feature; its open items moved to `alpha-1.md`. |
| `parts-bin.md` | Where each part comes from in the earlier engine, Solis, and whether to copy it, cut it down, rebuild it or leave it behind. |
| `no-ui-yet.md` | Tools the engine already has with no way, or only part of one, to use them in the editor: set nowhere, game code only, numbers only, key only, or only at one moment. Each says where the tool lives, so a UI is built on it rather than making it again. Kept current with every change. |
| `choices-to-review.md` | Choices made while building without the project lead to ask, each with what was chosen, the alternatives and why, for the project lead to review. |
| `scale.md` | The sizes Cascade is built towards, the scale check's numbers at each stage's end, and what's built measured against them: what already fits and what will need work, with when. |
| `game-code.md` | Game code's library: what Cas code can use in the engine (its entity, input by the game's actions, its clips, its tile map's tiles, what blocks where, moving against colliders, line traces, trigger zones, the camera, data tables, ticks, random numbers), kept apart from the Cas language itself. A chapter of the user guide too, so every example in it is checked (`crates/game/src/manual_tests.rs`). |
| `farming-recipes.md` | The same for a farming and life game: a calendar, crops, an inventory, a shop, friendships and schedules. |
| `recipes.md` | Game code every platformer writes for itself, ready to copy: health, hazards, checkpoints, things to collect, doors with keys, platforms that crumble, going back to the last landing, and a camera that only rises. Each block a whole file; a test loads them together and plays them (`crates/game/src/recipes_tests.rs`). |
| `command-line.md` | What the program does from a command prompt: `--check-project` (with `--smoke` to play the game a moment too) and `--play` with a script of input. |
| `description.md` | This file. |
