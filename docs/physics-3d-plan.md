# Cascade's own physics in 3D: the plan

Bodies that fall, stack, roll, swing, float and break in three dimensions, worked out by Cascade's own engine, as its [2D physics](physics-plan.md) is. The project lead asked for the research and this plan (2026-12-27). It's made from five studies: how such engines are built and go wrong, what game makers suffer from in them, what makes physics feel good and repeat exactly, the sums with a working lab, and an engineer's design with trials of his own. A sixth then went over it looking for holes and found 19; two trials answered the worst of them, and the plan was changed for the rest.

What the project lead has chosen, and what's left to choose, is at the end.

## What it must be

1. **Lively and heavy.** Things topple as slowly as their size says, tumble as real things do, skate farther when they spin, and come to rest and stay there.
2. **Complete,** as 2D's is: what a 3D game maker expects from the best tools there are, and what those leave the maker to build by hand. The list has 187 rows; 129 are musts, with 14 more that no tool has, and each has a step here.
3. **The same everywhere.** One start gives the same end on every computer.
4. **The same names.** What was learned in 2D holds in 3D: falls, moved by code, still; grip, bounce; push, knock; hinge, rope, weld. Of the 96 things game code can ask or do, 83 keep their name and meaning.
5. **2D isn't touched by it.** Its tests, its noted numbers and its speed hold after every step.
6. **Easy to add to.** The project lead has ideas for later that aren't settled yet, and being under water is part of them. So what's likely to grow (what pushes things, shapes, joints, the hero's ways of moving) is made of parts with one way in, and a new one needs no change to the rest.

## Built to grow

| What may grow | How it's made | Adding one |
| --- | --- | --- |
| **What pushes things:** gravity, wind, water, a pull, something not thought of yet | Each is a part of its own, asked once a tick what it does to a body: a push, a twist, how it slows it, how firmly it holds it to a height, and how much heavier it makes it to move | A file with the sums, and nothing else |
| **Shapes** | Each answers the same few questions: its farthest point some way, its side facing some way, how much room it takes, its skin. One general way finds where any two of them touch; quick ways for common pairs are an extra | A file that answers them: it lands on everything at once |
| **What holds things together** | Each joint readies itself, pushes and lets go, asked in turn by the solver | A file |
| **What things are made of** | One record of grip, bounce, rolling, weight and what's not known yet, with a rule for how two meet | A line, with what it is when it isn't told |
| **How the hero moves:** walking, swimming, flying, climbing | Ways of moving that share one body and one set of questions to the space | A file |
| **The steps of a tick** | Written out one after another in one place, each handing plain lists to the next | Between two of them |

- **Saved games say which make they are,** and an older one is read with what's new left as made.
- **It has a crate of its own.** Sharing 2D's book-keeping was planned; it's copied and simplified instead, as 2D would otherwise have to follow every idea 3D has. The plain sums (sines, angles, square roots) are shared.
- **Nothing in it knows about the game,** so it can be tried, timed and tested alone.

### Under water

Water comes near the start, not near the end, so that nothing is built that it doesn't fit:

- **Floating** by how much of the shape is under the surface, cut exactly where the surface goes through it, pushed up at the middle of that part: so a crate rights itself, a plank lies flat and a boat heels.
- **Drag** by the side the shape shows the water, each piece of skin for itself: a flat board sinks slowly and slides off sideways, a post dives.
- **Being heavier to move,** as the water has to move too: without it, light things jump about.
- **Currents,** and how deep something is, asked by game code: for pressure, breath, light and sound.
- **The surface** is a question asked of the water ("how high here, now?"), flat as made, so waves can come later without changing the rest.
- **The hero swims** with the same body he walks with, and climbs out where he can stand.

## What the studies found

- **How it steps carries over from 2D; the shapes don't.** 2D's way (many small steps, touches that give a little, last tick's pushes remembered) won every scene in 3D too. Where two solid shapes touch, and on what ground, is new, and is most of the work.
- **Joins in the ground are the worst fault.** On ground made of triangles, or of boxes side by side, something sliding trips on joins that aren't really there. For triangles there's a cure that held in every run: each triangle knows its neighbours. For floors built of separate boxes, 2D's rule tripped something on 27 floors of 30. A rule made for 3D (a side of one still thing counts only where no other covers it) tripped nothing in 1,800 runs on 200 floors.
- **The hero's feet are the hardest shape.** A pill glides well and stands badly; a box stands well and catches on corners. So a pill moves, and a flat round sole decides what he stands on.
- **What code moves is endlessly strong** in every engine looked at, and it's what wrecks machines: a gate that crushes whatever is in it. Ours can be given a strength, stop when it's held up, and say so.
- **Two things can be better than what's usual.** A spinning crate that slides skates on as a real one does (within a few hundredths of the true distance, where the usual way is a quarter short). And tumbling things keep their spin: it hardly shows in a short throw, but it does on spinning tops, and in space.
- **1,000 things awake cost about 4 ms a tick** on the slow computer the engine is measured on: twice what 2D costs.
- **The existing library is better than anyone thought.** Its newest version steps much as ours would, repeats exactly, is as quick as our goal with everything in it, and quicker with rocks. It falls short where we'd be strong: it tripped on every one of 30 floors of boxes, a wall leaned 7 cm where ours leaned 0.3, a heavy chain gapped 42 cm against 4, and a spinning crate stops a quarter too soon. **So speed is no reason to build our own. The reasons are the feel, and 2D and 3D being one.** The project lead chose to build our own.

## Decisions

**How it works**
- 2D's way of stepping, copied and changed: 12 small steps a tick. The number isn't a setting: fewer fails our own tests, and everything would need tuning twice.
- Up to four points where two things touch, found all at once and remembered from tick to tick.
- One limit for sliding and twisting together. Balls and coins slow down by themselves, as made.
- Spin kept exactly, except for something locked from turning some way, where the lock wins.
- Long thin things on joints are made a little harder to spin, so ropes and limbs stay calm. Never a free one: a log must roll as a log.
- Good from 10 cm to 100 metres. Something thinner than 1 cm is thickened to that for touching, and the card says so; it isn't refused.

**Shapes**
- Ball, pill, box, barrel, a solid wrapped round points, a drawn outline given depth, ground of triangles, and ground of heights with holes. Rounded edges as a setting.
- Hollow and dented things are several solids on one body, cut from the model when it comes in, with one slider, and shown on the model.
- Ground of triangles only ever stands still, and is solid from outside. A mirrored model is still solid from outside.
- Each triangle keeps its own material: something half on ice and half on grass feels both.
- An entity has one size, as in 2D, and a shape has its own three. Stretching a turned child gives slanted shapes no physics can use.
- Up, right and forward are as Cas's `Vector3` has them; models made the other way round are turned as they come in.

**How it feels**
- Gravity is 20 as made, where 2D has 50, with one unit a metre. At 50 everything looks five times smaller than it is. A level may choose its own.
- 21 numbers of feel are held by tests at the end: how a post topples, a coin rings down, a wall stands, a door shuts, a crate is carried through a doorway.

**Where it lives**
- In a crate of its own, `crates/physics3d`, sharing only plain sums with 2D's.
- The hero's mover is in the crate, asking only it, so he can be tested without a game.

## The steps

One pull request each. The hours are by the clock, worked out from how 2D went (17 in all), and are the hopeful end.

### Milestone 1: it stands, and it floats

1. ✅ **Numbers, shapes and weight.** Places, turns, how hard things are to turn, spin; ball, pill and box. *Ends when:* a flying plank, pole and coin keep their spin for a minute.
2. ✅ **Where they touch.** *Ends when:* it agrees with a slow, sure way on 100,000 pairs.
3. ✅ **Falling and stacking,** with grip, rolling, bounce, locks and sleep. *Ends when:* a column of 20 stands; a brick wall of 40 by 15 stays within a centimetre; a hundred times the weight on one box sinks it under a centimetre; a log rolls downhill at its true pace; things of 10 cm stack ten high; something tilted and locked stays so.
4. ✅ **In the game, the least of it.** Things in a 3D level fall, moved by code or still, with a card each, and Play shows it. This is the bench: scenes are levels. **The project lead throws a ball at the wall.**
5. ✅ **What pushes things:** gravity of a place, wind, thick air, a pull, and water. *Ends when:* a thing half as heavy as water floats half under within 3%, and rests; a plank turned on edge lies down; a flat board sinks slower than one on edge; a new kind of push is added in a test without touching the crate.

### Milestone 2: the riskiest things (9 to 14 h)

6. ✅ **Ground of triangles,** and joins between separate still things. *Ends when:* on level ground nothing hops over a millimetre at 2, 10 and 25 units a second, for four shapes; on valleys, creases and hills it goes as it does over the same ground cut finer; 100 floors of random boxes don't trip a box, a long box or a ball, and steps up to a centimetre pass smoothly; a crate across ice and grass.
7. ✅ **Solids round points.** *Ends when:* 100,000 clouds of points each give a sound solid or a reason in words, and never hang; edges that pass 2 mm apart don't touch; 200 rocks come to rest in 6 seconds, timed while they fall too (the library's take 0.65 ms falling and 0.4 lying: a hard mark).
8. ✅ **Fast and spinning things,** and the questions the hero needs: what's in the way, how deep, how near. *Ends when:* a thin wall and a single triangle each stop 50 of 50 balls and 50 of 50 spinning poles; 1,000 things dropped on rough ground, none lost.
9. ✅ **The hero's feet:** slopes, stairs up and down, corners, edges, walls, pushing; and swimming, in and out of the water. *Ends when:* he stands an hour of ticks on every slope, on a crest and between two steep things, and climbs stairs at any angle at a steady pace. **The project lead walks a course** (`samples/course`).
10. ✅ **Speed.** *Ends when:* the numbers below.

### The gate: ours, or the library

| | Ours goes on | How it went (2026-12-27) |
| --- | --- | --- |
| 300 things awake; 1,000 | 1.5 ms and 4 ms a tick, on the slow computer | ✅ 0.71 and 2.70 ms; the slowest tick 1.3 and 5.1 |
| 200 things on 100,000 triangles; 300 falling rocks | 3 ms each | ✅ 2.73 and 2.80 ms; the slowest tick 6.9 and 5.7 |
| Against the library, where both pass a scene | at most twice its time, set to stand as firmly | ✅ a heap of 1,000 in 2.7 ms to its 4.4; a rock takes 1.7 times its time |
| Level ground; creases and hills | no trips, four shapes, three speeds | ✅ five shapes |
| 100 floors of random boxes | no hop over a millimetre | ✅ 28 floors, five shapes, three speeds |
| Column, wall, slope, sliding plate | all | ✅ |
| A chain of 31 with 100 times a link's weight | holds | ✅ |
| Fast and spinning things | 100 of 100 | ✅ |
| The hero | every scene, and the project lead's yes or nearly | ✅ every scene; the course waits for the project lead |
| Three kinds of computer | the same | ✅ two of three: this one and Windows |

What fails gets one more try, four hours at most. The project lead chose our own (2026-12-27), so the gate says what must be mended before going on, and asks him again only if something can't be.

### Milestone 4: in the game (9 to 14 h)

11. ✅ **Asking the world:** lines, sweeps, what's in a shape, the nearest, room for something, a throw's path; and a blast, sheltered by what's in its way.
12. ✅ **The hero whole:** carried and turned by what he stands on, shoved, crushed, crouching, flying, any way up.
13. ✅ **Bodies in the game, whole:** copies, children, visits to other levels, saved games, and everything on their cards.
14. ✅ **Events and calls; zones, the mouse, the Trace part.** Its flow nodes come before milestone 9.
15. ✅ **The hero and his camera;** carrying and throwing.
16. ✅ **Materials** seen and heard.

*Ends with* a small game made with it. **The first good place to stop.**

### Milestone 5: every shape (6 to 10 h)

17. ✅ **Barrels, drawn outlines with depth, rounded edges, several on a body.** *Ends when:* a barrel stands six high, and rolls 50 metres straight.
18. ✅ **Ground of heights,** dug while playing.
19. ✅ **A model cut into solids,** drawn over the model: a mug, a chair and an arch keep their holes.

### Milestone 6: joined together (5 to 8 h)

20. ✅ **Joints:** ball, hinge, slider, weld, rod, rope, spring, with limits, motors and breaking.
21. ✅ **Limbs and machines:** shoulders that lean and twist only so far, wheels that steer, and a strength for what code moves.
22. ✅ **Made by hand:** limits dragged as arcs and cones. The ready-made door, bridge, chain, cart, lift and crane come with the starting kit ([3d-tools-plan.md](3d-tools-plan.md), part five).

### Milestone 7: more water, and things that break (3 to 5 h)

23. **More water:**
    - ✅ Waves: high, long and going some way, the same for what floats, for the hero, for code and for the picture.
    - ✅ Wakes and splashes: what goes through water pushes it aside, and that goes on as ripples others bob on.
    - ✅ Water that flows from place to place: tanks and holds with so much water in them, openings between them, and ships that float by their air and sink as they fill.
24. ✅ **Breaking:** shapes and models shatter or are sliced, and a hit may knock out only what's near it.

### Milestone 8: bones (4 to 5 h)

These two wait for the pose, and come after 27 to 29 ([3d-tools-plan.md](3d-tools-plan.md), part three).

25. ✅ **Limp,** and back on their feet.
26. **From a skeleton in one press;** hair and tails.

### Milestone 9: finished (11 to 16 h)

27. ✅ **Shown and looked back at:** shapes through walls, the hero explained, the last seconds.
28. ✅ **More than one core,** tried and left out: where things touch, looked at on two cores, saved nothing at 1,000 or 3,000 awake. One core stays, and it's the same on every computer.
29. ✅ **Feel, a yard to play in, the words.** Two rounds of reviews, for speed and for mistakes, come once the limp are in.

**In all: 50 to 80 hours, and 3D itself besides.**

## Left out

Driven vehicles with sprung wheels made for racing, sheets of cloth, walking about inside a moving ship (nothing is built that stops it later), soft bodies, liquids. Solving a whole chain at once is the first thing to add if ropes stretch or limbs sag: ten boards welded in a row and held at one end sag a tenth of their length.

## How it most likely goes wrong, and what shows it early

| What | The early sign |
| --- | --- |
| Joins mended on the bench, not in real levels | The random floors, run again in every step that touches shapes, and the project lead's own first level |
| The hero right on the course and wrong in the hand | Rules in his mover that are there for one scene each |
| Solids cost ten times what boxes do | More than one resting pair in twenty needing the slow search |
| The time eaten a tenth at a time | The gate's timed scenes printed in every pull request |
| Much breadth and no game | Two milestones without the project lead playing a level with it |
| The parts that may grow cost speed for nothing | A new push, shape or joint that needs a change outside its own file: then the way in is wrong |

## Chosen by the project lead (2026-12-27)

- **Cascade builds its own,** not the library, for ideas further on. The gate stays as the test that it's good enough.
- **3D itself comes first,** starting with its view, which is mocked up before it's built.
- **Easily added to later,** with being under water part of it: so it comes early.
- **A project is 2D or 3D,** chosen as it's made in the launcher. Nothing holds both.

## Still to choose

1. **A 3D game to aim at,** however small. There's none on the list of games Cascade should make well, and it decides what comes first after the gate.
2. **Gravity 20 as made,** where 2D has 50. *Recommended.*
3. **Two of the project's rules change:** "nothing is designed for 3D yet", and "only the next feature is planned".
