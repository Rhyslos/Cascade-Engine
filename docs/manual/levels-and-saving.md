# Levels and saving

> Go from one level to the next, keep what should be kept, and save the game.

## When to use it
As soon as the game has a second level, or takes longer than one sitting.

## How to use it

### Go to another level
```cas
import Entity, LevelFile, Tag, World from "game";

module Exit {
    LevelFile leadsTo: LevelFile.Cave;
    link entity.Entered: leave;
    method leave(Entity who) {
        is who.hasTag(Tag.Player)? then {
            World.changeLevel(leadsTo);
        }
    }
}
end
```

Put it on an entity with a [zone](zones.md), and choose the level on its card. `World.changeLevel(leadsTo, 0.4)` fades to black and back instead of cutting. The game starts in the level you press **Play** in.

### What stays, and what doesn't
| Goes with the level | Stays |
|---|---|
| Every entity, and the code on them | `single module`s, with their values |
| Screens | Screens with **Stays when the level changes** ticked |
| | Music, when the next level has the same or none |

So keep the score, the hearts and what the player carries in a single module. To arrive at the right door, keep that there as well:

```cas
import World, Tag, Entity from "game";

export single module Travel {
    string door: "";
}

module Arrival {
    string name: "left" ("Which door this is");
    init {
        is Travel.door == name? then {
            Entity player: World.nearest(entity.position, Tag.Player);
            is player != nothing? then {
                player.position: entity.position;
            }
        }
    }
}
end
```

Before `World.changeLevel`, the exit says `Travel.door: "left";`, and the arrival with that name takes the player to itself.

### Go into a room and back
`World.changeLevel` starts a level afresh. A house or a shop is better visited: the level outside waits as it was, and goes on when the player comes back.

```cas
import Entity, LevelFile, Tag, World from "game";

module HouseDoor {
    link entity.Entered: visit;
    method visit(Entity who) {
        is who.hasTag(Tag.Player)? then {
            World.visit(LevelFile.House, who, Tag.FrontDoor);
        }
    }
}
end
```

The player stands on the entity with the tag you give. The door out of the house says `World.visit(LevelFile.Village, who);`, and they stand where they last stood there. Going anywhere with `World.changeLevel` forgets the levels that wait.

A level that waits stands still, so crops there don't grow meanwhile. Code that links `CameBack` hears as it's come back to, with the level and how many seconds it was left, and can catch up on what was missed.

### Save the game
```cas
import World from "game";

export single module SaveGame {
    method save() {
        World.saveGame("Slot 1");
    }
    method load() {
        is World.hasSave("Slot 1")? then {
            World.loadGame("Slot 1");
        }
    }
}
end
```

- **`World.saveGame`** keeps the level as it is: every entity, where it is, and the values in the code on it.
- **The code for the whole game is in it too:** every single module, such as the player's money and what's in their bag.
- **Leave some out** in File › Project settings › Saved games: untick what belongs to the player's screen rather than their game, such as whether a menu is open. Loading leaves those as they are.

**A list of saves:** `World.savedGames()` gives their names, the latest first, `World.savedOn(name)` says when, `World.savedAbout(name)` what's in it, and `World.deleteSave(name)` takes one away. What's in it is a line you give as you save: `World.saveGame("Slot 1", "Spring 5, year 1")`. Show them in a screen's [list](screens.md#lists), and `Screens.setSavePictures` puts a small picture of each beside its name.

The player's settings, such as the volume and the language, are kept by themselves.

While you're making the game, saves are in the project's `.saves` folder. Delete them there to start clean.

> **Careful:** a saved game remembers the level as it was. After you've changed a level, an old save still has the old one.

## Tips and common problems
- **Problem:** the coins come back when the player returns to a level. **Why:** a level starts as it was made, each time. **Fix:** remember in a single module which have been taken.
- **Problem:** a level isn't in the list. **Why:** its file's name can't be used in code. **Fix:** start it with a letter, and use only letters and digits.

## Related
- [Changing levels](../game-code.md#changing-levels) and [saving](../game-code.md#saving-and-loading) in game code
