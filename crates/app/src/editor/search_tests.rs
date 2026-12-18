use super::*;

fn action(name: &str) -> Item {
    Item {
        name: name.to_string(),
        kind: Kind::Action,
        detail: String::new(),
        keys: "",
        target: Target::Command(Command::Play),
    }
}

fn file(name: &str, folder: &str) -> Item {
    Item {
        name: name.to_string(),
        kind: Kind::File,
        detail: folder.to_string(),
        keys: "",
        target: Target::File(format!("{folder}/{name}")),
    }
}

#[test]
fn a_word_s_start_counts_most_then_inside_then_letters_in_order() {
    assert_eq!(score("sav", "Save the level"), Some(3));
    assert_eq!(score("lev", "Save the level"), Some(3));
    assert_eq!(score("ave", "Save the level"), Some(2));
    assert_eq!(score("svl", "Save the level"), Some(1));
    assert_eq!(score("zzz", "Save the level"), None);
    assert_eq!(
        score("save level", "Save the level"),
        Some(6),
        "each word counts"
    );
    assert_eq!(
        score("save zzz", "Save the level"),
        None,
        "every word must be there"
    );
}

#[test]
fn the_best_come_first_actions_before_files_and_nothing_typed_lists_the_actions() {
    let items = vec![
        file("save-point.png", "art"),
        action("Save the level"),
        action("Play"),
    ];
    let found: Vec<_> = results(&items, "sa")
        .iter()
        .map(|i| i.name.clone())
        .collect();
    assert_eq!(found, ["Save the level", "save-point.png"]);
    let all: Vec<_> = results(&items, "  ")
        .iter()
        .map(|i| i.name.clone())
        .collect();
    assert_eq!(all, ["Save the level", "Play"], "only actions, in order");
    let by_folder: Vec<_> = results(&items, "art")
        .iter()
        .map(|i| i.name.clone())
        .collect();
    assert_eq!(by_folder, ["save-point.png"], "a file's folder finds it");
}

#[test]
fn the_console_runs_a_command_by_its_name() {
    assert_eq!(command_named("play"), Some(Command::Play));
    assert_eq!(command_named("undo"), Some(Command::Undo));
    assert_eq!(command_named("save as"), Some(Command::SaveAs));
    assert_eq!(command_named("fold"), Some(Command::FoldDrawer));
    assert_eq!(command_named("nonsense words"), None);
}

#[test]
fn every_command_has_a_name_and_each_name_is_its_own() {
    let mut names: Vec<_> = COMMANDS
        .iter()
        .map(|(_, name, _)| name.to_lowercase())
        .collect();
    assert!(names.iter().all(|n| !n.is_empty()));
    let all = names.len();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), all);
}

#[test]
fn a_new_file_of_every_kind_is_found_by_name_and_asks_its_name() {
    use super::super::new_files::NewFile;
    assert_eq!(
        command_named("new screen"),
        Some(Command::New(NewFile::Screen))
    );
    assert_eq!(
        command_named("new table"),
        Some(Command::New(NewFile::Table))
    );
    assert_eq!(
        command_named("new code file"),
        Some(Command::New(NewFile::Code))
    );
    assert_eq!(command_named("new entity"), Some(Command::NewEntity));
    // Every kind the Library's right-click makes is here too.
    for new in NewFile::ALL {
        let named = format!("new {}", new.word());
        assert!(command_named(&named).is_some(), "{named}");
    }
    // Made from the search, it asks for the name first.
    let folder = std::env::temp_dir().join(format!("cas-new-by-search-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
    editor.carry_out(Command::New(NewFile::Screen));
    let naming = editor.library_panel.naming.as_ref().unwrap();
    assert_eq!(naming.new, NewFile::Screen);
    let _ = std::fs::remove_dir_all(&folder);
}
