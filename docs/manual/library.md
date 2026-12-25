# The Library

> The project's files: bring them in, sort them, and drag them into the level.

## When to use it
The Library, along the bottom, shows the project's folder exactly as it is on your computer. Files you add there from outside show within a second.

## How to use it
**Bring files in**
1. Choose **File › Import…**, or drag files from your computer onto the window.
2. They're copied, never moved.

Right-click in a folder and choose **Import…** to put them in that folder.

**Make a new file**
- Right-click an empty spot, or use the **File** menu.

![The File menu](pictures/file-menu.png)
The File menu makes the same files.

![The Library's right-click menu](pictures/library-menu.png)
With **With an example** ticked, a new code file starts with a few lines to change, not empty.

**Sort them**
- Make folders with **New folder**, and drag files into them. Everything that uses a file still finds it.
- Right-click a file for **Rename**, **Duplicate** and **Delete**. Deleting moves it to the Recycle Bin.

New files find their own way: if the project's top folder has a folder called `code`, new code files go in it. The same goes for `art`, `sounds`, `fonts`, `levels`, `entities`, `screens`, `tables`, `conversations`, `effects`, `moments`, `skeletons` and `tilemaps`. Without one, they go in the top folder.

**Use them**
- Double-click opens a file on a tab. A `.wav` or `.ogg` file is played instead.
- Drag a picture, a saved entity or a tile map into the view to place it.

## The kinds of file
| Kind | Ends with | Chapter |
|---|---|---|
| Level | `.clevel` | [Levels and saving](levels-and-saving.md) |
| Entity | `.centity` | [Saved entities](saved-entities.md) |
| Sprite | `.csprite` | [Sprites](sprites.md) |
| Picture | `.png` | [Sprites](sprites.md) |
| Sprite sheet | `.csheet` | [Sprite sheets](sprite-sheets.md) |
| Animations | `.canim` | [Animations](clips.md) |
| Tile map | `.cmap` | [Tile maps](tile-maps.md) |
| Skeleton | `.cskeleton` | [Skeletons](skeletons.md) |
| Effect | `.ceffect` | [Effects](effects.md) |
| Sound | `.wav`, `.ogg` | [Sound and music](sound.md) |
| Sound made in Cascade | `.csound` | [Sound and music](sound.md) |
| Moment | `.cmoment` | [Moments](moments.md) |
| Screen | `.cscreen` | [Screens](screens.md) |
| Conversation | `.cconv` | [Conversations](conversations.md) |
| Lines | `.ctext` | [Languages](languages.md) |
| Table | `.ctable` | [Tables](tables.md) |
| Code | `.cas` | [Game code](game-code-basics.md) |
| Flow | `.cflow` | [Flows](flows.md) |
| Font | `.ttf`, `.otf` | [Screens](screens.md) |

> **Good to know:** give files names that start with a letter and have only letters and digits, such as `IronSword`. Game code can then use the name as it is. It always starts with a capital there: `coin.wav` is `SoundFile.Coin`.

## Tips and common problems
- **Problem:** a file you dropped was left out. **Why:** Cascade doesn't use its kind. **Fix:** save pictures as `.png`, and sounds as `.wav` or `.ogg`.
- **Problem:** a picture shows as the little green creature. **Why:** its file is gone or damaged. **Fix:** Problems says which one.

## Related
- [Projects and the launcher](projects.md)
