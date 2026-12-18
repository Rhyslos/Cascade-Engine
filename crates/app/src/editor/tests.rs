use super::viewport::game_time;
use super::*;

#[test]
fn game_time_reads_as_minutes_seconds_and_tenths() {
    assert_eq!(game_time(0.0), "0:00.0");
    assert_eq!(game_time(65.34), "1:05.3");
    assert_eq!(game_time(-3.0), "0:00.0");
}

#[test]
fn a_ribbon_hint_names_the_step_and_its_key() {
    assert_eq!(
        hint("Undo", Some("Add a slime"), "Ctrl + Z"),
        "Undo: Add a slime (Ctrl + Z)"
    );
    assert_eq!(hint("Redo", None, "Ctrl + Y"), "Nothing to redo (Ctrl + Y)");
}

#[test]
fn framing_centres_on_what_s_picked_at_the_closest_step_that_shows_it_all() {
    // One slime, a unit square: 0.6 of 180 pixels is 108, so 6× (96
    // pixels) is the closest step that fits; 8× (128) is too close.
    let slime = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    assert_eq!(framing(&slime, 16.0, [320, 180]), Some(([0.5, 0.5], 6.0)));
    // A crowd 18 units across needs the view's 1× or less.
    let crowd = [[-9.0, -5.0], [9.0, 5.0]];
    assert_eq!(framing(&crowd, 16.0, [320, 180]), Some(([0.0, 0.0], 0.5)));
    // Farther than the farthest step still frames, at that step.
    let far = [[-500.0, 0.0], [500.0, 0.0]];
    assert_eq!(framing(&far, 16.0, [320, 180]).unwrap().1, render::ZOOMS[0]);
    // A single point (something without a look) is framed closest.
    assert_eq!(
        framing(&[[2.0, 3.0]], 16.0, [320, 180]),
        Some(([2.0, 3.0], 8.0))
    );
    assert_eq!(framing(&[], 16.0, [320, 180]), None);
}

#[test]
fn a_new_entity_takes_the_first_name_free() {
    let mut world = World::default();
    assert_eq!(free_name(&world, "Entity"), "Entity");
    world.spawn("Entity", Transform::default());
    world.spawn("Entity 2", Transform::default());
    assert_eq!(free_name(&world, "Entity"), "Entity 3");
    assert_eq!(free_name(&world, "Sprite"), "Sprite");
}

#[test]
fn an_entity_file_holds_one_entity_at_the_top_and_says_how_to_fix_more() {
    let mut world = game::World::default();
    assert!(not_one_entity(&world).unwrap().contains("Create › Entity"));
    let slime = world.spawn("Slime", game::world::Transform::at([2.0, 1.0]));
    assert_eq!(not_one_entity(&world), None);
    let hat = world.spawn("Hat", game::world::Transform::at([2.5, 2.0]));
    let said = not_one_entity(&world).unwrap();
    assert!(
        said.contains("has 2") && said.contains("drag Hat under Slime"),
        "{said}"
    );
    // Made at the top, it goes under the one entity, where it stood.
    under_the_top(&mut world, hat);
    assert_eq!(world.get(hat).unwrap().parent(), Some(slime));
    assert_eq!(world.world_transform(hat).unwrap().position, [2.5, 2.0]);
    assert_eq!(not_one_entity(&world), None);
}

#[test]
fn picking_something_else_lets_go_of_a_field_held_from_before() {
    let ctx = egui::Context::default();
    let mut editor = Editor::headless();
    let a = editor.world.spawn("A", game::world::Transform::default());
    let b = editor.world.spawn("B", game::world::Transform::default());
    let field = egui::Id::new("position across");
    editor.selection.only(a);
    editor.drop_focus_on_change(&ctx);
    ctx.memory_mut(|m| m.request_focus(field));
    editor.drop_focus_on_change(&ctx);
    assert_eq!(
        ctx.memory(|m| m.focused()),
        Some(field),
        "nothing changed yet"
    );
    // Another entity picked: the field held from before lets go.
    editor.selection.only(b);
    editor.drop_focus_on_change(&ctx);
    assert_eq!(ctx.memory(|m| m.focused()), None);
    // A field that took the keyboard as the pick changed (a rename from a
    // menu) keeps it.
    let rename = egui::Id::new("rename");
    editor.selection.only(a);
    ctx.memory_mut(|m| m.request_focus(rename));
    editor.drop_focus_on_change(&ctx);
    assert_eq!(ctx.memory(|m| m.focused()), Some(rename));
}

#[test]
fn a_level_of_a_project_saves_itself_once_a_change_settles() {
    let folder = std::env::temp_dir().join(format!("cas-save-settled-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
    editor.world = World::default();
    let path = folder.join("meadow.vlevel");
    editor.path = Some(path.clone());
    editor.world.spawn("Slime", Transform::default());
    editor.commit("Add Slime");
    editor.message = Some("Add Slime".to_string());
    let ctx = egui::Context::default();
    editor.save_when_settled(&ctx);
    assert!(path.exists(), "saved by itself");
    assert!(editor.history.is_saved());
    assert_eq!(
        editor.message.as_deref(),
        Some("Add Slime"),
        "the step's words stay"
    );
    // An entity file that can't be saved says why once, and waits for the
    // next change.
    let entity = folder.join("pair.entity");
    editor.path = Some(entity.clone());
    editor.world.spawn("Hat", Transform::default());
    editor.commit("Add Hat");
    editor.save_when_settled(&ctx);
    assert!(!entity.exists());
    let said = editor.message.clone();
    editor.message = None;
    editor.save_when_settled(&ctx);
    assert_eq!(editor.message, None, "not tried again: {said:?}");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn f_on_a_tile_map_frames_its_painted_cells_not_where_it_stands() {
    let mut editor = Editor::headless();
    editor.world = World::default();
    let mut map = game::tiles::TileMap::new("0123456789abcdef", [16, 16]);
    // Painted far to the right of where the map stands.
    for x in 40..44 {
        map.set((x, 0), Some("Grass"));
    }
    let id = editor.world.spawn("Ground", Transform::default());
    editor.world.get_mut(id).unwrap().tiles = Some(Box::new(map));
    editor.selection.only(id);
    editor.camera.centre = [0.0, 0.0];
    editor.carry_out(Command::Frame);
    let per_unit = editor.pixels.per_unit;
    let middle = 42.0 * 16.0 / per_unit;
    assert!(
        (editor.camera.centre[0] - middle).abs() < 16.0 / per_unit,
        "{:?}",
        editor.camera.centre
    );
}

#[test]
fn an_entity_made_from_create_waits_for_its_name_in_the_level_list() {
    let mut editor = Editor::headless();
    editor.world = World::default();
    for command in [Command::AddEntity, Command::AddSprite, Command::AddCamera] {
        editor.carry_out(command);
        let made = editor.selection.ids()[0];
        assert_eq!(editor.level.renaming_now(), Some(made), "{command:?}");
    }
}
