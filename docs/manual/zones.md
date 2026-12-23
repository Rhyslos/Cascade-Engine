# Zones

> A place that blocks nothing and notices what comes in and goes out.

## When to use it
For anything that happens when something is *there*: a coin to pick up, spikes, a door, a villager to talk to, the range an enemy sees.

## How to use it
1. Pick an entity, or make an empty one, and choose **+ Component › Zone**.
2. Choose its **Shape**: a **Box**, a **Circle**, or **Freeform**. For Freeform, click its corners in the view, and click the first again to close it.
3. Tick the **Layers** it notices.
4. Say what happens, in code or with a [link](links.md).

![A zone over spikes](pictures/zone.png)
The teal box over the spikes is their zone.

```cas
import Entity, Tag from "game";

module Secret {
    link entity.Entered: found;
    link entity.Exited: left;
    method found(Entity who) {
        is who.hasTag(Tag.Player)? then {
            entity.visible: false;
        }
    }
    method left(Entity who) {
        entity.visible: true;
    }
}
end
```

This hides a wall while the player is behind it.

- **`entity.Entered`** and **`entity.Exited`** carry what came in or went out.
- **`entity.inside()`** lists everything in it now, for things that go on, such as fire that burns as long as you stand in it.
- What walked in hears **`entity.EnteredZone`** and **`entity.LeftZone`** too, so one piece of code on the player can hear every zone.

While the game plays, the zone's card lists what's **inside now**, by name.

## Tips and common problems
- **Problem:** the zone notices nothing. **Why:** it notices other entities' **box** colliders, on its layers. **Fix:** give the player a box collider, on one of them.
- **Problem:** an enemy's zone notices the ground. **Why:** it doesn't: tile maps and lines never count. Look for a crate or another enemy. **Fix:** ask `who.hasTag(Tag.Player)`.

## Related
- [Colliders](colliders.md)
- [Trigger zones](../game-code.md#trigger-zones), in code
