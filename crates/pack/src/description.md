# pack/src

## Already here, use it

- **Reading a file that may be in a finished game's pack:** `read`, `open` and `is_file` (`mount.rs`), which read the disk everywhere else
- **Squeezing a file for a pack:** `Stored::new`, for several at once on threads
- **Writing a pack:** `write`, with the last one so what's the same stays where it was

## The files

| File | What it's for |
| --- | --- |
| `lib.rs` | What the crate offers. |
| `format.rs` | How a pack is laid out: its header, its index, and what ends a program with one in it. |
| `parts.rs` | A pack's bytes, whichever files they're in: one, several, or the end of a program. |
| `read.rs` | Opening a pack and reading its files, whole or as they're needed, each checked to be as it was packed. |
| `write.rs` | Writing a pack: squeezing files, where each goes, and putting one at the end of a program. |
| `lock.rs` | Mixing a pack's bytes so ordinary tools don't open its files. |
| `mount.rs` | A pack's files read as if they were in a folder. |
| `tests.rs` | The crate's tests. |
