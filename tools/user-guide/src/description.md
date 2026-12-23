# tools/user-guide/src

| File | What it's for |
| --- | --- |
| `main.rs` | The command: where the guide is written, and its problems said. |
| `lib.rs` | Gathers the manual, the fonts, the logo and the pictures, and builds the page from them. |
| `contents.rs` | Reads `SUMMARY.md`: the chapters, in their order and groups. |
| `blocks.rs` | Markdown into blocks: headings, lists, tables, code, quotes. |
| `inline.rs` | What's inside a line: bold, links, keys. |
| `html.rs` | Blocks into HTML: steps, boxes, figures, and pictures to save. |
| `links.rs` | Where each link goes, and whether it goes anywhere. |
| `pictures.rs` | The manual's pictures: read, checked for size, and written into the page. |
| `colour.rs` | Cas in colour, by the rules Ledger colours it with. |
| `guide.rs` | The chapters, the contents and the pager put together. |

A file ending `_tests.rs` holds the tests of the file it's named after, and isn't listed.
