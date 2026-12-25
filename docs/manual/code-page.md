# Writing code

> The code page, its mistakes, code kept inside an entity, and using another code editor.

## When to use it
Whenever you write game code in Cascade.

## How to use it
- **Open it:** double-click a `.cas` file in the Library, click **Open code** on a component's card, or click a mistake in Problems.
- **Save and check:** `Ctrl + S`. The game's code is read again, and the mistakes in this file are listed under it. Click one to go to its line.

![Mistakes under the code](pictures/code-mistakes.png)
Each mistake has its line, what's wrong, and nearly always what to write instead.

A click beside a line's number makes the game [stop there](stopping-code.md).

The page shows one file at a time. Save it before you open another.

> **Good to know:** with mistakes in the code, Play opens the Game tab but the game stands still. Press **Stop**, fix what Problems lists, and play again.

## Built-in code
Code can live inside a saved entity's own file, so it goes wherever the entity goes. The templates' code does.

1. Open the entity's file, and pick its top entity.
2. Choose **+ Code › Built-in code**.

Use it for code that only makes sense on that one thing. Use a file of its own for code several things share.

## Another code editor
**Open elsewhere** opens the file in the program your computer uses for `.cas` files. Cascade notices when you save there, and reads the code again. **Ledger** is made for Cas: it colours it, and suggests what to write.

Ledger knows Cascade's own names too, such as `entity` and everything in `"game"`: it checks them, suggests them, and says what each is for when the mouse rests on it. Open the game in Cascade once first, so that Cascade can leave its library there for Ledger. When you add something to the game, such as a sound or a tag, Ledger knows it as soon as Cascade has it open.

## Colours
| Colour | What it is |
|---|---|
| Green | The words that give code its shape: `module`, `init`, `method`. |
| Soft green | Questions, loops and waiting: `is`, `loop`, `after`. |
| Blue | Values: text, numbers, `true`, `nothing`. |
| Pale blue | Types: `int`, `Vector2`. |
| Teal | Modules, and other names with a capital. |
| Grey blue, slanted | Comments. |
| Purple | The game's own actions, on the code page: `Action.Jump`. |

## Tips and common problems
- **Problem:** another file doesn't open. **Why:** this one has changes not saved. **Fix:** press `Ctrl + S`, and open it again.
- **Problem:** two files clash. **Why:** both `export` something with the same name. **Fix:** rename one, or take `export` off it.

## Related
- [Game code: the basics](game-code-basics.md)
- [Finding problems](finding-problems.md)
