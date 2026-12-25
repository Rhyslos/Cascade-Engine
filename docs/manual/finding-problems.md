# Finding problems

> The Problems tab, the Console and the speed test: what's wrong, where, and how to fix it.

## When to use it
When the game stands still after Play, when something behaves oddly, or before you show the game to someone.

## Problems
The **Problems** tab lists every mistake Cascade can find by itself: mistakes in code, pictures that are missing, a link to something deleted. It looks again as you work, and the number is on its tab and in the status bar.

![The Problems tab](pictures/problems.png)
A misspelt word in the code. It says which line, and lists what it could have been.

1. Click a problem to go to its cause: the line, the entity, or the file.
2. Do what it says.

A red one is an **error**. The game doesn't play while there's an error in its code. A yellow one is a **warning**: the game plays, but something isn't as it should be.

## The Console
The **Console** tells what's happening: what the editor did, and whatever your code prints.

![The Console](pictures/console.png)
Each line has its time, and how serious it is.

- `print("{speed}");` in code writes a line there. It's the simplest way to see what your code is doing.
- **Errors** and the other buttons hide or show a kind of line, and the search box keeps the lines that hold its words.
- Double-click a line that names a code file to open that file.
- The box at the bottom runs any of the editor's actions by name. `help` lists them.

A mistake that only shows while the game runs stops that one piece of code. The rest of the game goes on, and the Console says it in red with the file and line.

## Seeing what isn't drawn
In **File › Project settings › While playing** you can have the game show **colliders and zones**, **line traces**, **paths and camera areas**, and the frame rate while it plays. **Pause on a code mistake** holds the whole game the moment one happens.

## The speed test
**File › Speed test…** times Cascade on your computer: thousands of things moving, bumping into each other and being drawn. It takes about ten seconds. A game has about 16 milliseconds for each frame.

## Tips and common problems
- **Problem:** the game runs slowly. **Why:** often one piece of code does a lot every tick. **Fix:** don't look through the whole level in every `update`; let [events](game-code-basics.md#events) tell you when something happens.
- **Problem:** Problems is empty, but something is still wrong. **Fix:** put a `print` where you think the code goes. If nothing is printed, it never gets there.

## Related
- [Stopping code to look at it](stopping-code.md)
- [Playing](playing.md)
- [The command line](../command-line.md) can check a project without opening the editor.
