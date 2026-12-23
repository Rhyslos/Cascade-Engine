# Moving a player

> Read the player's keys and move an entity yourself: running, jumping, walking from above, and pointing with the mouse.

## When to use it
The ready-made [Character](character.md) suits most games, and needs no code. Write your own when your game moves in its own way: a ship, a climber, a ball.

## How to use it
1. Give the entity a **box collider**.
2. Put one of these on it with **+ Code › New code file…**
3. Take its Character away, if it has one, so the two don't fight.

### From the side: run and jump
```cas
import Action, Input from "game";

module Runner {
    float speed: 6 (0..20, "How fast it runs");
    float jump: 12 (0..30, "How fast it leaves the ground");
    float fall: 32 (0..80, "How hard it's pulled down");
    private float rising: 0;
    update {
        Vector2 move: Input.axis(Action.Move);
        rising -: fall * delta;
        is entity.isOnGround() && Input.isPressed(Action.Jump)? then {
            rising: jump;
        }
        entity.move([move.x * speed, rising] * delta);
        is entity.isOnGround() || entity.hitCeiling()? then {
            rising: 0;
        }
    }
}
end
```

`entity.move(…)` moves it as far as walls and ground let it. `rising` is how fast it goes up, and falling makes it smaller each tick. Move every tick, even when standing still: that's how it knows it's on the ground.

### From above: walk every way
```cas
import Action, Input from "game";

module Walker {
    float speed: 4 (0..20, "How fast it walks");
    update {
        entity.move(Input.axis(Action.Move) * speed * delta);
    }
}
end
```

Walking on a slant is no faster: `Input.axis` never gives more than a whole step.

### Towards the mouse
```cas
import Input from "game";

module Follower {
    float speed: 5 (0..20, "How fast it goes");
    update {
        Vector2 way: Input.pointer() - entity.position;
        is way.length() > 0.1? then {
            entity.move(way.limitLength(1) * speed * delta);
        }
    }
}
end
```

## A dash
Something extra for either kind: a burst of speed, now and then.

```cas
import Action, Input from "game";

module Dash {
    float speed: 18 (0..60, "How fast the dash is");
    Cooldown ready: 0.8;
    update {
        is Input.isPressed(Action.Dash) && ready.ready()? then {
            entity.push([either entity.mirrored? -speed or speed, 0]);
        }
    }
}
end
```

`entity.push` works with the ready-made Character. Add an action called **Dash** in [Project settings](project-settings.md#the-games-keys).

## Tips and common problems
- **Problem:** it goes through walls. **Why:** the code sets `entity.position`. **Fix:** use `entity.move(…)`.
- **Problem:** it jumps in the air, or not at all. **Why:** `isOnGround()` tells about the last `move`. **Fix:** ask before you move, and move every tick.
- **Problem:** it jitters. **Why:** a Character and your code both move it. **Fix:** keep one of them.

## Related
- [Input in game code](../game-code.md#input)
- [Moving against colliders](../game-code.md#moving-against-colliders)
