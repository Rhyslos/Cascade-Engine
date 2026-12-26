use super::*;
use crate::editor::doc_tabs::Front;

#[test]
fn at_one_times_and_closer_the_view_is_the_game_s_own_pixels() {
    for zoom in [1.0, 2.0, 8.0] {
        assert_eq!(detail(zoom, 3.0, false), 1);
    }
}

#[test]
fn zoomed_out_the_view_is_drawn_as_fine_as_the_screen_shows_it() {
    assert_eq!(detail(0.5, 3.0, false), 3);
    assert_eq!(detail(0.25, 2.4, false), 2);
    // A window showing the game smaller than its pixels has nothing finer.
    assert_eq!(detail(0.5, 0.7, false), 1);
    // Never more than 8 times, however big the screen.
    assert_eq!(detail(0.25, 40.0, false), 8);
    assert_eq!(detail(f32::NAN, 3.0, false), 1);
    assert_eq!(detail(0.5, f32::INFINITY, false), 1);
}

#[test]
fn a_game_zoomed_by_part_of_a_time_is_drawn_finer_and_by_whole_times_in_its_own_pixels() {
    assert_eq!(detail(1.5, 3.0, true), 3);
    assert_eq!(detail(2.0, 3.0, true), 1);
    assert_eq!(detail(1.0, 3.0, true), 1);
}

#[test]
fn the_game_hears_a_quick_click_where_it_was_made_and_never_one_outside_its_picture() {
    use crate::ui::test_window::Window;
    let mut editor = Editor::headless();
    editor.world = game::world::World::default();
    editor.play();
    editor.in_front = Front::Game;
    let picture = egui::Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(320.0, 180.0));
    let view = View {
        picture,
        scale: egui::vec2(1.0, 1.0),
        camera: render::Camera::default(),
        size: [320, 180],
    };
    editor.game_seen = Some((picture, view.clone()));
    let mut window = Window::new();
    let button = |pos: egui::Pos2, pressed: bool| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    // The mouse flicks to a new place and clicks there in one moment.
    let there = egui::pos2(300.0, 150.0);
    window.frame(
        vec![
            egui::Event::PointerMoved(egui::pos2(120.0, 260.0)),
            egui::Event::PointerMoved(there),
            button(there, true),
        ],
        |ui| editor.feed(ui),
    );
    let none = game::input::Actions::default();
    let frame = editor.devices.sample(&none);
    assert!(!frame.button.pressed, "not till it's known what it's on");
    editor.devices.set_on_screen(None);
    window.frame(
        vec![
            egui::Event::PointerMoved(egui::pos2(310.0, 170.0)),
            button(there, false),
        ],
        |ui| editor.feed(ui),
    );
    let frame = editor.devices.sample(&none);
    assert!(frame.button.pressed && frame.button.released);
    assert_eq!(
        frame.pointer,
        Some(view.world_at(there)),
        "where it was made"
    );
    // A click on Stop, outside the game's picture, never reaches it.
    let stop = egui::pos2(900.0, 20.0);
    window.frame(
        vec![egui::Event::PointerMoved(stop), button(stop, true)],
        |ui| editor.feed(ui),
    );
    let frame = editor.devices.sample(&game::input::Actions::default());
    assert!(!frame.button.pressed && !frame.button.held);
    assert_eq!(
        frame.pointer,
        Some(view.world_at(there)),
        "it stays where it was"
    );
}

#[test]
fn typing_in_a_field_never_reaches_the_game() {
    use crate::ui::test_window::Window;
    let mut editor = Editor::headless();
    editor.world = game::world::World::default();
    editor.play();
    editor.in_front = Front::Game;
    let mut window = Window::new();
    let space = |pressed| egui::Event::Key {
        key: egui::Key::Space,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    // A field (the Console's command line) has the keys.
    let mut typed = String::new();
    window.frame(vec![], |ui| {
        let field = crate::ui::fields::text_box(ui, "Command", &mut typed, "", 100.0);
        field.request_focus();
    });
    window.frame(vec![space(true)], |ui| {
        crate::ui::fields::text_box(ui, "Command", &mut typed, "", 100.0);
        editor.feed(ui);
    });
    let frame = editor.devices.sample(&game::input::Actions::default());
    assert!(!frame.get("Jump").held, "the game didn't hear it");
}

#[test]
fn a_stretched_view_finds_the_world_where_it_draws_it() {
    let view = View {
        picture: egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(640.0, 180.0)),
        scale: egui::vec2(2.0, 1.0),
        camera: render::Camera::default(),
        size: [320, 180],
    };
    for at in [
        egui::pos2(10.0, 10.0),
        egui::pos2(320.0, 90.0),
        egui::pos2(630.0, 170.0),
    ] {
        let back = view.screen_of(view.world_at(at));
        assert!((back - at).length() < 0.01, "{at:?} came back as {back:?}");
    }
}
