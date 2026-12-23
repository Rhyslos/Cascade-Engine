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

Put it on an entity with a [zone](zones.md), and choose the level on its card. The game starts in the level you press **Play** in.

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

### Save the game
```cas
import World from "game";
import Score from "Score";

export single module SaveGame {
    method save() {
        World.saveGame("Slot 1");
        Save.write("score", Score);
    }
    method load() {
        is World.hasSave("Slot 1")? then {
            Save.read("score", Score);
            World.loadGame("Slot 1");
        }
    }
}
end
```

- **`World.saveGame`** keeps the level as it is: every entity, where it is, and the values in the code on it.
- **Single modules save themselves,** with Cas's own `Save.write` and `Save.read`.

The player's settings, such as the volume and the language, are kept by themselves.

While you're making the game, saves are in the project's `.saves` folder. Delete them there to start clean.

> **Careful:** a saved game remembers the level as it was. After you've changed a level, an old save still has the old one.

## Tips and common problems
- **Problem:** the coins come back when the player returns to a level. **Why:** a level starts as it was made, each time. **Fix:** remember in a single module which have been taken.
- **Problem:** a level isn't in the list. **Why:** its file's name can't be used in code. **Fix:** start it with a letter, and use only letters and digits.

## Related
- [Changing levels](../game-code.md#changing-levels) and [saving](../game-code.md#saving-and-loading) in game code
