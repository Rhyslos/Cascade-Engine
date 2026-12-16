# render

Draws Cascade's 2D world into an off-screen picture, which the window then shows. Drawing into a picture first (not straight into the window) is what lets the game's picture be scaled pixel-perfect later, or shown anywhere.

| File or folder | What it's for |
| --- | --- |
| `Cargo.toml` | The crate's settings and the libraries it uses. |
| `src/` | The code: see its `description.md`. |

It never:
- knows about the editor or the window: it's handed the GPU for each call;
- waits for the GPU while drawing (only its tests do, to read pixels back, and the speed test's `time_drawing`, which times the drawing itself).
