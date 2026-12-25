# Sound and music

> Make a sound, place one in the level, loop music, and let the player turn them down.

## When to use it
Early. A jump with a sound feels better than one without, long before the art is done.

## How to use it
**From recordings**
1. Bring in `.wav` or `.ogg` files with **File › Import…**. Double-click one to hear it.
2. To play it with a little difference each time, right-click it and choose **Make a sound from it**. Files numbered beside it, such as `step_01` to `step_05`, come along, and one is picked each time.

**Made here, with no recording**
1. Choose **File › New sound…** and name it. A name such as `Jump` or `Laser` starts as one.
2. Click a kind: **Coin**, **Jump**, **Hit**, **Bang**, **Laser**, **Power**, **Click** or **Splash**. **Another one** gives the same kind, a little different.
3. Drag the sliders. You hear it each time you let go.
4. Press `Ctrl + S`.

![A sound's page](pictures/sound.png)
A jump made with six sliders. At the top right is the line of code that plays it: a click copies it.

## Settings of a sound
| Setting | What it does |
|---|---|
| **Pitch off**, **Quieter by** | How far each play may differ, so footsteps don't sound like a machine. |
| **In a row** | **Higher** climbs while it's played again and again, as coins picked up in a row do. |
| **Goes on until it's stopped** | It loops: an engine, a fire. |
| **Most at once**, **At least** | How many may play together, and how far apart. Past that the quietest gives way. |

For recordings there's also **Trim the silence** and **Make equally loud**, and for music, marks that say what plays once and what goes over and over.

## Playing it
- **With an animation:** on the [Animations page](clips.md), click under a frame and choose a sound: a footstep as the foot lands.
- **In the level:** drag a sound into the view, or use **+ Component › Sound**. It's heard near its entity: a river, a fire. **Now and then** plays it once in a while, as a bird sings. Give the entity a [zone](zones.md) to hear it all over a place. **Listen**, at the top of the view, plays the level's sounds while you build.
- **A level's music:** press `Esc` so nothing is picked, and choose it under **Music**, with its **Volume**.
- **In code:**

```cas
import Sound, SoundFile from "game";

module JumpSound {
    link entity.Jumped: jumped;
    method jumped() {
        Sound.playAt(SoundFile.Jump, entity.position);
    }
}
end
```

| In code | What it does |
|---|---|
| `Sound.play(SoundFile.Click)` | Plays it the same everywhere: a menu, a pickup. |
| `Sound.playAt(SoundFile.Bang, place)` | Plays it at a place: quieter further away, and to the left or right. |
| `Sound.stopSound(SoundFile.Engine)` | Stops it wherever it's playing. |
| `Sound.playMusic(SoundFile.Battle)` | Loops it as the music. The music before it fades out. |
| `Sound.stopMusic()` | Ends the music. |
| `entity.soundOn: false;` | Turns off the sound placed on an entity. |

`play`, `playAt` and `playMusic` can take a volume after that: `Sound.play(SoundFile.Click, 0.5)` is half as loud. `playMusic` can take a fade after the volume, in seconds, and so can `stopSound` and `stopMusic`.

**A sound that goes on** plays until you stop it, or until the game goes to another level:

```cas
import Action, Input, Sound, SoundFile from "game";

module Boost {
    update {
        is Input.isPressed(Action.Boost)? then {
            Sound.playAt(SoundFile.Engine, entity.position);
        }
        is Input.isReleased(Action.Boost)? then {
            Sound.stopSound(SoundFile.Engine, 0.2);
        }
    }
}
end
```

## An options screen
**File › Project settings › Sound** has **Make the screen**. It makes a screen where players set the volumes, full screen, shaking, flashes and the rest for themselves. `OptionsScreen.open()` shows it. It's an ordinary [screen](screens.md) and an ordinary code file, yours to change, and what a player chooses is kept until the next time they play.

The same page says how loud the whole game is made, how long music takes to change, and what music does while someone talks.

## Tips and common problems
- **Problem:** the same music starts over in the next level. **Why:** the next level has other music, or code stops it. **Fix:** give both levels the same music, and it plays on.
- **Problem:** a sound isn't heard. **Why:** it's played too far away: more than a view's width, unless you changed it. **Fix:** use `Sound.play`, or make **Heard up to** bigger in **File › Project settings › Sound**.
- **Problem:** you can't tell why a sound was left out. **Fix:** turn on **Sounds** in the **Console**. It says what played, and why something didn't.

## Related
- [Sound in game code](../game-code.md#sound)
- [Moments](moments.md): a sound together with a shake and a flash
