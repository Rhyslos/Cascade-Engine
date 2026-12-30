use super::*;

#[test]
fn work_shared_between_threads_comes_back_in_order() {
    let all: Vec<usize> = (0..1000).collect();
    let made: Vec<usize> = in_order(&all, |n| n * 2).collect();
    assert_eq!(made, all.iter().map(|n| n * 2).collect::<Vec<_>>());
    assert_eq!(in_order(&[] as &[usize], |n| *n).count(), 0);
}

#[test]
fn a_project_with_a_mistake_isn_t_exported() {
    let inside = std::env::temp_dir().join(format!("cas-export-mistake-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&inside);
    std::fs::create_dir_all(&inside).unwrap();
    let root = crate::project::create(&inside, "Farm").unwrap().root;
    std::fs::write(root.join("hen.cas"), "module Hen\n nothing\n").unwrap();
    let ready = Ready::open(&root).unwrap();
    let to = inside.join("Farm.cpack");
    let why = write_pack(&ready, &Settings::default(), &to, None, &|_, _| true).unwrap_err();
    assert!(why.contains("hen.cas"), "{why}");
    assert!(!to.exists());
    let _ = std::fs::remove_dir_all(inside);
}

#[test]
fn a_game_s_folder_is_replaced_only_by_a_whole_one() {
    let inside = std::env::temp_dir().join(format!("cas-export-folder-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&inside);
    std::fs::create_dir_all(&inside).unwrap();
    let root = crate::project::create(&inside, "Farm").unwrap().root;
    let player = inside.join("player");
    std::fs::write(&player, "the player").unwrap();
    // There's nothing to try: it isn't a program.
    let settings = Settings {
        try_it: false,
        ..Settings::default()
    };
    let first = made(&root, &settings, &player).unwrap();
    assert_eq!(first.folder, root.join("exports/Windows"));
    assert!(first.program.is_some_and(|p| p.is_file()));
    let pack = first.folder.join("Farm.cpack");
    let game = crate::shipped::Shipped::open(&pack).unwrap();
    assert_eq!(game.file.name, "Farm");
    assert!(game.saves().ends_with("Farm"));
    // Its own files, as a player adds them, stay.
    std::fs::write(first.folder.join("notes.txt"), "mine").unwrap();
    // The Library doesn't list it, and the next game hasn't it in it.
    let library = crate::library::Library::open(&root);
    assert!(library.at("exports/Windows").is_none());
    let again = made(&root, &settings, &player).unwrap();
    assert_eq!(again.written.pack.long, first.written.pack.long);
    assert!(again.written.pack.stayed > 0 && first.written.pack.stayed == 0);
    // One that can't be made leaves the last as it was.
    std::fs::write(root.join("hen.cas"), "module Hen\n nothing\n").unwrap();
    assert!(made(&root, &settings, &player).is_err());
    assert!(crate::shipped::Shipped::open(&pack).is_ok());
    assert!(first.folder.join("notes.txt").is_file());
    let left = std::fs::read_dir(root.join("exports")).unwrap().count();
    assert_eq!(left, 3, "the game, its files' names, and what hides it");
    let _ = std::fs::remove_dir_all(inside);
}

/// The sample farm, copied so nothing is written in the repository.
fn farm(name: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("cas-export-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/farm");
    crate::files::copy_folder(&sample, &root).unwrap();
    root
}

#[test]
fn every_picture_and_sound_comes_back_however_it_s_kept() {
    let root = farm("kept");
    let ready = Ready::open(&root).unwrap();
    let plain = Settings::default();
    let ways = [
        ("together", settings::Pictures::default()),
        (
            "apart",
            settings::Pictures {
                together: false,
                trim: false,
                ..settings::Pictures::default()
            },
        ),
        (
            "smaller",
            settings::Pictures {
                kept_as: settings::KeptAs::Smaller,
                ..settings::Pictures::default()
            },
        ),
        (
            "small-sheets",
            settings::Pictures {
                sheet: 256,
                ..settings::Pictures::default()
            },
        ),
    ];
    for (name, pictures) in ways {
        let is_exact = pictures.kept_as == settings::KeptAs::Exact;
        let settings = Settings {
            pictures,
            leave_out_unused: false,
            ..plain.clone()
        };
        let to = root.join(format!("{name}.cpack"));
        let written = write_pack(&ready, &settings, &to, None, &|_, _| true).unwrap();
        assert!(written.pictures.pictures > 10, "{name}");
        let game = crate::shipped::Shipped::open(&to).unwrap();
        let shipped = game.library().unwrap();
        let mut seen = 0;
        for entry in ready.library.entries() {
            let was = ready.library.full_path(entry);
            let now = || shipped.full_path(shipped.at(&entry.path).unwrap());
            match entry.kind {
                Kind::Picture => {
                    let was = crate::editor::read_picture(&was).unwrap();
                    let now = crate::editor::read_picture(&now()).unwrap();
                    assert_eq!(was.dimensions(), now.dimensions(), "{name} {}", entry.path);
                    for (a, b) in was.pixels().zip(now.pixels()) {
                        if a[3] == 0 && b[3] == 0 {
                            continue;
                        }
                        let far = a.0.iter().zip(b.0).map(|(a, b)| a.abs_diff(b)).max();
                        let most = if is_exact { 0 } else { 140 };
                        assert!(far <= Some(most), "{name} {}: {a:?} {b:?}", entry.path);
                    }
                    seen += 1;
                }
                Kind::Sound => {
                    let was = sound::read_file(&was).unwrap().info;
                    let now = sound::read_file(&now()).unwrap().info;
                    assert_eq!((was.frames, was.sample_rate), (now.frames, now.sample_rate));
                    seen += 1;
                }
                _ => {}
            }
        }
        assert!(seen > 15, "{seen}");
    }
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_demo_has_its_levels_and_only_what_they_use() {
    let root = farm("demo");
    // Something nothing uses, and something only one level does.
    std::fs::copy(
        root.join("sounds/FarmTune.ogg"),
        root.join("sounds/Unheard.ogg"),
    )
    .unwrap();
    let ready = Ready::open(&root).unwrap();
    let to = root.join("Demo.cpack");
    let main = ready.project.file.main.clone();
    let mut settings = Settings {
        levels: vec![main.clone()],
        ..Settings::default()
    };
    let written = write_pack(&ready, &settings, &to, None, &|_, _| true).unwrap();
    assert!(written.unused.contains(&"sounds/Unheard.ogg".to_string()));
    let there = |path: &str| pack::Pack::open(&to).unwrap().has(path);
    assert!(there(&main) && !there("sounds/Unheard.ogg"));
    let levels = ready
        .library
        .entries()
        .iter()
        .filter(|e| e.kind == Kind::Level);
    let others: Vec<_> = levels.filter(|e| e.path != main).collect();
    assert!(!others.is_empty() && others.iter().all(|e| !there(&e.path)));
    // Whatever nothing uses, kept because it's said; and what's used, not.
    settings.always = vec!["sounds/Unheard.ogg".to_string()];
    settings.never = vec!["sounds/FarmTune.ogg".to_string()];
    write_pack(&ready, &settings, &to, None, &|_, _| true).unwrap();
    assert!(there("sounds/Unheard.ogg") && !there("sounds/FarmTune.ogg"));
    // A game can't start where it has no level.
    settings.levels = vec![others[0].path.clone()];
    let why = write_pack(&ready, &settings, &to, None, &|_, _| true).unwrap_err();
    assert!(why.contains("first level"), "{why}");
    let _ = std::fs::remove_dir_all(root);
}

/// The game `settings` say of the project at `root`.
fn made(root: &Path, settings: &Settings, player: &Path) -> Result<making::Done, String> {
    let with = With {
        player,
        password: "",
    };
    let watch = Watch {
        doing: &|_, _| {},
        stop: &std::sync::atomic::AtomicBool::new(false),
    };
    make(&Ready::open(root).unwrap(), settings, &with, &watch)
}

#[test]
fn a_game_is_one_file_or_a_zip_and_leaves_nothing_of_the_last_kind() {
    use settings::MadeAs;
    let root = farm("kinds");
    let player = root.join("player");
    std::fs::write(&player, "the player").unwrap();
    let mut settings = Settings {
        try_it: false,
        into: "games/farm".to_string(),
        file_name: "Our farm.exe".to_string(),
        split: 0,
        ..Settings::default()
    };
    let folder = root.join("games/farm");
    let files = || {
        let mut all: Vec<String> = std::fs::read_dir(&folder)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name != crate::library::LEFT_OUT)
            .collect();
        all.sort();
        all
    };
    let program = format!("Our farm{}", std::env::consts::EXE_SUFFIX);
    let done = made(&root, &settings, &player).unwrap();
    let mut whole = [program.as_str(), "Our farm.cpack", "licences.txt"];
    whole.sort_unstable();
    assert_eq!(files(), whole);
    assert_eq!(done.changed, None, "there was none before");
    assert_eq!(
        done.room.iter().map(|(_, b)| b).max(),
        done.room.first().map(|(_, b)| b)
    );
    assert!(!done.is_dressed && !done.is_signed);
    // A level changed since.
    let level = root.join("Farm.clevel");
    let text = std::fs::read_to_string(&level).unwrap();
    std::fs::write(&level, text.replace("volume = 0.6", "volume = 0.5")).unwrap();
    let done = made(&root, &settings, &player).unwrap();
    let changed = making::Changed {
        levels: 1,
        ..Default::default()
    };
    assert_eq!(done.changed, Some(changed));

    settings.made_as = MadeAs::OneFile;
    let done = made(&root, &settings, &player).unwrap();
    assert_eq!(files(), std::slice::from_ref(&program));
    let game = crate::shipped::Shipped::open(&done.program.unwrap()).unwrap();
    assert!(game.licences().unwrap().contains("made with"));

    settings.made_as = MadeAs::Zip;
    let done = made(&root, &settings, &player).unwrap();
    assert_eq!(
        (files(), done.program),
        (vec!["Our farm.zip".to_string()], None)
    );
    let zipped = std::fs::File::open(folder.join("Our farm.zip")).unwrap();
    let mut zipped = zip::ZipArchive::new(zipped).unwrap();
    let mut names: Vec<String> = zipped
        .file_names()
        .map(|name| name.unwrap().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, whole.map(|name| format!("Our farm/{name}")));
    let mut pack = Vec::new();
    std::io::copy(
        &mut zipped.by_name("Our farm/Our farm.cpack").unwrap(),
        &mut pack,
    )
    .unwrap();
    assert!(pack.starts_with(b"CASCPACK"));

    // One that's stopped leaves the last as it was, and nothing half made.
    let stop = std::sync::atomic::AtomicBool::new(true);
    let watch = Watch {
        doing: &|_, _| {},
        stop: &stop,
    };
    let with = With {
        player: &player,
        password: "",
    };
    let why = make(&Ready::open(&root).unwrap(), &settings, &with, &watch).unwrap_err();
    assert!(why.contains("stopped"), "{why}");
    assert_eq!(files(), ["Our farm.zip"]);
    assert_eq!(std::fs::read_dir(root.join("games")).unwrap().count(), 2);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_game_that_can_t_be_put_in_its_place_leaves_the_last_whole() {
    let root = farm("in-place");
    let player = root.join("player");
    std::fs::write(&player, "the player").unwrap();
    let settings = Settings {
        try_it: false,
        ..Settings::default()
    };
    made(&root, &settings, &player).unwrap();
    let folder = settings.folder(&crate::project::open(&root).unwrap());
    let read = || -> Vec<(String, Vec<u8>)> {
        let mut all: Vec<_> = std::fs::read_dir(&folder)
            .unwrap()
            .flatten()
            .filter(|entry| entry.path().is_file())
            .map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                (name, std::fs::read(entry.path()).unwrap())
            })
            .collect();
        all.sort();
        all
    };
    let mine = folder.join("notes.md");
    std::fs::write(&mine, "mine").unwrap();
    let was = read();
    assert_eq!(was.len(), 4);
    // A folder with something in it is where one of its files goes.
    std::fs::remove_file(folder.join("licences.txt")).unwrap();
    std::fs::create_dir_all(folder.join("licences.txt/full")).unwrap();
    std::fs::write(&player, "another player").unwrap();
    let why = made(&root, &settings, &player).unwrap_err();
    assert!(why.contains("can't be replaced"), "{why}");
    let still: Vec<_> = was
        .iter()
        .filter(|(n, _)| n != "licences.txt")
        .cloned()
        .collect();
    assert_eq!(read(), still);
    // Out of the way, the new one is there, and what isn't the game's stays.
    std::fs::remove_dir_all(folder.join("licences.txt")).unwrap();
    made(&root, &settings, &player).unwrap();
    assert!(read().iter().any(|(_, bytes)| bytes == b"another player"));
    assert!(mine.is_file());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn what_one_export_always_has_isn_t_in_the_others() {
    let root = farm("others");
    image::RgbaImage::from_pixel(8, 8, image::Rgba([1, 2, 3, 255]))
        .save(root.join("spare.png"))
        .unwrap();
    let demo = Settings {
        name: "Demo".to_string(),
        always: vec!["spare.png".to_string()],
        ..Settings::default()
    };
    let mut project = crate::project::open(&root).unwrap();
    project.file.exports = vec![Settings::default(), demo.clone()];
    project.save().unwrap();
    let ready = Ready::open(&root).unwrap();
    let has = |settings: &Settings| {
        let chosen = ready.chosen(settings).unwrap();
        chosen.files.iter().any(|entry| entry.path == "spare.png")
    };
    assert!(has(&demo));
    assert!(!has(&Settings::default()));
    let _ = std::fs::remove_dir_all(root);
}

/// The files in `folder`, but for hidden ones.
fn seen_in(folder: &Path) -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| !name.starts_with('.'))
        .collect();
    all.sort();
    all
}

#[test]
fn a_game_never_hides_or_takes_the_place_of_what_isn_t_its_own() {
    let root = farm("own-place");
    let player = root.join("player");
    std::fs::write(&player, "the player").unwrap();
    let export = |name: &str, into: &str, file: &str| Settings {
        name: name.to_string(),
        into: into.to_string(),
        file_name: file.to_string(),
        made_as: settings::MadeAs::OneFile,
        try_it: false,
        ..Settings::default()
    };
    // Inside the art: the art is still in the Library, and the game isn't.
    let art = |root: &Path| {
        let library = crate::library::Library::open(root);
        let of = |kind| library.entries().iter().filter(|e| e.kind == kind).count();
        assert!(library.entries().iter().all(|e| !e.path.contains("Meadow")));
        of(Kind::Picture)
    };
    let before = art(&root);
    made(&root, &export("Windows", "art/build", "Meadow"), &player).unwrap();
    assert_eq!(art(&root), before);
    // Where the project's own files are, or round it all: not at all.
    let round = root.parent().unwrap().to_string_lossy().into_owned();
    for into in ["art", ".", round.as_str()] {
        let why = made(&root, &export("Windows", into, "Meadow"), &player).unwrap_err();
        assert!(why.contains("a folder of its own"), "{into}: {why}");
    }
    // Two exports in one folder, each keeping its own.
    let mut project = crate::project::open(&root).unwrap();
    let both = root.with_file_name(format!("cas-export-both-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&both);
    let games = both.join("games");
    let into = games.to_string_lossy().into_owned();
    let (full, demo) = (
        export("Full", &into, "Meadow"),
        export("Demo", &into, "MeadowDemo"),
    );
    project.file.exports = vec![full.clone(), demo.clone()];
    project.save().unwrap();
    made(&root, &full, &player).unwrap();
    made(&root, &demo, &player).unwrap();
    made(&root, &full, &player).unwrap();
    assert_eq!(seen_in(&games).len(), 2, "{:?}", seen_in(&games));
    // A file someone else put there stays, and the game isn't made over it.
    let mine = games.join(format!("Mine{}", std::env::consts::EXE_SUFFIX));
    std::fs::write(&mine, "mine").unwrap();
    let why = made(&root, &export("Demo", &into, "Mine"), &player).unwrap_err();
    assert!(why.contains("didn't make"), "{why}");
    assert_eq!(std::fs::read(&mine).unwrap(), b"mine");
    // An export renamed since takes the place of what it made.
    std::fs::remove_file(&mine).unwrap();
    let trial = export("Trial", &into, "MeadowDemo");
    project.file.exports = vec![full, trial.clone()];
    project.save().unwrap();
    made(&root, &trial, &player).unwrap();
    assert_eq!(seen_in(&games).len(), 2);
    let _ = std::fs::remove_dir_all(both);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_game_that_never_starts_leaves_the_last_one() {
    let root = farm("no-start");
    let player = root.join("player");
    std::fs::write(&player, "the player").unwrap();
    let mut settings = Settings {
        try_it: false,
        ..Settings::default()
    };
    let first = made(&root, &settings, &player).unwrap();
    let program = std::fs::read(first.program.as_ref().unwrap()).unwrap();
    std::fs::write(&player, "not a program either").unwrap();
    settings.try_it = true;
    let why = made(&root, &settings, &player).unwrap_err();
    assert!(why.contains("stays as it was"), "{why}");
    assert_eq!(std::fs::read(first.program.unwrap()).unwrap(), program);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_picture_a_palette_changes_keeps_its_very_colours() {
    use game::palettes::{Palette, Swap};
    let swap = Swap {
        from: [1, 2, 3],
        to: [9, 9, 9],
    };
    let palettes = [Palette {
        name: "Night".into(),
        swaps: vec![swap],
    }];
    let picture = |r| image::RgbaImage::from_pixel(4, 4, image::Rgba([r, 2, 3, 255]));
    assert!(pictures::changes(&palettes, &picture(1)));
    assert!(!pictures::changes(&palettes, &picture(2)));
    assert!(!pictures::changes(&[], &picture(1)));
}

#[test]
fn a_quote_in_a_name_hides_nothing_after_it() {
    let text = "name = '6\" nail'\nlook = \"Hammer\"\nwords = \"it's \\\" \"\nart = 'Saw'";
    let found: Vec<&str> = uses::quoted(text, true).iter().map(|(_, s)| *s).collect();
    assert_eq!(found, ["6\" nail", "Hammer", "it's \\\" ", "Saw"]);
    let code: Vec<&str> = uses::quoted("-- it's\nuse(\"Axe\");", false)
        .iter()
        .map(|(_, s)| *s)
        .collect();
    assert_eq!(code, ["Axe"]);
}

#[test]
fn a_picture_s_looks_come_with_it() {
    let root = farm("looks");
    let ink = |name: &str, shade: u8| {
        image::RgbaImage::from_pixel(8, 8, image::Rgba([shade, 2, 3, 255]))
            .save(root.join(name))
            .unwrap();
    };
    ink("Tree.png", 1);
    ink("Tree-winter.png", 200);
    ink("spare.png", 90);
    let library = crate::library::Library::open(&root);
    let id = |path: &str| {
        let entry = library.entries().iter().find(|entry| entry.path == path);
        entry.unwrap().id.unwrap().as_str().to_string()
    };
    let sheet = format!(
        "format = 9\npicture = \"{}\"\n\n[[look]]\nname = \"Winter\"\npicture = \"{}\"\n",
        id("Tree.png"),
        id("Tree-winter.png")
    );
    std::fs::write(root.join("Tree.csheet"), sheet).unwrap();
    // Only the tree itself is in a file the level uses.
    let level = root.join("Farm.clevel");
    let text = std::fs::read_to_string(&level).unwrap();
    std::fs::write(&level, format!("# \"{}\"\n{text}", id("Tree.png"))).unwrap();
    let ready = Ready::open(&root).unwrap();
    let chosen = ready.chosen(&Settings::default()).unwrap();
    let has = |path: &str| chosen.files.iter().any(|entry| entry.path == path);
    assert!(has("Tree.png") && has("Tree.csheet") && has("Tree-winter.png"));
    assert_eq!(chosen.unused, ["spare.png"]);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_model_goes_in_with_what_it_needs_and_nothing_it_doesn_t() {
    let inside = std::env::temp_dir().join(format!("cas-export-models-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&inside);
    std::fs::create_dir_all(&inside).unwrap();
    let root = crate::project::create_in(&inside, "Yard", true)
        .unwrap()
        .root;
    for (folder, name) in [("used", "crate"), ("not", "barrel")] {
        let folder = root.join(folder);
        std::fs::create_dir_all(folder.join("looks")).unwrap();
        let model = "mtllib its.mtl\nv 0 0 0\nv 1 0 0\nv 0 1 0\nusemtl Wood\nf 1 2 3\n";
        std::fs::write(folder.join(format!("{name}.obj")), model).unwrap();
        let look = "newmtl Wood\nmap_Kd ./looks/Planks.png\n";
        std::fs::write(folder.join("its.mtl"), look).unwrap();
        image::RgbaImage::from_pixel(9, 9, image::Rgba([1, 2, 3, 255]))
            .save(folder.join("looks/planks.png"))
            .unwrap();
    }
    // One it has animations from, and a moment played in one of them.
    std::fs::write(
        root.join("moves.obj"),
        "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n",
    )
    .unwrap();
    let dust = game::moments::write(&game::moments::Moment::default());
    std::fs::write(root.join("Dust.cmoment"), dust).unwrap();
    let mut library = crate::library::Library::open(&root);
    let key = |path: &str| library.at(path).unwrap().id.unwrap().as_str().to_string();
    let walk = game::animation_is::AnimationIs {
        moments: vec![game::animation_is::MomentAt {
            moment: key("Dust.cmoment"),
            ..Default::default()
        }],
        ..Default::default()
    };
    let is = game::model_is::ModelIs {
        others: vec![key("moves.obj")],
        animations: [("Walk".to_string(), walk)].into(),
        ..Default::default()
    };
    library.set_model("used/crate.obj", &is).unwrap();
    let file = library.at("used/crate.obj").unwrap().id.unwrap();
    let main = root.join("main.clevel");
    let mut world = crate::level_file::read(&main).unwrap();
    let id = world.spawn("Crate", game::world::Transform::default());
    world.get_mut(id).unwrap().in3d = Some(Box::new(game::in3d::In3d {
        model: Some(game::in3d::Model3 {
            file: file.as_str().into(),
            ..Default::default()
        }),
        ..Default::default()
    }));
    crate::level_file::save(&main, &world).unwrap();
    let ready = Ready::open(&root).unwrap();
    let to = inside.join("Yard.cpack");
    let written = write_pack(&ready, &Settings::default(), &to, None, &|_, _| true).unwrap();
    let pack = pack::Pack::open(&to).unwrap();
    for name in ["crate.obj", "its.mtl", "looks/planks.png"] {
        let there = std::fs::read(root.join("used").join(name)).unwrap();
        assert_eq!(pack.read(&format!("used/{name}")).unwrap(), there, "{name}");
        assert!(!pack.has(&format!("not/{name}")), "{name}");
    }
    // Found as a disk finds it, whichever letters are capitals.
    assert_eq!(
        pack.spelt("used/looks/Planks.png"),
        Some("used/looks/planks.png")
    );
    assert!(!pack.has("not/barrel.obj"));
    assert!(pack.has("moves.obj") && pack.has("Dust.cmoment"));
    assert!(written.unused.contains(&"not/barrel.obj".to_string()));
    let _ = std::fs::remove_dir_all(inside);
}
