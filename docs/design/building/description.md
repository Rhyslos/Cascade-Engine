# Building a level

Drawing a 3D level out of blocks, pulling them about, walls one after another, and things along a line. Agreed with the project lead on 2026-12-30, for part five of the [3D tools' plan](../../3d-tools-plan.md).

- **A block:** drag its floor, let go, move the mouse up or down for how high, click. Drawn on a wall it grows out of it; *Cuts away* takes it out of what it's drawn on.
- **Walls** are clicked out corner by corner. Two never run into each other: a piece of its own joins them, square where they meet square, angled where they don't.
- **A line** has shapes and the user's own things along it, bent with it or again and again. **They bend smoothly:** never chopped into straight bits, never with a gap or a crease where one meets the next.

| Name | What it is |
|---|---|
| `drawing.png` | The Block tool, a box being drawn out. |
| `pulling.png` | A block's faces, edges and corners. |
| `walls.png` | Walls, with their corners seen from above. |
| `line.png` | A road, a wall and a fence along a line. |
