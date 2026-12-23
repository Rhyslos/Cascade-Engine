# Languages

> The game's words in more than one language, with a list of what's still missing.

## When to use it
When you want the game to be played in another language. It's easiest if words that will be translated go through it from the start.

## How to use it
1. Choose **File › Project settings › Languages**.
2. Click **+ Language** and choose one.
3. Click **Open the Translations tab**.
4. **+ Key** adds a line. A key is a short name for it: `Shop.Welcome`.
5. Click a cell and type the words. `Enter` keeps them.

![The Languages page](pictures/languages.png)
The bar beside each language shows how much of it is translated.

The first language is the **main** one, the one you write in. Where another language has no line yet, the main one's is shown, so the game works all along.

**Lines with values** have names in braces: `Welcome, {name}!`

**On a screen,** write `{Language.text(Text.Shop.Welcome)}` as a text's words.

**In code:**

```cas
import Lang, Language, Text from "game";

export single module Greeter {
    method greet(string who) {
        print(Language.text(Text.Shop.Welcome, ["name": who]));
    }
    method norsk() {
        Language.use(Lang.Nb);
    }
}
end
```

The language the player chose is kept for the next time they play. A [conversation's](conversations.md) lines are in the list by themselves.

**Send it to a translator:** **Export spreadsheet** writes `translations.csv` in the project's folder, with a column for each language. When it comes back, **Import** reads it in.

## Tips and common problems
- **Problem:** a key isn't found in code. **Why:** it's the start of another key: `Shop` beside `Shop.Welcome`. **Fix:** rename it `Shop.Name`.

## Related
- [Translations in game code](../game-code.md#translations)
