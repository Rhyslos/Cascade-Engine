use super::*;
use crate::editor::sounds::tests::{sounding, wav};
use crate::ui::test_window::{Window, click, press, release};
use game::world::Transform;

/// An editor with a new moment called `name` open on its page.
fn made(folder: &str, name: &str) -> (Editor, std::path::PathBuf) {
    let (mut editor, inside) = sounding(folder, &[("sounds/clang.wav", wav(0.1))]);
    editor.new_moment_file(name);
    (editor, inside)
}

/// Draws the page's middle in `window`, with `events`.
fn draw(editor: &mut Editor, window: &mut Window, events: Vec<egui::Event>) {
    window.frame(events, |ui| {
        let area = ui.max_rect();
        editor.moment_centre(ui, area, None);
    });
}

fn front(editor: &mut Editor) -> &mut OpenMoment {
    editor.moment_page.front_mut().unwrap()
}

/// Drags what's called `name` by `by` points across.
fn drag(editor: &mut Editor, window: &mut Window, name: &str, by: f32) {
    draw(editor, window, vec![]);
    let from = window.find(name).center();
    draw(editor, window, press(from));
    for n in 1..=10 {
        let to = from + vec2(by * n as f32 / 10.0, 0.0);
        draw(editor, window, vec![egui::Event::PointerMoved(to)]);
    }
    draw(editor, window, release(from + vec2(by, 0.0)));
}

#[test]
fn a_new_one_is_what_its_name_says_and_game_code_can_play_it() {
    let (mut editor, inside) = made("ready", "BigHit");
    assert_eq!(front(&mut editor).moment, Ready::BigHit.moment());
    editor.new_moment_file("Clash");
    assert_eq!(front(&mut editor).moment, Ready::Hit.moment());
    editor.moment_page.start = Some(Ready::Landing);
    editor.new_moment_file("Hit");
    assert_eq!(front(&mut editor).moment, Ready::Landing.moment(), "chosen");
    let library = editor.library.as_ref().unwrap();
    let names = crate::editor::code_cards::moment_files(library);
    assert_eq!(names.len(), 3);
    assert!(names.iter().any(|(n, _)| n == "BigHit"));
    let _ = std::fs::remove_dir_all(inside);
}

#[test]
fn a_part_dragged_starts_later_its_end_lasts_longer_and_each_is_one_step() {
    let (mut editor, inside) = made("drag", "Hit");
    let mut window = Window::high(700.0);
    let shake = |e: &mut Editor| {
        let part = &front(e).moment.parts[2];
        assert!(matches!(part.does, Does::Shake { .. }));
        (part.at, part.lasts)
    };
    let was = shake(&mut editor);
    drag(&mut editor, &mut window, "Shake 2", 60.0);
    let moved = shake(&mut editor);
    assert!(moved.0 > was.0 && moved.1 == was.1, "{was:?} {moved:?}");
    assert_eq!(front(&mut editor).picked, Some(2));
    drag(&mut editor, &mut window, "Shake 2's end", 60.0);
    let longer = shake(&mut editor);
    assert!(longer.1 > moved.1 && longer.0 == moved.0, "{longer:?}");
    draw(&mut editor, &mut window, vec![]);
    editor.step_moment(true);
    assert_eq!(shake(&mut editor), moved);
    editor.step_moment(true);
    assert_eq!(shake(&mut editor), was);
    editor.step_moment(false);
    assert_eq!(shake(&mut editor), moved);
    // Never before the start.
    drag(&mut editor, &mut window, "Shake 2", -900.0);
    assert_eq!(shake(&mut editor).0, 0.0);
    let _ = std::fs::remove_dir_all(inside);
}

#[test]
fn a_part_is_added_and_the_moment_is_saved_as_it_shows() {
    let (mut editor, inside) = made("add", "Hit");
    let mut window = Window::high(700.0);
    draw(&mut editor, &mut window, vec![]);
    draw(&mut editor, &mut window, vec![]);
    let spot = window.find("Add Zoom").center();
    click(&mut window, spot, &mut |ui: &mut Ui| {
        let area = ui.max_rect();
        editor.moment_centre(ui, area, None);
    });
    let open = front(&mut editor);
    assert!(open.unsaved);
    assert!(matches!(
        open.moment.parts.last().unwrap().does,
        Does::Zoom { .. }
    ));
    assert_eq!(open.picked, Some(open.moment.parts.len() - 1));
    let shown = open.moment.clone();
    let path = open.path.clone();
    assert!(editor.save_moment());
    let full = editor.library.as_ref().unwrap().root().join(path);
    let kept = moments::read(&std::fs::read_to_string(full).unwrap()).unwrap();
    assert_eq!(kept, shown);
    let _ = std::fs::remove_dir_all(inside);
}

#[test]
fn trying_it_plays_through_and_ends_and_the_level_is_as_it_was() {
    let (mut editor, inside) = made("try", "Hit");
    editor.world = game::world::World::default();
    let slime = editor.world.spawn("Slime", Transform::at([3.0, 0.0]));
    editor.world.get_mut(slime).unwrap().look = Some(game::world::Look::new("x"));
    let before = game::level::write(&editor.world);
    let mut window = Window::high(700.0);
    draw(&mut editor, &mut window, vec![]);
    assert_eq!(editor.moment_page.shown_on, Some(slime));
    front(&mut editor).trying = Some(Trying {
        gone: 0.0,
        pace: 1.0,
    });
    let mut frames = 0;
    while front(&mut editor).trying.is_some() {
        draw(&mut editor, &mut window, vec![]);
        frames += 1;
        assert!(frames < 1_000, "it ends");
    }
    assert_eq!(front(&mut editor).at, None);
    assert_eq!(game::level::write(&editor.world), before);
    let _ = std::fs::remove_dir_all(inside);
}

#[test]
fn the_seconds_shown_leave_room_and_every_kind_has_a_name_and_says_what_it_does() {
    assert_eq!(shown(&Moment::default()), LEAST_SHOWN);
    assert!(shown(&Ready::Bang.moment()) > Ready::Bang.moment().length());
    for (name, _, does) in kinds() {
        assert_eq!(name_of(&does), name);
        let words = says(&does, |_| None);
        assert!(does == Does::Freeze || !words.is_empty(), "{name}");
    }
}
