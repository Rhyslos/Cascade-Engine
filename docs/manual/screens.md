# Screens

> What's drawn over the game: the score, a health bar, a shop, a pause menu.

## When to use it
For everything that stays on the glass while the level moves behind it. For words that belong to a place in the level, such as a damage number, see [words in the world](#words-in-the-world).

## How to use it
1. Choose **File › New screen…** and name it: `Hud`.
2. Click the **+** over **Elements** to add a part: a text, a picture, a bar, a panel, a button, a list or a pop-up. Or drag a picture on from **Pictures**, at the foot of the window.
   Or draw one: take a tool on the left (`2` to `8`), and drag it out on the picture. What you draw on a panel goes in it.
3. Drag a part to its place, and change its settings on the right.
4. Press `Ctrl + S`.
5. Go to the level, press `Esc`, and choose the screen under **+ Screen**.

![A screen's page](pictures/first-screen.png)
The middle is the game's picture, with the level that's open behind it. The words come from the game as it runs.

**Try it in other windows:** choose one under **Screen**, along the top. Keep what matters inside the dashed line, as some televisions hide a little at the edges.

**Try long names and big numbers:** the page shows what the game showed when you last stopped it. **Values to try**, along the top, changes them there only: a score of 99999, a long name, a list of twenty things. Parts whose words run into each other are pointed out.

**Show something from the game.** Words between `{` and `}` are read every tick: `Coins {Score.coins}`. A bar's **Value** and **Most** are read the same way: `Player.hp` out of `Player.maxHp`. What's named there must be an exported `single module` ([Levels and saving](levels-and-saving.md)).

**Work on several parts at once:** `Shift + click` picks more, on the picture or in the list, and lets go of one that's picked. A drag, the arrows, `Ctrl + D` and `Delete` then do the same to them all.

**Draw any shape with the pen** (`5`): click for a point, drag for one the line bends through, and press `Enter` or click the first point to finish. With a shape picked, the pen drags its points and bends, a click on its line adds a point, `Alt + click` makes one sharp or round, and `Delete` takes it away.

**Show a part only sometimes:** under **Tied to the game**, write what it's **Shown while**, such as `Bag.isFull()`. Its **Colour** can come from the game too. A bar can have **another colour when low**.

**A part inside another:** pick a panel, a list or a pop-up before you add a part, and the new part goes in it.

## Settings
| Setting | What it does |
|---|---|
| **Pinned to** | A corner, an edge or the middle. The part keeps its distance from there on every screen. |
| **Width**, **Height** | **Set** is so many pixels. **Fill** is all of what it sits in. **Fit** is as big as what's in it, for a panel or a pop-up. |
| **Away from it** | How far from its pin. From an edge it counts inward. |
| **Inside space** | Room kept clear inside a panel, all round. |
| **Parts inside** | **Row** or **Column** puts a panel's parts one after another, in the list's order; drag one along to change its place. **Free** leaves each where it's pinned. |
| **As shares of what it's in** | Place and size as a share: 50 % wide is half of it. |
| **Starts hidden** | It waits for code to show it. |
| **Font** | One of the project's own fonts. |
| **To fit** | What long words do: go on, wrap, get smaller, or end with "…". |
| **Typing** | Words that appear a letter at a time, with a sound if you like. |

On the screen itself, with no part picked:

- **Own design size** lays it out on a size you choose, and scales it to fit. Use it when you want finer text than the game's own pixels allow.
- **Stays when the level changes** keeps it shown in the next level.

**Marks inside words:**

| Mark | What it does |
|---|---|
| `[b]bold[/b]` | Bold. |
| `[colour=#e05050]red[/colour]` | A colour. |
| `[wave]wobbly[/wave]` | Letters that bob up and down. |
| `[icon=Coin]` | A picture among the words. |
| `[pause 0.5]` | Waits half a second, while the words type out. |

## Buttons
What a button **Sends**, under **When clicked**, is a name code hears. This pause menu has a button that sends `ResumePressed`:

```cas
import Action, Input, ResumePressed, ScreenFile, Screens, World from "game";

export single module PauseMenu {
    link ResumePressed: resume;
    update {
        is Input.isPressed(Action.Pause)? then {
            World.hold("Pause");
            Screens.show(ScreenFile.PauseMenu);
        }
    }
    method resume(int item, string words) {
        World.release("Pause");
        Screens.hide(ScreenFile.PauseMenu);
    }
}
end
```

`World.hold` stops the level, and the menu and this code go on.

**A panel, a picture or a drawn shape can be clicked too:** give it a name to send under **When clicked**. **Reacts** gives a part another colour and size while it's pointed at or pressed.

**By keys and gamepad:** while the game is held still, the game's own **Move** action goes from button to button, and **Accept** presses one, or **Jump** in a game with no Accept. The top button is lit as the menu opens. With no part picked, **Keys** says when:

- **While held:** while the game is held still.
- **Always:** while it runs too, for a title screen.
- **Never:** only the mouse, for a hotbar that's always there.

Code can pick the button to start on (`Screens.pointAt(ScreenPart.Shop.Buy)`), and ask which one the player is on (`Screens.pointedAt()`, and `Screens.pointedItem()` in a list), to describe it.

**A click on a screen stays there:** while the mouse is on a button, panel or pop-up of a screen that shows something to click, the mouse's buttons don't start the game's actions, so picking a tool from a hotbar doesn't swing it. A screen with nothing to click, such as a clock, lets the click through to the game. `Input.isOnScreen()` tells code either way.

## Words that curve
A text's **Curve** bends its line, for words on a banner or round a badge: up in the middle, or hanging down below 0. Longer words go further round the same curve, so words from the game still follow the shape they're on.

## The look of a whole screen
With no part picked, **Look of the whole screen** says how all of it is drawn:

- **Plain:** as it's made.
- **Outline:** a line round every word, box and shape. Words of nearly the line's own colour are left without, so they can still be read.
- **Glow:** a light round them.
- **Pixel art:** everything on the pixels of the screen's own size, to go with pixel pictures. Words read best from 12 px up, or in a pixel font.

**Colour**, **Reach** and **Strength** change the line or the light.

## Let the player type
Add a part with **+ › Text box**: a name for a farm, a hero, a saved game.

1. **While empty** is what it says before anything's typed: `Your farm's name`.
2. **Longest** is the most letters it takes.
3. **When kept** is a name code hears, with the words:

```cas
import FarmNamed from "game";

export single module Farm {
    string name: "";
    link FarmNamed: named;
    method named(string words) {
        name: words;
    }
}
end
```

A click, or Accept with the box lit, starts typing. `Enter` keeps the words, `Esc` puts back what was there, and `Tab` keeps them and goes to the next part. **With a gamepad,** a keyboard comes up on the screen, in the box's own colours and with the letters of the player's language. `A` types, `X` deletes, `Y` is a space, `B` puts back what was there and `Start` keeps. A second click on the box brings it up too, for a player with only a mouse.

The game hears none of the keys meanwhile, so an E in a name opens no bag.

`Screens.wordsIn(ScreenPart.Title.Name)` reads the box at any time, such as when **Start** is pressed.

## Sizes a player can choose
Some players need bigger words, or a bigger screen. **For the player** says how small and how big yours may get, and your settings menu sets it, kept between runs:

```cas part
Settings.setTextSize(1.25);
Settings.setScreenSize(1.1);
```

Try them first with **Text 100%** in the bar at the top: words that run out of their box, or into each other, show there. **A button grows taller** for bigger words, with long ones on more lines, and in a list the next ones move down: leave them room. What's pinned to an edge stays at it, however big the screen is.

**Fits by** says how a screen grows with the window: smoothly, or in **Whole steps** (two, three, four times its size), so pixel pictures stay even.

## Lists
A list shows its parts once for each thing in it: what's in a bag, a shop's goods, a save game each.

**Show a list your code keeps:** say you have this bag:

```cas
import Item from "game";

export data Slot {
    Item kind;
    int count;
}

export single module Bag {
    Array(Slot) slots: [];
}
end
```

1. Pick the list, and under **Its items** write `Bag.slots` in **Items**. **Each is a** says `Slot` by itself.
2. In the words of a text or button in the list, `item` is the slot: `{item.count}` shows how many, `{item.kind.price}` the price in its table, and `[icon={item.kind.icon}]` its picture.
3. To make one item look different, tie a part in the list to it under **Tied to the game**: **Shown while** `item.count > 1` shows the number only where there's more than one, and `number == Bag.held` shows a frame round the one in hand (`number` is the item's place, the first being 0). **Colour** works the same way.
4. **Items go** across, down or in a **Grid**, which fills its box across and goes on below.

It follows the bag as it changes. An empty place shows the parts without the words that read `item`. A table's rows work too: write `Item`, and the list shows every item there is.

**Or give it words from code:** leave **Items** empty, write `{item}` in a text or a button, and code fills it:

```cas part
Screens.setItems(ScreenPart.Shop.Goods, ["Sword", "Shield", "Apple"]);
```

**Which one was pressed:** a button in a list sends its item's number, counting from 0. For your own list, `Bag.slots[item]` is the thing itself; for a table's rows, `Item.from(item)` is.

## Words in the world
**+ Component › Text** puts words on an entity: a name over a head, a sign. They move, turn and hide with it, and are drawn over the game's pictures. In code, `entity.text: "{damage}";` changes them.

## Tips and common problems
- **Problem:** Problems says a screen's words can't be read. **Why:** the module they name isn't exported. **Fix:** write `export` before `single module`.
- **Problem:** a button can't be clicked. **Why:** another part is over it, or it's faded right out. **Fix:** move it down the list of elements, or hide what covers it.
- **Problem:** the score is gone in the next level. **Fix:** tick **Stays when the level changes**.

## Related
- [Health, coins and a HUD](health-coins-hud.md)
- [Screens in game code](../game-code.md#screens), with fading and sliding
