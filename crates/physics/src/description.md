# physics/src

## Already here, use it

- **Sines, angles, square roots, the lesser and the greater, the same on every computer:** `maths.rs`
- **Cutting an outline into plain pieces, or finding where it crosses itself:** `cut` and `crossing` (`cutting.rs`)
- **How far apart two shapes are, and what one meets as it moves:** `apart` and `cast` (`reaching.rs`)
- **Finding what's near a place among many boxes:** `Tree` (`tree.rs`)
- **Putting bodies in, stepping them and hearing what happened:** `Space` (`space.rs`)
- **What a line, a shape or a place meets:** `Looking` and `Space`'s calls in `asking.rs`

## The files

| File | What it's for |
| --- | --- |
| `lib.rs` | What the crate offers. |
| `maths.rs` | Places, ways, turns and boxes, and the only sums physics is worked out with. |
| `shapes.rs` | Circles, pills, boxes, outlines and lines, made into bits of up to eight corners; how heavy each is, where its middle is and how hard it is to turn. |
| `cutting.rs` | Outlines tidied, checked and cut into pieces that bend outwards everywhere, holes and all. |
| `touching.rs` | Where two bits touch: which way, and at up to two named points. The joins of a line are never tripped on here. |
| `reaching.rs` | How far apart two bits are, and what one meets moving straight or turning. |
| `tree.rs` | A tree of boxes, for finding what's near. |
| `body.rs` | What a body and its parts are told to be, and what's kept of them. |
| `space.rs` | The space bodies are in: putting them in, changing them, one step from start to end, sleep, and what's told after. Start here. |
| `solver.rs` | One tick's pushes worked out one contact at a time: small steps, bounces, and the order contacts go in. |
| `fours.rs` | The same, four contacts at a time, to the last bit the same. |
| `four.rs` | Four numbers worked on together. |
| `breaking.rs` | An outline sliced along a line or shattered round some places. |
| `areas.rs` | How hard wind, gravity, a pull, thick air and water push something, from its outlines. |
| `joints.rs` | Pins, ropes, rods, springs, slides, wheels, welds and pulls. |
| `asking.rs` | Asking what's where: lines, sweeps, places and the nearest. |
| `scenes_tests.rs` | Whole scenes with known answers: stacks, slopes, bounces, seams, lifts, fast things, and one noted fingerprint for every computer. |
| `soak_tests.rs` | Random things done to random bodies for a long while. |
