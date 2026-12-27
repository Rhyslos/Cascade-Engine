# physics3d/src

## Already here, use it

- **Places, ways, turns, tables and boxes in 3D:** `maths.rs`; its plain sums (sines, angles, square roots) are `physics::maths`'s
- **A new shape:** answer `Convex` (`shapes.rs`), and it lands on everything else at once
- **Something new that pushes things:** answer `Force` (`forces.rs`), and give it to `Space::put_force`
- **What's in the way, how deep, how near:** `Space::sweep`, `line`, `beside`, `nearest` and `far_apart` (`asking.rs`)
- **Someone on their feet, walking, climbing stairs, pushing and swimming, any way up:** `Walker` (`walker.rs`)
- **A solid round any points:** `Sided::wrapped` (`wrapping.rs`)
- **Stirring water, and how high it is with that:** `Space::stir` and `Space::surface` (`space.rs`)
- **So much water in a tank, however it's tipped, and running through holes:** `Tank` and `run` (`tanks.rs`)
- **Solids shattered round places, or sliced flat:** `shattered`, `places` and `sliced` (`breaking.rs`)
- **A model cut into solids that keep its holes:** `carved` (`carving.rs`)
- **Ground, caves and models to stand on:** `Ground` (`ground.rs`)
- **Holding two bodies together:** `Space::put_joint` with a `Hold` (`joints.rs`)
- **How far apart two shapes are, and what one meets as it moves:** `far_apart` and `cast` (`general.rs`)
- **Finding what's near a place among many boxes:** `Tree` (`tree.rs`)
- **Putting bodies in, stepping them and hearing what happened:** `Space` (`space.rs`)

## The files

| File | What it's for |
| --- | --- |
| `lib.rs` | What the crate offers. |
| `maths.rs` | Places kept finely, ways, turns, tables, and boxes. |
| `shapes.rs` | Balls, pills, boxes, and any other solid that answers `Convex`: how big and heavy each is, where its middle is and how hard it is to turn. |
| `solids.rs` | A barrel, an egg and one with flat sides all round, each only answering `Convex`. |
| `waves.rs` | Waves on water: how high it is anywhere at any time, for the physics and for whoever draws it. |
| `outlines.rs` | The lines that show what shape a solid is: its edges, or rings round what has none. |
| `ripples.rs` | What water does where something went through it: laid out in cells only where it's stirred, spreading and dying down. |
| `wrapping.rs` | A solid wrapped tightly round points, for rocks, furniture and whatever else falls. |
| `breaking.rs` | Solids broken up: shattered round places inside them, or sliced by a flat cut, each bit told with the cuts that made it. |
| `carving.rs` | A model cut into solids that don't bend inwards, laid out in small cells first: for mugs, chairs and arches that fall. |
| `tanks.rs` | Rooms that hold only so much water: how high it stands however they're turned, and how it runs from one to another, the sea or the air. |
| `spinning.rs` | Carrying a spin on, so long things tumble as real ones do. |
| `touching.rs` | Where two shapes touch: which way, and at up to four named points. The quick ways for balls and pills. |
| `boxes.rs` | Where two boxes touch. |
| `general.rs` | Where any two solids touch, how far apart they are, and what one meets as it moves. |
| `ground.rs` | Ground of triangles, solid from outside: each triangle knows its neighbours, so nothing trips where they meet. |
| `joins.rs` | Still things side by side pushed against as if they were one, so nothing trips on a floor of separate boxes. |
| `body.rs` | What a body and its parts are told to be, and what's kept of them. |
| `forces.rs` | What pushes things without touching them, asked once a tick what it does to each. |
| `asking.rs` | Asking what's where: what a line or a shape meets on its way, what a shape touches where it's put, and the nearest place on anything. |
| `walker.rs` | How something that walks is moved by rules, asking only the space: slopes, stairs, edges, walls, lifts, water, whether there's room for it, and how it stands among loose things. |
| `areas.rs` | Water, wind, gravity of a place, a pull and thick air: each a `Force`, felt in a `Room`. Water's height is asked of a `Surface`. |
| `flow.rs` | What moving air or water does to a body's skin, and what's under a surface: how it's held up, slowed and righted. |
| `space.rs` | The space bodies are in: putting them in, changing them, one step from start to end, sleep, and what's told after. Start here. |
| `solver.rs` | One tick's pushes worked out in small steps: contacts, one or four at a time to the last bit the same, bounces, and the order they go in. |
| `joints.rs` | What holds two bodies together, or one to a place: a ball, hinge, rod or rope, slide, wheel, weld or pull, with its limits, motor, spring and breaking. |
| `lanes.rs` | One number, or four worked on together, so the solver is written once. |
| `tree.rs` | A tree of boxes, for finding what's near. |
| `scenes_tests.rs` | Whole scenes with known answers: stacks, slopes, rolling, skating, bounces, lifts, fast things, one noted fingerprint for every computer, and the scale check. |
| `feel_tests.rs` | How it feels, in numbers held to what's true or meant: a post topples as slowly as its size says, a coin rings down, a door shuts softly, a cart keeps its line. |
| `soak_tests.rs` | Random things done to random bodies for a long while. |
