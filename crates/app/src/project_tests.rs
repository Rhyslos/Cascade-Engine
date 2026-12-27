use super::*;
use proptest::prelude::*;

/// A folder of its own for one test, removed afterwards.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("cas-project-{name}-{}", std::process::id()));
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

#[test]
fn a_new_project_is_a_folder_with_its_file_and_an_empty_first_level() {
    let folder = Folder::new("new");
    let made = create(&folder.0, "  Meadow ").unwrap();
    assert_eq!(made.root, folder.0.join("Meadow"));
    assert!(
        made.root.join("Meadow.cge").is_file(),
        "named after the game"
    );
    assert_eq!(made.main_level(), made.root.join("main.clevel"));
    let level = crate::level_file::read(&made.main_level()).unwrap();
    assert!(level.is_empty());
    let opened = open(&made.root).unwrap();
    assert_eq!(opened, made);
    assert_eq!(
        open(&made.root.join("Meadow.cge")).unwrap(),
        made,
        "the file opens it too"
    );
}

#[test]
fn a_project_is_never_made_over_another_or_with_a_bad_name() {
    let folder = Folder::new("refused");
    create(&folder.0, "Meadow").unwrap();
    assert!(
        create(&folder.0, "Meadow")
            .unwrap_err()
            .contains("there already")
    );
    for bad in ["", "a/b", "..", "what?"] {
        assert!(create(&folder.0, bad).is_err(), "{bad:?}");
    }
    assert!(create(&folder.0.join("not there"), "Farm").is_err());
}

#[test]
fn a_folder_without_a_project_file_isn_t_a_project() {
    let folder = Folder::new("none");
    assert!(open(&folder.0).unwrap_err().contains("isn't a project"));
}

#[test]
fn a_folder_with_two_project_files_is_refused_but_either_file_opens() {
    let folder = Folder::new("two");
    let made = create(&folder.0, "Farm").unwrap();
    std::fs::copy(made.root.join("Farm.cge"), made.root.join("Farm copy.cge")).unwrap();
    assert!(open(&made.root).unwrap_err().contains("more than one"));
    let copy = open(&made.root.join("Farm copy.cge")).unwrap();
    assert_eq!(copy.file_name, "Farm copy.cge");
    assert_eq!(copy.file.name, "Farm");
}

#[test]
fn the_game_s_pixels_are_kept_and_read_back_within_limits() {
    let folder = Folder::new("pixels");
    let mut made = create(&folder.0, "Farm").unwrap();
    let pixels = PixelSettings {
        shapes: render::Shapes::Crop,
        resolution: [480, 270],
        per_unit: 32.0,
        scaling: Scaling::Smooth,
        smooth_pictures: true,
    };
    made.file.game = Game::from(&pixels);
    made.save().unwrap();
    assert_eq!(open(&made.root).unwrap().file.game.pixels(), pixels);
    let wild = Game {
        resolution: [1, 99_999],
        per_unit: f32::NAN,
        scaling: SavedScaling::PixelPerfect,
        ticks_per_second: 100_000,
        smooth_pictures: false,
        seed: 7,
        new_seed_each_play: false,
        steepest_slope: f32::INFINITY,
        window_times: 99,
        dead_zone: f32::NAN,
        ..Game::default()
    };
    let kept = wild.pixels();
    assert_eq!(wild.stick_dead_zone(), game::input::DEAD_ZONE);
    assert_eq!(kept.resolution, [16, 3840]);
    assert_eq!(kept.per_unit, 16.0);
    assert_eq!(wild.ticks(), game::TICKS_A_SECOND_RANGE.1);
}

#[test]
fn the_game_s_ticks_a_second_are_kept_and_60_when_not_written() {
    let folder = Folder::new("ticks");
    let mut made = create(&folder.0, "Farm").unwrap();
    assert_eq!(made.file.game.ticks(), 60);
    made.file.game.ticks_per_second = 30;
    made.save().unwrap();
    assert_eq!(open(&made.root).unwrap().file.game.ticks(), 30);
    let older = read(
        "name = \"A\"\n[game]\nresolution = [320, 180]\nper_unit = 16.0\nscaling = \"smooth\"",
    )
    .unwrap();
    assert_eq!(older.game.ticks(), 60);
}

#[test]
fn damaged_and_doubtful_project_files_are_refused_saying_why() {
    for (text, why) in [
        ("name = ", "damaged"),
        ("name = \"A\"\nformat = 9", "newer"),
        ("name = \"  \"", "name"),
        ("name = \"A\"\nmain = \"../escape.clevel\"", "inside"),
        ("name = \"A\"\nmain = \"C:/elsewhere.clevel\"", "inside"),
        ("name = \"A\"\nsurprise = true", "damaged"),
    ] {
        let refused = read(text).unwrap_err();
        assert!(refused.contains(why), "{text:?}: {refused}");
    }
    let file = read("name = \"A\"").unwrap();
    assert_eq!(file.main, "main.clevel");
    assert_eq!(file.game, Game::default());
}

#[test]
fn recent_projects_are_newest_first_each_once_and_at_most_a_dozen() {
    let mut recent = Recent::default();
    for n in 0..20 {
        recent.opened(Path::new(&format!("/p/{n}")));
    }
    recent.opened(Path::new("/p/15"));
    assert_eq!(recent.projects.len(), MOST_RECENT);
    assert_eq!(recent.projects[0], PathBuf::from("/p/15"));
    assert_eq!(
        recent
            .projects
            .iter()
            .filter(|p| **p == Path::new("/p/15"))
            .count(),
        1
    );
    recent.forget(Path::new("/p/15"));
    assert_eq!(recent.projects[0], PathBuf::from("/p/19"));
}

proptest! {
    #[test]
    fn any_text_reads_as_a_project_file_or_says_why(text in ".{0,300}") {
        let _ = read(&text);
    }

    #[test]
    fn a_damaged_real_project_file_never_crashes(cut in 0usize..400, junk in ".{0,10}") {
        let actions = Some(saved_actions(&game::input::Actions::default()));
        let text = write(&ProjectFile { format: FORMAT, name: "Meadow".into(), version: "0.1.0".into(), main: "main.clevel".into(), in_3d: false, game: Game::default(), tags: vec!["Enemy".into()], layers: vec!["Ground".into()], draw_layers: Vec::new(), default_draw_layer: None, actions, languages: vec!["en".into(), "nb".into()], palettes: Vec::new(), materials: Vec::new(), speakers: Vec::new(), debug: Debugging::default(), sound: GameSound::default(), graphics: Default::default(), exports: Vec::new(), about: Default::default(), saving: Default::default(), logs: Default::default(), window: Default::default(), gamepad: Default::default(), mouse: Default::default(), grid: ViewGrid::default() });
        let cut = cut.min(text.len());
        let cut = (0..=cut).rev().find(|n| text.is_char_boundary(*n)).unwrap_or(0);
        let _ = read(&format!("{}{junk}{}", &text[..cut], &text[cut..]));
    }
}

#[test]
fn renaming_the_game_renames_its_file_unless_the_name_is_taken() {
    let folder = Folder::new("rename");
    let mut made = create(&folder.0, "Farm").unwrap();
    made.file.name = "Farm Days".into();
    made.save().unwrap();
    assert_eq!(made.file_name, "Farm Days.cge");
    assert!(made.root.join("Farm Days.cge").is_file());
    assert!(!made.root.join("Farm.cge").exists(), "the old file goes");
    assert_eq!(open(&made.root).unwrap(), made);

    std::fs::write(made.root.join("Taken.cge"), "not ours").unwrap();
    made.file.name = "Taken".into();
    made.save().unwrap();
    assert_eq!(
        made.file_name, "Farm Days.cge",
        "a taken name keeps the old file"
    );
    assert_eq!(
        std::fs::read_to_string(made.root.join("Taken.cge")).unwrap(),
        "not ours"
    );
    made.file.name = "What?".into();
    made.save().unwrap();
    assert_eq!(
        made.file_name, "Farm Days.cge",
        "a name no file can have keeps it too"
    );
}

#[test]
fn renaming_a_project_renames_its_name_its_file_and_its_folder() {
    let folder = Folder::new("rename-project");
    let made = create(&folder.0, "Meadow").unwrap();
    let to = rename(&made.root, "Orchard").unwrap();
    assert_eq!(to, folder.0.join("Orchard"));
    assert!(!made.root.exists());
    let opened = open(&to).unwrap();
    assert_eq!(opened.file.name, "Orchard");
    assert_eq!(opened.file_name, "Orchard.cge");
    assert!(opened.main_level().exists(), "its level came along");
}

#[test]
fn renaming_is_refused_onto_a_folder_there_or_a_name_that_won_t_work() {
    let folder = Folder::new("rename-refused");
    let made = create(&folder.0, "Meadow").unwrap();
    std::fs::create_dir_all(folder.0.join("Taken")).unwrap();
    assert!(
        rename(&made.root, "Taken")
            .unwrap_err()
            .contains("there already")
    );
    assert!(rename(&made.root, "a/b").is_err());
    assert!(rename(&made.root, "  ").is_err());
    assert!(rename(&folder.0.join("Missing"), "Other").is_err());
    // The same name again is fine: nothing moves.
    assert_eq!(rename(&made.root, "Meadow").unwrap(), made.root);
}

#[test]
fn only_a_project_s_folder_can_be_deleted() {
    let folder = Folder::new("delete-project");
    std::fs::create_dir_all(folder.0.join("Not a project")).unwrap();
    assert!(delete(&folder.0.join("Not a project")).is_err());
    assert!(folder.0.join("Not a project").exists(), "left alone");
}

#[test]
fn actions_are_kept_in_the_project_file_and_read_back() {
    use game::input::{Action, Actions};
    let mut actions = Actions::default();
    actions.0.insert(
        "Attack".to_string(),
        Action::Button(vec!["J".to_string(), "Pad X".to_string()]),
    );
    let file = ProjectFile {
        format: FORMAT,
        name: "Meadow".into(),
        version: "0.1.0".into(),
        main: "main.clevel".into(),
        in_3d: false,
        game: Game::default(),
        tags: Vec::new(),
        layers: Vec::new(),
        draw_layers: Vec::new(),
        default_draw_layer: None,
        actions: Some(saved_actions(&actions)),
        languages: Vec::new(),
        palettes: Vec::new(),
        materials: Vec::new(),
        speakers: Vec::new(),
        debug: Debugging::default(),
        sound: GameSound::default(),
        graphics: Default::default(),
        exports: Vec::new(),
        about: Default::default(),
        saving: Default::default(),
        logs: Default::default(),
        window: Default::default(),
        gamepad: Default::default(),
        mouse: Default::default(),
        grid: ViewGrid::default(),
    };
    let text = write(&file);
    assert!(text.contains("[[actions]]"), "{text}");
    let back = read(&text).unwrap();
    assert_eq!(back, file);
    assert_eq!(actions_from(back.actions.as_deref()), actions);
    // None written: the ready-made ones. An empty list: none at all.
    assert_eq!(actions_from(None), Actions::default());
    assert_eq!(actions_from(Some(&[])), Actions(Default::default()));
}

#[test]
fn what_game_code_can_t_use_is_left_out_of_the_actions_read() {
    let text = r#"
name = "Meadow"

[[actions]]
name = "Jump"
kind = "button"
inputs = ["Space", "Space", "", "Pad A"]

[[actions]]
name = "Jump"
kind = "axis"

[[actions]]
name = "end"
kind = "button"

[[actions]]
name = "2Fast"
kind = "button"

[[actions]]
name = "Walk"
kind = "axis"
left = ["A"]
sticks = ["Pad LeftStick", "Pad Nose"]
"#;
    let file = read(text).unwrap();
    let actions = actions_from(file.actions.as_deref());
    let names: Vec<&String> = actions.0.keys().collect();
    assert_eq!(names, ["Jump", "Walk"]);
    assert_eq!(
        actions.0["Jump"],
        game::input::Action::Button(vec!["Space".into(), "Pad A".into()])
    );
    let game::input::Action::Axis { left, sticks, .. } = &actions.0["Walk"] else {
        panic!("Walk is an axis");
    };
    assert_eq!(
        (left.as_slice(), sticks.as_slice()),
        (&["A".to_string()][..], &["Pad LeftStick".to_string()][..])
    );
    assert!(read("name = \"M\"\n[[actions]]\nname = \"X\"\nkind = \"wheel\"\n").is_err());
}

#[test]
fn the_game_s_seed_and_steepest_slope_are_kept_and_left_out_when_as_made() {
    let folder = Folder::new("rules");
    let mut made = create(&folder.0, "Farm").unwrap();
    assert_eq!(made.file.game.rules(), PlayRules::default());
    let text = std::fs::read_to_string(made.root.join("Farm.cge")).unwrap_or_default();
    // A new project takes a new seed each Play, and says so; the seed
    // and slope as made are left out.
    assert!(made.file.game.rules().new_seed_each_play);
    assert!(text.contains("new_seed_each_play = true"), "{text}");
    assert!(
        !text.contains("\nseed") && !text.contains("steepest"),
        "{text}"
    );
    // A file from before, saying nothing, keeps the same seed each Play.
    let before = read(
        "name = \"A\"\n[game]\nresolution = [320, 180]\nper_unit = 16.0\nscaling = \"smooth\"",
    )
    .unwrap();
    assert!(!before.game.rules().new_seed_each_play);
    let rules = PlayRules {
        seed: 42,
        new_seed_each_play: true,
        steepest_slope: 35.0,
        gravity: [0.0, -20.0],
        full_movement: true,
    };
    made.file.game = made.file.game.with_rules(rules);
    made.save().unwrap();
    assert_eq!(open(&made.root).unwrap().file.game.rules(), rules);
    let steep = read(
        "name = \"A\"\n[game]\nresolution = [320, 180]\nper_unit = 16.0\nscaling = \"smooth\"\nsteepest_slope = 200.0",
    )
    .unwrap();
    assert_eq!(
        steep.game.rules().steepest_slope,
        game::moving::STEEPEST_RANGE.1
    );
}

#[test]
fn layer_names_are_kept_trimmed_and_unnamed_ones_at_the_end_left_out() {
    let folder = Folder::new("layers");
    let mut made = create(&folder.0, "Farm").unwrap();
    assert!(!write(&made.file).contains("layers"));
    made.file.layers = vec![
        " Ground ".into(),
        String::new(),
        "Enemies".into(),
        String::new(),
        "  ".into(),
    ];
    made.save().unwrap();
    let back = open(&made.root).unwrap().file.layers;
    assert_eq!(back, ["Ground", "", "Enemies"]);
}

#[test]
fn speakers_are_kept_in_the_project_file() {
    let mut file = read("format = 1\nname = \"Meadow\"\n").unwrap();
    file.speakers = vec![
        game::conversations::Speaker {
            name: "Mira".into(),
            portrait: "faces/mira.png".into(),
        },
        game::conversations::Speaker {
            name: "Tom".into(),
            portrait: String::new(),
        },
    ];
    let text = write(&file);
    assert!(text.contains("[[speaker]]"), "{text}");
    assert_eq!(read(&text).unwrap().speakers, file.speakers);
}

#[test]
fn the_new_game_settings_are_kept_and_left_out_while_as_a_new_project_has_them() {
    let plain = write(&ProjectFile {
        format: FORMAT,
        name: "Meadow".into(),
        version: "0.1.0".into(),
        main: "main.clevel".into(),
        in_3d: false,
        game: Game::default(),
        tags: Vec::new(),
        layers: Vec::new(),
        draw_layers: Vec::new(),
        default_draw_layer: None,
        actions: None,
        languages: Vec::new(),
        palettes: Vec::new(),
        materials: Vec::new(),
        speakers: Vec::new(),
        debug: Debugging::default(),
        sound: GameSound::default(),
        graphics: Default::default(),
        exports: Vec::new(),
        about: Default::default(),
        saving: Default::default(),
        logs: Default::default(),
        window: Default::default(),
        gamepad: Default::default(),
        mouse: Default::default(),
        grid: ViewGrid::default(),
    });
    for word in [
        "version",
        "full_screen",
        "window_times",
        "resizable",
        "vsync",
        "dead_zone",
        "pause_when_away",
    ] {
        assert!(!plain.contains(word), "{word} left out: {plain}");
    }
    let mut file = read(&plain).unwrap();
    file.version = "1.2.0".into();
    file.window.starts = crate::window_settings::Starts::FullScreen;
    file.game.window_times = 2;
    file.game.resizable = false;
    file.window.away = crate::window_settings::Away::Pauses;
    file.game.most_caught_up = 9;
    file.graphics.vsync = crate::graphics::Vsync::Off;
    file.game.dead_zone = 0.3;
    file.debug.colliders = true;
    file.debug.pause_on_mistake = true;
    let again = read(&write(&file)).unwrap();
    assert_eq!(again, file);
}

#[test]
fn what_was_said_before_these_settings_had_their_own_place_still_holds() {
    let old = "format = 1\nname = \"Farm\"\n[game]\nresolution = [320, 180]\nper_unit = 16.0\nscaling = \"pixel-perfect\"\nvsync = false\nfull_screen = true\npause_when_away = true\n";
    let file = read(old).unwrap();
    assert_eq!(file.graphics.vsync, crate::graphics::Vsync::Off);
    use crate::window_settings::{Away, Starts};
    assert_eq!(file.window.starts, Starts::FullScreen);
    assert_eq!(file.window.away, Away::Pauses);
    let written = write(&file);
    assert_eq!(written.matches("vsync").count(), 1, "{written}");
    assert!(!written.contains("pause_when_away"), "{written}");
    assert_eq!(read(&written).unwrap(), file);
}

#[test]
fn the_picture_s_settings_change_without_losing_the_rest() {
    let mut game = Game {
        resizable: false,
        dead_zone: 0.4,
        ..Game::default()
    };
    let pixels = render::PixelSettings {
        resolution: [640, 360],
        ..render::PixelSettings::default()
    };
    game = game.with_pixels(&pixels);
    assert_eq!(game.resolution, [640, 360]);
    assert!(!game.resizable);
    assert_eq!(game.stick_dead_zone(), 0.4);
}

#[test]
fn recent_projects_are_read_from_the_launcher_s_kept_settings() {
    let recent = Recent {
        projects: vec![PathBuf::from("/games/Farm"), PathBuf::from("/games/Arena")],
    };
    let mut kept = std::collections::HashMap::new();
    kept.insert(RECENT_KEY.to_string(), ron::to_string(&recent).unwrap());
    kept.insert("other".to_string(), "true".to_string());
    let text = ron::to_string(&kept).unwrap();
    assert_eq!(recent_in(&text), recent.projects);
    assert!(recent_in("not ron at all").is_empty());
    assert!(recent_in("{}").is_empty());
}

#[test]
fn draw_layers_are_kept_and_left_out_while_they_are_the_ready_made_ones() {
    let folder = Folder::new("draw-layers");
    let made = create(&folder.0, "Farm").unwrap();
    let mut file = made.file.clone();
    assert_eq!(file.drawing(), game::drawing::Drawing::default());
    assert!(!write(&file).contains("draw_layer"));
    let mut drawing = file.drawing();
    drawing
        .layers
        .insert(1, game::drawing::DrawLayer::new("Floor", false));
    drawing.default = 2;
    file.set_drawing(&drawing);
    let text = write(&file);
    assert!(
        text.contains("[[draw_layer]]") && text.contains("default_draw_layer = \"Default\""),
        "{text}"
    );
    let back = read(&text).unwrap();
    assert_eq!(back.drawing(), drawing);
    // The default named but gone: the one called Default, or the first.
    file.default_draw_layer = Some("Gone".into());
    assert_eq!(file.drawing().default, 2);
    file.set_drawing(&game::drawing::Drawing::default());
    assert!(file.draw_layers.is_empty() && file.default_draw_layer.is_none());
}

#[test]
fn the_view_s_grid_is_kept_in_the_project_file_and_left_out_when_as_new() {
    let mut file = read("name = \"Meadow\"\n").unwrap();
    let plain = write(&file);
    assert!(!plain.contains("[grid]"), "{plain}");
    file.grid.cell = 32;
    file.grid.snap = SnapTo::Grid;
    let text = write(&file);
    assert!(text.contains("[grid]"), "{text}");
    let back = read(&text).unwrap();
    assert_eq!(back.grid.cell, 32);
    assert_eq!(back.grid.snap, SnapTo::Grid);
    assert_eq!(back.grid.strong_every, 4);
}

#[test]
fn screens_of_other_shapes_are_kept_bars_and_a_filled_editor_when_not_written() {
    let older = read(
        "name = \"A\"\n[game]\nresolution = [320, 180]\nper_unit = 16.0\nscaling = \"smooth\"",
    )
    .unwrap();
    assert_eq!(older.game.pixels().shapes, render::Shapes::Bars);
    assert!(older.game.fill_editor_view);
    let folder = Folder::new("shapes");
    let mut made = create(&folder.0, "Farm").unwrap();
    for shapes in [
        render::Shapes::Bars,
        render::Shapes::ShowMore,
        render::Shapes::Crop,
        render::Shapes::Stretch,
    ] {
        let mut pixels = made.file.game.pixels();
        pixels.shapes = shapes;
        made.file.game = made.file.game.with_pixels(&pixels);
        made.file.game.fill_editor_view = shapes != render::Shapes::Stretch;
        made.save().unwrap();
        let back = open(&made.root).unwrap().file.game;
        assert_eq!(back.pixels().shapes, shapes);
        assert_eq!(back.fill_editor_view, shapes != render::Shapes::Stretch);
    }
    let wrong = read(
        "name = \"A\"\n[game]\nresolution = [320, 180]\nper_unit = 16.0\nscaling = \"smooth\"\nshapes = \"wobble\"",
    );
    assert!(wrong.is_err(), "an unknown way is a mistake, not a guess");
}

#[test]
fn a_3d_project_starts_with_something_to_see_and_stays_3d() {
    let inside = std::env::temp_dir().join(format!("project-3d-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&inside);
    std::fs::create_dir_all(&inside).unwrap();
    let made = create_in(&inside, "Lowfield", true).unwrap();
    let opened = open(&made.root).unwrap();
    assert!(opened.file.in_3d);
    let level = crate::level_file::read(&opened.main_level()).unwrap();
    let names: Vec<_> = level.iter().map(|(_, e)| e.name.clone()).collect();
    assert_eq!(names, ["Sun", "Floor", "Camera"]);
    let flat = create_in(&inside, "Yard", false).unwrap();
    assert!(!open(&flat.root).unwrap().file.in_3d);
    let text = std::fs::read_to_string(flat.root.join(&flat.file_name)).unwrap();
    assert!(!text.contains("in_3d"), "a 2D one is written as ever");
    let _ = std::fs::remove_dir_all(&inside);
}
