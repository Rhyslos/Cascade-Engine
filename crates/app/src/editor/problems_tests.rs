use super::*;
use crate::library::{Grid, Piece};
use game::clips::Clip;
use game::tiles::TileMap;
use game::world::{Look, Transform};
use std::path::PathBuf;

/// A folder of its own for one test, removed afterwards.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("cas-problems-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn pieces(stem: &str, n: u32) -> Vec<Piece> {
    (0..n)
        .map(|i| Piece {
            name: format!("{stem} {}", i + 1),
            x: i * 16,
            y: 0,
            w: 16,
            h: 16,
        })
        .collect()
}

/// A Library with `knight.png` cut into three and `whole.png` not cut.
fn library(folder: &Folder) -> (Library, String, String) {
    std::fs::write(folder.0.join("knight.png"), b"knight").unwrap();
    std::fs::write(folder.0.join("whole.png"), b"whole").unwrap();
    let mut library = Library::open(&folder.0);
    let grid = Grid {
        cell: [16, 16],
        offset: [0, 0],
        gap: [0, 0],
    };
    library
        .set_cut("knight.png", Some(grid), pieces("knight", 3))
        .unwrap();
    let id = |path: &str| library.at(path).unwrap().id.unwrap().as_str().to_string();
    let (knight, whole) = (id("knight.png"), id("whole.png"));
    (library, knight, whole)
}

fn words(problems: &[Problem]) -> Vec<String> {
    problems.iter().map(|p| p.words.clone()).collect()
}

#[test]
fn a_level_with_nothing_wrong_has_no_problems() {
    let folder = Folder::new("fine");
    let (library, knight, _) = library(&folder);
    let mut world = World::default();
    let id = world.spawn("Knight", Transform::default());
    world.get_mut(id).unwrap().look = Some(Look {
        piece: Some("knight 2".to_string()),
        ..Look::new(&knight)
    });
    let slime = world.spawn("Slime", Transform::default());
    world.get_mut(slime).unwrap().look = Some(Look::new(game::world::NO_PICTURE));
    assert!(in_level(&world, Some(&library), &HashSet::new(), &|_| None).is_empty());
}

#[test]
fn missing_and_unreadable_pictures_and_lost_pieces_point_at_their_entity() {
    let folder = Folder::new("looks");
    let (library, knight, _) = library(&folder);
    let mut world = World::default();
    let gone = world.spawn("Ghost", Transform::default());
    world.get_mut(gone).unwrap().look = Some(Look::new("0000000000000000"));
    let lost = world.spawn("Knight", Transform::default());
    world.get_mut(lost).unwrap().look = Some(Look {
        piece: Some("knight 9".to_string()),
        ..Look::new(&knight)
    });
    let bad = world.spawn("Bad", Transform::default());
    world.get_mut(bad).unwrap().look = Some(Look::new(&knight));
    let unreadable: HashSet<String> = [knight.clone()].into();
    let found = in_level(&world, Some(&library), &unreadable, &|_| None);
    assert_eq!(found.len(), 3, "{found:?}");
    assert_eq!(found[0].cause, Cause::Entity(gone));
    assert_eq!(found[0].words, "Ghost's picture is missing");
    assert!(found.iter().all(|p| p.weight == Weight::Error));
    assert!(words(&found).iter().any(|w| w.contains("can't be read")));
    // Read again with the picture readable: only the lost piece is left.
    let found = in_level(&world, Some(&library), &HashSet::new(), &|_| None);
    assert_eq!(
        words(&found)[1],
        "Knight's piece, knight 9, isn't in knight.png any more"
    );
    // With no Library at all, every picture is missing.
    assert_eq!(in_level(&world, None, &HashSet::new(), &|_| None).len(), 3);
}

#[test]
fn a_tile_map_s_missing_uncut_picture_or_lost_tiles_are_problems() {
    let folder = Folder::new("tiles");
    let (library, knight, whole) = library(&folder);
    let mut world = World::default();
    for (name, picture, tiles) in [
        (
            "Lost",
            knight.as_str(),
            vec!["knight 1", "rock 2", "rock 1", "rock 2"],
        ),
        ("Uncut", whole.as_str(), vec!["x"]),
        ("Gone", "0000000000000000", vec!["x"]),
        ("Fine", knight.as_str(), vec!["knight 3"]),
    ] {
        let id = world.spawn(name, Transform::default());
        let mut map = TileMap::new(picture, [16, 16]);
        for (n, tile) in tiles.iter().enumerate() {
            map.set((n as i32, 0), Some(tile));
        }
        world.get_mut(id).unwrap().tiles = Some(Box::new(map));
    }
    let found = words(&in_level(&world, Some(&library), &HashSet::new(), &|_| {
        None
    }));
    assert_eq!(
        found,
        vec![
            "Lost paints tiles that aren't in knight.png any more: rock 1, rock 2".to_string(),
            "Uncut's tiles' picture, whole.png, isn't cut into pieces: cut it in a sprite sheet"
                .to_string(),
            "Gone's tiles' picture is missing".to_string(),
        ]
    );
}

#[test]
fn a_tile_map_whose_file_is_missing_is_a_problem_but_one_whose_file_is_there_isn_t() {
    let folder = Folder::new("map-files");
    let (library, knight, _) = library(&folder);
    let mut world = World::default();
    let lost = world.spawn("Lost file", Transform::default());
    let mut map = TileMap::new(&knight, [16, 16]);
    map.file = "0123456789abcdef".into();
    world.get_mut(lost).unwrap().tiles = Some(Box::new(map));
    let found = in_level(&world, Some(&library), &HashSet::new(), &|_| None);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].cause, Cause::Entity(lost));
    assert!(
        found[0]
            .words
            .starts_with("Lost file's tile map file is missing")
    );
    let mut kept = TileMap::new(&knight, [16, 16]);
    kept.file = knight.clone();
    world.get_mut(lost).unwrap().tiles = Some(Box::new(kept));
    assert!(
        in_level(&world, Some(&library), &HashSet::new(), &|_| None).is_empty(),
        "an ID the Library knows"
    );
}

#[test]
fn files_that_can_t_be_read_and_clips_with_missing_parts_point_at_their_file() {
    let folder = Folder::new("files");
    let (_, knight, whole) = library(&folder);
    std::fs::write(folder.0.join("broken.clevel"), "this isn't a level").unwrap();
    std::fs::write(
        folder.0.join("good.clevel"),
        game::level::write(&World::default()),
    )
    .unwrap();
    std::fs::write(folder.0.join("broken.canim"), "format = 99").unwrap();
    let mut clips = game::clips::Clips::new(&knight);
    clips.clips.push(Clip::new(
        "Walk",
        vec!["knight 1".into(), "knight 7".into()],
    ));
    clips.clips.push(Clip::new("Empty", Vec::new()));
    clips.looks.push(game::clips::ClipLook {
        name: "Plain".into(),
        picture: whole,
    });
    clips.looks.push(game::clips::ClipLook {
        name: "Gone".into(),
        picture: "0000000000000000".into(),
    });
    std::fs::write(folder.0.join("knight.canim"), game::clips::write(&clips)).unwrap();
    let mut orphan = game::clips::Clips::new("0000000000000000");
    orphan.clips.push(Clip::new("A", vec!["a".into()]));
    std::fs::write(folder.0.join("orphan.canim"), game::clips::write(&orphan)).unwrap();
    let library = Library::open(&folder.0);
    let mut read = ReadFiles::default();
    let found =
        CheckedFiles::default().find(&library, None, &mut |entry| read.text(&library, entry));
    let mut said: Vec<(String, String)> = found
        .iter()
        .map(|p| match &p.cause {
            Cause::Flow(path, ..) | Cause::File(path) => (path.clone(), p.words.clone()),
            Cause::Entity(_) | Cause::Level => panic!("a file's problem points at a file"),
        })
        .collect();
    said.sort();
    let expected = [
        (
            "broken.canim",
            "broken.canim can't be read: it was made by a newer Cascade Engine",
        ),
        ("broken.clevel", "broken.clevel can't be opened:"),
        ("knight.canim", "The animation Empty has no frames"),
        (
            "knight.canim",
            "The animation Walk shows pieces that aren't in knight.png: knight 7",
        ),
        ("knight.canim", "The look Gone's picture is missing"),
        (
            "knight.canim",
            "The look Plain's picture, whole.png, doesn't have the same pieces",
        ),
        ("orphan.canim", "Its picture is missing"),
    ];
    assert_eq!(said.len(), expected.len(), "{said:?}");
    for ((path, words), (want_path, want_words)) in said.iter().zip(expected) {
        assert_eq!(path, want_path);
        assert!(words.starts_with(want_words), "{words}");
    }
    assert!(
        found
            .iter()
            .filter(|p| p.words.contains("no frames"))
            .all(|p| p.weight == Weight::Warning)
    );
}

#[test]
fn a_file_is_read_again_only_when_it_changes() {
    let folder = Folder::new("read-again");
    std::fs::write(folder.0.join("a.clevel"), "first").unwrap();
    let mut library = Library::open(&folder.0);
    let mut read = ReadFiles::default();
    let entry = library.at("a.clevel").unwrap().clone();
    assert_eq!(read.text(&library, &entry).as_deref(), Ok("first"));
    std::fs::write(folder.0.join("a.clevel"), "second, longer").unwrap();
    assert_eq!(
        read.text(&library, &entry).as_deref(),
        Ok("first"),
        "unchanged as far as the Library knows"
    );
    library.rescan();
    let entry = library.at("a.clevel").unwrap().clone();
    assert_eq!(read.text(&library, &entry).as_deref(), Ok("second, longer"));
}

#[test]
fn another_level_s_mistakes_point_at_its_file_and_the_open_level_is_left_to_the_live_check() {
    let folder = Folder::new("other-levels");
    let (_, _, _) = library(&folder);
    let mut world = World::default();
    let slime = world.spawn("Slime", Transform::default());
    world.get_mut(slime).unwrap().look = Some(Look::new("0000000000000000"));
    let text = game::level::write(&world);
    std::fs::write(folder.0.join("meadow.clevel"), &text).unwrap();
    std::fs::write(folder.0.join("cave.clevel"), &text).unwrap();
    let library = Library::open(&folder.0);
    let mut read = ReadFiles::default();
    let found = CheckedFiles::default().find(&library, Some("cave.clevel"), &mut |entry| {
        read.text(&library, entry)
    });
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].cause, Cause::File("meadow.clevel".into()));
    assert!(
        found[0].words.starts_with("Slime's picture"),
        "{}",
        found[0].words
    );
    assert!(
        found[0].words.ends_with(", in meadow.clevel"),
        "{}",
        found[0].words
    );
}

#[test]
fn a_file_is_checked_again_only_when_it_or_the_library_changes() {
    let folder = Folder::new("checked-once");
    let (_, _, _) = library(&folder);
    std::fs::write(folder.0.join("broken.clevel"), "this isn't a level").unwrap();
    let library = Library::open(&folder.0);
    let mut checked = CheckedFiles::default();
    let mut reads = 0;
    let count = |library: &Library, checked: &mut CheckedFiles, reads: &mut usize| {
        checked.find(library, None, &mut |entry| {
            *reads += 1;
            std::fs::read_to_string(library.root().join(&entry.path)).map_err(|e| e.to_string())
        })
    };
    let first = count(&library, &mut checked, &mut reads);
    let after_first = reads;
    assert!(after_first > 0);
    let second = count(&library, &mut checked, &mut reads);
    assert_eq!(reads, after_first, "nothing changed, so nothing is read");
    assert_eq!(first, second, "the same problems, from what's kept");
    let opened_now = checked.find(&library, Some("broken.clevel"), &mut |entry| {
        std::fs::read_to_string(library.root().join(&entry.path)).map_err(|e| e.to_string())
    });
    assert_eq!(
        opened_now.len(),
        first.len(),
        "opening a level checks it again"
    );
}

#[test]
fn a_look_s_clips_missing_or_its_clip_or_look_not_in_them_is_a_problem() {
    use game::clips::{Clips, Playing};
    let folder = Folder::new("clips");
    std::fs::write(folder.0.join("walker.canim"), "format = 1\n").unwrap();
    let library = Library::open(&folder.0);
    let id = library
        .at("walker.canim")
        .and_then(|e| e.id)
        .unwrap()
        .as_str()
        .to_string();
    let mut clips = Clips::new("");
    clips.clips.push(Clip::new("Walk", vec![]));
    let mut world = World::default();
    for (name, playing) in [
        ("Fine", Playing::new(&id, "Walk")),
        ("Lost", Playing::new("gone", "Walk")),
        ("Running", Playing::new(&id, "Run")),
        (
            "Red",
            Playing {
                look: Some("Red".to_string()),
                ..Playing::new(&id, "Walk")
            },
        ),
    ] {
        let e = world.spawn(name, Transform::at([0.0, 0.0]));
        world.get_mut(e).unwrap().look = Some(Look {
            clips: Some(playing),
            ..Look::new("a picture that's never looked at")
        });
    }
    let found = words(&in_level(&world, Some(&library), &HashSet::new(), &|key| {
        (key == id).then_some(&clips)
    }));
    assert_eq!(
        found,
        vec![
            "Lost's animations are missing",
            "Running's animation, Run, isn't in walker.canim",
            "Red's look, Red, isn't in walker.canim",
        ]
    );
}

#[test]
fn a_collider_of_tiles_without_a_tile_map_is_a_warning() {
    use game::colliders::{Collider, Shape};
    let mut world = World::default();
    let ground = world.spawn("Ground", Transform::default());
    world.get_mut(ground).unwrap().collider = Some(Collider::solid(Shape::Tiles));
    let found = in_level(&world, None, &HashSet::new(), &|_| None);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].weight, Weight::Warning);
    assert_eq!(
        found[0].words,
        "Ground's collider is its tiles, but it has no tile map"
    );
    world.get_mut(ground).unwrap().tiles = Some(Box::new(game::tiles::TileMap::new("", [16, 16])));
    let found = in_level(&world, None, &HashSet::new(), &|_| None);
    assert!(
        !found.iter().any(|p| p.words.contains("collider")),
        "{found:?}"
    );
}

#[test]
fn a_cell_naming_something_gone_is_a_mistake_on_its_table() {
    let folder = Folder::new("table-names");
    let table = game::tables::write(&game::tables::Table::new("Item"));
    std::fs::create_dir_all(folder.0.join("tables")).unwrap();
    std::fs::write(folder.0.join("tables/items.ctable"), table).unwrap();
    let library = Library::open(&folder.0);
    let checked = crate::code::Checked {
        notes: vec![
            "Something else.".to_string(),
            format!(
                "items.ctable: row Sword's sound is gone{}",
                game::tables::READ_AS_NOTHING
            ),
        ],
        ..crate::code::Checked::default()
    };
    let found = table_problems(&checked, &library);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].weight, Weight::Error);
    assert_eq!(found[0].cause, Cause::File("tables/items.ctable".into()));
    assert_eq!(
        found[0].words,
        "In items.ctable, row Sword's sound is gone. Choose another there."
    );
    // Said there, and not as a note about game code as well.
    let world = game::world::World::default();
    assert_eq!(code_problems(&checked, &world).len(), 1);
}

#[test]
fn file_names_start_with_a_capital_in_game_code_and_clashes_are_warned() {
    use super::super::code_cards::{game_name, level_files, name_clashes};
    assert_eq!(game_name("arena").as_deref(), Some("Arena"));
    assert_eq!(game_name("Bullet").as_deref(), Some("Bullet"));
    assert_eq!(game_name("2nd"), None);
    assert_eq!(game_name(""), None);
    let folder = Folder::new("clashes");
    std::fs::create_dir_all(folder.0.join("old")).unwrap();
    // Two folders, as some computers can't keep both names in one.
    for path in ["arena.clevel", "old/Arena.clevel", "cave.clevel"] {
        std::fs::write(folder.0.join(path), "").unwrap();
    }
    let library = Library::open(&folder.0);
    let levels: Vec<String> = level_files(&library).into_iter().map(|(n, _)| n).collect();
    assert_eq!(levels.len(), 2, "{levels:?}");
    assert!(levels.contains(&"Arena".to_string()) && levels.contains(&"Cave".to_string()));
    let clashes = name_clashes(&library);
    assert_eq!(clashes.len(), 1, "{clashes:?}");
    assert_eq!(clashes[0].weight, Weight::Warning);
    assert!(
        clashes[0].words.contains("`LevelFile.Arena`"),
        "{}",
        clashes[0].words
    );
    assert!(
        clashes[0].words.contains("Rename one"),
        "{}",
        clashes[0].words
    );
}

#[test]
fn the_level_s_own_code_with_no_module_is_an_error_pointing_at_the_level() {
    let mut world = World::default();
    world.level_code.push(game::code::Component::new("Gone"));
    let found = code_problems(&crate::code::Checked::default(), &world);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].weight, Weight::Error);
    assert_eq!(found[0].cause, Cause::Level);
    assert!(found[0].words.contains("Gone"));
}

#[test]
fn problems_copy_as_a_line_each() {
    let problems = vec![
        Problem {
            weight: Weight::Error,
            words: "Its picture is missing".to_string(),
            place: "Hero".to_string(),
            cause: Cause::Level,
        },
        Problem {
            weight: Weight::Warning,
            words: "Nothing hears it".to_string(),
            place: "code/coin.cas".to_string(),
            cause: Cause::Level,
        },
    ];
    assert_eq!(
        problems_text(&problems),
        "Error: Its picture is missing (Hero)\nWarning: Nothing hears it (code/coin.cas)\n"
    );
}

#[test]
fn a_map_s_sheets_sharing_a_piece_name_or_gone_are_said() {
    let folder = Folder::new("sheet-clash");
    image::RgbaImage::from_pixel(32, 16, image::Rgba([1, 2, 3, 255]))
        .save(folder.0.join("town.png"))
        .unwrap();
    let mut library = Library::open(&folder.0);
    let picture = library.at("town.png").and_then(|e| e.id).unwrap();
    let sheet_with = |names: &[&str]| {
        let mut sheet = crate::sheet::Sheet::of(picture.as_str());
        sheet.pieces = names
            .iter()
            .enumerate()
            .map(|(n, name)| crate::library::Piece {
                name: (*name).into(),
                x: n as u32 * 16,
                y: 0,
                w: 16,
                h: 16,
            })
            .collect();
        crate::sheet::write(&sheet)
    };
    std::fs::write(folder.0.join("Town.csheet"), sheet_with(&["Grass", "Path"])).unwrap();
    std::fs::write(folder.0.join("Farm.csheet"), sheet_with(&["Grass", "Soil"])).unwrap();
    library.rescan();
    let id = |path: &str| {
        library
            .at(path)
            .and_then(|e| e.id)
            .unwrap()
            .as_str()
            .to_string()
    };
    let mut map = game::tiles::TileMap::new("", [16, 16]);
    map.sheets = vec![
        id("Town.csheet"),
        id("Farm.csheet"),
        "0000000000000000".into(),
    ];
    std::fs::write(folder.0.join("Ground.cmap"), game::tiles::write(&map)).unwrap();
    library.rescan();
    let mut read = ReadFiles::default();
    let found =
        CheckedFiles::default().find(&library, None, &mut |entry| read.text(&library, entry));
    let said: Vec<&str> = found
        .iter()
        .filter(|p| matches!(&p.cause, Cause::File(f) if f == "Ground.cmap"))
        .map(|p| p.words.as_str())
        .collect();
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(
        said.iter()
            .any(|w| w.contains("both have a piece called Grass: it uses Town's"))
    );
    assert!(
        said.iter()
            .any(|w| w.contains("a sprite sheet that's gone"))
    );
}

/// A project of 1,500 pictures, 1,000 levels, 60 animations files and 20
/// tables: what one saved file has checked again.
#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_a_big_project_checked_after_one_save() {
    let folder = std::env::temp_dir().join(format!("cas-scale-checks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let sheet = image::RgbaImage::from_pixel(4, 4, image::Rgba([9, 9, 9, 255]));
    for n in 0..1_500 {
        sheet.save(folder.join(format!("p{n}.png"))).unwrap();
    }
    let mut world = game::World::default();
    for n in 0..50 {
        world.spawn(&format!("Thing{n}"), game::world::Transform::default());
    }
    let level = game::level::write(&world);
    for n in 0..1_000 {
        std::fs::write(folder.join(format!("l{n}.clevel")), &level).unwrap();
    }
    let mut clips = Clips::default();
    for n in 0..20 {
        let mut clip = game::clips::Clip::new(&format!("Walk{n}"), Vec::new());
        let frames: Vec<String> = (0..8).map(|n| format!("Frame{n}")).collect();
        let ways = game::clips::Facing::of(game::clips::Ways::Eight);
        let parts = ways.iter().map(|f| (*f, frames.clone())).collect();
        clip.add_frames(game::clips::Ways::Eight, parts, true);
        clips.clips.push(clip);
    }
    for n in 0..60 {
        let text = game::clips::write(&clips);
        std::fs::write(folder.join(format!("c{n}.canim")), text).unwrap();
    }
    let table = game::tables::write(&game::tables::Table::default());
    for n in 0..20 {
        std::fs::write(folder.join(format!("t{n}.ctable")), &table).unwrap();
    }
    let mut library = Library::open(&folder);
    let mut checked = CheckedFiles::default();
    let find = |checked: &mut CheckedFiles, library: &Library| {
        let mut read =
            |e: &crate::library::Entry| crate::files::read_text(&library.full_path(e), 1 << 24);
        checked.find(library, None, &mut read).len()
    };
    find(&mut checked, &library);
    let mut n = 0;
    let ms = crate::scale_tests::time(5, || {
        n += 1;
        std::fs::write(folder.join("note.cas"), "-- ".repeat(n)).unwrap();
        library.rescan();
        let start = std::time::Instant::now();
        find(&mut checked, &library);
        println!(
            "checking alone {:.1} ms",
            start.elapsed().as_secs_f64() * 1000.0
        );
    });
    println!("scale | one file saved, all looked at | {ms:.1} ms");
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn characters_among_bodies_on_legacy_movement_are_told_of_it() {
    let mut world = World::default();
    let hero = world.spawn("Hero", game::world::Transform::default());
    world.get_mut(hero).unwrap().character = Some(Box::default());
    assert!(legacy_among_bodies(&world).is_none());
    let one = world.spawn("Crate", game::world::Transform::default());
    world.get_mut(one).unwrap().body = Some(Box::default());
    let problem = legacy_among_bodies(&world).unwrap();
    assert!(problem.words.contains("Crate"), "{}", problem.words);
}

#[test]
fn a_joint_that_holds_nothing_or_too_much_is_said() {
    use game::joints::{Is, Joint};
    let mut world = World::default();
    let post = world.spawn("Post", Transform::default());
    let load = world.spawn("Load", Transform::default());
    let joint = Joint {
        to: Some(post),
        ..Joint::new(Is::Rope)
    };
    world.get_mut(load).unwrap().joint = Some(Box::new(joint));
    let said = words(&joint_problems(&world));
    assert!(said[0].contains("holds nothing"), "{said:?}");
    for (id, weight) in [(post, 1.0), (load, 500.0)] {
        world.get_mut(id).unwrap().body = Some(Box::new(game::body::Body {
            weight: Some(weight),
            ..Default::default()
        }));
    }
    let said = words(&joint_problems(&world));
    assert!(said[0].contains("500 times"), "{said:?}");
    world.get_mut(post).unwrap().body.as_mut().unwrap().weight = Some(20.0);
    assert!(joint_problems(&world).is_empty());
    world.despawn(post);
    let said = words(&joint_problems(&world));
    assert!(said[0].contains("is gone"), "{said:?}");
}
