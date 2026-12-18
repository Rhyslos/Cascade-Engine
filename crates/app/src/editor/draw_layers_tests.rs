use super::*;
use game::world::{Look, Transform};

/// An editor with a new project of its own, in a folder removed after.
struct WithProject {
    editor: Editor,
    inside: std::path::PathBuf,
}

impl Drop for WithProject {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.inside);
    }
}

fn with_project(name: &str) -> WithProject {
    let inside = std::env::temp_dir().join(format!("cas-draw-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&inside);
    std::fs::create_dir_all(&inside).unwrap();
    let project = crate::project::create(&inside, "Game").unwrap();
    let mut editor = Editor::headless();
    editor.project = Some(project);
    editor.keep_drawing();
    WithProject { editor, inside }
}

fn drawn(world: &mut World, name: &str, layer: Option<&str>, order: i32) -> EntityId {
    let id = world.spawn(name, Transform::default());
    let entity = world.get_mut(id).unwrap();
    entity.look = Some(Look::new("pic"));
    if layer.is_some() || order != 0 {
        entity.draw = Some(Box::new(Draw {
            layer: layer.map(str::to_string),
            order,
            sort_point: 0.0,
        }));
    }
    id
}

fn order_of(editor: &Editor, id: EntityId) -> i32 {
    editor.world.draw_place(id).unwrap().order
}

#[test]
fn bring_to_front_and_send_to_back_go_past_the_others_on_the_layer() {
    let mut with = with_project("restack");
    let editor = &mut with.editor;
    let a = drawn(&mut editor.world, "A", Some("Background"), 3);
    drawn(&mut editor.world, "B", Some("Background"), -2);
    drawn(&mut editor.world, "Other", Some("Foreground"), 50);
    let c = drawn(&mut editor.world, "C", Some("Background"), 0);
    editor.selection.only(c);
    editor.restack(Restack::ToFront);
    assert_eq!(
        order_of(editor, c),
        4,
        "in front of A, not of Other's layer"
    );
    editor.restack(Restack::ToFront);
    assert_eq!(order_of(editor, c), 4);
    assert_eq!(
        editor.message.as_deref(),
        Some("Bring to front: it's there already")
    );
    editor.restack(Restack::ToBack);
    assert_eq!(order_of(editor, c), -3);
    editor.restack(Restack::Forward);
    assert_eq!(order_of(editor, c), -2);
    editor.selection.only(a);
    editor.restack(Restack::Backward);
    assert_eq!(order_of(editor, a), 2);
    assert_eq!(editor.history.next_undo(), Some("Send backward A"));
}

#[test]
fn back_to_no_order_takes_its_draw_settings_off() {
    let mut with = with_project("plain");
    let editor = &mut with.editor;
    let id = drawn(&mut editor.world, "Rock", None, 0);
    editor.selection.only(id);
    editor.restack(Restack::Forward);
    assert!(editor.world.get(id).unwrap().draw.is_some());
    editor.restack(Restack::Backward);
    assert!(editor.world.get(id).unwrap().draw.is_none());
}

#[test]
fn layers_are_added_renamed_moved_and_deleted_in_the_project_and_the_level() {
    let mut with = with_project("layers");
    let editor = &mut with.editor;
    let rug = drawn(&mut editor.world, "Rug", Some("Background"), 0);
    editor.add_draw_layer();
    let drawing = editor.project_drawing();
    assert_eq!(
        drawing.layers.last().unwrap().name,
        "Layer",
        "in front of the others"
    );
    assert_eq!(editor.world.drawing(), &drawing, "the level has it at once");
    // Renamed: the level's entities on it follow; a name Cas can't use or
    // one taken is refused.
    editor.rename_draw_layer("Background", "Floor");
    assert_eq!(
        editor
            .world
            .get(rug)
            .unwrap()
            .draw
            .as_deref()
            .unwrap()
            .layer
            .as_deref(),
        Some("Floor")
    );
    editor.rename_draw_layer("Floor", "Layer");
    assert!(editor.project_drawing().find("Floor").is_some());
    editor.rename_draw_layer("Floor", "two words");
    assert!(editor.project_drawing().find("Floor").is_some());
    // Moved: the default stays the same layer.
    editor.move_draw_layer(0, 2);
    let drawing = editor.project_drawing();
    assert_eq!(drawing.layers[2].name, "Floor");
    assert_eq!(drawing.default_name(), "Default");
    // Deleted: what was on it goes to the default layer.
    editor.delete_draw_layer("Floor");
    assert!(editor.world.get(rug).unwrap().draw.is_none());
    assert_eq!(editor.project_drawing().default_name(), "Default");
    // The project file keeps them.
    let root = editor.project.as_ref().unwrap().root.clone();
    let opened = crate::project::open(&root).unwrap();
    assert_eq!(opened.file.drawing(), editor.project_drawing());
}

#[test]
fn the_last_layer_isnt_deleted_and_deleting_the_default_picks_the_one_behind() {
    let mut with = with_project("last");
    let editor = &mut with.editor;
    editor.delete_draw_layer("Default");
    assert_eq!(editor.project_drawing().default_name(), "Background");
    editor.delete_draw_layer("Background");
    assert_eq!(editor.project_drawing().default_name(), "Foreground");
    editor.delete_draw_layer("Foreground");
    assert_eq!(editor.project_drawing().layers.len(), 1);
}

#[test]
fn a_layer_the_project_lacks_is_a_warning_on_its_entity() {
    let mut world = World::default();
    let lost = drawn(&mut world, "Lost", Some("Roofs"), 0);
    drawn(&mut world, "Fine", Some("Foreground"), 0);
    let found = draw_layer_problems(&world);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].cause, Cause::Entity(lost));
    assert!(found[0].words.contains("Roofs"), "{}", found[0].words);
}

#[test]
fn the_draw_order_card_puts_what_s_picked_on_a_layer_as_one_step() {
    use crate::ui::test_window::{Window, click};
    let mut world = World::default();
    let a = drawn(&mut world, "A", None, 0);
    let b = drawn(&mut world, "B", None, 0);
    let mut pending = super::super::properties::Pending::default();
    let mut window = Window::high(600.0);
    let mut kept = None;
    let mut draw = |ui: &mut Ui| {
        if let Some(step) = draw_card(ui, &mut world, &mut pending, &[a, b]) {
            kept = Some(step);
        }
    };
    window.frame(vec![], &mut draw);
    let field = window.find("Draw layer");
    assert!(field.is_positive());
    click(&mut window, field.center(), &mut draw);
    window.frame(vec![], &mut draw);
    // Its parent's or the default, then the layers front first: Background
    // is the fourth row.
    let row = eframe::egui::pos2(
        field.center().x,
        field.bottom() + size::MENU_PAD + size::MENU_ROW_H * 3.5,
    );
    click(&mut window, row, &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(
        kept.as_deref(),
        Some("Put 2 entities on the draw layer Background")
    );
    for id in [a, b] {
        assert_eq!(
            world
                .get(id)
                .unwrap()
                .draw
                .as_deref()
                .unwrap()
                .layer
                .as_deref(),
            Some("Background")
        );
    }
}

#[test]
fn fill_the_game_s_frame_centres_and_covers_it_on_the_back_layer() {
    let folder = std::env::temp_dir().join(format!("cas-fill-frame-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    image::RgbaImage::new(160, 160)
        .save(folder.join("sky.png"))
        .unwrap();
    let library = crate::library::Library::open(&folder);
    let key = library
        .at("sky.png")
        .unwrap()
        .id
        .clone()
        .unwrap()
        .as_str()
        .to_string();
    let mut editor = Editor::headless();
    editor.library = Some(library);
    editor.pixels.per_unit = 16.0;
    editor.pixels.resolution = [320, 180];
    editor.world = World::default();
    let camera = editor.world.spawn("Camera", Transform::at([4.0, 2.0]));
    editor.world.get_mut(camera).unwrap().camera = Some(Default::default());
    let sky = editor.world.spawn("Sky", Transform::at([-30.0, 9.0]));
    editor.world.get_mut(sky).unwrap().look = Some(Look::new(&key));
    editor.history = game::history::History::new(&editor.world);
    editor.fill_frame(sky);
    // The frame is 20 by 11.25 units; the 10-unit picture is doubled to
    // cover it, its feet half its height below the camera.
    let place = editor.world.local(sky).unwrap();
    assert_eq!(place.scale, 2.0);
    assert_eq!(place.position, [4.0, 2.0 - 10.0]);
    let draw = editor.world.get(sky).unwrap().draw.clone().unwrap();
    assert_eq!(draw.layer.as_deref(), Some("Background"));
    assert_eq!(
        editor.history.next_undo(),
        Some("Fill the game's frame with Sky")
    );
    let _ = std::fs::remove_dir_all(&folder);
}
