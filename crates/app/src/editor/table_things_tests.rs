use super::*;

fn names(all: &[&str]) -> BTreeSet<String> {
    all.iter().map(|n| n.to_string()).collect()
}

#[test]
fn renames_are_followed_through_each_other_and_their_undoing() {
    let log = |all: &[(&str, &str)]| -> Vec<(String, String)> {
        all.iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
    };
    let was = names(&["Turnip", "Potato"]);
    // Twice since it was saved, and once more after being undone.
    let twice = log(&[("Turnip", "Beet"), ("Beet", "Swede")]);
    let found = renames_since(&twice, &was, &names(&["Swede", "Potato"]));
    assert_eq!(found, [("Turnip".to_string(), "Swede".to_string())].into());
    let undone = log(&[("Turnip", "Beet"), ("Turnip", "Swede")]);
    assert_eq!(
        renames_since(&undone, &was, &names(&["Swede", "Potato"])),
        found
    );
    // Undone after it was saved as Beet: back the other way.
    let back = renames_since(&twice, &names(&["Swede"]), &names(&["Turnip"]));
    assert_eq!(back, [("Swede".to_string(), "Turnip".to_string())].into());
    // Taken away, and another made: nothing to follow.
    assert!(renames_since(&log(&[]), &was, &names(&["Potato", "Leek"])).is_empty());
}

/// A project with crops giving items, each with a picture and a sound.
fn farm(folder: &std::path::Path) -> Editor {
    let write = |name: &str, table: &Table| {
        std::fs::write(folder.join(name), game::tables::write(table)).unwrap();
    };
    let table = |row: &str, columns: Vec<Column>, rows: &[(&str, Vec<Cell>)]| {
        let mut table = Table::new(row);
        table.columns = columns;
        table.rows = rows
            .iter()
            .map(|(id, cells)| {
                std::sync::Arc::new(game::tables::Row {
                    id: id.to_string(),
                    cells: cells.clone(),
                })
            })
            .collect();
        table
    };
    let named = |kind: Kind, name: &str| Cell::Named(kind, name.to_string());
    write(
        "items.ctable",
        &table(
            "Item",
            vec![
                Column::new("eaten", Kind::Sound),
                Column::of_rows("next", "Item"),
                Column::new("makes", Kind::Entity),
                Column::new("scares", Kind::Tag),
            ],
            &[
                (
                    "Turnip",
                    vec![
                        named(Kind::Sound, "Munch"),
                        named(Kind::Row, "Seeds"),
                        named(Kind::Entity, "Sprout"),
                        named(Kind::Tag, "Crow"),
                    ],
                ),
                (
                    "Seeds",
                    vec![
                        named(Kind::Sound, ""),
                        named(Kind::Row, "Turnip"),
                        named(Kind::Entity, ""),
                        named(Kind::Tag, ""),
                    ],
                ),
            ],
        ),
    );
    write(
        "crops.ctable",
        &table(
            "Crop",
            vec![Column::of_rows("gives", "Item")],
            &[("Turnip", vec![named(Kind::Row, "Turnip")])],
        ),
    );
    std::fs::write(folder.join("munch.wav"), []).unwrap();
    let mut sprout = game::world::World::default();
    sprout.spawn("Sprout", Default::default());
    crate::level_file::save(&folder.join("Sprout.centity"), &sprout).unwrap();
    let mut editor = Editor::headless();
    editor.open_project(folder).expect("it opens");
    editor
}

#[test]
fn what_a_cell_names_is_followed_when_it_s_renamed() {
    let folder = std::env::temp_dir().join(format!("cascade-table-things-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let folder = crate::project::create(&folder, "Farm").unwrap().root;
    let mut editor = farm(&folder);
    let cell = |file: &str, row: usize, at: usize| {
        let text = std::fs::read_to_string(folder.join(file)).unwrap();
        match &game::tables::read(&text).unwrap().rows[row].cells[at] {
            Cell::Named(_, name) => name.clone(),
            other => panic!("{other:?}"),
        }
    };
    // A row's own table follows at once, the others once it's saved, open or
    // not.
    editor.open_table("crops.ctable");
    editor.open_table("items.ctable");
    let open = editor.front_table_mut().unwrap();
    open.set_text((0, 0), "Beet").unwrap();
    assert_eq!(
        open.table.rows[1].cells[1],
        Cell::Named(Kind::Row, "Beet".into())
    );
    assert_eq!(cell("crops.ctable", 0, 0), "Turnip");
    assert!(editor.save_front_table());
    assert_eq!(cell("crops.ctable", 0, 0), "Beet");
    let crops = editor
        .tables
        .iter()
        .find(|t| t.path == "crops.ctable")
        .unwrap();
    assert_eq!(
        crops.table.rows[0].cells[0],
        Cell::Named(Kind::Row, "Beet".into())
    );
    // And what each row is.
    editor
        .front_table_mut()
        .unwrap()
        .set_row_name("Thing")
        .unwrap();
    assert!(editor.save_front_table());
    let text = std::fs::read_to_string(folder.join("crops.ctable")).unwrap();
    assert_eq!(game::tables::read(&text).unwrap().columns[0].of, "Thing");
    // A sound's file renamed in the Library.
    let to = editor
        .rename_file("munch.wav", "crunch.wav")
        .expect("renamed");
    assert_eq!(to, "crunch.wav");
    assert_eq!(cell("items.ctable", 0, 0), "Crunch");
    // A saved entity's file, and a tag in Project settings.
    editor
        .rename_file("Sprout.centity", "Shoot.centity")
        .expect("renamed");
    assert_eq!(cell("items.ctable", 0, 2), "Shoot");
    editor.set_tags(vec!["Crow".into()]);
    editor.rename_tag("Crow", "Raven");
    assert_eq!(cell("items.ctable", 0, 3), "Raven");
    assert_eq!(cell("items.ctable", 1, 3), "");
    let _ = std::fs::remove_dir_all(&folder);
}
