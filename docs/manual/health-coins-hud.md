# Health, coins and a HUD

> Count things, take away hearts, and show both on the screen.

## When to use it
When the player should know how they're doing. This builds on [your first level](first-level.md), but works in any game.

## How to use it

### Keep the numbers in one place
A [screen](screens.md) reads from a **single module**. Make one with **+ Code for the whole game**, and call it `Stats`:

```cas
export event HeartsGone();

export single module Stats {
    int coins: 0;
    int hearts: 3;
    int mostHearts: 3;
    method hurt(int much) {
        hearts: Maths.max(hearts - much, 0);
        is hearts == 0? then {
            send HeartsGone();
        }
    }
    method heal(int much) {
        hearts: Maths.min(hearts + much, mostHearts);
    }
}
end
```

It's kept from level to level, so the hearts you lose stay lost.

### Show them
1. Choose **File › New screen…**, and call it `Hud`. Tick **Stays when the level changes**.
2. Click the **+** over **Elements** and choose **Bar**. Its **Value** is `Stats.hearts`, and its **Most** is `Stats.mostHearts`.
3. Add a **Text** the same way. Its **Words** are `{Stats.coins} coins`. Write `{Stats.coins:000}` for `007`.
4. Press `Ctrl + S`.
5. In the first level, press `Esc`, and add the screen with **+ Screen**.

### Coins
The **Coin** template counts by itself, in `CoinCount.total`. To count in `Stats`, change its code (**Open code** on its card):

```cas
import Entity, Sound, SoundFile, Tag from "game";
import Stats from "Stats";

module Coin {
    int worth: 1 (1..100, "What it's worth");
    link entity.Entered: touched;
    method touched(Entity who) {
        is who.hasTag(Tag.Player)? then {
            Stats.coins +: worth;
            Sound.play(SoundFile.Coin);
            entity.remove();
        }
    }
}
end
```

### Spikes
On an entity with a zone over the spikes:

```cas
import Entity, Tag from "game";
import Stats from "Stats";

module Spikes {
    link entity.Entered: touched;
    method touched(Entity who) {
        is who.hasTag(Tag.Player)? then {
            Stats.hurt(1);
            who.push([0, 14]);
            who.flash: [1, 0.2, 0.2, 0.8];
        }
    }
}
end
```

### When the hearts are gone
Anything can listen for `HeartsGone`. This starts the level over, and goes anywhere there's one of it, such as on the player:

```cas
import LevelFile, World from "game";
import HeartsGone, Stats from "Stats";

module StartOver {
    LevelFile level: LevelFile.Main;
    link HeartsGone: again;
    method again() {
        Stats.hearts: Stats.mostHearts;
        World.changeLevel(level);
    }
}
end
```

> **Good to know:** the [recipes](../recipes.md) have health that *anything* can have, not only the player, and checkpoints to come back to. They're whole files to copy into your project.

## Tips and common problems
- **Problem:** the bar is empty. **Why:** **Most** is empty, or 0. **Fix:** write `Stats.mostHearts` in it.
- **Problem:** the player stays red. **Why:** a flash lasts until code ends it. **Fix:** `after 0.15 { who.flash: nothing; }`.

## Related
- [Screens](screens.md)
- [Levels and saving](levels-and-saving.md)
