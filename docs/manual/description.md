# docs/manual

The manual: how to use Cascade, a page for each part, and Cas for beginners. `tools/user-guide` builds it into the one page **Documentation** opens. `_template.md` says how a page is written. What game code can use is kept in one place, `docs/game-code.md`, which is a chapter too: a page here teaches, and links to it for the rest.

Tests hold it to the truth: every example in Cas loads, and the first chapter's code is its finished level's (`crates/game/src/manual_tests.rs`); every link and picture is there (`tools/user-guide/tests`).

| File or folder | What it's for |
| --- | --- |
| `SUMMARY.md` | The contents: every chapter, in its group and order, and the guide's first words. A new page goes in here. |
| `_template.md` | The shape of a page, and how its Markdown becomes the guide. Copy it for a new page. |
| `pictures/` | The pictures, all taken by `tools/guide-pictures`. |
| `first-level.md`, `interface-tour.md`, `concepts.md`, `projects.md` | The chapters under **Start here**. |
| `view.md`, `level-list.md`, `properties.md`, `library.md`, `saved-entities.md`, `saving-and-undo.md`, `playing.md`, `finding-problems.md`, `project-settings.md`, `exporting.md` | The chapters under **The editor**. |
| `sprites.md`, `sprite-sheets.md`, `tile-maps.md`, `colliders.md`, `zones.md`, `character.md`, `paths.md`, `camera.md`, `draw-order.md` | The chapters under **Building a level**. |
| `clips.md`, `skeletons.md`, `effects.md`, `moments.md`, `light-trails-palettes.md`, `sound.md` | The chapters under **Movement and sound**. |
| `screens.md`, `conversations.md`, `languages.md`, `tables.md` | The chapters under **Words and menus**. |
| `game-code-basics.md`, `cas.md`, `code-page.md`, `links.md`, `flows.md`, `stopping-code.md` | The chapters under **Game code**. |
| `moving-a-player.md`, `enemies.md`, `health-coins-hud.md`, `levels-and-saving.md` | The chapters under **How to**. |
| `shortcuts.md` | The chapters under **Reference**. |
| `physics.md` | Bodies that fall, stack and roll: weight, materials, settling, looking back. |
| `joints.md` | Doors, bridges and carts, and carrying things. |
| `areas.md` | Wind, water, gravity and pulls, strands of grass and rope, and blasts. |
| `breaking.md` | Entities and tiles that break, and people who fall limp. |
