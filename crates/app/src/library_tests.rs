use super::*;
use proptest::prelude::*;

/// A folder of its own for one test, removed afterwards.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("cas-library-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn write(&self, path: &str, bytes: &[u8]) {
        let full = self.0.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, bytes).unwrap();
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn id_at(library: &Library, path: &str) -> AssetId {
    library.at(path).and_then(|e| e.id).unwrap()
}

#[test]
fn files_are_listed_folders_first_with_ids_for_pictures_and_levels() {
    let folder = Folder::new("list");
    folder.write("b.png", b"picture b");
    folder.write("a.clevel", b"format = 1");
    folder.write("notes.txt", b"words");
    folder.write("art/slime.png", b"slime");
    folder.write(".hidden/x.png", b"x");
    let library = Library::open(&folder.0);
    let paths: Vec<&str> = library.entries().iter().map(|e| e.path.as_str()).collect();
    assert_eq!(
        paths,
        vec!["art", "a.clevel", "b.png", "notes.txt", "art/slime.png"]
    );
    assert!(library.at("b.png").unwrap().id.is_some());
    assert!(library.at("a.clevel").unwrap().id.is_some());
    assert!(library.at("notes.txt").unwrap().id.is_none());
    assert!(folder.0.join("b.png.cmeta").exists(), "a sidecar is made");
    assert!(!folder.0.join("notes.txt.cmeta").exists());
    assert_eq!(library.inside("art").count(), 1);
    assert_eq!(library.pictures().count(), 2);
    assert_eq!(library.at("art/slime.png").unwrap().stem(), "slime");
}

#[test]
fn an_id_stays_the_same_from_one_look_to_the_next_and_across_opening() {
    let folder = Folder::new("stays");
    folder.write("hero.png", b"hero");
    let mut library = Library::open(&folder.0);
    let id = id_at(&library, "hero.png");
    assert!(library.rescan().is_empty());
    assert_eq!(id_at(&library, "hero.png"), id);
    let again = Library::open(&folder.0);
    assert_eq!(id_at(&again, "hero.png"), id);
    assert_eq!(again.get(&id).unwrap().path, "hero.png");
}

#[test]
fn a_file_renamed_outside_keeps_its_id_and_its_sidecar_follows() {
    let folder = Folder::new("outside");
    folder.write("hero.png", b"hero picture");
    let mut library = Library::open(&folder.0);
    let id = id_at(&library, "hero.png");
    std::fs::create_dir_all(folder.0.join("art")).unwrap();
    std::fs::rename(folder.0.join("hero.png"), folder.0.join("art/knight.png")).unwrap();
    let changes = library.rescan();
    assert_eq!(id_at(&library, "art/knight.png"), id);
    assert_eq!(
        changes.moved,
        vec![("hero.png".to_string(), "art/knight.png".to_string())]
    );
    assert!(changes.removed.iter().all(|p| p != "hero.png"));
    assert!(folder.0.join("art/knight.png.cmeta").exists());
    assert!(!folder.0.join("hero.png.cmeta").exists());
}

#[test]
fn a_renamed_and_then_changed_file_is_found_by_its_new_content_next_time() {
    let folder = Folder::new("changed");
    folder.write("hero.png", b"first");
    let mut library = Library::open(&folder.0);
    let id = id_at(&library, "hero.png");
    // Its content changes; the next look writes the new hash down.
    std::thread::sleep(std::time::Duration::from_millis(20));
    folder.write("hero.png", b"second, longer");
    let changes = library.rescan();
    assert_eq!(changes.changed, vec![id]);
    std::fs::rename(folder.0.join("hero.png"), folder.0.join("hero2.png")).unwrap();
    library.rescan();
    assert_eq!(id_at(&library, "hero2.png"), id);
}

#[test]
fn a_copy_with_its_sidecar_gets_a_new_id_and_the_original_keeps_its_own() {
    let folder = Folder::new("copy");
    folder.write("hero.png", b"hero");
    let mut library = Library::open(&folder.0);
    let id = id_at(&library, "hero.png");
    std::fs::copy(folder.0.join("hero.png"), folder.0.join("a copy.png")).unwrap();
    std::fs::copy(
        folder.0.join("hero.png.cmeta"),
        folder.0.join("a copy.png.cmeta"),
    )
    .unwrap();
    let changes = library.rescan();
    assert_eq!(id_at(&library, "hero.png"), id);
    let copy = id_at(&library, "a copy.png");
    assert_ne!(copy, id);
    assert_eq!(changes.added, vec!["a copy.png".to_string()]);
    // And it lasts: the copy's sidecar was written with its own ID.
    let again = Library::open(&folder.0);
    assert_eq!(id_at(&again, "a copy.png"), copy);
}

#[test]
fn new_and_removed_files_are_noticed() {
    let folder = Folder::new("noticed");
    let mut library = Library::open(&folder.0);
    let revision = library.revision();
    folder.write("new.png", b"new");
    let changes = library.rescan();
    assert_eq!(changes.added, vec!["new.png".to_string()]);
    assert!(library.revision() > revision);
    std::fs::remove_file(folder.0.join("new.png")).unwrap();
    let changes = library.rescan();
    assert_eq!(changes.removed, vec!["new.png".to_string()]);
    assert!(
        folder.0.join("new.png.cmeta").exists(),
        "sidecars are never deleted"
    );
}

#[test]
fn renaming_in_the_library_takes_the_sidecar_and_keeps_the_id() {
    let folder = Folder::new("rename");
    folder.write("art/hero.png", b"hero");
    let mut library = Library::open(&folder.0);
    let id = id_at(&library, "art/hero.png");
    assert_eq!(
        library.rename("art/hero.png", "knight.png"),
        Ok("art/knight.png".to_string())
    );
    assert_eq!(id_at(&library, "art/knight.png"), id);
    assert!(folder.0.join("art/knight.png.cmeta").exists());
    folder.write("art/taken.png", b"taken");
    library.rescan();
    assert!(library.rename("art/knight.png", "taken.png").is_err());
    assert!(library.rename("art/knight.png", "../out.png").is_err());
    assert!(library.rename("art/knight.png", "  ").is_err());
    assert!(library.rename("gone.png", "x.png").is_err());
}

#[test]
fn a_duplicate_sits_beside_its_file_with_an_id_of_its_own() {
    let folder = Folder::new("duplicate");
    folder.write("art/hero.png", b"hero");
    let mut library = Library::open(&folder.0);
    let id = id_at(&library, "art/hero.png");
    assert_eq!(
        library.duplicate("art/hero.png"),
        Ok("art/hero 2.png".to_string())
    );
    assert_eq!(
        library.duplicate("art/hero.png"),
        Ok("art/hero 3.png".to_string())
    );
    assert_ne!(id_at(&library, "art/hero 2.png"), id);
    assert_eq!(
        std::fs::read(folder.0.join("art/hero 2.png")).unwrap(),
        b"hero"
    );
    assert!(library.duplicate("art").is_err());
    assert!(library.duplicate("gone.png").is_err());
}

#[test]
fn a_damaged_sidecar_is_replaced_with_a_new_id() {
    let folder = Folder::new("damaged");
    folder.write("hero.png", b"hero");
    folder.write("hero.png.cmeta", b"this isn't = [ a sidecar");
    let library = Library::open(&folder.0);
    let id = id_at(&library, "hero.png");
    let again = Library::open(&folder.0);
    assert_eq!(id_at(&again, "hero.png"), id);
}

#[test]
fn names_that_won_t_work_everywhere_are_refused() {
    for good in ["hero.png", "Level 2.clevel", "a b c"] {
        assert!(valid_name(good), "{good}");
    }
    for bad in [
        "", ".", "..", ".hidden", "a/b", "a\\b", "what?", "con.png", "nul", "x.cmeta", "ends.",
        "space ",
    ] {
        assert!(!valid_name(bad), "{bad}");
    }
}

#[test]
fn ids_are_sixteen_small_hexadecimal_digits() {
    assert!(AssetId::parse("0123456789abcdef").is_some());
    assert!(AssetId::parse("0123456789ABCDEF").is_none());
    assert!(AssetId::parse("0123").is_none());
    assert!(AssetId::parse("0123456789abcdeg").is_none());
}

#[test]
fn a_missing_folder_is_empty() {
    let mut library = Library::open(Path::new("/this/folder/is/not/there"));
    assert!(library.entries().is_empty());
    assert!(library.rescan().is_empty());
}

proptest! {
    #[test]
    fn any_sidecar_text_reads_as_one_or_nothing(text in ".{0,300}") {
        if let Some(sidecar) = read_sidecar_text(&text) {
            prop_assert!(AssetId::parse(&sidecar.id).is_some());
        }
    }

    #[test]
    fn a_damaged_real_sidecar_never_crashes(cut in 0usize..60, junk in ".{0,8}") {
        let real = "id = \"0123456789abcdef\"\nhash = \"00ff\"\n";
        let cut = cut.min(real.len());
        let text = format!("{}{junk}", &real[..cut]);
        let _ = read_sidecar_text(&text);
    }

    #[test]
    fn any_name_is_judged_without_crashing(name in ".{0,40}") {
        let _ = valid_name(&name);
    }
}

fn knight_cut() -> (Option<Grid>, Vec<Piece>) {
    let grid = Grid {
        cell: [16, 16],
        offset: [0, 0],
        gap: [0, 0],
    };
    let pieces = (0..3)
        .map(|n| Piece {
            name: format!("knight {}", n + 1),
            x: n * 16,
            y: 0,
            w: 16,
            h: 16,
        })
        .collect();
    (Some(grid), pieces)
}

#[test]
fn a_cut_is_kept_in_the_sidecar_and_read_back() {
    let folder = Folder::new("cut");
    folder.write("knight.png", b"sheet");
    let mut library = Library::open(&folder.0);
    let id = id_at(&library, "knight.png");
    let (grid, pieces) = knight_cut();
    library.set_cut("knight.png", grid, pieces.clone()).unwrap();
    assert_eq!(library.pieces_of(&id), pieces.as_slice());
    let again = Library::open(&folder.0);
    assert_eq!(again.pieces_of(&id), pieces.as_slice());
    assert_eq!(again.get(&id).unwrap().grid, grid);
    assert!(library.set_cut("knight.png", None, Vec::new()).is_ok());
    assert!(Library::open(&folder.0).pieces_of(&id).is_empty());
}

#[test]
fn a_cut_lasts_through_a_change_and_a_rename_outside() {
    let folder = Folder::new("cut-lasts");
    folder.write("knight.png", b"sheet one");
    let mut library = Library::open(&folder.0);
    let id = id_at(&library, "knight.png");
    let (grid, pieces) = knight_cut();
    library.set_cut("knight.png", grid, pieces.clone()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    folder.write("knight.png", b"sheet two, redrawn");
    library.rescan();
    assert_eq!(
        library.pieces_of(&id),
        pieces.as_slice(),
        "the hash is refreshed, the cut kept"
    );
    std::fs::rename(folder.0.join("knight.png"), folder.0.join("hero.png")).unwrap();
    library.rescan();
    assert_eq!(id_at(&library, "hero.png"), id);
    assert_eq!(library.pieces_of(&id), pieces.as_slice());
}

#[test]
fn a_cut_with_two_pieces_of_one_name_or_none_at_all_is_refused() {
    let folder = Folder::new("cut-refused");
    folder.write("knight.png", b"sheet");
    folder.write("notes.txt", b"words");
    let mut library = Library::open(&folder.0);
    let (grid, mut pieces) = knight_cut();
    pieces[1].name = "knight 1".to_string();
    assert!(library.set_cut("knight.png", grid, pieces.clone()).is_err());
    pieces[1].name = "  ".to_string();
    assert!(library.set_cut("knight.png", grid, pieces).is_err());
    assert!(library.set_cut("notes.txt", None, Vec::new()).is_err());
    assert!(library.set_cut("gone.png", None, Vec::new()).is_err());
}

#[test]
fn pieces_with_no_size_in_a_sidecar_are_left_out() {
    let text = "id = \"0123456789abcdef\"\n[[piece]]\nname = \"a\"\nx = 0\ny = 0\nw = 0\nh = 4\n[[piece]]\nname = \"b\"\nx = 0\ny = 0\nw = 4\nh = 4\n";
    let sidecar = read_sidecar_text(text).unwrap();
    assert_eq!(sidecar.pieces.len(), 1);
    assert_eq!(sidecar.pieces[0].name, "b");
}

#[test]
fn a_look_that_found_nothing_new_changes_nothing() {
    let folder = Folder::new("same-walk");
    folder.write("hero.png", b"hero");
    let mut library = Library::open(&folder.0);
    let revision = library.revision();
    let changes = library.take_in(Library::walk_folder(&folder.0, library.revision()));
    assert!(changes.is_empty());
    assert_eq!(library.revision(), revision);
}

#[test]
fn a_look_from_another_thread_takes_in_what_changed() {
    let folder = Folder::new("thread-walk");
    folder.write("hero.png", b"hero");
    let mut library = Library::open(&folder.0);
    folder.write("tree.png", b"tree");
    let root = folder.0.clone();
    let since = library.revision();
    let walk = std::thread::spawn(move || Library::walk_folder(&root, since))
        .join()
        .unwrap();
    let changes = library.take_in(walk);
    assert_eq!(changes.added, ["tree.png"]);
    assert!(library.at("tree.png").and_then(|e| e.id.as_ref()).is_some());
}

#[test]
fn a_look_over_another_folder_is_ignored() {
    let first = Folder::new("walk-first");
    let second = Folder::new("walk-second");
    second.write("stray.png", b"stray");
    let mut library = Library::open(&first.0);
    let changes = library.take_in(Library::walk_folder(&second.0, library.revision()));
    assert!(changes.is_empty());
    assert!(library.at("stray.png").is_none());
}

#[test]
fn a_sidecar_changed_outside_is_read_again() {
    let folder = Folder::new("sidecar-again");
    folder.write("sheet.png", b"sheet");
    let mut library = Library::open(&folder.0);
    let id = id_at(&library, "sheet.png");
    // Another copy of the project cuts the picture: its sidecar changes.
    let sidecar = folder.0.join("sheet.png.cmeta");
    let text = std::fs::read_to_string(&sidecar).unwrap();
    std::fs::write(
        &sidecar,
        format!("{text}\n[[piece]]\nname = \"sheet 1\"\nx = 0\ny = 0\nw = 1\nh = 1\n"),
    )
    .unwrap();
    library.rescan();
    assert_eq!(library.pieces_of(&id).len(), 1);
}

#[test]
fn a_file_moved_into_a_folder_takes_its_sidecar_and_keeps_its_id() {
    let folder = Folder::new("move-into");
    folder.write("hero.png", b"hero");
    std::fs::create_dir_all(folder.0.join("art")).unwrap();
    let mut library = Library::open(&folder.0);
    let id = id_at(&library, "hero.png");
    assert_eq!(
        library.move_into("hero.png", "art").unwrap(),
        "art/hero.png"
    );
    assert!(folder.0.join("art/hero.png.cmeta").exists());
    assert!(!folder.0.join("hero.png.cmeta").exists());
    assert_eq!(id_at(&library, "art/hero.png"), id);
    // And back to the top.
    assert_eq!(library.move_into("art/hero.png", "").unwrap(), "hero.png");
    assert_eq!(id_at(&library, "hero.png"), id);
}

#[test]
fn moving_is_refused_into_itself_onto_a_name_taken_or_into_a_file() {
    let folder = Folder::new("move-refused");
    std::fs::create_dir_all(folder.0.join("a/b")).unwrap();
    folder.write("hero.png", b"hero");
    folder.write("a/hero.png", b"other hero");
    let mut library = Library::open(&folder.0);
    assert!(
        library
            .move_into("a", "a/b")
            .unwrap_err()
            .contains("inside itself")
    );
    assert!(
        library
            .move_into("a", "a")
            .unwrap_err()
            .contains("inside itself")
    );
    assert!(
        library
            .move_into("hero.png", "a")
            .unwrap_err()
            .contains("there already")
    );
    assert!(
        library
            .move_into("a/hero.png", "hero.png")
            .unwrap_err()
            .contains("isn't a folder")
    );
    assert!(library.move_into("missing.png", "a").is_err());
    // Moving where it already is changes nothing.
    assert_eq!(library.move_into("a/hero.png", "a").unwrap(), "a/hero.png");
}

#[test]
fn a_new_folder_takes_the_name_given_and_never_one_taken() {
    let folder = Folder::new("new-folder");
    let mut library = Library::open(&folder.0);
    assert_eq!(library.new_folder("", "Crops").unwrap(), "Crops");
    assert!(library.new_folder("", "Crops").is_err());
    assert_eq!(library.new_folder("Crops", "Seeds").unwrap(), "Crops/Seeds");
    assert!(
        library
            .at("Crops/Seeds")
            .is_some_and(|e| e.kind == Kind::Folder)
    );
}

#[cfg(target_os = "linux")]
#[test]
fn a_deleted_file_leaves_the_folder_with_its_sidecar() {
    let folder = Folder::new("delete");
    folder.write("old.png", b"old");
    let mut library = Library::open(&folder.0);
    if library.delete("old.png").is_err() {
        // A machine with no Recycle Bin for its temporary folder: nothing
        // to check here.
        return;
    }
    assert!(!folder.0.join("old.png").exists());
    assert!(!folder.0.join("old.png.cmeta").exists());
    assert!(library.at("old.png").is_none());
    assert!(library.delete("old.png").is_err(), "gone already");
}

#[test]
fn a_code_or_table_file_changed_outside_is_noticed_though_it_has_no_id() {
    let folder = Folder::new("edited");
    folder.write("door.cas", b"module Door { }\nend\n");
    folder.write("items.ctable", b"row = 1\n");
    let mut library = Library::open(&folder.0);
    let revision = library.revision();
    // Longer, so its size changes whatever the clock's grain.
    folder.write("door.cas", b"module Door { method open() { } }\nend\n");
    let changes = library.rescan();
    assert_eq!(changes.edited, vec!["door.cas".to_string()]);
    assert!(
        library.revision() > revision,
        "the game's code is checked again"
    );
    // Looking again with nothing changed finds nothing.
    assert!(library.rescan().is_empty());
    folder.write("items.ctable", b"row = 12345\n");
    assert_eq!(library.rescan().edited, vec!["items.ctable".to_string()]);
}

#[test]
fn sound_files_and_made_sounds_are_told_apart_and_keep_their_ids() {
    for name in ["Step.wav", "music/Theme.OGG"] {
        assert_eq!(Kind::of(Path::new(name)), Kind::Sound, "{name}");
    }
    assert_eq!(Kind::of(Path::new("Theme.mp3")), Kind::Other);
    assert_eq!(Kind::of(Path::new("Step.csound")), Kind::MadeSound);
    assert_eq!(Kind::Sound.word(), "Sound file");
    let folder = Folder::new("sounds");
    folder.write("Step.wav", b"RIFF");
    let library = Library::open(&folder.0);
    let entry = library.at("Step.wav").unwrap();
    assert_eq!(entry.kind, Kind::Sound);
    assert!(entry.id.is_some(), "a sound points at it by its ID");
}

#[test]
fn a_look_begun_before_a_change_made_here_never_takes_it_away() {
    let folder = Folder::new("stale-look");
    folder.write("hero.png", b"hero");
    let mut library = Library::open(&folder.0);
    // A look begins, then a file is made here and taken in at once.
    let stale = Library::walk_folder(&folder.0, library.revision());
    folder.write("ground.cmap", b"");
    library.rescan();
    assert!(library.at("ground.cmap").is_some());
    // The old look, taken in after, changes nothing.
    assert!(library.take_in(stale).is_empty());
    assert!(
        library
            .at("ground.cmap")
            .and_then(|e| e.id.as_ref())
            .is_some()
    );
}

#[test]
fn files_sort_by_name_whatever_their_capitals() {
    let folder = Folder::new("capitals");
    for name in ["cherry.png", "Banana.png", "apple.png", "Dates.png"] {
        folder.write(name, name.as_bytes());
    }
    folder.write("zoo/b.png", b"b");
    folder.write("Art/a.png", b"a");
    let mut library = Library::open(&folder.0);
    let names = |library: &Library| -> Vec<String> {
        library.entries().iter().map(|e| e.path.clone()).collect()
    };
    // The top folder's: folders first, then files, each by name; then
    // each folder's.
    let wanted = [
        "Art",
        "zoo",
        "apple.png",
        "Banana.png",
        "cherry.png",
        "Dates.png",
        "Art/a.png",
        "zoo/b.png",
    ];
    assert_eq!(names(&library), wanted);
    // And after a rename made here.
    library.rename("apple.png", "Eggs.png").unwrap();
    let after = names(&library);
    assert_eq!(
        &after[2..6],
        ["Banana.png", "cherry.png", "Dates.png", "Eggs.png"]
    );
}

#[test]
fn a_rip_file_goes_wherever_its_picture_goes() {
    let folder = Folder::new("rip");
    folder.write("world.png", b"world");
    folder.write("world.rip", b"parts");
    folder.write("alone.rip", b"no picture");
    folder.write("art/x.txt", b"x");
    let mut library = Library::open(&folder.0);
    let is_there = |path: &str| folder.0.join(path).exists();
    assert!(
        library.at("world.rip").is_none(),
        "it's part of its picture"
    );
    assert!(library.at("alone.rip").is_some());
    let id = id_at(&library, "world.png");
    assert!(library.at("world.png").unwrap().rip.is_some());
    library.rename("world.png", "town.png").unwrap();
    assert!(is_there("town.rip") && !is_there("world.rip"));
    library.duplicate("town.png").unwrap();
    assert!(is_there("town 2.rip") && is_there("town.rip"));
    library.move_into("town.png", "art").unwrap();
    assert!(is_there("art/town.rip") && !is_there("town.rip"));
    // Never over a file that's there.
    folder.write("art/alone.rip", b"mine");
    library.rename("art/town.png", "alone.png").unwrap();
    assert_eq!(
        std::fs::read(folder.0.join("art/alone.rip")).unwrap(),
        b"mine"
    );
    // A change to it alone, or its going, is a change of its picture.
    folder.write("art/alone.rip", b"other parts");
    assert_eq!(library.rescan().changed, vec![id]);
    std::fs::remove_file(folder.0.join("art/alone.rip")).unwrap();
    assert_eq!(library.rescan().changed, vec![id]);
    assert!(library.rescan().is_empty());
}
