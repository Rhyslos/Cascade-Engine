# 3D: the first steps

A project is 2D or 3D, chosen in the launcher (the project lead, 2026-12-27). This is what it takes until a small 3D game can be made, before its own physics ([physics-3d-plan.md](physics-3d-plan.md)). The look is [design/3d-view/](design/3d-view/description.md).

## How it's built

- **2D's code isn't bent for it.** An entity in a 3D level has a 3D place beside its 2D one, which then isn't used. The level list, undo, copies, categories, code and links are the same for both.
- **What's 2D alone isn't shown in a 3D project,** and the other way round: tile maps, sprites and paths there; shapes, models and the sun here.
- **Up is y, right is x, forward is z,** and a turn is three angles in degrees, as in Cas. One unit is a metre.
- **An entity has one size;** a shape has its own three.
- **Handles, the compass and the height line are drawn by the interface,** over the picture; the level, the grid and the outline of what's picked by the graphics card.
- **Drawing repeats what 2D's does:** into a picture off screen, on every computer 2D runs on, with no graphics card too.

## The steps

One pull request each.

1. ⬜ **Drawing in 3D:** solid shapes in the light of a sun, with shadows, a sky and fog. *Ends when:* tests see the shadow fall where it should, and 5,000 crates draw within a frame.
2. ✅ **Things in 3D:** a place, a turn and a size, under parents too; shapes (box, ball, cylinder, ramp, stairs) with a size and a colour; the sun and sky; a camera. Kept in level files. *Ends when:* what's saved opens the same, and a line through the view finds what's under the mouse.
3. ⬜ **A 3D project and its view:** the choice in the launcher; flying, picking, the compass. *Ends when:* a new 3D project opens on its floor and can be flown through.
4. ⬜ **Handles:** move, turn and size, with snapping, the grid and the height line; the cards in Properties.
5. ⬜ **Straight-on views, and two side by side.**
6. ⬜ **Models:** `.glb` files brought in, pictured in the Library, and dragged into the level.
7. ⬜ **Playing:** the game seen through its camera, and `entity.position` and its turn from Cas.

Then the physics.
