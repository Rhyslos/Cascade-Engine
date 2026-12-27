# Alpha 1: from Firefight to the farming and life game, visual scripting, sound, game feel and finished games

The roadmap from 2026-12-10 on. It goes from Firefight, the side-view shooter, all the way to the farming and life game. Everything built before it is [rebuild.md](rebuild.md), "Roadmap alpha", kept as it was. **The source of truth is the project lead's roadmap doc** (Cascade Engine: the roadmap, its Alpha 1 tab), updated after every merge; this copy follows it and may lag. Alpha 1 works towards Cascade 1.0, a complete 2D engine.

✅ done · 🔨 being built · ⬜ to do · ➡️ moved

## How Alpha 1 works

- **Nine milestones** (Firefight, the platformer with a sword, dialogue, tile maps, the farming game, visual scripting, the sound suite, game feel, and games of their own), in that order. Each ends with its game made with Cascade and played from start to end, so every feature is tried in a real game as soon as it's done.
- **Every feature says why it's there:** the moment in a game that needs it. A feature no game on the way needs isn't on the list; it waits until one does.
- **Cheapest game first,** so a finished game comes as early as possible.
- **Each feature is built in its smallest useful version,** and grows when a later game needs more. A later milestone says when it grows something an earlier one built.
- **What game code can do well isn't built into the engine.** A farm's calendar, a shop or a quest is game code, written as a recipe in the manual.
- **Sizes are rough:** a feature is one to three pull requests.

## Why this order

1. **Firefight first:** it's nearly made already, and finishing it proves the base.
2. **The platformer next:** the cheapest next game, since moving, jumping, one-way platforms, slopes, moving platforms and the camera are built. The done list's sword fighting joins it, since it needs the same ground (the project lead, 2026-12-10).
3. **Dialogue, in full,** as the farming game's town needs it. It first builds the interface pieces it stands on (screens as a whole system, pointer input, tweens, text that fits), which it was checked too early for on 2026-12-10. The farming game's menus are built from the same pieces.
4. **Tile maps rebuilt, then the farming game:** the biggest, using something from every milestone before it, in four playable slices.
5. **Visual scripting next** (the project lead, 2026-12-21 and 22), once the 2D games' pieces are in place, so every engine call they added becomes a node; then sound, game feel and finished games, before anything 3D.

Making a game playable outside the editor was left out of Alpha 1 at first, and is now Milestone 9 (the project lead, 2026-12-25).

## Milestone 1: Firefight finished (about 6 features) ✅

**The game:** the side-view shooter, two teams with guns on platforms, rebuilt in Cascade. **Why first:** nearly everything it uses is built, and its review (pull requests 174 to 185) is done. What's left is what its soldiers still can't do.

1. ✅ **The slim ribbon** (pull request 209): the top bar cut to one row with Create and Play, the rest moved as in the mock-up, drawn for sign-off first. *Why:* the top bar is crowded, and every milestone after this adds tools to it.
2. ✅ **Reaching (two-bone IK)** (pull request 210): an arm's two bones reaching for a grip on another bone, the elbow bending as set. *Why:* a soldier's arms follow the gun when it aims.
3. ✅ **Bone clips** (made on the Skeleton page in pull request 211, played in pull request 213): poses keyed on a timeline on the Skeleton page (a walk, a reload), played like clips. *Why:* soldiers walk and reload without drawing every frame; later characters use them too.
4. ✅ **Code and clips together** (pull requests 213 and 214): game code turning one bone while a clip plays the rest. *Why:* shooting while walking.
5. ✅ **The Effects tab and the first emitter** (pull requests 215 to 217; [mock-up](design/effects-tab/description.md), signed off 2026-12-10): Effects as a tab of its own beside Home, where every particle tool lives from now on, in its smallest version. An effect file (`.ceffect`) with one emitter of five cards (Burst, Particle, Gravity, Colour over life, Look: square pixels, soft dots or a project picture), a looping preview, placed with + Component › Effect or played by game code (`Effects.play(EffectFile.Sparks, at)`). *Why:* hits and shots read at a glance. More emitters, modules, curves and trails slot into the same tab later; rain and snow use it in the farming game.
6. ✅ **Firefight played through:** its game code in Cas, played from start to end, what's found fixed. *Why:* the milestone's proof. *Done (2026-12-10, the project lead's choice):* Firefight's repository was cleared for a clean start the same morning, so the last full version was played: a whole match on the engine after pull request 217, with no window (`--play`, 36,000 ticks), Hawk winning 25–22 after 116 seconds with no errors or warnings, and `--check-project --smoke 600` finding no problems. Nothing needed fixing. The new Firefight gets its own play-through once it's built.

**Ends with:** Firefight played through in the editor, a scale check, and a review.

## Milestone 2: the platformer, with sword fighting (about 7 features) ✅

**The game:** a platformer with a sword: running and jumping through rooms, moving platforms, hazards and enemies to cut down. **Why next:** the cheapest next game; this milestone adds what every platformer writes for itself.

1. ✅ **Paths** (pull requests 223, 228 and 229): a line of points drawn in the view, and something that follows it (back and forth, round, or once) at a speed. *Why:* platforms and patrols move along routes without code; villagers walk paths later.
2. ✅ **A ready-made character** (pull requests 226 and 230): a component that walks, jumps and falls well (jump height, a short grace after leaving an edge, an early jump press still counting, dropping through), set on its card. *Why:* every platformer writes this, and it's fiddly to get right. Grows a top-down kind for the farming game.
3. ✅ **Camera areas** (pull requests 224 and 231): the camera kept inside an area, moving to the next as the player crosses into it. *Why:* a platformer's rooms; later the farming game's houses.
4. ✅ **Hitboxes on frames** (pull requests 225 and 232): a zone on a clip switched on for chosen frames only, telling code what it hit. *Why:* a sword's hit lands on the right frame. The mines reuse it.
5. ✅ **Line traces shown while playing** (Show › Line traces; pull request 221). *Why:* checking ground checks, aim and sight lines without guessing.
6. ✅ **Recipes in the manual** (`docs/recipes.md`, pull request 222): checkpoints, hazards and health, collectables, doors and keys. *Why:* a game's own, quick to write from a recipe.
7. ✅ **The sample platformer played through** (`samples/platformer`, pull request 233). *Why:* the milestone's proof. *Done:* two rooms made with Cascade's own tools and played from start to end by a script and a test: the pit jumped, the slime cut down with the sword's hitbox, the lift ridden up for the key, the door opened, the goal reached with all 3 coins. Playing it found one engine bug, fixed: an event for something game code had just removed stopped the game.

**Ends with:** the sample platformer played through, a scale check, and a review.

## Milestone 3: dialogue, in full (about 12 features) ✅

**What it is:** conversations with characters: lines typed out in a box with a portrait, choices that branch, and lines that depend on what's happened, all written in an editor. **Why here:** the farming game's town is people to get to know. Dialogue is built in full, the one exception to "smallest version first", starting with the interface pieces it stands on (1 to 4). Every part is mocked up for sign-off first.

1. ✅ **Screens as a whole system:** step 47's screens grown into panels, buttons, lists and pop-ups on a fixed design size scaled to fit. *Why:* the dialogue box and its choices; later the inventory, shops and calendar.
2. ✅ **Pointer input on screens and game things:** hover, click, and dragging onto a target. *Why:* picking a choice; later the inventory, and clicking a villager.
3. ✅ **Tweens on screens:** Cas's own tweens (0.26) already move an entity's values on the game's clock; this lets them reach a screen's parts too (a panel's place, a picture's see-through). *Why:* the box sliding in; later menus and fades.
4. ✅ **Text that fits:** the project's fonts, bold or colour inline, wrapping, shrinking or ending with … to fit its box. *Why:* every line is shown in a box of a fixed size.
5. ✅ **Holding the game still,** choosing what keeps running. *Why:* nothing walks off while a villager talks; menus use it too.
6. ✅ **Text effects and typing out:** a wave, a colour, an icon, a pause; lines typed out with a sound, finished early with a press. *Why:* lines that feel spoken.
7. ✅ **Translations and subtitles:** each line once per language, the main language the fallback. *Why:* easier now than after hundreds of lines.
8. ✅ **The graph editor,** made as a shared part. *Why:* conversations branch.
9. ✅ **Conversations:** a file of lines and choices, conditions and effects calling game code (`Farm.hearts(Villager.Mira) > 3`), a speaker's portrait and name. *Why:* what's said can depend on the game.
10. ✅ **The dialogue box:** drawn with screens in the project's own look, started by game code (`Dialogue.start(Conversation.Morning)`). *Why:* the part players see.
11. ✅ **Settings kept between runs:** the language, text speed, volume. *Why:* a player picks once; later the farming game's options.
12. ✅ **A small sample town to talk in,** played through. *Why:* the proof, and the farming game's town started.

**Ends with:** the sample played through, a scale check (a town of talking villagers), and a review.

## Milestone 4: tile maps rebuilt ✅

**Tile maps rebuilt** ([mock-up](design/tile-maps/description.md), signed off 2026-12-18): a tile map becomes a file with a page of its own, made from the Library and opened on a tab like a level. Its page holds the pictures its tiles come from, the cell size, the tiles (cells of those pictures, each named for game code, with settings of their own), its draw layer, what it collides on, its cell values and its code. A level paints its own cells of it. Built in this order, one pull request each:

1. ✅ (pull request 362) The tile map's file and page: its pictures, cell size and tiles cut from them, with Properties for the map. Painted cells belong to each level; an older map's painted cells move into the levels showing it, and its tiles are taken from its picture's pieces.
2. ✅ (pull request 363) Painting in a level: the Tile map tab in the Library's place while a map is open or picked (its tiles, and the picked tile's settings), Create › Tile map gone, New tile map in the Library's menu.
3. ✅ (pull request 364) The map's grid across the whole view while it's picked or painted, with an eye in the view to hide it.
4. ✅ (pull request 365) Tile settings: Solid (in place of the Collider card's floor tiles) and Tag.
5. ✅ (pull requests 366 and 367) Values on cells.
6. ✅ (pull request 368) Code on a tile map, on every entity showing it.
7. ✅ (pull requests 369 and 370) Tiles that join their neighbours, and animated tiles.
8. ✅ (pull request 372) Random looks: a tile may show other tiles of its map instead, each as often as its weight says, picked by the cell's place so the map looks the same every time.
9. ✅ (pull request 373) Duplicating a tile map's file from the Library (right-click › Duplicate): the copy, with any changes its page shows, opens on its page.
10. ✅ (pull request 374) Collision outlines: a tile's shape as points following its pixel art, traced from the picture and moved by hand; a tile without one blocks its whole cell.
11. ✅ (pull request 375) Merging neighbouring tiles: whole solid cells side by side in a row collide as one box, and drawing finds the map's pieces in view by where they are, so a huge map draws as fast as a small one.

*Why:* setting up and painting tiles is spread over several places now; the farm's ground is painted more than anything else in the game.

## Before the farm ✅

1. ✅ **The core review** (pull requests 421 to 434; the project lead, 2026-12-22): the engine's core code gone over before the manual describes it. The bugs and weak spots it found fixed, the longest files split and the smallest joined, every folder's `description.md` rewritten and kept right by a test, and the scale check run before and after ([scale.md](scale.md)): nothing got slower. Its second part did the same for the rest of what runs a game (level files, screens, conversations, skeletons, clips, effects, tables and sound), most of it making a loaded game give back what was saved. *Why:* a sound core is cheaper to build on, the descriptions are how work finds what's already there, and the manual shouldn't describe code that's about to move.
2. ✅ **The engine's manual, written in one go** (pull requests 435 and 436; the project lead, 2026-12-20): [docs/manual](manual/SUMMARY.md), read as one page with **Documentation** or `F1`. A first level made step by step, by following the chapter in the editor (`samples/first-level`, played by a test), a page for each part of the editor, Cas for beginners, how-tos, and [game-code.md](game-code.md) as the reference, corrected. Every example in Cas is loaded by a test. After this it's brought up to date in batches when the project lead asks, not with every change. *Why:* the project lead can't start making games without knowing how the engine and its code work.
3. ✅ **Game code written in Ledger with no false mistakes** (pull request 443, with Cas 0.41): Cascade leaves its library in the project's hidden `.cas-host` folder whenever it checks the game's code, with a line above every call saying what it's for, and Ledger checks, completes and explains game code with it, as Cascade's own code page does. *Why:* writing a game's code in Ledger showed every engine call as a mistake.

**The toolbox** ✅ (pull requests 437 to 441; the project lead, 2026-12-23): palettes (a sprite drawn in other colours, chosen on its Look card or by game code), a scatter brush, aligning and spreading what's picked, and drawing on a sprite sheet's picture (pencil, fill, picking a colour, eraser). Hit-stop, a white flash and squash on landing aren't built in: game code makes them ([recipes.md](recipes.md), "Hits and landings that feel strong"). *Why:* tools every game uses, before the farm needs them.

## Milestone 5: the farming and life game ✅ (20 features, in four slices)

**The game:** single player, crops through the seasons, a town of villagers to get to know, and mines below. **Why last:** the biggest, using particles and bone clips (1), the ready-made character, paths and hitboxes (2), and dialogue with its screens, pointer input and saved settings (3). Its calendar, crops, inventory, shops, friendships and schedules are game code, each a recipe in the manual.

### 5a. The farm

1. ✅ (pull requests 366 and 367) **Values on a tile map's cells** (tilled, watered, what's planted), read and set by game code and saved. *Why:* crops live on the ground's cells.
2. ✅ (pull requests 337 and 444) **The ready-made character, top-down:** walking eight ways, its look facing the way it walks, and its walking and standing clips chosen on its card, a clip of four or eight ways showing the frames for that way. *Why:* the farmer.
3. ✅ (pull request 447) **The light of the day:** the whole picture tinted by a colour game code moves through the day (`World.setLight`), kept from level to level and in a saved game; screens and words stay as bright as they are. *Why:* mornings, evenings and night.
4. ✅ (pull request 448) **Save slots** with a name, a date and a small picture. *Why:* a farm is played over weeks. Grows step 48's saving.
5. ✅ (pull request 445) **Depth by height:** in a top-down level, whatever stands lower on screen is drawn in front, tiles and Assets included, each by its pivot: a sprite sheet's piece set to stand up is walked behind and in front of, blocking only at its foot. *Why:* the farmer walks behind trees and houses and in front of them.
6. ✅ (pull request 449) **Flipped and turned tiles:** a tile painted mirrored or turned a quarter, its collision turned with it. *Why:* a fence's corners and a path's bends from one drawing each, not four.
7. ✅ (pull request 450) **Patterns:** a painted area copied and stamped elsewhere as one. *Why:* a field's rows, a flower bed or a house's yard repeated without painting each again.
8. ✅ (pull request 451) **The farm played through a few days.** *Why:* the slice's proof.

### 5b. The town

9. ✅ (pull request 452) **Rooms:** houses and shops as levels of their own, through doors, with what's outside kept as it was. *Why:* a town is mostly insides. Grows changing levels.
10. ✅ (pull requests 454 and 455) **Walking routes:** a way round what blocks, on a tile map's grid, as a path to follow, with each piece of a sprite sheet saying whether it can be walked on (set beside its collision). *Why:* villagers walk where their day takes them.
11. ✅ (pull request 453) **Music between places,** one piece fading into the next. *Why:* each place sounds its own. Grows the level's music.
12. ✅ (pull request 456) **The town played through a week.** *Why:* the slice's proof.

### 5c. The mines

13. ✅ (pull request 457) **Levels made by game code:** a tile map filled from code, from the seed. *Why:* a fresh mine floor every visit.
14. ✅ (pull request 458) **Lights in the dark:** a level darkened, with lights shining through, and each piece of a sprite sheet saying whether it blocks light (set beside its collision), so walls cast shadows. *Why:* the mines are dark.
15. ✅ (pull request 459) **The mines played through ten floors.** *Why:* the slice's proof.

### 5d. The seasons

16. ✅ (pull request 460) **Weather:** rain and snow from particles, over the whole view. *Why:* rainy days, and winter.
17. ✅ (pull request 461) **A look for each season,** switched as one. *Why:* trees and grass change without four copies of every level.
18. ✅ (pull request 462) **The engine at the farm's size:** a year's save and a walking town, timed and kept fast. *Why:* a long game shouldn't slow down.
19. ✅ (pull request 463) **Recipes in the manual:** the calendar, crops, inventory, shops, friendships and schedules.
20. ✅ (pull request 464) **The farming game played through a year.** *Why:* Alpha 1's proof.

**Ends with:** the farming and life game played through, a scale check ([scale.md](scale.md)), and a review (pull request 465).

## Milestone 6: Cascade Flow, visual scripting ✅ (18 features, in four slices)

**What it is:** game code made by joining nodes on a page instead of typing it. Each flow is turned into Cas behind the scenes, so Cas's checks, its mistakes in plain words, reloading while the game runs and every engine call work for it as they are. **Why here:** the 2D games' pieces are all in place, so the nodes cover them; it comes before 3D, which will add its own calls as nodes. The design is settled and drawn ([design/flow](design/flow/description.md), the project lead, 2026-12-23), so each step follows it; anything new to the interface is drawn first.

**How it's built:**

- **One list of nodes.** Every node is a row in one list in the engine: its name, colour, slots, settings and the Cas it becomes. The menu, the drawing, Properties, the Cas and the checks all read that list, so no node is made by hand and none can look or act differently from the rest. A test compares the list with game code's library, so an engine call with no node is found at once.
- **A flow becomes a `.cas` file nobody sees,** loaded with the project's others, a module named after the flow. A mistake in it is shown on the node it came from.
- **Cas doesn't change.** A flow's hardest parts (states, waiting, sliding, events, cooldowns, lists, going through the level) were written by hand as a flow would make them and played in the engine on 2026-12-23: all of it works in Cas as it is.
- **The page stands on the shared graph editor** (`crates/app/src/ui/graph.rs`), which grows coloured lines, slots and boxes on nodes. The Conversation page gets the new look with it.

### 6a. A flow that runs

1. ✅ **Flows, without a page:** the `.cflow` file, the list of every node, turning a flow into Cas, and mistakes led back to their node. *Why:* everything after stands on it, and it can be tested on its own.
2. ✅ **The page:** the new node look on the shared graph editor, white and coloured lines, slots with their boxes, the right-click menu, and dragging a line out to add what fits. *Why:* where flows are made.
3. ✅ **In the Library and on an entity:** New flow in the Library's menu and in + Code, dragging one onto an entity, and Play running it. *Why:* **the first flow the project lead can make and play.**
4. ✅ **Variables:** the list on the left, every type, Get and Set, and settings on each entity. *Why:* a coin counts, a slime has health.

### 6b. Flows that decide

5. ✅ **Choosing and working out:** When, Is, the operators, and the maths, places and chance nodes. *Why:* "is there enough gold?"
6. ✅ **Choices and states:** lists of choices made in the flow, Check, states as nodes, and While on starters. *Why:* a slime that's calm, then angry.
7. ✅ **Lists and repeating:** For each, Repeat, and the list nodes. *Why:* every slime in the level at once.
8. ✅ **Waiting:** Wait, Wait until, Cooldown and Every, and what happens if it starts again. *Why:* a door that closes after two seconds.

### 6c. Everything the engine does

9. ✅ **Entities:** the starters from the engine's events, making, moving, tags, colliders and paths, finding things, Who, and Set sliding over some seconds. *Why:* most of what happens in a level.
10. ✅ **What you see, and sound:** looks, colours, light, effects, bones, the camera, screens, talking and music. *Why:* what the player notices.
11. ✅ **The world:** tiles, levels, saving, holding still and data tables. *Why:* the farm.
12. ✅ **Other modules:** a flow or a code file dragged in, its variables read and set. *Why:* the slime asks for the farmer's gold.
13. ✅ **Your own events and nodes:** Send and Hear, Your nodes with what they take in and give back, and Make into one node. *Why:* a splash made once and used three times.

### 6d. Good to work in

14. ✅ **Mistakes on the node,** in Problems and in Properties, with Play leaving out what's broken. *Why:* a beginner needs to be told what's wrong and how to fix it.
15. ✅ **Watching it run:** moving stripes, the state it's in, values on slots, and Watching. *Why:* seeing why a slime does what it does.
16. ✅ **The page's comforts:** notes, bends, copy and paste, turning a node off, picking several, search, and what a node does in Properties. Undo and delete come with the page (2). *Why:* pages grow.
17. ✅ **Show as Cas,** and turning a flow into a code file for good. *Why:* the way from nodes to code.
18. ✅ **A game made with flows, played through:** the first-level sample's code (its hero, its door and what hurts) made as flows. *Why:* the milestone's proof.

**Ends with:** that sample played through, a scale check (a flow should cost what the same code costs), and a review. From here on, a new engine call gets its node in the same change: a test fails without one.

## Milestone 7: the sound suite ✅ (15 features, in six slices)

**What it is:** a page for sounds with several recordings, a maker for simple sounds, sounds on animation frames and in levels, music that loops cleanly, and volumes for the player. The look is the signed-off mock-up. **Why here:** animation, tile maps and lights have their own workflow, and sound is still "play this file". **How it's built:** the ground first (7a), so that every later feature is fast from its first day and no big speed review is needed at the end.

### The speed rules for sound

1. **Nothing is worked out while playing.** What can be known ahead (trims, loudness, loop marks, which recording files belong to a sound) is worked out when Play is pressed or the file changes. A tick opens no file, searches no list by name and asks for no big piece of memory.
2. **Files are never rewritten.** Trimming, making equally loud and loop marks are numbers beside the recording, used as it plays. They cost nothing extra.
3. **Short sounds in memory, long ones from the disk.** Past 10 seconds a sound is read as it plays.
4. **A sound nobody can hear isn't started.** Too far away, too quiet, past its own “most at once” or inside its shortest gap: it's left out before anything is spent on it.
5. **At most 64 sounds at once, however big the game.** A new sound takes the place of the quietest one, instead of failing.
6. **Effects go on a group, never on each sound.** An effect on every sound costs over twice as much.
7. **Pages draw only when something changed,** and a sound's picture is made once.
8. **Every feature brings its own speed test.** A pull request here isn't merged until its row in the table below holds.

### The budgets

Measured on 2026-12-24 on the build machine (2 cores).

| What | Before | Goal | Built |
| --- | --- | --- | --- |
| 64 sounds mixed, for one frame (beside the game, not in its way) | 1.1 ms | 1.5 ms, effects on groups included | 1.2 ms |
| A three-minute song, held in memory | 69 MB | under 1 MB | none of it |
| The same song, read before it can play | over 0.5 s | 0.1 s | 1.4 ms |
| All of a game's sounds in memory | no limit | 64 MB, and a warning past it | the farm: under 4 MB |
| Files read at the same time as Play starts | all of them | 2 | 2 |
| 1,000 walkers' footsteps and 1,000 sounds placed in a level, a tick | not possible | 0.2 ms | 0.02 ms |
| The sound page with nothing happening | | draws nothing | draws nothing |
| Making a sound one second long (Make one) | | 5 ms | 4 ms |

### 7a. The ground

1. ✅ (pull request 479) **Loading done right:** long sounds read from the disk as they play, two files read at a time, and the memory limit. It also fixes a bug: a level's music can be left out silently when its file takes over half a second to read, and a three-minute song does. *Why:* music that always starts, and Play that stays quick with 300 sounds.
2. ✅ (pull request 479) **Playing decided ahead:** each sound found once as Play is pressed, not looked up through the whole Library each time one plays; the quietest gives way at 64; Music and Sounds as two groups, so a volume is one number to change. *Why:* everything after stands on it.

### 7b. The sound page

3. ✅ (pull request 480) **A sound with several recordings:** its own small file, shuffled picks, pitch and volume a little off, in a row higher, most at once and shortest gap. A plain sound file still plays as today, and game code still says `Sound.play(SoundFile.Footstep)`. *Why:* footsteps that don't sound like a machine.
4. ✅ (pull request 480) **The page:** the recordings with their pictures, ticks and volumes, the settings on the right, Used by, and changes heard while the game plays. *Why:* tuning by ear.
5. ✅ (pull request 480) **Fixing recordings:** trimmed edges, Trim the silence, Make equally loud, Play 10 quickly. *Why:* recordings from different places that fit together.
6. ✅ (pull request 480) **Music's marks:** Once, Over and over and Not heard, Hear the join and Find a clean join. *Why:* an intro that plays once and a loop without a click.
7. ✅ (pull request 481) **Settings › Sound:** Everything, Music and Sounds, how music changes, what happens while someone talks and while the game is paused, how far sounds are heard, and stereo or mono. *Why:* one place for how the whole game sounds.

### 7c. Make one

8. ✅ (pull request 480) **The sound maker:** eight kinds (Coin, Jump, Hit, Bang, Laser, Power, Click, Splash), Another one, and six sliders. Only its numbers are saved; the sound is made from them as it loads. *Why:* a jump sound in ten seconds, without hunting for one.

### 7d. Sounds on animation frames

9. ✅ (pull request 481) **A Sounds row under the frames,** with a volume each. Looked at only when a frame changes, never every tick. *Why:* steps and sword swings that always match the picture.

### 7e. Sounds in levels

10. ✅ (pull request 482) **A sound on an entity:** always playing, or now and then, full within and heard up to. Only those near the player cost anything but the looking. *Why:* a waterfall, a fire, a humming machine.
11. ✅ (pull request 482) **Seen and heard in the level view:** rings with handles, and Listen. *Why:* placing sounds without pressing Play.
12. ✅ (pull request 482) **A sound in a zone:** birds every 4 to 9 seconds, anywhere in it. One clock for each zone, asleep while the player is far away. *Why:* a forest that lives.

### 7f. Finding out, and the player's say

13. ✅ (pull request 481) **The Console's Sounds list:** what played, from where, and what was left out and why. It keeps the last 200, and costs nothing while it's off. *Why:* “why don't I hear it?” answered.
14. ✅ (pull request 481) **Make the screen:** an options screen with the volumes, ready to use. *Why:* every game needs one.
15. ✅ (pull request 483) **A sample played through with all of it,** and the whole budget table run again. *Why:* the milestone's proof.

**When a game asks for it, not before:** music layers, footsteps by ground, walls that muffle, and sounds shown as words. The ground in 7a is made so they fit: layers share one clock and at most four play, and walls muffle through a few shared groups (rule 6).

**Settled on the way:** game code sets the player's volumes with `Settings.setMusicVolume` and `Settings.setSoundsVolume`. Nothing here changed the Cas language, and no new keys were needed.

**Ends with:** that sample, the scale check, and a review of this milestone only.

## Milestone 8: game feel ✅ (14 features, in five slices)

**What it is:** a hit that's felt, a door that's shown, a fire that glows, a menu for a gamepad, and code that can be stopped and looked at. The look is the signed-off mock-up (the project lead, 2026-12-25). **Why here:** the platformer and the combat game stand or fall with it, and these were the weakest links left once sound was done. **Speed rules:** nothing here costs anything while it isn't playing, particles that hit nothing never ask what's there, and every feature brings its own speed test.

### 8a. What the player sees

1. ✅ (pull request 484) **The camera's moments:** pan to any place and back, zoom, flash, fade out and in, a level change that fades, slow motion and a freeze. *Why:* showing the door that opened, and a cut to the next level that isn't a jolt.
2. ✅ (pull request 485) **Menus by keys and gamepad.** *Why:* a platformer is played with a gamepad, its menus too.
3. ✅ (pull request 486) **Adds light in the game,** not only in the preview. *Why:* fire, magic and sparks.

### 8b. Moments

4. ✅ (pull request 488) **A moment as a file,** played from code or a flow by one line, `Moments.play(Moment.SwordHit, entity.position)`: freeze, shake, flash, effect, sound, zoom, slow motion, pan, push back, squash and fade, each with its start and length. *Why:* a hit is five things at once, and today each hit writes all five.
5. ✅ (pull request 488) **The page:** the timeline, Play and Play slowly over the level's own picture, ready-made ones to start from, and changes felt while the game plays. *Why:* game feel is tuned by trying.
6. ✅ (pull request 489) **A moment on an animation's frame,** beside its sound. *Why:* the sword lands on frame 3, every time.
7. ✅ (pull request 489) **The player's say:** Shaking and Flashes on the options screen, followed by every moment and every call. *Why:* some people can't play with them.

### 8c. Effects

8. ✅ (pull request 490) **Size over life, and trails behind particles.** *Why:* sparks that streak and smoke that thins.
9. ✅ (pull request 490) **Particles that hit the ground:** bounce, stay or go. *Why:* embers, shell cases, blood and rain that lands.
10. ✅ (pull request 490) **An effect that starts another,** as a particle starts, hits or ends. One started this way starts no more. *Why:* a splash where each drop lands.

### 8d. Trails on entities

11. ✅ (pull request 491) **A Trail component:** fading copies for a dash, a ribbon between two points for a sword or an arrow, turned on and off by frames or code. *Why:* fast things read as fast.

### 8e. Stopping code

12. ✅ (pull request 492: yes, it can, and code that can stop runs about a quarter slower) **A small trial first:** can a tick stop half way, with the editor still working, and go on? What it finds decides how the next two are built. *Why:* it's the hardest thing here, and a plan built on a guess would be worth nothing.
13. ✅ (pull request 493) **Stopping at a line, or at a mistake,** with every value there, how it got there, and new values tried. *Why:* “why does my slime do that?” answered by looking.
14. ✅ (pull request 493) **Going on line by line,** into a method and out of it, and stops with a condition. *Why:* watching it go wrong.

**Ends with:** the platformer sample given moments, trails and effects, the scale check, and a review of this milestone only.

## Milestone 9: games of their own ✅ (18 features, in five slices)

**What it is:** a finished game as a folder anyone can start, that draws well on whatever computer it lands on, and every project setting a 2D game needs. The look is the signed-off mock-up (the project lead, 2026-12-25). **Why here:** a game nobody else can play isn't finished. **Rules:** a game plays the same in and out of the editor, because the same code plays it; its source is never in what's shared; and every feature brings its own speed test.

### 9a. The game in a window of its own

1. ✅ (pull request 497) **The player:** a second, smaller program that plays a project with none of the editor in it, from the first level to the last, saves and options too. *Why:* everything below is built on it.
2. ✅ (pull request 498) **Play in its own window,** from the editor. *Why:* seeing the game as others will.

### 9b. Drawing on any computer

3. ✅ (pull request 498) **Graphics that find their way:** DirectX 12, then Vulkan, then OpenGL, then Compatibility, which needs no graphics card. What failed is remembered until the driver changes, and a project can choose its own order. *Why:* a black window is the most common way a game fails on someone else's computer.
4. ✅ (pull request 498) **When the driver stops,** the game draws again where the player was. *Why:* drivers are updated while games run.
5. ✅ (pull request 499) **Smoothness:** vertical sync, most frames a second, fewer when away, frames made ahead, and movement drawn between ticks. *Why:* the same game on a 60, a 144 and a 240 Hz screen.
6. ✅ (pull request 499) **Memory:** how big a picture sheet may be, smaller by itself on cards that can't take it, and how many pictures are kept ready. *Why:* old cards, and big games.
7. ✅ (pull request 499) **Players choose:** the graphics mode, vertical sync, most frames and full screen on the options screen and from code. *Why:* it's their computer.

### 9c. The other settings

8. ✅ (pull request 500) **The window and starting up:** smallest size, Alt + Enter, its place remembered, one copy at a time, the bars' colour, the first level, and a picture while it loads.
9. ✅ (pull request 501) **Sound output, gamepad and mouse:** the sound card's rate and wait, headphones pulled out, triggers, rumble, the pointer's picture and when it hides.
10. ✅ (pull request 502) **Who made it, and when something's wrong:** studio, website and copyright, the save folder's name, logs, a crash report the player can choose to send, and the most ticks caught up.

### 9d. What a game is made of

11. ✅ (pull request 503) **Compiled code:** the game's Cas as Luau's bytecode, loaded without Cas's translator. *Why:* it starts faster, and the source stays yours.
12. ✅ (pull request 503) **The pack:** every file in one, squeezed, found at once, and in the same places from one export to the next. *Why:* quick to open, and small to update.
13. ✅ (pull request 504) **Pictures and sounds made ready:** pictures packed on shared sheets with their empty edges cut, and sounds in the quality chosen.

### 9e. The Export page

14. ✅ (pull request 506) **File › Export…:** as many exports as a project needs, each with its settings, what to check first, and the size before it's made; from the command line too.
15. ✅ (pull request 505) **The program:** its name, icon, version and maker, and signing. *Why:* so it looks like a game, and Windows knows whose.
16. ✅ (pull request 505) **What goes in:** levels, languages, files nothing uses left out, and words code can ask for, so one project makes a game and its demo.
17. ✅ (pull request 505) **Folder, one file or zip,** split packs, a locked pack, a check that it's whole, and files players may add.
18. ✅ (pull request 505) **Tried when it's done:** the finished game started in every graphics mode it may use, and a report saying what it did.

**Ends with:** the platformer sample exported and played outside the editor, the scale check, and a review of this milestone only. Alpha 1 is done: Cascade 1.0, a complete 2D engine.

## Milestones 10 to 17: Cascade's own physics

Asked for by the project lead on 2026-12-26, built in full, by [its own plan](physics-plan.md), where each step says what's in it and the test that ends it. Today's movement is kept beside it as legacy movement.

- **Milestone 10, things fall and stack:** ✅ 1 the numbers · ✅ 2 falling and stacking · ✅ 3 the ground and fast things · ✅ 4 in the game. *Why:* crates that tumble and pile up, and the ground everything after stands on.
- **Milestone 11, the hero among them:** ✅ 5 every shape, and everyone who reads them · ✅ 6 the new mover · ✅ 7 pushing, riding, being shoved, being crushed. *Why:* a hero who pushes a crate to reach a ledge.
- **Milestone 12, everything you can touch:** ✅ 8 Cas and events · ✅ 9 materials you can see and hear · ✅ 10 asking the world · ✅ 11 shapes by hand · ✅ 12 the recorder. *Why:* a barrel that thuds, a throw that shows its arc.
- **Milestone 13, joined together:** ✅ 13 joints · ✅ 14 made by hand. *Why:* doors, bridges, carts, and carrying things.
- **Milestone 14, places that push:** ✅ 15 areas and blasts · ✅ 16 strands and the water's surface. *Why:* wind, water, explosions.
- **Milestone 15, things that break:** ✅ 17 breaking. *Why:* a crate in pieces, a wall blown open.
- **Milestone 16, bones:** ✅ 18 limp · ✅ 19 staggering and getting up. *Why:* what happens to the one who's hit.
- **Milestone 17, finished:** ✅ 20 speed · ✅ 21 feel · ✅ 22 words. *Why:* the feel is why it's Cascade's own.

## Every milestone, along the way

- Mock-ups first for anything new in the interface.
- The no-UI list kept current ([no-ui-yet.md](no-ui-yet.md)).
- A scale check and a review at each milestone's end.
- The manual is brought up to date in batches, when the project lead asks (2026-12-20), not with every change.
- The Cas language changes only when the project lead says so. Whoever builds the engine may make the change in Cas too, once the project lead has said yes to that change (2026-12-22).

## After Alpha 1, not planned yet

- **Networking,** and everything not purely 2D, built once for 2D and 3D.
- **Big worlds** and **strategy games with 1,000 units**, as the plan's direction.
- **3D.** Its physics is researched and planned ([physics-3d-plan.md](physics-3d-plan.md), 2026-12-27) and not started. Cascade builds its own, and a project is 2D or 3D, chosen in the launcher (the project lead, 2026-12-27). 3D's view comes first, then levels and models ([3d-plan.md](3d-plan.md)).
  - **3D physics, milestone 1, something to look at:** ⬜ 1 the split · ⬜ 2 numbers and weight · ⬜ 3 the bench.
  - **Milestone 2, it stands:** ⬜ 4 where boxes, balls and pills touch · ⬜ 5 falling and stacking.
  - **Milestone 3, the riskiest things:** ⬜ 6 ground of triangles · ⬜ 7 solids round points · ⬜ 8 fast and spinning things · ⬜ 9 the hero's feet · ⬜ 10 speed. **Then the gate:** ours, or the existing library.
  - **Milestone 4, in the game:** ⬜ 11 asking the world · ⬜ 12 the hero whole · ⬜ 13 bodies in the game · ⬜ 14 events, calls and nodes · ⬜ 15 the hero and his camera · ⬜ 16 materials.
  - **Milestone 5, every shape:** ⬜ 17 barrels and the rest · ⬜ 18 ground of heights · ⬜ 19 a model cut into solids.
  - **Milestone 6, joined together:** ⬜ 20 joints · ⬜ 21 limbs and machines · ⬜ 22 made by hand.
  - **Milestone 7, places that push, and things that break:** ⬜ 23 areas · ⬜ 24 breaking.
  - **Milestone 8, bones:** ⬜ 25 limp · ⬜ 26 from a skeleton in one press.
  - **Milestone 9, finished:** ⬜ 27 shown and looked back at · ⬜ 28 more than one core · ⬜ 29 feel, a yard, the words.
