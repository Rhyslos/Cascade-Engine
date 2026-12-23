# Cascade Flow, mocked up

Cascade's visual scripting: game code made by joining nodes instead of typing it. In full it's **Cascade Flow**; in menus and files it's a **flow**. Designed with the project lead on 2026-12-23, piece by piece, for Alpha 1's Milestone 6. The building order is in [alpha-1.md](../../alpha-1.md). Where two pictures differ in colour, `colours.png` is the last word.

| File | What it is |
|---|---|
| `page.png` | A flow's page: the top bar's own tools, a note round some nodes, and a node's right-click menu. |
| `colours.png` | A colour for each job a node has, all in a row, and words' magenta on a slot. |
| `nodes.html` | Every node, drawn: open it in a browser. Each has a number, its slots and what it does. |
| `nodes.py` | The same list as data, with the engine call each node stands for. It's what the engine's own list is made from; it goes once that's built. |
| `menu.png` | Adding a node: a line let go on the page opens a menu of only what fits. Right-click opens the same menu with everything. |
| `set.png` | Setting a variable: the ways to change it, each with its sign in Cas. |
| `check.png` | Check, with a way out for each state, and two lines going into one node. |
| `states.png` | A slime with two states, each a node a line goes into. |
| `starters.png` | Nodes that start a line, from the engine's events. |
| `own-events.png` | A flow's own events: the list on the left, and dragging one in to send or hear it (the second choice is called Hear). |
| `entered.png` | Entered picked: its settings and what it gives, in Properties. |
| `module.png` | Another module dragged in from the Library, and Who. |
| `own-nodes.png` | A node made in the flow: used twice, and what's inside it. |
| `repeating.png` | For each and Repeat, and a list's slot. |
| `waiting.png` | Wait, Wait until and Cooldown. |
| `operators.png` | Maths, comparing, and, or, not. |
| `properties.png` | A node picked: what it does, all its settings, and a note. Its In Cas card was dropped. |
| `mistakes.png` | Two ways to show a mistake; A was chosen. |
| `library.png` | A flow in the Library, and on an entity in Properties (its files end in `.cflow`, not `.cnodes`). |
| `playing.gif` | Watching a flow while the game plays. |

## The page

- **A tab of its own.** Variables, Events, States and Your nodes are lists on the left, each with a **+**; Properties is on the right; the drawer stays as it is.
- **A thick white line is what runs next,** from an arrow to an arrow, both inside their nodes. **A thin coloured line is a value,** from a round slot to a round slot, in its type's colour. A slot is a ring while open, with a box to type or choose in, and filled when joined. An arrow is hollow until joined. An open slot is never a mistake unless the node can't do without it.
- **A list's slot is four small squares** in its type's colour.
- **A coloured slot takes one line in** and gives any number; a white arrow takes any number in and gives one. A whole number may go into a number's slot, never the other way: the message offers Round.
- **Lines bend:** a double-click on a line adds a bend, a drag moves it, a right-click takes it away. Bends show while the line is pointed at.
- **Pointing at a slot** says its name and type, and its value while playing.

## Colours

- **Nodes, by job:** starts `#4a3d73` (and ends), chooses the way `#24472c`, states `#177a68`, entities `#2f4a70`, what you see `#23809e`, the world `#66482c`, sound `#7a2f36`, the flow's own nodes `#80621c`; grey `#333333` only gives a value or sets a variable, operators' tops `#474747`. A small icon says what it's about. The menu uses the same colours.
- **Slots and lines, by type:** whole number `#2f62e0`, number `#7cc8ff`, true or false `#e5484d`, choice and state `#1fa38c`, entity `#f2994a`, words `#e838c8`, place `#ffd257`, colour `#a9dd4b`; grey until something is joined.
- The project lead doesn't want purple (but for the starts), pink or plum.

## The nodes

- **Named in plain words, or Cas's own where they're plain:** Is, When, Check, Update. Get, Set and Begin play are what people already know. True and False, never Yes and No.
- **When** is for a true or false, **Check** for a choice (every option has a way out), **Is** for comparing, with "+ or is" for more questions.
- **A state is a node.** A line in changes to it; its ways out are begins, during and ends (Cas's `enter`, `update` and `exit`). Starters have **While**, any state as made.
- **Who** is whom a node acts on: itself, unless told otherwise. It waits in Properties, and comes onto the node when it's ticked there, set to someone else, or an entity's line is dropped on the node. It's always on Has tag, Has module and another module's node, where someone else is usual. Tile nodes have **Map** instead, the level's first as made.
- **Rare settings stay in Properties,** each with a ring that puts it on the node.
- **A Set node for an entity or the game has a grey twin** that only reads the value. A Set of a number, a place or a colour can slide there over some seconds (Cas's `tween`), chosen in Properties.
- **A grey node with one answer** has its slot in the top. An operator has its name in the top and its sign large in the body.
- **A value is looked up when the node using it runs.**
- **Move handles `delta` itself,** and says so when it isn't joined to something that keeps running.
- **Nobody there:** another module's node with none in the level stops that line and says so in plain words.

## Mistakes, and watching it run

- **A mistake** is a bright outline and a **!** on the node's corner; pointing at it says what's wrong and how to fix it, beside the node, not over it. It's in Problems too, where a click goes to the node. Play still works: the node is left out and its line stops there.
- **While playing,** a line that runs lights up with white and grey stripes moving the way it goes, then fades; the other white lines are grey, and the state it's in glows. **Watching**, in the top bar, chooses whose flow is seen.

## Files

- **A flow is a file in the Library** (`Slime.cflow`), and a module of the same name. **+ Code** in Properties has **New flow…** beside New code file…, and its variables are settings on each entity, as code's are. Flows and code use each other freely.
- **One way only:** a flow can be shown as Cas, or turned into a code file for good. A code file never becomes a flow.
