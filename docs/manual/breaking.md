# Breaking things

> Vases that shatter, walls that come down, and people who fall limp.

## When to use it
For anything a hit should break: crates, windows, a cracked wall. And for whoever is hit.

## Break an entity
1. Give it a [collider](colliders.md): that's the shape that breaks.
2. Choose **+ Component › Breaks**.

| Setting | What it does |
|---|---|
| **Bits** | How many it breaks into. Each wears its own part of the picture. |
| **Broken by a hit** | **As hard as** is the weight times how fast it stops. A weight of 1 falling 4 units is 20. |
| **Flies apart** | How fast the bits go. |
| **Lies for** | How long they lie before they fade. 0 is for good. |
| **Its bits break too** | Once more, into smaller ones. |
| **Moment** | What's seen and heard as it breaks. |

![The card](pictures/breaks-card.png)
A glass block that a hard knock breaks into nine.

It's gone once it breaks, and `Broken` is sent just before.

## Break tiles
On the sprite sheet's **Collision** tab, give a tile a strength in **Breaks at**. A hit that hard, or a blast, breaks it out of the map. A piece bigger than one cell breaks as a whole. Whatever is left hanging on nothing but breakable tiles comes down in one piece.

## Fall limp
Anyone with a [skeleton](skeletons.md) can go limp, and get up again:

```cas
import Entity, Hitbox from "game";

module Knocked {
    link entity.StruckBy: struck;
    method struck(Entity attacker, Hitbox with) {
        is entity.isLimp()? then {
            return;
        }
        entity.push([-8, 6]);
        entity.goLimp();
        after 1.5 {
            entity.getUp();
        }
    }
}
end
```

Each bone becomes a body, from the pose and the speed it had. `entity.stagger(Bone.Hero.Body, [-6, 0])` only bends it with the blow, for a hit that doesn't fell them.

How far each bone bends while limp, how thick it is, and how much a tail or hair **Jiggles** as it moves, are on the Skeleton page.

## Tips and common problems
- **Problem:** nothing breaks. **Fix:** lower **As hard as**. Printing `how.strength` in `Bumped` shows how hard it's hit.
- **Problem:** a tile won't break. **Why:** its strength is 0, which is never, or more than anything hits it with. **Fix:** lower **Breaks at** on its sheet's Collision tab.

## Related
- [Physics](physics.md)
- [Breaking in game code](../game-code.md#breaking)
