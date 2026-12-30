# Scale

The sizes Cascade is built towards are in [PLAN.md](../PLAN.md), "Where it's headed": big open worlds, 1,000 units at once, and co-op over a network. This page measures what's built against them. It's updated at each stage's end.

## How it's measured

```
cargo test --release -p app scale -- --ignored --nocapture --test-threads 1
```

Each number is the middle of several runs, on the build machine (2 cores, no graphics card). A frame has 16.7 ms at 60 frames a second, and the game's code, physics and drawing all share it, so the engine's own part of a frame should stay under about 4 ms.

## The numbers

### End of stage B (2026-12-02)

| What | Time |
| --- | --- |
| Drawing 1,000 units, a frame | 0.20 ms |
| Drawing a 300 × 300 tile map (90,000 cells), a frame | **14.49 ms** |
| An undo step in a world of 10,000 entities, the whole world compared | 0.35 ms |
| The same step, naming what changed | under 0.01 ms |
| Copying the world, as Play does (10,000 entities) | 1.36 ms |
| Saving a level of 10,000 entities and 90,000 tiles | 18.35 ms |
| Opening it | 107.35 ms |

### Step 23, the bridge (2026-12-02)

| What | Time |
| --- | --- |
| Game code reading and moving 1,000 units through the bridge, a tick | 0.68 ms |

### Step 24, Cas game code (2026-12-02)

| What | Time |
| --- | --- |
| Cas modules moving 1,000 units (input, position and turn), a tick | 3.75 to 4.2 ms |

Before a fix in the bridge's loop guard (it read the computer's clock at every call game code made), the same took 6 to 10 ms.

### Step 26, tile maps drawn by the view (2026-12-03)

The camera sees 20 by 11 units (the game's 320 by 180 pixels, 16 to a unit), over the map's middle.

| What | Before | After |
| --- | --- | --- |
| Drawing a 300 × 300 tile map (90,000 cells), a frame | 10.5 ms | **0.06 ms** |
| Drawing a 1,000 × 1,000 tile map (a million cells), a frame | not measured | **0.08 ms** |

Before is the same test on the code before this step, on the same machine (the end of stage B's 14.49 ms was a slower run of the same machine). Only the chunks in view, and a few cells round them, are turned into sprites; each chunk out of view is passed over by its corners alone, so a map a hundred times bigger costs about the same.

### Step 27, the grid of what's where (2026-12-03)

The same camera as step 26. 100,000 units stand in rows two units apart (800 by 500 units); the camera sees about 60 of them.

| What | Before | After |
| --- | --- | --- |
| Drawing 1,000 units, a frame (the camera seeing about 50) | 0.24 ms | **0.01 ms** |
| Drawing a view of 100,000 units, a frame | 14.71 ms | **0.01 ms** |
| 1,000 of the 100,000 moving, the grid kept current and the view drawn, a frame | (about 15 ms) | **0.21 ms** |
| Making the grid of 100,000 units, once after opening a level or Stop | | 13.16 ms |
| Copying the world, as Play does (10,000 entities) | 1.87 ms | 2.14 ms |

Before is the code before this step, on the same machine, drawing every unit. Only the entities in the cells the camera sees are turned into sprites; a moved entity is placed again in the grid, with its children, and nothing else is looked at. A copy of the world doesn't copy its grid: it makes its own the first time it's asked, once.

Colliders have a grid of their own, kept the same way. 1,000 units with box colliders stand among the 100,000, over a 1,000 × 1,000 tile map whose cells are its collider:

| What | Time |
| --- | --- |
| 1,000 units moving and each asking what blocks just under its feet, a tick | 0.81 to 1.38 ms |
| Game code asking what blocks under 1,000 units through the bridge (`Colliders.at`'s call), a tick | 0.83 ms |

A first try took 15 ms: each question over the tile map looked at all of its 4,000 chunks to find its bounds. Now only the cells under the question are looked at.

### End of Alpha 1's Milestone 1 (2026-12-11)

Run after pull requests 209 to 218 (the slim ribbon, reaching, bone clips, the Effects tab). Every budget holds. New cases for what the milestone brought:

| What | Time |
| --- | --- |
| Posing 1,000 walking soldiers (9 bones, two arms reaching), a frame | 2.35 ms |
| The boxes of 1,000 walking soldiers whose code aims each tick, a tick | 13.71 ms; **0.13 ms** after the fix below |
| 10,000 particles stepped and drawn, a tick | 0.11 ms |

**A moving skeleton's box (fixed in the milestone's review):** the view's grid asks for an entity's box again whenever it changes, and game code turning a bone (aiming) changes it every tick. With bone clips, the box went round every pose of the clip, posing the skeleton five times or more for each soldier each tick. A skeleton that moves now gets the box of the furthest it can reach in any pose, worked out without posing it: a little bigger than it needs, which only means a soldier at the screen's edge is drawn a moment early.

**Found, written down:** drawing a view of 100,000 units through the grid takes 0.53 ms, where step 27 measured 0.01 ms, and the 1,000-moving case 0.83 ms against 0.21 ms. The code from before this milestone measures the same (0.61 and 0.80 ms), so it came in between step 27 and Alpha 1. It's well inside a frame, and matters once a level of 100,000 entities is played: the strategy games in PLAN.md. **Posing 1,000 skeletons (2.35 ms)** is the biggest share of the engine's 4 ms: it matters for a strategy game with 1,000 boned units, and the first step would be bones finding their parents by place instead of by name.

### Alpha 1's Milestone 2, its engine parts (2026-12-11)

Run after pull requests 221 to 226 (line traces shown, recipes, and the engine side of paths, camera areas, hitboxes and the ready-made character). Every budget holds. New cases, each with a budget:

| What | Time | Budget |
| --- | --- | --- |
| 1,000 platforms following paths (8 points each, half round, half back and forth, waiting at points), a tick | 0.23 ms | 1.5 ms |
| 1,000 ready-made characters running and jumping on a tile map, a tick | 0.73 ms | 2 ms |
| A camera following a runner through 1,000 camera areas, a tick | under 0.01 ms | 0.5 ms |
| 500 swordsmen's hitboxes and what they strike among 1,000 goblins, a tick | 0.13 ms | 2 ms |

A camera looks through every area only when what it follows leaves the one it's in, so a thousand rooms cost nothing most ticks.

**The robustness review** (one reviewer over pull requests 221 to 226, each finding checked against the code), fixed in the same pull request as these numbers:

- A copy of a saved entity whose follower follows a path inside it followed whatever level entity had the file's number. It now follows the copy's own path, as its camera already did; "Use the file's" for Follows keeps its own path.
- Saving and loading a game put every follower back at its start (a lift gone up once went up again). A saved game now keeps where each is, paused or not.
- A hitbox on through a whole looping clip, or on at the end of one clip and the start of the next, struck once and never again. A swing is now one play of a clip: played again, another clip, or a loop come round is a new swing.
- A follower following its own path, or a child's, ran away for ever. A level that does it is refused as it's read, saying why.
- Smaller: what each swing struck is forgotten on a level change and a load; a character turned back on in mid-air can't jump there; cameras removed have their rooms forgotten.
- **Fixed afterwards** (pull request 235): a follower works out its path's marks once a tick and finds its next point and its place by halving, so a path of the most points costs little; where it is along is kept in 64 bits, so a slow follower on a long path never stalls (a test runs one at 0.06 units a second, 9,000 units along).

### End of Alpha 1's Milestone 2 (2026-12-11)

Run again after the editor parts (pull requests 228 to 233) and the sample platformer. Every budget holds: 1,000 path followers 0.40 ms, 1,000 characters 0.85 ms, 500 swordsmen 0.15 ms, posing 1,000 skeletons 2.63 ms, Cas modules moving 1,000 units 3.85 ms. A first run went over two game-code budgets (3.95 ms against 3 ms) while a review was building the code beside it; run alone, they're inside (2.28 ms).

**The editor's review** (one reviewer over pull requests 228 to 233, each finding checked), fixed in pull request 234:

- A drag on any Properties card but the first was still one undo step a frame: a card drawn before the held field took its step. A field's hold now counts until the next frame's fields have been drawn; a test drags a card drawn after others.
- A hitbox's drag on the Clips page saved the file and made an undo step every frame. A change there is now one step, saved as the drag or the typing ends (and before the page closes).
- A click on a follower drawn on its path picked the path, and a click near a path or a camera area's edge took the click from a zone being drawn. Those picks now come last, and only where there's nothing drawn to pick.
- Smaller: a path or camera from a copy's file, shown under another card, is shown and not changed; a loaded jump time too short is only raised when it's changed; a point or hitbox name left stale by an undo is put right; paths are drawn looking only at entities that are paths.
- **Fixed afterwards** (pull request 235): the pickers on the Camera, Camera area and Follows a path cards list the level's entities only while their dropdown is open, not every frame; and an undo or redo in the middle of a drag (a path's point, a camera area's or collider's edge, a zone's point, a hitbox's edge) lets go of it, so the drag doesn't write over it.

### The speed update (method 5 into the engine)

The project lead chose to put the transform study's method 5 into the engine after Milestone 2. It's done in steps, each timed with the study's "today" (the engine's own `seen_in`) against the baseline in the study's table below (0.69, 1.16, 0.16 and 2.75 ms).

| Step | 1,000 units | 50 groups of 100 | 100 chains | Mixed, mostly still |
| --- | --- | --- | --- | --- |
| 1. A move within its cells leaves the grid's lists alone; children placed from their parent's place, carried down; cells hashed quickly (pull request 236) | 0.25 ms (2.7×) | 0.39 ms (2.9×) | 0.06 ms (2.7×) | 0.68 ms (4×) |
| 2. The grid holds branches with their reach; moves marked apart from other changes (`place_mut`); a part that only turns touches nothing; things with no parts boxed exactly; boxes kept while things stand still (pull request 237) | 0.029 ms (24×) | 0.0061 ms (190×) | 0.0084 ms (19×) | 0.066 ms (42×) |
| 3. The review's fixes (no stack used as deep as a chain, crowded branches split, places carried down from the entry above), and a thing with nothing under it answered from its box in the grid, with no look at its record (pull request 238) | 0.022 ms (32×) | 0.0033 ms (350×) | 0.0049 ms (33×) | 0.040 ms (69×) |
| 4. Each entity's place kept in one packed list, out of its record (pull request 239) | 0.027 ms (26×) | 0.0040 ms (290×) | 0.0059 ms (27×) | 0.050 ms (55×) |
| 5. Each slot's links (whether something's there, its parent, whether it has children) in a packed list too (pull request 240) | 0.026 ms (27×) | 0.0039 ms (300×) | 0.0060 ms (27×) | 0.048 ms (57×) |
| 6. The grid's cells in a plain block, found straight from their place, with a lookup table only for cells far beyond it (pull request 242) | 0.024 ms (28×) | 0.0036 ms (320×) | 0.0056 ms (29×) | 0.045 ms (61×) |

The study's own method 5, run beside it, is 2 to 4 times quicker still (0.0074, 0.0030, 0.0037, 0.0196 ms): it keeps places in packed lists, where the engine keeps each entity in a record of 1,120 bytes, and asks a cell's hash for each cell where the study counts along a list. Moving to packed lists is the step that would close that gap.

**Exactly the same answers:** a random check plays 80 worlds of nested parents (a parent big enough to be split, things with nothing seen, sizes changing) for 60 ticks, moving, turning, growing, mirroring, renaming, reparenting, adding and removing, and compares what the kept grid finds with checking every entity, for four views; another does the same for colliders (boxes and lines) in 100 worlds. They found three mistakes on the way, each fixed before this went in: a branch whose part changed in the same tick its root moved kept its old reach; a turned part could carry a branch split off below it; and a collider's box stays upright while its middle turns, so a box's furthest corner standing still isn't how far it can reach (the reach is now the distance to its middle and half its diagonal, which holds for both).

**The rest of the engine, the same tick:** the scale check's budgets all hold, and nothing is slower: 1,000 characters 0.58 ms (0.70 before), a view of 100,000 with 1,000 moving 0.41 ms (0.71), making the grid of 100,000 21.8 ms (25.9), colliders under 1,000 moving units 0.75 ms (0.65 to 0.90 before, the same within the machine's noise). The engine's moving code (moving, paths, cameras, projectiles, characters, and game code's position, turn and size) now marks a move as a move (`place_mut`), and keeps running state with `state_mut`, which marks nothing.

**Step 3, the review.** A separate review of steps 1 and 2 found no wrong answers, but three ways the branches could go badly, each now fixed and kept by a test or a scale case:

- **A chain thousands deep ran out of room.** Measuring a split branch called itself once a link, so a chain of 4,000 could stop the game. Measuring is now three walks along one list (down, up, down), never deeper than the program's room, and no part is walked twice: a chain of 5,000 is checked on a thread with a quarter of a megabyte.
- **Deep chains cost the square of their length.** Each entry in a chain worked out its place from the top. Each now starts from the entry above it, already placed: a chain of 4,000 with its top moving costs 0.09 ms a tick (33 ms before the fix).
- **A crowded branch made every nearby question check all its parts.** A branch is now split when it holds more than 128 parts, as well as when it reaches too far: 1,000 questions among 2,000 colliders under one parent cost 3.1 ms, the same as with no parent (about 110 times slower before the fix).
- **Two small ones:** places worked out from the top down differed from `World::world_transform`'s in the last bit, so a box just touching could be found by one and not the other; `world_transform` now works from the top down too, and a test checks both give the same bits. A thing whose parent is gone counts as having none.

**Step 4, places packed.** Each entity's place now lives in one packed list in the world, not inside its 1,120-byte record; the record keeps everything else. On this machine it changes little: run three times each beside the step 3 build, the study's cases come out the same within the noise (units 0.024 to 0.026 ms before, 0.027 to 0.029 after; mixed 0.050 to 0.055 before, 0.045 to 0.053 after), a frame's work in the scale check is the same, walking every entity's place is 20% quicker, and the one-off jobs are a little slower (making the grid of 100,000 31 against 37 ms, opening a big level 103 against 112 ms). The reason: this machine's largest cache holds the study's whole world, so reading a record costs little here; on a computer with a smaller cache the packed places should count for more. What's left in a moving thing's tick is still its record, read for its look and its parts, which the next steps pack too.

**Step 5, links packed.** Beside each slot's place, the world now keeps its links in one more packed list: whether something's there and which time round, its parent, and whether it has children. They are copied from the record whenever it changes (spawning, removing, a new parent, undo and redo), and a random test checks they agree after every change. Moving a thing, working out where it stands, and the grids now read only these and the places; a record is read only for a thing's box. Run six times each beside step 4, alternately, the quickest runs: moving 1,000 units 0.0045 against 0.0050 ms, keeping the grid current 0.0170 against 0.0175, the mixed level 0.048 against 0.051, and the rest the same. The scale check is the same within the noise.

**What's left, measured.** Handing the grid a record that's always the same one, so it's never read from memory, changes nothing (0.0160 against 0.0165 ms): on this machine, reading a thing's record for its box costs almost nothing, so packing looks too would gain next to nothing here. What's left of the 16 millionths of a millisecond per moved thing is the grid's own bookkeeping: its cells are kept in a hash map, where the study's method 5 uses a plain grid of cells.

**Step 6, a plain block of cells.** The grid's cells were all in a lookup table; now those where things are sit in a plain block, found straight from a cell's place like a square on squared paper, grown twice as big each way it needs to (up to 512 cells on a side, 2,048 units), and only cells far beyond it stay in a table. Run six times each beside step 5, alternately, the quickest runs: units 0.0243 against 0.0250 ms, groups 0.0036 against 0.0039, chains 0.0056 against 0.0060, the mixed level 0.0446 against 0.0453, and finding what's in view about 10% quicker (0.0044 against 0.0049). In the scale check, making the grid of 100,000 is quicker (21 to 32 ms against 33 to 35) and the rest is the same within the noise. So the table wasn't the big cost either: what's left of a moved thing's tick is spread over many small steps (marking it, boxing it, checking it stayed in its cells), each a few millionths of a millisecond. A random test checks boxes placed near and millions of units away, moved across the block's edge and back, are found exactly as checking every box finds them.

**Timing on your own computer.** File › Speed test… in the editor times the engine's own work on the computer it runs on: the four cases above, a Cas module on 1,000 units, and a view of 100,000 things with 1,000 moving. A second group times the computer as a whole: drawing 10,000 and 50,000 sprites on the GPU into a picture that's never shown, each frame waited for until the GPU has finished. Then a hidden editor on a level of 5,000 seen entities, one picked, drawn frame after frame (laid out, cut into triangles, its view drawn): 2.7 ms a frame here. And the memory a level of 100,000 entities takes: 140 MB here, about 1.4 KB each. Last, 50 sounds playing at once, mixed as fast as the computer can on a device that plays to nowhere: the mixing's time for a frame's worth of sound. Then three rows on why drawing takes what it takes, for the 50,000 sprites: getting them ready before the GPU (in order, worked out, handed over), the draw commands they make, and the same drawn with one picture.

**Why drawing is slow (2026-12-16).** On the project lead's PC, 50,000 sprites of four pictures took 17.96 ms a frame, more than a frame has. Measured here (the software stand-in, so only the proportions count): the four pictures, scattered in drawing order, make 44,918 draw commands a frame, nearly one a sprite, since each run of neighbours with the same picture is one command; with one picture they make 1, and the frame takes half as long even here, where filling pixels is slow. Getting them ready costs 7.2 ms of the 224 here, about 3%. So the many draw commands are the big cost, as expected; packing pictures into shared sheets, so a frame is a handful of commands, is the fix.

### The second speed update (2026-12-16)

The project lead's choice: six steps, one pull request each, timed before and after, to make the foundations everything builds on solid. 1, pictures in shared sheets; 2, game code asking the engine for things; 3, collisions and the ready-made character; 4, opening and saving big levels, and making the grid; 5, particles, animation posing and painting tile maps; 6, memory per entity.

**Step 1, pictures in shared sheets (pull request 248).** Every picture now goes into a shared sheet on the GPU, in rows, with two pixels of its own edge copied round it; a sheet starts at 512 pixels a side and doubles as it fills (its pictures copied over), up to 4,096, then a new one starts. Sprites whose pictures share a sheet are drawn with one draw command, whatever order they're in. 50,000 sprites of four scattered pictures: 44,918 draw commands a frame before, 1 now; on the software stand-in here, 224 ms against 128 ms, the same as one picture. On a real GPU, where a draw command costs far more than the pixels of a small sprite, the gain should be bigger; the speed test on the project lead's PC will say. Tests: 700 pictures over growing sheets each draw their own colour; a picture too wide for any sheet is refused, one bigger than a first sheet fits; a picture drawn smooth, turned and sixteen times bigger takes no colour from its neighbour in the sheet; every earlier drawing test reads the same pixels.

**Step 2, game code asking the engine for things (pull request 249).** Two costs on the engine's side of every call game code makes: each moved entity was noted in an ordered tree (a walk and often a new node a call), now a plain list put in order once when the tick ends; and checking that an entity a number names still exists read its whole record, now its packed links. Run three times each beside step 1, alternately: game code moving 1,000 units 0.26 against 0.20 ms (23% quicker), reading and setting 1,000 places through Cas 0.91 against 0.83, Cas modules moving 1,000 units 1.91 against 1.76. A profile of reading 1,000 places through Cas shows where the rest goes: the engine's side of each call is now about 1.5% of the work; nearly all the rest is Cas's own runtime (its objects, tables and lookups in Luau), which belongs to the language, not the engine. Making that quicker is work for Cas itself, with the project lead.

**Step 3, collisions and the ready-made character (pull request 250).** A profile of 1,000 characters running and jumping showed a fifth of the time making and throwing away lists: every question of what blocks made its own lists of parts and blocks, and each move asked three such questions. Now a question can fill a list that's kept (`World::blocks_into`), the collider grid keeps its list of parts near, moves keep spare lists between them and filter them where they are, and whether one entity is another's family is walked up the packed links rather than the records. Making lists fell from about a fifth of the character work to about a fourteenth. Run three times each beside step 2, alternately: 1,000 characters 0.38 against 0.32 ms (16% quicker), 1,000 questions among 2,000 colliders crowded under one parent 3.05 against 2.79 ms, the rest the same within the noise. What's left is mostly the grid finding what's near (`Grid::candidates`).

**Step 4, opening and saving big levels, and making the grid (pull request 251).** A profile of saving and opening a level of 10,000 entities and 90,000 tiles: most of opening is reading the level file's text (TOML, spread thin, nothing to tune without changing the file's form), and the one cost of the engine's own was the tile map keeping each chunk's cells in an ordered tree, a walk for every tile read or painted, which collisions and drawing pay too. A chunk now keeps its cells as a short list while it has up to 32 (so a map of scattered cells stays small: a million cells one to a chunk is about ten megabytes, not a gigabyte) and as a full block of 256 cells, read straight by place, once it has more. Cells come out in exactly the order they did, so saved files don't change. Run three times each beside step 3, alternately: 1,000 units asking what blocks among 100,000 on a million-cell map 0.63 against 0.46 ms (27% quicker), opening the big level 104 to 114 against 97 to 110 ms, saving it 23 to 28 against 21 to 23 ms. Making the grid of 100,000 is the same: a cell keeping its first few things in place, so most cells need no memory of their own, measured no different and was left out. Tests: painting and emptying 3,000 cells at random in 40 maps, chunks filling up and emptying again, agrees with a plain ordered list in every read, the count, the order and saved-and-read-again. Making opening much quicker would mean a level file written more compactly than TOML: a change of file form, left for when levels grow big enough to need it.

**Step 5, particles, animation posing and painting tile maps (pull request 252).** Timed first: 10,000 particles stepped and drawn 0.10 ms a tick, a million-cell tile map drawn 0.12 ms a frame, 1,000 path followers 0.19 ms, the boxes of 1,000 aiming soldiers 0.08 ms: all small already, and left as they are. Posing 1,000 walking soldiers was 2.2 ms a frame, and a profile showed a quarter of it hashing bone names: each frame copied every bone's name into a new table, hashed them with the default (slow, attack-proof) hasher, and found each bone's parent by comparing names. Posing now works on bones by their place in the list: each parent found once a pose, turns a plain list of one number a bone, a clip writing its turns straight into it, reaching arms working by place too. The by-name way (`Skeleton::pose`) stays, as a thin layer over it. Run three times each beside step 4, alternately: posing 1,000 soldiers 2.29 against 1.31 ms (43% quicker). A random test poses 60 random skeletons (bones in any order, a missing parent, arms reaching, clips naming bones that don't exist, turns from code) at five moments each both ways and finds the very same pose, to the last bit.

**Step 6, memory per entity (pull request 253).** An entity's record had room for every part an entity can have, 1,104 bytes, most of it for parts most entities never have. The seven largest of those (skeleton 152 bytes, tile map 112, character 104, path following 64, text 48, projectile 48, camera 40) are now kept apart, each in a box of its own only when the entity has one, eight bytes when it doesn't. Parts nearly every entity has, the look and the collider, stay in the record. The record is now 592 bytes, and a test keeps it under 640. Run beside step 5, alternately: an undo step in a big world 0.93 against 0.62 ms, making the grid of 100,000 26 to 30 against 21 to 23 ms, opening a big level 101 to 103 against 88 to 98 ms, the engine's tick in the transform study the same or a little quicker. One thing came out slower: walking every one of 100,000 records from start to end, which the engine's own tick never does (it keeps lists of entities by kind and their places packed), is 10 to 20% slower here, most likely because the two parts such a walk reads now lie in different parts of the record; code that walks every entity each tick should ask for the kind it wants instead. It takes up to about 10 seconds, shows each time as it's done, and Copy results puts them on the clipboard. This machine has no GPU, so its drawing times (with a software stand-in: 69 and 322 ms a frame) say nothing about a real one. This machine's very large cache hides some of what the packed lists do, so a home computer is the better test of them.

### End of Milestone 3, dialogue (2026-12-16)

Milestone 3's new work, timed beside the rest at the end of the milestone. Every earlier case is the same within the noise.

| What | Time | Budget |
| --- | --- | --- |
| Reading a conversation of 10,000 nodes | 63 ms | 150 ms |
| Its problems, as Problems and its page find them | 5.8 ms (322 ms before the fix below) | 20 ms |
| Its graph's nodes, as its page makes them each frame | 15 ms | 40 ms |
| Its game code, as the check writes it | 8.7 ms | 40 ms |
| Laying out the dialogue box with 32 choices, a frame | under 0.01 ms | 0.5 ms |

**Found and fixed:** the Conversation page's problems, its graph's nodes and Arrange looked each link's node up by reading the list from the start, so a big conversation cost the square of its size: 322 ms for 10,000 nodes. Each now builds a table of the nodes by ID once and looks them up there: 5.8 ms. Every conversation a game is likely to have (a few hundred nodes at most) is now well under a millisecond on its page.

**Still to watch:** the page makes its graph's nodes again every frame, about 1.5 microseconds a node: nothing for a conversation of a few hundred nodes, 15 ms for 10,000. Keeping them between frames until something changes is the fix, when a game needs conversations that big.

### Cas 0.32 (2026-12-12)

The engine moved from Cas 0.26 to 0.32, whose last three versions run game code faster while doing exactly the same. Run three times each beside the engine on 0.26, alternately:

| Case | Cas 0.26 | Cas 0.32 |
| --- | --- | --- |
| A module on each of 1,000 units moving it, a tick | 1.93 to 2.13 ms | 1.27 to 1.30 ms |
| One module moving all 1,000 units, a tick | 1.36 to 1.39 ms | 1.10 to 1.12 ms |
| Cas modules moving 1,000 units, a tick | 3.29 to 3.76 ms | 2.40 to 2.50 ms |
| Cas arithmetic alone, 1,000 times round a loop | 0.04 ms | 0.03 ms |

What game code asks of the engine (what blocks under 1,000 units, 0.45 ms; moving 1,000 units, 0.31 ms) is the same: there the time is the engine's own, not Cas's.

### After the core review (2026-12-22)

Run at pull request 420 and again after pull requests 421 to 429, in turn on the same machine (the quickest runs; the machine was about half as fast as on earlier days, so only the two columns compare). Nothing got slower.

| What | Before | After |
| --- | --- | --- |
| Drawing a view of 100,000 units, a frame | 1.50 ms | **0.01 ms** |
| 1,000 of the 100,000 moving, the grid kept current and the view drawn, a frame | 3.32 ms | **0.46 ms** |
| 500 bullets flying, a tick | 0.08 ms | 0.07 ms |
| 1,000 ready-made characters running and jumping, a tick | 0.69 ms | 0.71 ms |
| What's inside each of 1,000 zones, a tick | 1.52 ms | 1.52 ms |
| Cas modules moving 1,000 units, a tick | 5.01 ms | 4.91 ms |

The first two are the time found and written down at the end of Milestone 1: every frame walked every entity to look for parallax layers and for new pictures, clips and skeletons.

**Where the times couldn't say, instructions were counted** (`valgrind --tool=callgrind`), which gives the same answer every run. Characters run 0.8% more, a wide box over solid ground 0.1% fewer. Bullets ran 22% more after their fix for what walks onto them; a bullet now asks the colliders once for its whole stretch, and they run 6% fewer than before the review.

### After the core review's part two (2026-12-23)

Run at pull request 431 and again after 432 and 433, eight times each in turn on the same machine. Nothing got slower: the middle times match, and the cases whose times differed run the same instructions to within 0.2%. Two new cases:

| What | Time |
| --- | --- |
| Looking for effects among 100,000 entities, a tick | under 0.01 ms (every entity was walked before, about 2 ms) |
| Saving a level of 10,000 entities and 90,000 tiles, sure that it opens again | 54 ms, where writing it alone is 45 ms |

The second is new work, once a save: a level or saved game that couldn't be opened again is refused instead of replacing one that could.

### The transform study (2026-12-11)

The project lead's idea, tested: a tree where moving a node moves its branch, so only what changed is worked out again; with three other ways of not redoing work, timed against today's. Asked for: a way 100 times faster than today's. In `crates/game/src/transform_study.rs` (test-only):

(Its code was taken out once the engine had the way it chose; it's in git, `crates/game/src/transform_study.rs`, up to pull request 426.)

**What a tick does:** move what moves, then ask what's in the camera's view, as the editor asks each frame. Every method's answer is checked against today's, entity for entity, for 90 ticks (`every_method_sees_what_today_sees`). **Today's way:** a moved entity is marked; asking what's in view first places every marked entity and all its children in the grid again, each one's place worked out by walking up to its root (a sine and cosine at every step), and its box by turning four corners.

| Method | 1,000 units moving on their own (+10,000 still) | 50 groups of 100 moving as one (+10,000 still) | 100 chains 8 long, a link turning (+10,000 still) | All of it, mostly still (+50,000 still) |
| --- | --- | --- | --- | --- |
| Today | 0.69 ms | 1.16 ms | 0.16 ms | 2.75 ms |
| 1. The tree with dirty flags | 1.5× | 1.4× | 1.6× | 1.8× |
| 2. Worked out only when read | 1.4× | 1.3× | 0.9× | 1.6× |
| 3. The tree laid flat (parents before children), places as matrices | 1.8× | 1.7× | 1.9× | 2.1× |
| 4. One box per branch, a plain grid, parts worked out only when seen | 28× | 336× | 33× | 72× |
| **5. Method 4 in one pass, each branch's cells' edges kept** | **104×** | **442×** | **48×** | **162×** |

(Each number is the middle tick of 200; today's times move by about 15% between runs.)

**Why the first three barely help:** they all make working out places cheaper, but that was never the cost. Splitting a tick of the mixed level with method 3: working out places 0.022 ms, placing in the grid **1.22 ms**, asking what's in view 0.036 ms. The grid removed and added every moved entity (and every part of every moved group) in a table each tick, even when it hadn't left its cell. Sleeping (skipping what doesn't move) is already what today does: still things cost nothing per tick.

**What method 5 does differently:**
1. **The grid holds branches, not entities.** A top-level entity and everything under it is one entry, with a box round the furthest any part could reach in any turn (the skeleton trick from Milestone 1's review). A group of 100 moving is one entry moving, not 101.
2. **Parts are worked out only when their branch is in view,** then checked one by one, so the answer is exact.
3. **A move is one pass:** the root's place changes, and four comparisons against its cells' edges say whether it left them. Only then is the grid touched. Sliding needs no sines at all; places are matrices, so combining them needs none either.
4. **Plain lists** for the grid's cells, and no sorting of what's found (what's seen is drawn by depth anyway).

**Why chains stop at 48×:** today's chain case is already small (0.16 ms), so 100× means 1.6 µs a tick, and two costs are left that every method pays: answering what's in view (about 2 µs: 111 things are seen, each checked) and working out the 100 links' turns (1 to 2 µs, a sine and cosine each). Reaching 100× there means not answering the view's question again when nothing in it changed: sleeping applied to the camera. That's the next method to try, if wanted; the study stopped at its agreed limit (three rounds).

**What it would take in the engine (not done; a choice for the project lead):** the world kept in branch order; the grids of what's seen and of colliders holding branches; game code reading a part's place worked out on asking. Two things to design carefully: a branch's reach must be measured again when a part's offset or size changes (cheap, its branch only), and a branch spread far and wide (a parent holding a whole level's things) must break into smaller entries, or every look at it works out everything under it. It's a change to the core the whole engine stands on: worth it for the strategy games' 1,000 units and for big worlds, and best made before more is built on today's way.

## The fix list's speed check (2026-12-17)

After the fix list (pull requests 283 to 313: templates, settings, the top of the editor, effects, the views' clicks and drags, lists alike, and Cas 0.38.1), the whole check was run on three builds in turn, three rounds each: before the fix list (after pull request 282), after it on Cas 0.36, and after it on Cas 0.38.1. Every case is inside its budget in all three except one, which was over in the oldest build as well (below).

This machine's timings swing by up to half from one run to the next, the same code included, so the cases that looked slower were run six more times each, the builds taking turns. Their fastest runs match:

| Case | Before the fix list | After, Cas 0.36 | After, Cas 0.38.1 |
| --- | --- | --- | --- |
| A module on each of 1,000 units moving it, a tick (fastest of six) | 1.37 ms | 1.42 ms | 1.44 ms |
| One module moving all 1,000 units, a tick (fastest of six) | 1.17 ms | 1.21 ms | 1.16 ms |
| 500 bullets flying in an empty level, a tick (fastest of six) | 0.05 ms | 0.05 ms | 0.05 ms |
| 500 bullets among 100,000 other entities, a tick (fastest of six) | 0.05 ms | 0.05 ms | 0.05 ms |
| Drawing a view of 100,000 units through the grid, a frame (middle of three) | 0.49 ms | 0.51 ms | 0.50 ms |
| Posing 1,000 walking soldiers, a frame (middle of three) | 2.97 ms | 2.50 ms | 2.25 ms |
| Saving a level of 10,000 entities and 90,000 tiles (middle of three) | 41 ms | 41 ms | 40 ms |

The fix list changed the game crate only for effects' seeds and the gamepad's dead zone, so the engine's own speed is where it was; Cas 0.38.1 runs the game code as fast as 0.36.

Two of the editor's own costs a frame were cut on the way: a collider's layer label copied the project's layer names for every label drawn (now read in place), and the document tabs worked out the level tabs' looks once for each tab (now once a frame).

**Over budget, as before:** a conversation of 10,000 nodes' graph nodes, as its page makes them each frame, took 33 to 54 ms against a budget of 40 ms in every build, the oldest included (15 ms when it was first measured, on a quieter machine). A conversation that size is far beyond any game's; it's noted here to look at if big conversations ever feel slow.

## The speed overhaul (2026-12-19)

The whole engine timed where a game is played: the editor itself, frame after frame, laid out and drawn (on a software GPU here), on the samples and on the platformer crowded with 1,000 more slimes, each with its code, collider and zone (`scale_the_editor_playing_the_samples`). Where the time went was then measured instruction by instruction. About half of a crowded frame is the slimes' Cas code, Cas's own; drawing on this machine's software GPU is most of the rest, which a real graphics card takes off the processor. What the engine itself spent was cut:

- **Problems no longer walks the level twice a second while the game plays.** The level being made waits in Stop's copy, so its problems can't change; only the code is looked at, and the rest when it changes. This was a hitch every half second, longer the bigger the level.
- **Zones** bring the grid of colliders up to date once a tick for them all, not once a zone; look only at box colliders, the only thing a zone holds; and put what's inside in order once at the end, not as each is found.
- **Tile maps** work out how each kind of tile looks (its picture, its part, its frame) once a frame, not for every cell drawn.
- **A file's ID is kept in place** (sixteen letters, not a separate string), so finding a sprite's picture makes nothing new; the maps of pictures, clips and skeletons by ID use a quicker hash.
- **The sprites seen are put in drawing order once:** the outlines kept for clicking and the renderer's own ordering then find them already in order.
- **The walk for pictures not loaded yet** passes over a picture the same as the last without looking it up.

| Case | Before | After |
| --- | --- | --- |
| What's inside each of 1,000 zones, a tick | 1.71 ms | 0.97 ms |
| The editor on the crowded platformer, a frame | 2.10 to 2.13 ms | 1.72 to 1.82 ms |
| The editor playing the crowded platformer, a frame (software GPU) | 6.24 to 6.50 ms | 5.73 to 6.33 ms |
| The editor playing the town or the platformer, a frame | 1.30 to 1.65 ms | 1.20 to 1.36 ms |
| Drawing a 1,000 × 1,000 tile map, its chunks in view, a frame | 0.17 ms | 0.13 ms |

The rest of the scale check is where it was (within this machine's swing). What's left in a crowded frame, largest first: the Cas runtime's care for each module's `update` (item 10 below), the software GPU, the editor's own panels beside the game (Properties showing a module's live fields, the Level list), and each zone's look at the grid.

## Tile maps merged (2026-12-19)

- **A huge map's view:** the pieces of the map in view are found by where they are, not by looking at every piece: a 1,000 × 1,000 map's view went from 0.13 ms a frame to 0.09 ms, the same as a 300 × 300 map's. (Item 1 below, done.)
- **Whole solid cells side by side in a row collide as one box:** a box 240 units across over solid ground 20 cells deep meets 5 boxes where it met 1,205 cells, in about the same time (0.05 ms), so whatever moves against them looks at far fewer.

## What already fits

- **The game moves in fixed ticks** (60 a second), apart from how fast frames are drawn. Needed for co-op: every machine steps the same.
- **Input goes through named actions,** not keys. Over a network, players send actions.
- **Entities are known by a slot and a generation,** so an ID never points at the wrong thing after one is removed, and IDs can be sent between machines.
- **Tile maps are kept in 16 × 16 chunks,** shared until changed: an undo step on a big map costs only the chunks it touched, and only the chunks in the camera's view are drawn (step 26).
- **The Library reads the project's folder on its own thread,** and Problems checks a file only when it changes.
- **Drawing 1,000 units** takes a fifth of a millisecond, and only those the camera sees are drawn (step 27): a hundredth of a millisecond for a view of 100,000.
- **A grid of what's where** (step 27), kept current with each entity changed, finds what's in a box by looking only at the cells there. Colliders are found through a grid of their own: 1,000 units asking what blocks under them take under 1.5 ms a tick.
- **Game code moving 1,000 units** through the bridge takes under a millisecond a tick.
- **Game code is the same every run:** it moves in ticks, gets its random numbers from a seed, and can't read the computer's clock.

## What will need work

None of these hold up making a game today. Each says when it's likely to matter; it's fixed then, when a game needs it, not before.

1. **Every tile cell was turned into a sprite every frame, on screen or not.** *Done with step 26:* only the chunks in the camera's view are drawn (view culling), 0.06 ms for a 300 × 300 map where it took 10.5. Since 2026-12-19 the chunks in view are found by where they are, not by looking at each. *When maps are kept in pieces on disk (rooms, after Firefight):* the chunks are found by where the view is instead.
2. **Everything was sorted and sent to the graphics card every frame.** *Done with steps 26 and 27:* only what's in view is sorted and sent, tiles first, then entities through the grid of what's where.
3. **The thing under the mouse is found by trying every entity drawn.** Since step 27 that's only what's in view, so it's fine. *With rays (step 30):* picking asks the grid of what's where at the mouse.
4. **The Level list is drawn whole every frame.** *Before levels hold thousands of entities:* only the rows in view.
5. **A level is one file, read and written whole.** Opening 10,000 entities and 90,000 tiles takes a tenth of a second, fine for a level, not for an open world. *With rooms (after Firefight):* a big world is saved as chunks, loaded around the player.
6. **Play copies the whole world.** 1.4 ms for 10,000 entities, once, when Play is pressed: fine.
7. **Some undo steps compare the whole world** rather than naming what changed. 0.35 ms at 10,000: fine; steps from big tools should name their slots, as painting does.
8. **Same inputs, same game:**
   - the level file numbers entities through an unordered map; the written file comes out the same, but game code mustn't come to depend on such orders;
   - game code gets its random numbers from the engine, seeded, and has no way to read the computer's clock (done with the bridge, step 23);
   - Luau's tables of mixed keys can be walked in any order. *With the Cas language (step 24):* game code mustn't come to depend on it.
9. **1,000 units moving and fighting** can't be measured whole yet: there's no moving against colliders or path-finding. Game code reading and moving 1,000 units through the bridge is in the scale check (step 23), and 1,000 units asking what blocks under them (step 27); the rest is *added* as each arrives (steps 28, 42). A tile map whose collider is its cells is placed again in the colliders' grid each time it's painted, looking at each of its chunks (about 4,000 for a million cells): fine for painting now and then; *if a game paints a huge map every tick*, the map keeps its bounds as it's painted.
10. **Cas game code costs about 4 µs a module a tick:** 1,000 units moving take about 4 ms of a tick's 16.7 ms, where plain Luau takes 0.3 ms. Most of it is Cas's own care for each module's `update` (catching a problem so the rest carry on, code that waits), the rest reaching the entity through the engine's calls. Fine for the games on the "done" list; *when a game has hundreds of units* (the strategy target), Cas's runtime gets a faster path for an `update` that can't wait or fail partway, and entities' parts are read once a tick instead of at every use.
11. **The editor still walks the whole level each frame to find which pictures and clips files its looks need** (`load_pictures`, `load_clips`), though it draws only what's in view. Fine at today's thousands. *Since 2026-12-10* the walk only copies out the names of pictures and files not loaded yet, instead of every entity's: a frame with 100,000 entities and nothing new spends about 1.8 ms looking at their looks, where it spent 9.8 ms. *Before levels hold tens of thousands of entities:* the pictures a level needs are kept as entities change, from the same marks the grid uses.

### The scale study (2026-12-10)

Where the time goes at big sizes, measured to choose how Cascade grows (the cases named `scale_study_*`). Each case now has a budget, a margin over what it measured: it fails if it goes over, so a slower change is caught, and the budget comes down as fixes land.

| What | Time | Budget |
| --- | --- | --- |
| An entity's record | 840 bytes | |
| Walking 100,000 entities, reading each one's place | 0.45 to 0.75 ms | 1.5 ms |
| The same places in one packed list | 0.05 ms | 0.2 ms |
| Walking 100,000 entities to find the projectiles | 0.6 to 1.0 ms | 1.5 ms |
| 500 bullets flying in an empty level, a tick | 0.06 ms | 0.2 ms |
| 500 bullets flying among 100,000 other entities, a tick | 0.7 to 1.2 ms; 0.07 ms with lists per kind | 0.3 ms |
| Making 20 bullets with a child each and removing 20, a tick | 0.01 ms | 0.1 ms |
| A module on each of 1,000 units moving it, a tick | 2.6 ms; 1.6 ms after the fixes below | 3 ms |
| One module moving all 1,000 units, a tick | 2.0 ms; 1.2 ms after the fixes below | 2.5 ms |
| 1,000 modules that only listen, a tick | under 0.01 ms | 0.1 ms |
| A tick with no game code, in a level of 100,000 | 2.3 to 3.8 ms; under 0.01 ms with lists per kind | 0.3 ms |
| The same, in a level of 1,000 | under 0.01 ms | 0.1 ms |
| Cas arithmetic, 1,000 times round a loop | 0.05 ms | 0.3 ms |
| Finding 1,000 tagged units | 0.35 ms | 1 ms |
| Finding 1,000 tagged units in a level of 100,000 | 0.98 ms; 0.3 ms with lists per tag | 1 ms |
| 100 units each asking for the nearest of 1,000 tagged, in a level of 100,000 | 77 ms; 1.7 ms with lists per tag | 5 ms |
| Reading 1,000 units' places | 1.2 ms; 1.03 ms with Cas 0.25.2; 0.64 ms after the fixes below | 1.5 ms |
| Reading and setting 1,000 units' places | 2.0 ms; 1.85 ms with Cas 0.25.2; 1.3 ms after the fixes below | 2.5 ms |

What it found: game code's arithmetic is cheap, but each read or set of an entity's part costs about 1 µs crossing into the engine; and the engine's own steps (clips' events, projectiles, zones) look at every entity every tick, which shows only in big levels. Luau's native code compiler, tried on the same cases, made no measurable difference. Next: a cheaper crossing, then a list per kind of part for the engine's steps.

**Lists per kind of part (2026-12-10):** the engine's own steps (clips' events, zones, projectiles, cameras) now look only at the entities with their part, through lists kept current as entities change (`crates/game/src/kinds.rs`). A tick with nothing to do costs the same in a level of 100,000 entities as in one of 1,000, and 500 bullets fly in 0.07 ms among 100,000 others.

**A cheaper crossing (2026-12-10):** each read of an entity's place made a vector through Cas's checked helper, which built two small lists just to check two numbers. Cas 0.25.2 lets ordinary numbers straight through, which made reading 1,000 places about 15% faster (1.2 to 1.03 ms). What's left of a read is inside Cas's stand-ins: asking whether the entity is still there and finding the field cost about 0.35 µs each time, more than the engine's own call (0.05 µs). Making those cheaper is a change to Cas's runtime, the next step for game code at large sizes.

**The guard against endless code, on demand (2026-12-10):** Luau's hook that stops a tick running past its second was asked at every call and loop round, a quarter of game code's whole cost, found by a profile of 1,000 Cas modules. A watchdog thread now puts the hook in only when a tick runs late. Cas modules moving 1,000 units went from 4.0 to 3.1 ms a tick; one module moving 1,000 units from 1.8 to 1.4 ms; reading 1,000 places from 1.0 to 0.72 ms.

**Reads that only read, and lists per tag (2026-12-10):** reading an entity from game code used the same path as changing it, so it marked the entity changed and the engine rebuilt its grids for it as if it had moved; reads now only read. Game code's `World.tagged` walked the whole level to find the tagged entities: it now asks a list per tag, kept current like the lists per kind (a move leaves the tag lists alone). Finding 1,000 tagged units in a level of 100,000 went from 0.98 to 0.3 ms a tick, the same as in a level of 1,000.

**Cas 0.25.3 (2026-12-10):** vector sums (`+`, `-`, `*`) make their answer in one step instead of through three helpers, Cas's vector maker for hosts checks its numbers in one line, and a stand-in looks for a field before anything else. Reading and setting 1,000 places went from about 1.43 to 1.3 ms a tick. After all the fixes of the study, a module on each of 1,000 units moving it costs 1.6 ms a tick (from 2.6), and one module moving them all 1.2 ms (from 2.0). What's left of a read is mostly making the vector itself (about 0.16 µs) and Cas's checks that a value isn't nothing: cutting those further means changing how Cas keeps vectors, a bigger change to its runtime.

**Near things by their tag's list (2026-12-10):** game code's `World.within` and `World.nearest` walked the whole level on every call. They now look only at the entities with the tag asked for, through the same lists per tag. 100 units each asking for the nearest of 1,000 tagged units, in a level of 100,000, went from 77 ms to 1.7 ms a tick. Each call still looks at every entity with the tag: *when a game has thousands of units each asking*, the tag's entities get a grid of their own, so a call looks only near the place asked about.

### Sprite sheets and tile maps from sheets (2026-12-19)

The whole check, run before the day's work (just after pull request 381) and after it (pull request 391), on the same machine. Every case stayed within the run-to-run noise of this two-core machine; the main ones:

| What | Before | After |
| --- | --- | --- |
| The editor on the crowded platformer sample, a frame | 1.78 ms | 1.84 ms |
| The editor playing the crowded platformer sample, a frame | 5.80 ms | 5.57 ms |
| Drawing a 300 × 300 tile map, a frame, its chunks in view | 0.09 ms | 0.09 ms |
| Drawing a view of 100,000 units, a frame, through the grid | 0.82 ms | 0.70 ms |
| Saving a level of 10,000 entities and 90,000 tiles | 24.08 ms | 24.83 ms |
| Opening it | 94.43 ms | 94.59 ms |
| Copying the world, as Play does (10,000 entities) | 1.89 ms | 2.03 ms |
| An entity's record | 632 bytes | 648 bytes |

An entity's record grew by 16 bytes for a sprite's cut (the part of its picture it shows, kept small: pictures are at most 8,192 pixels a side).

New cases:

| What | Time |
| --- | --- |
| Painting 10,000 houses of 3 × 3 cells on a 300 × 300 map | 16.93 ms |
| Drawing that map, a frame, its chunks in view | 0.09 ms |
| A sprite sheet of 4,096 pieces: its page and its Sheet tab, a frame (a test, in a release build) | under 50 ms |
| A 2,048 × 2,048 sheet checked for stray pixels and overlaps (only when its pieces change) | under 1.5 s |

What keeps it fast: a sprite draws only its cut part of a picture loaded once and shared; an Asset is drawn once, from its first cell; the Sheet tab draws only its rows in view; a sheet's checks run only when its pieces or picture change, never every frame.

### The toolbox (2026-12-23)

The whole check, run on the code before the toolbox (just after pull request 436) and after it (pull request 441), turn about on the same machine. Every case stayed within its run-to-run noise; the two the toolbox could have touched:

| What | Before | After |
| --- | --- | --- |
| The editor on the crowded platformer sample, a frame (the middle of four) | 2.74 ms | 2.60 ms |
| The editor playing the crowded platformer sample, a frame | 5.29 ms | 5.78 ms |
| An entity's record | 648 bytes | 664 bytes |

An entity's record grew by 16 bytes for the palette its look is drawn in. A picture in a palette is recoloured once and drawn like any other, so a level with no palettes pays nothing, and one with some pays for a second copy of the picture on the graphics card.

### The farm's size (2026-12-23)

New cases, for a long farming game: a farm of 80 by 65 cells, every one tilled, watered and planted, and a town of 100 by 80 cells with walls to go round. In a release build, on the same two-core machine:

| What | Time | Goal |
| --- | --- | --- |
| The big farm by day, a tick | 0.11 ms | 2 ms |
| The night: 5,200 cells grown and dried by game code, and the morning saved, in one tick | 46 ms | 100 ms |
| Leaving the farm for the town | 19 ms | 100 ms |
| Coming back to it | 73 ms | 100 ms |
| Saving the game | 20 ms | 100 ms |
| Its size | 1.2 MB | 5 MB |
| Loading it | 65 ms | 250 ms |
| Listing 366 saved games | 1 ms | 10 ms |
| 40 villagers walking, a tick | 0.05 ms | 1 ms |
| 40 villagers setting off right across the town in one tick | 210 ms before, 68 to 86 ms after | 100 ms |

A save doesn't grow with the years, only with what's in the levels: the farm's size is what costs.

What was slow was finding ways: each villager looked at every cell for themselves, and copied the whole tile map first. Now what one finds out about a cell holds for the next to set off, until something that could be in the way changes, and no map is copied. The case is the worst there is, each way going round three walls right across the town; a villager's usual way costs a small part of its 2 ms. The night, doors and saves are one longer frame each, at moments a game covers with a dark screen.

### Milestone 5's end (2026-12-23)

The whole check, run on the code before Milestone 5 (just after pull request 443) and after it (pull request 464), turn about on the same machine, the better of two runs. Every case but one stayed within its run-to-run noise; the main ones, and the one that didn't:

| What | Before | After |
| --- | --- | --- |
| The editor on the crowded platformer sample, a frame | 2.56 ms | 1.84 ms |
| The editor playing the crowded platformer sample, a frame | 6.73 ms | 5.60 ms |
| Drawing a 300 × 300 tile map, a frame, its chunks in view | 0.10 ms | 0.10 ms |
| Saving a level of 10,000 entities and 90,000 tiles | 25.1 ms | 26.6 ms |
| Opening it | 96.8 ms | 106.8 ms |
| 10,000 particles stepped and drawn, a tick | 0.11 ms | 0.21 ms |

A particle now has a place to start in, a sway and a length, which costs about a hundred-thousandth of a millisecond each, used or not. Its goal stays 1 ms for 10,000.

Lights: 40 of them shining through a cave of loose rocks take 2.3 ms a frame, measured as they were built.

### Milestone 6's end (2026-12-23)

| What | Before | After | Goal |
| --- | --- | --- | --- |
| 1,000 entities each with a small flow, a tick (0.28 ms with the same code written by hand) | | 0.35 ms | 0.5 ms |
| The same while its page watches it | | 1.02 ms | 2 ms |
| A flow's page of 1,000 nodes, a frame | 56 ms | 4.6 ms | 8 ms |
| A change to that page | 54 ms | 10.5 ms | 16 ms |

The page was slow because every slot looked through every line, and every node was laid out again each frame. Now a page's lines are looked through once, and only nodes that changed are laid out.

### Milestone 7's end (2026-12-25)

The whole check, run on the code before the sound suite (pull request 477) and after it (pull request 482), eight rounds of each turn about on the same machine, the best of each. Every case is inside its budget, and none is slower than before by more than its run-to-run noise. The new ones:

| What | Time | Goal |
| --- | --- | --- |
| 64 sounds playing at once, mixed for one frame, on the sound card's own thread | 1.22 ms | 1.5 ms |
| 1,000 sounds placed in a level and 1,000 walkers taking two steps a second, a tick | 0.02 ms | 0.2 ms |

A three-minute song used to be read whole before it played: over half a second, and 69 MB. Now only its length is looked at (1.4 ms for an Ogg, less for a WAV), and it's read as it plays.

### Milestone 8's end (2026-12-25)

The whole check, run on the code before game feel (pull request 482) and after it, eight rounds of each turn about on the same machine, the best of each. Every case is inside its budget, and the engine's own work is no slower. The new ones:

| What | Time | Goal |
| --- | --- | --- |
| 2,000 particles falling, a tick | 0.04 ms | 0.6 ms |
| 2,000 particles landing among 10,000 colliders, with trails, a tick | 0.53 ms | 3 ms |
| 100 trails noted and drawn among 1,000 sprites in view, a frame | 0.07 ms | 1 ms |

The check found one thing game feel had made slower without being asked for: a ribbon's corners made every sprite a third bigger, and drawing a tile map took half as long again (0.11 ms became 0.18). They now sit in numbers a ribbon has no other use for, and it's 0.11 ms again.

Playing the town sample took 0.4 ms a frame more on this machine. Counted instruction by instruction, the engine does the same work as before (1,089 million against 1,104 million); the rest is the graphics card, which here is a program sharing the processor.

### Milestone 9's end (2026-12-25)

The whole check, run on the code before this milestone (pull request 496) and after it (pull request 506), eight rounds of each turn about on the same machine, the best of each. Every case is inside its budget, and none differs by more than its run-to-run noise: drawing a tile map, whose shader now keeps sharp pictures sharp at their own size, takes the same 0.12 ms. The new ones:

| What | Time | Goal |
| --- | --- | --- |
| 2,000 things drawn between ticks, a frame | 0.04 ms | 0.3 ms |
| Exporting a project of 1,500 pictures and 24 minutes of music, on two cores | 8 s | |
| Again, with nothing changed | 8 s | |
| Starting that game, to its first frame | 0.5 s | |

**Windows without a graphics card.** The samples are now started on a real Windows computer with every change, and that computer has no graphics card, so Compatibility draws them with its four processors. The first time, a frame took 180 ms. Almost all of it was one thing: that software reads a picture through a sampler several times slower than it does all the rest, and the game's picture went into its window the way the interface draws, over a background nobody saw. Now the picture is copied straight in, only the bars round it are filled, and without a card the pixels of pictures are read directly. What's drawn is the same to the pixel.

| A frame of | Before | After |
| --- | --- | --- |
| The platformer sample | 182 ms | 8.6 ms |
| The town sample | 175 ms | 9.7 ms |
| The farm sample, with words and panels on the screen | not measured | 15 to 16.5 ms |

A graphics card gains from the first two as well: the window is filled once a frame where it was filled twice.

### The physics (2026-12-26)

Bodies, joints, areas and all the rest of the physics, each as a whole tick of the game: the bodies told what changed, the physics itself, and everything's place written back. Run with:

```
cargo test --release -p game physics_scale -- --ignored --nocapture --test-threads 1
cargo test --release -p app scale_200_tufts -- --ignored --nocapture
```

| What | Time | Goal |
| --- | --- | --- |
| 1,000 crates awake in a heap, a tick | 2.05 ms | 3 ms |
| 10,000 crates asleep, a tick | 0.002 ms | 0.1 ms |
| The same, a tuft of grass among them, a frame | 0.003 ms | 0.1 ms |
| The same, with a hero walking among them | 0.006 ms | 0.2 ms |
| The same, with one held still by code | 0.003 ms | 0.1 ms |
| 1,000 characters walking among 100 crates and 100 areas, a tick | 5.07 ms | 12 ms |
| 500 crates in 200 areas, a tick | 1.19 ms | 2.5 ms |
| 1,000 crates landing, with code on each that hears nothing, a tick | 2.65 ms | 4 ms |
| A body whose 500 children all move, a tick | 1.03 ms | 3 ms |
| A tile dug each tick from 100,000, with 2,000 crates lying on them | 0.83 ms | 2.5 ms |
| A blast that breaks 60 tiles of 100,000 | 3.22 ms | 6 ms |
| 100 lines 30 units long through 1,000 crates | 2.75 ms | 6 ms |
| A line 250 units long through a tile map of 100,000 | 0.16 ms | 0.5 ms |
| 50 things made and taken away among 5,000, a tick | 0.18 ms | 1 ms |
| Asking 500 of 1,000 crates what they touch and how hard | 0.90 ms | 1 ms |
| 25 chains of 20 links swinging, a tick | 0.79 ms | 1 ms |
| 300 crates afloat, a tick | 0.31 ms | 1 ms |
| 20 people falling limp, a tick | 0.41 ms | 1.5 ms |
| Something shattered into 12 bits | 0.03 ms | 0.5 ms |
| 480 bits lying about, a tick | 1.25 ms | 2.5 ms |
| 200 tufts of grass, 1,400 blades, a frame | 0.53 ms | 1 ms |
| The same, 1,000 things going past them | 0.89 ms | 2 ms |
| 20 pools rippling, 1,000 things going past | 0.09 ms | 0.5 ms |
| A level opened with 10,000 bodies lying on tiles, its first tick | 111 ms | 250 ms |
| Those 10,000 coming to rest, all of the second after it | 237 ms | 750 ms |
| Those 10,000, all awake, held still with the game, a tick | 2.55 ms | 5 ms |
| A saved game going on with 5,000 asleep, its first tick | 20.7 ms | 60 ms |
| 2,000 awake bodies taken away in one tick | 6.02 ms | 10 ms |
| 300 of 1,000 crates put to rest by code | 0.09 ms | 0.5 ms |
| A blast that breaks some 300 tiles | 1.73 ms | 5 ms |
| A tick after it | 1.41 ms | 3 ms |
| 100 people falling limp, a tick | 2.43 ms | 5 ms |
| The same, once they lie still | 0.015 ms | 0.1 ms |
| 2,000 joints asleep, a tick | 0.001 ms | 0.05 ms |
| 4,000 bodies kept for looking back, once a second | 1.35 ms | 5 ms |
| 200 tufts and 20 pools made into sprites by the app, a frame | 0.66 ms | 2 ms |

The first run found three slow paths, each now gone: things made and taken away looked through every body (5.56 ms), asking what something touches looked through every touch there is (2.72 ms), and falling asleep did so once for each pile instead of once.

A second look, at the worst a level could ask, found more, each measured before and after:

| What | Before | After |
| --- | --- | --- |
| 1,000 characters among 100 crates and 100 areas: each looked at every area anew | 64.4 ms | 6.47 ms |
| 500 crates in 200 areas: each was measured against every one | 14.8 ms | 1.19 ms |
| A blast in a tile map of 100,000: every cell was measured | 20.5 ms | 3.22 ms |
| 500 children of one body moving: it was made anew for each | 15.1 ms | 1.03 ms |
| 100 slanted lines through 1,000 crates: everything in the box round the line was looked at | 14.0 ms | 2.75 ms |
| A line 250 units long through a tile map: the same, with its cells | 3.09 ms | 0.16 ms |
| 1,000 crates landing, code on each hearing nothing: each touch was sent all the same | 4.67 ms | 2.65 ms |
| A tile dug from a big map: the nine squares round it were traced again | 1.30 ms | 0.83 ms |
| One body held still among 10,000: all were looked at | 0.92 ms | 0.003 ms |
| 10,000 asleep: they were listed to see whether there were any | 0.03 ms | 0.002 ms |

A third look, at what the second left and at what's drawn:

| What | Before | After |
| --- | --- | --- |
| 100 limp people lying about: a hanging arm swung for fourteen seconds and kept all of them awake; now they sleep after four, and are left as they lie | 2.52 ms | 0.015 ms |
| 2,000 awake bodies taken away at once: each looked through every pair near each other | 24.9 ms | 6.02 ms |
| 300 crates put to rest by code: the same | 2.33 ms | 0.09 ms |
| 10,000 awake bodies in a game that's held: each was still measured and written back every tick | 11.0 ms | 2.55 ms |
| A saved game going on with 5,000 asleep, its first tick: the same as those put to rest | 91.3 ms | 20.7 ms |
| A blast that breaks some 300 tiles: each copied its map's list of squares, and broke into four bits however many broke | 10.1 ms | 1.73 ms |
| A tick after it: some 1,000 bits lay about, now 300 | 5.11 ms | 1.41 ms |
| 2,000 joints asleep: each was looked at every step | 0.48 ms | 0.001 ms |
| Grass in a level of 10,000 bodies asleep: every one was looked at each frame | 0.70 ms | 0.003 ms |
| 1,000 things going past 200 tufts: every point of every blade was held against each | 3.65 ms | 0.89 ms |

Not worth mending until a game asks: 1,000 characters cost about 4 ms more a tick once anything in the level has a body, as each stands among the bodies, spread over many small steps. A level opened with 10,000 loose things costs what 10,000 awake cost until they're at rest: a tenth of a second for what lies as it was put (1.9 seconds of slow ticks before), longer for what falls or leans against something first. Let a pile settle in the editor and keep it so, and it's opened asleep: then it costs next to nothing.

### A 3D level (2026-12-30)

A 3D level's own part of a tick, and what stalls a frame once. Run with:

```
cargo test --release -p game scale3 -- --ignored --nocapture --test-threads 1
```

| What | Before | After |
| --- | --- | --- |
| 1,000 crates awake in a heap, a tick | 4.9 ms | 4.8 ms |
| 5,000 things that stand still and one crate, a tick | 0.007 ms | 0.007 ms |
| 500 lifts moved by code, a tick | not measured | 1.1 ms |
| 100 characters standing among 1,000 crates, their own part of a tick | 2.6 ms | 1.2 ms |
| 100 models of 60 bones, their feet and heads, a tick | 2.1 ms | 2.0 ms |
| The same, each with a tail of 14 bones that sways | 37.0 ms | 12.6 ms |
| 50 people going limp at once | 61 ms | 6.9 ms |
| Those 50 falling, a tick of the physics | 23.8 ms | 18.6 ms |
| 1,000 awake crates taken away at once, the tick after | 56 ms | 2.3 ms |
| A model of 50,000 triangles shattered into 32 by a hit | 175 ms | 9 ms |
| Cutting how those 32 look, on one core (it's shared over all there are) | 1,409 ms | 250 ms |
| A picture of 2,048 dots each way made half as big | 36 ms | 20 ms, beside the editor |

These are of a build made quickly to work on. As it's shipped, the physics by itself is about twice as fast: 2.4 ms a tick for the 1,000 crates, 4.4 ms for 60 limp people of 11 limbs (4.9 before), 4.6 ms for 1,000 things afloat (5.3 before).

A second look, at what's drawn of a 3D level, at people lying limp and at long play. What's drawn is timed on the processor alone, before the graphics card, with:

```
cargo test --release -p app scale3 -- --ignored --nocapture --test-threads 1
cargo test --release -p render scale -- --ignored --nocapture --test-threads 1
```

| What | Before | After |
| --- | --- | --- |
| A frame of 5,000 things that stand still, the eye moving | 3.6 ms | 1.1 ms |
| A frame of 20,000 that do | 16.4 ms | 3.6 ms |
| A frame of 20,000 that all move | 20.8 ms | 11.4 ms |
| Noting where 20,000 are, a tick | 1.6 ms | 0.9 ms |
| Getting 20,000 things ready with 128 lamps, ten with shadows, one thing moving | 5.7 ms | 1.9 ms |
| A sea with waves, a frame | 1.8 ms | 0.7 ms |
| The same and eight lakes out of sight, a frame | 3.1 ms | 0.7 ms |
| Wide ground of 32 by 32 pieces dug, a frame and a tick | 1.8 and 1.6 ms | 1.8 and 1.5 ms |
| Telling the physics of that ground, once as a level begins | 571 ms | 264 ms on two cores |
| Code asking where five bones are of each of 100 models | 11.9 ms | 0.07 ms |
| 100 models with a sword in hand, a tick | 4.6 ms | 3.9 ms |
| 50 limp people of 19 limbs who lie still, a tick | 0.87 ms | 0.23 ms |
| One crate taken from 4,000 asleep, a tick | 0.60 ms | 0.27 ms |
| Twenty taken at once | 6.6 ms | 1.7 ms |

One thing that moves has only the lamps' pictures it's in drawn again, and a lamp out of sight keeps its own. All 50 limp people are asleep within ten seconds, lying apart or in a heap. Making and taking away 100,000 things, and going to 200 levels, takes no more memory at the end than soon after the start.
