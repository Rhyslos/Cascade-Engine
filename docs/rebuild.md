# Rebuilding the engine (Roadmap alpha)

*Written before the rename (2026-12-16): "Veer" here is both the engine, now **Cascade Engine**, and its language, now **Cas** (game code files were `.vr`, now `.cas`). Kept as it was written.*

**Ended on 2026-12-10 with pull request 205.** The roadmap from here on is [alpha-1.md](alpha-1.md), which took over this page's open items: the slim ribbon, bones steps 2 to 4, and "After Firefight". All of them are built now; their ⬜ marks below are as they were. Step 52 (a game playable outside the editor) and the card battler come after Alpha 1.

Veer Game Engine (Veer for short) is built up from nothing, one feature at a time, copying working parts from the earlier engine, Solis, and cutting them down ([parts-bin.md](parts-bin.md) says what comes from where). Each step is one small feature in one pull request (or a few, for a big one), which the project lead tries when they choose, from its "How to try it" steps.

Solis keeps working meanwhile: games are made in it until Veer can do what they need.

## The stages

Each stage lists its features in order. The sizes are rough, about 20 to 40 minutes of building per feature.

**Each stage ends with a scale check** (PLAN.md, "Where it's headed"): the timed tests in `crates/app/src/scale_tests.rs` are run, new ones added for what the stage built, and the numbers go into [scale.md](scale.md). A slow spot is written down there; it's fixed when a game is held up by it, not before. Making games comes first.

**Status:** ✅ done · 🔨 being built · ⬜ to do. Only the next feature is planned in detail; the rest are one line each until their turn.

### Stage A: foundations (about 10 features)

Built properly from the start: everything stands on them.
1. ✅ The workspace and a window. With the launcher and its updates.
2. ✅ A picture loaded and drawn as a sprite. The test sprite is the little green slime, Veer's first mascot.
3. ✅ Many sprites drawn in batches, with layers and depth (Z), and sorting by feet for walking behind things.
4. ✅ The coordinate system: pixels per unit, the game's resolution, and how it scales to fill the window (pixel-perfect or smooth).
5. ✅ The camera: moving and zooming.
6. ✅ The frame loop and the game's time.
7. ✅ Input: keys, mouse, gamepads, and actions named by the game.
8. ✅ Entities with parents and children: a child moves, turns and flips with its parent.
9. ✅ Levels saved and opened as text.
10. ✅ Undo and redo of every change.

### Stage B: the editor (about 12 features)

11. ✅ The editor's shell, laid out to the project lead's design.
12. ✅ The shared parts: the button, text box, number box, rename, dropdown with search and the rest, used by every panel from here on.
13. ✅ The viewport: seeing the level, selecting and moving things.
14. ✅ The list of entities in the level, with parents and children.
15. ✅ Properties: an entity's components and their settings.
16. ✅ The Library: the project's files, with stable IDs, seeing changes made outside the editor.
17. ✅ Cutting pictures from a sheet.
18. ✅ Clips and frames: animations, with directions, looks and frame events.
19. ✅ Painting tile maps.
20. ✅ Problems: mistakes in the project, each pointing at its cause.
21. ✅ Play and stop in the editor.
22. ✅ Projects: making a new one and opening one.

**Stage B's review** (pull requests 35 to 55): every finding fixed, small ones included. Files are read with a size limit, the Library reads the folder on its own thread, tile map undo keeps only the chunks it touched, and Problems checks every level. The project lead's tries added: Properties editing everything picked, numbers in their own box, a colour picker, the view drawn finer when zoomed out, a hover outline and framing with `F`, the transform tools (Select, Move, Turn, Size), window sizes remembered, cutting pictures by hand, rectangle and line tile brushes, tile map files followed when moved, the Library deleting, moving and making folders, and projects renamed or deleted from their cards. **Stage B's scale check** is done ([scale.md](scale.md)).

### Stage B½: Veer, plugged in early (2 features)

So games are written in Veer from here on, and each feature after this gets its Veer calls as it's built, rather than all at once in stage D.

23. ✅ The bridge: Luau, which Veer is turned into, is added to the engine. Game code runs each tick and calls the engine through one fixed list of calls, starting with what exists (entities, their transforms and looks, input actions, the clock), with random numbers from the engine, seeded, and no reading the wall clock. Until step 24, it runs a hand-written Luau script: the lime slime's walk and jump, moved out of the engine's Rust. Play feels exactly as before. The script is never offered to game makers. Veer became Veer Game Engine in the same step.
24. ✅ The Veer language plugged in: `.vr` files compiled to Luau using the same calls, the engine giving Veer its library (`entity`, `Input`, the game's `Action`s; docs/game-code.md) as Veer's host, and ticks a second a game setting. The lime slime's script is rewritten in Veer, and the hand-written Luau one is deleted.

### The Home tab, as Solis's (slotted in before step 28)

The project lead asked for the Home tab to look and work exactly as Solis's (2026-12-03), with the visual review's problems fixed on the way: overlays covering each other, words cut off without "…", checkboxes hard to see when off, faint hover and focus, and counters coloured at zero. Each piece is checked against Solis's own pictures side by side. Nothing is shown that isn't built.
- ✅ The bottom panel's Console, and the panel folding with `Ctrl + Space` (pull request 87).
- ✅ Search for everything with `Space`, and the Console's command line (pull request 88).
- ✅ The tab bar as Solis's: the Home tab's look, the search placed between the tabs and the names, and a button folding the ribbon (pull request 90). Since 2026-12-19 there's one bar: the search and names are at the ribbon's right end, and the ribbon doesn't fold.
- ✅ Play, Pause and Step in a small strip at the ribbon's right, above the Properties column (pull request 91); then a bar sitting on Properties, as wide as it, in three equal cells, at the project lead's asking (2026-12-03).
- ✅ Create: Entity (an empty one, drawn as a small marker; step 31 brought forward), Sprite and Tile map.
- ✅ Grid and snapping: the ribbon's Grid, Snap to tiles and Pixel perfect; the grid drawn; moves snapping to it; the view's Lock X Y, Snap and Grid pills along its foot.
- ✅ The view's top pills: "2D · zoom" and Show (grid, colliders, the game screen's frame) at the left, the game's state at the right (taken away 2026-12-19: the play strip shows it).
- ✅ The Level list: Solis's header (search, fold all, count, menu), and each family on its own grey, a family inside a family a step lighter, a thin line between groups, indents and no tree lines (the project lead's choice).
- ✅ Properties as Solis's: its header, + Component, each card's ⋯ menu, and a Hints card.
- ✅ The status bar as Solis's: Saved, what's picked, snapping, the level and the version.
- ✅ The review's fixes in the shared parts: checkboxes with an outline that shows, hover and focus that show, counters quiet at zero, and long words ending with "…".

### Stage C: what games are made of (about 13 features)

25. ✅ Sprite animation while playing: clips, looks and frame events. The green slime becomes the placeholder picture: what a sprite shows when it has no picture yet, or its picture is missing.
26. ✅ Tile maps and tilesets while playing, with only the chunks in the camera's view drawn (view culling).
27. ✅ 2D colliders: boxes and tiles, solid or one-way, found through a grid of what's where, which also lets the view skip entities out of sight. Game code asks what blocks at a point (`Colliders.at`).
28. ✅ Moving characters against colliders, with knowing when they're on the ground: game code moves an entity by an amount and it stops against solid colliders, and against one-way ones only from above (`entity.move`), and asks whether it's on the ground, hit a wall or a ceiling. Colliders are on up to 16 layers, and two things block each other only on a layer they share. The test scene has ground, a step and one-way platforms to try it on. Its follow-ups, done while the systems are small (the project lead, 2026-12-03):
    - ✅ Dropping through one-way platforms: `entity.dropDown()`, the platforms it stands on letting it through until it has fallen clear of them. Down and Jump in the test scene.
    - ✅ Changing layers from game code: `entity.layers`, a list of layer numbers (1 to 16).
    - ✅ Moving platforms: a collider can carry what stands on it, however it's moved ("Carries what stands on it" on the Collider card). A lift goes back and forth in the test scene.
    - ✅ Family: an entity is never blocked by its parents or children, all the way up and down; brothers and sisters still block each other.
29. ✅ Free-form ground and edges, for hills and slopes: a collider can be a line of points, always stood on from above like a one-way platform, walked along up and down slopes as steep as 50° (a steeper one is a wall to a walker), edited a row per point on the Collider card. The test scene has a hill and a steep slope up to a ledge. Points dragged in the view come when a game asks.
30. ✅ Rays: "what's along this line". Line traces: `entity.lineTrace(from, to)` and `Colliders.lineTrace(from, to)` give the first collider along the line as a `Hit` (its point, normal, distance and entity), with optional layers, how one-way platforms are met, and an infinite setting. The test scene has a patroller that turns at a platform's edges by tracing lines.
31. ✅ An empty entity (built with the Home tab, above): Create › Entity makes an entity with only a name and a place, for grouping things under it or marking a spot. Drawn in the viewport as a small marker (it has no picture) so it can be seen and picked. Sound, which was here, moved after Firefight as its own milestone (the project lead, 2026-12-03).
32. ✅ Background layers moving at their own speed (parallax), against the game's camera, built after step 33, which it needs (the project lead, 2026-12-03): a sprite with a Parallax (+ Component › Parallax) scrolls with the camera at its own speed across and up, repeats across or up, and is drawn behind everything (the slowest furthest back) or in front. The test scene has far hills.
33. ✅ The camera following a target, and shaking: a camera is an entity (Create › Camera), the game looking through the one ticked Active; it follows an entity with a dead zone and smoothing and stays inside a tile map, set on its card; game code shakes it (`Camera.shake(intensity, seconds)`); while playing, the view looks through it. Built before step 32.
34. ✅ Saved entities: an entity saved to its own file with its children, and placed many times as copies linked to it, each with its own changes, and links inside it pointing at its own children (PLAN.md, "Things in a game").
    - ✅ 34a: entity files (`.entity`, the project lead's choice): File › New entity, or the Library's right-click, opens one in its own tab; whatever's made goes under its one entity; it saves as an `.entity` file with its own icon in the Library.
    - ✅ 34b: placing copies linked to the file (dragged from the Library), each keeping its own changes, the file's children grafted in when the level opens; Save as an entity file from a level (the Level list's right-click).
    - ✅ 34c: the Level list's link icon and greyed children from the file, which can't be changed in the level; Properties' Copy card listing what a copy changed, each with a reset, and Open the file.
    - ✅ Documents in tabs, at the project lead's asking (2026-12-03): several levels and entity files open at once, each on its own tab with its own undo, picking, view, changes not saved and game; a + after the last tab starts a new entity; opening a file opens a new tab, or brings its tab forward; each tab's × closes it, asking first if it has changes.
35. ✅ Data tables: rows and typed columns for a game's data, in a `.ctable` file, read by game code by name through Veer's own `attach` (`Item.IronSword.price`), checked before the game runs. Whole numbers, numbers, words and clips first; sound columns come with the sound milestone (the project lead, 2026-12-03).
    - ✅ 35a: tables in the engine (pull request 118): the table file, CSV and spreadsheet text, the project's tables in game code's library, and the test scene's own table (`walkers.ctable`: how fast its walkers walk).
    - ✅ 35b: the Table tab (pull request 120): a table opens on its own tab, edited like a spreadsheet (its keys, blocks copied and pasted, sorting and search for looking, CSV in and out); the Library makes new ones.

### Stage D: game code (about 13 features)

The bridge and the Veer language are already in (stage B½); each feature here adds its calls to them. **Reordered by the project lead (2026-12-03):** components in code come first, as everything after needs a project's own game code to run (until then only the test scene's does); trigger zones and high-resolution pixels moved here from stage C, triggers after events so they're heard as events. Steps 36 to 39 were renumbered so the list reads in the order they're built (before: 36 pixels, 37 triggers, 38 components, 39 events). **Adjusted after the health review (2026-12-04), left to Claude by the project lead:** Veer 0.20 already does three steps' worth (states with `enter`, `exit` and `stateTime`; timers with `after` and `every`; code for the whole game with `single module`), so states and timers became one small step of checks and docs, and game-wide objects gave way to changing levels, which every game on the "done" list needs and the list didn't have. The game's own input actions were added early, since every game gets only Move and Jump today and a combat game can't be made without more. Reading another entity's components joined making things (both are about other entities, and Veer's blueprints make it small), and the two screens steps became one. Before: 39 pixels, 40 states, 41 timers, 42 tags, 43 making things, 44 reading components, 45 projectiles, 46 game-wide objects, 47 screens, 48 screens reading tables, 49 saving, 50 to 52 the command line.

36. ✅ Components written in code, with their settings in Properties.
    - ✅ 36a: game code runs through Veer 0.20.1's host tools (`veer::host::Hosted`), with mlua only through `veer::mlua` and Luau built without its self-checks (pull request 124).
    - ✅ 36b: a project's `.vr` files run, a plain `module` in them a component: put on an entity with + Component's Game code or by dragging its file, saved in the level and in `.entity` files, its fields as settings in Properties (Solis's card, with sliders, tips and groups from Veer's hints), values kept when a field changes in code, mistakes in Problems before Play; New code in the Library; the test scene's code as components.
    - ✅ 36c: a `.vr` file saved while playing goes into the running game between ticks, keeping its values, the Console saying what changed.
37. ✅ Events: game code hears what happened, and sends its own, as Veer's own events (`event`, `link`).
    - ✅ 37a: the bridge split by area (pull request 129): `crates/game/src/bridge/`, one file per area, each holding its part of game code's library, its Luau and its Rust calls.
    - ✅ 37b: Veer 0.20.2's host tools (pull request 130): values from Properties given as Veer's own, values given back made with Veer's stable helpers, and code read once as the engine runs it. Asked for by the project lead between the split and events.
    - ✅ 37c: frame events as events (pull request 131): `link entity.Frame: onFrame;`, heard before `update`; `entity.heard` went (the project lead agreed, 2026-12-04).
    - ✅ 37d: landing, hitting a wall and a clip finishing (pull request 132): `entity.Landed`, `HitWall` and `ClipEnded`.
    - ✅ 37e: the game's own events (pull request 133): game-wide events across entities and files, and another entity's events linked through an `Entity`, tested and written up in docs/game-code.md's Events. Reaching another entity's modules waits for step 43.
38. ✅ Trigger zones: knowing when something walks in or out, heard as events.
    - ✅ Veer 0.20.3 (pull request 136): the engine's events sent with Veer's own `V.send_from`, and a line trace's `Hit` made with `V.attach_with`.
    - ✅ 38a: zones in the engine (pull request 137): a Zone on an entity (a box, on layers), saved in levels and copies; `entity.Entered` and `Exited` on the zone, `EnteredZone` and `LeftZone` on what walks in, heard at the start of a tick as frame events are; `entity.inside()`.
    - ✅ 38b: the Zone card in Properties (+ Component › Zone), the zone drawn teal in the view, and a sign in the test scene (pull request 138).
    - ✅ 38c: zones of many shapes, at the project lead's asking (2026-12-04): Box, Circle and Freeform in the engine and on the card (pull request 139); a freeform outline drawn point by point in the view, closed by clicking the first (140); and its points and the whole shape edited in the view (141): a point picked or dragged, added on an edge, deleted; the whole shape picked inside, moved, scaled by its corners, or deleted to draw a new one.
39. ✅ The Links tab, beside Properties: every link the selected entity is part of (what it sends and what it hears; an "All" switch for the whole level). Links are made there by picking an entity's event and a method on another entity's module, saved in the level and made by the engine at Play as if written in code. Links written in code (`link`) show there too, found by reading the code. A watcher checks every link whenever code, levels or files change, and a broken one (a method renamed, an event removed, an entity or file deleted) is marked on the link, the tab and the entity, and said in Problems with how to fix it, never dropped silently. The project lead's idea (2026-12-04); placed after trigger zones, the first thing to link (zone entered → door opens). Decided by the project lead (2026-12-04): it also shows what an entity points at (`Entity` fields set to other entities, its files: its saved entity file, clips, tables), and the watcher checks those too; a link written in code is only shown, and clicking it opens the code at its line; a broken link also pops up a short message the moment a change breaks it. Needs from Veer (tools, no language change): making a link from the host, and the list of links a program writes (which event, which method, which line).
    - ✅ Veer 0.20.6 first (pull request 142): an entity is Veer's own stand-in, with the engine's fields; options read with `V.option_path`; every event sent with `V.send_from`. The engine now uses only Veer's documented host tools, and Veer 0.20.4's links (`Hosted::link`, links in `veer info`) are ready for the tab.
    - ✅ 39a: links kept with the level (`[[entity.sends]]`), made at Play with Veer's `Hosted::link`, and broken ones said in Problems with the fix (pull request 144).
    - ✅ 39b: the Links tab beside Properties, showing what an entity sends, hears (links in code too) and points at, or every link in the level, with broken ones in red and the fix, and an × to remove a link (pull request 145).
    - ✅ 39c: + Link, a short form offering only methods that fit, with a handle to drag onto an entity in the view (pull request 146).
    - ✅ 39d: the watcher: broken links and missing files marked in the Level list, and what a change breaks popping up over the view until it's closed (pull request 147).
40. ✅ The game's own input actions: File › Project settings › Input (screen 13, trimmed): a table of the game's actions, the picked one's card (its name, Button or Axis, a list of bindings each set by pressing it, or Left, Right, Down, Up and the sticks for an axis, and Remove), a warning where one input sets off two actions, and a test box showing the picked action as it's pressed. Kept in the project file; game code reads them by name (`Action.Attack`).
41. ✅ Pixel settings for high-resolution 2D: File › Project settings › General (the game's resolution, pixels a unit up to 1024, scaling, ticks a second, moved there from Properties) and Pictures: Sharp pixels or Smooth, which blends between a picture's pixels for high-resolution art.
42. ✅ Veer's states and timers on the game's clock: `enter`, `exit` and `stateTime`, `after` and `every` checked against the game's ticks at several ticks a second, pausing, and new code put in while running; written up in game code's docs (States and timers).
43. ✅ Tags, and asking for things near or within: File › Project settings › Tags, chips under an entity's name in Properties, `entity.hasTag`, `addTag`, `removeTag`, and `World.tagged`, `within` and `nearest`. Asking by kind (which entities have a Health) moved to step 44, with reading components.
44. ✅ Other entities: `World.make(EntityFile.Bullet, at)` makes a saved entity with its children and components at once; `entity.remove()` takes it away with its modules; `is e != nothing?` asks if it's still there; `entity.get(Health)`, `has` and `all` read its components, and `World.having(Health)` finds the entities with one. Veer 0.25.1 gave hosts `V.destroy`.
45. ✅ Projectiles: + Component › Projectile (speed, how far it goes, whether walls and what it hits stop it); it flies the way it faces each tick, its code hears `Hit` and what it hit hears `HitBy`, and it's taken away when done. Fired from code with `World.make(EntityFile.Bullet, at)` and its turn set.
46. ✅ Changing levels from game code: `World.changeLevel(LevelFile.Cave)` goes there once the tick's code has run; the modules on the level left end (their `exit` runs), `single module`s are kept, and the new level's components are put on. In the editor, nothing done in another level is kept, and Stop comes back to the level played from.
47. ✅ Screens: a `.cscreen` file made in the Screen page (texts, pictures and bars, each pinned to a corner, an edge or the middle), drawn over the game while it plays. A text's words are Veer text (`Gold {Score.coins}`) and a bar's value and most Veer numbers, read each tick with their names checked; game code shows and hides screens and sets any text or bar (`Screens.show(ScreenFile.Hud)`, `Screens.setText(ScreenPart.Hud.Gold, …)`). A level lists the screens shown as it starts.
48. ✅ Saving and loading a game: `World.saveGame("Slot 1")` keeps the level as it is, its entities' places and parts, and every module on them with their values; `World.loadGame` puts it all back; `World.hasSave` asks. Code for the whole game keeps itself with Veer's `Save`. Saves go in the project's hidden `.saves` folder while playing in the editor; a built game's own folder comes with building games.

### Stage E: playing without the editor (about 4 features)

49. ✅ `--check-project`: checks a project from the command line, as the editor's Problems would, with no window; the report is printed and kept in the project (`.reports/check-project.txt`). See docs/command-line.md.
50. ✅ `--play`, with scripted input and printing what's happening: a level played with no window as Play would, a script of input (`60 press Space`) put in before each tick, each Console line printed with its tick.
51. ✅ `--smoke`: `--check-project <folder> --smoke <ticks>` also plays the project's first level for that long with nothing pressed, failing on any error or warning the Console says, with its tick.
52. ⬜ A game made playable outside the editor: one folder to share, with the game's code translated plainly (without the 4 to 5% that reloading costs). Added after the health review (2026-12-04): a game isn't finished until someone else can play it.

**Firefight can be made here, after about 52 features.** Everything its review used is in place:
- sprites with clips, looks and attachments that turn with their parent;
- one-way platforms, rays, parallax, and a following, shaking camera;
- saved entities with links to their own children;
- data tables with clip columns;
- game code with states, timers, tags, events, making things with values, and reading other entities;
- projectiles, a HUD, and playing it from the command line.

Its 2,000 lines of game code move from Lust to Veer.

### 2D bones (slotted in before Firefight, 2026-12-09)

The first Firefight couldn't aim up and down: nothing could turn a part of a character about a joint. Asked for by the project lead, in four steps, each in a few pull requests:

1. ✅ **Skeletons** (pull requests 168 to 170): a skeleton file (`.cskeleton`) holds a tree of bones, each with a picture hung on it, and an entity wears one with + Component › Skeleton. Its pictures stand as drawn in the skeleton's own pose and turn as their bones turn from it. Then the Skeleton page (done), a skeleton on its own tab: its bone tree, the skeleton drawn, bones turned and moved by dragging, and the picked bone's card. Then game code turning bones (`Bone.Soldier.Gun`, aiming one at a point) and reading where the mouse points in the world (`Input.pointer()`).
2. ⬜ **Reaching (two-bone IK):** a chain of two bones (an upper arm and a forearm) reaching for a grip on another bone, its elbow bending up or down as its reach says, so turning a gun turns the arms holding it.
3. ⬜ **Bone clips:** poses keyed on a timeline (a walk, a swing) on the Skeleton page, played like clips.
4. ⬜ **Code and clips together:** game code turning one bone (aiming) while a clip plays the rest.

### After Firefight

The plan's order continues:
1. **The platformer's pieces:** being carried by moving platforms, and paths.
2. **The 2D combat game's:** aiming in the world, particles, and bots on platforms.
3. **Dialogue, in full.**
4. **Sound, as its own milestone:** playing sounds, sounds named in the project, and what games need around them.
5. **The card battler's,** to rebuild the project lead's Felor in Veer (added 2026-12-08; its full spec is the project lead's, kept outside the repo). The game itself, its rules for about 950 cards, its AI and its screens, is game code made with Veer; the engine gives the general tools it needs, which any game can use:
    - **Game screens as a whole system:** step 47's screens grown into panels, buttons, modals, toasts and a log, laid out on a fixed design canvas scaled to fit the window.
    - **Pointer input on things in the game and on screens:** hover, click, right-click, long press, and dragging with a threshold onto drop targets, the dragged thing ignored when finding what's under the pointer.
    - **Tweens:** a value moving to another over time with easing (keyframes, delays, curves), and things kept on screen by a name while they glide between places; awaited one after another from game code, sped up or skipped for reduced motion.
    - **Text as cards need it:** project fonts, words in bold inline, text shrinking to fit in steps, ending with … when it still doesn't.
    - **Shapes drawn by game code:** rounded boxes, rings in segments, curved and dashed arrows (or pictures in their place).
    - **Particles** (from the combat game's pieces) with additive blending, and screen flashes.
    - **Cards as modules, settled by the project lead (2026-12-08):** each card is a module built on a base `Card` with `like`, giving its own numbers (`has { cost: 7; attack: 5; }`) and replacing only the hooks it uses (`arrival`, `lastBreath`, …); a deck is made from a faction's `Array(Blueprint(Card))` with `new pool[n]`. Veer 0.23 to 0.25 added what this needs, so nothing is left to build for it in the engine; the cards' numbers live in code, where Veer checks them, not in a table.
    - **Fast copies of the whole game's state,** for an AI that tries every move on a copy: Veer's snapshots, measured before the game leans on them.
    - **Settings and history kept between runs,** through saving (step 48).
    - Its online play waits for networking (below); its sound uses recordings, not synthesis.
6. **The farming game's:** rooms and moving between them, walking routes, save slots, and the music fade.

**Then, as their own plan once the 2D games' pieces are in place:** networking and everything else that isn't purely 2D, each built once for 2D and 3D alike (the project lead, 2026-12-08). The card battler's online play (accounts, invites, games run on a server, reconnecting) is its first user.
