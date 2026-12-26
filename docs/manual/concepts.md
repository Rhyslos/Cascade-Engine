# Ideas to know

> The handful of ideas everything in Cascade is built on: entities, components, units, ticks, saved entities and tags.

## When to use it
Read it after your first level, to see how the pieces fit together, or whenever another chapter uses a word you don't know.

## Entities and components
A **level** is a list of **entities**. An entity is a thing in the game: the player, a coin, a wall, the camera, or just a place. On its own it has only a name, a place, a turn and a size.

What an entity *is* comes from its **components**, each a card in [Properties](properties.md). Give it a **Look** and it shows a picture. Give it a **Collider** and things bump into it. Give it a **Body** and it falls and is pushed about. Give it a **Zone** and it notices what comes in. A component written in code works in just the same way, with its own card.

So a coin isn't a special kind of thing. It's an entity with a Look, a Zone and a few lines of code. Anything you can imagine is made by putting parts together.

Entities can be **children** of others. A child moves, turns and grows with its parent, as a sword does with the hand holding it. Drag one entity onto another in the [Level list](level-list.md) to make it a child.

## Units and pixels
Places and sizes are in **units**. A new project has **16 pixels to a unit**, so a tile of 16 by 16 pixels is one unit across, and a player moving 5 units a second crosses five tiles in a second.

**x** goes to the right and **y** goes up. `[0, 0]` is the middle, where the red and green lines cross in the view. An entity's place is where its feet are: the middle of its picture's bottom edge.

Pixels a unit, and how many pixels the game's whole picture is, are set in [Project settings](project-settings.md).

## Ticks
The game moves in **ticks**, 60 a second. Each tick, every module's `update` runs, things move, and events are heard. Then the screen draws what there is to see.

Ticks are why a game plays the same on a fast computer and a slow one. In code, `delta` is how long a tick is, in seconds, so `speed * delta` is how far to go in one.

## Files and copies
A **saved entity** (`.centity`) is an entity kept in a file of its own. What you place in a level is **a copy**, tied to its file. Change the file, and every copy in every level follows. Change something on one copy, and that part is the copy's own from then on. [Saved entities](saved-entities.md) has the rest.

Everything else has a file too: levels, sprite sheets, tile maps, animations, screens, sounds. They're all in the project's folder, and the [Library](library.md) shows them.

## Tags and layers
Three things sort entities, and they're easy to mix up:

- **Tags** are labels game code asks about: *is this the player? where's the nearest enemy?*
- **Layers** (1 to 16) say what bumps into what. Two things meet only if they share a layer ([Colliders](colliders.md)).
- **Draw layers** say what's drawn in front of what ([Draw order](draw-order.md)).

## Playing never harms the level
**Play** starts the game from the level as it is, and **Stop** puts everything back. Nothing the game does is kept: coins return, enemies come back to life. What *you* change while the game runs waits in the **Changes** tab, to keep or throw away ([Playing](playing.md)).

## Related
- [Getting started: your first level](first-level.md)
- [Properties and components](properties.md)
- [Game code: the basics](game-code-basics.md)
