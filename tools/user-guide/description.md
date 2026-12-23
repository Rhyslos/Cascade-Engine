# tools/user-guide

Builds the user guide: the pages of `docs/manual` as one HTML page, with its style, script, fonts and pictures inside it, so it opens without the internet. `cargo run -p user-guide` writes it to `target/user-guide/index.html`, where a copy built from the code finds it, and the Windows build puts it beside the program. No libraries: the small Markdown reader is its own.

| File or folder | What it's for |
| --- | --- |
| `Cargo.toml` | The crate. |
| `src/` | The builder. |
| `assets/` | The page around the chapters: its frame, its look and its behaviour. |
| `tests/` | The real manual, built. |
