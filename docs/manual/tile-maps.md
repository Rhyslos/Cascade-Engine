# Tile maps

> Paint ground, walls and floors from small square pictures, and make them solid.

## When to use it
For anything built from repeated squares: platforms, caves, a village green, a field to plough. Painting is much quicker than placing blocks one by one, and Cascade draws and checks a whole map as one thing.

## How to use it
**Make one**
1. Make a [sprite sheet](sprite-sheets.md) of your tiles.
2. Choose **File › New tile map…** and name it.
3. On its page, click **+** over **Sprite sheets** and choose the sheet. Pieces the size of its cells are its tiles. Add more sheets if you like.
4. Press `Ctrl + S`.
5. Go to a level, and drag the map in from the Library. Make its **Position** `0`, `0`.

**Paint**
1. Pick the map in the Level list. Its tiles show at the bottom, and the painting tools in the view.
2. Click a tile, take a tool, and paint.

![Painting a tile map](pictures/first-painting.png)
The painting tools are the upper row of the two in the view.

| Tool | Key | What it does |
|---|---|---|
| **Brush** | `B` | Paints the cells you drag over. |
| **Fill** | `G` | Paints every joined cell that shows the same. |
| **Rectangle** | `U` | Drag out a rectangle. |
| **Line** | `N` | Drag out a line. |
| **Pick** | `I` | Takes the tile under the pointer. |
| **Erase** | `E` | Empties cells. `Shift` and drag empties a rectangle. |

The right mouse button empties cells with any tool. `Ctrl + click` several tiles to paint a random mix of them, and set how often each comes on the **Brush** card.

**Turn, mirror and stamp**
- `Z` turns the tile you paint with a quarter, and `X` mirrors it.
- **Pick**, dragged over an area, takes all of it. The brush then stamps it elsewhere, and **Rectangle** fills with it. `Esc` goes back to one tile.

**Make it solid**
- **+ Component › Collider**. Every painted cell blocks, but those whose tile isn't **Solid** on its sheet. **+ Floor tile** names tiles that are walked over in this map alone.
- On the sheet's **Collision** tab, draw a tile's own shape (a slope, half a block, several pieces), make it solid only from above, and say what it's made of and how hard a hit [breaks it](breaking.md#break-tiles).

**More layers:** **New layer above**, on the Tile map card, adds an empty copy of the map drawn over it. Paint fences and flowers on that, so each can be erased on its own.

## Edges that choose themselves
Grass has an edge, and an edge has corners. Tiles that **join** pick the right one for you as you paint:

1. On the sprite sheet, pick a tile, and under **Joins with** choose **New set**.
2. Under **Joins**, mark the sides where the tile goes on into another of its set. A tile from the middle of the ground joins on every side; its top left corner joins to the right and down.
3. Do it for each tile of the set.
4. Paint with any of them. Each cell shows the one whose sides fit.

**Corners count** is for sheets of 47 tiles, which have their inner corners drawn too.

**Also joins** is for two sets that lie side by side, such as dry and wet soil: click **+ Set** and choose the other. Neither makes an edge against the other then, and each keeps its own look, so both can be painted on one tile map.

## Values in cells
Each cell can remember things for itself: *is it watered? how many days has it grown?* Add them on the sprite sheet's page, under **Cell values**: each is a yes or no, a number, or words. Every map painted with that sheet gets them. Paint them in a level by choosing **Cell values** on the Brush card, or set them in code, where they're saved with the game:

```cas
import CellFlag, CellNumber, Tile from "game";

module Field {
    method water(Vector2 place) {
        Vector2 cell: entity.cellAt(place);
        is entity.tileAt(cell) == Tile.Soil? then {
            entity.setCellFlag(cell, CellFlag.Watered, true);
        }
    }
    method morning() {
        loop (Vector2 cell in entity.paintedCells()) {
            is entity.cellFlag(cell, CellFlag.Watered)? then {
                int days: entity.cellNumber(cell, CellNumber.Days).round();
                entity.setCellNumber(cell, CellNumber.Days, days + 1);
                entity.setCellFlag(cell, CellFlag.Watered, false);
            }
        }
    }
}
end
```

Code added on the sprite sheet's page, under **Code**, goes on every tile map painted with that sheet, in every level.

## Tips and common problems
- **Problem:** the drawer is empty. **Why:** the sheet's pieces aren't the map's **Cell size**. **Fix:** make them the same on the map's page.
- **Problem:** there are thin lines between tiles. **Why:** the map's place isn't on whole pixels. **Fix:** make its **Position** whole numbers, and leave **Pixel perfect** on.
- **Problem:** painting does nothing. **Why:** the map isn't picked, or no tool is in hand. **Fix:** pick it in the Level list, and press `B`.

## Related
- [Colliders](colliders.md)
- [Tiles in game code](../game-code.md#tiles)
