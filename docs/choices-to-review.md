# Choices to review

*Written before the rename (2026-12-16): "Veer" here is both the engine, now **Cascade Engine**, and its language, now **Cas** (game code files were `.vr`, now `.cas`). Kept as it was written.*

## Decided by the project lead (2 December 2026)

- **Step 16, IDs in sidecars:** kept.
- **Step 17, pieces in the picture's sidecar:** kept. Cutting never changes the picture; it only marks out rectangles.
- **Step 18, clips in a file of their own:** kept.
- **Step 19, tile maps inside levels:** change: tile maps become files of their own, so several levels can use one. Done; the choices it took are under "Tile map files" below.
- **Step 16 and 22, file names:** every Veer file gets its own extension: the project file `<game name>.cge` (renamed with the game), levels `.clevel`, clips `.cclips`, sidecars `.cmeta`, tile maps `.cmap`; Veer code stays `.vr`. Done.
- **Step 16, unsaved changes:** Veer always warns before changes are lost. Done.
- **Step 17, the name:** the window that marks out a picture's pieces is the **Atlas** window (right-click › Atlas…), and such a picture is an atlas. Done.
- **Step 21, keys for Play, Stop, Pause and Step:** none; they stay buttons.
- **Step 11, the logo:** never in the editor's tab bar (asked on 1 December, before stage B): the window's title bar already shows it. Taken out again.
- **Step 23, the seed:** the same every Play, so every Play runs the same (asked on 2 December). A seed setting can come when a game wants one.
- **Step 23, the name:** Veer becomes **Veer Game Engine** everywhere the program is named: the window, the launcher, the installer, the program's file (`veer-game-engine.exe`), its settings folder and the new-projects folder (asked on 2 December). The language stays Veer, and the docs still say Veer for short. Done; see "Step 23" below for what it takes.
- **Step 21, while playing:** changes made while playing are kept in a review list, each kept or thrown away on its own; throwing one away can be undone; picking one in the list lights it up in the game. Done; the choices it took are under "Changes made while playing" below.

The rest below were the builder's choices, and stand unless the project lead says otherwise.

Stage B was built while the project lead was away, so choices they'd normally make were made by the builder: whatever the earlier engine, Solis, already does where it has the same thing, otherwise the builder's recommendation. Each is written here with the alternatives, so it can be kept or changed. Each pull request names its own too.

## Step 11: the editor's shell

1. **Only the tabs that have something behind them.** The tab bar shows File and Home; Library, Animate and the rest arrive with their features. *Alternatives:* all the design's tabs from the start, greyed or with a "coming soon" page. *Why:* an empty tab is a promise with nothing behind it, and the design's tabs for 3D, shading and the rest may never be Veer's.
2. **No command search and no ribbon-collapse chevron yet.** *Alternatives:* build the search box now, with nothing much to find. *Why:* there are only a handful of commands; the search earns its place once there are many.
3. **Create › Slime** adds a slime in the middle of the view, since the slime is the only picture there is. A left click in the view still adds one, until selecting arrives (step 13). *Alternatives:* drop the click now. *Why:* nothing is lost between steps.
4. **Play is one light button that plays and pauses** (it reads Pause while the game runs), replacing the Playing / Paused switch in the view's corner; the game's time stays in the corner. Stop arrives with play mode (step 21), as in Solis. *Alternatives:* Play and Pause as two buttons now.
5. **The status bar takes the messages** ("Saved Level.cge", "Undid: Add a slime") that sat in the view's corner, after Ready; its right end shows the game's resolution and Veer's version. *Alternatives:* keep the messages in the view.
6. **The slots' sizes are in points** (Level 250, Properties 320, the bottom panel 243: the design's at 1440 × 900), kept within limits (sides at least 180, the view at least 240 wide and 120 tall), narrowed alike when the window is too narrow. Dragged sizes are remembered between runs (added after the review of stage B). A double-click on an edge puts it back. *Alternatives:* Solis's shares of the window.
7. **The bottom panel doesn't fold yet** (Solis's `Ctrl + Space`). *Why:* nothing in it needs the room back yet.

## Step 12: the shared parts

1. **Properties shows "The game" card while nothing is picked**: the game's resolution, pixels a unit and scaling, with a button that puts them back. They're the first panel to use the new fields, and they'll move into the project's settings when projects arrive (step 22). They aren't saved yet, and changing them isn't an undo step. *Alternatives:* Solis's File › Project settings page now; no card until selecting arrives. *Why:* the parts are proved in real use, in the slot that would otherwise be empty.
2. **The parts made now**: text box, number box, dropdown (with a box to find a choice once the list is longer than six, as Solis), checkbox, icon button, renaming in place, and Properties' card and row. **Left for when a panel needs them:** the toggle switch, slider, chips, the facing pad and the dialog card. *Why:* rule 3, only what features need; the checkbox and renaming are used by the next panels (steps 14 and 15).
3. **A number box's number sits in the middle of its box**, as egui's draggable number does, where the design draws it at the left. The whole box can be dragged across. *Alternatives:* at the left, with only the number itself draggable.
4. **Renaming in place keeps the new name on Enter or a click elsewhere, and leaves it on Esc**, as in Solis. An empty name, or the same one, changes nothing.
5. **Typed numbers are read leniently**: a comma for the point, spaces, and a unit after it ("16 px") are fine; words aren't, and leave the number as it was.

## Step 13: the viewport, selecting and moving

1. **The mouse, as Solis:** a left click picks the sprite under the pointer (the one in front); `Ctrl` + click adds it or takes it away; a click on nothing unpicks everything. A left drag on a sprite moves what's picked (picking it first if it wasn't); a left drag on nothing draws a box that picks what's *wholly* inside it, `Ctrl` adding to what's picked. The middle and right buttons still move the view, the wheel still zooms.
2. **The keys, as Solis:** `Delete` deletes what's picked, with its children; `Ctrl + D` duplicates it and picks the copies; `F` frames it. **`Esc` unpicks** (Solis's keys have no single owner for Esc; this is the builder's choice). None act while a field is being typed in. *Alternatives:* `Backspace` for delete too.
3. **`F` frames what's picked**: it centres the view on it and picks the closest zoom step at which all of it fits in 60% of the view (changed after the review of stage B; before, it only centred).
4. **A left click no longer adds a slime.** Create › Slime does, and picks the new one.
5. **Pixel-perfect moves land on whole game pixels**; smooth ones don't. *Why:* pixel art stays crisp; Solis does the same in 2D views.
6. **Copies are named with the next free number** ("Slime 4" → "Slime 153" if 5 to 152 are taken; "Player" → "Player 2"), and stay under the same parent. Children keep their names.
7. **The tools float in a bar at the foot of the view, as Solis's** (added after the review of stage B): Select `Q` (picks only: a drag draws a box), Move `W` (the first tool in hand: dragging moves, freely or along the across and up arrows), Turn `R` (a ring; `Ctrl` keeps to 15° steps) and Size `S` (a corner handle). Turning and sizing go round the middle of what's picked, so several turn as one. The keys rest while the game runs, as they're the game's then. What a click would pick is outlined faintly while the mouse rests on it.
8. **Picking and moving work while the game plays**; moving the player sets it down where it's dropped.

## Step 14: the Level list

1. **The mouse and keys, as Solis:** a click picks a row (`Ctrl` adds or takes away), a double-click or `F2` renames it in place, and a right-click offers Rename, Duplicate and Delete. The arrow before a parent folds its children away.
2. **Dragging a row onto another makes it that one's child**, staying where it is in the world (as Solis's "reparent keeping the world position"); dropping it in the empty room under the rows takes it out of its parent. Everything picked goes with it. *Alternatives:* a line between rows to also reorder; a parent's place kept relative instead.
3. **Rows are in the order entities were made**, children in the order they were given. There's no reordering among brothers and sisters yet. *Why:* nothing in Veer depends on the order yet.
4. **No `Shift` + click to pick a run of rows, and no search box yet.** *Why:* smallest version; both come when lists get long in real levels.
5. **A row's icon** is the sprite mark for an entity with a picture and a plain point for one without.
6. **Folded families aren't saved.** Something picked elsewhere (the view, Problems) unfolds its family and brings its row to the middle of the list (added after the review of stage B).

## Step 15: Properties

1. **Two cards for an entity, as Veer's entities have two parts**: Transform (position across and up, rotation, scale, mirrored) and Look (picture, tint, Remove the look). An entity without a look gets an **Add a look** button, which gives it the slime. *Why:* these are the only settings an entity has yet; more cards come as components arrive (stage D).
2. **Rotation is shown in degrees**, one place after the point; the level keeps radians. **Scale is one number**, from 0.01 to 100, as the engine has it.
3. **With several picked, Properties edits them all** (changed after the review of stage B): it shows the first's settings, a dash (or "Mixed") where the picked differ, and a change goes to every one. A typed number or a tick sets them alike; a dragged number moves each by the same amount (a scale grows each by the same share), so things picked together keep their places relative to each other. A piece goes only to looks showing the same picture, and the tile map card shows only with one picked.
4. **A change is one undo step, kept when its field lets go**: a whole drag across a number, a typed number on Enter, the tint when its picker closes, a checkbox or a dropdown at once.
5. **The name isn't edited here**: it's shown over the cards with its parent ("in Boss"), and renamed in the Level list. *Alternatives:* a name box in Properties too.
6. **The tint's picker is egui's own colour picker**, opened from a box drawn in the design's look; the picker itself isn't restyled yet. *Alternatives:* Solis's swatches, or a picker in the design's look (a later step).
7. **The picture is chosen from a dropdown of the pictures Veer knows**: only the slime until the Library brings the project's own (step 16).

## Step 16: the Library

1. **The Library shows the open level's folder** (or one chosen with **Choose a folder…**) until projects arrive (step 22), when it becomes the project's folder. Before a level is saved or opened it says so and offers the button.
2. **IDs live in a sidecar beside each picture and level, `<file>.cmeta`**, as Solis's `.solmeta`: TOML with the ID and a hash of the content. A file renamed or moved outside the editor is found by its content and its sidecar moves after it; a copy that brought its sidecar gets a new ID; sidecars are never deleted. *Alternatives:* one list of IDs for the whole folder. *Why:* Solis's way, proven, and a file and its sidecar travel together in version control.
3. **The folder is looked at again once a second** instead of being watched by the system. *Alternatives:* Solis's watching through the system's notifications. *Why:* no new library, and a game's folder is small; watching can replace it when folders get big.
4. **Only PNG pictures for now**, up to 8,192 pixels a side; at most 20,000 files and folders are listed.
5. **What the Library does:** a click picks a tile, a double-click opens a folder or a level, a right-click offers Open, Rename and Delete (added after the review of stage B, with new folders and moving: Delete sends a file and its sidecar to the Recycle Bin, as Solis; a right-click on the room round the tiles, or on a folder in the column, makes a New folder; dragging any tile onto a folder, in the tiles or the column, moves it there with its sidecar, its ID kept, so nothing that uses it breaks). **Left for later:** search and the kinds filter.
6. **A level's look keeps its picture's ID**, so renaming or moving a picture never breaks a level. The test slime stays built in, named "The test slime" in the Picture dropdown; a look whose picture is gone shows "A missing picture".
7. **A picture dragged from the Library into the view is placed there** as a new entity named after it (the next free number if taken), picked, on a whole pixel when pixel-perfect; one undo step. *Alternatives:* Solis's placing with a ghost and a label while dragging.
8. **`veer-game-engine meadow.cge` (once `veer meadow.cge`) opens the editor straight on a level.** Added so levels can be opened without the system's file window (which also made this step's screenshots possible), and a step towards opening a level from the system.
9. **Opening a level from the Library doesn't ask about unsaved changes**, as File › Open… doesn't: Veer doesn't track unsaved changes yet. *Decided: Veer always warns (done).*
10. **A picture changed on disk is shown anew; the old copy stays in the graphics card's memory until Veer closes.** Small, and only while editing; freeing it can come with the renderer's next change.

## Step 17: cutting pictures from a sheet

1. **A picture's pieces are kept in its sidecar** (`<picture>.cmeta`), as Solis keeps a file's import settings in its sidecar, rather than in a file of their own (Solis's atlas files). *Why:* they travel with the picture whatever it's renamed to, and there's one less kind of file. *Alternatives:* a `.cuts` file beside the picture, shown in the Library.
2. **Pieces are marked out by a grid or by hand** (by hand added after the review of stage B): the grid has each cell's size, where the first starts, the gap between cells, and whether empty cells (wholly see-through) are left out; by hand, a box is drawn round each piece, for pieces of different sizes, starting from the grid's pieces to change. Pieces drawn by hand are kept with no grid, and open as boxes again.
3. **Pieces are named after the picture in reading order** ("knight_walk 1", "knight_walk 2"…), and aren't renamed one by one yet.
4. **A look names its piece by its name**, kept in the level file (`piece = "knight_walk 3"`). Cutting again keeps looks working while their names still exist; a look whose piece is gone shows the whole picture, and Properties says "A missing piece" (Problems will list it, step 20).
5. **Cutting isn't an undo step**: it changes the picture's sidecar, not the level. The pop-up has Cancel, and **Not cut** makes a picture whole again.
6. **Opened from the Library**: double-click a picture, or right-click › Atlas…; a pop-up in the design's dialog card, as Solis's Cut picture….
7. **The pop-up's picture is shown as large as fits, in whole steps when it can be**; it can't be zoomed or moved yet (Solis's picture board can).
8. **The first grid is 16-pixel cells** when the picture is a whole number of them, otherwise the whole picture as one cell; once cut, the picture's own grid is offered again.

## Step 18: clips and frames

1. **Clips live in a clips file of their own** (`.cclips`, TOML), beside its picture and with an ID in the Library, as Solis's clips files sit beside their pictures. **Make clips** on a cut picture's right-click menu makes one with a clip, Idle, of all its pieces, and opens it. *Alternatives:* clips in the picture's sidecar with its pieces. *Why:* a file of clips can name looks from other pictures, and it's the thing a sprite will point at.
2. **A clip's frames are the picture's pieces, by name.** It faces one, four or eight ways, each with its own frames; a facing without frames of its own shows the nearest direction's. **The way shown is chosen from a dropdown** where Solis has its facing pad (the pad comes with the first game that needs eight ways).
3. **Every frame shows for the same time**, the clip's speed in frames a second (0.1 to 120); frames can't have lengths of their own yet.
4. **Frame events are a frame number and a name** ("step" on frame 2); the game will hear them when clips play (stage C).
5. **Looks are other pictures picked from the Library**, named Look 1, Look 2…; any clip can be shown in any look.
6. **The Clips page is a document tab beside the level's**, with a × to close it. While it's in front, `Ctrl + Z` and `Ctrl + Y` undo and redo its changes (200 kept while it's open), and the level's keys (`Delete`, `F`…) rest. Each change is saved at once, and a change made outside the editor is taken in.
7. **Frames are added from a list of the pieces** (the + at the strip's end) **and taken out with a right-click.** They can't be reordered by dragging yet, nor several added at once.
8. **Sprites in the level don't play clips yet**: that's step 25, in stage C.

## Step 19: painting tile maps

1. **A tile map is part of an entity**, saved in the level with it (its picture's ID, its cells' size, the tiles' names once, and each painted cell). Cells count from the entity's place, across and up, either way; moving, turning or mirroring the entity carries its map. *Alternatives:* Solis's tile map files of their own, placed in levels. *Why:* the smallest version; a map file can come when one map is shared between levels.
2. **Tiles are pieces of one cut picture, by name.** There's no tileset file yet (Solis's terrains, solid tiles and painting rules that pick the right edge tile): those come with colliders (stage C) or when a game asks.
3. **The tools, as Solis's keys:** Brush `B` (the right button empties), Fill `G`, Rectangle `U` and Line `N` (added after the review of stage B: drag one out, see where it will paint, and it paints on letting go; the right button empties), Pick `I`. **Erase** is a button with no key (the design draws it; in Solis the right button empties). `Esc` puts the tool down. A tile is always chosen to paint with: the first, until another is picked. The view's move, turn and size handles step aside while painting.
4. **Tile maps are drawn on one layer behind everything else**, like ground. No layers within a map yet, nor a map in front of sprites.
5. **Create › Tile map** uses the picture picked in the Library if it's cut, otherwise the first cut picture, and puts the Brush in hand with its first tile. The tile to paint with is chosen in Properties' **Tile map** card, which also changes the map's picture.
6. **A stroke is one undo step**, and a fast drag paints every cell between.
7. **A fill on an empty cell stays within the painted cells' bounds**, so it never runs off forever; at most 100,000 cells a fill, a million a map, 100,000 cells each way.
8. **While a tool is in hand the left and right buttons paint**; the middle button still moves the view.

## Step 20: Problems

1. **What's checked now** (only what Veer can get wrong so far): in the open level, a look's picture missing or unreadable, a look's piece gone, a tile map's picture missing or not cut, tiles not in its picture any more; in the project's files, a level or clips file that can't be read, and in clips a missing picture, frames naming missing pieces, a look's missing picture, a look not cut the same way, a clip with no frames. Parent loops can't happen (the level refuses them), so they aren't checked.
2. **Two weights**: a clip with no frames and a look not cut the same way are warnings (amber); everything else is an error (red). Each always has its words beside its colour.
3. **Problems are found again twice a second**; a file is read again only when it changes, so a big project doesn't keep reading its files.
4. **A click goes to the cause**: an entity's problem picks it and centres the view on it; a clips file opens on its page; another file is shown, picked, in the Library.
5. **The status bar counts them** after Ready, a red and an amber dot with numbers (as the design draws it); a click opens the Problems tab, which shows the count too.
6. ~~Only the open level's entities are checked.~~ **Done:** every level is checked; each file is read and checked again only when it changes, so it costs nothing while nothing changes.
7. **No "fix it" links yet** (the design's "Bake now"), and no way to hide a problem.

## Step 21: play and stop in the editor

1. **The editor opens stopped**: nothing moves until Play. Before, the test scene's slimes hopped from the start. *Why:* a level being edited should hold still; the game runs only after Play.
2. **Play keeps a copy of the level and Stop puts it back**, as Solis does: whatever the game moved, made or removed is gone after Stop, and the game's time goes back to 0. The game's moves are no longer undo steps.
3. **Changes made while the game runs wait in a review list** (replaced "the level can't be changed while playing" after the project lead's answer; see "Changes made while playing" below). Saving still waits for Stop.
4. **The Play group as the approved pictures draw it**: Play, then while running Stop (still the light button) with Pause (lit while paused) and Step (one tick, while paused). No tint over the editor while playing (the design's choice).
5. **No keys for Play, Stop, Pause or Step**, as Solis has none. *Decided: no keys.*
6. **The clips page's undo still works while the game runs**: clips aren't the level.
7. **Opening another level stops the game first.**

## Step 22: projects

1. **A project is a folder with a project file at its top, named after the game (`Meadow.cge`)**: its name, its first level, and the game's pixels (resolution, pixels a unit, scaling), as Solis keeps a project file. The game's pixels, which step 12 put in Properties without saving, are now kept in it whenever they change.
2. **New project asks only a name and where**: the name makes its folder, holding the project file and an empty first level, `main.clevel`. New projects go in a "Veer projects" folder in the home folder until another is chosen; the choice is remembered. **No templates or kinds** (Solis asks 2D, 3D or both): Veer is 2D.
3. **Open… picks a project's folder** with the system's window; `veer-game-engine <folder>` (once `veer <folder>`) opens one too. A folder without a project file says it isn't a project.
4. **The projects opened last are cards on the launcher's Projects page**, newest first, at most twelve, remembered; one that can't be opened says why on its card. A right-click offers **Rename…** (its name, project file and folder take the new name; it keeps its place among the cards), **Forget it here** and **Delete…** (after asking, its whole folder goes to the Recycle Bin; only a project's folder can be). The project open in the editor can't be renamed or deleted. (Rename and Delete added after the review of stage B.) **No search, sorting or pictures on cards yet.**
5. **The Library shows the whole project's folder.** Levels saved or opened inside it keep the project; a level opened from outside leaves it, and the Library shows that level's folder.
6. **Test scene stays on the launcher**, opening the editor on the test scene without a project, for trying things.
7. **File › Back to the launcher is now File › Projects…** (it goes to the launcher's Projects page).

## Tile map files (after stage B)

1. **A tile map's file is made when the map is added**, named after it (`Tile map.cmap`, then `Tile map 2.cmap`), in the folder the Library is showing. *Why:* the level names the file by its ID, so the ID must exist before anything is saved, and the folder in front is where you're looking. *Alternatives:* make it on the first save; always beside the level; ask where.
2. **Placing a map again is dragging its `.cmap` from the Library into the view**, as pictures are placed. The new entity shows the same cells; painting either changes both, and the file, when the level is saved. *Alternatives:* a list of the project's maps under Create › Tile map.
3. **A map's cells are written to its file when its level is saved**, not as they're painted, so Undo, the unsaved-changes question and Don't save cover maps too. *Alternatives:* write the file at once (then Don't save can't take paint back).
4. **A map whose file has gone is kept inside the level when saved**, so nothing painted is lost, and Problems says the file is missing. A level whose map file is missing or damaged still opens, with the map empty. *Alternatives:* refuse to save; make the file again.
5. **A map file changed outside Veer is taken in while its level is open** (changed after the review of stage B; before, only when the level opened): as one undo step, unless the level has painted the map since it was last saved, when its painting is kept and Veer says that saving writes it over the file. While the game runs, the change waits for Stop.
6. **A map without a file is still read and written inside its level**, for levels that have no Library around them. Veer itself always makes the file.

## Changes made while playing (after stage B)

1. **The list is a Changes tab in the bottom panel**, beside Library and Problems, with a count, and it opens by itself on Stop when changes wait. *Alternatives:* a pop-up on Stop; a panel of its own.
2. **A change is one edit as Undo would name it** ("Move Rider", "Paint Ground"), keeping only what that edit changed, field by field, and a position across and up apart. So keeping a move never keeps where the game had moved something. *Alternatives:* a change per entity, merging every edit to it.
3. **Keeping waits for Stop**, since the game's level is put back then; throwing away and picking work while playing too. Each Keep is an undo step; Keep all is one. *Alternatives:* keep while playing, made on Stop.
4. **Undo brings back the last change thrown away** while no undo step has been made since, one at a time; otherwise Undo does as ever. While playing, Undo does nothing else. *Alternatives:* a "Bring back" button.
5. **Picking a row picks what it changed** (outlined in the view, shown in Properties). Once stopped, something the change added can't be picked until it's kept: it isn't in the level yet. *Alternatives:* a light of its own, apart from the selection.
6. **Saving waits for Stop**, and changes not yet kept count as unsaved: leaving the level asks first and says they'd be lost.
7. **A tile map added while playing makes its file at once**, as when stopped, so throwing the change away leaves the file in the Library, unused.

## Step 23: the bridge

1. **Game code runs on Luau from this step,** as PLAN.md says Veer does: the bridge is the fixed list of calls Luau sees in an `engine` table, and step 24's compiler turns `.vr` files into Luau using the same calls. Luau is the engine's insides, never a language games are written in. *Alternatives:* a Rust stand-in until step 24 (but PLAN.md rules out game code in Rust).
2. **The first list of calls** (27, `game::bridge::CALLS`): entities (all of them, found by name, whether one exists, its name, parent and children); transforms (position, rotation, scale, mirrored, each read and set, relative to the parent); looks (tint, and the piece shown); input actions (held, pressed, released, an axis's two numbers); the clock (game time, a tick's length, the tick's number); random numbers (a fraction, a whole number in a range). Calls are added with the features that need them, never taken away. **Left for later:** making and removing entities (step 44, other entities), changing the picture, the world position. Solis's list of calls, which parts-bin.md suggests as a reference, couldn't be read while building; it can be compared before step 24.
3. **Game code runs once a tick, not once a drawn frame**, so the game is the same at any drawing speed: `start()` before the first tick, `tick()` every tick, both optional.
4. **Same inputs, same game:** game code has no way to the computer's clock, its own random numbers (`math.random` is gone), memory counts, files or printing; the libraries and the `engine` table can't be changed. Random numbers come from the engine's seeded stream (SplitMix64). One thing to watch: Luau's tables of mixed keys can be walked in any order; the Veer compiler shouldn't let game code depend on it.
5. **An entity is a plain number in game code**, which finds nothing once its entity is removed, even when its slot is reused. Numbers can be table keys and sent between machines. *Alternatives:* an object (can't be a table key).
6. **The lime slime's walk, lean and jump are a hand-written Luau script** (`scene.luau`), as the roadmap says, no longer the engine's Rust: the engine has no player. The crowd's hops stay as they were, drawn on the game's clock (they're not part of the level, and not game code yet). *The one change seen:* the jump now really lifts the player's place, so while in the air it's sorted by where it's drawn and may pass behind a slime just above it. Getting the old sorting back needs a height off the ground apart from the place: an engine idea to add when a game needs it, not before.
7. **A mistake in game code holds the game**, and the status bar says what and where ("Game code stopped: test scene:12: …"). Stop and Play start it again. A tick that takes over a second is stopped, so a loop that never ends can't freeze the editor.
8. **What game code changes isn't an edit**: the review list doesn't keep it, and Stop puts it back, as before.
9. **The rename takes everything with the old name**: copies installed before it lose their remembered settings (panel sizes, the projects opened last, the projects folder) and new projects go in "Veer Game Engine projects"; old projects open as ever with Open…. Installed copies still update by themselves: each release also carries the installer under its old name, and the installer removes the old `veer.exe` and its shortcuts. *Alternatives:* move the old settings across on first start.

## Step 24, first half: Veer runs on the bridge

The parts of step 24 that need no language decisions. The rest (Veer code reaching its entity, input and the engine's calls) waits for the five questions in the language's OPEN.md, "The first meeting".

1. **Veer's translator is used straight from its repository,** pinned to one exact version, rather than a released download: releases are started by hand after a try, and the engine needs the newest. *Alternatives:* wait for a release.
2. **Veer's runtime gets two more parts of Luau:** coroutines (for code that waits) and `debug` (for the line a problem is on). Neither reaches the computer.
3. **One of Veer's frames runs each tick,** `delta` always 1/60, so timers and `update` run on the game's ticks (as question 4 recommends).
4. **What Veer code prints is kept** for the editor to show later (`take_printed`); nothing shows it yet. Problems Veer carries on past go in with it.
5. **Saves are never there** until saving and loading a game (step 48): `Save` reads nothing and writes nowhere.
6. **`quit;` stops the game** like a mistake does, saying "the game ended (quit)"; code waiting for something that can never happen stops it too, with Veer's own message.

## Step 24: ticks a second as a game setting

1. **Ticks a second is a whole number from 10 to 240,** 60 unless the game's settings say otherwise, in Properties' "The game" card (nothing picked) under Scaling, kept in the project file (`ticks_per_second`; a file from before has none and gets 60). The reset button in the card's header puts it back to 60 with the rest. *Alternatives:* any number, or a few fixed choices (30, 60, 120). *Why:* below 10 a game moves in visible jumps; above 240 the clock may need more than its five ticks a drawing on a slow screen.
2. **A change counts from the next Play:** the running game keeps the ticks it started with. *Alternatives:* changing a running game's clock at once. *Why:* the game's time, its timers and `delta` would jump mid-play.
3. **The test scene always runs at 60,** since it has no project to keep a setting in.

## Step 24: game code in Veer, through the engine's library

The language's decision 144 keeps Veer apart from the engine: the engine is Veer's host, and gives it a library (docs/game-code.md). Built with Veer 0.11's host support.

1. **Game code's library is a Veer file the engine makes, `game.vr`:** an `Entity` (position, turn, size, mirrored), the game's actions as the state `Action` (the actions' names, in the order the project keeps them, alphabetical; a name that isn't a Veer name is left out), and `Input` with `isPressed`, `isHeld`, `isReleased` and `axis`. Its methods are stand-ins; the engine's own (`crates/game/src/host.luau`) take their place. *Alternatives:* the engine's calls built into the language (Veer 0.11's first try, turned down by decision 144).
2. **Every module has `entity`,** filled in when the engine puts it on an entity, `nothing` otherwise. A module whose code uses `entity` is a template, so the engine can make one for each entity; putting a `single module` on an entity stops the game with Veer's plain message. *Since Veer 0.17:* a module is a template unless written `single module`; the engine's own one-of-a-kind modules (`Input`, `Colliders`, `Camera`) are written so.
3. **Which module goes on which entity is the scene's for now:** the test scene puts its `Player` module on the top-level entity named Player. Components written in code, chosen in Properties, come with step 36 (step 38 before the roadmap was reordered, 2026-12-03). *Alternatives:* putting a module on every entity of the same name (surprising once a game has two of a name).
4. **Modules are put on their entities at the start of the first tick,** before game code runs, so `init` can already use `entity`.
5. **An entity's parts are read from the engine each time they're used,** and written back at once, so a player moved by hand while playing keeps where it was put. Turns are degrees in Veer and radians in the engine, turned at the bridge; the Veer scene moves the player exactly as the Luau one did, tick by tick.
6. **Mistakes in game code name the file they're in** (`scene.vr, line 12: …`, or `game.vr` for the library).

## Action names Veer can't use (after step 24)

1. **An action Veer can't use as a name is left out of `Action`, not a mistake that stops all game code;** a note names it before the program runs. Veer's own translator decides what's usable, so the engine keeps no word list that could fall behind. *Alternatives:* stop game code until it's renamed.
2. **The note is kept with what game code prints,** which the editor doesn't show yet; today's actions are the engine's own (Move, Jump), so it can't happen until actions can be named. When they can, Problems should flag such a name.
3. **A game with no usable actions still has `Action` and `Input`,** with one stand-in option, `NoActionsYet`, so `import Input, Action from "game";` always works.

## Step 25: the placeholder picture

1. **A look with no picture has an empty picture name** (`NO_PICTURE`), and shows the green slime. Properties' picture list starts with **No picture** where it said "The test slime", and Add a look gives no picture. *Alternatives:* a look with no picture at all isn't a look (but then a new look has nothing to show).
2. **Levels from before name the test slime `slime`:** they're read as no picture, so they look the same and Problems doesn't call it missing. They're written back with no picture. *Alternatives:* keep `slime` as a picture name of its own.
3. **The slime shows for a missing picture, one that can't be read, and a missing piece,** always whole, tinted as the look is. Problems still lists each of them, as before. *Alternatives:* show nothing (as before), or a "missing" mark.
4. **Tile maps don't show the slime** for a missing picture or tile: a missing cell is left empty, as before. A tile whose piece is gone is now left empty too, where before the whole picture was drawn in its cell. *Why:* a map of slimes would hide the map's shape; Problems points at it.

## Step 25: looks playing clips

1. **A look plays clips by naming a clips file** in Properties' new **Clips** row (None, or one of the project's clips files). Its Picture and Piece rows then give way to **Clip**, **Shown in** (Its own picture, or one of the file's looks) and, for a clip of four or eight ways, **Facing**. A look keeps its picture underneath, so choosing None brings it back. *Alternatives:* a component of its own beside the look.
2. **A look given a clips file starts on the file's first clip.**
3. **Clips play from Play,** from the game's start, as the game's time goes on (pausing holds them, Step moves them a tick). Stopped, a look shows its clip's first frame. *Alternatives:* clips playing in the editor while stopped.
4. **The level keeps the clips file, the clip, the look and the facing,** not when the clip started: a level always starts at the game's start. The level file's format stays 1; an older Veer refuses a level with clips.
5. **A clips file, clip, look or frame that's missing shows the placeholder slime,** and Problems lists a missing file, clip or look against the entity.

## Step 25: clips in game code

1. **Game code reaches clips through its entity:** `entity.clip`, `entity.look` and `entity.facing` are fields like `entity.position`, and `entity.heard(FrameEvent.Step)` asks about frame events, all in the engine's library (docs/game-code.md) through seven new calls in the bridge's list (`clip`, `set_clip`, `clip_look`, `set_clip_look`, `facing`, `set_facing`, `heard`). Nothing is added to the Veer language. *Alternatives:* a `Clips` module like `Input` (`Clips.play(entity, Clip.Walk)`).
2. **Four states in the library:** `Clip`, `Look` and `FrameEvent` hold the names in every clips file of the project (each name once, sorted), checked before the game runs as `Action` is; `Facing` holds the eight ways. A name Veer can't use is left out with a note, as an action is. `Look` is the clips' looks: an entity's look as a whole (its tint and picture) isn't reached by that name. *Alternatives:* `ClipLook` or `Skin` for the clips' looks.
3. **Setting the clip playing carries on; another starts from its first frame.** So `entity.clip: Clip.Walk;` can be written every tick. There's no way yet to start the same clip again, or to know a clip played once has ended: both wait for a game that needs them (a combat game's attacks will).
4. **Setting `entity.clip` or `entity.facing` to `nothing` changes nothing; `entity.look: nothing` is the clips' own picture.** An entity whose look plays no clips has no clip (`nothing`), and setting one changes nothing: game code can't give a look clips yet.
5. **A frame event is heard on the tick its frame comes to show,** once (a looping clip's frame again each time round; a clip played once, once). The first frame's events are heard on the tick after the clip starts, since game code sets the clip during a tick. Events are found before game code runs each tick. *Alternatives:* events as Veer events sent to the module (Veer's events wait for step 37, events).
6. **The game's clips files are read when Play is pressed,** on the editor's thread, each once and again only when it changes. Fine for a game's few small clips files; it moves off the thread if a game has many.
7. **A clip set by game code that isn't in the entity's own clips file shows the placeholder slime;** the game carries on.

## Step 26: only the tile chunks in view are drawn

1. **A chunk is drawn when its box in the world, grown by four cells each way, meets the box the camera sees.** The four cells are for a tile whose piece is bigger than its cell, standing on its cell's foot, so it isn't cut off at the view's edge; a piece reaching further than four cells past its own can pop in at the edge. *Alternatives:* grow by a whole chunk (about ten times as many cells drawn), or by the biggest piece's size (exact, but the pieces' sizes would need looking up each frame).
2. **The box is worked out from the chunk's four corners however the map stands** (moved, turned, sized, mirrored, as a child), so a turned map is culled correctly; each chunk out of view costs four corners, never its cells. *Alternatives:* turning the view into the map's cells and asking only for those chunks (cheaper for a world of millions of cells, more code; waits for maps kept in pieces on disk).
3. **Only tile maps are culled for now;** entities are all drawn, as before, until the grid of what's where (step 27), as rebuild.md plans. Picking in the editor sees only the tiles drawn, so a tile off screen can't be clicked, as you'd expect.
4. **The scale check now measures the map's drawing by the view** (the game's 320 by 180 pixels over the map's middle), keeps the old measure (every cell) beside it, and adds a million-cell map.

## Step 26: tile maps in game code

1. **Game code reaches its tile map through its entity,** with three methods in the engine's library (docs/game-code.md): `entity.tileAt(cell)`, `entity.setTile(cell, tile)` and `entity.cellAt(point)`, through three new calls in the bridge's list (`tile`, `set_tile`, `cell_at`). Nothing is added to the Veer language. *Alternatives:* a `Tiles` module like `Input` (`Tiles.at(entity, cell)`), or fields.
2. **A cell is a `Vector2`,** floored to whole numbers by the engine, since the library has no whole-number pair. *Alternatives:* two numbers (`tileAt(3, 0)`).
3. **`Tile` holds every piece of every picture the open level's tile maps use** (its tilesets), each name once, sorted, so a game can paint a tile that no cell shows yet (soil on grass). Other levels' tiles join when a game has more than one level to play. A name Veer can't use is left out with a note, as with clips.
4. **`setTile` paints any of the game's tiles,** even one that isn't a piece of this map's picture; it's then drawn empty, as a missing tile is when painted by hand. *Alternatives:* refuse it with a mistake (the engine would need each picture's pieces while running).
5. **`cellAt` takes a point in the world,** and a cell's size in units follows the game's pixels a unit, as the map is drawn. Asked of an entity with no tile map, it stops the module with a plain mistake (there's no cell to give); `tileAt` gives `nothing` and `setTile` changes nothing, as clips do on an entity without them.
6. **What game code paints is never a change in the Changes list,** and Stop puts the map back, as with everything the game does. A map kept in a tile map file is painted only on the entity game code asked about, not on other entities showing the same file, and the file is never written while playing.
7. **The "which cell is this point in" arithmetic moved from the editor's painting into the game crate** (`game::tiles::cell_at`, with `Transform::into_local`), so painting by hand and game code share one copy.

## Step 27, first half: the grid of what's where

1. **One grid of square cells, 4 units a side,** each holding the entities whose box reaches into it, kept in the game crate (`game::grid`). A box covering more than 256 cells (a huge tile map) is kept in a short list every question looks at, rather than in each cell. *Alternatives:* a tree of boxes (better for very uneven worlds, more code), or cells sized to the view. *Why:* the simplest thing that makes a question cost what's there; the cell size can be tuned when a game shows it matters.
2. **The world marks what changes and the grid places only that again,** with its children, when next asked: every entity handed out to change (`get_mut`), added, removed or put back by undo is marked. An entity handed out but left as it was is placed again for nothing, which costs little. *Alternatives:* rebuilding the grid every frame (costs the whole world), or comparing every entity's place each frame (still the whole world).
3. **The view's grid belongs to the world, and its boxes are worked out by whoever asks:** the editor gives each entity's look (its picture's or piece's size standing on its feet, turned and grown as it stands; for a look playing clips, its clip's biggest frame facing its way; the placeholder's size for anything missing) and its tile map's painted chunks, grown by four cells as drawing does. A picture loading, a clips file read or a picture cut again counts as a new "stamp", and every box is worked out again, once.
4. **A copy of a world doesn't copy its grid;** it makes its own the first time it's asked (13 ms for 100,000 units). So Play's copy, undo's copy and the review list cost what they did. Stop puts the copy back, and its grid is made then.
5. **The view asks about the camera's box grown by one unit,** room for what's drawn away from where the level puts it: the test scene's crowd hopping. *Alternatives:* growing each hopping slime's box instead.
6. **The crowd's hops now go by each slime's slot,** not by its place among all the entities: the same for the test scene as made, without counting every entity each frame.
7. **Picking in the view sees only what's drawn,** as for tiles since step 26: something out of sight can't be clicked, as you'd expect.

## Step 27, second half: colliders

1. **A collider is one box or the entity's tile map's painted cells,** solid from every side or one-way. One collider an entity; something needing two boxes uses a child. *Alternatives:* a list of boxes on one entity. *Why:* the smallest that covers a character, a crate, a platform and the ground.
2. **A box stays upright however its entity is turned;** it moves, grows and mirrors with it, its middle turning round with the entity's place. A turned tile map's cells block as the upright box round each. *Alternatives:* turned boxes (harder sums for moving against them in step 28, for no game on the list yet). *Why:* a leaning character still stands on flat feet.
3. **One-way means solid only from above:** something falling onto it lands, and something jumping up through it passes. It's kept and found now; moving against it comes with step 28.
4. **Add a collider gives a tile map its tiles, and anything else a box one unit square standing on its feet** (the size of a 16-pixel slime at 16 pixels a unit). *Alternatives:* sizing the box to the look's picture (would need the picture loaded and cut).
5. **Every painted cell of a tile map's collider blocks;** a map of decoration that shouldn't block simply has no collider (or is a separate map). *Alternatives:* marking which tiles are solid in the picture's pieces (waits for a game that mixes solid and see-through tiles on one map).
6. **The Collider card shows only for an entity picked alone,** as the tile map card does. *Alternatives:* editing several at once, as Transform and Look do.
7. **Colliders have their own grid,** kept current by the same marks as the view's, with boxes the world works out itself; a tile map's cells are measured at the game's pixels a unit, and a change to that places every collider again.
8. **What blocks is given as upright boxes, in a fixed order** (entities by number, then cells row by row), so moving against them in step 28 is the same on every computer.
9. **The view outlines the box collider of what's picked** in green; a one-way one's top edge is drawn heavier, the side it blocks from. A tile map's collider isn't drawn: its cells are already outlined.
10. **A collider of tiles on an entity with no tile map is a warning in Problems,** not an error: it blocks nothing until the entity has a map. Its level is written as `[entity.collider]`, and an older Veer refuses a level with colliders, as with clips.

## Step 27: colliders in game code

1. **Game code asks what blocks at a point: `Colliders.at(point)`,** giving `Collider.Solid`, `Collider.OneWay` or `nothing`; solid wins where both are. It's in the engine's library (docs/game-code.md) through one new call in the bridge's list (`collider_at`). Nothing is added to the Veer language. *Alternatives:* `isSolidAt(point)` and a second call for one-way. *Why:* one call answers "is there ground ahead" and "is there a wall" alike.
2. **Game code can't change or switch off a collider yet** (a door opening, a platform turning one-way): that waits for a game that needs it, perhaps as `entity.collider`. Colliders change in the editor only. *Since then:* `entity.colliderSize`, `colliderOffset` and `layers` change it; switching one off still can't be done.
3. **A point on a collider's edge counts as in it,** so a point exactly on the ground's top is on the ground.

## Review of step 26 and step 27's first half: small fixes

1. **Painting a cell with the tile it already shows no longer marks its entity** for the grids of what's where, so a game painting the same cell every tick doesn't make the view and colliders look at that map again every tick.
2. **`tileAt` reads a tile `Tile` doesn't hold as `nothing`;** the manual now says so.
3. **The million-cell map's "before" in docs/scale.md says "not measured"** in place of an estimate.
4. **The library's `Collider` and `Colliders` lines are laid out like the rest** (they were indented by nine spaces in `game.vr`); a test keeps every line indented in whole steps.

## Fix: every slime stands where it is while stopped

1. **The crowd's hops start at rest:** at time 0 (the editor stopped, or Play just pressed) every slime is on the ground, and each still hops at its own moment once the game runs. Before, a slime's hop could be part way through at time 0, so a slime made in the editor was drawn above where it stood: the first one in a new level half a pixel up (a whole pixel, pixel-perfect), some others up to six. *Alternatives:* no hops in the editor at all (the hop is the test scene's, not the engine's; it goes when the test scene does).

## Fix: painting by hand while playing keeps only the cells painted

1. **A tile map painted by hand while the game runs is kept as the cells painted,** not the whole map, so keeping the change after Stop never brings in the cells game code painted (step 26 let it paint). A change to the map's picture, cell size or file, or adding or removing the map, is still kept whole. *Alternatives:* none simpler that keeps the game's painting out.

## Fix: changing a look by hand while playing keeps only the part changed

1. **A look's parts are kept apart in the Changes list** (its picture, tint, piece, clips file, clip, the clip's look, the way it faces), as the position already was across and up. Changing a tint while the game runs no longer keeps the clip and facing game code had set. A look given or taken away, or swapped to another clips file, is still kept whole. When a clip is kept, it starts as the level had it.

## For later: the top bar's arrangement

The project lead (2026-12-03): the ribbon's tools feel randomly placed. Modern engines keep their top nearly empty, while Veer puts tools there. Not changed now (the Home tab copies Solis's), but to be brought up again: which tools earn a place at the top, and which belong in the view, a panel or the search.

**Done in Alpha 1's slim ribbon** (mock-up signed off): one row with Undo, Redo and Create; the paint tools in a bar floating over the view while a tile map is picked; the grid's settings in the Grid pill's menu. Play stays over Properties.

## Grid and snapping (the Home tab)

1. **Snapping and the grid are kept while the editor is open, not saved** with the project. *Alternative:* saved in the project's file, per project.
2. **Moves snap to whole pixels at first**, whether the view is pixel perfect or smooth, as Solis's "Snap: Whole pixels". Before, only a pixel-perfect view snapped.
3. **The grid starts hidden**; the Grid pill shows it. Its cell starts at 16 game pixels.
4. **The zoom shows once**, at the view's top right, as the review asked; Pixel perfect moved to the ribbon.

## Step 28: moving characters against colliders

The project lead chose (2026-12-03): `entity.move` with three questions after it; on the ground while any part of the box is over ground; 16 collision layers, two things blocking each other only on a layer they share; the sample in the test scene.

1. **The three questions say what the last `move` found,** kept until the entity's next move; before its first, all `false`. *Alternatives:* `isOnGround()` looking under the entity whenever it's asked. *Why:* one rule for all three, and a character moves every tick anyway.
2. **It moves across first, then up or down,** each the whole way at once, so it slides along walls and the ground and can't skip through anything thin, however fast. Seams between tiles don't stop it walking.
3. **What moves is the collider's box, standing upright on its place as if the entity weren't turned;** a turned box's middle swings round with its turn when others meet it (step 27), but a character leaning into its walk would otherwise dip into the ground and fall through. **An entity with no box moves as a point** at its place, on layer 1, rather than being a mistake. A tile map moving itself also moves as a point.
4. **Its own and its children's colliders never block it,** so a sword's box under a character doesn't hold it up.
5. **Something already overlapped doesn't hold it,** so a character put inside a wall by hand walks out.
6. **Touching is within a thousandth of a unit** (`TOUCHING`), well under a pixel: closer than that counts as standing on, or against, something.
7. **Layers are a set of numbers in the level** (`layers = [1, 3]`), left out for layer 1 alone, so levels already saved read as before. A collider on no layer blocks nothing. `Colliders.at` still sees every layer. *Alternatives:* a layer and a separate "blocks these layers" list for each collider, as some engines do. *Why:* one list is enough for "these pass through each other".
8. **A move is one undo-free change by game code,** like setting `entity.position`: Stop puts everything back.
9. **The test scene got ground, walls, a step and three one-way platforms,** each a tile map with no picture, drawn as the placeholder, darkened, and the player a box collider. A tile map whose picture or piece is missing now shows the placeholder, darkened, instead of nothing, as a look does, and a tile map with no picture yet is no longer a problem. *Alternatives:* a sample project with a real tile picture. *Why:* the project lead chose the test scene.
10. **The test scene's player now falls,** in any level: on a level with no ground, an entity named Player drops until the level has ground under it. Jumps go higher (2.4 units), so the platforms are reached.
11. **The method's input is called `distance`,** since `by` is one of Veer's own words. No change to the language was needed.

## Step 28's follow-ups

The project lead chose (2026-12-03): `entity.dropDown()`, `entity.layers`, a collider that carries what stands on it, and families never blocking themselves.

1. **Dropping down remembers the platforms, not a time:** the one-way blocks it stood on (each tile of a map on its own) stop holding it until no part of it touches or overlaps them, however long that takes. A platform it lands on next, even another tile of the same map, holds it as usual. *Alternatives:* ignoring one-way platforms for a set time. *Why:* the project lead's "until it has fallen clear", and nothing to tune.
2. **What moving remembers is kept with the world while the game runs,** never saved, so Stop forgets it with everything else game code did.
3. **`entity.layers` is a plain list of the layers' numbers,** lowest first (`[1, 2]`), read with `entity.layers.has(value: 2)`. *Before Veer 0.12:* each layer was its own key as well as its value (`[1: 1, 2: 2]`), so the project lead's `has(2)` worked while `has` asked only about keys. Veer 0.12 (its decision 145) made `has` say `key:` or `value:`, so the workaround went (the project lead, 2026-12-03). *Alternatives:* keeping the layer numbers as keys too. *Why:* a plain list behaves like any other, and `entity.layers[0]` is the lowest layer.
4. **Asking for, or setting, the layers of an entity with no collider is a mistake** that names the entity and says to give it one (Properties, + Component › Collider), rather than an empty list. Numbers outside 1 to 16 are a mistake too. An empty list is allowed: on no layer, it blocks nothing, as in the level file.
5. **The list `entity.layers` gives is a copy:** `entity.layers.add(3)` changes the copy, not the collider. Setting the whole list is the way, as with `entity.position`'s parts.

6. **Carrying happens at the start of the carried one's next `move`,** by how far the platform moved since its last one, not at the end of the tick. So it doesn't matter whose code runs first: a platform moving up into its rider is never "already inside", which would let the rider fall through. *Alternatives:* the engine carrying everything after game code runs each tick. *Why:* that falls through a rising platform when the rider's code runs after the platform's.
7. **Only the platform's place carries,** not its turn or size: a turning platform moves its rider with where its place goes, not round its middle. Enough for lifts and moving ledges.
8. **While carried, walls still stop it, and the platform itself doesn't block it.** Standing on two carrying platforms at once, the first found carries it.
9. **The Collider card's new row is a checkbox with its words after it,** as Solis's (too long for the label column, which would show only "…"); it's a new shared part, `checkbox_row`, in `ui/fields.rs`. When it's ticked, a sentence under it says what it does, as One-way's does.
10. **The test scene's lift** is a one-way tile map three units wide, its top at 4, going five units either way over the highest platform and back in ten seconds, moved by a `Lift` module in `scene.vr` (put on the entity named Lift), a little each tick so a lift moved by hand carries on from where it's put. Jump up through it from the highest platform.

11. **Family works both ways:** an entity is never blocked by its parents and grandparents, nor are they blocked by it, as with its children. Only the line straight up and down counts: brothers and sisters, cousins, and an uncle's children still block each other (the project lead's choice). `Colliders.at` is unchanged: it sees everything.

**For the language (done):** the note here, that `has(2)` on `[1, 2]` answering no was easy to misread, led to Veer 0.12's `has(key: …)` and `has(value: …)` (its decision 145).

## Step 29: free-form ground for hills and slopes

Built while the project lead was away (2026-12-03), so every choice here is mine, to review. Nothing in the language changed.

1. **Free-form ground is a third collider shape, "A line":** points joined in order, each from the entity's place, moving, growing, mirroring and turning with it. *Alternatives:* a filled shape (a polygon) solid from every side. *Why:* a line is the smallest thing that makes hills and slopes, and drawing a hill's top is all a platformer needs; solid shapes can come when a game needs ground hit from below or the side.
2. **A line is always stood on from above, like a one-way platform:** things land on it coming down, jump up through it from below, and `dropDown()` drops through it. So the Collider card hides One-way for a line. *Alternatives:* a One-way choice for lines too, solid lines blocking from below and the sides. *Why:* one rule, and a hill's underside is usually inside the ground anyway.
3. **A line is met by the middle of the mover's feet,** not its box's corners, so on a slope the box stands with its middle on the ground and its downhill half over the air. *Alternatives:* the box's lower corner. *Why:* the usual way for slopes: the character doesn't float or hover on its corner, and walking over a peak stays smooth.
4. **Slopes up to 50° are walked, up and down,** keeping on the ground (`isOnGround()` stays true walking down, so jumping works). A steeper slope stops a walker as a wall would (`hitWall()`); in the air, anything lands on it. The limit is one number, `STEEPEST`. *Alternatives:* a limit per collider or per character; sliding down steep slopes. *Why:* the smallest version; a per-character limit can come when a game asks.
5. **Walking from flat tiles onto a slope, and off it again, is smooth;** walking off a line's end falls. A line above a walker's feet (a ledge overhead) is never a wall: only a steep piece rising from its feet, or under them, is.
6. **`Colliders.at(point)` gives `Collider.OneWay` on a line,** within a thousandth of a unit (`TOUCHING`), as a point on a slope is seldom exactly on it; just under or over the line is nothing.
7. **Levels write a line as its points** (`line = [[-1.0, 0.0], [1.0, 0.0]]`); a line needs 2 to 1,000 points, each within 10,000 units of its entity, and a level saying a line and a box at once is refused, saying why.
8. **The Collider card edits a line as a row per point** (across and up), with Add a point (one unit on from the last) and Remove the last (not below two). Points can't be dragged in the view yet; that's the natural next step for drawing hills by hand. *Why:* the smallest version, made only from the parts already there.
9. **The view draws a line as a one-way platform's top is drawn,** thick, with a dot at each point, when its entity is picked or Show › Every collider is on.
10. **Colliders became `Clone` rather than `Copy`** in the code, since a line holds its points in a list: no effect on anyone but the code.
11. **The test scene got a low hill at the left** (sides about 27°, walked over) **and a slope of about 60° at the right** up to a ledge (too steep to walk up; jumped onto), each an entity standing on the floor under its line so its marker is there. They're seen with Show › Every collider, as lines have no picture.

## Step 30: line traces

The project lead chose (2026-12-03): two points, start and target; `Colliders.lineTrace` seeing every layer and `entity.lineTrace` blind to its own family and seeing its layers; a `Hit` with its point, normal, distance and entity; layers and one-way as settings; an `infinite` setting; the name `lineTrace`.

1. **The settings are optional inputs, in a fixed order:** `onLayers`, `oneWay`, `infinite`. Veer's method defaults do this with no change to the language; a call gives all three to give the last.
2. **The way one-way platforms are met is a state, `TraceOneWay`** (`FromAbove`, `Always`, `Never`), named to match `lineTrace`; `FromAbove` as made, as characters meet them.
3. **Colliders a trace starts inside are passed through,** common in engines, where it's often a choice; one rule here, so a trace from inside its caster's box (or a wall) gets out. Starting on a box's edge going in counts as meeting it at once.
4. **Running straight along a box's edge, its lower edge counts and its upper one doesn't,** so a trace down the seam between two tiles meets one, and a trace skimming along the ground's top meets none.
5. **An infinite trace is followed 32 units at a time,** only what's near the line looked at, and ends once it's past every collider in the level.
6. **The test scene has a patroller,** an orange slime on the highest platform that turns round at the platform's edges and at walls, found by tracing lines (its `Patrol` module, in `scene.vr`).

**For the language (to review, not changed):** three of the names the engine wanted were turned down, each fixed on the engine's side:

- **`from` was one of Veer's words** (`import … from "game"`), so the inputs were `start` and `target`. *Done:* Veer 0.20 frees words with a job in only one place (its decision 165), so they're `from` and `to` again.
- **Every module gets the host's `entity`,** so `Hit` couldn't have an `entity` of its own; the engine fills in that one with what was hit, so `hit.entity` reads as wanted. Nothing to change, but a module that's only a group of values still gets `entity`, which may surprise.
- **An input can't share a name with its module's field** (`layers` on `Entity`), so it's `onLayers`. That's Veer's "a name means one thing" on purpose: nothing to change.

## Step 32: parallax layers

The project lead chose (2026-12-03): as Solis's, a sprite with a Parallax component (+ Component › Parallax): Scroll across and up, Repeat across and up, In front; drawn on the game's whole pixels for now, the smooth drawing of each layer as a picture of its own waiting until it's needed.

1. **"Where the camera starts" is the active camera's place when Play is pressed;** while stopped, or with no active camera, layers stand where they were put. A shake moves layers too, by their share.
2. **A new layer scrolls 0.5 each way and repeats across,** as Solis's.
3. **Behind layers are drawn behind everything, tile maps included, the slowest furthest back; in front ones over everything.** Their children aren't layers: only the entity with the Parallax is.
4. **Layers are drawn wherever the view is,** not found through the grid of what's where, since they're seldom where they stand; a repeated layer draws only the copies covering what's seen, at most 256 each way.
5. **In the editor, layers stand where they're put, repeated across the view;** a click on any copy picks the layer, but only where nothing in front is in the way, as a layer behind is drawn first. The Level list always finds it.
6. **The test scene has far hills:** big, dark slimes behind everything at 0.3 scroll, repeated across, so they drift as the camera follows the player.

## Step 33: the game's camera (before parallax)

The project lead chose (2026-12-03): the camera before parallax (step 32 waits for it); a camera is an entity with a Camera, made with Create › Camera; following is settings on its card (Follows, Dead zone, Smoothing, Stays inside), as game code can't name another entity yet; `Camera.shake(intensity, seconds, camera)`, the camera given being which one to shake; and while playing, the view looks through the camera ticked Active.

1. **One active camera at a time:** ticking Active on one unticks the others in the same undo step; if a level has several ticked anyway (a level file written by hand), the first by number is used. The first camera made in a level is active; the next ones aren't.
2. **A new camera's dead zone is 1 across and 0.75 up, and its smoothing 0.2 seconds,** as Solis's follow camera; Follows and Stays inside start as Nothing.
3. **Smoothing eases in, about 95% of the way in that many seconds,** and never goes past; 0 follows at once. Dead zone up to 1,000 units, smoothing up to 10 seconds.
4. **Following happens in the engine after game code each tick,** so a camera moved by game code that tick follows from there. A camera's moves while playing count as the game's, not edits.
5. **Stays inside uses the box round the tile map's painted cells.** A map smaller than the picture one way keeps the camera in its middle that way.
6. **A shake moves only what's seen, never the camera's place,** so following isn't thrown off; it dies away (strongest at first), shakes add up, and it's worked out from the tick, so it's the same every Play and uses none of game code's random numbers. With no camera to shake, it's a problem that says how to make one.
7. **While stopped, each camera's frame is drawn in the view,** the active one's in the accent; while playing, the view looks through the active camera (shakes and all), keeping your zoom, and goes back where it was on Stop. With no active camera, the view is left alone while playing.
8. **The test scene has a camera following the player,** with a dead zone of 3 across and 4.5 up so it follows only sideways there, and the player's code shakes it on a hard landing (falling faster than 14 units a second).
9. **Parallax (step 32) comes next,** moving against this camera.

## Step 34a: entity files

The project lead chose (2026-12-03): saved entities are `.entity` files (not `.ventity`: the one Veer file without a v); made first in their own tab (File › New entity, like a new scene), then, in a later step, saved out of a level; and a saved entity may hold copies of other saved entities.

1. **An entity file is a level file holding one entity at the top,** its children under it, in the same format: everything a level can hold, an entity can.
2. **While an entity file is open, whatever Create makes goes under its one entity,** where it was made in the world. Something put at the top another way (a paste, a drag in the Level list) makes saving refuse, naming it and saying to drag it under.
3. **File › New entity starts an unsaved one** named Entity at the world's middle; Save asks where, named after its entity. **The Library's right-click › New entity** makes `Entity.centity` (or `Entity 2.centity`…) in the open folder and opens it.
4. **An entity file has its own icon (an entity's spokes in a frame) and colour (orange) in the Library and on its tab,** opens with a double-click, and is checked by Problems as a level is.
5. **Placing copies in levels comes next (34b),** then the Level list's link icon and Properties' marks (34c).

## Step 34b: linked copies

1. **A copy is a real entity in its level with a link to its file;** its children from the file are grafted in when the level opens, and never saved with the level. So a change to the file reaches every copy the next time its level opens. While a level is open, the file is edited in its own tab, so the level is closed meanwhile.
2. **A copy's own parts are worked out when the level saves:** each of its look, tile map, collider, camera and parallax that differs from its file's is its own, kept whatever the file says later; one that's the same follows the file. Its place, size, turn, facing and name are always its own. A camera's Follows and Stays inside aren't compared (they point at different entities in each).
3. **A copy can have children of its own,** added in the level: they're saved with the level, as any child is. Its children from the file can't be changed in the level yet in a way that's kept; 34c greys them, to be edited in the file.
4. **Placing:** drag an `.entity` file from the Library onto the view; the copy takes the file entity's turn, size and facing, and is named after the file (Slime 2 if Slime is taken). Inside an entity file, it goes under the file's one entity.
5. **A file never holds a copy of itself,** however deep: placing one is refused, and opening such a file says so in the Console.
6. **Save as an entity file** (the Level list's right-click) writes the entity and its children to `<name>.entity` in the Library's open folder, at the world's middle, and makes it a copy of that file where it stands: one undo step.
7. **A copy whose file is missing** stays as it is, with what it has, and the Console says so when the level opens.

## Step 34c: copies shown

**Decided by the project lead (2026-12-03): the Copy card,** and PLAN.md now says so.

1. **A copy's own changes are listed on one Copy card at the top of Properties,** each marked Its own with a Reset putting its file's back, with Open the file; not as a mark on each card, as PLAN.md describes. *Why:* one place to see what a copy changed, and the cards stay as they are. *Alternatives:* a mark and a reset on each card's title (the plan's), which can follow if the one card feels far away.
2. **A part counts as changed when it differs from its file's,** worked out as Properties shows it (the file read once while the level is open), the same rule saving uses. Resetting a camera keeps what it follows and stays inside.
3. **A copy's children from its file are greyed in the Level list,** can't be renamed, moved, deleted or edited in Properties (its cards greyed, under a From a file card with Open the file). Delete on one says to open the file. A copy's own children, added in the level, are edited as usual.
4. **A copy has a link icon at its row's end** (Solis's chain links), and its right-click menu has Open its file in place of Save as an entity file.

## Documents in tabs

The project lead chose the + after the last tab (a new, unsaved entity at once), opening files on tabs of their own (or bringing their tab forward), and, asked, closing the last tab leaving a new entity tab in its place (2026-12-03). The builder's choices:

1. **A game playing in a tab that isn't in front is held where it is,** its time stopped, and goes on when its tab comes back. Its keys are let go on leaving. *Alternatives:* stopping it, or keeping it running unseen.
2. **Leaving every tab (opening a project or the test scene, or quitting) asks about each tab with changes in turn,** brought to the front as it's asked about. Don't save closes that tab and moves on; Cancel stops there, keeping the rest. *Alternative:* one question listing every tab with changes.
3. **Opening a project closes every tab**, as its levels belong to the folder. The tabs aren't remembered between runs.
4. **Started on a level's file, the editor opens it as its only tab,** not beside the test scene.
5. **The × of a tab behind the front with nothing to lose closes it where it is;** one with changes comes to the front first to be asked about.
6. **The + sits after every tab, the clips file's too,** as it's after the last one. The tabs don't scroll yet: a strip too narrow cuts the last ones off. *For later:* scrolling, or narrowing tabs, when someone keeps that many open.
7. **Tile maps another tab saved are taken in when a tab comes to the front,** unless that tab has painted them since, the same as a change made outside Veer. A copy of a saved entity still takes in its file's changes when its level opens, as before.
8. **No keys for tabs yet** (closing, or going to the next). *Alternative:* `Ctrl + W` and `Ctrl + Tab`, when asked for.
9. **A document tab's hover fill is Solis's hover grey,** not the strip's own, and its × says "Close …" when the pointer rests on it.

## Step 35: data tables

The project lead chose (2026-12-03): a table is a `.ctable` file, TOML (`items.ctable`); game code reads a row's value by name through Veer's own `attach`, `Item.IronSword.price`; the first column kinds are whole number, number, words and clip, sounds waiting for the sound milestone; and the Table tab has all of Solis's spreadsheet side: its keys, CSV in and out, blocks of cells copied and pasted, sorting and search for looking.

1. **The file is what each row is, its columns, then a row a line,** each row its ID then its cells (`["Apple", "Apple", 5, 0.25, "Idle"]`), so a change to one row is a change to one line. A file that can't be read whole is refused, saying where (a row, a column, a cell), as Veer's other files are; Solis kept what it could with notes. *Why:* one rule for every Veer file.
2. **A table file has no ID and no sidecar,** unlike pictures and clips: nothing points at a table by its file, since game code names it by what its rows are. *Alternative:* an ID, for when levels or entities point at rows.
3. **What each row is ("Each row is a", `Item`) names the rows' state; the columns' data block is that and `Row`** (`ItemRow`). The table's file name names nothing in code, so renaming the file changes nothing in game code. A new table's is worked out from its file's name (`items` gives `Item`, `weather` gives `WeatherRow`), as Solis's.
4. **Every table is in game code's library, `game`,** imported like the rest (`import Item from "game";`), not a file of its own each (`"tables/items"`). *Why:* one place to import from; a table named as one of the library's names, or as another table, is left out with a note in the Console.
5. **Names are Solis's rules, with Veer's words:** an ID or what a row is starts with a capital, a column with a small letter, both letters, digits and `_`, at most 60 characters, never one of Veer's own words; two can't differ only by capitals. Each refusal suggests a name that fits (`iron sword` gives `IronSword`). Each table's code is also tried alone with Veer's translator before it joins the library, so a name Veer turns down later leaves out that table only, never the game's code.
6. **Limits are smaller than Solis's:** 10,000 rows, 64 columns, 200,000 cells, 10,000 characters a cell. *Why:* a table becomes Veer code read on every Play; 2,000 rows of 8 numbers are ready in well under a second (the test prints it). They can grow when a game needs it.
7. **An empty cell:** 0 for numbers, empty words, and `nothing` for a clip. A clip cell naming a clip no clips file has is `nothing` too, with a note in the Console, rather than stopping the game.
8. **A table with no rows keeps its state with one option standing in,** `NoItemsYet`, as `Clip` has `NoClipsYet`, so code naming the state still reads.
9. **The test scene's data table is built in** (`walkers.ctable`, beside `scene.vr`): how fast the player and the patroller walk and how hard the player jumps, read as `Walker.Player.speed`. It comes first, so a project's own table whose rows are Walkers is the one left out.
10. **Several tables can be open at once,** each on its own tab after the levels' and the clips', like levels and entity files; opening one that's open brings its tab forward. Closing never asks: a table is saved at every change. *Alternative:* one table at a time, as the clips page.
11. **A new table is `Table.ctable`, each row a Row,** with one words column, `name`, and one row, `Row`: plain names that ask to be changed. *Alternative:* a name worked out from the file (`TableRow`), which reads worse.
12. **The Table tab is Solis's, cut to Veer's four kinds:** no yes-or-no, choice, colour or translated columns, and a clip cell lists the game's clips as it's typed in (Solis's name columns). Its menus are Veer's menu rows; "+ Column" gets a small drawn arrow, as the fonts lack ▾ (`widgets::menu_button`), and the search box a magnifying glass (`fields::search_box`), both new shared parts. What a column holds is changed from its heading's menu, each kind a row ("Holds numbers"), the one it holds greyed.
13. **The CSV is the file beside the table, `items.csv`,** written by Export and read by Import, as Solis's; no file window. A block picked is by the file's rows, so after sorting it may cover rows shown apart, as Solis's.
14. **The grid's keys are its own only once it's clicked, and never while a menu is open,** so Esc closes a menu and Space still opens the search everywhere else. While a table is in front, the level's keys rest, as they do on the clips page.
15. **A table whose file is gone from the disk closes, saying so;** one renamed or moved in the Library is followed. A renamed or moved table outside the editor closes, as nothing points at a table by an ID.
16. **Pressing Play brings the level's tab forward** from a table's or the clips', so the game is seen. Before, Play with the clips page in front ran a game no one could see.
17. **Problems says when a table file can't be read,** and a click on it opens it if it can. A clip cell naming a clip no clips file has is a warning in Problems, on the table, as well as a note in the Console at Play.

## Step 36: components written in code

The project lead chose (2026-12-04): the component card is Solis's (its file and Open code at the top, a slider with a number box for a range, the tip and range written under the field, group headings in capitals); a component is added from + Component's Game code section or by dragging a `.vr` file from the Library onto an entity or Properties, and removed from its card's ⋯ menu (with Reset to starting values, Open code and Show in the Library); a value saved for a field renamed or removed in code, or one that no longer fits its field, is kept in the file and flagged, in Problems and on the card, with Forget it; the Library makes `.vr` files (New code), with a starter as a choice; and the test scene's code becomes components on its entities, shown in Properties. Veer moved to mlua 0.12 so its host tools can share the engine's Luau.

### 36a: the bridge on Veer's host tools

1. **Nothing a user sees changes.** Game code is translated as before, then run by `veer::host::Hosted` on the engine's own Luau, which keeps the engine's sandbox, its one-second limit a tick, its `engine` table and its seeded random numbers. The engine's side of the library (`host.luau`) is loaded with Hosted's helpers, before the top of the file runs.
2. **A problem reads as it did:** `scene.vr:12: what happened`, its file named as shown, now with names Veer renamed inside put back as written.
3. **Veer's `Random` reaches the engine's numbers through a weak hold on its Luau** (`Chance`), so the program never keeps its own Luau alive. *Alternative:* the numbers shared between the engine's calls and Veer's, which would need the engine's calls changed.
4. **Plain translation for now,** not the editor's (which can be reloaded): reloading comes with 36c, if it's built.
5. **The engine reaches mlua only through Veer, as `veer::mlua`** (the project lead, 2026-12-04), so the two can never drift onto different versions; and Luau is built without its self-checks (`.cargo/config.toml`), as a release build of Luau is. A Veer loop of 3 million steps, translation and all, went from 559 ms to 458 ms in release (medians of nine runs each).

### 36b: a project's code as components

1. **The game's code is every `.vr` file in the project's folder,** loaded through a hidden first file that imports everything each exports. Every module in them, exported or not, can be a component. *Alternative:* one main file the project names, importing the rest itself.
2. **Two files exporting one name** can't be loaded together. Problems says so in plain words ("Two of the game's files export `Same`… take `export` off one"), rather than Veer's own message about the hidden file.
3. **A file Veer can't import by its name** (a `#` in it, say) is left out, with a warning in Problems saying how to name it.
4. **What a module offers comes from Veer's `veer info`,** without running anything: its plain modules (not `single`), and their fields that aren't private or static.
5. **The values chosen are handed to `V.attach` before `init` runs.** The engine makes them as Veer holds them (numbers, words, `V.v2`, `V.colour`, a state's option by its whole path), checked against each field's type first. A value that doesn't fit is never given.
6. **Shown and set in Properties:** `int`, `float`, `bool`, `string`, `Vector2`, `Colour` and a state's options. Everything else (arrays, modules, an `Entity`, `Vector3`, `bigInt`…) shows "set in code" (docs/no-ui-yet.md). *For later:* an entity picker for an `Entity` field, as the Camera card's Follows.
7. **A field whose start is worked out in code** (`float speed: Walker.Player.speed;`) shows its type's plain value with "starts as its code works it out, until set here" under it; choosing a value replaces the worked-out one for that entity.
8. **Values are saved loosely, as TOML writes them** (`values = { speed = 6.5, idle = "Walk" }`), and read by their field's type when the game starts. This is what lets a value outlive a renamed or changed field. Only values chosen are saved, so a field changed in code reaches every entity that didn't choose its own.
9. **An entity has one of each module,** so reading another entity's component by kind (step 44, `other.get(Health)`) always has one answer. *Alternative:* several, with `all(Health)` for them.
10. **Components are one part of a copy** (`code`): a copy has its file's components unless it changed any of them, then all of its own.
11. **Code cards show while one entity is picked,** as the tile map and collider cards do.
12. **Play checks the code again as it starts** (the files may have just changed), and doesn't start with mistakes, saying the first in the status bar and the Console. Problems shows them all, found on a thread of its own whenever the Library sees a file change.
13. **A dropped `.vr` file** puts the first of its modules not on the entity yet; a file with none says so.
14. **New code makes `Code.vr`** (then `Code 2.vr`…), one module named after the file (`Code`). With an example, ticked under New code in the right-click menu, starts it with a `speed` field and an `update` moving the entity with Move. It's off until ticked, and is kept until changed while the editor runs.
15. **Open code opens the file in the computer's program for `.vr` files.** Veer has no code page yet. In the test scene, its code is built in and can't be opened.
16. **Game code's colour in the Library is a clear red** (the project lead, 2026-12-16; it was a soft pink), with Solis's page-with-brackets icon. Solis's own code colour sat too near saved entities' orange.
17. **The test scene's modules are components** on its Player, Lift and Patroller, with hints: the player's Feel (how hard a landing shakes the camera), the lift's Swing (reach and turn, with ranges), and the patroller's first way. Their numbers are as before, so it plays the same. `rising`, `lean` and the lift's `angle` are private now.

**For the language (to review, not changed):**
- ~~**Giving values to `V.attach` from Rust.** `Hosted::attach(module, fields)` takes a Luau table of Veer's own runtime values, and `veer::host::Value` can't be turned into one from outside Veer (its `to_plain` is Veer's own). So the engine builds them itself in `host.luau` (`V.v2`, `V.colour`, a state's option by its path in `V.states`), leaning on how the runtime keeps them. *Asked for:* `Hosted::attach_with(module, host_fields, values: &[(name, Value)])`, checked like `Fields::set` but before `init`.~~ **Done with Veer 0.20.2:** `Hosted::attach_with` (step 37, pull request 130).
- ~~**`veer info` for a hosted program.** `veer::info::gather` takes no `Host`, so a module using `entity` has mistakes in its own check (ignored by the engine, which only reads definitions). *Asked for:* a hosted form, as `translate_hosted` has.~~ **Done with Veer 0.20.2:** `veer::info::gather_hosted` (step 37, pull request 130).

### 36c: new code while playing

1. **Game code is always translated for an editor's session,** so it can be reloaded. It costs about 4 to 5% in release (a 3-million-step loop at the top of a file: 385 ms → 402 ms; 2,000 modules updated for 600 ticks: 1.12 s → 1.17 s; medians of nine runs each). *For later:* plain translation for a finished game, when games are exported.
2. **New code goes in when the checker next finds the files changed,** within about a second and a half of saving (the Library looks at the folder every second, Problems twice a second), between two ticks, paused or not.
3. **The Console says what happened:** Veer's own one-line summary, then a line for each thing changed, started again or taken out, as Info. New code with mistakes is a Warning, with each mistake, and the game goes on with the code it had. The status bar shows the first line.
4. **Components added or removed while playing aren't put on or taken off,** and neither are values changed in Properties while playing: Veer keeps the running values. *For later:* if wanted, a card's values shown and set live while playing (docs/no-ui-yet.md).

## Step 37: events

The project lead chose (2026-12-04): the bridge is split first, one file per area, each holding its part of game code's library, its Luau and its Rust calls together; the engine's events in the first version are a clip's frame events, landing, hitting a wall and a clip finishing; frame events are one event carrying the frame event's name (`entity.Frame`), not one event per name; and sending events between modules and entities is Veer's own, with reaching another entity's module left to step 44.

### 37a: the bridge split by area

1. **Nothing a user sees changes.** `bridge.rs` and `host.luau` became the folder `crates/game/src/bridge/`: `mod.rs` (the `Bridge` and the list of calls), `host.rs` (the pieces put together), `library.rs` (`game.vr` put together), `context.rs` (what a tick works on), and an area a file: `entity.rs`, `looks.rs`, `tiles.rs`, `colliders.rs`, `camera.rs`, `input.rs`, `clock.rs`, with `given.rs` for the values chosen in the editor.
2. **Each area's Luau gives back what it adds,** the entity's fields to read and set, its methods, and the library's other modules, and the core puts them together, so an area never reaches into another's. The entity's fields are found by name in a table rather than a long chain of `if`s.
3. **Every Veer value the engine makes** is in one place in `host.rs`, "Veer's own values" (at first by hand, with `V.v2`, `V.colour` and `V.states`; since 37b with Veer's own tools).
4. **The tests stay in one file,** `bridge_tests.rs`, as before. *Alternative:* split them by area too, when the file grows.
5. **`game.vr` reads a little differently** (the camera now after the colliders, each area's part together); what's in it is the same.

### 37b: Veer 0.20.2's host tools

The project lead asked for it (2026-12-04), between the split and events: the engine stops building Veer's values itself.

1. **Veer is 0.20.2** (its merge, `d060d1d`).
2. **Values chosen in Properties are given as Veer's own** (`veer::host::Value`), through `Hosted::attach_with`, checked by Veer before the module is made. A whole number chosen for a number field is given as a number. The engine's own making of vectors, colours and options for this is gone.
3. **What the engine's calls give back is made with Veer's stable helpers** (`V.vector2`, `V.option`), never `V.v2` or `V.states`. A clip, look or tile whose name Veer can't use is left out of its state, and `V.option` stops on a name its state doesn't have, so the engine asks it inside `pcall` and reads `nothing`, as before. *Alternative:* the engine keeping its own list of the names in each state.
4. **A project's code is read once, as the engine runs it** (`veer::info::gather_hosted` with the engine's `Host`): the modules for Properties and the mistakes for Problems come from the same reading, so a module using `entity` has no false mistakes and a real one in it goes to Problems.
5. ~~**Hit is still made with `V.new`,** and lists with `V.list`, `V.each` and `V.stop`: `V.list` is a documented helper, and the rest weren't asked for. *For the language (to review, not changed):* a documented way for a host's Luau to make a module of the library with values (a `Hit`), and to go through an array given to it.~~ **Done with Veer 0.20.3:** a `Hit` is made with `V.attach_with`, and `V.each` and `V.stop` are promised as they are (pull request 136).

### 37c: frame events as events

1. **A clip's frame events are one event of the entity, `Frame`, carrying which** (`FrameEvent which`), linked with Veer's own `link entity.Frame: onFrame;`. `entity.heard` and the engine's `heard` call are gone (the project lead, 2026-12-04).
2. **They're heard at the start of the tick their frame comes in, before `update`,** after modules waiting to be put on entities are put on, so a module made this tick hears them too. Within a tick, entities go in the order of their numbers, and each one's frame events in the order their frames came. *Alternative:* after `update`, a tick late for `update` to see.
3. **Each is heard at once, as Veer hears an event sent at the top of a file:** whatever is linked to it runs before the next is sent. A problem in a linked method is said, with its file and line, and the game goes on, as with any of Veer's linked methods.
4. **Nothing is sent for an entity no Veer code has** (no module on it, and none got it from a line trace), since nothing could be linked to it, nor for a frame event whose name Veer can't use.

**For the language (to review, not changed):**
- ~~**Sending a thing's event from the host.** Veer's host tools have no way for a host to send an event on one of its things, as if the thing had sent it, so the engine does it in one helper in its Luau (`tell`, in `bridge/host.rs`) with Veer's runtime: `V.begin(function() V.send(entity, "Frame", which) end)`. *Asked for:* a stable helper, such as `V.send_from(thing, event, values…)`, heard as an event sent at the top of a file is, or `Hosted::send(thing, event, values)` from Rust.~~ **Done with Veer 0.20.3:** `V.send_from`, in the same helper (pull request 136).

### 37d: landing, hitting a wall and a clip finishing

1. **Three more of the entity's events:** `Landed()` and `HitWall()`, sent by `entity.move`, and `ClipEnded(Clip clip)`, sent as a clip played once comes to its end. Their names are the project lead's list ("landing, hitting a wall, a clip finishing"); `HitWall` sits beside the method `hitWall()`, one an event and one a question.
2. **`Landed` is sent by a move ending on the ground after one that didn't,** never by an entity's first move, which only finds where it stands, so a character placed on the ground doesn't land as the game starts. *Alternative:* the first move counting as a landing.
3. **`HitWall` is sent by a move that starts touching a wall going across,** once, not again while the entity keeps pushing into it; its first move counts, since it moved into the wall.
4. **Both are heard when the code that moved the entity ends,** as Veer's own `send` is (`update`, say), so code after the `move` doesn't run in the middle of being told. *Alternative:* at once, in the middle of `move`.
5. **`ClipEnded` comes as the last frame's time is up** (two frames at ten a second: 0.2 s after it starts), counted in frames as frame events are, at the start of that tick, after the clip's frame events. A clip that loops never ends; setting it again starts it over, so it ends again. Like `Frame`, nothing is sent for a clip whose name Veer can't use.
6. **Hitting a ceiling isn't an event yet:** no game on the "done" list has asked. `hitCeiling()` still says it.

7. **`Landed` and `HitWall` are sent with Veer's runtime too** (`V.send`, in the same small helper in `bridge/host.rs`), as 37c's note for the language says; a host tool for sending a thing's event would take both. **Since Veer 0.20.3 (pull request 136), both go through `V.send_from`.**

### 37e: the game's own events

1. **Nothing new in the engine:** game code's own events are Veer's (`event`, `send`, `link`, `unlink`), as the project lead chose. This part tests them on the engine (a game-wide event from another file, sent by modules on two entities and heard on a third; another entity's `Landed` linked through a line trace's `hit.entity`, then unlinked) and writes them up in docs/game-code.md's new Events section, with a table of the engine's events.
2. **Between entities today** goes through a game-wide event, or through an `Entity` that names the other one (a line trace's `hit.entity`, an `Entity` field set in code). Reaching another entity's modules by their kind, to link a module's own events, comes with step 44 (`other.get(Door)`).
3. **Hearing events in the editor while playing** (a list in the Console, a flash on the clips page) waits for a game to ask; docs/no-ui-yet.md lists it.


## Step 38: trigger zones

The project lead chose (2026-12-04): a zone is its own component with its own card in Properties (+ Component › Zone), not a switch on the Collider card, so one entity can be solid and a zone at once; its events are Solis's: the zone sends `Entered(Entity who)` and `Exited(Entity who)`, and whatever came in or went out sends `EnteredZone(Entity zone)` and `LeftZone(Entity zone)`, so a module on a player hears every zone without each zone needing code; a zone's family (its parents and children, all the way up and down) never counts; and something already inside when the game starts is told as `Entered` on the first tick. First, Veer 0.20.3 (pull request 136).

### 38a: zones in the engine

1. **A zone is a box only,** upright on its entity as a box collider is: its size and offset, and the layers it notices (layer 1 as made). A new one is 2 units square standing on the entity's feet, as Solis's was 2 by 2. *Alternatives:* Solis's circle and drawn outline, when a game asks.
2. **What it notices is another entity's box collider** sharing one of its layers and overlapping it by more than touching. Tile maps and lines of ground never count, so a zone resting on the ground doesn't hear the ground come in; an entity with no collider isn't noticed. *Alternative:* everything with any collider, or entities with no collider as a point at their place, as moving treats them.
3. **Its events are worked out at the start of a tick, before `update`,** from where everything was when the last tick ended, after the clips' events: the same moment as frame events. So something that goes in and out within one tick isn't told, as in Solis. Zone by zone in the order of their numbers, then what's inside by theirs; for each crossing, the zone's event, then the other's.
4. **Something removed while inside, or a zone removed (or its Zone taken off), says nothing.** Solis sent `Exited` for something removed; here the entity it would carry is already gone. *Alternative:* `Exited` carrying `nothing`.
5. **`entity.inside()`** gives what was inside as the tick began (an `Array(Entity)`, by their numbers), the same that the events were worked out from, so two that leave together each find the zone empty. Asked of an entity with no zone, it's a plain mistake saying how to give it one, as `entity.layers` is.
6. **What's inside is kept while the game runs, never saved,** and starts empty at each Play: that's what makes something inside at the start "enter" on the first tick.
7. **Zones don't block, aren't met by line traces and aren't seen by `Colliders.at`:** they're a component of their own, not a collider.
8. **Fires once and Only tags** (Solis's) aren't built: "once" is a `bool` in game code, and tags come with step 43.
9. **A zone is one part of a copy** (`zone` in a copy's own parts), as its parallax is.

### 38b: the Zone card

1. **+ Component › Zone** gives the entity picked alone a zone (2 units square on its feet, on layer 1), its card after the Collider card: Size, Offset and Layers, as the Collider card's box, and a sentence on what it does; ⋯ › Remove the zone. Each change is one undo step ("Make Slime a zone", "Change Slime's zone's size").
2. **The card is cut down from Solis's:** no Shape (box only), Notices, Fires or Only tags (38a, items 1, 2 and 8), and no Inside now while playing, which needs the running game's state in Properties (docs/no-ui-yet.md lists it). No "New code for this zone…" button either: + Component's Game code, or dragging a `.vr` file, puts code on it.
3. **Zones are drawn in Solis's teal, always, stopped or playing:** solid over a faint fill when picked, dashed when not, as Solis's mock-up has it. They're not behind Show › Colliders, as a zone isn't a collider and can't be seen any other way. *Alternative:* their own switch in Show.
4. **An entity with only a zone is "Zone"** in Properties' header (and still drawn as an empty entity's marker, which is where it's picked). There's no Create › Zone on the ribbon yet: Create › Entity, then + Component › Zone. *Alternative:* Solis's Trigger zone button in Create.
5. **A zone counts in what the view sees,** its box joined to its entity's, so a zone is drawn when only its box is on screen.
6. **The test scene has a sign:** a zone on the ground three units left of the start, whose `Sign` module (in `scene.vr`) prints a greeting when the player walks in, with how many are inside, and a goodbye as it leaves.

### 38c: zones of many shapes

The project lead asked (2026-12-04) for zones of many shapes, and a freeform one drawn by clicking points, closed by clicking the first; and chose Solis's Box, Circle and Freeform; an outline that may bend inward but never cross itself; and editing its points in the view (click a point to pick it, or drag to move it at once; click an edge to add one; Delete takes the picked one away; click inside to pick the whole shape, to move or scale it, and Delete to take the shape away, leaving the zone to draw a new one). Built in three parts: shapes in the engine (pull request 139), drawing (140), editing (141).

1. **A box stays upright, a circle grows with its entity, and a freeform outline moves, turns, grows and mirrors with it,** as a line collider's points do. A circle doesn't stretch: an entity's size is one number.
2. **A circle's radius is at most half the biggest a zone may be** (5,000 units), and a freeform outline has 3 to 256 points, each at most 10,000 units from its entity, as Solis's had 256.
3. **An outline is refused** when two points one after the other are in the same place, when two edges cross or touch (a bow tie meeting at one point too), or when its points are all on one line, saying which points; a level file holding one is refused the same way.
4. **A freeform zone may have no points:** its shape taken away to draw a new one. It notices nothing until then, and is saved as `points = []`.
5. **An outline notices a box collider** when an edge passes through the box's inside, or the box's middle is inside the outline; standing on its edge, touching, isn't inside.
6. **Changing a zone's Shape on its card starts the new shape afresh** (a new circle is 1 across from its middle, a unit above the feet), not one worked out from the old.
7. **A picked freeform zone is drawn round, not filled:** an outline that bends inward can't be filled as one shape by the drawing the editor uses. Boxes and circles keep their faint fill.
8. **Freeform isn't offered on the card until it can be drawn** (140); a zone already freeform (from a level file) shows its points' count.
9. **Drawing (pull request 140): choosing Freeform on the card takes the shape away, and the view draws** while that one entity is picked and its zone has no shape. There's no drawing tool to take up: a shapeless freeform zone, picked, is drawn. So `Esc` takes back the points placed, and with none placed it picks nothing, as ever; going back to a box or a circle is the card's Shape or Undo. *Alternative:* Solis's, where `Esc` gave up and put the old shape back.
10. **Clicking the first point closes the shape once three or more are placed,** within 8 screen points of it; the first point is drawn bigger, and lit while the pointer is on it. `Enter` closes it too. A click on the first point with fewer placed places nothing.
11. **Points land on the snapping step** (the grid's or a pixel's) while snapping is on, as moves do.
12. **A point whose edge would cross the outline is refused, as is closing a shape that would cross,** saying why in the status bar; the points placed stay, so another can be tried.
13. **The points are kept from the entity's place at closing,** however it's moved, turned or sized, so the shape stays where it was drawn. Closing is one undo step ("Draw Sign's zone"); the points placed before it aren't steps of their own.
14. **Editing (pull request 141) works while the zone's entity is picked alone, stopped, with no tool to take up,** as drawing does: a click on its shape (a point, an edge, its inside) goes to the shape, and a click anywhere else picks as ever. The transform tools' handles keep their drags.
15. **A press on an edge adds the point at once:** a click leaves it there, a drag moves it as it's added, one undo step either way ("Add a point to Sign's zone"). Hovering an edge shows a hollow point where it would go.
16. **A click inside the shape on another entity picks that entity,** as ever; only a click on nothing else (or on the zone's own marker) picks the whole shape. **Dragging inside the shape moves the shape's points, not the entity;** the entity is moved by its marker outside the shape, the Move tool's handles, or Properties. *Alternative:* moving the entity, which carries its shape anyway, leaving only scaling to the shape.
17. **Scaling is by the corners of the box round the shape, the opposite corner staying,** each way on its own, never shrinking below 5%, so it never turns inside out; the box and handles follow the entity's turn. *Alternative:* from the middle, or keeping its proportions.
18. **A move that would make the outline cross itself isn't made while dragging:** the last good shape stays, as Solis's did. A point that can't go (a shape keeps at least 3, and must not cross without it) says why.
19. **Deleting the whole shape leaves the zone Freeform with no shape,** so the view draws a new one at once, as you asked; Undo brings the old one back. `Esc` picks nothing in the shape; with nothing in it picked, `Delete` and `Esc` do what they always do (delete the entity, pick nothing).

**For the language (to review, not changed):**
- ~~**An event carrying a host's stand-in.** `V.send_from` (and `Hosted::send`) take the engine's entity, its stand-in for the library's `Entity`, as the one sending, but not as a value an event carries: a value of a module's type must be a module Veer made. So the zones' events, which carry an entity, are sent between ticks with Veer's runtime as before 0.20.3 (`V.begin` with `V.send`), in one place, `tell` in `bridge/host.rs`. *Asked for (with 0.20.4):* `V.send_from` and `Hosted::send` taking a host's stand-in (a table whose metatable's `__shown` names the module) as a value of that module's type, as they take it as the sender.~~ **Done with Veer 0.20.6:** an entity is Veer's stand-in (`V.stand_in`), which an event can carry, so the zones' events are sent with `V.send_from` like every other (pull request 142).

## Step 39: the Links tab

The project lead's choices (2026-12-04) are in docs/rebuild.md's step 39. Built on Veer 0.20.7; the move to Veer's next version waits until the project lead says no more are coming (2026-12-08).

### 39a: links kept with the level, made at Play, checked in Problems

1. **A link is kept on the entity that sends the event,** as `[[entity.sends]]` under it in the level file: the `event`, whose it is (`of`, a component's module, left out for the entity's own), and where it goes, the entity's number (`to`), its component (`module`) and `method`. *Alternative:* on the entity that hears it, as `link` in code is written in the hearing module.
2. **A link goes to a component's method, never the entity's own** (`dropDown`, `lineTrace`): those take values no event carries. Its event may be the entity's own (`Entered`, `Landed`) or a component's.
3. **Links are the level's own, not a part a copy shares with its file:** a copy's links are kept with the level, and a link to one of a copy's children from its file isn't saved, as a camera following one isn't.
4. **Links are made at the start of the first tick, after every component is on its entity,** in the order the level has them, with Veer's `Hosted::link`, which checks each. One that can't be made is said in the Console ("The link Entered → Door.open wasn't made: …", with Veer's own reason) and the game goes on without it.
5. **A broken link is an error in Problems, never dropped:** an entity deleted, a component no longer on its entity or gone from the code, an event or method not there (listing those there are), or a method not taking exactly what the event carries ("Write `method open(Entity who)` in door.vr."). Checked only once the code reads without mistakes, as components are.
6. **Methods a link may run are a module's not private or static ones,** and its events those not private; what each takes is read from `veer info`'s types.
7. **The most links one entity sends is 256.**

### 39b: the Links tab, showing links and what's broken

The mock-up was approved as drawn (2026-12-08). Making a link (+ Link, and dragging in the view) and the pop-up come next.

1. **The right column's head is two tabs, Properties and Links,** drawn with the bottom panel's tab (its count in red: the level's broken links and things pointed at that are gone). Properties' ⋯ stays on its own tab.
2. **"This entity" shows Sends, Hears and Points at; "All in level" a card for each entity sending links, and one for links written in code.** With nothing picked, the whole level shows.
3. **Hears includes the links written in code in the entity's components' modules,** with their file and line; links written in code in a module on no entity show only under "All in level".
4. **A click on a link written in code opens its file** in the computer's program for `.vr` files. It can't go to the line itself (that depends on the program), so the line is shown in the row.
5. **Points at lists the entities its camera follows and stays inside, and its files:** its saved entity file, its picture (or its clips, when it plays them), its tile map. `Entity` fields set in Properties come when Properties can set them (code's `Entity` fields are set in code only for now).
6. **A link is only called broken once the game's code reads without mistakes,** as Problems does: while the code has mistakes, what it has isn't known.
7. **The × removes a link made in the editor at once, as one undo step,** with no question: Undo brings it back.

### 39c: making a link

The project lead chose both ways (2026-12-08): a short form, and dragging onto an entity in the view.

1. **+ Link opens a "New link" card above Sends:** Event (every entity's own events, then each of its components'), Goes to (the entities with a component, or the link handle beside it dragged onto an entity in the view), and Runs (only the methods of that entity's components that take exactly what the event carries). Add link is one undo step; Cancel closes it. *Alternative for the drag:* dragging straight from a Sends row, without opening the form first.
2. **When nothing on the chosen entity fits, the card says so with an example to write** ("Gate has no method taking what Frame carries. Write one in one of its components, such as `method onFrame(FrameEvent)`.").
3. **The form closes when another entity is picked, or "All in level" is chosen.**
4. **While the game's code has mistakes, the form says to fix them first:** what modules have isn't known until it reads.
5. **The same link twice isn't added,** and no entity sends more than 256.
6. **Found while building it: dropping a `.vr` file from the Library onto an entity in the view didn't put it on.** The view only knew what was under the pointer while no button was held, so at the drop it knew nothing. Both drops now find the entity under the pointer as it's let go, and a dropped thing is looked at before it's taken (taking one takes it whatever it is).

### 39d: the watcher's marks and pop-up

The project lead chose a pop-up that stays until it's closed (2026-12-08).

1. **The watcher looks again with Problems, twice a second.** What's broken (a link made in the editor, or a file or entity something points at) gets a red warning mark at its entity's row in the Level list, and the Links tab's count.
2. **What a change has just broken pops up over the bottom of the view, above the tool bar:** "Something broke: Gate zone's link Entered → Door.open", with Show (picking the entity and opening the Links tab) and ×. It stays until it's closed, or until what it says is fixed. When several break at once, the last one found shows; the tab lists them all.
3. **What was already broken as the level opened doesn't pop up,** only its marks show: the watcher's first look waits until the game's code has been read, so links are judged as they really are. While the code has mistakes, the watcher waits too.
4. **Found while building it: a `.vr` file (or a table) changed outside the editor wasn't noticed.** The Library only counted a file as changed when it had an ID, and code and tables have none, so the game's code wasn't checked again until something else in the folder changed. Files with no ID are now found by their path (`Changes::edited`), so saving a `.vr` file is seen within about a second, as step 36c meant.

## Between steps: categories in the Level list

The project lead asked for a right-click menu in the Level list to add a category, so entities can be grouped without making empty entities (2026-12-08). Built without questions, as a quick one; each choice is open to change.

1. **A category isn't an entity:** a name the level keeps (`categories = [...]` at the top of its file, in order) and each entity with no parent in one names it (`category = "Enemies"`). It has no place, no children of its own and no part in the game: game code never sees it. *Alternative:* a category as an entity of its own kind, which would also move its entities.
2. **Categories come first in the Level list, in the level's order, each a folder row** (the Library's folder row, now a shared part with a fold arrow and a count) with its entities' families under it; entities in none follow. A new category goes at the top. While searching, matches show without their categories.
3. **Only entities with no parent are in a category;** a child goes with its parent. Putting a child in a category takes it out of its parent first (it stays where it is), and dragging an entity under another, or onto the empty room under the rows, takes it out of its category.
4. **Right-click menus:** on the empty room, New category; on an entity, Put in a new category (what's picked) and Take out of its category; on a category, Rename and Delete category (its entities stay, in none). A click on a category picks its entities; a double-click renames it. Dragging entities onto a category puts them in it.
5. **A new category is called "Category" (then "Category 2" and on) and starts being renamed at once.** Two categories can't share a name; renaming one to a name another has changes nothing and says so.
6. **Every change is one undo step,** categories included (undo now keeps the level's list of categories as well as its entities).
7. **A copy's children from its file can't be put in a category,** as they can't be changed in the level; an entity file saved from the level keeps no category.


## Stage D, built in one go (9 December 2026)

The project lead asked for steps 41 to 48 to be built in one go and answered the interface questions first: Project settings gets a General tab that takes "The game" card; tags work as Solis's (a list in Project settings › Tags, chips under an entity's name); a projectile is a component with a card; screens get an editor now, as files opening as pages, their values read from single modules' fields by name and set by code too, elements pinned to a corner or edge, shown by a level's list and by code. Everything below was the builder's choice, and stands unless the project lead says otherwise.

### Step 41: pixel settings for high-resolution 2D

1. **High resolution is a switch, Pictures: Sharp pixels or Smooth,** on General beside the resolution, pixels a unit and scaling. Smooth blends between a picture's pixels when it's drawn bigger, turned or between whole pixels, as high-resolution art wants; Sharp keeps pixel art crisp (the default, and what every project had). *Alternatives:* a choice per picture (in its sidecar); a "pixel art / high resolution" preset changing several settings at once. *Why:* one game is almost always one kind of art; a per-picture choice can come when a game mixes them.
2. **Pixels a unit now goes up to 1024** (it stopped at 256), so art drawn at 100 or 512 pixels a unit fits; the resolution already went to 3840.
3. **Properties no longer shows "The game" when nothing is picked:** its Hints say the settings are in File › Project settings, and the head says "Nothing picked". *Why:* settings that belong to the project live in one place.
4. **The put-back button sits beside General's first line,** as it sat on Properties' head, and puts the picture's settings and ticks back (not the input actions).

### Step 42: states and timers on the game's clock

1. **Nothing new was built: Veer already runs states and timers on the host's ticks.** The step is tests (states, `stateTime`, `after`, `every` at 20, 30, 60 and 120 ticks a second, a pause, new code put in while running) and a section in game code's docs.
2. **`stateTime` in a tick's `update` is the time before that tick** (0 in the first tick in an option), as Veer counts it. Written up rather than changed, since it's Veer's rule and `after` agrees with it (`after 0.5` runs on the 30th tick at 60).

### Step 43: tags

1. **The project's tags are kept in the project file** (`tags = [...]`), an entity's in its level (`tags = [...]` on the entity, as categories are). A copy's tags are its own, not taken from its file.
2. **Project settings › Tags is a list:** each tag with how many entities in the open level have it, a click on its name renames it in place, its bin deletes it, and + Add tag makes "Tag" (then "Tag2") at the top and starts renaming it. *Alternatives:* counts across every level (needs reading them all); a card per tag.
3. **Renaming or deleting a tag changes the open level's entities, as one undo step;** other levels keep the old name until opened, and Problems warns of a tag the project doesn't have, saying how to fix it. *Alternatives:* rewrite every level file at once. *Why:* the editor changes only the level it has open everywhere else too.
4. **Tag names are names game code can use** (letters, digits and `_`, starting with a letter, not one of Veer's words), as `Tag.Enemy`; the status bar says why when one can't be used.
5. **Chips go under the picked thing's name,** each with ×, then + Tag, a menu of the project's other tags (or where to add some). With several picked, the first's tags show and a change goes to them all.
6. **In game code:** the state `Tag`; `entity.hasTag`, `addTag`, `removeTag`; and a single module `World` with `tagged(tag)`, `within(at, distance, tag)` (nearest first) and `nearest(at, tag)` (`nothing` for none). Every one takes a tag: asking for any entity near a place can come when a game wants it.
7. **"By kind" moved to step 44,** where reading components by blueprint lives: asking which entities have a Health needs the same knowledge of what's on each entity.
8. **Looking is a pass over the level's entities each call,** with no grid yet: fine for hundreds of entities; a grid comes if the scale check finds it slow.

### Step 44: other entities

1. **Things are made from saved entity files,** named in game code by the state `EntityFile` (`EntityFile.Bullet` for `Bullet.centity`). *Alternatives:* `Thing`, which clashed with a data table named Thing; making blank entities from code (can come when a game asks). Files whose names Veer can't use are left out.
2. **A made thing's components are put on at once,** during the call, with the values chosen in the editor, so `projectile.get(Bullet)` works on the next line. *Alternative:* at the start of the next tick, as the level's are. *Why:* code that makes a thing almost always sets it up next.
3. **A made thing is the game's own,** not a copy linked to its file: its children are ordinary entities, and changes made while playing show in the review list as usual.
4. **Removing takes the children too,** and destroys the modules on them with Veer's `destroy`, so `exit` runs and anything holding them holds `nothing`. Veer had no promised way for a host to do this, so Veer 0.25.1 promises `V.destroy` to hosts (decision 181 there, a hosts-only fix).
5. **"Still there?" is `is e != nothing?`,** Veer's own way: no extra call.
6. **`get`, `has` and `all` take any module's name,** and count one built on it with `like`; **`World.having(Health)`** is step 43's "by kind".
7. **At most 10,000 entities in one make,** so a file nested too deep can't freeze the game.

### Step 45: projectiles

Renamed from Shot to Projectile by the project lead (2026-12-09); levels written with `[entity.shot]` still read.


1. **A projectile flies along its turn** (0 to the right, anticlockwise), the other way when mirrored, so firing is making it and setting `turn`. *Alternative:* a direction field on the card. *Why:* a turned bullet picture already points where it flies.
2. **Walls are tile maps and lines of ground; anything else with a collider is a thing.** Both send `Hit` (on the projectile) and `HitBy` (on what it hit); "Stops on" says which stop it. One going through things tells each thing once.
3. **It ignores what it starts inside,** so a gun inside its own collider doesn't shoot itself.
4. **Done projectiles are taken away by the engine** once their events are heard, their modules destroyed. *Alternative:* leave removing to game code.
5. **It looks along its whole way each tick** (as a line trace), so a fast projectile can't skip through a thin wall. It sees every layer unless its Hits layers say otherwise, and meets one-way platforms as solid unless its One-way says otherwise (added for Firefight, 2026-12-09: bullets passed through their own team, and shots up stopped under girders).
6. **A new projectile is 12 units a second, 20 units at most, stopped by both.** Speeds up to 10,000 units a second, ranges up to 100,000 units.
7. **A projectile is one of a copy's parts,** reset from its file like the others.

### Step 46: changing levels

1. **`World.changeLevel(LevelFile.Cave)`,** with the project's levels as the state `LevelFile` (as `EntityFile`, so a table called Level doesn't clash). It happens once the tick's code has run, never in the middle of it.
2. **What's kept is Veer's `single module`s:** code for the whole game, on no entity. Every module on an entity of the level left ends with Veer's `destroy` (`exit` runs). *Alternative:* entities marked to come along to the next level. *Why:* the roadmap's step said so, and it's the smallest; a "keep between levels" switch can come when a game wants one.
3. **In the editor, playing in another level keeps nothing:** the review list doesn't take changes made there, by the game or by hand, and Stop comes back to the level Play was pressed in, as it was. The status bar says so. *Alternative:* open the other level as a tab. *Why:* the editor's levels stay as they were saved.
4. **A level the project lacks, or one that can't be read,** is said in the Console and the game stays where it is.

### Step 47: screens

1. **Values are read by code the engine writes into the game's code:** a single module, `ScreenValues`, in the hidden file that loads a project's code, setting each reading text and bar every tick. So Veer checks every name, a misspelt one is a mistake in Problems naming the screen and element, and the words follow Veer's own text rules (`{…}`). *Alternative:* the engine reading a module's fields by name. *Why:* Veer gives hosts no way to reach a single module by its name, and this way the names are checked.
2. **Code sets elements by `ScreenPart.Hud.Gold`,** a state whose options are grouped by screen, rather than by words, so a misspelt one is a mistake before the game runs. A text that reads the game sets itself every tick, over what code set; code sets the others.
3. **Elements are pinned to one of nine places** (corners, edges, the middle), their offsets counted inward from an edge and as written from the middle.
4. **A text sizes itself** from its words and text size; pictures and bars have a size. Pictures show whole or one piece of an atlas (added on 9 December, at the project lead's asking).
5. **The Screen page saves at every change, and undoes as the clips and table pages do** (added on 9 December, at the project lead's asking): a drag, or a field typed in, is one step. Elements are drawn in the list's order, the last on top; reordering can come later.
6. **A level lists the screens it shows as it starts** on a Level card in Properties when nothing is picked (chips with + Screen); a level changed to from code shows its own as well.
7. **Screens draw over the game only while it plays,** in the view's frame of the active camera; the page shows them as laid out, a bar two-thirds full.
8. **New screens are called Screen (then Screen2…),** a name game code can use; a screen whose name it can't use is left out of `ScreenFile`.

### Step 48: saving and loading

1. **Game code asks:** `World.saveGame("Slot 1")`, `World.loadGame("Slot 1")`, `World.hasSave("Slot 1")`, a save named by words (letters, digits, spaces, `_`, `-`) so a game can have slots. Both happen once the tick's code has run.
2. **A saved game is the level as it is** (written as a level file is) **and every module on its entities, as Veer keeps one** (its state and every field). Loading leaves the level playing as changing level does, then puts each saved module on its entity again, its `init` run, then its saved values put back. *Alternative:* put modules back without running `init`. *Why:* Veer gives hosts `attach` and `restore`; a module whose `init` starts timers gets them, which a loaded game wants anyway.
3. **Code for the whole game saves itself with Veer's own `Save`,** which now keeps its saves in the same folder (it was in memory). *Why:* single modules aren't on entities, and Veer doesn't let a host reach them by name.
4. **A field holding another module is saved as `nothing`,** as Veer's `Save` does.
5. **While playing in the editor, saves go in the project's `.saves` folder,** hidden from the Library (names starting with a dot are). A built game's folder comes with building games, at the end of the 2D plan.
6. **Loading a save keeps nothing done in it,** as with going to another level; Stop comes back to the level played from. The project lead kept this on 9 December, asking that it be said plainly: Changes and the status bar say "Playing in Cave: changes made here aren't kept. Open Cave to change it."

## The launcher and the editor apart (9 December 2026)

Asked of the project lead: one program started again (not two), Project settings as a tab, a small window that can be resized, and the launcher closing once a project opens. The builder's smaller choices:

1. **The test scene opens the same way,** in the editor's own window, with the launcher closed.
2. **A project is checked before the editor starts:** one that can't be opened is said on the launcher's page, as before, and the launcher stays.
3. **The editor's window starts maximised,** and remembers its size and place apart from the launcher's. *Cost:* the editor's slot sizes, kept from before, start again at the design's once.
4. **A downloaded update goes with the editor:** it installs when the editor closes, not when the launcher does (which would replace the program while it runs).
5. **Renaming or deleting a project from the launcher no longer checks whether the editor has it open,** since the launcher can't see the editor's window; the system refuses where files are in use.
6. **Project settings' tab closes with its ×,** and File › Project settings… opens it again. It shows only while a project is open.

## Screen undo and pieces (9 December 2026)

1. **One undo history for every file page,** shared by the clips, table and screen pages (`steps.rs`), so they behave alike. A drag or a field being typed in is one step on the Screen page; the clips page still notes each change as it happens, as before.
2. **The ribbon's Undo and Redo follow the page in front:** greyed by what that file can undo, not the level's history. On Project settings they're greyed.
3. **Changing an element's picture forgets its piece,** since the new picture's pieces have other names. A piece that's gone shows as an outline and "A missing piece", as a look's does.

## 2D bones, step 1: skeletons (9 December 2026)

1. **A skeleton is in the game's pixels, up as up,** like the screens' sizes, so a skeleton made for 16-pixel art keeps its shape at any pixels-per-unit setting.
2. **A picture stands as drawn in the skeleton's own pose** and turns only as much as its bone turns from there. A first try turned each picture along its bone, which drew an upright body lying on its side and would have meant drawing every part sideways.
3. **Where a picture hangs on its bone is one of its own pixels, its pin,** set per bone. That's the "pivot" from the first mock-up, now part of hanging a picture on a bone, as the project lead pointed out.
4. **Bones are drawn in the file's order, the last in front,** and a skeleton's pictures all sort by their entity's feet, so they keep that order among themselves while the entity sorts against everything else. This needed one addition to drawing: a sprite can be sorted by a height other than its own feet.
5. **An entity can have a look and a skeleton both;** the skeleton is drawn in front of the look.
6. **A new bone hangs from its parent's end and points the parent's way;** a first bone points up.
7. **A skeleton file has an ID,** as entities point at it by file, as with clips.
8. **On the Skeleton page, pictures stand as drawn and bones are laid over them.** Turning a bone there sets which way it points over its art, not the art's angle, since the skeleton's own pose is where every picture stands as drawn. Game code (and bone clips, later) turn pictures with their bones. A setting for a picture's own turn can come if a game needs art drawn at an angle.
9. **Dragging a bone's end turns it in whole degrees; dragging its joint moves it in whole pixels.** Length is set on its card. The drawing zooms with the wheel; it doesn't pan yet.
10. **Removing a bone hangs its children on its parent,** their joints unchanged.
11. **Bones in game code are named by skeleton, `Bone.Soldier.Gun`,** grouped by the skeleton file's name as screens' elements are, so a misspelt bone is a mistake before the game runs. Using a bone of another skeleton stops the module with words naming the skeleton the entity wears.
12. **Five calls on an entity:** `turnBone`, `boneTurn`, `aimBone` (point a bone at a place in the world), `boneAt` and `boneEnd` (where a bullet leaves a gun). Turns are in the skeleton's own way, so a mirrored soldier aims with the same code.
13. **`Input.pointer()` keeps the mouse's last place over the game,** and is `[0, 0]` before that and when playing from the command line.
14. **Bone turns from code aren't kept in saved games yet,** nor shown on the Skeleton page while playing.

## Play: mistakes while running, and the view (9 December 2026)

The project lead couldn't move in a game being made and couldn't move the view. Two causes were found and fixed:

1. **A module stopped by a mistake while running was shown as a plain grey line.** Veer stops that module's code and the game goes on, so the player stood still with nothing red anywhere, and `--play` and `--smoke` passed. Such a mistake is now an error in the Console and is said in the status bar; `--play` and `--smoke` fail on it.
2. **The view was pinned to the game's camera every frame while playing,** even paused or held by a mistake. It now follows the game's camera only on frames the game ticks: paused or held, it pans and zooms freely, and it follows again as the game goes on (the project lead's choice).

What clicks and keys do in the view while the game runs was settled the same day by the Game tab, next.
3. **The Game tab** (the project lead's idea, built as the mock-up): Play opens a Game tab showing the game alone, through its own camera at its own size, with its screens over it, and it has the mouse and keys. Nothing is picked there. **Shift + Esc** lets go, so plain Esc stays the game's. The game runs on, and the level's tab comes forward to pick, move and pan while it runs (changes wait in Changes). Clicking the Game tab plays again, and its × stops the game, as Stop does. The level's view no longer follows the game's camera at all; only the Game tab does.
4. **Fixed the same day: the Game tab's camera didn't follow.** The game moved on while the Game tab's camera was borrowed to draw through, so the follow landed on the level's view instead. The game now moves on first, then its camera is drawn through.

## Bone clips (Alpha 1, Milestone 1)

1. **A pose keeps every bone's turn**, not only the bones turned at that moment. *Alternative:* keys per bone, each bone with its own timeline. *Why:* the mock-up's "whole poses at moments", and simpler to make and read.
2. **Bones turn evenly between poses** (the same speed all the way). *Alternative:* easing in and out of each pose. *Why:* a walk that eases at every pose looks like it stops and starts; easing can come as a pose's setting later.
3. **Turns not keyed are let go when another moment is picked.** *Alternative:* keep them until keyed or undone.
4. **No event when a bone clip played once ends yet.** *Why:* nothing needs it today; it's added when a game does.
5. **A bone code turns stays where code put it while the clip plays the rest.**

## Effects in the game (Alpha 1, Milestone 1)

1. **An entity's effect plays again as each round ends**, for ever: a torch, a chimney. *Alternative:* a Loop setting on the Effect card, playing once without it.
2. **`Effects.play` plays an effect once at a place**, its particles staying where they started, even if what asked for it moves. *Alternative:* an effect that follows an entity, which the Effect component already does.
3. **Adds light glows in the game too** (since 2026-12-25), dimmed with everything else in a dark level unless a Light shines there. *Alternative:* glowing at full strength in the dark, over everything in front of it.
4. **Particles are drawn in front of what stands beside them,** on the entities' layer. *Alternative:* a layer setting per effect.

## Hitboxes (Alpha 1, Milestone 2)

1. **The events are `Struck(Entity what, Hitbox with)` and `StruckBy(Entity attacker, Hitbox with)`**, not `Hit(Entity what, Hitbox which)` as the mock-up shows: `Hit(Entity what)` is already a projectile's event, and one event name can't carry two different things. *Alternative:* projectiles' `Hit` renamed, so both use `Hit`.
2. **Once a swing:** a hitbox strikes each thing once from when it comes on until it goes off. *Alternative:* once each frame it's on.


## The ready-made character (Alpha 1, Milestone 2)

1. **It runs with one action, an axis (Move, as a new project has it), not with Left and Right picked apart** as the mock-up shows: a new project already has Move, so a character works with no setup, and a gamepad's stick runs it part speed. Dropping through is down on the same axis with Jump. The card picks the axis and the jump button. *Alternative:* four actions picked one by one (left, right, jump, down), each a button.
2. **The grace after an edge is drawn as a short green stretch behind its feet** (how far it runs in that time), not as a second figure past an edge. *Alternative:* the figure, drawn at the nearest edge in the level.

## Saving with Ctrl + S everywhere (settled with the project lead, 2026-12-18)

The project lead chose one way to save: nothing keeps itself, every page saves with Ctrl + S as a level does. This replaces the pages that saved at every change and pull request 335's level saving itself. Earlier choices above that say a page "is saved at once" no longer hold.

1. **Play saves the pages' changes first,** said in the Console, so the game plays what the screens, tables, conversations, clips, effects, skeletons and code show. The level isn't saved: Play uses it as it is, as before. *Alternative:* Play uses the saved files and warns about pages with changes.
2. **Opening another clips file, skeleton or code file over one with changes doesn't open it:** the one with changes comes forward and the status bar says to save or close it first. Screens and conversations go behind on tabs of their own instead, so they never need this. *Alternative:* the Save, Don't save or Cancel question first.
3. **Translations still keep each change at once,** as do Project settings and renames that reach into other files (pieces, speakers): they aren't one file open on a tab. *Alternative:* the Translations page saving with Ctrl + S too.

## Tile maps rebuilt: the plan (2026-12-18)

The project lead signed off the mock-up and asked for the work to start; these were filled in while planning it.

1. **Painted cells belong to each level, not to the tile map's file.** The file says what the tiles are; each level paints its own ground with them. A map painted before is kept: its cells move into each level that shows it as the level opens. *Alternative:* the file keeps the cells and every level shows the same painting, as before.
2. **A tile is a cell of one of the map's pictures, named for game code, kept in the tile map's file.** An older map's tiles are its picture's pieces, taken over as they are. *Alternative:* tiles stay pieces cut in the Atlas window.
3. **Solid on a tile takes the place of the Collider card's floor tiles,** a map's old floor tiles becoming tiles that aren't solid. *Alternative:* both, the card's list winning.
4. **Joining neighbours and animation are left for later,** shown greyed on the tile's settings until a game asks for them. *Alternative:* built with the first version. *Since then:* both are built.
5. **One tile map page open at a time,** as the Clips and Skeleton pages: opening another over one with changes brings that one forward and says how to go on. *Alternative:* several, each on its own tab, as screens.
6. **The tile map's name is changed in the Library** (Rename), not on its page, since it's the file's name and levels name it by ID. *Alternative:* a name field on the page renaming the file.
7. **A tile map's painting tools stay in the level's Properties card for now,** made from the file's tiles; they move to the Tile map tab in the next pull request, as planned.
8. **In a level, the picked tile's settings are shown but changed on the tile map's page,** with a link to it, so a tile is changed in one place for every level. *Alternative:* editing them from the level, writing the tile map's file.
9. **Tiles or Values is chosen in the Tile map tab,** above the tiles, rather than on the paint bar as the mock-up drew it: the paint bar holds the tools, the tab what they paint with. *Alternative:* a switch on the paint bar.
10. **Fill doesn't paint values;** Brush, Rectangle and Line do, and the right button or Erase unsets them. *Alternative:* Fill painting a value over the joined cells showing the same tile.
11. **A random look's weight is a whole number from 1 to 100,** the tile itself having one too (1 unless changed); a cell shows each as often as its share of their total. *Alternative:* percentages that must add up to 100.
12. **The cell's place picks its random look,** not a seed or a roll at painting time, so the same map looks the same in the editor, every Play and on every computer, and nothing more is saved. *Alternative:* the pick saved with each cell, changeable by hand.
13. **A tile's outline collides as a solid body below where its slopes start, with its slopes and higher tops as lines walked on from above** (as lines of ground are), rather than as a solid shape from every side: the engine's moving keeps boxes and lines, and a slope stays smooth to walk. A slope's tile can be jumped up through from below. *Alternative:* full shapes, solid from every side, which needs moving to learn shapes other than boxes.
14. **Walking up a slope onto a block whose top it reaches isn't stopped by the block,** for every slope (lines of ground too), so a slope can lead up onto a step. *Alternative:* only for tiles' outlines.
15. **Tracing takes the tile's biggest patch of seen pixels** and smooths its steps (within a pixel) into slopes; points are moved onto whole pixels. *Alternative:* every patch, as separate outlines.
16. **Merged rows only, not rectangles:** whole solid cells side by side in a row become one box; rows aren't joined into bigger rectangles, which keeps the merging done as cells are found, with nothing kept between ticks. A turned map keeps a box a cell. *Alternative:* the biggest rectangles, kept with the map and made again when it's painted.
17. **Drawing isn't kept between frames, against the answer given** ("each piece's drawing kept until it's painted"): measured, building a piece's sprites takes about as long as copying kept ones would, so keeping them saved nothing. What was slow was looking at every piece of a huge map each frame to find those in view; they're now found by where they are, so a map of a million cells draws as fast as a small one. *Alternative:* keep each piece's sprites anyway, which costs memory for no measured gain.
18. **One bar across the top:** the darker bar is gone; the search and the project's and level's names sit at the ribbon's right end, before Play. The ribbon no longer folds, being the only bar. The search box shows as much of its words as fits ("Search or run a command", then "Search", then just the magnifier) and widens over the tools while open. *Alternative:* the names at the left, after File.
19. **Delete works on the list clicked in last,** everywhere: a click anywhere gives it back to the level (its view and Level list), and a list takes it when clicked in. So a file picked in the Library is deleted, never the entity still picked in the view; a conversation's node is deleted only once the graph was clicked in, not just because the pointer is over it. A file goes to the Recycle Bin without asking, as the menu's Delete does. *Alternative:* the list under the pointer has the key.
20. **One picture tab:** a double-click on another picture shows it on the same tab, as the tile map's page does; the list down its left shows the others. The Library's right-click keeps Atlas… (cutting into pieces) until the sprite sheet page takes its place. *Alternative:* a tab per picture.
21. **A sprite sheet is drawn wherever a picture is,** from its picture's pixels: a look, a clip, a tile map's picture or a bone can name a sheet and one of its pieces, so nothing else learns a new kind of file. *Alternative:* sheets only in looks and clips.
22. **The Atlas window is gone;** pictures already cut there keep their pieces and still show them, and Create sprite sheet on such a picture starts the sheet from them. Looks keep naming the picture, not the new sheet. *Alternative:* move every cut picture's pieces into a sheet as the project opens, pointing their looks at it.
23. **Snapping:** pieces are always on whole pixels; boxes drawn by hand can also snap to the grid's cells (a box covers every cell it touches), a tick under Snapping. *Alternative:* snapping to half cells, or to other boxes' edges.
24. **A new sheet is named after its picture (`KnightSheet`)** and made beside it without asking its name, then opened; rename it in the list or the Library. *Alternative:* the name window first.
25. **A joined piece is the box round the marked pieces;** marked pieces that don't touch still join, with a warning that the new piece covers the space between them. *Alternative:* refuse to join pieces that don't touch.
26. **The grid is held only by its start point and the first cell's own edges;** a drag anywhere else marks pieces. *Alternative:* every line holds the grid, with marking only while a key is held.
27. **A sheet saved with no pieces opens with every cell again,** as a new sheet does: taken-away cells are worked out from the pieces kept. *Alternative:* keeping the taken-away cells in the file.
28. **A sprite is a saved entity with a file ending of its own (`.csprite`):** it opens, is placed and is reached from game code (`EntityFile.House`) as any saved entity is. *Alternative:* a separate kind of file that only holds a picture and a cut.
29. **A picture's Create sprite makes the sprite in the `sprites` folder, named after the picture, and opens it,** without asking its name; Create › Sprite on the ribbon asks the name, then places a copy. *Alternative:* always asking the name first.
30. **The Level list's Add menu is on the empty room's right-click,** above New category. *Alternative:* on every row's right-click too.
31. **Contrast starts on a light grey (#CCCCCC)** and the chosen colour is kept per sheet only while its page is open, not saved in the file. *Alternative:* remembering the colour for every sheet, or saving it with the sheet.
32. **A sprite's cut sits beside its piece in the look,** the cut winning; choosing a piece or another picture takes the cut away. *Alternative:* one choice between a piece and a cut.
33. **The Atlas is offered on any one entity's Look card with a picture,** not only on sprite files, since a sprite placed in a level is an entity like any other. *Alternative:* sprite files only.
34. **The Atlas's snap is to a unit's pixels (16 here),** off as it opens. *Alternative:* the project's grid as the ribbon shows it, or on by default.
35. **An entity's record grew from 640 to 648 bytes** to keep the cut in the look (most sprites have one), the cut stored small (pictures are at most 8,192 pixels a side). *Alternative:* keeping it apart, which costs a lookup each frame per sprite.
36. **A sprite sheet has no By grid / By hand switch any more:** a sheet cut by hand opens with its boxes as pieces of its own over the grid, and is saved so. *Alternative:* keeping the switch for old sheets.
37. **Esc puts New cell down too,** as well as a second click and a right-click, as Esc does for every tool. *Alternative:* only the click and the right-click.
38. **The tools' colours:** New cell green, Join violet, Split amber, Take away coral, each with its key shown faintly after its name. *Alternative:* other colours, or keys only in the tips.
39. **A sheet's warnings are in a Checks card in its Properties,** with their areas outlined in amber on the picture; checked again once a drag or typing ends. *Alternative:* in the Problems tab with the project's other problems.
40. **Confirmed keeps quiet every warning wholly inside the confirmed area,** and Warn about confirmed areas again forgets them all. *Alternative:* forgetting one at a time.
41. **Take me there zooms so the area fills about a third of the view,** a tiny area shown with at least 32 pixels round it. *Alternative:* only moving the view, not zooming.
42. **The Sheet tab takes the Library's place while a sheet is in front,** as a tile map's Tile map tab does. *Alternative:* a tab of its own beside the Library.
43. **A piece joined, split or taken away loses its tags and its sorting by hand,** as it's a new piece. *Alternative:* a joined piece taking its cells' tags.
44. **In the Sheet tab, a double-click on a piece's picture brings it into view in the sheet,** and a double-click on its name renames it. *Alternative:* a single click bringing it into view.
45. **A piece's settings are the tile map page's own controls,** shown in the sheet's Properties as Piece settings for the one piece picked. *Alternative:* settings for several picked pieces at once.
46. **A piece keeps its settings when renamed or moved,** found by its box first, then its name; a piece joined or split starts plain. *Alternative:* keeping a joined piece's first cell's settings.
47. **A new tile map paints with sprite sheets;** a map with pictures of its own keeps the old page, as you chose (Start fresh). A map that names no sheets and has no pictures or tiles yet counts as new. *Alternative:* a choice in the New tile map window.
48. **A map's tiles are its sheets' pieces exactly the map's cell size;** other sizes (Assets) come in the next pull request. *Alternative:* the sheet's own Cells and Assets sorting deciding.
49. **When two sheets of one map have a piece of the same name, the first sheet's is used,** and Problems warns, naming both (pull request 397). *Alternative:* refusing to add the second sheet.
50. **Cell values renamed on a sheet are renamed in levels when the sheet is saved,** as a tile map's are (done in pull request 396).
51. **Layers are tile maps placed over each other;** New layer above adds an empty copy of a picked map one draw order higher. You'd prefer a layer manager inside one map, kept for later. *Alternative:* named layers inside one map.
52. **An Asset stands on its bottom-left cell and covers the cells its size reaches,** rounded up; a piece within one cell is an ordinary tile drawn at its own size. *Alternative:* anchoring at its bottom middle.
53. **An Asset blocks cell by cell when solid;** its traced outline isn't used on a tile map. *Alternative:* splitting its outline across its cells.
54. **Game code's setTile with an Asset paints all its cells,** and tileAt reads its name in any of them. *Alternative:* only its first cell.
55. **The Collision toggle sits at the sheet picture's top right,** blue, and while it's on the sheet's cutting tools and keys (New cell, Join, Split, Take away, dragging the grid) are set aside. *Alternative:* a tab beside the sheet.
56. **Solid and Collision left Piece settings,** set only in Collision mode, so there's one place for them. *Alternative:* in both.
57. **A random mix is kept as painted:** each cell gets one tile when painted, changed cell by cell after, rather than chosen again each time it's drawn. *Alternative:* the old Random looks, picked as drawn.
58. **Painting the same cells again gives a new mix,** each stroke its own. *Alternative:* the same cell always getting the same tile.
59. **Maps kept in a level without a file (the oldest kind, painted from Properties) have no random mix** (see 62). *Alternative:* adding it to their Properties palette too.
60. **A broken collision shape (crossing itself) is shown in red, never refused;** the game uses it as it is until it's fixed. *Alternative:* the game falling back to the whole cell while it's broken.
61. **While painting, the bottom drawer is the same Sheet drawer** (tags, Cells, Assets) for the map's sheets, and its tab is named Sheet; Ctrl + click makes a random mix. *Alternative:* the drawer's tab keeping the name Library.
62. **The oldest maps, kept in a level without a file, still paint from Properties' palette.** *Alternative:* giving them the drawer too, sorted by their picture.
63. **A new project's game keeps bars on screens of another shape, and the editor's view fills while editing.** *Alternative:* the game showing more of the world by default.
64. **The previews show six screens:** 16:9 (1920 × 1080), 21:9 ultrawide (3440 × 1440), 16:10 (2560 × 1600), 4:3 (1024 × 768), 32:9 (5120 × 1440) and a handheld (1280 × 800). *Alternative:* letting the developer add screens of their own.
65. **Crop to fill with Pixel-perfect goes up to the next whole step that covers the screen,** so pixels stay square but more is cut. *Alternative:* any size, pixels then uneven.
66. **The collision Shape switch reads Whole cell, Circle, Capsule, Points** (the mock-up's "Box" named for what it does), on a line of its own under its name, since four choices need the width. *Alternative:* "Box" in the card's row.
67. **A round shape's outline has 24 points** (12 round each end, the tips included), and its middle moves on half pixels. *Alternative:* more points, or whole pixels only.
68. **A piece's collision outline moves with its pivot,** so collision stays on the art; a piece with no outline still blocks its whole cell. *Alternative:* collision staying with the cell.
69. **The pivot sits at a piece's bottom middle unless moved, on whole pixels inside the piece;** a marked piece's handles skip its bottom middle, where the pivot is. *Alternative:* a centre pivot, or handles on every edge.
70. **A folder's name is letters and digits starting with a letter,** like a piece's, though game code never uses it. *Alternative:* any name, spaces allowed.
71. **A click on a folder opens it** (not a double-click), and a folder is renamed from its right-click menu; deleting one keeps its pieces, moving them up. *Alternative:* double-click to open, F2 to rename.
72. **The painting drawer shows only folders that hold tiles;** empty folders show on the sheet's page alone. *Alternative:* empty folders in the painting drawer too.
73. **While making an animation, a click always adds a frame** (a piece may come twice); a right-click on a numbered piece or Backspace takes a frame out, rather than a second click. *Alternative:* a second click taking it out, with repeats added another way.
74. **An animation's collision and other settings are its first frame's,** and one whose first frame is bigger than a cell is drawn whole from its cell, blocking that cell. *Alternative:* settings of its own.
75. **The New animation card sits under the Pieces card,** so the button that started it stays where it is. *Alternative:* the card at the top of Properties.

## The core review (2026-12-22)

- **Left alone: the same game may play differently on two different computers.** Turning things uses the system's sine and cosine, whose last digit can differ between systems. It matters only once two computers play one game together, so it's settled with networking. *Alternative:* the engine's own sine and cosine now, a little slower.
- **Dropping through a one-way tile platform drops through its whole row,** however far it reaches, so running never lands back on it. *Alternative:* only the tiles underfoot.
- **A projectile is hit by what walks onto it,** even one standing still, so a mine is a projectile with no speed. *Alternative:* only a flying one.
- **A saved game keeps copies as the game's own entities,** not linked to their files, so everything that happened to them is kept. Changing a file afterwards doesn't change them in a game saved before. *Alternative:* keep the link, and note only what differs.
- **What an `init` does to entities isn't done again on loading,** so nothing saved is moved or made twice; its fields are put back after it. *Alternative:* `init` doesn't run at all.
- **A file's own links come back on its copies:** taking one off a copy lasts until the level is opened again. *Alternative:* links as a part a copy can have as its own.

## Milestone 6: Cascade Flow (2026-12-23)

- **Joining an entity to a place gives where it stands,** and anything can be joined to a Words slot. *Alternative:* a node of its own for each.
- **Hear with another flow or code file picked hears every one of them in the level as the game starts,** not ones made later. *Alternative:* pick one entity.
- **A Cooldown's seconds are typed, never joined,** as in Cas. *Alternative:* a wait of its own that can change.
- **"Repeat until" was left out:** a line that goes back with a Wait in it does the same, and one without a pause is a mistake. *Alternative:* a node for it, which can freeze a game.
- **Rarely used maths (sine, noise, logarithms) has no nodes;** a code file can do it. *Alternative:* a node each.
- **A node turned off is gone past:** the line goes on to the next. *Alternative:* the line stops there.
- **A flow named as something else already is** (another flow, a code file's module, something of the engine's) is left out of the game and says so; the rest runs. *Alternative:* no Play until it's renamed.
- **`World.tileMap()` was added for game code:** the level's first tile map, which tile nodes use when no map is joined. *Alternative:* always joining the map.
- **The Conversation page wears the same new look:** lines are blue, choices and branches green, ends purple; the menu on a right-click offers every kind, where it added a line before. *Alternative:* its own colours.
- **A deleted variable, event, state or own node leaves its nodes on the page, marked,** so nothing is lost by surprise. *Alternative:* the nodes go with it.
- **An entity's line dropped on a node goes to the first slot that fits, Who if none is open.** *Alternative:* only onto a slot itself.
- **Tick boxes on nodes for true and false,** rather than a list of two. *Alternative:* a list saying True and False.
- **The game goes on while a flow is in front,** with its keys let go, so a flow can be watched; coming to the page lights up what ran in the last four seconds. *Alternative:* the game waits, as on other pages.
- **A node that stops its flow while playing is marked until the next Play,** and the Console names it. *Alternative:* the Console alone.
- **A flow can't use another flow's own nodes:** it sends an event, or sets a variable. *Alternative:* own nodes others can use, with Who.
- **Making nodes into one is refused, saying why, when it would change what the flow does:** more than one way in or on, a state or a start among them, or a way that stops while another goes on. *Alternative:* own nodes with several ways out.
- **The sample made with flows stands beside the first level** (`samples/flow-level`), which stays as the manual's chapter makes it. *Alternative:* the first level itself in flows.
- **A node of your own can't be used inside itself,** straight or through another. *Alternative:* allowed with a Wait in it.
- **A value is worked out each time it's used,** so one dice joined to two nodes is rolled twice; only a Check rolls once for all its ways. Keep it in a variable to use the same roll again. *Alternative:* each value worked out once for the whole line.
- **A flow whose list of choices is called as another's is left out** and says so, so the rest of the game runs; a copy of a flow with its own list needs its list renamed. *Alternative:* two lists of one name, each kept to its flow.
- **Clips are called animations everywhere in the editor and the manual** (the project lead, 2026-12-23); a sprite sheet's own, painted as tiles, are tile animations.
- **Game code says animation too** (the project lead, 2026-12-23): `entity.animation`, `Animation.Walk`, `AnimationEnded`, `entity.boneAnimation`, and files ending in `.canim`. A project's files get the new ending as it opens; code with an old name is told the new one, not changed by itself. *Alternative:* the code changed as the project opens.
- **Frames are picked from the whole sheet** (the project lead, 2026-12-23), a drag filling every direction at once, each row one; mirroring right for left is there, off at first. The rows go clockwise from Down unless it's said otherwise. *Alternative:* no order guessed, each row given by hand.
- **A picture not cut yet is cut as its frames are picked,** its columns and rows guessed from the gaps between frames; its sprite sheet is made beside it. *Alternative:* always cut on the sheet's own page first.
- **A direction with no frames shows the nearest that has some,** where a new one began with a copy of the first's. *Alternative:* the copy.
- **Which animation plays first is chosen on the entity's Look card,** not in the animations file, so two entities can begin differently. *Alternative:* a tick in the file's list.

## Ripped sheets (2026-12-24)

- **Every tool works on the parts pulled apart,** not only looking and picking: cutting, drawing on the picture, collision, pivots and tile animations. A drag stays in the part it began in. *Alternative:* only picking, the rest on the plain sheet.
- **A `.rip` file isn't shown in the Library** when its picture is beside it, and is renamed, moved, copied and deleted with it. *Alternative:* a file of its own.
- **One that doesn't fit its picture** is a warning in the Console and a line on the sheet's View card. *Alternative:* the Console alone.
- **Ripped or Plain isn't kept with the sheet:** it opens Ripped each time. *Alternative:* remembered.

## The sound suite (2026-12-24)

- **The player's volumes in game code:** `Settings.setMusicVolume( … )` and `Settings.setSoundsVolume( … )` beside `Settings.setVolume( … )`, each with one to read it. *Alternative:* one method with the group named, `Settings.setVolume(Volume.Music, 0.5)`.
- **Half way along a volume sounds half as loud:** the player's volumes follow the ear, where they followed the sound wave. *Alternative:* as before, where most of a slider did little.
- **Sounds past 10 seconds are read from their file as they play.** *Alternative:* a setting for each sound.
- **Past 64 sounds at once the quietest gives way,** if the new one is louder. *Alternative:* the oldest.
- **All sounds together are held back a little when they'd crackle.** Only a crowd of loud ones is touched. *Alternative:* off, or a setting.
- **A sound is a file of its own, `Footstep.csound`,** pointing at its recordings by their IDs, so they can be renamed and moved. *Alternative:* settings kept beside each sound file.
- **A plain sound file still plays by its own name,** so older games are as they were; one made from it takes the name if they're the same. *Alternative:* only sounds made here.
- **Make a sound from it takes the numbered ones beside it too** (`step_01` to `step_05`). *Alternative:* only the one clicked.
- **New sound starts as a coin made here,** or as what its name says (a sound called Laser starts as one). *Alternative:* empty.
- **A made sound is heard as soon as a slider is let go.** *Alternative:* only with Play.
- **Past a sound's own most at once its quietest gives way, the oldest first.** *Alternative:* the new one is left out.
- **Trim the silence and Make equally loud work on recordings up to 10 seconds.** *Alternative:* long ones too, which would take a moment.
- **Changes in Settings › Sound multiply with the player's own volumes,** so 100% for a player is as loud as the game is made. *Alternative:* the settings only as where a new player starts.
- **Music is quieter during a conversation and goes on while the game is held,** unless Settings › Sound says otherwise. *Alternative:* never changed.
- **Make the screen makes `Options.cscreen` and `OptionsScreen.cas`,** plain files to change, once: asked for again it opens the screen. *Alternative:* a screen built into the engine.
- **The Console's Sounds are off at first** and nothing of them is kept until they're on; the last 200 are. *Alternative:* always kept.
- **Where the Console's bar is narrow its chips show an icon and a count.** *Alternative:* the last ones hidden, as before.
- **A frame has one sound,** in every direction the animation faces; it follows its frame when frames are moved or taken out. *Alternative:* several a frame.
- **A frame's sound plays where its entity stands,** quieter further off. *Alternative:* the same everywhere.
- **A placed sound is heard from the middle of the game's view,** as sounds played from code are. *Alternative:* from the player.
- **An entity with a zone has its sound heard all over the zone;** one without is heard round it. *Alternative:* a sound part of its own for zones.
- **A sound always playing goes on as if it had played since the game began,** so coming back to a river never starts it afresh. *Alternative:* from its start each time.
- **At most 16 sounds always playing at once, the nearest.** *Alternative:* only the 64 there are for everything.
- **A sound dropped on something goes on it, elsewhere on an entity of its own.** *Alternative:* always its own.
- **Listen hears from the middle of the editor's view.** *Alternative:* from the pointer.
- **The farm sample shows the suite:** footsteps, digging, watering, the pick, birds, drips in the mine, and the options on the O key. *Alternative:* a sample of its own.

## The camera and screen moments (2026-12-25)

- **A pan stays until it's told to come back** (`Camera.pan( … )`, then `Camera.panBack( … )`), and the camera goes on following beneath it. *Alternative:* it comes back by itself after a while.
- **A pan may leave the room or the map the camera is kept in,** to show another place. *Alternative:* never shown past them.
- **A fade covers the screens too, a flash only the level.** *Alternative:* both under the screens, or both over.
- **A level change with a fade holds the game still while it goes dark,** then comes back from black: `World.changeLevel(LevelFile.Cave, 0.4)`. *Alternative:* the game runs on while it fades.
- **Slow motion runs fewer ticks a second,** so everything slows together, code and all, and the same things happen in the same order. Very slow moments look a little choppy. *Alternative:* the same ticks, each shorter, which is smoother but can make a game play out differently.
- **`World.slow` and `World.freeze` are counted in the player's seconds,** not the game's. *Alternative:* the game's, so half speed lasts twice as long.
- **Sounds go on at their own speed in slow motion.** *Alternative:* lower and slower with the game.

## Menus by keys and gamepad (2026-12-25)

- **The game's own Move and Accept actions work a menu** (Jump where there's no Accept), as they do a conversation, so a menu needs no keys of its own. *Alternative:* fixed arrow keys and Enter.
- **They work while the game is held still,** as by a pause menu, so buttons over a running game never take the player's keys. A title screen says **Always** and a hotbar **Never** (**Keys**). *Alternative:* a tick needed on every menu.
- **The top button is lit as a menu opens,** in the colour buttons have under the mouse, and the mouse coming onto a button takes the light with it: one button is lit at a time. *Alternative:* nothing lit until a key is pressed.
- **Past the last button it goes round to the first,** and held, it goes on after 0.4 seconds. *Alternative:* it stops at the last.

## Moments (2026-12-25)

- **Two ways to play one:** `Moments.play(Moment.Bang, place)`, and `Moments.playOn(Moment.SwordHit, entity, who.position)` for one that flashes, squashes or pushes someone. The last place is where the hit came from, so the push goes away from it. *Alternative:* one call, where nobody is flashed or pushed.
- **A moment's times are the player's,** so a freeze of 0.06 s takes 0.06 s of its timeline and what comes after it starts right as it ends. *Alternative:* the game's time, where a freeze takes none.
- **A push stays where it ends,** and walls stop it. Everything else goes back to how it was. *Alternative:* pushed and pulled back.
- **A moment is felt whole within half its reach and weaker from there;** effects and sounds in it play however far away it is, sounds by their own distance. *Alternative:* all or nothing.
- **On its page a moment is shown on something in the level that's open,** twice as close as in the game, as if hit from the left. *Alternative:* a small scene of its own.
- **A new moment called Hit, Bang or Hurt starts as that one;** another starts as a hit. *Alternative:* empty.
- **At most 64 moments at once,** the oldest ending. *Alternative:* the weakest.
- **A moment on an animation's frame is played on whoever is animated,** in every way it faces, and pushes nobody, as no hit came from anywhere. A swing that hits someone plays its own from code. *Alternative:* also played on whatever the frame's hitbox strikes.
- **With Flashes off, the whole picture never flashes;** what a moment is on still changes colour for its blink, and a fade still fades. *Alternative:* those off too, which can hide that a hit landed.
- **The options screen made by the editor has both switches;** one made before keeps what it had. *Alternative:* the old one changed.

## Effects that land, start another and leave a trail (2026-12-25)

- **Particles meet what blocks a walker:** ground, walls, and one-way platforms from above. An effect on something passes that thing's own collider. *Alternative:* only the ground's tiles.
- **They land on every layer until some are unticked.** *Alternative:* only layer 1.
- **An effect started by another starts none itself,** and one that goes on for ever is never started this way; Problems says so. *Alternative:* a few deep.
- **At most 256 started this way at once** in a game, and 64 by one effect in a tick; past that no more start. *Alternative:* no limit, and a slow game.
- **A particle lying on the ground hits nothing:** only a real landing or bounce starts another. *Alternative:* it goes on starting them as it slides.
- **A trail is where a particle has been, in its own colour,** fading out behind it and gone when it goes. *Alternative:* it stays a moment longer.
- **The page's pretend ground is only the preview's,** dragged up and down, and never saved. *Alternative:* kept with the effect.

## Trails on entities (2026-12-25)

- **A trail starts off,** and is turned on by `entity.trailOn` or by the frames ticked for it. *Alternative:* on from the start.
- **A frame's tick turns on the trail of whoever is animated and of what's on them,** so a hero's slash lights the sword it holds. *Alternative:* only its own.
- **Copies are in one colour, pale blue, and hold the hat and the sword too.** Set **Coloured** to Its own to keep their colours. *Alternative:* its own colours at first.
- **Standing still leaves no copies,** and a move further than 6 units between two pictures breaks a ribbon, as that's a teleport. *Alternative:* a streak across the level.
- **A ribbon's ends are typed, with a line between them in the view.** *Alternative:* dragged in the view too, which adds a mouse action to ask about.
- **A trail is only drawn:** it touches nothing and game code can't read where it is. *Alternative:* something that can hit.

## Stopping code (2026-12-25)

- **Only a game played with a stop set can stop,** as its code then runs about a quarter slower. A stop set while a game that has none is playing works from the next Play. *Alternative:* every game played in the editor able to, and always slower.
- **Stop at a mistake is off at first.** With it off, a mistake pauses the game and says so, as before. *Alternative:* on at first.
- **While stopped, Pause in the top bar goes on, and Step runs one line.** No new keys were added. *Alternative:* keys of their own, for you to choose.
- **Things moved in the level while stopped stay moved** as the game goes on. *Alternative:* the level can't be touched until it does.
- **New code saved while stopped goes in once the tick has ended.** *Alternative:* the stop ends at once.
- **A stop goes with its line** as code is typed over it, and one on a line with no code goes to the next that has some. *Alternative:* it stays on its number.
- **A condition compares one thing with another** (`hp < 0`, `left == much`, `entity.position.x > 4`, `not flying`). One that can't be asked stops anyway, and says why. *Alternative:* any code, which could change the game while asking.
- **A field's value can be tried while stopped; a variable's is only shown.** *Alternative:* both.
- **Stops last until the editor closes.** *Alternative:* kept with the project, for you only.
- **A mistake inside a flow isn't stopped at,** as a flow has no lines: it's said and marked on its node, as before. *Alternative:* stopping on a node.

## The player (2026-12-25)

- **A game on its own is played by the same code as Play in the editor,** in a second, smaller program beside the engine. *Alternative:* a player written apart, smaller still, which could play a game differently.
- **`quit;` in the editor is now as pressing Stop.** Before, it was said as a mistake. *Alternative:* the game stands still.
- **When a game's code can't start at all, the player says why** in its window, in the words Problems uses. *Alternative:* the window closes.

## Graphics (2026-12-25)

- **Each mode is tried before the window opens:** it draws a small picture that's read back, so a mode that draws wrongly is passed over like one that fails. *Alternative:* trusting what the driver says.
- **A mode that crashed the game last time counts as failed** there until the driver changes. If everything failed before, all are tried again. *Alternative:* the player chooses by hand.
- **Compatibility is Windows' own way of drawing with the processor,** so nothing is added to the game for it. *Alternative:* one built into Cascade, bigger and slower.
- **A lost card is taken up again in the same window, four times within a minute at most.** *Alternative:* no limit, and a game that flickers for ever.
- **Buttons are heard after waiting for the screen, not before,** so a press shows about a frame sooner. *Alternative:* the usual order.
- **15 frames a second while another window is in front.** *Alternative:* as fast as in front.
- **Playing in its own window plays what's saved,** from the first level, and says so if something isn't. *Alternative:* saving everything first.

## Smoothness, memory, and what players choose (2026-12-25)

- **Drawing between ticks is off at first,** as it shows things up to a tick late. It moves things, the camera, words and particles; not how they're turned, nor lights. *Alternative:* on at first.
- **A move of more than 3 units in a tick is a jump,** and isn't drawn on its way. *Alternative:* a setting.
- **A sheet of pictures doubles one way at a time,** so a full one takes twice the memory, not four times. *Alternative:* always square.
- **Pictures the level shows are never let go,** even past Pictures kept ready. *Alternative:* a hard limit, and gaps in the picture.
- **Another graphics mode counts from the next start.** *Alternative:* at once, with the window opened again.
- **A mode the player chose is tried first, and the others if it fails,** so a wrong choice never locks them out. *Alternative:* only theirs.
- **The ready-made options screen has Full screen, Vertical sync, Most frames and Graphics too.** One made before stays as it is. *Alternative:* a second screen for them.

## The window and starting (2026-12-25)

- **In a window that's put away, a game that goes on plays on unseen.** *Alternative:* it stands still until it's back.
- **The window appears once it has something in it,** so it's never seen empty. *Alternative:* at once, white for a moment.
- **The loading picture grows in whole steps,** and what's pressed while it shows isn't heard by the game. *Alternative:* a press skips it.
- **Music and sounds start when the loading picture goes.** *Alternative:* under it.
- **Alt + Enter is kept as the player's choice,** as Full screen on the options screen is, when the project lets players choose; otherwise it lasts until the game closes. *Alternative:* never kept.
- **A window left on a screen that's gone opens in the middle.** *Alternative:* wherever it was.
- **The window's place is remembered, and the screen kept awake, at first;** one copy at a time isn't. *Alternative:* all off.
- **The screen is kept awake only while the game's window is in front.** *Alternative:* always.
- **Playing from the editor in its own window always opens another copy,** so what's tried is always what was just made. *Alternative:* the one running comes to the front.
- **Renaming or moving the first level keeps it the first level.** Before, the project lost it.

## Sound output, gamepad and mouse (2026-12-25)

- **With no sound card, sounds play on unheard,** so they end when they should, and are heard as soon as there is one. *Alternative:* silence until the game starts again.
- **A trigger counts from 0.30 of the way;** it was half way before. *Alternative:* half way still.
- **`Input.rumble(strength, seconds)` and a Rumble part in moments,** both dying away as shaking does. *Alternative:* a rumble that stays as strong until it ends.
- **Rumble is a switch on the ready-made options screen,** and `Settings.setRumble` in code. *Alternative:* only in code.
- **Hearing the gamepad while another window is in front is off at first,** and never happens in the editor. *Alternative:* on.
- **The pointer hides after 3 seconds still, and at once when a gamepad is used.** *Alternative:* always there.
- **A pointer's picture is as big as the game's pixels are, up to 256 of the screen's pixels.** *Alternative:* its own size.
- **The pointer is kept inside the window only in full screen.** *Alternative:* in a window too.

## Who made it, logs and crashes (2026-12-25)

- **A log is written by a game in a window of its own,** in its saves folder's `logs`, up to 4 MB each. *Alternative:* the editor's own playing too.
- **A game stopped by the computer or its graphics gets its report the next time it starts,** as nothing of it was left to write one. *Alternative:* a second program watching over the first.
- **A game that can't start at all says why in a window of the computer's,** as it may have none of its own. *Alternative:* only where it was started from.
- **Project settings › Debugging is now When something's wrong,** with Logs and reports beside While playing. *Alternative:* the old name.
- **The save folder's name is empty until the first export keeps the game's name there.** *Alternative:* written as the project is made.

## Compiled code and the pack (2026-12-25)

- **A pack has only what the game reads:** no code, flows or tables (they're in the compiled code), and no lines of code in its screens, conversations or saved entities. *Alternative:* everything in the project.
- **A game is found by its program's name:** `Meadow.exe` plays the `Meadow.cpack` beside it, or the one in it. *Alternative:* a fixed name.
- **Each file is checked as it's read,** not all of them as the game starts, so a big game starts as fast as a small one. *Alternative:* a check at the start.
- **Saves go in the player's own folder** (`AppData\Roaming`), under the save folder's name. *Alternative:* beside the game.
- **Exporting twice keeps what's the same where it was,** until gaps are a quarter of the pack; then it's put in order again. *Alternative:* in order every time, and a bigger download for players.
- **The folder with finished games isn't shown in the Library.** *Alternative:* shown.

## Pictures and sounds made ready (2026-12-25)

- **Pictures seen in the same levels share sheets,** up to 1,024 pixels a side each; bigger ones have a sheet to themselves. *Alternative:* by folder.
- **A picture's see-through edges are cut but for one pixel,** so a smooth picture's edge fades as it did. *Alternative:* all of it.
- **Smaller pictures are blocks the card reads as they are (BC3);** a card that can't gets them whole, from the same file. *Alternative:* a newer kind, truer but slower to make.
- **A file counts as used when its ID, its place or its name is in another's,** and any word in the code that's a file's name counts. *Alternative:* only what's certain, and a file missing from a game now and then.
- **Good is 192 kbps for music and 160 for sounds;** Small is 112 and 96, Best 320 and 256. A sound longer than 20 seconds counts as music. *Alternative:* asking for each.
- **An Ogg file that's small enough already goes in as it is,** as squeezing it again only makes it worse. *Alternative:* always.
- **A sharp picture between two pixels at its own size is never blended now.** Before, the card chose for each pixel. *Alternative:* as it was.

## Making the finished game (2026-12-25)

- **`Build.has(Feature.Demo)`** is how code asks what this build is: words an export gives it. Playing in the editor has none of them. *Alternative:* the editor plays with the first export's.
- **A game is made whole in a hidden folder beside its own, tried there, and only then put in place,** so one that's stopped, or that starts in no way of drawing when it's tried, leaves the last as it was. *Alternative:* written over it.
- **Only files the last export made are taken away;** anything else in its folder stays. *Alternative:* the folder emptied first.
- **It's tried for 90 frames in each graphics mode it may use, with saves of its own.** A mode this computer hasn't got is said, not counted as a failure. *Alternative:* the first mode only.
- **An export for testing has a Console button in its corner,** with its code's mistakes in full. Stopping at a line isn't in it, as the game has no source. *Alternative:* the source put in too.
- **In a finished game, mistakes in its code are only in the log,** never on the player's screen. The export says whether the game plays on, says something went wrong, or closes. *Alternative:* shown as in the editor.
- **All a game's files are looked through as it starts, behind what's going on,** and it closes and says so when some are damaged. *Alternative:* off at first.
- **The certificate's password is asked each time and never written down;** an export from the command line reads it from `CASCADE_SIGN_PASSWORD`. *Alternative:* kept in the project.
- **The licences of what the engine is made with go beside every game** (`licences.txt`), or in it when it's one file: starting it with `--licences` writes them out. *Alternative:* a page in the game.
- **A game in one file isn't split into parts;** a folder or a zip can be. *Alternative:* none.

## The Export page (2026-12-25)

- **A project with no exports of its own shows one, Windows,** kept in the project's file only once something in it's changed. *Alternative:* written as the page opens.
- **The first export keeps the game's name as its save folder's,** so renaming the game later loses nobody's saves. *Alternative:* asked.
- **Pages open in the editor are saved as an export starts,** as they are for Play; a level that isn't saved is said beside it, and goes in as last saved. *Alternative:* everything saved at once.
- **Exporting goes on whatever page is in front,** and the editor can be used meanwhile. *Alternative:* a window over everything.
- **A game being tried opens behind other windows, in a window whatever it starts as, and unheard.** *Alternative:* as players will see it.
- **About how big is worked out from each file,** its pictures squeezed for real and sounds from how long they are. The most squeezed is guessed as Balanced is, which is a little more. *Alternative:* only what the last export was.
- **Several exports made together don't open their folders or play after.** *Alternative:* each does.
- **An export's row in the list always shows its settings;** what came of the last one is a click away, beside them. *Alternative:* whichever was seen last.

## Without a graphics card (2026-12-25)

- **Pictures are read in another way when there's no graphics card,** which looks the same to the pixel and is several times quicker there. *Alternative:* one way for all.
- **The checks export the platformer sample on Windows and start it,** and keep the game as a download. They fail if it doesn't draw in a mode that computer has. *Alternative:* only when asked.

## The review of 25 December

What a bug's fix had to choose, for the project lead to change.

- **A game never goes where the project's own files are, nor over a file its export didn't make:** the export says so and stops. *Alternative:* asked each time.
- **A sound set to go on until it's stopped goes on when code or a frame plays it,** until `Sound.stopSound` ends it (the project lead, 2026-12-25) or the game goes to another level. It's `stopSound`, as `stop` is one of Cas's own words. *Alternative:* it goes on into the next level.
- **Slow motion waits behind a freeze, and goes on after it.** *Alternative:* the freeze ends it.
- **Music is played without the small differences in pitch and loudness its sound says,** which are for footsteps and the like. *Alternative:* music differs too.
- **The project's settings are written as a drag or typing ends,** not on each step. *Alternative:* a Save button.
- **A picture a palette changes is kept exact in a finished game,** even where Smaller was chosen, as a palette finds its colours only in an exact one.
- **A flow's variable or event renamed is followed by levels, links and other flows as the flow is saved,** so one undone before that changes nothing else. *Alternative:* at once.

## The new screen page (2026-12-25)

- **Screens reach the edges of a window that shows more of the level.** They used to stay in the middle, as wide as the game's own picture. *Alternative:* kept in the middle, or chosen for each screen.
- **The windows to try** are eight common ones, two of them phones. *Alternative:* the developer's own sizes as well.
- **The safe area is 5% in from each edge.** *Alternative:* each window's own.
- **What's behind is the level that's open,** as its camera starts. *Alternative:* any level of the project.
- **A part dragged from Pictures goes on the screen itself,** not in the panel under it. *Alternative:* in that panel.
- **Until a game has been played, a value's name stands in for it** (`Bag.gold` shows as gold). *Alternative:* the code as it's written.
- **Values tried are forgotten when the page is closed.** *Alternative:* kept beside the project.
- **Overlapping words are always pointed out,** in parts that sit in the same one. *Alternative:* only while trying values.
- **A part in a row or a column still has its offset the other way,** and those that Fill split the room left. *Alternative:* spread evenly, or lined up at the far end.
- **Only panels and pop-ups can Fit what's in them.** *Alternative:* buttons fitting their words too.
- **What a part is tied to wins over what code sets by hand,** as both are done every tick and the tie is last to be read. *Alternative:* code's until it lets go.
- **What's drawn or dropped is pinned to the corner, edge or middle it's nearest,** so it stays there in any window. *Alternative:* always the top left.
- **A tool is put down once it has drawn one thing.** *Alternative:* kept in hand until another is taken.
- **The pen stays in hand after a shape,** to change its points; the other tools are put down. *Alternative:* put down too.
- **A shape of three points or more is closed and filled** as it's finished. *Alternative:* left open.
- **What a part holds grows with it as it reacts,** but in a list each item grows alone. *Alternative:* only the part itself.
- **Nothing reacts on the screen's own page,** so nothing moves while it's worked on; Reacts shows each look small. *Alternative:* it reacts there too.
- **An outline is left off words of nearly its own colour,** as dark words in a dark line can't be read. *Alternative:* always there, and the developer picks another colour.
- **Pixel art makes the project's own font into whole pixels,** which is rough under 12 px. *Alternative:* a pixel font that comes with the engine.
- **A look is one screen's,** so a menu can glow while the game's own bars stay plain. *Alternative:* one for the whole project.
- **A player may have words from 80% to 150% and screens from 75% to 125%,** until a screen says otherwise, and only once a game's code sets them. *Alternative:* as made until each screen allows more.
- **A size a screen doesn't allow is brought to the nearest it does.** *Alternative:* that screen left as made.
- **The ready-made dialogue box makes long words smaller** instead of ending them with "…", so bigger words are never cut off. *Alternative:* as it was.
- **With several parts picked, Properties lists them** and offers to copy or take them away. *Alternative:* settings they share, changed on all at once.
- **Several parts are moved together but resized one at a time.** *Alternative:* handles round them all.
- **A text's curve is part of a circle that longer words go further round.** *Alternative:* words along any line drawn with the pen.
- **In pixel art, curved words step up and down and their letters stay upright,** as turned pixel letters can't be read. *Alternative:* turned too.

## Fixes from the farming game's report (2026-12-25)

- **Numbers read back as they were written up to six decimals** (`entity.position` set to 7.4 is 7.4). The engine still keeps about seven digits, so one worked out with more, such as a third, reads back a hair off. *Alternative:* everything kept with twice the digits, which takes more memory and time in big levels.
- **A script points at a screen's part by its name,** and a click that lands on nothing is a warning, not an error, so a script can try that too. *Alternative:* places in pixels.
- **A saved game keeps every single module but those unticked** (the project lead, 2026-12-25). One left out stays as it is when a game is loaded, rather than starting afresh. *Alternative:* it starts as its code writes it.
- **A `lock` whose value is written out isn't saved,** so changing the number in an update changes it for old saves too; one worked out as the game starts is saved.
- **A single module's field holding another module is left as it is by loading,** where one on an entity comes back as nothing. *Alternative:* nothing for both.
- **Single modules are put back before the loaded level's code starts,** so an `init` there reads the loaded day or money. *Alternative:* after.
- **A click stays on a screen that shows something to click** (the project lead, 2026-12-25), and passes through one that doesn't. It's the button going down that counts: dragged off the screen it's still the screen's, and dragged onto one it's still the game's. *Alternative:* where the mouse is each moment.
- **`Screens.pointedAt()` says the keys' button first,** then the one under the mouse. *Alternative:* two calls.
- **`CameBack` is sent when a kept level is come back to,** with how many seconds it was left, and not the first time it's entered: its code's `init` does for that. *Alternatives:* levels that go on running while they're left, which costs time each tick for every one kept; or each entity told on its own.
- **A conversation's values are worked out as its line is reached,** and stay so while it's shown. *Alternative:* read all the time, as a screen's are, so a line could change as it's typing out.
- **A translated line can use only the values its own line has.** *Alternative:* any code, checked for each language.
- **A row is shown by the first picture or tile in its own table,** so an item's icon stands beside it wherever another table names it. *Alternative:* a setting for which column shows it.
- **A click on a cell that names something opens its list,** and only something in the list can be kept. A paste or an import can bring in a name that isn't there yet; it's red, and a mistake in Problems. *Alternative:* a double-click, as for typed cells.
- **Other tables follow a renamed row once its own table is saved,** so nothing is half done; an animation, once its file is. A piece's or a sound's rename is followed at once. *Alternative:* everything at once, saving the table for you.
- **Enter or Space turns a yes or no over.** *Alternative:* typing yes or no.
- **A list's items are one line of code, and what each is is chosen once** (filled in by itself for a list a single module keeps). *Alternative:* working the type out each time, which can't be done for a list a method gives.
- **An empty place in a list keeps its parts and shows no words,** so a bag shows its empty slots. *Alternative:* leaving it out.
- **`[icon=Turnip]` finds a piece by its own name** when no picture is called that, and `[icon=nothing]` shows none. *Alternative:* always the picture's name first (`Items.Turnip`).

## Fixes from the farming game's second report (2026-12-26)

- **`exit` runs only where something ends:** in a level that's left for good or started over, and for what's removed. A level kept by `World.visit`, whoever goes along, and loading a saved game run none, as nothing left its state. *Alternative:* `exit` as they're left and `enter` as they're come back to.
- **A click made in the same moment the mouse moves waits for the screens to be drawn,** at most a frame, so it's known what it's on; one made with the mouse at rest is heard at once. *Alternative:* where the mouse was a frame before.
- **`Screens.pointAt` waits for a button that isn't there yet,** until its screen is hidden or the player moves. *Alternative:* a mistake saying it isn't there.
- **A part in a list that reads `item` isn't shown where the item is `nothing`,** and keeps its own colour there; one that reads only `number` is, so an empty place can be the one in hand. *Alternative:* the part's own code says what an empty place does (`item != nothing && item.count > 1`).
- **`number` counts from 0,** as a list's places do in code. *Alternative:* from 1, as people count.
- **What a saved game says is in it is a line of words,** at most 500 letters, given as it's saved and read without the rest of the file. *Alternative:* any values, by name, for a load screen that lays them out in parts.
- **Buttons grow only for words a player asked to be bigger:** as made, words too long for a button are still drawn smaller. A button showing only a picture never grows. *Alternative:* grow for long words at any size, which would move things on screens already made.
- **A text box's words are in it as they're typed,** so `Screens.wordsIn` and a Start button read them without waiting for Enter; Esc puts them back. *Alternative:* only once they're kept.
- **Clicking elsewhere keeps the words,** as Tab does. *Alternative:* it puts them back, as Esc does.
- **A text box is one line, with a caret but no marking of words,** and a click puts the caret at the end. *Alternative:* a caret where it's clicked, marking and copying, once a game needs longer words.
- **A text box can't be in a list:** it's a mistake that says to drag it out. *Alternative:* words of its own for each item.
- **The keyboard on the screen has the letters of languages written with Latin ones** (English, the Nordic ones, German, Dutch, French, Spanish, Portuguese, Italian, Polish, Czech, Slovak, Hungarian, Romanian and Turkish), by the game's own Settings language. *Alternative:* Greek, Cyrillic and others too, once a game is translated into one.
- **It starts on capitals in an empty box, and goes on in small letters after one.** *Alternative:* always small, with ABC for each capital.
- **Its buttons are the gamepad's own, whatever the game's actions use:** A, B, X, Y, Start, and the arrows or left stick. *Alternative:* the game's Accept, Cancel and Move.

## Cascade's own physics (2026-12-26)

The project lead gave the whole of it over ("this time I'll let you take the reins"), to look through afterwards. The plan is [physics-plan.md](physics-plan.md).

- **Today's movement stays, as legacy movement,** and every project made until now keeps it unless it's switched. New projects start on full movement once the hero is at home among bodies. *Alternative:* legacy for everyone until each switches.
- **The world's gravity is 50 as made,** to match the ready-made character's fall. *Alternative:* 9.8, as on Earth, which would make crates float down beside him.
- **The hero is moved by rules, not forces,** as today, and pushes bodies no harder than he's set to. A character that's a full body is there for games built on it. *Alternative:* every hero a body.
- **Sixteen layers and "share a layer to meet" stay,** with "never meets" beside them. *Alternative:* 32 layers and a table of who meets whom to fill in.
- **Materials are a list in the project,** as tags and palettes are. *Alternative:* a file each.
- **What happened is told after each step,** never in the middle of it. *Alternative:* code that runs as things touch, which can break the step it runs in.
- **A box turns only when it's told to:** a new Body turns its box on by itself, and boxes in older levels stay upright as they always have. *Alternative:* every box turning, which would change how older levels play.
- **A Body given to something without a collider gets one too,** round its picture, in the same undo step. *Alternative:* a Body alone, falling through everything until a collider is added.
- **Things stop spinning by themselves a little** (0.3), and rolling is a little hard (0.02), so a ball on flat ground comes to rest. *Alternative:* balls that roll for ever.
- **New projects are on full movement from now on; every project made before stays on legacy** until it's switched in Project settings › Physics. *Alternative:* switching everyone.
- **A ready-made character pushes up to a weight of 2** (two crates a unit square), slower the heavier. *Alternative:* any weight, or none.
- **He's crushed after three ticks pressed with nowhere to go,** and then passes through what crushed him. Game code decides what that means. *Alternative:* he dies, or the lift stops.
- **He leaves a moving platform with its speed** ("Keeps": All, Up or None on his card). Legacy movement never did. *Alternative:* None as made.
- **Someone sent somewhere stops at what's put in their way and looks for another way after half a second.** On legacy movement they walk through it, as before.
- **A Body on a character makes it a body all through:** it runs and jumps by its body's own speed. *Alternative:* two parts that ignore each other.
- **Project settings › Slopes is now Physics,** with gravity on it. *Alternative:* a page of its own for gravity.
- **A drawn collider shape is called Freeform,** as a zone's is. *Alternative:* Outline, as on tiles.
- **Zones, hitboxes, rays, projectiles, the mouse and villagers' ways now see a collider's real shape.** Upright boxes answer exactly as before.
- **A collider can be switched off** and stays on its entity. *Alternative:* taking it off and putting it back.
- **The physics uses the small open library `wide`** to work four things out at once. *Alternative:* the same by hand, which needs unchecked code.
- **Left out:** liquids and sand, ropes that wrap round corners, rewinding a game, physics on several cores. *Alternative:* any of them, once a game asks.
- **`entity.moving` is a body's speed, set and read,** beside `spinning`, `weight`, `gravity`, `grip`, `bounce`, `frozen` and `oneWay`. *Alternative:* one `entity.body` with all of them in it.
- **`knock` is once, `pushOn` lasts the tick,** and `push`, which a character had already, is in speed rather than strength for both. *Alternative:* one call with a mode.
- **`Bumped` tells how with a `Bump`** (where, which way, how fast, how hard), so more can be added to it later. *Alternative:* four values after the entity.
- **A body moved by hand goes on by itself once `moving` is set,** so a lift is one line. *Alternative:* moving it a little every tick.
- **Pairs told to pass through each other, and gravity set by code, are kept by a saved game** and start again with the level. *Alternative:* lasting between levels.
- **Zones can notice other zones** when ticked on the card ("Notices zones too"). *Alternative:* always, which would change older games.
- **A Trace part** (+ Component › Trace) shows its line in the view all the time and answers with `entity.trace()`. *Alternative:* only calls in code.
- **Two things picked in the editor say whether they touch, and if not, why,** in Properties. *Alternative:* a button that asks.
- **New projects have five materials:** Ice, Metal, Rubber, Stone and Wood, without sounds, to be given yours. *Alternative:* an empty list.
- **A hit plays one of the project's moments** (soft, middling or hard, by how fast), so its sound, dust and shake are made where every other moment is. *Alternative:* a sound alone.
- **Each material is felt at most once every three ticks,** the hardest hit of it, so a falling pile is a rumble and not a wall of noise. *Alternative:* every hit.
- **A character slides on what grips under 0.4,** on full movement. *Alternative:* a tick box on his card.
- **A tile's material is set on its sheet's Collision tab,** beside what blocks. *Alternative:* on the tile map.
- **A freeform shape can have holes,** cut, dragged and hollowed out from its card. *Alternative:* two colliders, one inside the other.
- **A tile can be solid in up to eight places,** drawn one at a time (Another shape, Next). *Alternative:* all of them drawn together.
- **A tile can be solid only from above,** ticked on its sheet's Collision tab, beside solid ones on the same map. *Alternative:* a tile map of its own for platforms, as before.
- **A line or shape of more than twelve points is dragged in the view and not typed.** *Alternative:* a row for every point.
- **Pausing shows a bar to look back through the last ten seconds,** in levels of up to 5,000 entities. Only what's seen goes back; the game goes on from where it was paused. *Alternative:* rewinding the game itself, which its code can't do.
- **From any past moment the physics alone can go on,** to see what would happen, without game code. *Alternative:* only looking.
- **Let it settle** (right-click, or Search) lets picked bodies fall and lie where they come to rest, everything else held still, as one undo step. *Alternative:* settling every time the level's saved.
- **An entity has one joint;** a child without a body joins its parent's body, so a body can have as many as it has children. *Alternative:* a list of joints on one card.
- **Eight kinds of joint in one part, chosen on its card:** Pin, Rod, Rope, Elastic, Slider, Weld, Wheel and Pull. A spring is called Elastic, as `spring` is one of Cas's own words. *Alternative:* a part for each.
- **What's joined passes through each other** unless "The two still block each other" is ticked. *Alternative:* the other way round.
- **A broken joint is switched off, not taken away,** so code can switch it on again where the two stand. *Alternative:* gone for good.
- **Seven more ready-made entities in Create:** door, seesaw, bridge, chain, cart, lift and swinging axe. The lift and the axe carry a little code of their own. *Alternative:* a page of examples to copy from.
- **What's carried is pulled to its place, never glued:** a wall stops it, it and its carrier pass through each other, and it's let go of when it's left 2.5 units behind (`Dropped`). It carries one thing at a time. *Alternative:* it becomes a child of who carries it, and goes through walls.
- **`entity.toss(speed)` throws what's carried,** as `throw` is one of the words Cas keeps. *Alternative:* `throwCarried`.
- **A joint never moves someone who walks:** a rope tied to a character pulls what's on its other end only. *Alternative:* the rope pulls them too, which only a character with a Body does.
- **Magnets come with areas,** as they're a pull towards a point. *Alternative:* a part of their own.
- **An area is a zone that does something** (+ Component › Area), one of Wind, Gravity, Pull, Thick air and Water, chosen on its card. Two effects in one place are two zones. *Alternative:* one zone with all five at once.
- **Wind pushes by the side turned to it and never blows anything past its own speed,** so a plank flies and a pebble hardly moves. *Alternative:* the same push for everything.
- **A pull takes the heavy as fast as the light,** as gravity does. A magnet is a pull that moves only what's tagged, or made of Metal.
- **A character swims once more than half of it is under water:** a jump is a stroke, and it floats by its weight. *Alternative:* swimming as a setting of its own.
- **What's blown stands half as hard against wind on the ground.** *Alternative:* no wind for characters unless ticked.
- **Gusts come and go by the area's own rhythm, the same every time the level is played.** *Alternative:* different each play.
- **A blast is a call, `World.blast(at, radius, strength)`,** and walls shelter what's behind them. *Alternative:* a part of a moment.
- **Strands are one part for ropes, vines, hair, grass, capes and flags,** for looks alone: nothing stands on them or is held by them. A rope that holds something is a chain of joints. *Alternative:* ropes that hold.
- **Water draws itself, with a line along its top and ripples,** unless "Drawn" is unticked on its card. *Alternative:* always left to the game's own pictures.
- **A splash is one of the project's moments,** played where something comes in faster than 3 units a second.
- **Something that breaks is taken away and its bits are new entities,** each a body wearing its own part of the picture. Only its own collider breaks; its children go with it. *Alternative:* bits drawn by hand.
- **Bits lie for five seconds and fade,** at most 300 at once. *Alternative:* for good.
- **How hard a hit breaks it is weight times how fast it stops:** 15 as made, so a crate dropped from a table holds and one from a roof doesn't.
- **A tile breaks at a strength set on its sheet's Collision tab** (0 is never), into four bits. What's left holding on to nothing but tiles that break comes down as one body, up to 200 tiles.
- **Limp is a call, not a part:** `entity.goLimp()`, on anything with a skeleton. Each bone becomes a body for as long as it lasts, as thick as a third of its length and bending 50 degrees either way unless its page says otherwise. *Alternative:* bodies drawn by hand for each skeleton.
- **`entity.loosen(bone)`** lets only an arm or a tail go limp, `stagger(bone, knock)` bends it with a blow and brings it back, and `getUp()` stands it up where it lies.
- **While it's all limp, its character and collider are off,** and come back as it gets up.
- **Jiggling is a number on a bone,** for tails and hair, worked out without the physics, so a hundred cost next to nothing. *Alternative:* limp bones that pull back.
- **Steps 18 and 19 are one pull request,** as getting up is the end of falling down.
- **The physics' speed is checked by its own cases,** each a whole tick with a goal that fails if it's passed (`docs/scale.md`, The physics). A thousand crates awake take an eighth of a 60th of a second on the slow machine it's measured on. *Alternative:* only trusting the feel.
- **How the physics feels is held by numbers,** at 30 to 240 ticks a second: a crate falls as fast as a hero, a tilted one dropped from 3 units sleeps in just over a second, a ball bounces as high as its material says. They fail if a change moves them.
- **A character walks over anything lower than 0.13 units** (two pixels at 16 to a unit), whatever its "Climbs" says, so a plank on the ground never stops it. *Alternative:* only what its card climbs.
- **A character stays on something that gives under it,** a hanging bridge or a seesaw, unless it drops away faster than 8 units a second.
- **A load heavier than its carrier can push hangs a little lower and drags behind.** *Alternative:* everything carried as if it weighed nothing.
- **`entity.carriedBy()`** says who carries something, beside `carried()`.
- **The sample Yard holds everything the physics does in one level,** as its playground and its example. *Alternative:* a small sample for each part.
- **The manual has four new pages:** Physics, Joints, Wind water and blasts, and Breaking things, with pictures from the sample yard. What code can do is five new sections of `docs/game-code.md`.
- **A hero seen from above slides along what's round or slanted, alike from every side.** *Alternative:* stopping dead at it, as at a flat wall.
- **A saved game's touches aren't told again as it's loaded:** `Parted` comes for each when it ends. *Alternative:* `Touched` once more for everything lying on something.
- **Someone limp who goes to another level arrives on their feet.** *Alternative:* their limbs brought along.
- **A joint's least limit typed on its card is never more than its most,** as when they're dragged. *Alternative:* the other one moving along.
- **A big blast breaks every tile it reaches, but into fewer bits the more there are,** never more than the 300 that may lie about. *Alternative:* four bits each, however many, which slows the game down for a while.
- **What still hangs from someone limp rubs in its joints after two seconds,** so a hanging arm comes to rest in a moment. *Alternative:* it swings on by itself for some fourteen seconds.
- **On full movement, lifts and presses push, and `Touched` is sent, in a level with no Body in it too,** once someone walks there. *Alternative:* only once something in the level has a Body.
- **Someone a lift came down on can stand on it once it's under their feet,** and is taken up. *Alternative:* passing through it until they walk away.
- **A loose thing solid only from above lies on whatever is under it,** and what comes up from below, or walks into its side, still passes through it. *Alternative:* solid all round once it has a Body.
- **Code that moves a body a little every tick takes it there with a speed,** so it knocks what's in its way and goes on when it's left alone. Moved farther than 3 units in a tick, it's simply put there. *Alternative:* put there every time, knocking nothing.
- **A joint whose other thing is gone holds nothing,** also once the level is saved and opened, and Problems says so. *Alternative:* held by the place where it was.
- **A copy hung from a place in the world hangs as far from that place wherever it stands.** *Alternative:* every copy hung from the same place.
- **What someone carried stays behind, let go of, as they go to another level.** *Alternative:* carried again once they come back.
- **A picture lies along strands** hanging down, standing up or lying along them, spread over the whole of each or again every so many units. *Alternative:* a picture a joint, as a chain of links would have.
- **Water fills whatever shape its zone has, its surface at the highest part that's open above;** none is drawn under a roof. *Alternative:* a surface wherever there's a top.
- **A piece bigger than a cell breaks as a whole,** at the strength set for it, into bits of its whole picture. *Alternative:* each cell of it by itself, which cuts a window in half.
- **Bits flash as what they're bits of did,** when a moment or code has them flash. *Alternative:* never.
- **What lies where it was put sleeps after a tenth of a second,** not half a second, so a level with thousands of loose things opens without a slow start. Something leaning by more than a hair still falls. *Alternative:* half a second for everything.
- **An arm loosened for good stays loose after a blow,** and only the rest goes back to the animation. *Alternative:* everything back, the arm too.

## 3D

- **A new 3D level has a floor 20 metres wide** with its top at 0, a sun as at nine in the morning, and a camera behind looking at it. *Alternative:* an empty level.
- **The sun's turned by the time of day,** from 6 to 18, on its card; its turn can be typed too. Its colour stays as chosen. *Alternative:* the colours following the hour.
- **The grid lies at height 0, out to the horizon.** *Alternative:* under what's picked, at its height.
- **Alt and a drag go round what's picked,** the middle button moves the view along, and the wheel goes nearer what's under the mouse. *Alternative:* only flying.
- **A new camera sees what the view sees as it's made,** and its card has "Put it where I look from" and "Look from it". *Alternative:* a camera in the middle of the view.
- **A level has one sun and sky.** *Alternative:* several suns.
- **The view opens Shaded,** in an even light on dark grey; Lit is as the game shows it, and Plain all in one grey. *Alternative:* opening Lit.
- **A new level's floor is dark grey, and its sky a quiet blue,** to be coloured by whoever makes the game. *Alternative:* grass and a bright sky.
- **Cameras and suns always show thin lines** for what they see and where they shine. *Alternative:* only once picked.
- **The handles are where the thing stands,** as in 2D, so a turn goes about the same point as the numbers. *Alternative:* in its middle, as drawn.
- **Things land on every ¼ metre and turn by 15°,** and Ctrl held lands anywhere. The magnet's menu changes both. *Alternative:* anywhere, unless Ctrl is held.
- **Dragging the thing itself slides it over the level at its height,** once it's picked; otherwise a drag draws a box, so the floor never moves by mistake. *Alternative:* whatever's under the mouse moves.
- **Size has a dot on each side of a shape,** which makes it measure more that way, both sides alike and up from its foot; the middle dot is its whole size. *Alternative:* only the whole size.
- **End stands what's picked on what's under it.**
- **3D's gravity is 20 as made,** where 2D has 50: at 50 everything looks a fifth of its size. *Alternative:* 50 in both.
- **Nothing goes faster than 400 metres a second or spins more than 200 radians a second** (32 turns). *Alternative:* no limit, at the risk of something stuck in a wall flying off.
- **Balls and logs slow down by themselves** a little, as on short grass, so they come to rest. *Alternative:* rolling for ever unless told.
- **3D's physics has a crate of its own,** and shares only plain sums with 2D's, so that new ideas in one never touch the other. *Alternative:* one shared book-keeping, less code.
- **New shapes are solid,** with a Collider as they're made, and fall once they're given a Body from + Component. *Alternative:* asking for both.
- **A collider is the shape as it's drawn.** Its own shape comes with models. *Alternative:* a shape of its own on the card now.
- **Weights are in tonnes, and water is 1:** wood 0.6, stone 2.5, iron 7.8 a cubic metre, so what floats can be read off the card. *Alternative:* kilograms, with water 1,000.
- **"Sets off"** is how fast a body goes as the level starts: enough to throw a ball at a wall with no code. *Alternative:* only from code.
- **What's in something with a Body is part of it,** if it has a Collider and no Body of its own: a table and its legs. *Alternative:* each falls by itself.
- **A shape stands on its place, so a rolling ball's place goes round with it.** Its middle doesn't. Game code will be able to ask for the middle. *Alternative:* a ball's place being its middle, and new balls half in the floor.
- **Rolling slows by itself a little more than in 2D** (0.05), so a ball stops within a big room. *Alternative:* 2D's 0.02.
- **A model that needs files beside it comes into a folder of its own** with them in it, so two chairs' `wood.png` never meet. A `.glb` has everything in it and goes in as it is. *Alternative:* everything into one folder.
- **A model dropped in the level stands on what's under the mouse,** by its lowest corner, whatever its file calls its middle. *Alternative:* its file's own middle there.
- **What's dropped in the level lands on the grid's steps** along the ground, while the magnet is on. *Alternative:* right under the mouse.
- **A model isn't solid until it's given a Collider.** Standing still or moved by code, it's then solid just as it looks, caves and all; one that falls is as if wrapped tightly round, so a rock rolls as a rock but a chair's legs don't let things under it, until models can be cut into solids. *Alternative:* solid as it's dropped.
- **Models are shown with their colours, pictures, glow, holes and glass,** but not yet shine, roughness or bumps, and standing still: their animations come later. What isn't shown is said on its card, and a file it lacks in Problems too. *Alternative:* waiting until all of it can be shown.
- **A model's size is as its file has it,** a unit a metre, and its card says how big that is. One that comes in far too big or small is set right with its Size. *Alternative:* guessing its scale.
- **Double-clicking a model in the Library puts it in the level.** *Alternative:* a page to look at it on its own.
- **Water, wind and the rest are areas in 3D,** made with Create › Area: a room standing on its place, which can be turned and sized. A project in 2D has them on zones. *Alternative:* zones first, then areas on them.
- **Water's surface is the top of its room, flat,** and what's in it is held up by exactly how much of it is under. *Alternative:* a rough guess by its middle, cheaper and bobbing more.
- **Something hollow doesn't float by the air in it yet:** a boat made of planks floats as its planks do. *Alternative:* a mark on a boat for the room inside it that stays dry. I'd build that with the hero, when there's someone to be aboard.
- **What bobs in the water calms within seconds,** as if it made waves. *Alternative:* bobbing on longer.
- **3D's wind is ten times as strong as real wind,** so 10 metres a second takes a cardboard box along and leaves a wooden crate. *Alternative:* real, where a gale moves next to nothing.
- **Water in 3D is one see-through colour for now.** Its own look, with waves and depth, comes later. *Alternative:* waiting with water until it's pretty.
- **Ground made of triangles is solid from its front only,** as it's drawn, so a hill's inside is empty. *Alternative:* from both sides, where something fast could be caught inside a wall.
- **Steps and gaps up to 1.2 cm between separate solid things count as level.** *Alternative:* 2 cm, kinder to sloppy levels but swallowing real lips.
- **A hero in 3D is a pill that moves and a flat sole that stands,** so he never catches on a corner and never slides off an edge. *Alternative:* a box or a cylinder, which stands well and trips on every seam.
- **Create › Character adds someone made of simple shapes,** and the level's camera goes into him and round him, so Play works at once. *Alternative:* an empty entity with a Character on it.
- **He goes the way the camera looks,** and faces the way he goes. *Alternative:* turning him with left and right, as a car.
- **His camera is one that's inside him in the Level panel,** with "Goes round what it's in" ticked; it can go round anything. *Alternative:* a field on the camera naming who it follows.
- **The mouse turns the camera once the game's clicked,** and Esc gives the mouse back; a game on its own has it all the time. The right stick is Look. *Alternative:* holding the right button.
- **As made he's 1.8 m high, runs 5 m/s, jumps 1.3 m, walks up 40 cm steps and 46 degree slopes, and pushes up to 1.5 tonnes,** which is far more than a person can, so crates as they're made give way. *Alternative:* 100 kg, and crates made lighter.
- **He swims when the water's over his chest:** forwards goes along the top, looking down takes him under, Jump rises, and he climbs out onto a bank up to his own height over his feet. *Alternative:* a dive key, or no swimming until a game asks.
- **Steps go up at once, and the camera smooths them out.** *Alternative:* the hero himself gliding up them, a little behind where he is.
- **What shivers in a heap doesn't keep it awake:** once nine in ten have lain still for two seconds, all of it sleeps. *Alternative:* waiting for every one, which a single jammed log can put off for ever.
- **In a 3D game `entity.position` is a `Vector3` and `entity.turn` a `Rotation`,** the same names as in 2D. A project is one or the other, so its code only ever sees its own. *Alternative:* names of their own, `entity.position3`.
- **What's flat isn't there in a 3D game's code:** tile maps, skeletons, sprite animations, 2D colliders and joints. What isn't about a place is the same: tags, screens, conversations, sounds, saving, settings. *Alternative:* all of it, with much that does nothing.
- **`entity.position` moves a body that's moved by hand,** pushing what's in its way, so 3D has no `glideTo`. *Alternative:* `glideTo` as in 2D.
- **`entity.toWorld([0, 0, 1])` is where a place of its own is,** a metre ahead of it here, for a sword's tip or a muzzle, and `toOwn` the other way round. *Alternative:* working it out from its turn.
- **`entity.depth()` is how deep its place is under water, in metres,** where 2D's `underwater()` is how much of it is. *Alternative:* the same in both.
- **In 3D too, the world is asked through `Colliders`:** `lineTrace`, `sweepBall`, `sweepBox`, `inBall`, `inBox`, `nearest`, `freePlace`. A line isn't drawn while the game runs yet. *Alternative:* another name, as `Space`.
- **`World.blast(at, radius, strength)` is hardest at its middle and nothing at its edge,** throws light things faster than heavy ones, knocks a hero too, and what's behind a wall, or anything else that never moves, is spared unless told otherwise. It hurts nobody: it gives back what it pushed, and the game says what that means. *Alternative:* a blast that also breaks and hurts by itself.
- **A 3D hero crouches while C, the left Ctrl or the pad's B is held,** and stays down where there's no room to stand up. The camera comes down with him. *Alternative:* one press down, one press up.
- **"Flies" on the Character card:** nothing pulls him, he goes where the camera looks, Jump rises and Crouch sinks; walls still stop him. Game code turns it on and off with `entity.characterFlies`. *Alternative:* a card of its own.
- **What's loose and heavy shoves him along at its own speed,** a pebble doesn't, and "Stands firm" on the card stops it. What rolls under his feet carries him the less the lighter it is. *Alternative:* only what code moves can shove him.
- **Crushed is as in 2D:** three ticks pressed by something code moves, with nowhere to go, then `Crushed(Entity by)`, and he passes through it. *Alternative:* the gate stops.
- **"Stands the way gravity pulls" on the 3D Character card** turns his head away from wherever things fall: he walks right round a planet made of a ball and a pull area, or on a ceiling where a gravity area pulls up, and the camera goes with him. Pulled less, he falls slower and jumps higher. Off as made. *Alternative:* always on, which would tip him over in every gravity area.
- **Layers and "Never meets" on the 3D Collider card are the ones 2D has,** the project's own layers and tags, and game code's `entity.layers` and `onLayers` work the same. A 3D character has layers of its own, on its card. *Alternative:* groups that meet by a table in the project's settings.
- **A copy in 3D keeps each part it changed by itself:** its shape or model, collider, body, character, area, sun and camera, so a copy with a new colour still takes a new weight from its file. *Alternative:* all of it as one part.
- **"Carries along" on a 3D collider is along its own sides,** so a belt that's turned carries the way it's turned. *Alternative:* the world's ways.
- **A zone in 3D is an area,** one that "Only notices", and every other area notices too: `Entered` and `Exited` come from water as from a doorway. They notice what moves (bodies and characters), not walls. *Alternative:* a Zone card of its own beside Area.
- **An area's room may be a ball,** for a planet's pull or a circle round a camp, and it's felt only on its layers. *Alternative:* boxes alone.
- **The mouse in 3D points at the first solid thing under it,** never at who the camera goes round; while the game holds the mouse, the middle of the picture points, as a crosshair does. `Clicked`, `PointerEntered` and dragging are the same events as in 2D, and `Input.pointed()` is the `Hit` itself. *Alternative:* areas answer to the mouse too, though an unseen one could then be in the way.
- **A Trace in 3D is the same part as in 2D,** half a metre up and three ahead as made. *Alternative:* only `entity.lineTrace` in code.
- **A game that turns its camera with the mouse gives it back while a screen has something to click,** and takes it again once that's gone. *Alternative:* game code says when the mouse is free.
- **A new 3D game's picture is 1280 by 720 and smooth,** which only decides how big its screens' parts are: the level is always drawn as finely as the window. *Alternative:* 320 by 180, as in 2D.
- **A joint in 3D is the same Joint part as in 2D,** with three-number ends and which of its own ways it turns about (for a wheel its axle, for one that slides its way). Pin turns about one line, as a hinge; the new Ball turns any way, as a shoulder. *Alternative:* a part of its own with other names.
- **A ball joint leans as a cone and twists on its own,** each with its own limit, and can be made stiff, as muscles are. *Alternative:* limits about three axes, harder to picture.
- **A wheel in 3D gives 0.3 metres up and down as made,** and is steered by an angle on its card or `entity.steer( … )`. *Alternative:* it gives as far as its spring lets it.
- **What's carried in 3D is held by its middle,** a metre up and most of one ahead as made, turned with whoever carries it; walls still stop it, and more than 1.5 metres behind it's let go of (`Dropped`). *Alternative:* it's stuck to the hand and goes through walls.
- **A load slows the hero,** by how much of what he can push it weighs: carrying all of that, he goes at under half his speed. *Alternative:* nothing slows him unless game code does.
- **Shift sprints in a new 3D game** (a pad's X), at 8 metres a second as made, on the Character card. Crouching wins over it. *Alternative:* the stick alone says how fast, and sprinting is left to game code.
- **One camera at a time in 3D:** "The game's seen through it" on its card, or `entity.cameraOn`, turns the others off. *Alternative:* a number says which goes first.
- **Shaking a 3D camera turns it, in degrees,** rather than moving it, so nothing near jumps and it never goes through a wall. *Alternative:* metres, as in 2D.
- **Materials in 3D are the project's own list,** the same as in 2D: chosen on the Collider card, its grip, bounce, weight (in tonnes a cubic metre) and hits' moments and sliding sound count. *Alternative:* a list of its own for 3D, with real weights as made (iron 7.8 rather than 4).
- **A 3D level is heard from the game's camera,** and a sound on an entity with an area is heard all through it, as a zone's is in 2D. *Alternative:* heard from the hero, so the camera going round changes nothing.
- **Moments play in 3D but for their effects,** as particles are flat: the shake, flash, freeze, sound, squash and push all work. *Alternative:* effects drawn as flat pictures facing the camera, which can come with particles in 3D.
- **A drawn shape in 3D is drawn on the ground and raised,** as a wall's plan or a path is: its corners are dragged on its top with the Size tool. *Alternative:* drawn upright, as a cut-out seen from the front; turning it by 90 degrees gives that already.
- **Rounded edges are a number of metres on the Shape card,** for boxes and cylinders, seen and felt alike. A Pill is a cylinder rounded all it can be. *Alternative:* a share of its size, so it grows with it.
- **Ground of hills is a Ground part,** 64 by 64 metres as made with a height each metre, up to 512 by 512. It's kept in the level's own file. *Alternative:* a file of its own beside the level, which big worlds may want later.
- **Its brushes are Raise, Lower, Smooth, Level, Paint and Hole,** held with the left button; Shift goes the other way, Ctrl smooths. What stands on it goes up and down with it. *Alternative:* a page of its own for shaping land.
- **It's painted in up to eight earths,** each a colour and a material, one to a height, so colours run into each other over a metre. *Alternative:* pictures of grass and rock, which can come with the look of 3D.
- **Game code digs it** with `entity.dig( … )`, `levelGround`, `setHole` and `groundAt`. *Alternative:* the same as brushes with names, `entity.brush(GroundBrush.Raise, … )`.
- **A model's Collider says what it's solid as:** as it looks, wrapped, or in pieces (up to 8, 16, 32 or 64). What falls is wrapped as made, and can't be solid as it looks, which would be slow and let thin things through. *Alternative:* in pieces as made, which takes about half a second a model the first time.
- **The pieces are found by the engine,** and drawn over the model when it's picked; they can't be moved by hand. They're worked out again each time the project opens. *Alternative:* a page for placing them yourself: until there is one, shapes put inside the model as children do that.
- **What code moves can be held up:** on the Body card of what's moved by hand, Pushes up to so many tonnes. It stops at what it can't move instead of crushing it, never goes back, tells code `HeldUp`, and goes on once it can. As made it's off, and pushes as hard as it takes. *Alternative:* on for everything new, which makes heavy lifts stop until they're given enough.
- **Its strength is said as the weight it could hold up,** in tonnes, as a character's push is, where a joint's motor has a plain number. *Alternative:* joints' strengths said the same way too, which would change 2D's.
- **A joint's dots are there with every tool but Select,** in the joints' own yellow: its two ends, how far it turns or slides, and the ring a ball swings within. They land on the grid's steps and turns, as moving does. *Alternative:* a tool of their own for joints.
- **Water's waves are three numbers on its Area card:** how high, how long and which way they go. They're calm as made. Higher than their length allows, they're made lower, as real ones break. *Alternative:* ready-made seas to choose from: pond, lake, storm.
- **What floats in waves never falls asleep,** which costs a little for each thing afloat. *Alternative:* letting small things rest, and freeze in the air as a wave passes.
- **Things bob twice as calmly as before in all water,** so they ride a wave rather than leap from it. *Alternative:* livelier.
- **Code asks `World.waterAt(place)`,** and changes `entity.waves` for a storm. *Alternative:* a weather that sets them all, which comes with the sky.
- **What goes through water leaves ripples,** in all water, with nothing to switch on. They bounce off the sides of a pool and die down in a few seconds, and the more they're spread, the less there is of them. Small ones are drawn as shading for now. *Alternative:* a switch on the Area card, off as made.
- **An Area card names the moment played as things splash in,** at a metre and a half a second or more, louder the faster. *Alternative:* each material's own, as hits have.
- **Ripples aren't kept in saved games,** as they're gone within seconds. *Alternative:* keeping them, which makes saves bigger.
- **Code stirs water** with `World.stirWater(at, radius, high)`, for a fall of water or a spell. *Alternative:* only things stir it.
- **A hero swimming on top stays there in waves and ripples,** and goes under only by looking down, crouching, or falling in deep. *Alternative:* under as soon as a wave goes over its head.
- **An area of water may hold only so much:** ticked on its Area card, it's a tank, so many percent full, and its water lies level however it's tipped. On something with a Body it's a hold: the sea stays out, its air floats the ship, and its water weighs on it. *Alternative:* a card of its own for tanks.
- **Water runs through an Opening,** another thing an area does: a hole, a door or a tap, between whatever's right behind it and right ahead. Its card says what those are. *Alternative:* picking the two tanks by hand.
- **A tank with no lid runs over its rim,** and the sea comes in over it. What runs out falls into a tank under there, or is gone. *Alternative:* it lies on the ground as a puddle, which comes no sooner than a game asks.
- **Air always finds a way out,** so a hold fills through one hole. *Alternative:* air is caught in what's shut, as in a diving bell.
- **How water that runs looks comes with water's look:** for now its level only goes up and down. *Alternative:* a plain blue stream until then.
- **Code reads and sets `entity.howFull`,** and asks `entity.waterRuns()` of an opening, to play its rush. Doors and taps are `entity.areaOn`. *Alternative:* cubic metres in place of a share.
- **What breaks in 3D is the same card as in 2D,** with two rows more: Only near, how far from the hit it comes off, and another colour inside. *Alternative:* a card of its own.
- **With Only near, the rest stands while it touches something still.** What nothing holds comes down whole, and can break again. *Alternative:* walls that hold their own weight only so far, which takes far more working out.
- **A wall or a pane breaks straight through,** so its bits come out of it, where thicker things break every way. *Alternative:* the same for both.
- **A model's bits are solid,** coloured inside as its main material is, about. *Alternative:* hollow, as a vase is.
- **Bits that go for good shrink to nothing** in the last 0.6 seconds, where they fade in 2D. *Alternative:* fading, which costs more to draw.
- **In 3D something breaks at 4 as made,** tonnes times metres a second: a crate of half a tonne that falls three metres is 5. *Alternative:* by what it's made of, once materials say how strong they are.
- **Code uses the same names as in 2D:** `entity.breakApart(bits, at)`, `entity.slice(at, facing)` and `Broken`. *Alternative:* none sensible.
- **Looking back works in 3D as in 2D,** with the same bar. *Alternative:* none sensible.
- **Show › Every collider in 3D draws lines through everything,** no farther than 60 metres and 400 things: blue what code moves, green who walks, faint what stands. *Alternative:* see-through solids, prettier and heavier.
- **A picked character's card says in words why it does what it does** while the game runs: what it stands on, what's in its way and by how much. *Alternative:* a panel of its own with numbers.
- **The samples have a page of their own on the launcher,** 3D first. A click makes a copy in your projects' folder and opens it, and after that opens the same copy; a right-click makes another. *Alternative:* a row of samples under your own projects.
- **The samples are inside the program,** two and a half megabytes of it, so they're there with no network and always fit the build. *Alternative:* fetched when asked for.
- **The physics keeps to one core.** Two were tried where things touch, and saved nothing with 1,000 or 3,000 awake. *Alternative:* trying again with more of the work shared, if a game needs thousands awake.
- **What two things moved by code pinch isn't pressed harder and harder,** so it slips out where it used to shoot off at 30 metres a second. *Alternative:* a strength on every gate and door, which code can still set.
- **The 3D yard is a sample called Playground, seen through the hero's own eyes:** left click throws, right click holds, G is a bomb, F slices, Q slows the world. *Alternative:* seen from behind, as the other samples are.
- **What shines mirrors the sky, not what stands round it.** Polished metal shows the sky and the ground's light, and the sun. *Alternative:* mirroring the level itself, planned later with light.
- **In 3D a thing's collider feels like the material its shape wears,** unless another is chosen on its Collider card. *Alternative:* the two always chosen apart.
- **A material keeps its pictures one size in metres** on whatever wears it, two metres of brick on a small box and a long wall alike, and never upside down or mirrored. *Alternative:* stretched to fit each side.
- **`entity.material` in code changes the look and the feel at once,** in 3D. *Alternative:* a call for each.
- **A new 3D project has five material files** (Ice, Metal, Rubber, Stone and Wood) in a folder called materials, and no list in Project settings. An older 3D project's list has a button that makes files of it. *Alternative:* both kinds side by side.
- **A picture of bumps can be of heights or of the blue kind,** told apart by its colours. *Alternative:* saying which on the page.
- **A double click on a model opens its page.** Placing it in the level is a drag, or a right click. *Alternative:* a double click places it, as before.
- **How a model is on its page is kept beside its file,** in the small file with its ID, so the model's own file is never changed and can be saved again from where it was made. *Alternative:* a file of its own for each.
- **A model feels like the material most of it wears,** unless its Collider says another. *Alternative:* each piece like its own.
- **Wires are drawn for models of up to 60,000 triangles,** over plain clay. *Alternative:* for any, slower.
- **Everything a file's animations can move becomes a bone,** a chest's lid as a knee, so one way of moving serves both. *Alternative:* only what the file calls a skeleton.
- **What code and pages call an animation is what follows the last | in its name,** as some programs put the skeleton's name first. *Alternative:* the whole name.
- **Clicking an animation on a model's page plays it over and over,** and a second click has it stand as it's made again. *Alternative:* once through.
- **A model's page sees it from its front,** so one that faces the wrong way shows at once. *Alternative:* from behind, as a game's camera often is.
- **Animations of 3D models are named as 2D's are,** `Animation.Run`, without the model's name, so the same code moves a soldier and a fox. Bones have it, as 2D's have: `Bone.Hero.Head`. *Alternative:* the model's name before both.
- **Names from a model's file are tidied for code:** `mixamorig:Left Arm` is `LeftArm`, and two of a name are told apart by a number. *Alternative:* leaving out those code can't use.
- **One animation eases into the next over a fifth of a second as made,** said on the Model card, or for once in `entity.play(Animation.Swing, 0.05)`. *Alternative:* at once, as 2D's are.
- **An animation that ends as it starts goes round; any other is played once,** until Round and round on its page says otherwise. *Alternative:* all go round until told not to.
- **What's played over some bones takes one bone and all that's on it,** and what's played once there eases out as it ends. *Alternative:* a list of bones drawn up on the model's page.
- **Code turns a bone about the model's own right, up and forward,** whichever way the bone lies in its file, over whatever its animation does. *Alternative:* about the bone's own ways.
- **An animation is played as fast as its model goes over the ground,** between 0.4 and 2 times, so feet don't slide. How fast it goes is read from its feet, and can be typed; 0 turns it off. *Alternative:* always as fast as made, unless code says.
- **One that goes round and walks away in its file is kept on its spot,** and one played once goes as its file has it. *Alternative:* the page asks for each.
- **Feet are bones named so** (foot, ankle, paw, hoof, and hands that reach the ground), or, with none named, the bones that end near the ground. *Alternative:* chosen by hand for each model.
- **A 3D material can have a footstep, a moment,** heard wherever a foot comes down on it, with nothing to set up on the model. A moment put on a foot gives way to it. *Alternative:* only where a moment's put.
- **One animation can be cut into several,** as many files have all of theirs in one long one: a right-click, Another cut from it. *Alternative:* cutting before it's brought in.
- **Renaming an animation changes the levels that start in it,** once the model's page is saved. Code says the old name's gone. *Alternative:* code's changed too.
- **A mix is played by its name as an animation is,** `entity.animation: Animation.Moving`, and can be what a model starts in. *Alternative:* a call of its own.
- **A new mix starts with the animations that stand, walk and run,** each at the speed its feet say. *Alternative:* empty.
- **A mix can go by a field of the game's own,** `Hero.aims`, read each tick, so code only sets its field. *Alternative:* a call for each number.
- **Moments and what code hears in a mix are of the one most is seen of.** *Alternative:* of all of them, which doubles every step.
- **What a swing strikes with is a straight blade from a bone,** as thick as said, dragged by its end on the stage, and swept between two ticks so a quick one misses nothing. *Alternative:* shapes of any kind on a bone.
- **A strike hits everything on every layer but its own family,** each once a swing, and code hears `Struck` and `StruckBy` as in 2D. *Alternative:* only a layer chosen first.
- **An animation that moves its body** (a climb, a roll) says where its character goes while it's played: walls still stop it, nothing pulls it down as it climbs, and it doesn't turn to face the way it goes. *Alternative:* the keys still count too.
- **A model has another file's animations if at least half of the bones they move have the same names.** Each bone turns as that file has it, and the whole goes as far as fits how high this model's hips are. *Alternative:* matching bones by hand on a page, for skeletons named otherwise.
- **A page of states is a file of its own,** made with one model and chosen on a Model card under Moved by, so several entities can share one. *Alternative:* kept with the model, one for each.
- **What's asked for waits a quarter of a second** for an arrow it can take, then it's forgotten. *Alternative:* a time for each thing that can be asked.
- **A page's own numbers and switches are fields of the game's components,** `Hero.armed`, chosen on an arrow and read each tick. Code only sets its field. *Alternative:* numbers kept on the page, set by a call.
- **Setting `entity.animation` to nothing hands a model back to its page of states.** Without a page it stands as it's made, as before. *Alternative:* a call to hand it back.
- **An arrow with nothing asked is never taken,** and says so on it. *Alternative:* taken at once.
- **Something fastened to a bone lies as the model's own ways are at rest,** not as the bone's happen to be in its file, so a sword put straight is straight. *Alternative:* the bone's own ways.
- **What's fastened to a bone is in nobody's way** and doesn't fall till it's let go of. *Alternative:* solid as it moves, which has a hero trip over his own sword.
- **Choosing a bone on the Place card puts it at the bone,** to be moved from there; choosing none leaves it where it is. *Alternative:* it stays where it is both times.
- **A character's feet follow the ground from the start,** and its model's page can turn that off. In the air, in water, and in an animation that moves its body they're as the animation has them. *Alternative:* off until it's turned on.
- **Hips sink only as far as the lower foot needs,** and never rise. *Alternative:* halfway between both feet, which has someone bob on stairs.
- **`entity.watch(place)` turns the head and not the body,** 70° to each side and 45° up and down; what's behind isn't looked at. It's not called `lookAt`, which sounds as if all of it turned. *Alternative:* limits of its own on each model's page.
- **What a hand holds is a place on the thing,** a child entity that says Held by, so each rifle knows where it's held and nothing's set on each soldier. *Alternative:* a list on the model.
- **`entity.reachFor(bone, place)` works for any bone with two over it that bend,** hands, feet and tails alike, and stretches towards what's too far. *Alternative:* hands only.
- **Any model with bones can go limp with nothing set up:** where it's cut, how thick each limb is and how it bends are worked out from its skin and its bones' names. Knees fold back and elbows ahead. *Alternative:* limbs drawn by hand for each model first.
- **Limbs that are into each other as the model's made never meet,** and the rest do, so an arm rests on a chest and nothing flies apart. *Alternative:* none of them meet, which has legs go through each other.
- **All of someone's limbs weigh what their character does.** *Alternative:* what so much water would.
- **`entity.getUp( … )` says no where there's no room to stand,** and they lie on, so code can ask again. It takes two animations, for lying on the back and on the front. *Alternative:* standing up into the table.
- **Someone all limp keeps the pose of their animation in what has no limb of its own,** such as fingers, as it was when they fell. *Alternative:* fingers that go limp too, for four times the work.
- **What sways is a setting on a model's bone,** and every bone on it sways too, each a little looser. It hangs down as much as it's told to, so a lantern hangs and hair keeps its shape. *Alternative:* limbs of the physics, which cost a hundred times as much.
- **What sways keeps out of its own body and nothing else's,** by the shapes its limbs would have. *Alternative:* out of walls too.
- **A lamp's brightness is 1 as made,** what suits a lantern in a dark room, and fades with the square of how far off it is, to nothing where its reach ends. *Alternative:* real units, as bulbs are sold by.
- **Ten lamps that shine all round throw shadows at once, or sixty spotlights,** the ones nearest for their reach first; up to 128 light a picture. A shadow's drawn again only when something in its light moves. *Alternative:* fewer, sharper shadows.
- **Create › Light holds the lamp, the spotlight, and the sun and sky,** in the sun's old place. *Alternative:* a button for each.
- **A line meets someone where their limbs are, not where the pill they walk as is:** a shot between the legs misses, and `hit.bone` says what one hit, such as `Bone.Hero.Head`. The same limbs they go limp in, so nothing's set up twice. Balls and boxes that are swept still meet the pill. *Alternative:* the pill always, with shapes for shots drawn by hand.
- **What's fastened to someone, or under them, never shoots them.** *Alternative:* code says so each time.
- **Someone limp is met as who they are,** `hit.entity` being them and not their arm; `entity.limb(hit.bone)` is the arm, to knock. *Alternative:* the limb itself.
- **On Windows the hidden arrow is put back when it strays, never locked to its one pixel,** in the 3D view and the Game tab: with some mice the lock froze the window for as long as it was held. *Alternative:* the lock.
- **A bone is made a limb of its own on its own card,** under Bones, and let go of by a right-click on its row under Limbs. *Alternative:* a list of every bone under Limbs, ticked or not.
- **Picking a bone stops an animation that's shown,** and the bar under the stage plays one for it instead, on the spot or walking round. Picking the first bone that sways sets it walking. *Alternative:* it stays as it was until Play is pressed.
- **Left and right are told alike unless they already differ,** found by where they are, not by their names. *Alternative:* each side by itself unless asked.
- **What's let fall tips over ahead a little,** as something balanced could sit down on its heels. *Alternative:* it drops straight down.
- **Corners are 0.6 dark unless a level says,** on its Sky and light card, and only the light from the sky and the ground is kept out of them, never the sun's or a lamp's. *Alternative:* everything darker there, which looks dirty in sunlight.
- **The sun's shadows end 260 m off,** in four pictures, sharp to 9 m, 30 m and 90 m. With no graphics card there are two smaller ones and no darker corners. *Alternative:* a level says how far.
- **A look is set in code by `World.setLook(Look.LitWindows, 2)`** and asked by `World.look()`, as `World` has gravity: the drawing said `World.look = …`, but nothing else of `World` is set so. With no seconds it's at once. *Alternative:* a field, with fades some other way.
- **A change on *The picture* card shows at once and is kept in the look's file as the level's saved,** undone with the level's own changes; every other level with that look follows. *Alternative:* the look opens on a tab of its own.
- **A look in the Library, opened, is given to the level in front.** *Alternative:* a page for looks.
- **Picking a ready-made look makes a file of it** in `looks`, to change as you like. A new 3D level has no look. *Alternative:* it starts with Clear.
- **The eye lets in at most three quarters more light in the dark, and less than half in the brightest,** so night stays night. It takes about a second to get used to light, and three to the dark. *Alternative:* as much as a real eye.
- **Dark and bright parts lean to a colour by its hue only:** a dark grey does what a light one does, nothing. *Alternative:* a colour's brightness lifts the dark parts too, which looks hazy.
- **Water's seen into 5 m, foams and ripples a little unless its card says,** so water made before looks deeper than it did. *Alternative:* old water stays one see-through colour until it's changed.
- **Water doesn't bend what's seen through it, and mirrors the sky only,** never what stands in it: both need the level drawn once more. *Alternative:* a mirror for one flat water, at about twice the work.
- **Its ripples are only to look at:** what floats doesn't feel them, as it does its waves. *Alternative:* small waves in the physics too.
- **A material says what it's like inside: another material,** chosen on its Broken card, or a colour as before. A colour set on the thing's own Breaks card still comes first. *Alternative:* a picture of the inside only.
- **A drawn box, ramp or pillar is the same shape Create › Shape makes** until it's cut or pulled about, and a block of its own faces from then on. Rooms and stairs are blocks at once. *Alternative:* everything drawn is a block.
- **Cuts away goes right through what's under it unless the mouse says how deep,** and through a room's one wall, not the one across from it. *Alternative:* it asks how deep each time.
- **The Block tool stays in hand after each block,** for the next. Esc, or another tool, puts it down. *Alternative:* it's put down after one.
- **A new block has no picture yet, only grey:** a checked one that shows metres comes with the starting kit. *Alternative:* now.
- **Faces, Edges and Corners show for boxes, ramps, stairs and pillars too,** which become blocks once one's pulled. A ball, a pill and a drawn shape can't be. *Alternative:* a button that makes it a block first.
- **Edges and corners have three arrows, and dragged themselves go along the ground,** or along what faces you when the ground's seen edge on. *Alternative:* the arrows only.
- **A block's colour is only for faces that wear the block's own material:** a face with its own keeps that one's colours. *Alternative:* it tints them all.
- **A block can't lose a face:** Delete says to push it in or bring its corners together, so it always stays closed and solid. *Alternative:* open ones, that only look like something.
- **Walls are one block, and each wall's a step to undo:** Ctrl + Z while drawing takes back the last one and goes on from there. *Alternative:* an entity for each wall.
- **Once drawn, walls are changed by their faces and corners,** as any block: their line isn't kept. *Alternative:* it's kept until a door's cut, with corners to drag.
- **Each run asks how high after its first wall,** starting from the last one's height, so a click keeps that. *Alternative:* it's asked once, and set on the card after that.
- **Walls can't run through each other in one run:** it says to end there and draw the next as new ones. *Alternative:* they're joined where they cross.
- **Round corners, and pillars, are lit as one bent side,** and bricks go on round them. *Alternative:* flat sides, as they were.
- **A new line has nothing along it** until a shape's added on its card: a road, a wall or a pipe. *Alternative:* it starts with a road.
- **A line bends by itself between its points,** and the amber handles are only for changing how. Sharp ones turn at once, with a clean corner. *Alternative:* handles set for every point.
- **Walls and roads along a line stand straight up on slopes,** pipes lean with it. *Alternative:* all lean.
- **A line with a Body isn't solid:** what's along it stands still, as ground does. *Alternative:* it's cut into solids and falls.
- **"One of mine" along a line is a model for now.** Saved entities, with their lights and code, don't go along one yet; a block does once it's saved as a model. *Alternative:* saved entities' looks now, without the rest.
- **A model's long side goes along the line** until it's turned on its card, and it repeats until Bends is chosen. *Alternative:* it asks as it's added.
- **Repeated ones stand upright on a slope,** as a fence does, their ends meeting. *Alternative:* they lean with it.
- **A bent model's cut finer where the line bends,** up to 400,000 triangles along one line, and stops short past that. *Alternative:* only its own corners bend.
- **Blocks are joined into the one picked first,** which keeps its name, its place and its code; the others go, and what was under them goes under it. *Alternative:* a new one, with both under it.
- **Take apart is for pieces that don't touch.** One that's all in one piece has to be cut first. *Alternative:* into the plain solids it's made of.
- **A block saved as a model stays in the level as the block it is,** with the model in the project's models folder, wearing the same materials. *Alternative:* the block becomes that model.
