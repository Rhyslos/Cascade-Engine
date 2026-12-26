# Physics: things that fall and stack

> Crates that tumble and pile up, balls that roll, and a hero who pushes them.

## When to use it
Give a **Body** to whatever should be moved by what happens to it: crates, barrels, balls, a door that's knocked open. Walls and ground need no body: a [collider](colliders.md) is enough. The hero is best as a [Character](character.md), which moves by rules made for jumping and still pushes, rides and stands on bodies.

To see all of it in one level, open the sample `samples/yard`:

![The sample yard, playing](pictures/yard-playing.png)
Pushing a pile of crates across the yard.

## How to use it
1. Choose **Create › Entity** and pick **Crate**, **Ball** or **Barrel**. Or give an entity a collider, and choose **+ Component › Body**.
2. Put it over some ground, and press Play. It falls.
3. Choose what it's **made of** on its Collider card: a **Material**, such as Wood or Rubber.

![A pile of crates in the view](pictures/crates.png)
Crates, a ball and a seesaw, before Play.

Its collider is its shape: a crate is a Box, a ball a Circle, a barrel lying down a Pill, and anything else a Freeform shape, which **Trace its picture** draws for you. A child with a collider and no body of its own is part of its parent's body, so a cart is one thing.

> **Good to know:** right-click bodies in the view and choose **Let it settle**. They fall and come to rest where they'd lie, while everything else holds still, so a heap in your level starts as a heap. `Ctrl + Z` takes it back.

## How it moves
| Moves | What it's for |
|---|---|
| **Falls** | It falls, and is pushed about by what it meets. |
| **By hand** | Code, a path or an animation moves it. It pushes what's in its way, and nothing pushes it: a lift, a press. |
| **Still** | It never moves. |

## Settings
![The Body card](pictures/body-card.png)
A crate's collider, made of Wood, and its body.

| Setting | What it does |
|---|---|
| **Weight** | From its size and its material until you set one. Heavy things are hard to push, and knock light ones away. |
| **Gravity** | Its share of the world's: 0 floats, 0.5 drifts down, under 0 rises. |
| **Slows**, **Spin slows** | Slows it in the air, as thick air would. |
| **Drags** | Slows it on the floor of a game seen from above. |
| **Held** | Never turned, or never moved across or up and down. |
| **Always pushed** | A push that never stops: a rocket. |
| **Fast** | Never skips past other bodies: for a bullet or a small quick ball. Nothing skips through walls, ticked or not. |
| **Balances at** | Where its middle of weight is. Low down, a toy rights itself. |

The world's gravity is in **File › Project settings › Physics**. It's 50 down as made, which suits a platformer. A game seen from above wants 0 and 0.

## Materials
A material says how something grips, bounces and weighs, and what's felt and heard as it's hit. Make them in **File › Project settings › Materials**: **Add the ready-made ones** gives Ice, Metal, Rubber, Stone and Wood.

- **Grip:** 0 is ice, 1 rubber. A character slides on anything under 0.4.
- **Bounce:** 0.5 comes back a quarter as high, 1 all the way.
- **Carries along:** a conveyor belt.
- **Soft, middling and hard hits:** each plays a [moment](moments.md) with its sound and dust. **Slides** is a sound that goes on while it's dragged.

Tiles have materials too, on their sheet's **Collision** tab, so a crate slides from stone onto ice.

## Looking back
Press **Pause** while playing, and a bar shows the last ten seconds. Drag along it to see what happened, tick by tick. **Let the physics go on** plays on from there without your code.

## In code
```cas
import Entity, Bump from "game";

module Barrel {
    link entity.Bumped: bumped;
    init {
        entity.knock([6, 4]);
    }
    method bumped(Entity other, Bump how) {
        is how.speed > 12? then {
            entity.breakApart();
        }
    }
}
end
```

`entity.moving` is how fast it goes, to read or to set. Everything else is in [Bodies](../game-code.md#bodies).

## Tips and common problems
- **Problem:** something falls through the ground, or two things don't touch. **Fix:** in code, `print(entity.whyApart(other));` says why in words: no layer in common, a body switched off, and so on.
- **Problem:** a character walks through crates or can't stand on them. **Why:** the project is on **Legacy** movement, as projects from before there were bodies are. **Fix:** **File › Project settings › Physics**, and set **Movement** to **Full**.
- **Problem:** a crate can't be pushed. **Why:** it weighs more than the character's **Pushes**. **Fix:** change either.
- **Problem:** a thing you move by setting `entity.position` jumps through others. **Why:** setting its place puts it there. **Fix:** set `entity.moving`, or use `entity.glideTo(…)`.

## Related
- [Joints: doors, bridges and carts](joints.md)
- [Wind, water and blasts](areas.md)
- [Breaking things](breaking.md)
