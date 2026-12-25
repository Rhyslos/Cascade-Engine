# Properties and components

> Everything about what's picked, as cards, and where an entity gets its parts.

## When to use it
Pick an entity, and Properties, on the right, shows its settings. With nothing picked it shows the level's own.

## How to use it
1. Pick an entity in the view or the Level list.
2. **+ Component** gives it one of Cascade's own parts. A part it has already is greyed, and so is one it can't have.
3. **+ Code** gives it a part written in [game code](game-code-basics.md).
4. **+ Tag** puts a label on it that game code can ask about.
5. A card's ⋯ menu takes the part away. The arrow before its name folds it.

![The + Component menu](pictures/component-menu.png)
The parts an entity can have.

| Component | What it does | Chapter |
|---|---|---|
| **Look** | Shows a picture, or plays animations. | [Sprites](sprites.md) |
| **Collider** | Blocks things, or is stood on. | [Colliders](colliders.md) |
| **Zone** | Notices what comes in and goes out. | [Zones](zones.md) |
| **Projectile** | Flies straight and says what it hits. | [Enemies](enemies.md#shooting) |
| **Skeleton** | Pictures hung on bones. | [Skeletons](skeletons.md) |
| **Effect** | Particles: smoke, sparks. | [Effects](effects.md) |
| **Text** | Words in the world. | [Screens](screens.md#words-in-the-world) |
| **Path**, **Follows a path** | A route, and going along it. | [Paths](paths.md) |
| **Character** | Runs and jumps, or walks. | [Character](character.md) |
| **Camera**, **Camera area**, **Parallax** | What the game sees. | [Camera](camera.md) |
| **Light** | Lights up what's round it when the level is dark. | [Light](light-trails-palettes.md) |
| **Trail** | Leaves copies or a ribbon behind it as it moves. | [Trails](light-trails-palettes.md#trails) |
| **Sound** | A sound heard near it, such as a waterfall. | [Sound and music](sound.md) |

**Typing numbers:** click a number to type it, or drag it left and right to change it. `Enter` keeps it, `Esc` leaves it as it was.

**Several things at once:** pick more than one entity, and a change is made to all of them.

## Settings
Every entity has a **Transform** card:

| Setting | What it does |
|---|---|
| **Position** | Where its feet are, across and up, in units. A child's is measured from its parent. |
| **Rotation** | Its turn, in degrees, anticlockwise. |
| **Scale** | Its size: 2 is twice as big. |
| **Mirrored** | Flips it left to right, with its children. |

## The level's own settings
Press `Esc`, so nothing is picked:

- **Screens shown as it starts**: such as the score ([Screens](screens.md)).
- **Music**, and how loud it is.
- **Code in this level**: rules that belong to the level and to no entity, such as day and night.
- **Code for the whole game**: code there's one of, kept from level to level, such as the score.

## Tips and common problems
- **Problem:** a card is greyed. **Why:** the entity is part of a copy, and comes from its file. **Fix:** click **Open the file** at the top.
- **Problem:** **Parallax** is greyed. **Why:** it needs a picture to move. **Fix:** give the entity a Look first.

## Related
- [Saved entities](saved-entities.md)
- [Links](links.md)
