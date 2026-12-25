# Camera, rooms and backgrounds

> What the game sees: follow the player, keep to a room, shake, and let the background drift.

## When to use it
Every level needs one camera. The player templates bring one with them.

## How to use it
**Make one**
1. Choose **Create › Camera**. The blue frame is what the game shows.
2. Tick **Active**. The game looks through the active one.
3. Under **Follows**, choose the player.

**Rooms:** a **camera area** is a box the camera stays inside, so it never shows what's outside the level.
1. Make an empty entity, and choose **+ Component › Camera area**.
2. Drag the squares on its edges to fit the room.
3. On the camera, tick **Stays inside its camera areas**.
4. Make another for the next room. As the player crosses over, the camera slides there, or cuts.

![A camera area in the view](pictures/camera-area.png)
The orange box is a room. What the camera shows, in blue, never leaves it.

For a level that's one big tile map, choose the map under **Stays inside** instead.

## Settings
| Setting | What it does |
|---|---|
| **Dead zone** | How far the player moves before the camera does. It keeps the picture calm. |
| **Player at** | Where the player is, from the middle. `-3` across puts the player left of the middle, to see more ahead. |
| **Smoothing** | How many seconds it takes to catch up. 0 follows at once. |
| **Moving in** | For an area: whether the camera **Slides** in or **Cuts**, and how long a slide takes. |

## Backgrounds that drift
Things far away seem to move slowly. Give a background picture **+ Component › Parallax**:

| **Scroll** | Looks like |
|---|---|
| 0 | The sky: it never moves on the screen. |
| 0.3 | Mountains, far away. |
| 0.7 | Trees, nearer. |
| 1 | It moves with the world. |
| Above 1 | Right in front. Tick **In front** too. |

**Repeat across** shows the picture again and again, for a background that never ends.

For a still background, right-click the picture's entity and choose **Fill the game's frame**.

## Shaking
```cas
import Camera from "game";

module Stomp {
    link entity.Landed: landed;
    method landed() {
        Camera.shake(0.2, 0.3);
    }
}
end
```

The first number is how far, in units, and the second how long. While the game plays, a picked camera has **Try a shake**, to feel the numbers.

## Showing something else
Code can take the camera away for a moment, such as to a door that just opened. It goes on following underneath, and comes back when told to.

```cas
import Camera, Entity, Tag, World from "game";

module Lever {
    link entity.Entered: pulled;
    async method pulled(Entity who) {
        Entity door: World.nearest(entity.position, Tag.Door);
        World.hold("Look");
        entity.keepsRunning: true;
        Camera.pan(door.position, 0.5);
        wait 1.5;
        Camera.panBack(0.5);
        World.release("Look");
    }
}
end
```

| In code | What it does |
|---|---|
| `Camera.pan(place, 0.5)` | Slides to a place in half a second, and stays. |
| `Camera.panBack(0.5)` | Slides back. |
| `Camera.zoom(2, 0.5)` | Twice as close. `1` is as made. |
| `Camera.flash(0.2)` | A white flash over the level. A colour can come after. |
| `Camera.fadeOut(0.5)`, `Camera.fadeIn(0.5)` | To black and back, screens and all. |

A shake, a flash and a zoom together are easier as a [moment](moments.md).

## Tips and common problems
- **Problem:** the game shows the wrong place. **Why:** another camera is **Active**. **Fix:** tick the one you want.
- **Problem:** the camera shows outside the room anyway. **Why:** the player started outside every area, or the area is smaller than what the camera shows. **Fix:** make the area at least as big as the blue frame, which is 20 by 11.25 units in a new project.

## Related
- [Draw order](draw-order.md)
