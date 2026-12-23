# Name of the part

> One sentence: what it does.

## When to use it
The situations this is for, in plain words. Say when something else is better.

## How to use it
1. Step one: where to click, and what to choose.
2. Step two: press `Ctrl + S`.

![What the picture shows](pictures/name.png)
Its caption, on the line under it.

> **Good to know:** something worth stopping for.

## Settings
| Setting | What it does |
|---|---|
| **Example** | What it changes in the game, not just its name. |

## Tips and common problems
- **Problem:** what you see. **Why:** what causes it. **Fix:** what to do.

## Related
- [Another page](concepts.md)

## How a page becomes a chapter (not part of a page)
`cargo run -p user-guide` builds every page into one, the guide the program opens. The checks fail when a page is missing from `SUMMARY.md`, a link goes nowhere, or a picture is missing or shown by no page.

- **Keys** go in backticks with ` + ` between them: `` `Ctrl + S` ``, `` `F2` ``. The guide draws them as keys.
- **Cas** is fenced `` ```cas `` when it's a whole file, with `end` on its last line, and `` ```cas part `` when it's a few lines of one. Both are checked: an example that doesn't load fails the checks. The guide colours them.
- **Boxes:** a quote starting **Good to know:** is a blue box, and one starting **Careful:** an amber one.
- **Links** go to another page (`zones.md`), a heading on it (`zones.md#settings`), or the references beside this folder (`../game-code.md#input`).
- **Pictures** are taken by `tools/guide-pictures`, never made by hand, and at most 200 KB each. One called `save-hero.png` is for the reader to keep: the guide gives it a button that saves it as `hero.png`.
