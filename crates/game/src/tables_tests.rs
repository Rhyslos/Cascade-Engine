//! Data tables' tests: files written and read back, damaged ones refused,
//! names refused in plain words, cells typed, CSV and spreadsheet text
//! with quotes, commas and line breaks, copy and paste, and game code
//! reading a table by name through Cas's `attach`.

use crate::bridge::{Bridge, ClipNames, Names, library_with_tables};
use crate::clips::{Clip, Clips};
use crate::input::Frame;
use crate::tables::{self, Cell, Column, Kind, Row, Table};
use crate::tables_text::{self, Imported};
use crate::world::World;
use proptest::prelude::*;
use std::collections::BTreeMap;
use std::sync::Arc;

/// A shop's items: words, a whole number, a number and a clip.
fn items() -> Table {
    let mut table = Table::new("Item");
    table.columns = vec![
        Column::new("name", Kind::Words),
        Column::new("price", Kind::Whole),
        Column::new("weight", Kind::Number),
        Column::new("icon", Kind::Clip),
    ];
    let row = |id: &str, name: &str, price: i64, weight: f64, icon: &str| {
        Arc::new(Row {
            id: id.into(),
            cells: vec![
                Cell::Words(name.into()),
                Cell::Whole(price),
                Cell::Number(weight),
                Cell::Named(Kind::Clip, icon.into()),
            ],
        })
    };
    table.rows = vec![
        row("Apple", "Apple", 5, 0.25, "Idle"),
        row(
            "IronSword",
            "Iron \"sword\", {sharp}\nand old \\",
            120,
            3.0,
            "Walk",
        ),
        row("Debt", "", -40, -1.5, ""),
    ];
    table
}

/// The clips game code knows: Idle and Walk.
fn clips() -> BTreeMap<String, Clips> {
    let mut clips = Clips::new("hero");
    clips.clips.push(Clip::new("Walk", vec!["w1".into()]));
    clips.clips.push(Clip::new("Idle", vec!["i1".into()]));
    BTreeMap::from([("hero".to_string(), clips)])
}

/// Runs `source` one tick with `tables` in its library, and what it
/// printed.
fn run(source: &str, tables: &[(String, Table)]) -> Vec<String> {
    let mut bridge = Bridge::cas_with_tables(
        source,
        "shop.cas",
        1,
        &[],
        clips(),
        &[],
        &Names::default(),
        tables,
        &[],
    )
    .unwrap();
    bridge
        .tick(&mut World::default(), &Frame::default(), 1)
        .unwrap();
    bridge.take_printed()
}

#[test]
fn a_table_file_is_written_a_row_a_line_and_read_back_whole() {
    let table = items();
    let text = tables::write(&table);
    assert!(
        text.starts_with("format = 2\nrow = \"Item\"\ncolumns = [\n"),
        "{text}"
    );
    assert!(
        text.contains("    { name = \"price\", kind = \"whole\" },\n"),
        "{text}"
    );
    assert!(
        text.contains("    [\"Apple\", \"Apple\", 5, 0.25, \"Idle\"],\n"),
        "{text}"
    );
    assert_eq!(tables::read(&text).unwrap(), table);
    let empty = Table::new("Crop");
    assert_eq!(tables::read(&tables::write(&empty)).unwrap(), empty);
}

#[test]
fn a_new_table_is_named_from_its_file_with_one_column_and_one_row() {
    let table = Table::starting("items");
    assert_eq!(table.row_name, "Item");
    assert_eq!(table.columns, vec![Column::new("name", Kind::Words)]);
    assert_eq!(table.rows[0].id, "Item");
    assert_eq!(tables::row_name_for("enemies"), "Enemy");
    assert_eq!(tables::row_name_for("weather"), "WeatherRow");
    assert_eq!(tables::row_name_for("shop prices"), "ShopPrice");
    assert_eq!(tables::row_name_for("123"), "Row");
}

#[test]
fn damaged_files_are_refused_saying_why() {
    for (text, why) in [
        ("rows = [", "it's damaged"),
        ("format = 9", "newer Cascade Engine"),
        ("row = \"item\"", "starts with a capital"),
        (
            "row = \"Item\"\ncolumns = [{ name = \"price\" }]",
            "no kind Cascade knows",
        ),
        (
            "row = \"Item\"\ncolumns = [{ name = \"Price\", kind = \"whole\" }]",
            "small letter",
        ),
        (
            "row = \"Item\"\ncolumns = [{ name = \"data\", kind = \"whole\" }]",
            "Cas's own words",
        ),
        (
            "row = \"Item\"\ncolumns = [{ name = \"aB\", kind = \"whole\" }, { name = \"ab\", kind = \"words\" }]",
            "capitals alone",
        ),
        (
            "row = \"Item\"\ncolumns = [{ name = \"price\", kind = \"whole\" }]\nrows = [[\"Apple\", \"five\"]]",
            "row Apple's price isn't a whole number",
        ),
        (
            "row = \"Item\"\ncolumns = [{ name = \"price\", kind = \"whole\" }]\nrows = [[\"Apple\"]]",
            "has 0 cells",
        ),
        (
            "row = \"Item\"\nrows = [[\"AppleX\"], [\"Applex\"]]",
            "capitals alone",
        ),
        (
            "row = \"Item\"\ncolumns = [{ name = \"price\", kind = \"whole\" }]\nrows = [[\"Apple\", 9007199254740992]]",
            "a whole number Cas can hold",
        ),
        (
            "row = \"Item\"\ncolumns = [{ name = \"icon\", kind = \"clip\" }]\nrows = [[\"Apple\", \"two words\"]]",
            "an animation's name",
        ),
    ] {
        let error = tables::read(text).unwrap_err();
        assert!(error.0.contains(why), "{text}: {error}");
    }
    let big = format!("row = \"Item\"\n#{}", "x".repeat(tables::MAX_BYTES));
    assert!(tables::read(&big).unwrap_err().0.contains("bigger than"));
}

#[test]
fn names_game_code_cannot_use_are_refused_with_a_suggestion() {
    let table = items();
    assert!(table.id_problem("Pear", None).is_none());
    assert!(
        table
            .id_problem("iron sword", None)
            .unwrap()
            .contains("IronSword")
    );
    assert!(
        table
            .id_problem("Iron sword", None)
            .unwrap()
            .contains("IronSword")
    );
    assert!(
        table
            .id_problem("Apple", None)
            .unwrap()
            .contains("already a row")
    );
    assert!(table.id_problem("Apple", Some(0)).is_none());
    assert!(
        table
            .id_problem("Maths", None)
            .unwrap()
            .contains("Cas's own")
    );
    assert!(
        table
            .column_problem("Days to grow", None)
            .unwrap()
            .contains("daysToGrow")
    );
    assert!(
        table
            .column_problem("Price", None)
            .unwrap()
            .contains("price")
    );
    assert!(
        table
            .column_problem("update", None)
            .unwrap()
            .contains("Cas's own")
    );
    assert_eq!(table.free_id("Apple"), "Apple2");
    assert_eq!(table.free_column("price"), "price2");
    assert_eq!(tables::label_of("daysToGrow"), "Days to grow");
}

#[test]
fn cells_are_typed_as_their_column_holds() {
    use tables_text::parse_cell;
    assert_eq!(parse_cell(Kind::Whole, " 12 "), Ok(Cell::Whole(12)));
    assert_eq!(parse_cell(Kind::Whole, "5.0"), Ok(Cell::Whole(5)));
    assert!(parse_cell(Kind::Whole, "5.5").is_err());
    assert!(parse_cell(Kind::Whole, "9007199254740992").is_err());
    assert_eq!(parse_cell(Kind::Number, "-0.5"), Ok(Cell::Number(-0.5)));
    assert!(parse_cell(Kind::Number, "NaN").is_err());
    assert!(parse_cell(Kind::Number, "inf").is_err());
    assert_eq!(
        parse_cell(Kind::Words, "a\r\nb"),
        Ok(Cell::Words("a\nb".into()))
    );
    assert_eq!(
        parse_cell(Kind::Clip, "Animation.Walk"),
        Ok(Cell::Named(Kind::Clip, "Walk".into()))
    );
    assert_eq!(
        parse_cell(Kind::Clip, ""),
        Ok(Cell::Named(Kind::Clip, String::new()))
    );
    assert!(parse_cell(Kind::Clip, "two words").is_err());
}

#[test]
fn changing_what_a_column_holds_keeps_the_cells_that_fit() {
    let mut table = items();
    table.change_kind(1, Kind::Number, "");
    assert_eq!(table.rows[0].cells[1], Cell::Number(5.0));
    table.change_kind(2, Kind::Whole, "");
    assert_eq!(table.rows[1].cells[2], Cell::Whole(3));
    assert_eq!(table.rows[0].cells[2], Cell::Whole(0));
    table.change_kind(0, Kind::Clip, "");
    assert_eq!(
        table.rows[0].cells[0],
        Cell::Named(Kind::Clip, "Apple".into())
    );
    assert_eq!(
        table.rows[1].cells[0],
        Cell::Named(Kind::Clip, String::new())
    );
}

#[test]
fn csv_out_and_back_in_keeps_the_table_and_its_quotes() {
    let table = items();
    let csv = tables_text::to_csv(&table);
    assert!(csv.starts_with("id,name,price,weight,icon\r\n"), "{csv}");
    assert!(
        csv.contains("\"Iron \"\"sword\"\", {sharp}\nand old \\\""),
        "{csv}"
    );
    let mut empty = Table::new("Item");
    empty.columns = table.columns.clone();
    let done = tables_text::import_csv(&mut empty, &csv).unwrap();
    assert_eq!(done.added, 3);
    assert!(done.notes.is_empty(), "{:?}", done.notes);
    assert_eq!(empty, table);
}

#[test]
fn importing_csv_matches_rows_by_id_and_adds_what_is_missing() {
    let mut table = items();
    let csv = "id,Price,stock,colour\napple,7,3,red\nPear,2,,blue\nIronSword,lots,1,\n";
    let done = tables_text::import_csv(&mut table, csv).unwrap();
    assert_eq!(
        (done.added, done.changed, done.columns),
        (1, 2, 2),
        "{done:?}"
    );
    assert_eq!(table.rows[0].cells[1], Cell::Whole(7));
    assert_eq!(table.rows[3].id, "Pear");
    assert_eq!(table.column("stock").unwrap().1.kind, Kind::Whole);
    assert_eq!(table.column("colour").unwrap().1.kind, Kind::Words);
    assert_eq!(table.rows[1].cells[1], Cell::Whole(120));
    assert!(
        done.notes[0].contains("Row IronSword's price was \"lots\""),
        "{done:?}"
    );
    assert_eq!(
        tables_text::import_csv(&mut table, ""),
        Err("it's empty".to_string())
    );
    let _: Imported = done;
}

#[test]
fn a_block_copies_as_spreadsheet_text_and_pastes_back() {
    let table = items();
    assert_eq!(tables_text::copy(&table, 0..=0, 2..=2), "5");
    let block = tables_text::copy(&table, 0..=1, 0..=2);
    assert_eq!(
        block,
        "Apple\tApple\t5\r\nIronSword\t\"Iron \"\"sword\"\", {sharp}\nand old \\\"\t120\r\n"
    );
    let mut other = items();
    let (notes, added) = tables_text::paste(&mut other, 2, 2, "1\t2.5\n3\tfour\n");
    assert_eq!(added, 1);
    assert_eq!(other.rows[2].cells[1], Cell::Whole(1));
    assert_eq!(other.rows[2].cells[2], Cell::Number(2.5));
    assert_eq!(other.rows[3].id, "Item");
    assert_eq!(other.rows[3].cells[1], Cell::Whole(3));
    assert!(notes[0].contains("four"), "{notes:?}");
    let (notes, _) = tables_text::paste(&mut other, 0, 0, "Pear\nPear\n");
    assert_eq!(other.rows[0].id, "Pear");
    assert!(notes[0].contains("already a row"), "{notes:?}");
}

#[test]
fn spreadsheet_text_is_read_within_limits() {
    assert_eq!(
        tables_text::parse("a,\"b,\nc\"\r\nd,e", ',').unwrap(),
        vec![vec!["a", "b,\nc"], vec!["d", "e"]]
    );
    let wide = vec!["x"; tables::MAX_COLUMNS + 2].join(",");
    assert!(
        tables_text::parse(&wide, ',')
            .unwrap_err()
            .contains("fields")
    );
    let long = "x\n".repeat(tables::MAX_ROWS + 3);
    assert!(tables_text::parse(&long, ',').unwrap_err().contains("rows"));
}

#[test]
fn game_code_reads_a_row_s_values_by_name() {
    let source = r#"
import Item, Animation from "game";

print(Item.IronSword.price, Item.Apple.weight, Item.Apple.icon, Item.Debt.icon);
print(Item.IronSword.name);
Item pick: Item.Debt;
print(pick.price, pick.weight, pick.name == "");
int total: 0;
loop (Item i in Item) {
    total +: i.price;
}
print(total, Item.IronSword.icon == Animation.Walk);
end
"#;
    let printed = run(source, &[("items.ctable".into(), items())]);
    assert_eq!(
        printed.join("\n"),
        "120 0.25 Idle nothing\nIron \"sword\", {sharp}\nand old \\\n-40 -1.5 true\n85 true"
    );
}

#[test]
fn a_misspelt_row_or_column_is_a_mistake_before_the_game_runs() {
    let tables = [("items.ctable".to_string(), items())];
    for (line, why) in [
        (
            "print(Item.IronSwrod.price);",
            "`Item` has no option called `IronSwrod`",
        ),
        ("print(Item.Apple.prise);", "prise"),
        ("Item.Apple.price: 3;", "attached"),
    ] {
        let source = format!("import Item from \"game\";\n{line}\nend\n");
        let error = Bridge::cas_with_tables(
            &source,
            "shop.cas",
            1,
            &[],
            clips(),
            &[],
            &Names::default(),
            &tables,
            &[],
        )
        .unwrap_err();
        assert!(error.0.contains(why), "{line}: {error}");
    }
}

#[test]
fn an_empty_table_and_one_with_no_columns_are_still_there() {
    let mut empty = items();
    empty.rows.clear();
    let bare = Table::starting("crops");
    let mut bare = bare;
    bare.columns.clear();
    Arc::make_mut(&mut bare.rows[0]).cells.clear();
    let source =
        "import Item, Crop from \"game\";\nprint(Item.NoItemsYet.price, Crop.Crop);\nend\n";
    let printed = run(
        source,
        &[
            ("items.ctable".into(), empty),
            ("crops.ctable".into(), bare),
        ],
    );
    assert_eq!(printed.join("\n"), "0 Crop");
}

#[test]
fn tables_named_as_another_or_as_the_engine_s_are_left_out_saying_so() {
    let mut clash = items();
    clash.row_name = "Hit".into();
    let (text, notes) = library_with_tables(
        &[],
        &ClipNames::of(clips().values()),
        &[],
        &Names::default(),
        &[
            ("items.ctable".into(), items()),
            ("more.ctable".into(), items()),
            ("hits.ctable".into(), clash),
        ],
    );
    assert!(
        text.contains("export state Item = [Apple, IronSword, Debt];"),
        "{text}"
    );
    assert!(text.trim_end().ends_with("end"), "{text}");
    assert!(notes[0].contains("more.ctable is left out"), "{notes:?}");
    assert!(notes[1].contains("hits.ctable is left out"), "{notes:?}");
}

#[test]
fn a_clip_no_clips_file_has_reads_as_nothing_with_a_note() {
    let mut table = items();
    Arc::make_mut(&mut table.rows[0]).cells[3] = Cell::Named(Kind::Clip, "Jump".into());
    let printed = run(
        "import Item from \"game\";\nprint(Item.Apple.icon);\nend\n",
        &[("items.ctable".into(), table)],
    );
    let printed = printed.join("\n");
    assert!(
        printed.contains("row Apple's icon names the animation Jump, which no animations file has"),
        "{printed}"
    );
    assert!(printed.ends_with("nothing"), "{printed}");
}

#[test]
fn a_big_table_is_read_in_game_code() {
    let mut table = Table::new("Thing");
    for n in 0..8 {
        table
            .columns
            .push(Column::new(format!("value{n}"), Kind::Number));
    }
    for n in 0..2_000 {
        let id = format!("Thing{n}");
        let row = table.new_row(id);
        table.rows.push(Arc::new(row));
    }
    let started = std::time::Instant::now();
    let printed = run(
        "import Thing from \"game\";\nprint(Thing.Thing1999.value7);\nend\n",
        &[("things.ctable".into(), table)],
    );
    assert_eq!(printed.join("\n"), "0.0");
    eprintln!("2,000 rows of 8 numbers ready in {:?}", started.elapsed());
}

proptest! {
    #[test]
    fn any_text_reads_as_a_table_or_says_why(text in ".{0,400}") {
        let _ = tables::read(&text);
    }

    #[test]
    fn any_spreadsheet_text_never_crashes(text in "[a-z0-9,\t\"\r\n ]{0,400}") {
        let mut table = items();
        let _ = tables_text::import_csv(&mut table, &text);
        let _ = tables_text::paste(&mut table, 1, 1, &text);
    }

    #[test]
    fn any_words_and_numbers_read_back_the_same(
        words in "\\PC{0,40}",
        whole in -tables::MOST_WHOLE..=tables::MOST_WHOLE,
        number in -1.0e12f64..1.0e12,
    ) {
        let mut table = items();
        Arc::make_mut(&mut table.rows[0]).cells =
            vec![Cell::Words(words), Cell::Whole(whole), Cell::Number(number), Cell::Named(Kind::Clip, String::new())];
        prop_assert_eq!(tables::read(&tables::write(&table)).unwrap(), table);
    }
}

#[test]
fn the_data_tables_example_in_docs_game_code_md_runs() {
    // Windows checks the docs out with \r\n line ends.
    let example = crate::manual_tests::docs_example("Data tables", "cas") + "end\n";
    let printed = run(&example, &[("items.ctable".into(), items())]);
    assert_eq!(
        printed.join("\n"),
        "Sold: Iron \"sword\", {sharp}\nand old \\\nIron \"sword\", {sharp}\nand old \\: 120 gold"
    );
}

/// Crops giving items, with everything a cell can name.
fn crops() -> Table {
    let mut table = Table::new("Crop");
    table.columns = vec![
        Column::new("regrows", Kind::YesNo),
        Column::of_rows("gives", "Item"),
        Column::new("grown", Kind::Tile),
        Column::new("shown", Kind::Piece),
        Column::new("picked", Kind::Sound),
        Column::of_rows("next", "Crop"),
        Column::new("makes", Kind::Entity),
        Column::new("eatenBy", Kind::Tag),
    ];
    let named = |kind, name: &str| Cell::Named(kind, name.to_string());
    table.rows.push(Arc::new(Row {
        id: "Tree".into(),
        cells: vec![
            Cell::YesNo(true),
            named(Kind::Row, "Apple"),
            named(Kind::Tile, "Tree3"),
            named(Kind::Piece, "Fruit"),
            named(Kind::Sound, "Rustle"),
            named(Kind::Row, ""),
            named(Kind::Entity, "Sapling"),
            named(Kind::Tag, "Crow"),
        ],
    }));
    table
}

fn run_with(source: &str, tables: &[(String, Table)]) -> Vec<String> {
    let names = Names {
        pieces: vec!["Fruit".into()],
        sounds: vec!["Rustle".into()],
        things: vec!["Sapling".into()],
        tags: vec!["Crow".into()],
        ..Names::default()
    };
    let tiles = ["Tree3".to_string()];
    let mut bridge = Bridge::cas_with_tables(
        source,
        "shop.cas",
        1,
        &[],
        clips(),
        &tiles,
        &names,
        tables,
        &[],
    )
    .unwrap_or_else(|why| panic!("{}", why.0));
    bridge.take_printed()
}

#[test]
fn cells_name_the_game_s_things_and_other_tables_rows() {
    // Each names the other's rows, and the first comes before what it names.
    let mut items = items();
    items.columns.push(Column::of_rows("grows", "Crop"));
    for row in &mut items.rows {
        Arc::make_mut(row)
            .cells
            .push(Cell::Named(Kind::Row, "Tree".into()));
    }
    let crops = crops();
    assert_eq!(tables::read(&tables::write(&crops)).unwrap(), crops);
    let source = "import Crop, Tag from \"game\";
print(\"{Crop.Tree.gives} {Crop.Tree.gives.grows} {Crop.Tree.regrows} {Crop.Tree.grown} {Crop.Tree.shown} {Crop.Tree.picked} {Crop.Tree.next == nothing} {Crop.Tree.makes} {Crop.Tree.eatenBy == Tag.Crow} {Crop.from(0)} {Crop.from(0).gives} {Crop.from(0 + 1) == nothing}\");
end
";
    let both = [
        ("crops.ctable".into(), crops),
        ("items.ctable".into(), items),
    ];
    let printed = run_with(source, &both);
    assert_eq!(
        printed.join("\n"),
        "Apple Tree true Tree3 Fruit Rustle true Sapling true Tree Apple true"
    );
}

#[test]
fn a_name_that_s_gone_is_nothing_and_a_table_that_s_gone_leaves_its_reader_out() {
    let mut gone = crops();
    let row = Arc::make_mut(&mut gone.rows[0]);
    row.cells[1] = Cell::Named(Kind::Row, "Pear".into());
    row.cells[4] = Cell::Named(Kind::Sound, "Snap".into());
    row.cells[6] = Cell::Named(Kind::Entity, "Bush".into());
    row.cells[7] = Cell::Named(Kind::Tag, "Hen".into());
    let source = "import Crop from \"game\";\nprint(Crop.Tree.gives);\nend\n";
    let both = [
        ("crops.ctable".into(), gone),
        ("items.ctable".into(), items()),
    ];
    let printed = run_with(source, &both).join("\n");
    for said in [
        "crops.ctable: row Tree's gives is Pear, which no Item is called; game code reads it as nothing.",
        "row Tree's picked is the sound Snap, which isn't in the Library",
        "row Tree's makes is the saved entity Bush, which isn't in the Library",
        "row Tree's eatenBy is the tag Hen, which isn't in Project settings › Tags",
    ] {
        assert!(printed.contains(said), "{printed}");
    }
    let only = [("crops.ctable".to_string(), crops())];
    let (text, notes) = library_with_tables(
        &[],
        &ClipNames::of(clips().values()),
        &[],
        &Names::default(),
        &only,
    );
    assert!(!text.contains("state Crop"), "{notes:?}");
    assert!(
        notes[0].contains("its column gives holds rows of Item"),
        "{notes:?}"
    );
}

#[test]
fn renames_are_taken_into_the_cells_that_name_them() {
    let mut crops = crops();
    let renames = [("Apple".to_string(), "Pear".to_string())].into();
    assert!(!crops.rename_named(Kind::Row, "Crop", &renames));
    assert!(crops.rename_named(Kind::Row, "Item", &renames));
    assert_eq!(
        crops.rows[0].cells[1],
        Cell::Named(Kind::Row, "Pear".into())
    );
    assert!(crops.rename_whose("Item", "Thing"));
    assert_eq!(crops.columns[1].of, "Thing");
    assert_eq!(crops.columns[1].cas_type(), "Thing");
}

#[test]
fn yes_and_no_are_read_from_a_spreadsheet() {
    use tables_text::parse_cell;
    for (text, yes) in [
        ("Yes", true),
        ("TRUE", true),
        ("x", true),
        ("no", false),
        ("", false),
    ] {
        assert_eq!(
            parse_cell(Kind::YesNo, text),
            Ok(Cell::YesNo(yes)),
            "{text}"
        );
    }
    assert!(parse_cell(Kind::YesNo, "maybe").is_err());
    let mut table = Table::starting("items");
    tables_text::import_csv(&mut table, "id,sold,n\nA,yes,1\nB,no,2\n").unwrap();
    assert_eq!(table.columns[0].kind, Kind::YesNo);
    assert_eq!(table.find("A").unwrap().1.cells[0], Cell::YesNo(true));
    let again = tables_text::to_csv(&table);
    assert_eq!(again, "id,sold,n\r\nA,yes,1\r\nB,no,2\r\n");
}

#[test]
fn a_table_as_made_is_replaced_by_what_is_imported_and_a_renamed_heading_is_said() {
    let mut table = Table::starting("items");
    let csv = "id,max hp,price\nSword,10,5\nShield,20,8\n";
    let done = tables_text::import_csv(&mut table, csv).unwrap();
    // No starter row nor its name column left.
    let ids: Vec<&str> = table.rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["Sword", "Shield"]);
    let names: Vec<&str> = table.columns.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["maxHp", "price"]);
    // The heading changed to a name code can use, and that's said.
    assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
    assert!(
        done.notes[0].contains("\"max hp\" is called maxHp"),
        "{:?}",
        done.notes
    );
    // A table with something in it keeps it.
    let mut kept = Table::starting("items");
    Arc::make_mut(&mut kept.rows[0]).cells[0] = Cell::Words("Bow".into());
    tables_text::import_csv(&mut kept, csv).unwrap();
    assert_eq!(kept.rows.len(), 3);
    assert_eq!(kept.columns[0].name, "name");
}

#[test]
fn csv_split_by_semicolons_is_read_with_its_commas_as_points() {
    let mut table = Table::starting("items");
    let csv = "id;name;price;note\nIronSword;Iron, sharp;12,5;a\nApple;Apple;3;1,2,3\n";
    let done = tables_text::import_csv(&mut table, csv).unwrap();
    assert_eq!((done.added, done.columns, done.notes.len()), (2, 3, 0));
    let kinds: Vec<Kind> = table.columns.iter().map(|c| c.kind).collect();
    assert_eq!(kinds, [Kind::Words, Kind::Number, Kind::Words]);
    let sword = table.find("IronSword").unwrap().1;
    assert_eq!(sword.cells[0], Cell::Words("Iron, sharp".into()));
    assert_eq!(sword.cells[1], Cell::Number(12.5));
    // A column kept as words keeps its commas; in one of numbers, `1,234`
    // here is one and a bit.
    let csv = "id;name;price\nApple;1,5;1,234\n";
    tables_text::import_csv(&mut table, csv).unwrap();
    let apple = table.find("Apple").unwrap().1;
    assert_eq!(apple.cells[0], Cell::Words("1,5".into()));
    assert_eq!(apple.cells[1], Cell::Number(1.234));
    // Commas split a file whose words have semicolons.
    let mut table = Table::starting("items");
    tables_text::import_csv(&mut table, "id,name,note\nA,b;c;d,\"e;f\"\n").unwrap();
    assert_eq!(table.columns.len(), 2);
}

#[test]
fn numbers_are_typed_with_a_comma_and_whole_ones_fit_cas() {
    use tables_text::parse_cell;
    assert_eq!(parse_cell(Kind::Number, "-12,5"), Ok(Cell::Number(-12.5)));
    for text in ["1,234", "1,2,3", ",5", "1,", "a,5"] {
        assert!(parse_cell(Kind::Number, text).is_err(), "{text}");
    }
    let least = i64::MIN.to_string();
    assert!(parse_cell(Kind::Whole, &least).is_err());
    let text = format!(
        "format = 1\nrow = \"Item\"\ncolumns = [{{ name = \"n\", kind = \"whole\" }}]\nrows = [[\"A\", {least}]]\n"
    );
    assert!(crate::tables::read(&text).is_err());
}

#[test]
fn a_big_paste_gives_each_new_row_an_id_of_its_own() {
    let mut table = Table::new("Item");
    table.columns.push(Column::new("n", Kind::Whole));
    let (notes, added) =
        tables_text::paste(&mut table, 0, 1, &"1\n".repeat(crate::tables::MAX_ROWS));
    assert_eq!((notes.len(), added), (0, crate::tables::MAX_ROWS));
    let ids: Vec<&str> = table.rows[..3].iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["Item", "Item2", "Item3"]);
    // Every ID its own, by reading it back.
    assert_eq!(
        crate::tables::read(&crate::tables::write(&table)).unwrap(),
        table
    );
}
