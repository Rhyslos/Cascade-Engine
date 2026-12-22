# game

The running game, apart from the editor and from drawing: games ship without the editor, and the renderer only draws what it's handed.

| File or folder | What it's for |
| --- | --- |
| `Cargo.toml` | The crate's settings and libraries. Luau is reached through Cas, as `cas::mlua`, never by itself. |
| `src/` | The code. |
| `proptest-regressions/` | Cases the random tests once failed on. |
