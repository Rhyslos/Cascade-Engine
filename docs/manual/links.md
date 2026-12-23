# Links

> Join one thing to another without code, and see what's joined to what.

## When to use it
When one entity should do something because of another: a plate that opens a gate, a lever that starts a lift. The gate's code only says how to open; the link says when.

## How to use it
Say the gate has this on it:

```cas
import Entity from "game";

module Gate {
    method open(Entity who) {
        entity.remove();
    }
}
end
```

1. Pick the plate, which has a [zone](zones.md).
2. Click **Links**, beside Properties, and then **+ Link**.
3. Under **Event**, choose **Entered**.
4. Under **Goes to**, choose the gate, or drag the handle onto it in the view.
5. Under **Runs**, choose **Gate.open**.
6. Click **Add link**.

Only methods that take what the event carries are offered. `Entered` carries an entity, so `open` takes an `Entity`.

## What the tab shows
![The Links tab of a door](pictures/links.png)
This door hears its own zone, in code. A click on the file's name goes to the line.

| Part | What's in it |
|---|---|
| **Sends** | Links from this entity's events. The × takes one away. |
| **Hears** | Links to it, and those written in code. |
| **Points at** | What it uses: its picture, its file, what its camera follows. |

**All in level** shows every link in the level.

## Tips and common problems
- **Problem:** a method isn't offered. **Why:** it takes something else than the event carries. **Fix:** the tab says how to write it.
- **Problem:** a link is broken. **Why:** what it went to was deleted or renamed. **Fix:** it isn't taken away by itself. Put back what's gone, or delete the link and make a new one.

## Related
- [Events](game-code-basics.md#events)
- [Links in game code](../game-code.md#links-made-in-the-editor)
