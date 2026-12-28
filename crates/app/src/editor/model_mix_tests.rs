use super::*;
use crate::editor::model_animation::tests::known;
use crate::ui::test_window::{Window, press, release};
use game::animation_is::AnimationIs;

/// Idle, Walk and Run, cut from the one animation there is, that go at 0, 1.5
/// and 4 metres a second.
fn three() -> ModelIs {
    let of = |name: &str, goes: f32| AnimationIs {
        name: name.into(),
        cut_from: if name == "Idle" { "" } else { "Walk" }.into(),
        goes: Some(goes),
        round: Some(true),
        ..AnimationIs::default()
    };
    ModelIs {
        animations: [
            ("Walk".to_string(), of("Idle", 0.0)),
            ("A".to_string(), of("Walk", 1.5)),
            ("B".to_string(), of("Run", 4.0)),
        ]
        .into(),
        ..ModelIs::default()
    }
}

#[test]
fn a_new_mix_has_those_that_go_each_at_its_speed_and_its_name_is_its_own() {
    let mut is = three();
    let mut motion = Motion::default();
    let mut ask = |is: &mut ModelIs, asked: Asked| {
        let known = known(is);
        change(is, &mut motion, &known, asked)
    };
    ask(&mut is, Asked::Adds).unwrap();
    let moving = &is.mixes["Moving"];
    let at: Vec<f32> = moving.all.iter().map(|one| one.at[0]).collect();
    assert_eq!(at, [0.0, 1.5, 4.0]);
    ask(&mut is, Asked::Copies("Moving".into())).unwrap();
    assert!(is.mixes.contains_key("Moving2"));
    let called = |now: &str| Asked::Called("Moving2".into(), now.into());
    let why = ask(&mut is, called("Run")).unwrap_err();
    assert!(why.contains("called Run already"), "{why}");
    assert!(ask(&mut is, called("no 1")).is_err());
    ask(&mut is, called("Sneaking")).unwrap();
    ask(&mut is, Asked::Deletes("Moving".into())).unwrap();
    let names: Vec<&String> = is.mixes.keys().collect();
    assert_eq!(names, ["Sneaking"]);
}

#[test]
fn its_tried_and_moved_on_its_line() {
    let is = three();
    let mix = new_mix(&known(&is));
    let mut window = Window::new();
    let mut did = Vec::new();
    let mut draw = |window: &mut Window, events| {
        window.frame(events, |ui| {
            let room = Rect::from_min_size(pos2(20.0, 20.0), vec2(500.0, 100.0));
            did.extend(board(ui, room, &mix, &str::to_string, [0.0; 2]));
        });
    };
    draw(&mut window, vec![]);
    // The line ends a little past Run.
    let end = 4.0 * (1.0 + PAST);
    let at = |speed: f32| pos2(20.0 + speed / end * 500.0, 70.0);
    draw(&mut window, press(at(3.0)));
    draw(&mut window, release(at(3.0)));
    let run = window.find("B in the mix").center();
    assert!((run.x - at(4.0).x).abs() < 0.5);
    draw(&mut window, press(run));
    let to = vec![egui::Event::PointerMoved(at(5.0))];
    draw(&mut window, to);
    draw(&mut window, release(at(5.0)));
    assert_eq!(did.first(), Some(&Did::Tries([3.0, 0.0])));
    assert_eq!(did.last(), Some(&Did::Moves(2, [5.0, 0.0])), "{did:?}");
}

#[test]
fn its_played_at_what_its_tried_at() {
    let mut is = three();
    is.mixes.insert("Moving".into(), new_mix(&known(&is)));
    let known = known(&is);
    let mut motion = Motion::default();
    motion.show_mix("Moving");
    motion.tried.as_mut().unwrap().now = [4.0, 0.0];
    assert!(motion.go_on(&known, 0.25).is_empty());
    let tried = motion.tried.as_ref().unwrap();
    assert!((tried.at - 0.25).abs() < 1.0e-4, "{}", tried.at);
    motion.going = false;
    motion.go_on(&known, 0.25);
    assert!((motion.tried.as_ref().unwrap().at - 0.25).abs() < 1.0e-4);
    motion.show(&known, "Walk");
    assert_eq!(motion.tried, None);
}
