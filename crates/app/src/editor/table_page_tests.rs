use super::*;
use crate::editor::doc_tabs::Front;
use crate::ui::test_window::{self, Window};
use eframe::egui::Event;

/// A shop's items open on a tab: words, a whole number and a clip.
fn items() -> OpenTable {
    let mut table = Table::new("Item");
    table.columns = vec![
        Column::new("name", Kind::Words),
        Column::new("price", Kind::Whole),
        Column::new("icon", Kind::Clip),
    ];
    for (id, name, price) in [("Apple", "Apple", 5), ("Sword", "Iron sword", 120)] {
        table.rows.push(Arc::new(tables::Row {
            id: id.into(),
            cells: vec![
                Cell::Words(name.into()),
                Cell::Whole(price),
                Cell::Named(Kind::Clip, String::new()),
            ],
        }));
    }
    OpenTable::new("data/items.ctable", table, String::new())
}

#[test]
fn rows_and_columns_are_added_after_the_cursor_with_free_names() {
    let mut open = items();
    open.pick((0, 1));
    open.add_row().unwrap();
    assert_eq!(open.table.rows[1].id, "Item");
    assert_eq!(open.cursor, Some((1, 0)));
    open.add_row().unwrap();
    assert_eq!(open.table.rows[2].id, "Item2");
    open.pick((0, 1));
    open.add_column(Kind::Number, "", "").unwrap();
    assert_eq!(open.table.columns[1], Column::new("amount", Kind::Number));
    assert_eq!(open.table.rows[3].cells[1], Cell::Number(0.0));
    assert_eq!(open.cursor, Some((0, 2)));
}

#[test]
fn typed_text_sets_a_cell_or_says_why_not() {
    let mut open = items();
    open.set_text((0, 2), "7").unwrap();
    assert_eq!(open.table.rows[0].cells[1], Cell::Whole(7));
    let why = open.set_text((0, 2), "lots").unwrap_err();
    assert_eq!(why, "\"lots\" isn't a whole number.");
    open.set_text((1, 0), "IronSword").unwrap();
    assert_eq!(open.table.rows[1].id, "IronSword");
    assert!(
        open.set_text((1, 0), "apple")
            .unwrap_err()
            .contains("capital")
    );
    assert!(
        open.set_text((1, 0), "Apple")
            .unwrap_err()
            .contains("already")
    );
    open.set_text((0, 3), "Animation.Walk").unwrap();
    assert_eq!(
        open.table.rows[0].cells[2],
        Cell::Named(Kind::Clip, "Walk".into())
    );
}

#[test]
fn every_change_is_one_step_undone_and_redone_in_order() {
    let mut open = items();
    assert!(!open.step_history(true), "nothing yet");
    open.set_text((0, 2), "7").unwrap();
    open.rename_column(1, "cost").unwrap();
    assert!(open.rename_column(0, "Cost").is_err());
    open.delete_rows(0..=0);
    assert_eq!(open.table.rows.len(), 1);
    assert!(open.step_history(true));
    assert_eq!(open.table.rows[0].id, "Apple");
    assert!(open.step_history(true));
    assert_eq!(open.table.columns[1].name, "price");
    assert!(open.step_history(false));
    assert_eq!(open.table.columns[1].name, "cost");
    open.set_text((0, 1), "Pear").unwrap();
    assert!(!open.step_history(false), "a new change clears redo");
    assert!(!open.set_cell((0, 1), Cell::Words("Pear".into())));
}

#[test]
fn columns_move_change_kind_and_go_with_their_cells() {
    let mut open = items();
    open.pick((1, 2));
    assert!(open.move_column(1, 0));
    assert_eq!(open.table.columns[0].name, "price");
    assert_eq!(open.table.rows[1].cells[0], Cell::Whole(120));
    assert_eq!(open.cursor, Some((1, 1)), "the cursor goes with it");
    assert!(open.set_kind(0, Kind::Words, ""));
    assert_eq!(open.table.rows[1].cells[0], Cell::Words("120".into()));
    assert!(open.delete_column(0));
    assert_eq!(open.table.columns.len(), 2);
    assert!(open.set_row_name("Thing").is_ok());
    assert!(open.set_row_name("thing").is_err());
    assert_eq!(open.table.row_name, "Thing");
}

#[test]
fn rows_move_and_a_block_is_cleared_copied_and_pasted() {
    let mut open = items();
    open.pick((0, 0));
    assert!(open.move_row(0, 1));
    assert_eq!(open.table.rows[1].id, "Apple");
    assert_eq!(open.cursor, Some((1, 0)));
    open.pick((0, 1));
    open.step(1, 1, true);
    assert_eq!(open.copy().unwrap(), "Iron sword\t120\r\nApple\t5\r\n");
    assert!(open.clear());
    assert_eq!(open.table.rows[0].cells[1], Cell::Whole(0));
    assert_eq!(open.table.rows[1].id, "Apple", "IDs stay");
    open.pick((1, 1));
    assert!(open.paste("Pear\t3\nPlum\tfour\n"));
    assert_eq!(open.table.rows[2].cells[0], Cell::Words("Plum".into()));
    assert!(open.said[0].contains("four"), "{:?}", open.said);
}

#[test]
fn search_and_sort_change_only_what_is_shown() {
    let mut open = items();
    open.search = "iron".into();
    assert_eq!(open.shown(), &[1]);
    open.search.clear();
    open.sort = Some(Sort {
        place: 2,
        rising: false,
    });
    assert_eq!(open.shown(), &[1, 0]);
    assert_eq!(open.table.rows[0].id, "Apple", "the file keeps its order");
    open.pick((1, 0));
    open.step(1, 0, false);
    assert_eq!(open.cursor, Some((0, 0)), "moving goes in the order shown");
}

#[test]
fn csv_is_imported_as_one_step() {
    let mut open = items();
    let done = open
        .import_csv("id,price,stock\nApple,9,2\nPear,1,x\n")
        .unwrap();
    assert_eq!((done.added, done.changed, done.columns), (1, 1, 1));
    assert_eq!(open.table.rows[0].cells[1], Cell::Whole(9));
    assert!(open.step_history(true));
    assert_eq!(open.table.columns.len(), 3);
    assert_eq!(csv_path("data/items.ctable"), "data/items.csv");
}

#[test]
fn a_table_follows_its_file_or_folder_moving() {
    let mut open = items();
    open.moved("data", "stuff/data");
    assert_eq!(open.path, "stuff/data/items.ctable");
    open.moved("stuff/data/items.ctable", "stuff/data/shop.ctable");
    assert_eq!(open.name(), "shop.ctable");
    open.moved("dat", "x");
    assert_eq!(open.name(), "shop.ctable");
}

/// The grid drawn in a test window, and what it asked for.
fn draw(window: &mut Window, open: &mut OpenTable, events: Vec<Event>) -> Out {
    let mut out = Out::default();
    window.frame(events, |ui| {
        grid(
            ui,
            open,
            &TableThings::with_names(Kind::Clip, "", &["Idle", "Walk"]),
            &mut out,
        )
    });
    out
}

/// The middle of the cell at `row`, `place` (the grid drawn from the
/// window's corner).
fn cell(window: &mut Window, open: &mut OpenTable, row: usize, place: usize) -> Pos2 {
    let places = places_of(&open.table, &open.widths);
    let mut at = Pos2::ZERO;
    // Drawn once first, so the window knows where the grid is.
    window.frame(vec![], |ui| {
        let origin = ui.max_rect().min;
        let (x, w) = places[place];
        at = origin + vec2(x + w / 2.0, HEAD_H + row as f32 * ROW_H + ROW_H / 2.0);
        grid(ui, open, &TableThings::default(), &mut Out::default());
    });
    at
}

fn typed(text: &str) -> Vec<Event> {
    vec![Event::Text(text.to_string())]
}

#[test]
fn a_click_picks_a_cell_and_the_spreadsheet_keys_move_and_type() {
    let mut window = Window::new();
    let mut open = items();
    let at = cell(&mut window, &mut open, 0, 2);
    draw(&mut window, &mut open, test_window::press(at));
    draw(&mut window, &mut open, test_window::release(at));
    assert_eq!(open.cursor, Some((0, 2)));
    draw(&mut window, &mut open, test_window::key(Key::ArrowDown));
    assert_eq!(open.cursor, Some((1, 2)));
    draw(&mut window, &mut open, test_window::key(Key::Tab));
    assert_eq!(open.cursor, Some((1, 3)));
    // A key typed starts typing over the cell; Enter keeps it and moves down.
    draw(&mut window, &mut open, test_window::key(Key::ArrowLeft));
    draw(&mut window, &mut open, typed("4"));
    assert_eq!(open.typing.as_ref().map(|t| t.text.as_str()), Some("4"));
    draw(&mut window, &mut open, typed("2"));
    let out = draw(&mut window, &mut open, test_window::key(Key::Enter));
    assert!(out.changed);
    assert_eq!(open.table.rows[1].cells[1], Cell::Whole(42));
    assert!(open.typing.is_none());
    // F2 types with what's there; Esc leaves it as it was.
    open.pick((0, 1));
    draw(&mut window, &mut open, test_window::key(Key::F2));
    assert_eq!(open.typing.as_ref().map(|t| t.text.as_str()), Some("Apple"));
    draw(&mut window, &mut open, typed("s"));
    draw(&mut window, &mut open, test_window::key(Key::Escape));
    assert!(open.typing.is_none());
    assert_eq!(open.table.rows[0].cells[0], Cell::Words("Apple".into()));
    // Delete empties the cell.
    let out = draw(&mut window, &mut open, test_window::key(Key::Delete));
    assert!(out.changed);
    assert_eq!(open.table.rows[0].cells[0], Cell::Words(String::new()));
}

#[test]
fn a_value_that_doesn_t_fit_is_said_and_typing_goes_on() {
    let mut window = Window::new();
    let mut open = items();
    let at = cell(&mut window, &mut open, 0, 2);
    test_window::click(&mut window, at, &mut |ui| {
        grid(ui, &mut open, &TableThings::default(), &mut Out::default())
    });
    draw(&mut window, &mut open, typed("x"));
    let out = draw(&mut window, &mut open, test_window::key(Key::Enter));
    assert_eq!(out.said.as_deref(), Some("\"x\" isn't a whole number."));
    assert!(open.typing.is_some());
}

#[test]
fn a_cell_naming_a_thing_is_picked_from_a_list_and_a_tick_turns_over() {
    let mut window = Window::new();
    let mut open = items();
    open.add_column(Kind::Row, "Item", "next").unwrap();
    open.add_column(Kind::YesNo, "", "sold").unwrap();
    let place = |open: &OpenTable, name: &str| open.table.column(name).unwrap().0 + 1;
    let (next, sold) = (place(&open, "next"), place(&open, "sold"));
    // Narrow enough to be in the window, all of it.
    open.widths = (0..open.places()).map(|p| (p, 80.0)).collect();
    let things = TableThings::with_names(Kind::Row, "Item", &["Apple", "IronSword", "Pineapple"]);
    let mut out = Out::default();
    let click = |window: &mut Window, open: &mut OpenTable, at: Pos2, out: &mut Out| {
        test_window::click(window, at, &mut |ui| grid(ui, open, &things, out));
    };
    // A click opens the list, everything in it; typing finds one, those that
    // start so first, and Enter takes it.
    let at = cell(&mut window, &mut open, 0, next);
    click(&mut window, &mut open, at, &mut out);
    assert!(open.typing.is_some());
    let draw = |window: &mut Window, open: &mut OpenTable, events: Vec<Event>| {
        let mut out = Out::default();
        window.frame(events, |ui| grid(ui, open, &things, &mut out));
        out
    };
    draw(&mut window, &mut open, typed("app"));
    draw(&mut window, &mut open, vec![]);
    let kept = draw(&mut window, &mut open, test_window::key(Key::Enter));
    assert!(kept.changed, "{:?}", kept.said);
    let there = Cell::Named(Kind::Row, "Apple".into());
    assert_eq!(open.table.rows[0].cells[next - 1], there);
    // One that isn't there isn't kept, and one opened and left stays.
    open.pick((0, next));
    draw(&mut window, &mut open, typed("pear"));
    draw(&mut window, &mut open, vec![]);
    let said = draw(&mut window, &mut open, test_window::key(Key::Enter)).said;
    assert!(said.unwrap().contains("Nothing there is called pear"));
    draw(&mut window, &mut open, test_window::key(Key::Escape));
    assert_eq!(open.table.rows[0].cells[next - 1], there);
    // The box turns over; beside it, the cell is only picked.
    let mut at = cell(&mut window, &mut open, 1, sold);
    click(&mut window, &mut open, at, &mut out);
    assert_eq!(open.table.rows[1].cells[sold - 1], Cell::YesNo(false));
    at.x -= 28.0;
    click(&mut window, &mut open, at, &mut out);
    assert_eq!(open.table.rows[1].cells[sold - 1], Cell::YesNo(true));
    draw(&mut window, &mut open, test_window::key(Key::Enter));
    assert_eq!(open.table.rows[1].cells[sold - 1], Cell::YesNo(false));
    assert!(open.typing.is_none());
}

#[test]
fn a_heading_click_sorts_and_again_turns_it_round() {
    let mut window = Window::new();
    let mut open = items();
    let mut at = cell(&mut window, &mut open, 0, 2);
    at.y -= ROW_H;
    test_window::click(&mut window, at, &mut |ui| {
        grid(ui, &mut open, &TableThings::default(), &mut Out::default())
    });
    assert_eq!(
        open.sort,
        Some(Sort {
            place: 2,
            rising: true
        })
    );
    test_window::click(&mut window, at, &mut |ui| {
        grid(ui, &mut open, &TableThings::default(), &mut Out::default())
    });
    assert_eq!(open.shown(), &[1, 0]);
}

#[test]
fn every_table_sorts_the_same_way_on_a_heading_s_clicks() {
    let first = Sort::clicked(None, 2);
    assert_eq!(
        first,
        Some(Sort {
            place: 2,
            rising: true
        })
    );
    let second = Sort::clicked(first, 2);
    assert_eq!(
        second,
        Some(Sort {
            place: 2,
            rising: false
        })
    );
    assert_eq!(Sort::clicked(second, 2), None, "then the own order");
    assert_eq!(
        Sort::clicked(second, 1),
        Some(Sort {
            place: 1,
            rising: true
        })
    );
    assert_eq!(Sort::arrow(first, 2), " ↑");
    assert_eq!(Sort::arrow(second, 2), " ↓");
    assert_eq!(Sort::arrow(first, 0), "");
    let mut rows = vec!["bat", "Ant", "cat"];
    Sort::order(first, &mut rows, |r, _| r.to_string());
    assert_eq!(rows, ["Ant", "bat", "cat"], "any case");
    Sort::order(second, &mut rows, |r, _| r.to_string());
    assert_eq!(rows, ["cat", "bat", "Ant"]);
}

/// Drags in the grid from `from` to `to`, a few steps on the way.
fn drag(window: &mut Window, open: &mut OpenTable, from: Pos2, to: Pos2) -> bool {
    let mut changed = draw(window, open, test_window::press(from)).changed;
    for step in 1..=4 {
        let at = from + (to - from) * (step as f32 / 4.0);
        changed |= draw(window, open, vec![Event::PointerMoved(at)]).changed;
    }
    changed |= draw(window, open, test_window::release(to)).changed;
    changed
}

#[test]
fn a_heading_dragged_moves_its_column_and_its_edge_resizes_it() {
    let mut window = Window::new();
    let mut open = items();
    let names = |open: &OpenTable| -> Vec<String> {
        open.table.columns.iter().map(|c| c.name.clone()).collect()
    };
    let before = names(&open);
    // The first column's heading dragged past the second.
    let first = cell(&mut window, &mut open, 0, 1) - vec2(0.0, ROW_H);
    let past = cell(&mut window, &mut open, 0, 2) + vec2(40.0, -ROW_H);
    assert!(drag(&mut window, &mut open, first, past));
    let after = names(&open);
    assert_eq!(after[0], before[1]);
    assert_eq!(after[1], before[0]);
    // The IDs' right edge dragged 30 to the right: wider, for looking.
    let places = places_of(&open.table, &open.widths);
    let edge = cell(&mut window, &mut open, 0, 0) + vec2(places[0].1 / 2.0, -ROW_H);
    assert!(!drag(&mut window, &mut open, edge, edge + vec2(30.0, 0.0)));
    assert_eq!(open.widths.get(&0), Some(&(places[0].1 + 30.0)));
}

#[test]
fn a_picked_row_dragged_by_its_id_moves() {
    let mut window = Window::new();
    let mut open = items();
    let ids = |open: &OpenTable| -> Vec<String> {
        open.table.rows.iter().map(|r| r.id.clone()).collect()
    };
    let before = ids(&open);
    let first = cell(&mut window, &mut open, 0, 0);
    draw(&mut window, &mut open, test_window::press(first));
    draw(&mut window, &mut open, test_window::release(first));
    assert_eq!(open.cursor, Some((0, 0)));
    let below = cell(&mut window, &mut open, 1, 0) + vec2(0.0, ROW_H / 2.0 + 2.0);
    assert!(drag(&mut window, &mut open, first, below));
    let after = ids(&open);
    assert_eq!(after[0], before[1]);
    assert_eq!(after[1], before[0]);
}

#[test]
fn a_new_column_takes_the_name_typed_and_goes_after_the_rows_names_at_the_end() {
    let mut open = items();
    // The cursor on the rows' names: the new column goes at the end, not
    // before the first.
    open.pick((0, 0));
    let before = open.table.columns.len();
    open.add_column(Kind::Words, "", "colour").unwrap();
    assert_eq!(open.table.columns.len(), before + 1);
    assert_eq!(
        open.table.columns[before],
        Column::new("colour", Kind::Words)
    );
    assert_eq!(open.cursor, Some((0, before + 1)));
    // A name a column has already is said, and nothing is added.
    assert!(open.add_column(Kind::Words, "", "colour").is_err());
    assert_eq!(open.table.columns.len(), before + 1);
}

#[test]
fn a_column_is_renamed_in_its_right_click_menu_which_stays_open_while_typing() {
    let mut window = Window::new();
    let mut open = items();
    let mut at = cell(&mut window, &mut open, 0, 1);
    at.y -= ROW_H;
    let right = |pressed| Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    draw(
        &mut window,
        &mut open,
        vec![Event::PointerMoved(at), right(true)],
    );
    draw(&mut window, &mut open, vec![right(false)]);
    draw(&mut window, &mut open, vec![]);
    draw(&mut window, &mut open, vec![]);
    let field = window.find("The column's name").center();
    draw(&mut window, &mut open, test_window::press(field));
    draw(&mut window, &mut open, test_window::release(field));
    draw(&mut window, &mut open, vec![]);
    assert!(window.find("The column's name").is_positive(), "still open");
    // Select what's there and type over it.
    draw(
        &mut window,
        &mut open,
        vec![Event::Key {
            key: Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        }],
    );
    draw(&mut window, &mut open, typed("weight"));
    let out = draw(&mut window, &mut open, test_window::key(Key::Enter));
    draw(&mut window, &mut open, vec![]);
    assert_eq!(open.table.columns[0].name, "weight", "{:?}", out.said);
}

#[test]
fn a_table_s_settings_are_in_properties_its_column_renamed_there() {
    let mut editor = Editor::headless();
    let mut open = items();
    open.pick((0, 2));
    editor.tables.push(open);
    editor.in_front = Front::Table(0);
    let mut window = Window::high(600.0);
    let slot = Rect::from_min_size(Pos2::ZERO, vec2(320.0, 580.0));
    let mut draw = |ui: &mut Ui| editor.table_properties(ui, slot);
    window.frame(vec![], &mut draw);
    assert!(window.find("What each row is").is_positive());
    let name = window.find("The column's name here").center();
    test_window::click(&mut window, name, &mut draw);
    window.frame(
        vec![Event::Key {
            key: Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        }],
        &mut draw,
    );
    window.frame(typed("cost"), &mut draw);
    window.frame(test_window::key(Key::Enter), &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(editor.tables[0].table.columns[1].name, "cost");
}
