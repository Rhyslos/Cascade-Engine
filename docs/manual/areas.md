# Wind, water and blasts

> Places that push what's in them, ropes and grass that bend, and explosions.

## When to use it
For a fan that lifts the hero, a pool to swim in, a room without gravity, a magnet, or a swamp that slows everyone.

## How to use it
1. Choose **Create › Entity**, and give it **+ Component › Area**. It comes with a [zone](zones.md): shape that in the view.
2. Choose what it **Does**.

| Does | What happens in it |
|---|---|
| **Wind** | Blows things along, by the side they turn to it. A plank flies where a stone stays. |
| **Gravity** | Things fall this way instead. 0 and 0 is weightless. |
| **Pull** | Pulls towards its point, or pushes away with a strength under 0. |
| **Thick air** | Slows whatever goes through: mud, or cobwebs. |
| **Water** | Floats what weighs less than it does. A character swims, and a jump is a stroke. |

![A fan's wind in the view](pictures/wind.png)
Wind blowing up from a fan, and a breeze across the flag. The arrows show which way.

3. Under **What it moves**, untick **Characters too**, or choose tags. A magnet is a Pull that moves only what's tagged Iron.

Water draws itself, whatever shape its zone has, with a line along its top that ripples as things go in. Untick **Drawn, with ripples** to draw your own. Its **Splash** is a [moment](moments.md).

> **Good to know:** weight decides what floats. Wood weighs 0.7 for each square unit, and water 1 as made, so a crate floats seven tenths under.

## Ropes, vines, grass and flags
**+ Component › Strands** draws things that hang or grow. **Make it** Rope, Grass or Cape to start from. They're drawn in two colours, or with a **Picture** along them: a chain's link again every unit, or a flag's whole picture spread over it. They bend in the wind and as things go past.

They're for looks alone: nothing stands on them or is held by them. For a rope that holds something, use the **Chain** in Create.

## Blasts
A blast is one call. It pushes everything near, breaks what's breakable, and what's behind a wall is sheltered:

```cas
import World, Moments, Moment from "game";

module Bomb {
    init {
        after 2.0 {
            World.blast(entity.position, 4, 14);
            Moments.play(Moment.Bang, entity.position);
            entity.remove();
        }
    }
}
end
```

## Tips and common problems
- **Problem:** the wind doesn't lift the player. **Fix:** make it stronger, not faster. It never blows anything past its own speed, and its strength is how hard it takes hold.
- **Problem:** two gravities in one place. **Fix:** the higher **Goes first** is felt.

## Related
- [Physics](physics.md)
- [Areas in game code](../game-code.md#areas-water-and-blasts)
