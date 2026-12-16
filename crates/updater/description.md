# updater

Keeps installed copies of Cascade up to date from GitHub's releases. Copied from the earlier engine, Solis, almost unchanged.

| File | What it's for |
| --- | --- |
| `Cargo.toml` | The crate's settings and the libraries it uses. |
| `src/` | The code: see its `description.md`. |

It must never:
- run on the window's thread: every check and download runs on a thread of its own;
- install anything it hasn't checked against its published SHA-256, or download from anywhere but the repository's releases;
- update a copy that wasn't installed by the installer, or one built from the code;
- send anything about the person: only the request, naming the program.
