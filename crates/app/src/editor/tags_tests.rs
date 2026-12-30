use super::*;
use crate::editor::doc_tabs::Front;
use crate::ui::test_window::{Window, click, key};
use eframe::egui::{self, Event};
use game::world::Transform;

fn tagged() -> (World, EntityId, EntityId) {
    let mut world = World::default();
    let a = world.spawn("Goblin", Transform::default());
    let b = world.spawn("Bat", Transform::default());
    world.get_mut(a).unwrap().tags = vec!["Enemy".into()];
    world.get_mut(b).unwrap().tags = vec!["Enemy".into(), "Flying".into()];
    (world, a, b)
}

#[test]
fn renaming_or_deleting_a_tag_changes_the_level_s_entities() {
    let (mut world, a, b) = tagged();
    let wall = world.spawn("Wall", Transform::default());
    let never = |world: &World| world.get(wall).unwrap().collider.clone().unwrap().never;
    world.get_mut(wall).unwrap().collider = Some(game::colliders::Collider {
        never: vec!["Enemy".into()],
        ..game::colliders::Collider::solid(game::colliders::NEW_BOX)
    });
    assert!(retag(&mut world, "Enemy", Some("Foe")));
    assert_eq!(never(&world), ["Foe"], "what a collider never meets too");
    assert_eq!(world.get(a).unwrap().tags, ["Foe"]);
    assert_eq!(world.get(b).unwrap().tags, ["Flying", "Foe"]);
    // Renamed to one it has already: kept once.
    assert!(retag(&mut world, "Flying", Some("Foe")));
    assert_eq!(world.get(b).unwrap().tags, ["Foe"]);
    assert!(retag(&mut world, "Foe", None));
    assert!(world.get(b).unwrap().tags.is_empty());
    assert!(never(&world).is_empty());
    assert!(!retag(&mut world, "Nope", None));
}

#[test]
fn what_a_collider_in_3d_never_meets_follows_its_tag() {
    let mut world = World::default();
    let wall = world.spawn("Wall", Transform::default());
    world.get_mut(wall).unwrap().in3d = Some(Box::new(game::in3d::In3d {
        collider: Some(game::solid3::Collider3 {
            never: vec!["Enemy".into()],
            ..Default::default()
        }),
        ..Default::default()
    }));
    let never = |world: &World| world.in3d(wall).unwrap().collider.clone().unwrap().never;
    assert!(retag(&mut world, "Enemy", Some("Foe")));
    assert_eq!(never(&world), ["Foe"]);
    assert!(retag(&mut world, "Foe", None));
    assert!(never(&world).is_empty());
}

#[test]
fn tag_names_are_ones_game_code_can_use_each_once() {
    let tags = vec!["Enemy".to_string(), "Flying".to_string()];
    assert_eq!(tag_name_trouble(&tags, "Enemy", "Enemy"), None);
    assert_eq!(tag_name_trouble(&tags, "Enemy", "Foe"), None);
    assert!(tag_name_trouble(&tags, "Enemy", "Flying").is_some());
    assert!(tag_name_trouble(&tags, "Enemy", "2Foe").is_some());
    assert!(tag_name_trouble(&tags, "Enemy", "end").is_some());
}

#[test]
fn a_tag_the_project_lacks_is_a_warning_on_its_entity() {
    let (world, _, b) = tagged();
    let found = tag_problems(&world, &["Enemy".to_string()]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].cause, Cause::Entity(b));
    assert!(found[0].words.contains("Flying"), "{}", found[0].words);
}

#[test]
fn a_tag_s_count_picks_every_entity_with_it() {
    let (world, a, b) = tagged();
    let mut editor = Editor::headless();
    editor.world = world;
    editor.in_front = Front::Settings;
    editor.pick_tagged("Enemy");
    let mut picked = editor.selection.ids().to_vec();
    picked.sort();
    let mut both = vec![a, b];
    both.sort();
    assert_eq!(picked, both);
    assert!(editor.front() != Front::Settings, "the level comes forward");
    editor.pick_tagged("Flying");
    assert_eq!(editor.selection.ids(), [b]);
}

#[test]
fn a_tag_is_made_in_the_tag_menu_by_typing_its_name() {
    let tags = vec!["Enemy".to_string()];
    let mut window = Window::new();
    let changes = std::cell::RefCell::new(Vec::new());
    let mut draw = |ui: &mut egui::Ui| {
        if let Some(change) = chip_row(ui, &[], &tags) {
            changes.borrow_mut().push(change);
        }
    };
    window.frame(vec![], &mut draw);
    let at = window.find("+ Tag").center();
    click(&mut window, at, &mut draw);
    // The menu settles in its place on the frame after it opens.
    window.frame(vec![], &mut draw);
    let field = window.find("New name");
    assert!(field.is_positive(), "the menu has the New tag box");
    // Clicking into it keeps the menu open.
    click(&mut window, field.center(), &mut draw);
    assert!(window.find("New name").is_positive());
    // A name the project has already can't be made.
    window.frame(vec![Event::Text("Enemy".into())], &mut draw);
    window.frame(key(egui::Key::Enter), &mut draw);
    window.frame(vec![], &mut draw);
    assert!(changes.borrow().is_empty(), "{changes:?}");
    // A new one is made and put on.
    let mut window = Window::new();
    window.frame(vec![], &mut draw);
    let at = window.find("+ Tag").center();
    click(&mut window, at, &mut draw);
    // The menu settles in its place on the frame after it opens.
    window.frame(vec![], &mut draw);
    let at = window.find("New name").center();
    click(&mut window, at, &mut draw);
    window.frame(vec![Event::Text("Coin".into())], &mut draw);
    window.frame(key(egui::Key::Enter), &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(*changes.borrow(), vec![("Coin".to_string(), true)]);
}
