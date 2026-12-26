# Joints: doors, bridges and carts

> Hold things together: a door on its hinge, a wheel on its cart, a lamp on its chain.

## When to use it
When one thing should move with another and still move by itself. If it should simply go along, make it a child instead.

## How to use it
1. Try the ready-made ones first: **Create › Entity**, then **Door**, **Seesaw**, **Bridge**, **Chain**, **Cart**, **Lift** or **Swinging axe**.
2. To make your own, give an entity a [body](physics.md), and choose **+ Component › Joint**.
3. Choose its **Kind**, and what it's **Joined to**. Joined to nothing, it's held by a place in the world.
4. Drag the joint's two ends in the view.

| Kind | What it's for |
|---|---|
| **Pin** | Turns about one point: a hinge, a seesaw, a chain's link. |
| **Rod** | Stays as far apart as it is. |
| **Rope** | Goes no farther apart than it's long, and may be nearer. |
| **Elastic** | A spring: goes back to how long it is. |
| **Slider** | Slides along a line without turning: a lift, a drawer. |
| **Weld** | Held as one thing. With springs, it gives a little. |
| **Wheel** | Turns freely, and gives along a line, as a car's does. |
| **Pull** | Is pulled to its place, no harder than you say. |

## Settings
![The Joint card](pictures/joint-card.png)
A seesaw: pinned at its middle, and tipping 16 degrees each way.

| Setting | What it does |
|---|---|
| **Limits** | How far it goes each way: a door that opens a quarter of the way round. |
| **Motor** | Turns or slides it by itself, at a speed and with a strength. |
| **Springs** | How it springs back: how many times a second, and how soon it stops. |
| **Breaks at** | How hard a pull breaks it. A weight of 1 hanging still pulls with 50. |
| **The two still block each other** | Joined things pass through each other until this is ticked. |

An entity has one joint. For more on one body, give it children, each with a joint and no body.

## Carrying and throwing
Carrying needs no joint, only code. This picks up the nearest thing tagged Loose, and throws it:

```cas
import Entity, World, Input, Action, Tag from "game";

module Hands {
    update {
        is not Input.isPressed(Action.Fire)? then {
            return;
        }
        is entity.carried() != nothing? then {
            entity.toss([12, 8]);
            return;
        }
        Entity thing: World.nearest(entity.position, Tag.Loose);
        is thing != nothing && thing.position.distanceTo(entity.position) < 1.5? then {
            entity.carry(thing, [0, 1.5]);
        }
    }
}
end
```

What's carried is pulled along, not glued on, so a wall stops it. If it's left too far behind, it's let go of, and `Dropped` is sent.

## Tips and common problems
- **Problem:** a chain stretches or shakes. **Why:** something very heavy hangs from very light links. **Fix:** make the links heavier. Problems says so when the difference is large.
- **Problem:** a rope tied to the player doesn't hold them. **Why:** a joint never moves someone who walks. **Fix:** give a character a Body as well, and it's moved like any other.
- **Problem:** a door stands still. **Why:** its frame is in the way. **Fix:** put them on different [layers](colliders.md#layers).

## Related
- [Physics](physics.md)
- [Joints in game code](../game-code.md#joints-and-carrying)
