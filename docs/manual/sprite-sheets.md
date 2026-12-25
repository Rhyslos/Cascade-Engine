# Sprite sheets

> Cut one picture into named pieces: tiles for a level, or frames for an animation.

## When to use it
Whenever one picture holds many things. Artists usually draw tiles and frames side by side on one sheet, and downloaded art nearly always comes that way.

## How to use it
1. In the Library, right-click the picture and choose **Create sprite sheet**.
2. On the right, under **Grid**, set the **Cell size** to one piece's size. If there's a border or a space between them, set **Start at** and **Gap**.
3. Under **Names**, type what the pieces are called: `Grass` gives `Grass1`, `Grass2` and so on.
4. Press `Ctrl + S`.

![A sprite sheet's page](pictures/first-sheet.png)
Each blue box is a piece. Empty cells are left out.

**Pieces of other sizes**, such as a house on a sheet of tiles:
- Click **New cell** and drag a box round it. It stays on until you click it again.
- Or mark the cells it covers with `Ctrl + click`, and press `J` to join them.

At the bottom, pieces the grid's size are under **Cells**, and the rest under **Assets**.

**Tidy a big sheet:** right-click a piece to rename it, put a tag on it, or move it to a folder. The tags show as buttons that keep only their pieces.

## Drawing on the sheet
**Draw**, on the right, fixes a stray pixel without leaving Cascade: a **Pencil**, a **Fill** that stays inside the piece, and the picture's own colours to click. The right button erases. `Ctrl + S` saves the picture with the sheet.

## Sheets that look pulled apart
Some drawing tools save a small `.rip` file beside a picture, naming its parts. With one there, the page shows the sheet pulled apart in those parts, with room round each. **Plain** shows it as it is. The pieces you cut are the same either way.

## Moving tiles
Water that ripples and torches that flicker are tiles with several frames:

1. Click **New tile animation**.
2. Click the pieces in the order they play.
3. Choose how long **Each frame** shows and how it plays, name it, and click **Make tile animation**.

It's painted like any other tile, and plays in the game.

## Settings of a piece
Mark one or more pieces for these:

| Setting | What it does |
|---|---|
| **Pivot** | The point it stands on. Drag the yellow dot. |
| **Stands up** | For trees, houses and fences: people walk behind it and in front of it. Taller than a cell, it blocks only at its foot, as many cells up as **Blocks** says. |
| **Collision** | What part of it blocks: the whole cell, a circle, a capsule, or points you place. **Trace from picture** follows its outline. |
| **Solid** | Untick it for tiles that are walked over, such as flowers. |
| **Tag** | A label game code can ask a cell about. |
| **Joins with** | Edges and corners that choose themselves ([Tile maps](tile-maps.md#edges-that-choose-themselves)). |
| **Random looks** | Other tiles it may show as instead, so grass isn't all the same. |

**Checks** warns about pixels that belong to no piece, and pieces that overlap. **Confirmed** says one of them is meant to be so.

## A look for each season
**Looks** are other pictures cut the same way: the same tiles in the snow.

1. Draw the season's picture the same size as the sheet's own, everything in the same place.
2. In the sheet's **Looks** card, click **+ Look**, name it (`Winter`), and choose the picture.
3. In the level, **Show › Look: Winter** shows it while you build.
4. In game code, `World.setLook(Look.Winter);` shows everything that has a look by that name in it, and `World.setLook(nothing);` its own picture again.

## Tips and common problems
- **Problem:** the last pieces of each row are cut wrong. **Why:** there's a space between the pieces. **Fix:** set **Gap**, often to 1 pixel.
- **Problem:** "names game code can't use". **Why:** they have spaces, or start with a digit. **Fix:** click **Rename them for code**.

## Related
- [Tile maps](tile-maps.md)
- [Animations](clips.md)
