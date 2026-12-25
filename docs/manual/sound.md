# Sound and music

> Play sounds, loop music, and let the player turn them down.

## When to use it
Early. A jump with a sound feels better than one without, long before the art is done.

## How to use it
1. Bring in `.wav` or `.ogg` files with **File › Import…**. Double-click one to hear it.
2. **A level's music:** press `Esc` so nothing is picked, and choose it under **Music**, with its **Volume**.
3. **Sounds** are played in code:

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
| `Sound.playMusic(SoundFile.Battle)` | Loops it as the music. The music before it fades out. |
| `Sound.stopMusic()` | Ends the music. |
| `Settings.setVolume(0.5)` | How loud everything is. It's kept until the next time the game is played. |

The first three can take a volume after the sound: `Sound.play(SoundFile.Click, 0.5)` is half as loud. `playMusic` can take a fade after that, in seconds.

## Tips and common problems
- **Problem:** the same music starts over in the next level. **Why:** the next level has other music, or code stops it. **Fix:** give both levels the same music, and it plays on.
- **Problem:** a sound isn't heard. **Why:** it's played too far away: more than a view's width, unless you changed it. **Fix:** use `Sound.play`, or make **Heard up to** bigger in **File › Project settings › Sound**.

## Related
- [Sound in game code](../game-code.md#sound)
