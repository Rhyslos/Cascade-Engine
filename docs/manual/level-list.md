# The Level list

> Every entity in the level, as a tree: pick, rename, group and put them in order.

## When to use it
The Level list, on the left, is the quickest way to pick something that's hidden behind something else, and the place to keep a big level tidy. In a saved entity's own tab it's called **Hierarchy**, and shows that entity's parts.

![The Level list](pictures/level-list.png)
Folders are **categories**: they sort the list, and mean nothing to the game.

## How to use it
**Pick**
- Click a row. `Ctrl + click` adds one or takes it away, and `Shift + click` picks everything between.
- The magnifying glass at the top keeps only the names that match what you type.

**Make a child**
1. Drag a row onto another. It becomes that one's child, and moves, turns and grows with it.
2. Drag it onto the empty room under the list to take it out again.

It stays where it was in the level either way.

**Sort the list**
1. Right-click the empty room and choose **New category**, or right-click an entity and choose **Put in a new category**.
2. Drag entities onto a category to put them in it.
3. The button beside the magnifying glass folds every family away, or opens them all.

**Rename**
- Press `F2`, or double-click the row.

**Right-click** a row, or the entity itself in the view, for:

| Choice | What it does |
|---|---|
| **Open its file** | Opens the saved entity this is a copy of. |
| **Rename**, **Duplicate**, **Delete** | What they say. Deleting takes its children too. |
| **Copies in a grid…** | Makes many at once, in rows: a wall of crates, a field of flowers. |
| **Save as an entity file** | Turns it into a [saved entity](saved-entities.md), and makes this one its first copy. |
| **Put in a new category** | Starts a category with what's picked in it. |
| **Bring to front**, **Bring forward**, **Send backward**, **Send to back** | Changes its [order](draw-order.md) on its layer. |
| **Fill the game's frame** | Makes a picture a background: centred on the camera, covering its whole frame, at the back. |

## Tips and common problems
- **Problem:** a row is grey, and can't be changed. **Why:** it comes from a saved entity's file. **Fix:** right-click its parent and choose **Open its file**, and change it there.
- **Problem:** a mark shows on a row. **Why:** a link to or from it is broken. **Fix:** pick it, and look at the [Links](links.md) tab.

## Related
- [Ideas to know](concepts.md#entities-and-components)
- [Saved entities](saved-entities.md)
