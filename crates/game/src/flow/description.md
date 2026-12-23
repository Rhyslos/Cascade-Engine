# game/src/flow

Cascade Flow: game code made by joining nodes on a page. A flow (`Slime.cflow`) is turned into Cas and loaded with the game's other code, so everything Cas does for code it does for a flow.

## Already here, use it

- **A new node:** a row in `nodes.toml`. The menu, the page, Properties and the Cas all follow from it; never draw or handle one by hand
- **A node's slots, answers and ways out as they are now:** `shape::View` (`shape.rs`)
- **Whether a value can go in a slot:** `Type::fits` (`types.rs`)
- **Renaming, copying or moving a flow's own things:** `naming::Thing` with `Flow::rename`, `duplicate`, `reorder`
- **A flow's file:** `read` and `write` (`mod.rs`)
- **All of a game's flows as Cas:** `project::make`, with what they know of the game from `project::known`

## The files

| File | What it's for |
| --- | --- |
| `mod.rs` | A flow and its file: nodes, lines, variables, events, lists of choices, and its own nodes. |
| `nodes.toml` | The one list of nodes: each one's name, colour, slots and the Cas it becomes. Open it for a new node; how a row is written is at its top. |
| `list.rs` | Reads `nodes.toml`, and adds the Set and Get twins and the slots every sliding node has. |
| `gather.rs` | Making several nodes into one of the flow's own, or saying why they can't be. |
| `naming.rs` | A flow's variables, events, states and own nodes by name: free names, renaming with everything following, copying, reordering. |
| `types.rs` | The types of values, what fits into what, and their names. |
| `shape.rs` | One node as it looks on a page, with what follows from its variable, list or module; and what's known of the game. |
| `to_cas.rs` | Turns a flow into Cas, saying which node each line is from and what's wrong. |
| `project.rs` | All of a game's flows at once, knowing its code and each other. |
| `tests.rs` | Flows made, checked and played: every node, and small flows from start to end. |
