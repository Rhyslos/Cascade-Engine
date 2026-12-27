# The 3D view

Drawn and signed off by the project lead on 2026-12-27. Its ideas are the earlier engine's, done again for Cascade. The level in it is only there for the picture.

| File | What it shows |
|---|---|
| `screens.png` | Four screens. **New project:** 2D or 3D, chosen as it's made and never changed. **The 3D view:** a platform picked, with its handles, the height line down to what's under it, the grid round it, the compass, and the tools with their 2D keys. **Flying:** all that lies over the view steps back, and the keys and speed show. **Two views side by side:** straight from above, and in 3D. |

**What's agreed:**

- Up is y, right is x and forward is z, as Cas's `Vector3` has them.
- A new 3D project starts with a sun and sky, a floor and a camera.
- Hold the right mouse button to look and fly (W A S D, E up, Q down, Shift faster, the wheel for speed). The tools' keys are 2D's: Q, W, R, S and T. F goes to what's picked.
- **Clean and technical inside the view** (the project lead, 2026-12-27, after seeing it built: the picture's sky and round handles were too soft). A level's worked on in an even white light on the editor's own dark greys; "Lit" shows it as the game does. Handles are thin lines and small squares, the compass is lines and letters, markers are the pills' shape.
- The grid lies at height 0 and goes to the horizon: thin lines, every tenth one stronger, the two through the middle in red and blue. The picture's fading patch isn't used.
- A dotted line drops from the picked thing to what's under it, with its height beside it.
- Dragging says how far in words ("1.25 m up").
- A side of the compass clicked looks from there.
- Its place has three numbers, its turn three, and its size one.
