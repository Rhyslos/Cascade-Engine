use super::*;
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
    assert!(retag(&mut world, "Enemy", Some("Foe")));
    assert_eq!(world.get(a).unwrap().tags, ["Foe"]);
    assert_eq!(world.get(b).unwrap().tags, ["Flying", "Foe"]);
    // Renamed to one it has already: kept once.
    assert!(retag(&mut world, "Flying", Some("Foe")));
    assert_eq!(world.get(b).unwrap().tags, ["Foe"]);
    assert!(retag(&mut world, "Foe", None));
    assert!(world.get(b).unwrap().tags.is_empty());
    assert!(!retag(&mut world, "Nope", None));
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
    editor.front_settings = true;
    editor.pick_tagged("Enemy");
    let mut picked = editor.selection.ids().to_vec();
    picked.sort();
    let mut both = vec![a, b];
    both.sort();
    assert_eq!(picked, both);
    assert!(!editor.front_settings, "the level comes forward");
    editor.pick_tagged("Flying");
    assert_eq!(editor.selection.ids(), [b]);
}
