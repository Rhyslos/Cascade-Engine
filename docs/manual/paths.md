# Paths

> Draw a route, and have something go along it: a moving platform, a guard, a cloud.

## When to use it
For anything that always goes the same way. For an enemy that decides for itself, see [Enemies](enemies.md).

## How to use it
**The quick way:** **Create › Entity › Moving platform** has both parts, ready to change.

**By hand**
1. Choose **Create › Path**.
2. Click its points in the view. `Enter` ends it. Clicking the first point instead makes it go round.
3. Pick what should follow it, choose **+ Component › Follows a path**, and choose the path on its card.

![A path in the view](pictures/path.png)
The purple line is a lift's path, from 1 to 2.

Drag a point to move it. The **+** between two points adds one, and `Delete` takes the picked one away.

## Settings
| Setting | What it does |
|---|---|
| **Path** | Which path it follows. |
| **Speed** | Units a second. |
| **Goes** | **Back and forth**, **Round**, or **Once**. |
| **Starts at** | How far along it starts. A ring in the view shows where. |
| **Waits** | How long it stops at each point. |

**For a platform to stand on**, give it a box collider and tick **Carries what stands on it**.

## In code
```cas
import Entity from "game";

module Lift {
    init {
        entity.pathPaused: true;
    }
    method call(Entity who) {
        entity.pathPaused: false;
    }
}
end
```

This lift waits until something calls it. With a [link](links.md) from a zone's **Entered** to `call`, it goes when the player steps on.

## Tips and common problems
- **Problem:** the path moves away with what follows it. **Why:** it's a child of it. **Fix:** put the two side by side in the Level list.
- **Problem:** the player slides off the platform. **Fix:** tick **Carries what stands on it**, on the platform's Collider card.

## Related
- [Paths in game code](../game-code.md#paths)
