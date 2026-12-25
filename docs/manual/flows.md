# Flows: code made of nodes

> Join nodes with lines instead of typing code. It's called Cascade Flow.

## When to use it
When you'd rather see what happens than read it. A flow can do what code can, and the two work side by side: an entity can have both, and each can use the other. Big sums are easier to read as code.

## How to use it
1. Pick an entity, and choose **+ Code › New flow…**. Name it after what it's for, such as `Coin`.
2. Right-click the page to add a node. Type a few letters to find one.
3. Drag from a node's white arrow to the next node: that's what runs next.
4. Press `Ctrl + S`, and **Play**.

![A flow's page](pictures/flow.png)
Part of the first level's hero, made as a flow. Thick white lines say what runs next; thin coloured ones carry a value.

**The two kinds of line**
- **White, from arrow to arrow:** this runs, then that.
- **Coloured, from slot to slot:** a value goes from one node to another. The colour says what kind, and a line only fits where its value does.

A slot with no line has a box to type or choose in. Let a line go on the empty page, and a menu offers only the nodes that fit it.

**Where a flow starts:** with a node such as **Begin play**, **Update** (every tick), or one of the events: **Entered**, **Landed**, **Clicked**. A node nothing leads to never runs.

## The lists on the left
| List | What it's for |
|---|---|
| **Variables** | What it remembers, such as hearts. Each entity can start with its own, in Properties. Drag one onto the page to get it or set it. |
| **Events** | What it can tell others, such as `Died`. Drag one in to send it, or to hear it. |
| **States** | What it's doing, one at a time: walking, hurt. A line into a state changes to it, and other nodes can run only while in it. |
| **Your nodes** | Several nodes made into one. Pick them, right-click, and choose **Make into one node**. |

## Seeing it run
While the game plays, the lines that run light up and the state it's in glows. **Watching**, at the top, chooses whose flow you see.

## Flows and code
- **Show as Cas**, in Properties, shows the code the flow becomes. It's a good way to learn [Cas](cas.md).
- **Make it a code file…**, in the same place, turns the flow into code for good. A code file never becomes a flow again.

`samples/flow-level` is the [first level](first-level.md) again, made with flows.

## Keys
| Action | Shortcut |
|---|---|
| Add a node | Right-click the page |
| Bring everything into view | `F` |
| Copy, cut, paste | `Ctrl + C`, `Ctrl + X`, `Ctrl + V` |
| Duplicate | `Ctrl + D` |
| Delete what's picked | `Delete` |

## Tips and common problems
- **Problem:** nothing happens. **Why:** the flow isn't on an entity, or its nodes aren't joined to one that starts. **Fix:** look under **On** in Properties, and follow the white line back to a start.
- **Problem:** a node has a bright outline and a **!**. **Why:** something in it is missing. **Fix:** rest the pointer on it to read what. The rest of the flow still plays.
- **Problem:** a line won't join. **Why:** the value is of another kind. **Fix:** put a node between them, such as **Round** from a number to a whole number.

## Related
- [Game code: the basics](game-code-basics.md)
- [Links](links.md)
