# patches

Small stand-ins for libraries Cascade can't use as they are. When a library Cascade needs depends on something whose licence isn't on the accepted list (`about.toml`), and that dependency can't be switched off, a small permissive stand-in with the same interface lives here, and the root `Cargo.toml`'s `[patch.crates-io]` points the library at it. Each is written from the interface alone, with no code taken from the original, and has its own tests.

| Folder | Stands in for | Needed by | Original licence | What it does |
| --- | --- | --- | --- | --- |
| `triple_buffer/` | `triple_buffer` | `kira` (sound) | MPL-2.0 | Hands the newest command to the sound thread without waiting. Its whole code and tests are in `src/lib.rs`. |

If the library drops the dependency, or changes what it uses, the patch is removed or updated.
