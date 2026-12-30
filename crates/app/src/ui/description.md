# app/src/ui

The interface's look and its shared parts. Every window is built from these, never from a version of its own; a part that's missing is added here, once.

## Already here, use it

- **Buttons:** `widgets::plain`, `primary`, `menu_button`, `dashed_button` (adding something), `hue_button`, `fields::icon_button`
- **Typing:** `fields::text_box`, `text_area`, `code_lines::code_lines` (game code), `bare_line` (no box), `search_box`; `fields::matches` for what a search keeps
- **Numbers:** `fields::number_box` with a `Number` (range, unit, axis, several values); `fields::slider`
- **Choosing:** `fields::dropdown`, `picture_dropdown`, `checkbox` and its kin, `layers`, `colour_box`; `widgets::segmented` for a few choices side by side; `fields::pin_pad` for a corner, an edge or the middle
- **Cards and rows in a panel:** `fields::card`, `card_folding`, `card_with_menu`, `card_with_switch`, `card_put_away` (folded until wanted), `row`, `tall_row`, `heading_with_remove`, `alert_bar`; `setting_row` on a settings page
- **Lists:** `frame::list_row`, `tree_row` (folding, dragging, renaming), `folder_row`, `table_row`, `column_head` with its +; `fields::rename_in` for renaming in place, `fields::drag_handle` for reordering
- **Menus:** `widgets::menu_row`, `menu_row_icon`, `menu_line`, `menu_heading`
- **A password:** `fields::password_box`
- **A page's title and its tools:** `widgets::page_head`
- **A link's row:** `fields::link_row`
- **What a game's own window is painted with:** `window_painter::WindowPainter`
- **Pop-ups:** `widgets::name_dialog` and `name_dialog_with` for asking a name, `dialog_frame` for any other, `result_list` for a list searched as you type, `popup_list` for any other that scrolls
- **Small parts:** `widgets::label`, `sentence`, `shortened`, `tag_chip`, `filter_chip`, `pill`, `keycap`, `badge`, `progress_bar`, `clickable_words`; `frame::empty_note`, `status_dot`, `message_row`
- **Pieces of pictures:** `widgets::fitted_piece`, `paint_piece`, `tile_back`
- **The game's picture in a window:** `game_picture::GamePicture`
- **Moving and zooming a drawing:** `look_around::Look`
- **Things along time, dragged and picked:** `timeline::timeline` with its `Lane`s
- **A floating bar of tools:** `tool_bar::tool_bar`, or `tool_column` standing up, or `named_bar` with names on its buttons; what the keys do, `tool_bar::key_hints`
- **Nodes joined by lines:** `graph::graph` with a `Graph`, and `graph_menu::menu` for its menu of nodes; colours in `theme::node` and `theme::value`
- **Boxes joined by arrows with words on:** `arrows::arrows`
- **Colours, sizes and type:** `theme::colour`, `size`, `text`: never a number of your own
- **The Delete key:** `widgets::delete_pressed`
- **Clicks and keys in a test:** `test_window::Window`

## The files

| File | What it's for |
| --- | --- |
| `mod.rs` | Names the parts below. |
| `theme.rs` | The look: every colour, size and font. Open it to add one. |
| `widgets.rs` | Buttons, menu rows, chips, pills, pop-ups and the other small parts. |
| `fields.rs` | What panels are filled in with: text, numbers, dropdowns, checkboxes, cards and rows. |
| `frame.rs` | Where the editor's slots go and their edges dragged, and the rows, tabs and headings of its lists. |
| `ribbon.rs` | The parts of the bar across the top, and its menu buttons. |
| `timeline.rs` | Time along a ruler, with lanes of marks and spells dragged on it, and the part of it that's used. |
| `tool_bar.rs` | Bars of buttons floating over a view, icons alone or with their names, and the pill saying what the keys do. |
| `game_picture.rs`, `game_picture.wgsl` | The game's picture put in a window, as quickly as a computer without a graphics card can; and the bars round it. |
| `window_painter.rs`, `window_painter.wgsl` | What a game's own window is painted with: the interface's shapes and words, quickly without a graphics card too. |
| `graph.rs` | The graph editor: nodes and wires on a grid that pans and zooms, for any page that edits a graph. |
| `graph_draw.rs` | How that graph looks: the grid, notes, lines and nodes. |
| `graph_menu.rs` | What opens over it: the menu of nodes, and a slot's box being filled in. |
| `look_around.rs` | One way of moving and zooming a drawing, for every view. |
| `colour_picker.rs` | The picker a colour's box opens. |
| `arrows.rs` | Boxes joined by arrows with words on them, on a grid that pans and zooms. |
| `code_lines.rs` | The box for game code: line numbers, dots for stops, words beside lines. |
| `code_colours.rs` | Cas code in colour, for the code page. |
| `test_window.rs` | A window with no screen, for tests. |
| `icons` | The icons, drawn from path text. |

A file ending `_tests.rs` holds the tests of the file it's named after, and isn't listed.
