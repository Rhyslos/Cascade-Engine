# docs

Notes about building Cascade.

| File | What it's for |
| --- | --- |
| `manual/` | The manual: the user guide's chapters, from a first level to every part of the editor and Cas. |
| `design/` | Mock-ups the project lead signed off, one folder each (`design/description.md`). |
| `alpha-1.md` | The roadmap (Alpha 1): nine milestones, from Firefight to the farming and life game, then visual scripting, sound, game feel and finished games, each feature with why a game needs it. |
| `physics-plan.md` | The plan for Cascade's own physics: what it must be, its shape, one tick step by step, the hero, every step with the test that ends it, and what's left out. |
| `3d-plan.md` | 3D's first steps: how it's built beside 2D, and what's done, from drawing to a small game that plays. Read it before any work on 3D. |
| `3d-tools-plan.md` | All of 3D: the six things everything else stands on, where the rest of the physics fits, and the parts in order, up to a first-person sandbox and after. Read it before planning anything in 3D. |
| `physics-3d-plan.md` | The plan for physics in 3D, not started: what the studies and trials found, what's decided, the steps with the test that ends each, the gate between our own and the existing library, and what the project lead has chosen. |
| `rebuild.md` | The roadmap before Alpha 1, kept as it ended: the order Cascade was rebuilt in. |
| `parts-bin.md` | Where each part comes from in the earlier engine, Solis, and whether to copy it, cut it down, rebuild it or leave it behind. |
| `no-ui-yet.md` | Tools the engine already has with no way, or only part of one, to use them in the editor: set nowhere, game code only, numbers only, key only, or only at one moment. Each says where the tool lives, so a UI is built on it rather than making it again. Kept current with every change. |
| `choices-to-review.md` | Choices made while building without the project lead to ask, each with what was chosen, the alternatives and why, for the project lead to review. |
| `scale.md` | The sizes Cascade is built towards, the scale check's numbers at each stage's end, and what's built measured against them: what already fits and what will need work, with when. |
| `game-code.md` | Game code's library: what Cas code can use in the engine (its entity, input by the game's actions, its clips, its tile map's tiles, what blocks where, moving against colliders, line traces, trigger zones, the camera, data tables, ticks, random numbers), kept apart from the Cas language itself. A chapter of the user guide too, so every example in it is checked (`crates/game/src/manual_tests.rs`). |
| `farming-recipes.md` | Game code a farming and life game writes for itself, ready to copy: a calendar, crops, an inventory, a shop, friendships and schedules. |
| `recipes.md` | Game code every platformer writes for itself, ready to copy: health, hazards, checkpoints, things to collect, doors with keys, platforms that crumble, going back to the last landing, and a camera that only rises. Each block a whole file; a test loads them together and plays them (`crates/game/src/recipes_tests.rs`). |
| `command-line.md` | What the program does from a command prompt: `--check-project` (with `--smoke` to play a moment too), `--play` with a script of input, and `--export` to make the finished game. |
| `description.md` | This file. |
