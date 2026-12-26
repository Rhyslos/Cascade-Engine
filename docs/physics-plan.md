# Cascade's own physics: the plan

Bodies that fall, stack, roll, swing, float and break, worked out by an engine of Cascade's own. The project lead asked for it (2026-12-26) so games made with Cascade have a feel of their own. It's made from five studies of how such engines are built and go wrong, one of them with a working prototype, and changed after a sixth went over it looking for holes and found 51.

**The one system besides dialogue that isn't built small:** its complete version is its smallest (the project lead, 2026-12-26). Complete means everything a 2D game maker would expect of physics from the best tools there are, and the things those leave the maker to build by hand.

## What it must be

1. **Lively and quiet at once.** Things swing, bounce and topple with their energy kept, and piles come to rest and stay there.
2. **Weighted like the hero.** The ready-made character falls at 49 units a second each second, so the world's gravity is 50 as made. At a gentler one, crates would look like balloons beside him.
3. **The same every time, on every computer:** the same start, build and input give the same result to the last bit, in the physics and in the engine's own movement. What game code works out with its own maths is a later job.
4. **Nothing for games that don't use it.** On legacy movement, a level with no bodies runs exactly today's code. On full movement it does until someone walks in it: then lifts press on them, and touches are told, as among bodies.
5. **Explained in a game maker's words:** material, weight, grip, bounce. Nothing about iterations or stiffness is on screen.

## Today's movement is kept

Today's movement (`game/src/moving.rs`) stays as it is and is called **legacy movement**. A project setting chooses: `[game] movement = "legacy"` or `"full"`. A project that says nothing is on legacy, so every game made until now plays as it did. New projects start on full once the hero is at home among bodies (step 7).

Tests note where everything is after every tick in every sample's script and in 300 random worlds. They must stay the same to the last bit through all of this work. The numbers are noted again once, in step 1, when the engine's turning stops asking the computer for its sines (nothing moves by more than a thousandth of a unit), and never after that.

With legacy movement bodies still work, but characters may fall through them: it only knows upright boxes, and lets go of anything it's a hair inside. Problems says so, and offers the switch.

**If ours isn't good enough,** an existing library takes its place behind the same front door (below). The ground outlines, the hero's mover, the cards, the Cas calls and the tests stay.

## The shape of it

| Part | What it does |
| --- | --- |
| `crates/physics` | The simulation. Knows nothing of entities, levels or Cas. Stands alone so it can be tested alone. |
| `game/src/bodies.rs` | The joining: the world told to the physics before each tick, and the physics to the world after. |
| `game/src/body.rs` | The Body part of an entity: its settings, and how it's moving. |
| `game/src/mover.rs` | The new character mover. |
| `game/src/bridge/bodies.rs` and its like | What Cas can ask and do. |
| `app/src/editor/body_card.rs` and its like | The cards, the drawing in the view, the recorder. |

**The front door of `crates/physics`** is about 25 calls: put a body, take it away, place it (a jump), glide it (moved by code, with a speed), set its speed, push it, wake, sleep and hold it; put ground, a walker, a joint, an area; step; what happened; cast, ray, what's in here, how far; snapshot, restore, fingerprint, copy. Bodies are called by a number given to each as it's made and saved with it, and everything runs in the order of those numbers, so a loaded game goes on in the same order.

**Rules inside it**

- 32-bit numbers, but a body's middle in 64 bits, so slow things move far from the middle of the world too. Movement is gathered through the tick and added once.
- No sines, cosines, powers and the like from the computer: they differ from one to the next. It has its own (`maths.rs`), which the rest of the engine uses for turning too, and a check bans the others, unordered maps, and `min` and `max`, which may give either zero.
- One thread. All of its state in plain lists, so a copy is a snapshot.

## One tick

`Bridge::tick` gets one new line, after villagers have walked and before characters do. In it:

1. What was moved by hand or by code since last tick is told. A solid moved by code glides there, with the speed that takes. A body whose place was set jumps there, and all below it with it; set again within two ticks, it's being dragged, and gets the speed of the dragging instead of saving up its fall. Whatever was near wakes, and whatever stood on something removed too.
2. Pairs that are near, found through a tree of boxes, each box grown a little so most ticks change nothing.
3. Where each pair touches, **or will within the tick**: things going towards each other are moved to where they'd meet, and that's where the touch is worked out, so nothing sinks in as it lands and nothing is stopped by a corner it would have missed. Up to two points, each with a name, so last tick's force on it is remembered. One-way platforms are decided once for the whole body. A touch at a join between two still things, whoever owns them, is dropped if the floor beside it holds the same place.
4. Groups of touching or joined things. A group still for half a second sleeps.
5. **Knocks:** what has met something bouncy bounces, and passes the knock on to what touches it, up to ten times over, so a row of balls does what it should.
6. **Small steps, 720 a second** whatever the game's tick rate, rounded up: gravity and forces, last force put back, joints and contacts solved with a firm but soft push apart, move, then solved again without the push so none of it becomes speed.
7. Fast things are swept against what's still and what's moved by code, so nothing skips through a wall or a door.
8. What began touching, ended, hit hard, broke, slept or woke is told to the game, in the same tick's `update`.

A game with fewer than 60 ticks a second does all of this several times a tick, so it's never more than a sixtieth of a second between looks at what touches.

**Numbers to start from:** contacts at 120 a second and 10 times damped, joints at 60 and 2; push apart at most 3 units a second, joints too; touching within 0.005 units; bounce only above gravity ÷ 30, and never under 1; asleep under 0.05 units a second for half a second. In the prototype, at gravity 50, a column of 21 crates stands and pyramids of 20 to 44 rows come to rest; at 480 small steps the bigger ones trembled for ever. Pills, drawn outlines, ground edges, sweeping, sleep and most joints weren't in the prototype, so they're tried first in steps 1 to 3.

**Held** (`World.hold`) is not a way of moving: a held body keeps its speed, its touches and its forces as they were, tells nothing, and goes on as if no time had passed.

## The ground

- Painted tiles become outlines, never a box each: only edges between solid and empty, joined along straight runs, each knowing its neighbours, in squares of 16 cells and across their borders. A square is traced when something comes near, and again when a tile in it changes.
- A tile's own drawn outline is used as it is.
- An edge is solid from its outside only. A touch at a join is kept, left to the neighbour or turned to the edge's own way, so nothing trips on a seam.
- The cells are kept as well as the edges: a body whose middle ends up in solid ground (a tile painted onto it) goes out by the nearest open side at 3 units a second, and one with nowhere to go is held still and named.

## Who moves how

- **Bodies** fall, unless they're set to be moved or still.
- **Walkers** are characters, villagers sent somewhere, and anything that moved itself with `move` in the last tick. They push with a limit, and can be pushed.
- **Solids moved by code** are what follows paths and what code places: lifts, doors. Nothing stops them.
- **Everything else with a collider** stands still.

## The hero

Moved by rules, not by forces: that's what makes a platformer feel right. The new mover keeps **today's rules on real edges**: across, then up or down; flat things under any part of the feet, slopes under the middle. What changes is what the rules are asked of: turned boxes, round things, slopes with undersides, and bodies.

One move, in order:

1. **Carried** by what it stood on, by the very point it stood on, turning and a belt's own speed included.
2. **Out of what it's in:** the shortest way out of ground, up onto a body under its feet, sideways from one beside it, along a lift's own way from a lift. A slope it stands on, or could, may reach up into its box as far as half its width allows, and isn't something it's in. What it was already deep inside doesn't hold it, as today. No way out for three ticks: it's told it was crushed.
3. **Across,** with steps climbed if asked. Stopped by a body, it's *pushing*, which is neither a wall nor the ground: it keeps the speed it wants, and `HitWall` isn't told.
4. **Along** the ground up or down a slope. A corner under its feet counts as flat only when nothing under their middle is near.
5. **Up or down.**
6. **What's under and beside it** is remembered: what, which tile, which way it faces, and its real speed.

To bodies, a walker is something of his full width and weight that can't be turned, nor moved up or down, there for the tick. His push grows weaker the nearer the thing's speed is to his own and is never more than he can push, so heavier things go slower and too heavy ones stop him. How much he can push is told as a weight on level ground, and counts the same where there's no gravity. What he stands on is pushed back the other way, as his feet would, so he can't sail a raft by pushing its cargo. Something heavy coming at him moves him; something light doesn't. His weight, and whatever is on his head, presses on what he stands on. A lift that would crush him tells him so and goes on.

Areas that push act on him only if he's set to feel them. His own fall comes from his jump, as today.

**Told apart by which wins:** ground, then lifts and doors, then characters, then bodies.

## What it all comes to

Each line is one or a few pull requests; what's in it is everything it must do.

### Milestone 10: things fall and stack

1. **The numbers.** Its own maths and shapes: circles, pills, boxes, rounded or not, any drawn outline with holes cut into plain pieces, lines; weight, middle and how hard each is to turn; where two touch and how far apart they are. The engine's own turning uses the same maths. *Ends when:* each answer agrees with a slow exact check on thousands of random shapes.
2. **Falling and stacking.** Pairs, touches, the solver, grip, bounce, rolling, moving surfaces, groups, sleep, snapshot and fingerprint. *Ends when, with sleep off:* a column of 15 crates stands, and pyramids of 20, 24, 30 and 44 rows and a wall 15 high come to rest within ten seconds, at gravity 10 and 50; slopes hold and slide as grip says; a row of balls passes a knock along; energy never grows past a hundredth; run twice, put back and run again, and copied, the same bits; the same at 10, 30, 60, 144 and 240 ticks.
3. **The ground and fast things.** Edges that know their neighbours, tracing cells, one-way any way round, landing, sweeping. *Ends when:* a box, a ball and a pill cross 200 tiles, 12 borders and the joins between separate boxes at 2, 10 and 40 units a second without a hop; a landing is never more than 0.02 deep; 50 fast balls of 50 are stopped by a thin wall and by a closing door; one that passes over a corner isn't touched; a tile painted onto each of 100 crates loses none; a million random ticks with nothing lost or broken.

**Then the choice:** ours, or a library. The scenes of 1,000 mixed things and of the 44-row pyramid are timed with a library, outside the repository, and the hero is tried in the prototype with his real shape and speeds: on a slope, on a turned crate, on a raft, with a load on his head, and with no gravity. Ours goes on if every scene passes and it's no more than three times slower.

4. **In the game.** The Body part and card: falls, moved or still; weight set or from its size; middle and how hard it is to turn, set by hand if wanted; lock turning, across or up; share of gravity; slowing down, straight and spinning; drag along the ground for games seen from above; a steady push and twist; fast; sleeps or not; off. Circle colliders and boxes that turn; grip and bounce on every collider. The world's gravity, any way, and slowing, changed while playing. Kept by saves, copies, templates, undo, visiting and what's changed while playing, with one file form settled here. Bodies under parents. Turning drawn between ticks. Shown in the view: asleep, awake, where things touch. Crate, Ball, Barrel and Platform in the Create menu. *Ends when:* crates tumble down a hill of tiles; a stack is still standing after a save and a load; a tile dug from under a sleeping crate drops it; a cart with wheels under it is put elsewhere whole; a hold and a release change nothing; every setting tried asleep, awake, touching and off; and the whole tick with 1,000 awake, in the editor, fits its budget.

### Milestone 11: the hero among them

5. **Every shape, and everyone who reads them.** Pill and Shape colliders beside the box and circle, rounded corners, several on a body, changed while playing, each switched on and off, a bad one said in Problems. Zones, hitboxes, traces, projectiles, routes and the mouse see the real shape. *Ends when:* each agrees with a slow exact check on 10,000 random shapes, and upright boxes answer as before to the last bit.
6. **The new mover** on still things: any shape under it, round or boxy itself; step height; steepest slope of its own; the same speed on slopes; any way up, for walking round a planet; what it stands on, faces and hits, and which way that faces; move and stop at the first thing. *Ends when:* all of today's movement tests pass on both, each difference listed and argued; the samples play through on both; it stands still at 5, 6, 30, 45 and 50 degrees, on a crest and in a V.
7. **Pushing, riding, being shoved, being crushed.** How much it can push, stands firm or not, weight, keeping a platform's speed when it leaves, holding on to a moving wall; a character that's a full body instead. Villagers find another way when something stands in theirs. Touched, parted and crushed are told. New projects start on full. *Ends when:* the pushes match the prototype's numbers, with and without gravity; it stands on a stack for an hour of ticks, rides a turning plank, and isn't pressed through a floor by a lift; a load of 20 on its head doesn't go through it. Then a review, of the hero first.

### Milestone 12: everything you can touch

8. **Cas and events.** Speed and spin read and set, whole or one way; speed at a point; pushed for a moment or for good, in the world's way or its own; knocked at a point, spun, twisted; moved to a place over a tick; rest and wake; frozen alone; bumped and how hard, came to rest, woke; which part touched; what it's touching, where and how strongly; pairs that never meet; the gravity it feels; the editor's answer to "why didn't these touch?". Zones may notice zones, if ticked. Every beginning gets exactly one end, whatever happens to the two. *Ends when:* random worlds keep that promise, and a pile of 1,000 nobody listens to costs no time in Cas.
9. **Materials you can see and hear.** A project's materials: weight, grip, bounce, rolling, "this one counts, whatever it meets", and a moment for a soft, a middling and a hard hit, and a sound for sliding. On colliders and tiles. Conveyors, straight and round. *Ends when:* bounces reach the height the number says; a settled pile is silent.
10. **Asking the world.** Everything along a line, a shape or a whole body swept, what's in a shape or at a point, the nearest point, room to stand, which tile was hit, the arc a throw will take; only some layers, all but these, zones too, and whether what it starts in counts. A Trace part shown in the editor. *Ends when:* each agrees with a slow exact check, and the arc with a real throw.
11. **Shapes by hand.** Dragged in the view, made from the picture or from code, holes, hollow ones; several outlines on a tile, one-way tiles, a map's collision off.
12. **The recorder.** The last ten seconds of play kept, scrubbed back and stepped through with everything shown; counts and times; let a pile settle in the editor and keep it so; who meets whom, on the Layers page. It records what the physics was told as well as how it stood, so it can go on from any second; the game around it doesn't go back. *Ends when:* going on from any second gives the same fingerprints.

### Milestone 13: joined together

13. **Joints:** pin (limits, motor, spring back), rod, rope and spring, slider (limits, motor), weld, wheel (spring, motor), pull to a point, hold in place; to a body or to the world; ends placed by themselves; the two meeting each other or not; soft or stiff; breaking with an event; how hard they're pulled, their angle, speed and whether they're at a limit, read. *Ends when:* a chain of 30 holds a hundred times a link's weight; a joint started out of place closes gently; they last through saves, copies and visits, and past half a turn.
14. **Made by hand.** Ends and limits dragged in the view. Ready-made door, seesaw, bridge, chain, cart, lift and swinging axe. Carrying and throwing; magnets; things dragged with the mouse. A word in Problems for very uneven weights. *Ends when:* something carried never pushes its carrier through a wall, or lifts him.

### Milestone 14: places that push

15. **Areas and blasts,** set on a zone, off as made: wind, by the side it catches; gravity of its own, added or instead; pull to or push from a point; slowing; water that floats things by weight with a current; how strong it varies, from the game's seed; which area goes first; switched on and off. Blasts, with walls sheltering what's behind. *Ends when:* half as heavy as water floats half under, and rests.
16. **Strands and the water's surface.** Ropes, vines, capes and grass as decoration, moved by wind and by what passes; ripples and splashes. *Ends when:* taking every strand away changes nothing else.

### Milestone 15: things that break

17. **Breaking.** Shapes cut, joined, sliced and shattered, each piece wearing its part of the picture; old debris fades; tiles with strength, and what's left hanging falls. *Ends when:* the pieces weigh and move as the whole did.

### Milestone 16: bones

18. **Limp.** Bodies on a skeleton's bones: some or all go limp, from the pose and speed they had. *Ends when:* 20 fall and sleep in three seconds.
19. **Staggering and getting up,** limp and animated mixed; tails and hair that jiggle. The first to go if it drags.

### Milestone 17: finished

20. **Speed.** Contacts worked out four at a time, the same to the last bit as one at a time, if the numbers need it. *Ends when:* 1,000 awake in under 3 ms and 10,000 asleep in under 0.1 ms, on the machine the scale check runs on.
21. **Feel.** Fourteen numbers held by tests (fall time against the hero's, settling, silence, bounce, slopes, sliding, seams, weight, carrying, energy, overlap, tick rates, repeating) and the defaults tuned in a playground level.
22. **Words:** the manual, what each part is and how to use it, a sample made with all of it. Then two rounds of reviews, for speed and for mistakes.

## Different from what's usual, on purpose

- **Sixteen layers and "share a layer to meet" stay.** A collider can also name what it never meets. The Layers page shows the table that comes of it.
- **Materials are a list in the project,** as tags and palettes are, not files.
- **No callbacks in the middle of a step.** They're the most common way such engines break. What happened is told after.
- **Nothing pushes without being pushed** except what stands firm: it makes energy from nothing.

**Left out:** changing the solver from game code; physics on several cores; liquids and sand; soft blobs (a recipe: springs in a ring); ropes that wrap round corners; rewinding a game. Snapshots make the last possible when a game asks. A push that can't be felt back, and a table of layers to fill in, are left out for the reasons above.

## How it most likely goes wrong, and what shows it early

| What | The early sign |
| --- | --- |
| The hero feels wrong and nobody can say why | Each sample played on both movers, listing the first tick they differ |
| Things hang in the air | After every test scene, anything asleep must be touching something, joined, or with nothing pulling it |
| A setting that doesn't take until something else happens | One test tries every setting in every state, written before there are many |
| Legacy movement changes unnoticed | The noted numbers |
| Computers differ | A thousand-tick scene's fingerprint in the ordinary checks, naming the first body that differs |
| Balls hop where squares of tiles meet | The crossing test again after random digging |
| Tuning one thing spoils another | Column height, deepest overlap and trembling printed for the standard scenes with each change to the solver |
| Sounds and events flood | Events counted in a falling pile |
| Joints fling things | Every joint started a unit out of place |
| Many half-done things | The playground played after each milestone, and faults fixed before the next |
