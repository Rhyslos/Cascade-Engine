# The view and its tools

> Look round the level, pick things, and move, turn and size them.

## When to use it
The view is the big middle part, where the level is. It's where most of a level is built.

## How to use it
**Look round**
1. Turn the mouse wheel to zoom towards the pointer.
2. Hold the middle or right mouse button and drag to slide.
3. Press `F` to bring what's picked into the middle, as big as fits.

The button at the top left of the view shows the zoom, and lists every step from 25% to 800%.

**Pick**
- Click something. `Ctrl + click` adds or takes away.
- Drag from an empty spot to draw a box: everything it touches is picked.
- `Esc` picks nothing.
- Double-click a copy to open its file.

**Change what's picked**, with the tools at the bottom of the view:

| Tool | Key | What it does |
|---|---|---|
| **Select** | `Q` | Only picks, so nothing moves by accident. |
| **Move** | `W` | Drag it anywhere, or along an arrow to move only across or only up. |
| **Turn** | `R` | Drag round the ring. |
| **Size** | `S` | Drag the corner's handle. |
| **Transform** | `T` | All three at once. |
| **Snap** | | Where moved things land. |

Each drag is one step to undo. Several things picked move, turn and grow together, round their middle.

## Lining things up, and scattering
With two or more things picked, the right-click menu has **Align** (edges and middles) and **Spread** (the same room between them).

**Scatter** is a brush that drops copies: grass, stones, trees. Pick one, right-click it, choose **Scatter with a brush**, and drag across the level. The **Scatter brush** card says how far **Apart** they are, and how much each may be **Turned**, **Sized** and **Mirrored**. `Esc` puts it down.

## Snapping and the grid
Click the magnet for where a moved thing lands: **Off** (anywhere), **Whole pixels** (best for pixel art) or **Grid**. **Lock X** and **Lock Y** hold one direction still.

The **Grid** settings at the top of the window say how big a cell is, in the game's pixels, how often a line is stronger, and whether it shows at all. They're kept with the project.

**Pixel perfect** draws each of the game's pixels as a whole number of the screen's. Leave it on for pixel art.

## What's drawn over the level
**Show**, at the top left, has:

- **Grid**: the grid's lines.
- **Every collider**: the shape of everything solid, not only what's picked.
- **Line traces**: the lines game code looks along, while the game plays.
- **Look:** the level in one of its sprite sheets' [looks](sprite-sheets.md#a-look-for-each-season), such as winter.

With a tile map picked there's **Tile grid** too, which hides the map's own lines so you see the painting without them.

The blue frame round a camera is what the game shows. Teal boxes are [zones](zones.md), green ones [colliders](colliders.md), orange ones [camera areas](camera.md), and purple lines [paths](paths.md).

## Putting things in the level
- **Drag from the Library:** a picture, a saved entity or a tile map lands where you let go. Code goes onto the entity you drop it on. A sound does too, or onto a new one.
- **Create**, at the top, adds an entity, a sprite, a camera or a path in the middle of the view.

![The Create › Entity menu](pictures/create-entity-menu.png)
**Create › Entity** has an empty one, and one of each template.

- `Ctrl + D` makes a copy of what's picked, and `Delete` takes it away.

## Tips and common problems
- **Problem:** the right mouse button empties tiles instead of sliding the view. **Why:** a painting tool is in hand. **Fix:** use the middle button, or press `Esc` to put the tool down.
- **Problem:** something can't be placed exactly. **Why:** it snaps. **Fix:** set the magnet to **Off**, or type its **Position** in Properties.

## Related
- [Tile maps](tile-maps.md)
- [Keyboard shortcuts](shortcuts.md)
