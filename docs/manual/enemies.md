# Enemies

> Enemies that patrol, hurt, see the player and give chase, and things that shoot.

## When to use it
Start from the **Walking enemy** template, and add what your enemy needs. Each piece here is a component of its own, so they can be put together.

## How to use it

### One that patrols
- **Create › Entity › Walking enemy** walks, and turns at walls and edges.
- One that always goes the same way can follow a [path](paths.md), with no code.

### One that hurts
Give it a [zone](zones.md) a little bigger than itself, and put `Hurts` from [the first level](first-level.md#8-a-slime-that-hurts) on it. The [recipes](../recipes.md#hazards) have one that goes on hurting for as long as you touch it.

### An enemy that thinks
A state for each thing it can be doing keeps this easy to read:

```cas
import Entity, Tag, World from "game";

state Doing = [Wait, Chase, Rest];

module Hunter {
    state: Doing.Wait;
    float sees: 6 (0..20, "How far away it notices the player");
    float speed: 3 (0..20, "How fast it runs");
    update Wait {
        is player() != nothing? then {
            state: Doing.Chase;
        }
    }
    update Chase {
        Entity prey: player();
        is prey == nothing? then {
            state: Doing.Rest;
            return;
        }
        float way: either prey.position.x < entity.position.x? -1 or 1;
        entity.mirrored: way < 0;
        entity.move([way * speed, -8] * delta);
    }
    update Rest {
        is stateTime > 1? then {
            state: Doing.Wait;
        }
    }
    method Entity player() {
        Entity near: World.nearest(entity.position, Tag.Player);
        is near == nothing || near.position.distanceTo(entity.position) > sees? then {
            return nothing;
        }
        return near;
    }
}
end
```

- Only the `update` of the option it's in runs.
- `stateTime` is how long it's been in it, in seconds.
- `enter Chase { … }` and `exit Chase { … }` run once, as it starts and stops: the place for a sound, or a "!" over its head.

### One that doesn't see through walls
```cas part
method bool canSee(Entity prey) {
    Hit hit: entity.lineTrace(entity.position + [0, 0.5], prey.position + [0, 0.5]);
    return hit == nothing || hit.entity == prey;
}
```

A **line trace** follows a line and tells what it meets first. Turn on **Show › Line traces** to see them while the game runs.

## Shooting
1. Make a saved entity called `Arrow`: a picture, a small box collider, and **+ Component › Projectile**.
2. On its card, set its **Speed**, how far it **Goes at most**, and the **layers** it hits.
3. Make one in code, and turn it the way it should fly:

```cas
import Entity, EntityFile, Tag, World from "game";

module Archer {
    float pause: 2 (0.2..10, "Seconds between shots");
    init {
        every pause {
            shoot();
        }
    }
    method shoot() {
        Entity target: World.nearest(entity.position, Tag.Player);
        is target == nothing? then {
            return;
        }
        Entity arrow: World.make(EntityFile.Arrow, entity.position + [0, 0.5]);
        Vector2 way: target.position - entity.position;
        arrow.turn: Maths.atan2(way.y, way.x);
    }
}

module Arrow {
    link entity.Hit: hit;
    method hit(Entity what) {
        print("the arrow hits something at {what.position}");
    }
}
end
```

A projectile flies the way it's turned: 0 is right, and 90 is up. It goes away by itself when it hits something, or has flown far enough.

> **Good to know:** put the player's arrows and the enemies' on different [layers](colliders.md#layers), so nobody shoots their own side.

## Tips and common problems
- **Problem:** enemies push each other about. **Fix:** put them on a layer they don't share with each other, but do share with the ground.
- **Problem:** the enemy falls through the ground. **Why:** it has no collider, or shares no layer with the ground.
- **Problem:** a hundred enemies make the game slow. **Fix:** let each look for the player four times a second with `every 0.25 { … }`, not every tick.

## Related
- [Health, coins and a HUD](health-coins-hud.md)
- [Projectiles](../game-code.md#projectiles) and [line traces](../game-code.md#line-traces) in game code
