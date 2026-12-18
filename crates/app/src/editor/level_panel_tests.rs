use super::*;
use proptest::prelude::*;

fn family() -> (World, EntityId, EntityId, EntityId, EntityId) {
    let mut world = World::default();
    let a = world.spawn("A", Transform::default());
    let b = world.spawn("B", Transform::default());
    let child = world.spawn_child(a, "A's child", Transform::at([1.0, 0.0]));
    let grandchild = world.spawn_child(child, "Grandchild", Transform::at([0.0, 1.0]));
    (world, a, b, child, grandchild)
}

#[test]
fn rows_put_children_under_their_parents_deeper() {
    let (world, a, b, child, grandchild) = family();
    let rows = rows(&world, &HashSet::new());
    let order: Vec<(EntityId, usize, bool)> = rows
        .iter()
        .map(|r| (r.id, r.depth, r.has_children))
        .collect();
    assert_eq!(
        order,
        vec![
            (a, 0, true),
            (child, 1, true),
            (grandchild, 2, false),
            (b, 0, false)
        ]
    );
}

#[test]
fn a_folded_family_hides_its_children_but_not_itself() {
    let (world, a, b, child, _) = family();
    let folded: HashSet<EntityId> = [a].into();
    let ids: Vec<EntityId> = rows(&world, &folded).iter().map(|r| r.id).collect();
    assert_eq!(ids, vec![a, b]);
    let folded: HashSet<EntityId> = [child].into();
    assert_eq!(rows(&world, &folded).len(), 3);
}

#[test]
fn an_empty_level_has_no_rows() {
    assert!(rows(&World::default(), &HashSet::new()).is_empty());
}

#[test]
fn reparenting_keeps_an_entity_where_it_is_in_the_world() {
    let (mut world, a, b, child, grandchild) = family();
    if let Some((_, place)) = world.parts_mut(b) {
        *place = Transform {
            rotation: 0.5,
            scale: 2.0,
            flip_x: true,
            ..Transform::at([4.0, -1.0])
        };
    }
    let before = world.world_transform(grandchild).unwrap();
    assert!(reparent(&mut world, grandchild, Some(b)));
    assert_eq!(world.get(grandchild).unwrap().parent(), Some(b));
    assert!(world.get(child).unwrap().children().is_empty());
    let after = world.world_transform(grandchild).unwrap();
    assert!((before.position[0] - after.position[0]).abs() < 1e-4);
    assert!((before.position[1] - after.position[1]).abs() < 1e-4);
    assert!((before.rotation - after.rotation).abs() < 1e-4);
    assert!((before.scale - after.scale).abs() < 1e-4);
    assert_eq!(before.flip_x, after.flip_x);
    // Out of every parent: its world transform becomes its own.
    assert!(reparent(&mut world, grandchild, None));
    assert_eq!(world.get(grandchild).unwrap().parent(), None);
    let alone = world.local(grandchild).unwrap();
    assert!((alone.position[0] - before.position[0]).abs() < 1e-4);
    let _ = a;
}

#[test]
fn an_entity_never_goes_under_itself_or_its_own_children() {
    let (mut world, a, _, child, grandchild) = family();
    assert!(!reparent(&mut world, a, Some(grandchild)));
    assert!(!reparent(&mut world, a, Some(a)));
    assert_eq!(world.get(a).unwrap().parent(), None);
    assert!(!reparent(&mut world, child, Some(a)), "already its parent");
}

proptest! {
    #[test]
    fn any_reparenting_keeps_the_world_place(
        px in -5.0f32..5.0, py in -5.0f32..5.0, pturn in -3.2f32..3.2, pscale in 0.2f32..4.0, pflip: bool,
        cx in -5.0f32..5.0, cy in -5.0f32..5.0, cturn in -3.2f32..3.2, cscale in 0.2f32..4.0, cflip: bool,
    ) {
        let mut world = World::default();
        let parent = world.spawn("P", Transform { rotation: pturn, scale: pscale, flip_x: pflip, ..Transform::at([px, py]) });
        let moved = world.spawn("C", Transform { rotation: cturn, scale: cscale, flip_x: cflip, ..Transform::at([cx, cy]) });
        let before = world.world_transform(moved).unwrap();
        prop_assert!(reparent(&mut world, moved, Some(parent)));
        let after = world.world_transform(moved).unwrap();
        prop_assert!((before.position[0] - after.position[0]).abs() < 1e-3);
        prop_assert!((before.position[1] - after.position[1]).abs() < 1e-3);
        prop_assert!((before.scale - after.scale).abs() < 1e-3);
        let turn = (before.rotation - after.rotation).rem_euclid(std::f32::consts::TAU);
        prop_assert!(!(1e-3..=std::f32::consts::TAU - 1e-3).contains(&turn));
        prop_assert_eq!(before.flip_x, after.flip_x);
    }
}

/// The test level of the families: Ground; House (Walls, Door, Lamp);
/// Player (Hat, Sword (Sword glow)); Camera.
fn families() -> (World, Vec<(&'static str, EntityId)>) {
    let mut world = World::default();
    let mut ids = Vec::new();
    let mut add = |world: &mut World, name: &'static str, parent: Option<EntityId>| {
        let id = world.spawn(name, Transform::default());
        if let Some(parent) = parent {
            world.set_parent(id, Some(parent)).unwrap();
        }
        ids.push((name, id));
        id
    };
    add(&mut world, "Ground", None);
    let house = add(&mut world, "House", None);
    for name in ["Walls", "Door", "Lamp"] {
        add(&mut world, name, Some(house));
    }
    let player = add(&mut world, "Player", None);
    add(&mut world, "Hat", Some(player));
    let sword = add(&mut world, "Sword", Some(player));
    add(&mut world, "Sword glow", Some(sword));
    add(&mut world, "Camera", None);
    (world, ids)
}

#[test]
fn each_family_has_its_grey_and_a_line_goes_between_groups() {
    let (world, ids) = families();
    let name_of = |id: EntityId| ids.iter().find(|(_, i)| *i == id).unwrap().0;
    let shown: Vec<(&str, usize, bool)> = rows(&world, &HashSet::new())
        .iter()
        .map(|r| (name_of(r.id), r.family, r.line_above))
        .collect();
    assert_eq!(
        shown,
        [
            ("Ground", 0, false),
            ("House", 1, true),
            ("Walls", 1, false),
            ("Door", 1, false),
            ("Lamp", 1, false),
            ("Player", 1, true),
            ("Hat", 1, false),
            ("Sword", 2, false),
            ("Sword glow", 2, false),
            ("Camera", 0, true),
        ]
    );
}

#[test]
fn the_search_keeps_matches_and_the_families_they_re_in() {
    let (world, ids) = families();
    let name_of = |id: EntityId| ids.iter().find(|(_, i)| *i == id).unwrap().0;
    let all = rows(&world, &HashSet::new());
    let found: Vec<&str> = filtered(&world, all.clone(), "GLOW")
        .iter()
        .map(|r| name_of(r.id))
        .collect();
    assert_eq!(found, ["Player", "Sword", "Sword glow"]);
    assert_eq!(filtered(&world, all.clone(), "  ").len(), all.len());
    assert!(filtered(&world, all, "nothing like it").is_empty());
}

#[test]
fn categories_come_first_with_their_entities_under_them() {
    let mut world = World::default();
    world.categories = vec!["Enemies".to_string(), "Empty".to_string()];
    let rock = world.spawn("Rock", Transform::default());
    let slime = world.spawn("Slime", Transform::default());
    world.get_mut(slime).unwrap().category = Some("Enemies".to_string());
    let eye = world.spawn_child(slime, "Eye", Transform::default());
    // A category the level doesn't have counts as none.
    let lost = world.spawn("Lost", Transform::default());
    world.get_mut(lost).unwrap().category = Some("Gone".to_string());
    let shown = |folded: &HashSet<String>| -> Vec<String> {
        lines(&world, &HashSet::new(), folded)
            .iter()
            .map(|l| match l {
                Line::Category { name, count } => format!("{name} ({count})"),
                Line::Entity(row) => format!(
                    "{}{}",
                    "  ".repeat(row.depth),
                    world.get(row.id).unwrap().name
                ),
            })
            .collect()
    };
    assert_eq!(
        shown(&HashSet::new()),
        [
            "Enemies (1)",
            "  Slime",
            "    Eye",
            "Empty (0)",
            "Rock",
            "Lost"
        ]
    );
    let folded: HashSet<String> = ["Enemies".to_string()].into();
    assert_eq!(shown(&folded), ["Enemies (1)", "Empty (0)", "Rock", "Lost"]);
    let _ = (rock, eye);
}

#[test]
fn a_new_category_takes_a_name_no_other_has() {
    assert_eq!(free_category_name(&[]), "Category");
    let taken = vec!["Category".to_string(), "Category 2".to_string()];
    assert_eq!(free_category_name(&taken), "Category 3");
}

#[test]
fn a_click_under_the_level_s_rows_picks_nothing() {
    use crate::ui::test_window::{Window, click};
    let mut editor = Editor::headless();
    editor.world = World::default();
    let slime = editor
        .world
        .spawn("Slime", game::world::Transform::default());
    editor.selection.only(slime);
    let mut window = Window::new();
    let slot = eframe::egui::Rect::from_min_size(
        eframe::egui::pos2(0.0, 0.0),
        eframe::egui::vec2(250.0, 380.0),
    );
    let mut draw = |ui: &mut eframe::egui::Ui| {
        editor.level_panel(ui, slot, &mut None);
    };
    window.frame(vec![], &mut draw);
    window.frame(vec![], &mut draw);
    click(&mut window, eframe::egui::pos2(120.0, 360.0), &mut draw);
    window.frame(vec![], &mut draw);
    assert!(editor.selection.ids().is_empty());
}

#[test]
fn the_copies_in_a_grid_window_makes_them_as_one_step_picked() {
    use crate::ui::test_window::{Window, click};
    let mut editor = Editor::headless();
    editor.world = World::default();
    let slime = editor
        .world
        .spawn("Slime", game::world::Transform::default());
    editor.level.grid_copies = Some(GridCopies {
        id: slime,
        across: 2,
        up: 2,
        step: [1.0, 1.0],
    });
    let mut window = Window::high(600.0);
    let mut draw = |ui: &mut eframe::egui::Ui| editor.grid_copies_dialog(ui.ctx());
    window.frame(vec![], &mut draw);
    window.frame(vec![], &mut draw);
    let make = window.find("Make").center();
    click(&mut window, make, &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(editor.world.len(), 4);
    assert_eq!(editor.selection.ids().len(), 4);
    assert_eq!(
        editor.history.next_undo(),
        Some("Lay out 3 copies of Slime")
    );
    assert!(editor.level.grid_copies.is_none(), "closed");
}
