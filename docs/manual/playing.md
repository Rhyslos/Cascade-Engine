# Playing and changing as you play

> Play the level, look inside it while it runs, and keep the changes you like.

## When to use it
Often. The quickest way to get a number right, such as how high a jump is, is to change it while the game runs.

## How to use it
1. Press **Play**. The game opens on a **Game** tab, and has the mouse and keys.
2. **Pause** holds it, and the button after it runs one tick at a time, to see exactly what happens. The bar that appears looks back through the last ten seconds.
3. **Stop** ends it, and puts the level back as it was.

**Change things while it runs**
1. Press `Shift + Esc`. The level comes forward, with the game still running in it.
2. Pick something, move it, change its settings.
3. Click the **Game** tab to play on.

![The level while the game runs](pictures/playing.png)
The game running while the hero is picked. Its position changes as it runs.

4. After **Stop**, the **Changes** tab lists each change you made. **Keep** makes it in the level, and **Throw away** forgets it.

![The Changes tab](pictures/changes.png)
Only what you changed by hand is here, never what the game did.

## In a window of its own
**File › Project settings › Graphics** has **Play** under **Try it in its own window**. It plays the game as others will, from its first level, as last saved, with nothing of the editor round it. **Play in Compatibility** shows how it does on a computer with no graphics card.

## Looking inside code
While the game runs, each component written in code shows its values, live. Type a new one to try it. It's put back when you stop.

![A component's live values](pictures/live-card.png)
The hero's health while the game plays: 3 left, and nothing keeping it safe right now.

Press `Esc` with the level in front, and the level's card shows the values of the code for the whole game too, such as the score.

## The same game twice
Each **Play** starts with new random numbers, as a real game would. The Console says which seed it used. To play one way again, such as to find a bug, tick **The same each Play** in **File › Project settings › Time**, and type the seed there.

## Tips and common problems
- **Problem:** the keys do nothing. **Why:** the game doesn't have them. **Fix:** click the Game tab, or the game itself.
- **Problem:** changes you made are gone after Stop. **Why:** the game had gone to another level, and nothing is kept there. **Fix:** open that level, and change it.

## Related
- [Finding problems](finding-problems.md)
- [Stopping code to look at it](stopping-code.md)
- [Levels and saving](levels-and-saving.md)
