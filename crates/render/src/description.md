# render/src

Draws a level into a picture off screen: sprites seen through a camera, or solid shapes in 3D.

## Already here, use it

- **Drawing:** `Renderer::draw` with a list of `Sprite`s
- **A picture on the graphics card:** `Renderer::add_picture`, and `forget` once it's out of use
- **Many pictures at once, made ready:** `Renderer::add_sheet`, and `add_trimmed` for one without its see-through edges
- **A picture drawn, as its pixels:** `Target::pixels`
- **The dark, and lights through it:** `Renderer::shade`
- **World points to pixels and back:** `Camera::to_clip`, `Camera::to_world`; in 3D `Eye::to_pixel`, `Eye::line`
- **Drawing in 3D:** `Solids::draw` with a list of `Solid`s, their shapes put on the card by `Solids::add_mesh`, and one that changes by `change_mesh`
- **Whether something 3D matters to a picture, before working it out:** `Shows::may_show`
- **Sums with places in 3D:** `eye::dot`, `cross`, `along`, `unit`
- **A picture's smaller copies, made ahead of putting it on the card:** `smaller_copies` (`solid.rs`)

## The files

| File | What it's for |
| --- | --- |
| `lib.rs` | The renderer: pictures packed into sheets, and sprites sorted and drawn. |
| `camera.rs` | The camera: which part of the world shows, dragged and zoomed. |
| `corners.rs`, `corners.wgsl` | Darker corners in 3D: how much of the light from all round gets to each place seen, worked out at half size from how far off everything is. |
| `eye.rs` | Seeing in 3D: from where, which way, how wide, and the line under a pixel. |
| `finish.rs`, `finish.wgsl` | The finished picture in 3D: a brightness that settles as eyes do, a glow round what's bright, and its colours; plain left of a line, to compare. |
| `lamps.rs` | Lamps and spotlights in 3D: which light which part of the picture, and the pictures their shadows are read from, kept till something moves. |
| `lights.rs`, `lights.wgsl` | Lights added up and laid over the dark. |
| `pixels.rs` | The game's pixels: its resolution, and how its picture fits a screen. |
| `solid.rs`, `solid.wgsl` | Drawing in 3D: shapes and their skins (pictures, holes, glass, glow, shine, metal and bumps) in the light of a sun and lamps, shadows, sky, fog, the grid, and the line round what's picked. |
| `sprite.wgsl` | The graphics card's program for a sprite. |
| `suns.rs` | The pictures the sun's shadows in 3D are read from: sharp ones near the eye, wider ones far off. |
| `tone.wgsl` | How light becomes a colour a screen shows, and the way back: put before the programs that need it. |
| `tests.rs` | The crate's tests, some drawing on the graphics card. |
