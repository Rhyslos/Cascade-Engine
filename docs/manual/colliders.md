# Colliders

> What blocks what: walls, ground, platforms and slopes.

## When to use it
Give a collider to everything that's solid, and to everything that bumps into solid things. To only *notice* something without blocking it, use a [zone](zones.md).

## How to use it
1. Pick the entity, and choose **+ Component › Collider**.
2. Choose its **Shape**:

| Shape | What it's for |
|---|---|
| **Box** | Characters, crates, doors. |
| **Circle**, **Pill** | Balls, wheels and barrels. A pill is a box with round ends, good for a character who shouldn't catch on edges. |
| **Freeform** | Any shape, drawn point by point, with holes if it needs them. **Trace its picture** draws it for you, and **Hollow it out** makes it a cup or a cave. |
| **Line** | Hills and slopes: ground drawn from point to point, stood on from above. |
| **Tiles** | A tile map's painted cells. |

3. Shape it in the view. Drag a box's edges, or a shape's points. The **+** between two points adds one, and `Delete` takes the picked one away.

A character's box should be a little narrower than its picture, so it doesn't catch on corners.

## Settings
| Setting | What it does |
|---|---|
| **Size**, **Offset** | How big the box is, and where its middle is from the entity's feet. |
| **Turns with its entity** | Turned as the entity is. Without it, the shape stays upright. A body always turns. |
| **Round corners** | Rounds a box's or a shape's corners, so it rolls and slides over edges. |
| **One-way** | Solid only from above: jump up through it, and land on it. |
| **Carries what stands on it** | What stands on it moves along with it, as on a moving platform. |
| **Walked over (a floor)** | On a tile map: the tiles that don't block. |
| **Material** | What it's made of: how it grips, bounces, weighs and sounds. See [materials](physics.md#materials). |
| **Layers** | What it meets. |
| **Never meets** | Tags it passes through, whatever its layers. |

## Layers
Each collider is on one or more of 16 layers, and two things meet only if they share one. It's how enemies walk through each other, but not through the ground:

- the ground on layers 1 and 2;
- the player on layer 1;
- the enemies on layer 2.

Name them in **File › Project settings › Layers**, and rest the pointer on a square to see its name.

## Tips and common problems
- **Problem:** the player catches on the ground. **Why:** its box starts under the ground's edge. **Fix:** stand its feet on the grass, and check the box with **Show › Every collider**.
- **Problem:** two things pass through each other. **Why:** they share no layer, or neither moves with `move` or a Character. Setting `entity.position` in code puts a thing somewhere, whatever is in the way. **Fix:** move it with `entity.move(…)`. In code, `entity.whyApart(other)` says why in words.
- **Problem:** the player can't walk up a slope. **Why:** it's too steep. **Fix:** **File › Project settings › Physics**.

## Related
- [Character](character.md)
- [Physics](physics.md), for what falls and is pushed
- [Moving against colliders](../game-code.md#moving-against-colliders), in code
