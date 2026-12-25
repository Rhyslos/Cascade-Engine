# Stopping code to look at it

> Stop the game on a line, see every value there, and go on a line at a time.

## When to use it
When code does something you don't expect, and `print` isn't enough: why does the slime die at once? Why is this number wrong?

## How to use it
1. Open the code, and click beside a line's number. A red dot shows it stops there.
2. Press **Play**. When the game comes to that line, it stops, and the code comes forward with the line lit.
3. The right side shows what everything is worth there, and **How it got here**: which code called this.
4. Go on, with the buttons over the code:

| Button | What it does |
|---|---|
| **Next line** | Runs this line, and stops on the next. |
| **Into it** | Stops on the first line of what this line calls. |
| **Out of it** | Runs to the end of this, and stops where it was called from. |
| **Go on** | Plays on until the next stop. |

![Code stopped at a line](pictures/stops.png)
The game stopped on line 15. What `move` is there stands beside the line, and on the right.

**Try another value:** a component's own values can be typed over while it's stopped. Then go on, and see what changes.

## Stopping only sometimes
- **Only when:** on the Stops tab, give a stop a condition, such as `hp < 0`. It compares one thing with another.
- **Stop at a mistake:** ticked, the game stops on the line that went wrong, with its values.
- **Untick** a stop to keep it for later. Click the dot again to take it away.

**Look at** keeps a name in sight, such as `entity.position.x`, each time the game stops.

## Tips and common problems
- **Problem:** the game doesn't stop. **Why:** it was already playing when you set its first stop. **Fix:** press **Stop**, then **Play**. A game that can stop runs a little slower, so Cascade makes it able to only when you've asked.
- **Problem:** it stops on another line. **Why:** nothing runs on the one you clicked, such as an empty one. It goes to the next that does.
- **Flows have no lines to stop at.** Watch them run instead: [Flows](flows.md#seeing-it-run).

## Related
- [Finding problems](finding-problems.md)
- [Playing and changing as you play](playing.md)
