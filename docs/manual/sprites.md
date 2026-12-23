# Sprites and pictures

> Show pictures in the level: choose one, cut a shape from it, colour it, and stretch it.

## When to use it
For anything that's one still picture: a tree, a crate, a coin. For something that moves its arms and legs, see [Animations](clips.md). For ground and walls, see [Tile maps](tile-maps.md).

## How to use it
**The quick way:** drag a picture from the Library into the view.

**A sprite with its own file**, to place many of:
1. Choose **Create › Sprite**, or right-click a picture in the Library and choose **Create sprite**.
2. Name it. It's a [saved entity](saved-entities.md) with a picture.

**Give any entity a picture:**
1. Pick it, and choose **+ Component › Look**.
2. Choose its **Picture**.

Until you choose one, it shows a little green creature, so you can build a level before there's any art.

**Cut one shape out of a big picture:**
1. On the Look card, click **Atlas…**
2. Drag a box round the shape, and drag its edges to fit it. **Snap to the grid** helps.
3. Click **Keep**.

To name many pieces of a picture at once, make a [sprite sheet](sprite-sheets.md) of it.

## Settings
| Setting | What it does |
|---|---|
| **Animations** | An [animations](clips.md) file to play, in place of a still picture. |
| **Picture** | The picture it shows. |
| **Piece** | Which piece of it, if the picture has been cut into pieces. |
| **Visible** | Untick it for something hidden as the game starts, such as a secret door. |
| **Tint** | A colour laid over the picture. White changes nothing. It darkens or colours, and can't make a picture lighter. |
| **Stretch** | Makes only the picture wider or taller, from its feet. |

A picture stands on the middle of its bottom edge: that's the entity's place.

## In game code
- `entity.tint`, `entity.flash` and `entity.visible` colour it, light it up and hide it. [Looks](../game-code.md#looks-tint-flash-piece-and-hiding) has them all.
- `entity.mirrored: true;` turns it to face the other way.

## Tips and common problems
- **Problem:** pixel art looks blurred. **Why:** the project's pictures are smooth. **Fix:** **File › Project settings › Pictures**, and choose **Sharp pixels**.
- **Problem:** a picture is much too big. **Why:** it's drawn for a bigger game: 16 of its pixels make a unit. **Fix:** draw it smaller, give it a smaller **Scale**, or change **Pixels a unit** for the whole project.

## Related
- [Draw order](draw-order.md)
- [Sprite sheets](sprite-sheets.md)
