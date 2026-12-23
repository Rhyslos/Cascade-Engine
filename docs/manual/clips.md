# Animations and hitboxes

> Animate a picture frame by frame: walking, jumping, a sword's swing, and the moment it hits.

## When to use it
For characters and anything else drawn as a row of pictures that play one after another. For pictures that turn on joints, see [Skeletons](skeletons.md).

## How to use it
1. Make a [sprite sheet](sprite-sheets.md) of the frames, and save it.
2. In the Library, right-click the sheet and choose **Make animations**. The animations open on a tab.
3. Name the first animation: `Idle`.
4. Under the picture, click **+** and choose its frames in order.
5. Click **+** over **Animations** for the next: `Run`, `Jump`.
6. Press `Ctrl + S`.
7. In the level, pick the entity. On its **Look** card, choose the file under **Animations**, and the animation it starts with.

![The Animations page](pictures/clips.png)
A swing in four frames. The red box is its hitbox, on for frames 2 and 3.

`←` and `→` step through the frames. Right-click a frame to take it out, or to have it **show for** more steps, such as the moment before a big swing.

## Settings
| Setting | What it does |
|---|---|
| **Speed** | Frames a second. |
| **Loops** | Untick it for something done once, such as a swing. |
| **Faces** | **One way**, **Four ways** or **Eight ways**, each with its own frames. One way is enough for a platformer: mirror the entity. |
| **Frame events** | A name code hears as a frame comes: a foot landing, for its sound. |
| **Looks** | Other pictures with the same pieces, such as the same knight in red, each with a name code can use. |

## Playing them in code
Setting the animation that's playing already changes nothing, so it can be said every tick:

```cas
import Action, Animation, Input from "game";

module Animate {
    bool swinging: false;
    link entity.AnimationEnded: done;
    update {
        is Input.isPressed(Action.Attack)? then {
            swinging: true;
            entity.animation: Animation.Slash;
        }
        is swinging? then {
            return;
        }
        Vector2 move: Input.axis(Action.Move);
        is not entity.isOnGround()? then {
            entity.animation: Animation.Jump;
        } or is move.x != 0? then {
            entity.animation: Animation.Run;
        } or {
            entity.animation: Animation.Idle;
        }
    }
    method done(Animation animation) {
        swinging: false;
    }
}
end
```

`entity.AnimationEnded` is heard when an animation that doesn't loop comes to its end.

## Hitboxes
A hitbox is a box that's only there on the frames you choose, so a sword hits when it looks as if it does.

1. On the animation, click **+ Hitbox**.
2. Drag its edges on the frame.
3. Click its strip under the frames to turn it on or off for each.
4. On its card, name it, and tick the **layers** it hits.

It strikes each thing once a swing, and code hears it:

```cas
import Entity, Hitbox from "game";
import Health from "Health";

module Sword {
    link entity.Struck: struck;
    method struck(Entity what, Hitbox with) {
        Health health: what.get(Health);
        is health != nothing? then {
            health.hurt(1);
        }
    }
}
end
```

`Health` is one of the [recipes](../recipes.md#health).

## Tips and common problems
- **Problem:** the character jumps about between frames. **Why:** its pieces have different sizes. **Fix:** cut every frame the same size, with the feet at the same height.
- **Problem:** a hitbox hits nothing. **Why:** it hits box colliders, on the layers ticked on its card. **Fix:** give the enemy a box collider, on one of those layers.

## Related
- [Animations in game code](../game-code.md#animations)
- [Enemies](enemies.md)
