# Moments: a hit that's felt

> A shake, a flash, a freeze, sparks and a sound, made together and played with one line.

## When to use it
When something should be felt: a sword that lands, a heavy landing, a bang, the player being hurt. For decoration alone, an [effect](effects.md) is enough.

## How to use it
1. Choose **File › New moment…** and name it. One called `Hit`, `Bang` or `Hurt` starts as that.
2. Click **Play**. **Play slowly** shows each part at a fifth of the speed.
3. Drag a bar along the timeline to start it sooner or later, or its end to make it last longer. **Add**, under the timeline, adds a part.
4. Pick a part, and change it on the right.
5. Press `Ctrl + S`.

![A moment's page](pictures/moment.png)
A slime cut down: everything stops for a blink, then the picture shakes and an effect plays.

| Part | What it does |
|---|---|
| **Freeze** | Everything stops. 0.06 seconds is plenty; more than 0.1 starts to feel stuck. |
| **Slow motion** | The whole game runs at a share of its speed. |
| **Shake** | The picture shakes, dying away. |
| **Rumble** | So does the gamepad. |
| **Flash** | What it's played on turns a colour, or the whole picture does. |
| **Effect**, **Sound** | Plays one, where the moment is. |
| **Zoom**, **Pan** | The view comes closer, or leans towards it, and goes back. |
| **Push back** | Pushes what it's played on away from where the hit came from. Walls stop it. |
| **Squash** | Wider and lower for a blink, and back. |
| **Fade** | The whole picture goes to a colour and comes back. |

**Felt within** says how far from the middle of the view it still counts, so a bang far away doesn't shake the picture.

## Playing it
- **With an animation:** on the [Animations page](clips.md), click under a frame, in the **Moments** row.
- **In code:**

```cas
import Entity, Hitbox, Moment, Moments from "game";

module Struck {
    link entity.StruckBy: struck;
    method struck(Entity attacker, Hitbox with) {
        Moments.playOn(Moment.SwordHit, entity, attacker.position);
    }
}
end
```

`Moments.playOn` plays it on someone, who flashes, is squashed and is pushed away from the place you give. `Moments.play(Moment.Bang, entity.position)` plays it at a place, on nobody. Both can take a strength last: `2` for a critical hit.

## One thing at a time, in code
| In code | What it does |
|---|---|
| `World.freeze(0.06)` | Stops everything for a blink. |
| `World.slow(0.3, 1)` | Slow motion, at 0.3 of the speed, for a second. |
| `Camera.shake(0.2, 0.3)` | Shakes the picture. |
| `Input.rumble(0.5, 0.2)` | Rumbles the gamepad. |

## Tips and common problems
- **Problem:** nothing is flashed or pushed. **Why:** `Moments.play` is played on nobody. **Fix:** use `Moments.playOn`.
- **Problem:** the game feels jerky in a fight. **Why:** every small hit freezes it. **Fix:** keep **Freeze** for the hits that matter, and make it shorter.
- **Good for everyone:** some people can't play with shaking or flashes. The [options screen](sound.md#an-options-screen) has a switch for each, and every moment follows them.

## Related
- [Animations and hitboxes](clips.md#hitboxes)
- [Camera](camera.md#showing-something-else)
