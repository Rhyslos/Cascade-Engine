# app/src/ui/icons

Small line drawings on a 16 by 16 grid, kept as path text, so they're sharp at any size and take any colour.

## Already here, use it

- **An icon:** `icon(painter, rect, Icon::Play, ink)`: look through `Icon` in `paths.rs` before drawing a new one

## The files

| File | What it's for |
| --- | --- |
| `mod.rs` | Draws an icon, its line weight following its size. |
| `paths.rs` | The table of icons: each one's name and drawing. A new icon goes here. |
| `reader.rs` | Reads path text into lines. |

A file ending `_tests.rs` holds the tests of the file it's named after, and isn't listed.
