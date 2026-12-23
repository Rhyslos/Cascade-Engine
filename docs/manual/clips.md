# Animations and hitboxes

> Animate a picture frame by frame: walking, jumping, a sword's swing, and the moment it hits.

## When to use it
For characters and anything else drawn as a row of pictures that play one after another. For pictures that turn on joints, see [Skeletons](skeletons.md).

## How to use it
1. In the Library, right-click the picture with the frames and choose **Make animations**. The animations open on a tab, showing the picture's frames.
2. Check **Columns** and **Rows**: how many frames there are across and down. A picture that's cut in a [sprite sheet](sprite-sheets.md) already is shown as it's cut.
3. Drag over the frames of the first animation, or click them in order, then **Add frames**.
4. Double-click its name to change it: `Walk`.
5. Click **+** over **Animations** for the next: `Idle`, `Jump`. The **+** after its frames picks them from the sheet.
6. Press `Ctrl + S`.
7. In the level, pick the entity. On its **Look** card, choose the file under **Animations**, and what it **Plays** first.

![The Animations page](pictures/clips.png)
A swing in four frames. The red box is its hitbox, on for frames 2 and 3.

`←` and `→` step through the frames. Right-click a frame to take it out, or to have it **show for** more steps, such as the moment before a big swing.

## Facing four or eight ways
Most sheets have a row for each direction.

1. As you pick frames, drag over all of the rows at once, with **Each row is a direction** ticked.
2. Say which way the **First row** faces, and whether the rows go **Clockwise** from there. A single row is changed beside it.
3. Look at **How it plays**: every direction walks in a ring, as it points.
4. Click **Add frames**. On the page, click a direction in the ring to see its frames.

A character **seen from above** then turns as it walks: on its **Character** card, tick **Faces the way it walks**, and choose the **Walking** and **Standing** animations.

## Settings
| Setting | What it does |
|---|---|
| **Speed** | Frames a second. |
| **Loops** | Untick it for something done once, such as a swing. |
| **Faces** | **One way**, **Four ways** or **Eight ways**, each with its own frames. One way is enough for a platformer: mirror the entity. |
| **Mirror right for left** | Left shows the frames for right, mirrored. Off at first: leave it off for a character that isn't the same on both sides. |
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
