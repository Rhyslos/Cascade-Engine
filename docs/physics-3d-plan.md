# Cascade's own physics in 3D: the plan

Bodies that fall, stack, roll, swing, float and break in three dimensions, worked out by Cascade's own engine, as its [2D physics](physics-plan.md) is. The project lead asked for the research and this plan (2026-12-27). It's made from five studies: how such engines are built and go wrong, what game makers suffer from in them, what makes physics feel good and repeat exactly, the sums with a working lab, and an engineer's design with trials of his own. A sixth then went over it looking for holes and found 19; two trials answered the worst of them, and the plan was changed for the rest.

**Nothing here is started.** What the project lead has to choose first is at the end.

## What it must be

1. **Lively and heavy.** Things topple as slowly as their size says, tumble as real things do, skate farther when they spin, and come to rest and stay there.
2. **Complete,** as 2D's is: what a 3D game maker expects from the best tools there are, and what those leave the maker to build by hand. The list has 187 rows; 129 are musts, with 14 more that no tool has, and each has a step here.
3. **The same everywhere.** One start gives the same end on every computer.
4. **The same names.** What was learned in 2D holds in 3D: falls, moved by code, still; grip, bounce; push, knock; hinge, rope, weld. Of the 96 things game code can ask or do, 83 keep their name and meaning.
5. **2D isn't touched by it.** Its tests, its noted numbers and its speed hold after every step.

## What the studies found

- **How it steps carries over from 2D; the shapes don't.** 2D's way (many small steps, touches that give a little, last tick's pushes remembered) won every scene in 3D too. Where two solid shapes touch, and on what ground, is new, and is most of the work.
- **Joins in the ground are the worst fault.** On ground made of triangles, or of boxes side by side, something sliding trips on joins that aren't really there. For triangles there's a cure that held in every run: each triangle knows its neighbours. For floors built of separate boxes, 2D's rule tripped something on 27 floors of 30. A rule made for 3D (a side of one still thing counts only where no other covers it) tripped nothing in 1,800 runs on 200 floors.
- **The hero's feet are the hardest shape.** A pill glides well and stands badly; a box stands well and catches on corners. So a pill moves, and a flat round sole decides what he stands on.
- **What code moves is endlessly strong** in every engine looked at, and it's what wrecks machines: a gate that crushes whatever is in it. Ours can be given a strength, stop when it's held up, and say so.
- **Two things can be better than what's usual.** A spinning crate that slides skates on as a real one does (within a few hundredths of the true distance, where the usual way is a quarter short). And tumbling things keep their spin: it hardly shows in a short throw, but it does on spinning tops, and in space.
- **1,000 things awake cost about 4 ms a tick** on the slow computer the engine is measured on: twice what 2D costs.
- **The existing library is better than anyone thought.** Its newest version steps much as ours would, repeats exactly, is as quick as our goal with everything in it, and quicker with rocks. It falls short where we'd be strong: it tripped on every one of 30 floors of boxes, a wall leaned 7 cm where ours leaned 0.3, a heavy chain gapped 42 cm against 4, and a spinning crate stops a quarter too soon. **So speed is no reason to build our own. The reasons are the feel, and 2D and 3D being one.** It's the first thing to choose, at the end.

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
- In the physics crate, beside 2D. The two share the book-keeping (what's there, near, awake, asleep, and told), as long as it stays simple: if 3D needs a branch in a shared file, that part is copied instead. Shapes and stepping are each their own.
- A change that touches a shared file runs all of 2D's tests, fingerprints and timed cases, by turns with the version before.
- The hero's mover is in the crate, asking only it, so he can be tested without a game.

## The steps

One pull request each. The hours are by the clock, worked out from how 2D went (17 in all), and are the hopeful end.

### Milestone 1: something to look at (3 to 5 h)

1. **The split.** Shared files apart from 2D's, with the ways 3D needs them to bend already in: several touches a pair, grip kept as an arrow, which triangle was touched. *Ends when:* all of 2D's tests and fingerprints hold, and its times within a twentieth.
2. **Numbers and weight.** Places, turns, how hard things are to turn, spin. The checks run by hand on three kinds of computer from here on. *Ends when:* a flying plank, pole and coin keep their spin for a minute, and all three computers agree.
3. **The bench.** Scenes that print their speed, depth, energy and time, and pictures of them without a 3D view: a sheet of twelve moments, and live on a page of its own with a camera, pause, one tick and slow. The library's numbers on the same scenes are known already. *Ends when:* the project lead watches a plank tumble.

### Milestone 2: it stands (3 to 5 h)

4. **Where boxes, balls and pills touch.** *Ends when:* it agrees with a slow, sure way on 100,000 pairs.
5. **Falling and stacking,** with grip, rolling, bounce, locks and sleep. *Ends when:* a column of 20 stands; a brick wall of 40 by 15 stays within a centimetre; a hundred times the weight on one box sinks it under a centimetre; a log rolls downhill at its true pace; things of 10 cm stack ten high; something tilted and locked stays so. **The project lead throws a ball at the wall.**

### Milestone 3: the riskiest things (9 to 14 h)

6. **Ground of triangles,** and joins between separate still things. *Ends when:* on level ground nothing hops over a millimetre at 2, 10 and 25 units a second, for four shapes; on valleys, creases and hills it goes as it does over the same ground cut finer; 100 floors of random boxes don't trip a box, a long box or a ball, and steps up to a centimetre pass smoothly; a crate across ice and grass.
7. **Solids round points.** *Ends when:* 100,000 clouds of points each give a sound solid or a reason in words, and never hang; edges that pass 2 mm apart don't touch; 200 rocks come to rest in 6 seconds, timed while they fall too (the library's take 0.65 ms falling and 0.4 lying: a hard mark).
8. **Fast and spinning things,** and the questions the hero needs: what's in the way, how deep, how near. *Ends when:* a thin wall and a single triangle each stop 50 of 50 balls and 50 of 50 spinning poles; 1,000 things dropped on rough ground, none lost.
9. **The hero's feet:** slopes, stairs up and down, corners, edges, walls, pushing. *Ends when:* he stands an hour of ticks on every slope, on a crest and between two steep things, and climbs stairs at any angle at a steady pace. **The project lead walks a course.**
10. **Speed.** *Ends when:* the numbers below.

### The gate: ours, or the library

| | Ours goes on | |
| --- | --- | --- |
| 300 things awake; 1,000 | 1.5 ms and 4 ms a tick, on the slow computer | the middle and the worst tick told |
| 200 things on 100,000 triangles; 300 falling rocks | 3 ms each | |
| Against the library, where both pass a scene | at most twice its time, set to stand as firmly | |
| Level ground; creases and hills | no trips | four shapes, three speeds |
| 100 floors of random boxes | no hop over a millimetre | three shapes, three speeds each |
| Column, wall, slope, sliding plate; a chain of 31 with 100 times a link's weight | all | |
| Fast and spinning things | 100 of 100 | |
| The hero | every scene, and the project lead's yes or nearly | |
| Three kinds of computer | the same | |

What fails gets one more try, four hours at most. After that it's a yes, or the library behind the same names. **25 hours without reaching the gate is an answer too.** With the library, 2D and 3D would feel different from each other, and 3D like other engines' games; the bench, the hero's rules, the names and everything after the gate would be kept.

### 3D itself

Levels, a view and models in 3D, picking and moving things in them. It's **a plan of its own** and isn't in the hours here: 10 to 20 more, at a guess. The physics is no use in a game before it. It can be built before, after or between milestones 1 to 3, by one builder at a time.

### Milestone 4: in the game (9 to 14 h)

11. **Asking the world:** lines, sweeps, what's in a shape, the nearest, room for something, a throw's path.
12. **The hero whole:** carried and turned by what he stands on, shoved, crushed, crouching, swimming, flying, any way up.
13. **Bodies in the game:** cards, files, undo, copies, children, visits to other levels.
14. **Events, calls and nodes; zones, the mouse, the Trace part.**
15. **The hero and his camera;** carrying and throwing.
16. **Materials** seen and heard.

*Ends with* a small game made with it. **The first good place to stop.**

### Milestone 5: every shape (6 to 10 h)

17. **Barrels, drawn outlines with depth, rounded edges, several on a body.** *Ends when:* a barrel stands six high, and rolls 50 metres straight.
18. **Ground of heights,** dug while playing.
19. **A model cut into solids,** and the shapes page over the model. *Ends when:* a mug, a chair and an arch keep their holes.

### Milestone 6: joined together (5 to 8 h)

20. **Joints:** ball, hinge, slider, weld, rod, rope, spring, with limits, motors and breaking.
21. **Limbs and machines:** shoulders that lean and twist only so far, wheels that steer, and a strength for what code moves.
22. **Made by hand:** limits dragged as arcs and cones; ready-made door, bridge, chain, cart, lift and crane.

### Milestone 7: places that push, and things that break (2 to 4 h)

23. **Areas:** gravity, pull, wind, thick air, still water, blasts with shelter.
24. **Breaking.**

### Milestone 8: bones (4 to 5 h)

25. **Limp,** and back on their feet.
26. **From a skeleton in one press;** hair and tails.

### Milestone 9: finished (11 to 16 h)

27. **Shown and looked back at:** shapes through walls, the hero explained, the last seconds.
28. **More than one core,** if a game needs over 1,000 awake: tried for two hours before it's promised.
29. **Feel, a yard to play in, the words.** Then two rounds of reviews, for speed and for mistakes.

**In all: 50 to 80 hours, and 3D itself besides.** 15 to 24 to the gate, 24 to 38 to the first game.

## Left out

Driven vehicles with sprung wheels made for racing, sheets of cloth, waves, walking about inside a moving ship (nothing is built that stops it later), soft bodies, liquids. Solving a whole chain at once is the first thing to add if ropes stretch.

## How it most likely goes wrong, and what shows it early

| What | The early sign |
| --- | --- |
| Joins mended on the bench, not in real levels | The random floors, run again in every step that touches shapes, and the project lead's own first level |
| The hero right on the course and wrong in the hand | Rules in his mover that are there for one scene each |
| Solids cost ten times what boxes do | More than one resting pair in twenty needing the slow search |
| The time eaten a tenth at a time | The gate's timed scenes printed in every pull request |
| Much breadth and no game | Two milestones without the project lead opening the bench |
| 2D harmed on the way | Its fingerprints, in every pull request that touches a shared file |

## For the project lead to choose

1. **Ours, or the library behind Cascade's own names?** With the library, steps 4 to 8 and much of 17 to 21 come nearly ready: about half the work, some 25 hours less. What's given up: 3D wouldn't feel like Cascade's 2D, walls and chains are softer, spinning things stop too soon, and its trips on floors of boxes would need mending from outside, which hasn't been tried. *Recommended:* ours, if the feel is why Cascade has its own physics at all; the library, if a 3D game soon matters more. Nothing before milestone 1 depends on it, so it can wait for number 3.
2. **A 3D game to aim at,** however small. There's none on the list of games Cascade should make well, and it decides what comes first after the gate.
3. **When.** *Recommended:* 3D itself first, in its smallest version (a level, a camera, boxes and one kind of model). It's needed whichever physics is chosen, the bench is then the engine's own view, and what's built can be used at once.
4. **Gravity 20 as made,** where 2D has 50. *Recommended.*
5. **A project is made for 2D or for 3D,** so `entity.position` has two numbers in one and three in the other, with no new names. *Recommended.*
6. **Two of the project's rules change:** "nothing is designed for 3D yet", and "only the next feature is planned".
