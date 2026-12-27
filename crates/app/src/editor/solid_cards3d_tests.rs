use super::*;

#[test]
fn weights_are_said_as_people_say_them() {
    for (tonnes, words) in [
        (0.0005, "0.5 kg"),
        (0.075, "75 kg"),
        (0.25, "250 kg"),
        (1.2, "1.2 t"),
        (3.375, "3.38 t"),
        (120.0, "120 t"),
    ] {
        assert_eq!(weight_words(tonnes), words);
    }
}

#[test]
fn numbers_differ_only_where_those_picked_do() {
    let mut world = game::in3d::first_level();
    let floor = world.having(game::kinds::Kind::Collider3)[0];
    let other = world.spawn("Ice", game::world::Transform::default());
    world.get_mut(other).unwrap().in3d = Some(Box::new(In3d {
        collider: Some(Collider3 {
            grip: 0.05,
            ..Collider3::default()
        }),
        ..In3d::default()
    }));
    let picked = Picked {
        name: "Floor".into(),
        ids: vec![floor, other],
    };
    let of =
        |of: fn(&Collider3) -> f32| differs(&world, &picked, |is| is.collider.as_ref().map(of));
    assert!(of(|c| c.grip) && !of(|c| c.bounce));
}

#[test]
fn a_model_is_solid_as_its_page_says_or_as_its_own_card_does() {
    use crate::ui::test_window::{Window, click};
    let mut pieces = None;
    let pick = |name: &str, on_page: Option<Option<u8>>, falls: bool, pieces: &mut _| {
        let mut window = Window::new();
        let mut changed = false;
        let mut draw = |ui: &mut egui::Ui| {
            changed |= solid_rows(ui, pieces, on_page, falls, Some(5));
        };
        window.frame(vec![], &mut draw);
        if !window.has(name) {
            let at = window.find("Solid").center();
            click(&mut window, at, &mut draw);
            window.frame(vec![], &mut draw);
        }
        if !window.has(name) {
            return false;
        }
        let at = window.find(name).center();
        click(&mut window, at, &mut draw);
        window.frame(vec![], &mut draw);
        changed
    };
    let on_page = Some(Some(8));
    assert!(pick("Cut into pieces", on_page, false, &mut pieces));
    assert_eq!(pieces, Some(FEW));
    assert!(pick("Pieces at most: 32", on_page, true, &mut pieces));
    assert_eq!(pieces, Some(32));
    assert!(!pick("As it looks", on_page, true, &mut pieces));
    assert!(pick("As it looks", on_page, false, &mut pieces));
    assert_eq!(pieces, Some(0));
    assert!(pick("As its page says", on_page, false, &mut pieces));
    assert_eq!(pieces, None);
    assert!(!pick("As its page says", None, false, &mut pieces));
}

#[test]
fn what_code_moves_can_be_given_a_strength_and_have_it_taken_away() {
    use crate::ui::test_window::{Window, click};
    let picked = Picked {
        name: "Gate".into(),
        ids: Vec::new(),
    };
    let world = World::default();
    let mut pending = Pending::default();
    let mut shown = Body3::default();
    for wanted in [Some(STRONG), None] {
        let mut window = Window::new();
        let mut draw = |ui: &mut egui::Ui| {
            pending.start_frame();
            let mut rows = Rows::new(&mut pending, &picked);
            strength_rows(ui, &world, &mut rows, &mut shown);
        };
        window.frame(vec![], &mut draw);
        window.frame(vec![], &mut draw);
        let at = window.find("Can be held up").center();
        click(&mut window, at, &mut draw);
        assert_eq!(shown.strength, wanted);
    }
}
