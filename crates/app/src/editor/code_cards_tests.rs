use super::*;
use crate::ui::test_window::{Window, click};
use game::history::History;
use game::world::Transform;

/// The game's code: one module, Walker, with a speed from 0 to 10.
fn checked() -> Checked {
    Checked {
        modules: vec![Module {
            name: "Walker".to_string(),
            file: "walker.cas".to_string(),
            line: 1,
            fields: vec![Field {
                name: "speed".to_string(),
                ty: Type::Float,
                start: Some(Saved::Float(5.0)),
                range: Some((0.0, 10.0)),
                tip: Some("How fast it walks".to_string()),
                group: Some("Moving".to_string()),
            }],
            ..Default::default()
        }],
        ..Checked::default()
    }
}

/// A level of one entity with Walker on it, keeping `kept` (a value for a
/// field the module no longer has, if any).
fn level(kept: bool) -> (World, History, EntityId) {
    let mut world = World::default();
    let id = world.spawn("Hero", Transform::default());
    let mut walker = Component::new("Walker");
    if kept {
        walker.values.insert("jump".to_string(), Saved::Float(4.0));
    }
    world.get_mut(id).unwrap().code = vec![walker];
    let history = History::new(&world);
    (world, history, id)
}

#[test]
fn the_slider_sets_a_field_s_value_as_one_undo_step() {
    let (mut world, mut history, id) = level(false);
    let mut pending = Pending::default();
    let checked = checked();
    let mut kept = Vec::new();
    let mut window = Window::new();
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        let mut asked = None;
        if let Some(step) =
            component_cards(ui, &mut world, &mut pending, id, Some(&checked), &mut asked)
        {
            history.commit(&world, &step);
            kept.push(step);
        }
    };
    window.frame(vec![], &mut draw);
    let slider = window.find("speed slider");
    assert!(slider.width() > 0.0, "the speed has a slider");
    // Its far end: the range's top.
    click(
        &mut window,
        slider.right_center() - eframe::egui::vec2(1.0, 0.0),
        &mut draw,
    );
    window.frame(vec![], &mut draw);
    let value = world.get(id).unwrap().code[0].values.get("speed").cloned();
    let Some(Saved::Float(speed)) = value else {
        panic!("{value:?}");
    };
    assert!((9.5..=10.0).contains(&speed), "{speed}");
    assert_eq!(kept, vec!["Change Hero's Walker speed".to_string()]);
}

#[test]
fn a_value_kept_from_before_is_forgotten_when_asked() {
    let (mut world, mut history, id) = level(true);
    let mut pending = Pending::default();
    let checked = checked();
    let mut kept = Vec::new();
    let mut window = Window::new();
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        let mut asked = None;
        if let Some(step) =
            component_cards(ui, &mut world, &mut pending, id, Some(&checked), &mut asked)
        {
            history.commit(&world, &step);
            kept.push(step);
        }
    };
    window.frame(vec![], &mut draw);
    let forget = window.find("Forget jump");
    assert!(
        forget.width() > 0.0,
        "the old value is shown with Forget it"
    );
    click(&mut window, forget.center(), &mut draw);
    assert!(world.get(id).unwrap().code[0].values.is_empty());
    assert_eq!(kept, vec!["Forget Hero's old Walker jump".to_string()]);
}

/// The modules + Code can put on `id`: those not on it yet.
fn addable(checked: Option<&Checked>, world: &World, id: EntityId) -> Vec<String> {
    code_offers(checked, world, id)
        .into_iter()
        .filter(|offer| !offer.on)
        .map(|offer| offer.module)
        .collect()
}

#[test]
fn code_offers_every_module_marking_those_on_the_entity() {
    let (world, _, id) = level(false);
    let checked = checked();
    let offers = code_offers(Some(&checked), &world, id);
    assert!(!offers.is_empty());
    assert!(
        offers.iter().all(|o| o.on),
        "the level's entity has every module the scene's code has"
    );
    assert!(offers.iter().all(|o| !o.file.is_empty()));
    assert!(code_offers(None, &world, id).is_empty());
}

#[test]
fn add_component_offers_only_modules_not_on_the_entity_yet() {
    let (world, _, id) = level(false);
    let mut checked = checked();
    assert_eq!(addable(Some(&checked), &world, id), Vec::<String>::new());
    checked.modules.push(Module {
        name: "Health".to_string(),
        file: "health.cas".to_string(),
        line: 1,
        fields: Vec::new(),
        ..Default::default()
    });
    assert_eq!(
        addable(Some(&checked), &world, id),
        vec!["Health".to_string()]
    );
    assert_eq!(addable(None, &world, id), Vec::<String>::new());
}

#[test]
fn a_component_dragged_lands_before_the_card_it_was_dropped_on() {
    let named =
        |names: &[&str]| -> Vec<Component> { names.iter().map(|n| Component::new(n)).collect() };
    let modules =
        |code: &[Component]| -> Vec<String> { code.iter().map(|c| c.module.clone()).collect() };
    let mut code = named(&["Health", "Walker", "Coin"]);
    assert!(move_component(&mut code, 0, 3));
    assert_eq!(modules(&code), ["Walker", "Coin", "Health"]);
    assert!(move_component(&mut code, 2, 0));
    assert_eq!(modules(&code), ["Health", "Walker", "Coin"]);
    assert!(!move_component(&mut code, 1, 1));
    assert!(!move_component(&mut code, 1, 2));
    assert!(!move_component(&mut code, 9, 0));
}
