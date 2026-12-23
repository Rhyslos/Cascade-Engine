# Game code: the basics

> Give entities something to do: write components in Cas, set them in Properties, and let events tell them what happens.

## When to use it
Much of a game needs no code: characters run, platforms move, cameras follow. Code is for what's special about *your* game. It's written in **Cas**, a small language made for games. [Cas in ten minutes](cas.md) shows how it reads.

## How to use it
1. Pick an entity, and choose **+ Code › New code file…**
2. Name it after what it does: `Spin`.
3. Write it on the page that opens, and press `Ctrl + S`.
4. Press **Play**.

```cas
module Spin {
    float speed: 90 (-360..360, "Degrees a second");
    update {
        entity.turn +: speed * delta;
    }
}
end
```

The parts of it:

- **`module Spin`** is the component. A file can hold several.
- **`speed`** is a field, and a setting: it's on the Spin card in Properties. The range gives it a slider, and the words say what it does. Another entity can have another speed.
- **`update`** runs every tick, 60 times a second.
- **`delta`** is how long a tick is, in seconds. `speed * delta` is how far to turn in one.
- **`entity`** is the entity it's on.
- **`end`** is the last line of every file.

Put the same code on other entities with **+ Code**, or drag the file onto them.

## Settings
What a field is decides how it's set in Properties:

| Field | In Properties |
|---|---|
| `int lives: 3;` | A number. |
| `float speed: 5 (0..10, "How fast");` | A slider from 0 to 10, with a tip under it. |
| `bool angry: false;` | A tick box. |
| `string name: "Tom";` | Words. |
| `Colour tint: "#59A1E0";` | A colour. |
| `Vector2 place: [0, 0];` | Across and up. |
| `Animation idle: Animation.Idle;` | A list of the game's animations. The same goes for sounds, levels, tags and your own states. |
| `private int left: 0;` | Nothing: it's the code's own. |

`group "Moving";` puts the fields after it under a heading.

## When code runs
| Part | When |
|---|---|
| `init { }` | Once, as the entity starts. The settings are in place by then. |
| `update { }` | Every tick. |
| A method linked to an event | When it happens. |
| `after 2 { }` | Once, 2 seconds later. |
| `every 0.5 { }` | Again and again. |
| `exit { }` | As the entity goes away. |

## Events
Don't ask every tick whether something has happened. Let an **event** tell you:

```cas
import Entity from "game";

module Bell {
    link entity.Entered: ring;
    method ring(Entity who) {
        print("ding");
    }
}
end
```

`link` ties an event to a method. The method must take what the event carries: here, the entity that came in. Some that entities send:

| Event | When |
|---|---|
| `entity.Entered(Entity who)`, `Exited` | Something comes into its [zone](zones.md), or goes out. |
| `entity.Landed()`, `Jumped()`, `HitWall()` | It lands, jumps, or walks into a wall. |
| `entity.AnimationEnded(Animation animation)` | An animation played once is over. |
| `entity.Struck(Entity what, Hitbox with)` | Its [hitbox](clips.md#hitboxes) hits something. |
| `entity.Clicked()` | The player clicks it. |

[The whole list](../game-code.md#events) is in the reference.

**Your own events** let one part of the game tell the rest, without knowing who listens:

```cas
export event Rang(int times);

module LoudBell {
    int times: 0;
    method ring() {
        times +: 1;
        send Rang(times);
    }
}

module Dog {
    link Rang: bark;
    method bark(int times) {
        print("woof! That makes {times}");
    }
}
end
```

## Using what's in another file
A file sees only what it brings in, at its top:

- **From Cascade:** `import Entity, Input from "game";`
- **From another file of yours:** `import Health from "Health";`. It's the file's name without `.cas`, with its folder: `"code/Health"`. The other file must `export` it: `export module Health { … }`.

To reach a module on another entity, ask for it: `Health health: who.get(Health);`. It's `nothing` if the entity has none, so ask before you use it.

## One for the whole game
A **single module** isn't on any entity. There's one of it, it's made as the game starts, and it's kept from level to level: the score, what the player carries.

```cas
export single module Score {
    int coins: 0;
}
end
```

Make one with **+ Code for the whole game**: press `Esc`, and it's in Properties. Use it by its name anywhere: `Score.coins +: 1;`.

## Changing code while the game runs
Save a code file while the game plays, and the new code goes straight into it. Everything keeps its values. If the new code has mistakes, the game goes on with the old.

## Tips and common problems
- **Problem:** nothing happens. **Why:** the code isn't on the entity. **Fix:** look for its card in Properties.
- **Problem:** a value changed in the code makes no difference. **Why:** the entity has its own, set in Properties. **Fix:** change it there, or choose **Reset to starting values** in the card's ⋯ menu.
- **Problem:** something moves faster on a faster computer. **Why:** it can't, unless ticks a second were changed and `delta` is missing. **Fix:** multiply speeds by `delta`.

## Related
- [Cas in ten minutes](cas.md)
- [Writing code](code-page.md)
- [Everything game code can use](../game-code.md)
