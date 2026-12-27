use super::*;
use crate::editor::library_panel::Dragged;
use crate::library::Kind as File;
use game::in3d::In3d;
use game::solid3::{Body3, Collider3};

/// A box two wide, one high and one deep, its lowest side a unit up, on its own
/// materials.
const CRATE: &str = "mtllib crate.mtl
v -1 1 -0.5\nv 1 1 -0.5\nv 1 2 -0.5\nv -1 2 -0.5
v -1 1 0.5\nv 1 1 0.5\nv 1 2 0.5\nv -1 2 0.5
vt 0 0\nvt 1 0\nvt 1 1\nvt 0 1
usemtl Wood
f 4/4 3/3 2/2 1/1\nf 5/1 6/2 7/3 8/4\nf 1/1 2/2 6/3 5/4
f 4/1 8/2 7/3 3/4\nf 1/1 5/2 8/3 4/4\nf 2/1 3/2 7/3 6/4
";

/// A folder with the crate's files, as they'd come from elsewhere.
pub(crate) fn crate_files(folder: &Path) {
    std::fs::create_dir_all(folder.join("looks")).unwrap();
    std::fs::write(folder.join("crate.obj"), CRATE).unwrap();
    let wood = "newmtl Wood\nmap_Kd looks/wood.png\n";
    std::fs::write(folder.join("crate.mtl"), wood).unwrap();
    image::RgbaImage::from_pixel(4, 4, image::Rgba([180, 120, 60, 255]))
        .save(folder.join("looks/wood.png"))
        .unwrap();
}

/// A new 3D project, open, and a folder elsewhere with the crate in it.
fn project(name: &str) -> (Editor, PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("cas-models-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let root = crate::project::create_in(&base, "Yard", true).unwrap().root;
    let outside = base.join("outside");
    crate_files(&outside);
    let mut editor = Editor::headless();
    editor.open_project(&root).unwrap();
    (editor, root, outside)
}

/// Puts the model at `path` in the Library in the level, at `at`.
fn place(editor: &mut Editor, path: &str, at: game::in3d::V3) -> game::world::EntityId {
    let entry = editor.library.as_ref().unwrap().at(path).unwrap().clone();
    let dragged = Dragged {
        id: entry.id,
        name: entry.stem().to_string(),
        kind: entry.kind,
        path: entry.path,
    };
    editor.place_model(&dragged, at);
    editor.selection.ids()[0]
}

/// Goes on until nothing's being read.
fn read_all(editor: &mut Editor) {
    let ctx = egui::Context::default();
    for _ in 0..500 {
        editor.keep_models(&ctx);
        if editor.models.busy == 0 {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("it's still being read");
}

#[test]
fn a_model_comes_in_with_what_it_needs_in_a_folder_of_its_own() {
    let (mut editor, root, outside) = project("brings");
    std::fs::create_dir(root.join("Models")).unwrap();
    editor.library.as_mut().unwrap().rescan();
    let all = ["crate.obj", "crate.mtl", "looks/wood.png"].map(|n| outside.join(n));
    editor.import_files(&all, None);
    for file in ["crate.obj", "crate.mtl", "looks/wood.png"] {
        assert!(root.join("Models/crate").join(file).is_file(), "{file}");
    }
    assert!(!root.join("wood.png").exists(), "not by itself too");
    assert_eq!(
        editor.message.as_deref(),
        Some("Brought in Models/crate/crate.obj")
    );
    let library = editor.library.as_ref().unwrap();
    let entry = library.at("Models/crate/crate.obj").unwrap();
    assert!(entry.kind == File::Model && entry.id.is_some());
    // Again, without its picture: into another folder, and said.
    std::fs::remove_file(outside.join("looks/wood.png")).unwrap();
    editor.import_files(&all[..1], None);
    assert!(root.join("Models/crate 2/crate.obj").is_file());
    let said = editor.message.clone().unwrap();
    assert!(said.contains("crate.obj needs looks/wood.png"), "{said}");
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn a_model_put_in_the_level_stands_on_its_place_is_met_and_is_a_step_to_undo() {
    let (mut editor, root, outside) = project("stands");
    editor.import_files(&[outside.join("crate.obj")], None);
    let id = place(&mut editor, "crate/crate.obj", [4.0, 0.0, 0.0]);
    assert!(editor.world.shell(id).is_none(), "it isn't read yet");
    read_all(&mut editor);
    let about = editor.models.about(&file_of(&editor, id)).unwrap();
    assert_eq!((about.triangles, about.measures), (12, [2.0, 1.0, 1.0]));
    assert!(about.missing.is_empty(), "{:?}", about.missing);
    // Known now, its lowest corner is at the place.
    let next = place(&mut editor, "crate/crate.obj", [8.0, 0.0, 0.0]);
    let [low, high] = editor.world.box3(next).unwrap();
    assert_eq!((low, high), ([7.0, 0.0, -0.5], [9.0, 1.0, 0.5]));
    assert_eq!(editor.world.get(next).unwrap().name, "crate 2");
    let met = editor.world.met3([8.0, 0.5, -9.0], [0.0, 0.0, 1.0], None);
    let met = met.unwrap();
    assert!(met.id == next && (met.far - 8.5).abs() < 1.0e-4 && met.out[2] < -0.99);
    editor.carry_out(crate::editor::commands::Command::Undo);
    assert!(editor.world.get(next).is_none());
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

fn file_of(editor: &Editor, id: game::world::EntityId) -> String {
    let model = editor.world.in3d(id).unwrap().model.as_ref().unwrap();
    model.file.clone()
}

#[test]
fn a_changed_model_is_read_again_and_a_damaged_one_is_a_problem() {
    let (mut editor, root, outside) = project("changes");
    editor.import_files(&[outside.join("crate.obj")], None);
    let id = place(&mut editor, "crate/crate.obj", [0.0; 3]);
    read_all(&mut editor);
    let high = |editor: &Editor| editor.world.box3(id).unwrap()[1][1];
    assert_eq!(high(&editor), 2.0);
    let there = root.join("crate/crate.obj");
    let mut change = |text: &str| {
        std::fs::write(&there, text).unwrap();
        editor.library.as_mut().unwrap().rescan();
        read_all(&mut editor);
        let words: Vec<String> = editor
            .model_problems()
            .into_iter()
            .map(|p| p.words)
            .collect();
        (
            editor.world.shell(id).map(|s| s.shell().bounds()[1][1]),
            words,
        )
    };
    let (top, words) = change(&CRATE.replace(" 2 ", " 30 "));
    assert_eq!((top, words.len()), (Some(30.0), 0));
    let (top, words) = change("nothing here");
    assert!(top.is_none() && words.len() == 1, "{words:?}");
    assert!(
        words[0].starts_with("crate.obj can't be shown."),
        "{words:?}"
    );
    assert_eq!(change(CRATE).0, Some(2.0), "and it's back");
    // What it needs is part of it.
    std::fs::remove_file(root.join("crate/looks/wood.png")).unwrap();
    editor.library.as_mut().unwrap().rescan();
    read_all(&mut editor);
    let problems = editor.model_problems();
    assert!(problems[0].words.contains("looks/wood.png"), "{problems:?}");
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn a_game_waits_for_its_models_and_they_are_solid_from_the_start() {
    let (mut editor, root, outside) = project("plays");
    editor.import_files(&[outside.join("crate.obj")], None);
    let id = place(&mut editor, "crate/crate.obj", [0.0, 3.0, 0.0]);
    let is = editor.world.get_mut(id).unwrap().in3d.as_mut().unwrap();
    is.collider = Some(Collider3::default());
    is.body = Some(Body3::default());
    editor.commit("Make it fall");
    editor.play();
    assert!(editor.world.shell(id).is_some(), "read as it began");
    for tick in 1..=180 {
        assert!(editor.run_tick(tick));
    }
    let [low, _] = editor.world.box3(id).unwrap();
    assert!(low[1].abs() < 0.02, "it lies on the floor: {low:?}");
    editor.stop();
    assert_eq!(editor.world.in3d(id).unwrap().position[1], 3.0);
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn a_models_file_is_kept_in_the_level_and_carried_to_all_that_are_picked() {
    let model = |file: &str, no_shadow| In3d {
        model: Some(game::in3d::Model3 {
            file: file.into(),
            no_shadow,
            ..Default::default()
        }),
        ..In3d::default()
    };
    let (before, after) = (model("a", false), model("a", true));
    let own = model("b", false);
    let now = crate::editor::cards3d::carried3(&own, &before, &after, false);
    assert_eq!(now, model("b", true));
    let mut world = World::default();
    let id = world.spawn("Crate", game::world::Transform::default());
    world.get_mut(id).unwrap().in3d = Some(Box::new(now.clone()));
    let text = game::level::write(&world);
    let again = game::level::read(&text).unwrap();
    let (_, entity) = again.iter().next().unwrap();
    assert_eq!(entity.in3d.as_deref(), Some(&now));
}

#[test]
fn a_model_that_stands_still_is_solid_as_it_looks() {
    let (mut editor, root, outside) = project("solid");
    // A ramp: two units up over four, and what's under it.
    let ramp = "v -2 0 -2\nv 2 0 -2\nv 2 0 2\nv -2 0 2\nv 2 2 -2\nv 2 2 2
f 1 4 6 5\nf 1 5 2\nf 4 3 6\nf 2 5 6 3\nf 1 2 3 4\n";
    std::fs::write(outside.join("ramp.obj"), ramp).unwrap();
    editor.import_files(&[outside.join("ramp.obj")], None);
    let id = place(&mut editor, "ramp.obj", [0.0; 3]);
    let is = editor.world.get_mut(id).unwrap().in3d.as_mut().unwrap();
    is.collider = Some(Collider3 {
        grip: 3.0,
        ..Collider3::default()
    });
    let crate_ = editor
        .world
        .spawn("Crate", game::world::Transform::default());
    editor.world.get_mut(crate_).unwrap().in3d = Some(Box::new(In3d {
        shape: Some(game::in3d::Shape3 {
            size: [0.6; 3],
            ..Default::default()
        }),
        collider: Some(Collider3 {
            grip: 3.0,
            ..Collider3::default()
        }),
        body: Some(Body3::default()),
        ..In3d::at([0.0, 1.17, 0.0])
    }));
    editor.play();
    for tick in 1..=240 {
        assert!(editor.run_tick(tick));
    }
    let place = editor.world.place3(crate_).unwrap();
    // It lies on the slope, half way up, leaning as it does.
    assert!((0.7..1.2).contains(&place.at[1]), "{:?}", place.at);
    let lean = place.turn.0[1][1];
    assert!((lean - 0.894).abs() < 0.02, "{lean}");
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn a_model_that_falls_does_so_as_whats_wrapped_round_it() {
    let (mut editor, root, outside) = project("falls");
    // A wedge standing on its broad side, its sharp edge up: as the box round it
    // it would stand on its edge too.
    let wedge = "v -1 0 -1\nv 1 0 -1\nv 1 0 1\nv -1 0 1\nv -1 1 0\nv 1 1 0
f 1 2 3 4\nf 1 5 6 2\nf 4 3 6 5\nf 1 4 5\nf 2 6 3\n";
    std::fs::write(outside.join("wedge.obj"), wedge).unwrap();
    editor.import_files(&[outside.join("wedge.obj")], None);
    let id = place(&mut editor, "wedge.obj", [0.0; 3]);
    let is = editor.world.get_mut(id).unwrap().in3d.as_mut().unwrap();
    is.collider = Some(Collider3::default());
    is.body = Some(Body3::default());
    // Upside down, and a hair off.
    (is.position, is.turn, is.size) = ([0.0, 0.8, 0.0], [176.0, 0.0, 0.0], 0.5);
    editor.play();
    let room = editor.world.shell(id).unwrap().cut(1).room();
    assert!((room - 2.0).abs() < 0.01, "half the box round it: {room}");
    for tick in 1..=300 {
        assert!(editor.run_tick(tick));
    }
    let up = editor.world.place3(id).unwrap().turn.0[1][1];
    assert!(up > -0.9, "it fell off its edge: {up}");
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

/// An open box, a unit each way with sides a tenth thick, as an obj file.
fn open_box() -> String {
    let mut text = String::new();
    let mut count = 0;
    for (low, high) in [
        ([-0.5, 0.0, -0.5], [0.5, 0.1, 0.5]),
        ([-0.5, 0.1, -0.5], [-0.4, 1.0, 0.5]),
        ([0.4, 0.1, -0.5], [0.5, 1.0, 0.5]),
        ([-0.4, 0.1, -0.5], [0.4, 1.0, -0.4]),
        ([-0.4, 0.1, 0.4], [0.4, 1.0, 0.5]),
    ] {
        for n in 0..8 {
            let at = |axis: usize| [low[axis], high[axis]][(n >> axis) & 1];
            text += &format!("v {} {} {}\n", at(0), at(1), at(2));
        }
        for side in [
            [1, 3, 4, 2],
            [5, 6, 8, 7],
            [1, 2, 6, 5],
            [3, 7, 8, 4],
            [1, 5, 7, 3],
            [2, 4, 8, 6],
        ] {
            let [a, b, c, d] = side.map(|n| n + count);
            text += &format!("f {a} {b} {c} {d}\n");
        }
        count += 8;
    }
    text
}

#[test]
fn a_model_in_pieces_falls_with_what_lies_in_it_and_a_wrapped_one_holds_it_up() {
    let (mut editor, root, outside) = project("pieces");
    std::fs::write(outside.join("crate.obj"), open_box()).unwrap();
    editor.import_files(&[outside.join("crate.obj")], None);
    let floor = editor
        .world
        .spawn("Floor", game::world::Transform::default());
    editor.world.get_mut(floor).unwrap().in3d = Some(Box::new(In3d {
        shape: Some(game::in3d::Shape3 {
            size: [20.0, 1.0, 20.0],
            ..Default::default()
        }),
        collider: Some(Collider3::default()),
        ..In3d::at([0.0, -1.0, 0.0])
    }));
    let mut put = |x: f32, pieces: u8| {
        let id = place(&mut editor, "crate.obj", [x, 0.5, 0.0]);
        let is = editor.world.get_mut(id).unwrap().in3d.as_mut().unwrap();
        is.collider = Some(Collider3 {
            pieces: Some(pieces),
            ..Collider3::default()
        });
        is.body = Some(Body3::default());
        let ball = editor
            .world
            .spawn("Ball", game::world::Transform::default());
        editor.world.get_mut(ball).unwrap().in3d = Some(Box::new(In3d {
            shape: Some(game::in3d::Shape3 {
                is: game::in3d::Is3::Ball,
                size: [0.5; 3],
                ..Default::default()
            }),
            collider: Some(Collider3::default()),
            body: Some(Body3::default()),
            ..In3d::at([x, 1.8, 0.0])
        }));
        (id, ball)
    };
    let (cut, inside) = put(0.0, 16);
    let (whole, on_top) = put(4.0, 0);
    read_all(&mut editor);
    let room = |id| {
        let most = editor.world.cut_into3(id).unwrap();
        editor.world.shell(id).unwrap().cut(most).room()
    };
    assert!((room(cut) - 0.424).abs() < 0.04, "{}", room(cut));
    assert!((room(whole) - 1.0).abs() < 0.01, "{}", room(whole));
    editor.play();
    let up = |editor: &Editor, id| editor.world.place3(id).unwrap().at[1];
    for tick in 1..=30 {
        assert!(editor.run_tick(tick));
    }
    let over = up(&editor, on_top) - up(&editor, whole);
    assert!(over > 0.95, "it's on it: {over}");
    for tick in 31..=240 {
        assert!(editor.run_tick(tick));
    }
    let deep = up(&editor, inside) - up(&editor, cut);
    assert!((deep - 0.1).abs() < 0.03, "it lies in it: {deep}");
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}
