# Effects

> Particles: sparks, smoke, dust and falling leaves.

## When to use it
For small things there are many of, that only decorate. An effect never changes the game.

## How to use it
1. Choose **File › New effect…** and name it. It starts as a burst of sparks, playing in the middle.
2. Click one of the cards beside it, and change its settings on the right.
3. Press `Ctrl + S`.

![An effect's page](pictures/effect.png)
The cards go from how the particles start, at the top, to how they're drawn, at the bottom.

| Card | What it says |
|---|---|
| **Burst** | How many, and whether it's once or again every so many seconds. |
| **Particle** | How long each lives, how fast and which way it goes, and how big it is. Each picks its own between two numbers. |
| **Gravity** | How it's pulled. Below 0 falls, above 0 rises, as smoke does. |
| **Colour over life** | Its colour from birth to death. A see-through end makes it fade away. |
| **Look** | A square, a soft dot, or a picture of yours. |

At the top, choose how fast the preview plays and what's behind it.

**Use it**
- **On something that burns or smokes:** **+ Component › Effect** on an entity, and choose the file. It plays where the entity stands.
- **When something happens:** in code.

```cas
import EffectFile, Effects from "game";

module Dust {
    link entity.Landed: landed;
    method landed() {
        Effects.play(EffectFile.Dust, entity.position);
    }
}
end
```

## Tips and common problems
- **Problem:** it looks different each time. **Why:** each play has new random numbers. **Fix:** tick **Baked** to keep the play the preview shows.
- **Problem:** it glows in the preview, but not in the game. **Why:** **Adds light** only shows in the preview for now.

## Related
- [Effects in game code](../game-code.md#effects)
