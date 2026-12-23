# Saved entities

> Build a thing once, place it everywhere, and change every one of them in one place.

## When to use it
Use one for anything there's more than one of (coins, enemies, trees) or that's in more than one level (the player). Game code can make copies while the game plays, too, such as arrows and damage numbers.

## How to use it
**Start from a template**
1. Choose **Create › Entity** and one of the templates, or **File › New entity…**
2. Name it, and click **Make**. From **Create** it's placed in the level as well.

![The New entity window](pictures/new-entity.png)
The chips say what the template is made of.

| Template | What you get |
|---|---|
| **Empty** | A name and a place. |
| **Platformer player** | Runs and jumps, with a camera following it. |
| **Top-down player** | Walks every way, stopping against walls. |
| **Walking enemy** | Walks back and forth, turning at walls and edges. |
| **Coin** | Goes when the player touches it, and is counted. |
| **Trigger** | A zone, with its code ready to fill in. |
| **Moving platform** | Goes back and forth on a path, carrying what stands on it. |
| **Checkpoint** | Remembers where the player last walked through one. |

**Or from something you've built**
- Right-click it in the level and choose **Save as an entity file**. Its children come along.

**Change it**
1. Double-click a copy, or click **Open the file** on its Copy card.
2. Change it, and press `Ctrl + S`. Every copy, in every level, follows.

## Copies with something of their own
Change a setting on one copy, and that card is **its own**: it no longer follows the file. The **Copy** card, at the top of Properties, lists what's the copy's own.

- The **Reset** button beside a part lets it follow the file again.
- **Update from its file**, in the card's ⋯ menu, brings the copy up to date with the file as it's saved now. You seldom need it, since copies follow by themselves.

Where a copy stands, and its name, are always its own. A copy's children belong to the file.

## Tips and common problems
- **Problem:** a change to the file doesn't reach one of the copies. **Why:** that card is the copy's own. **Fix:** pick the copy, and click **Reset** on its Copy card.
- **Problem:** "An entity file holds one entity at the top". **Why:** a second one was added beside it. **Fix:** drag it onto the first in the Hierarchy, as its child.

## Related
- [Making things in code](enemies.md#shooting)
- [Built-in code](code-page.md#built-in-code)
