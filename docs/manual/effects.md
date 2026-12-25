# Effects

> Particles: sparks, smoke, dust, falling leaves, rain and snow.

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
| **Where** | Where each starts: at a point, anywhere in a box, or anywhere the camera sees. |
| **Particle** | How long each lives, how fast and which way it goes, and how big it is. Each picks its own between two numbers. |
| **Gravity** | How it's pulled. Below 0 falls, above 0 rises, as smoke does. |
| **Sway** | How far they drift to each side, and how long there and back takes. |
| **Colour over life** | Its colour from birth to death. A see-through end makes it fade away. |
| **Size over life** | How big each is as it starts and as it ends. |
| **Hits the ground** | Whether they land on what's solid, and then bounce, stay or go. |
| **Starts another** | Another effect, started as each one starts, hits something or ends. |
| **Trail** | A soft streak behind each one. |
| **Look** | A square, a soft dot, or a picture of yours. **Long** stretches it along the way it goes. |

At the top, choose how fast the preview plays and what's behind it.

**Use it**
- **On something that burns or smokes:** **+ Component › Effect** on an entity, and choose the file. It plays where the entity stands. Untick **Plays from the start**, and it waits for code to say `entity.effectOn: true;`.
- **Over the whole view:** choose **The whole view** under **Where** for rain or snow. The view stays as full wherever the camera goes, so it doesn't matter where its entity stands.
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
- **Problem:** a fire hardly glows at night. **Why:** the dark dims it with everything else. **Fix:** give its entity a **Light** too.

## Related
- [Moments](moments.md): an effect together with a shake and a sound
- [Effects in game code](../game-code.md#effects)
