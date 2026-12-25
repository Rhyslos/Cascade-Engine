# Conversations

> Let characters talk: lines, choices, and answers that depend on what's happened.

## When to use it
For villagers, signs that have a lot to say, and any story told in words.

## How to use it
**Write one**
1. Choose **File › New conversation…** and name it after who speaks: `Mira`.
2. Under **Speakers**, click **+ Speaker**. Name them, and choose a **Portrait**.
3. Add nodes with the buttons over the graph: **+ Line**, **+ Choice**, **+ Branch**, **+ End**.
4. Drag from a node's arrow to the node that comes next. Let go on nothing, and a list offers a new one.
5. Pick a node to write its words on the right.
6. Press `Ctrl + S`.

![A conversation](pictures/conversation.png)
It starts at the left. The yellow node looks at what's happened, and the green one lets the player choose.

| Node | What it does |
|---|---|
| **Line** | Someone says something. |
| **Choice** | The player picks an answer. |
| **Branch** | Goes the first way whose condition is met, or **Otherwise**. |
| **End** | The conversation is over. |

**Arrange** puts the nodes in order, and **Fit** shows them all.

**Start it** from code: here, by pressing Accept beside someone.

```cas
import Action, Conversation, Dialogue, Entity, Input, Tag from "game";

module Villager {
    Conversation says: Conversation.Mira;
    private bool near: false;
    link entity.Entered: came;
    link entity.Exited: went;
    method came(Entity who) {
        is who.hasTag(Tag.Player)? then {
            near: true;
        }
    }
    method went(Entity who) {
        is who.hasTag(Tag.Player)? then {
            near: false;
        }
    }
    update {
        is near && Input.isPressed(Action.Accept) && not Dialogue.isRunning()? then {
            Dialogue.start(says);
        }
    }
}
end
```

Give the villager a zone, and put this on them. Add an action called **Accept** in [Project settings](project-settings.md#the-games-keys).

The box along the bottom, with the portrait, the name and the choices, comes ready. The player goes on with Accept or a click, and chooses with up and down. The rest of the game stands still meanwhile, unless you untick **Holds the game while it runs**.

## Remembering things
Conditions and effects are small bits of game code. Keep what's happened in a single module:

```cas
export single module Village {
    bool metMira: false;
    int seeds: 0;
}
end
```

- An **effect** on a line happens as it's reached: `Village.metMira: true;`
- An option's **Only if** decides whether it's offered: `Village.seeds > 0`. **When not met**, it's **Hidden**, or shown but **Locked**.
- **Words can hold values:** `That's {Village.seeds} seeds.` says how many there are as the line is reached. Options and translations can too.
- A branch's route has a condition too, so Mira greets you another way the second time.

## Tips and common problems
- **Problem:** "Nothing leads to …, so it's never reached". **Fix:** drag a wire to it, or delete it.
- **Problem:** a condition always says no. **Why:** it went wrong while playing. **Fix:** the Console says which one, and why.
- **Problem:** the box should look different. **Fix:** make a [screen](screens.md) called `Dialogue` with parts named `Box`, `Portrait`, `Name`, `Words` and `Choices`, and yours is used instead.

## Related
- [Languages](languages.md): every line can be translated
- [Conversations in game code](../game-code.md#conversations)
- Cascade's sample town, in [samples/town](../../samples/town), has two people to talk to.
