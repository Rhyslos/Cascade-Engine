# blocks/src

## Already here, use it

- **A shape that can be changed:** `Block` (`faces.rs`), closed always: a change that would open it is refused and leaves it as it was
- **One to start from:** `Block::a_box`, `room`, `stairs`, `ramp` and `round` (`making.rs`)
- **Walls along a line, a piece of its own joining each two:** `Block::walls` (`walls.rs`)
- **Bent sides, lit and worn as one:** `bend`, `lighting` and `lit` (`walls.rs`)
- **Pulling it about:** `move_corners`, `pull`, `smaller_in` and `cut_across` (`pulling.rs`)
- **One shape taken out of another, or made one with it:** `cut` and `join` (`cutting.rs`)
- **It in solids that bend inwards nowhere, to bump into:** `solids` (`cutting.rs`)

## The files

| File | What it's for |
| --- | --- |
| `lib.rs` | What the crate offers, and sums with places. |
| `faces.rs` | A shape's corners and faces, holes and all; whether it can be; its faces in threes, to draw or bump into; how pictures lie on it. |
| `making.rs` | The shapes that are drawn out: a box, a room, stairs, a ramp, a pillar. |
| `pulling.rs` | Changing one by hand: corners moved, faces pulled out, a smaller face in one, faces cut across. |
| `walls.rs` | Walls joined at their corners, square, pointed or round, and sides that are bent. |
| `cutting.rs` | Shapes cut out of each other and joined, each face put together again whole. |
| `tests.rs` | The crate's tests, hundreds of shapes made by chance among them. |
