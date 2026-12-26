use super::*;
use game::world::Transform;
use proptest::prelude::*;
use render::PictureId;

fn sprite_at(position: [f32; 2]) -> Sprite {
    Sprite::new(PictureId::nth(0), position)
}

/// A 16 by 16 picture at 16 pixels a unit: one unit square, on its feet.
fn unit_quad(position: [f32; 2]) -> Quad {
    quad(&sprite_at(position), [16, 16], 16.0)
}

fn close(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4
}

#[test]
fn a_sprite_s_outline_stands_on_its_feet() {
    let q = unit_quad([2.0, 1.0]);
    assert!(close(q[0], [1.5, 1.0]));
    assert!(close(q[2], [2.5, 2.0]));
    let big = quad(
        &Sprite {
            scale: 2.0,
            ..sprite_at([0.0, 0.0])
        },
        [16, 8],
        16.0,
    );
    assert!(close(big[2], [1.0, 1.0]));
}

#[test]
fn a_turned_sprite_s_outline_turns_about_its_feet() {
    let turned = quad(
        &Sprite {
            rotation: std::f32::consts::FRAC_PI_2,
            ..sprite_at([0.0, 0.0])
        },
        [16, 16],
        16.0,
    );
    // A quarter turn anticlockwise: its top now points left.
    assert!(close(turned[2], [-1.0, 0.5]));
    assert!(contains(&turned, [-0.5, 0.0]));
    assert!(!contains(&turned, [0.5, 0.5]));
}

#[test]
fn a_point_is_inside_only_within_the_outline() {
    let q = unit_quad([0.0, 0.0]);
    assert!(contains(&q, [0.0, 0.5]));
    assert!(contains(&q, [0.5, 0.0]), "an edge counts");
    assert!(!contains(&q, [0.6, 0.5]));
    assert!(!contains(&q, [0.0, -0.01]));
    let nothing = quad(&sprite_at([0.0, 0.0]), [0, 0], 16.0);
    assert!(!contains(&nothing, [0.0, 0.0]));
}

#[test]
fn a_click_picks_the_sprite_in_front() {
    let mut world = World::default();
    let back = world.spawn("Back", Transform::default());
    let front = world.spawn("Front", Transform::default());
    // Lower on screen is in front: the front one stands a little lower.
    let shown = vec![
        (front, sprite_at([0.0, -0.1]), unit_quad([0.0, -0.1])),
        (back, sprite_at([0.0, 0.0]), unit_quad([0.0, 0.0])),
    ];
    let shapes = in_drawing_order(shown);
    assert_eq!(shapes.last().map(|(id, _)| *id), Some(front));
    assert_eq!(pick(&shapes, [0.0, 0.5]), Some(front));
    assert_eq!(
        pick(&shapes, [0.0, 0.95]),
        Some(back),
        "only the back one reaches up there"
    );
    assert_eq!(pick(&shapes, [5.0, 5.0]), None);
}

#[test]
fn a_box_picks_only_what_is_wholly_inside_it() {
    let mut world = World::default();
    let a = world.spawn("A", Transform::default());
    let b = world.spawn("B", Transform::default());
    let shapes = vec![(a, unit_quad([0.0, 0.0])), (b, unit_quad([3.0, 0.0]))];
    assert_eq!(inside_box(&shapes, [-1.0, -1.0], [1.0, 2.0]), vec![a]);
    // Drawn either way round.
    assert_eq!(inside_box(&shapes, [4.0, 2.0], [-1.0, -1.0]), vec![a, b]);
    assert!(
        inside_box(&shapes, [-0.2, 0.0], [0.2, 1.0]).is_empty(),
        "half of A isn't enough"
    );
}

#[test]
fn clicks_pick_one_and_ctrl_adds_or_takes_away() {
    let mut world = World::default();
    let a = world.spawn("A", Transform::default());
    let b = world.spawn("B", Transform::default());
    let mut picked = Selection::default();
    picked.click(Some(a), false);
    assert_eq!(picked.ids(), [a]);
    picked.click(Some(b), true);
    assert_eq!(picked.ids(), [a, b]);
    picked.click(Some(a), true);
    assert_eq!(picked.ids(), [b]);
    picked.click(None, true);
    assert_eq!(picked.ids(), [b], "Ctrl and a click on nothing keeps it");
    picked.click(None, false);
    assert!(picked.ids().is_empty());
    picked.set(vec![a, a, b]);
    assert_eq!(picked.ids(), [a, b]);
    world.despawn(a);
    picked.keep_in(&world);
    assert_eq!(picked.ids(), [b]);
}

#[test]
fn moving_a_parent_and_its_child_moves_the_child_once() {
    let mut world = World::default();
    let parent = world.spawn("Parent", Transform::at([1.0, 1.0]));
    let child = world.spawn_child(parent, "Child", Transform::at([0.0, 1.0]));
    assert_eq!(tops(&world, &[child, parent]), vec![parent]);
    let starts = starts(&world, &[parent, child]);
    move_from(&mut world, &starts, [2.0, 0.0], None, |_| 0.0);
    assert_eq!(world.local(parent).unwrap().position, [3.0, 1.0]);
    assert_eq!(world.local(child).unwrap().position, [0.0, 1.0]);
    assert!(close(
        world.world_transform(child).unwrap().position,
        [3.0, 2.0]
    ));
}

#[test]
fn a_child_under_a_turned_grown_mirrored_parent_follows_the_mouse() {
    let mut world = World::default();
    let parent = world.spawn(
        "Parent",
        Transform {
            rotation: 0.7,
            scale: 2.0,
            flip_x: true,
            ..Transform::at([1.0, -2.0])
        },
    );
    let child = world.spawn_child(parent, "Child", Transform::at([0.5, 0.25]));
    let before = world.world_transform(child).unwrap().position;
    let starts = starts(&world, &[child]);
    move_from(&mut world, &starts, [1.0, -0.5], None, |_| 0.0);
    let after = world.world_transform(child).unwrap().position;
    assert!(
        close(after, [before[0] + 1.0, before[1] - 0.5]),
        "{before:?} {after:?}"
    );
}

#[test]
fn a_pixel_perfect_move_lands_on_a_whole_pixel() {
    let mut world = World::default();
    let id = world.spawn("A", Transform::at([0.0, 0.0]));
    let starts = starts(&world, &[id]);
    move_from(&mut world, &starts, [0.33, 0.04], Some(1.0 / 16.0), |_| 0.0);
    let [x, y] = world.local(id).unwrap().position;
    assert_eq!(
        (x * 16.0, y * 16.0),
        ((x * 16.0).round(), (y * 16.0).round())
    );
    assert_eq!([x, y], [5.0 / 16.0, 1.0 / 16.0]);
    move_from(&mut world, &starts, [f32::NAN, 1.0], None, |_| 0.0);
    assert!(
        world
            .local(id)
            .unwrap()
            .position
            .iter()
            .all(|v| v.is_finite())
    );
}

#[test]
fn deleting_takes_children_with_it_and_counts_once() {
    let mut world = World::default();
    let parent = world.spawn("Parent", Transform::default());
    let child = world.spawn_child(parent, "Child", Transform::default());
    let other = world.spawn("Other", Transform::default());
    assert_eq!(delete(&mut world, &[child, parent]), 1);
    assert!(world.get(child).is_none() && world.get(parent).is_none());
    assert!(world.get(other).is_some());
    assert_eq!(delete(&mut world, &[parent]), 0, "already gone");
}

#[test]
fn duplicating_copies_the_family_under_the_same_parent_with_a_new_name() {
    let mut world = World::default();
    let root = world.spawn("Root", Transform::default());
    let parent = world.spawn_child(root, "Slime 4", Transform::at([1.0, 0.0]));
    world.spawn_child(parent, "Hat", Transform::at([0.0, 1.0]));
    world.spawn("Slime 5", Transform::default());
    let copies = duplicate(&mut world, &[parent]);
    assert_eq!(copies.len(), 1);
    let copy = world.get(copies[0]).unwrap();
    assert_eq!(copy.name, "Slime 6", "the next free number");
    assert_eq!(copy.parent(), Some(root));
    assert_eq!(world.local(copies[0]).unwrap().position, [1.0, 0.0]);
    assert_eq!(copy.children().len(), 1);
    assert_eq!(world.get(copy.children()[0]).unwrap().name, "Hat");
    assert_eq!(world.len(), 6);
}

#[test]
fn free_names_count_on_from_the_name_s_own_number() {
    let mut world = World::default();
    world.spawn("Player", Transform::default());
    world.spawn("Player 2", Transform::default());
    assert_eq!(next_free_name(&world, "Player"), "Player 3");
    assert_eq!(next_free_name(&world, "Slime 9"), "Slime 10");
    assert_eq!(next_free_name(&world, "Room 101 "), "Room 101  2");
    assert_eq!(
        next_free_name(&world, "Big 99999999999999999999999"),
        "Big 99999999999999999999999 2"
    );
}

#[test]
fn a_step_is_named_for_its_entity_or_counted() {
    let mut world = World::default();
    let a = world.spawn("Slime 3", Transform::default());
    let b = world.spawn("Slime 4", Transform::default());
    assert_eq!(step_name(&world, "Move", &[a]), "Move Slime 3");
    assert_eq!(step_name(&world, "Delete", &[a, b]), "Delete 2 entities");
}

proptest! {
    #[test]
    fn a_moved_entity_moves_by_exactly_the_drag_however_its_parents_stand(
        px in -10.0f32..10.0, py in -10.0f32..10.0,
        turn in -6.3f32..6.3, scale in 0.1f32..5.0, flip: bool,
        cx in -3.0f32..3.0, cy in -3.0f32..3.0,
        dx in -20.0f32..20.0, dy in -20.0f32..20.0,
    ) {
        let mut world = World::default();
        let parent = world.spawn("P", Transform { rotation: turn, scale, flip_x: flip, ..Transform::at([px, py]) });
        let child = world.spawn_child(parent, "C", Transform::at([cx, cy]));
        let before = world.world_transform(child).unwrap().position;
        let starts = starts(&world, &[child]);
        move_from(&mut world, &starts, [dx, dy], None, |_| 0.0);
        let after = world.world_transform(child).unwrap().position;
        prop_assert!((after[0] - before[0] - dx).abs() < 1e-2 && (after[1] - before[1] - dy).abs() < 1e-2);
    }
}

#[test]
fn a_duplicate_misses_nothing_but_its_name_and_family() {
    let mut world = World::default();
    let coin = world.spawn("Coin", Transform::default());
    let hat = world.spawn_child(coin, "Hat", Transform::default());
    {
        let entity = world.get_mut(coin).unwrap();
        entity.tags = vec!["Pickup".into()];
        entity.code = vec![game::code::Component::new("Coin")];
        entity.text = Some(Box::default());
        entity.projectile = Some(Box::default());
        entity.hidden = true;
        entity.category = Some("Things".into());
    }
    world.get_mut(hat).unwrap().code = vec![game::code::Component::new("Spin")];
    let copy = duplicate(&mut world, &[coin])[0];
    let (mine, theirs) = (world.get(copy).unwrap(), world.get(coin).unwrap());
    assert_eq!(mine.tags, theirs.tags);
    assert_eq!(mine.code, theirs.code);
    assert_eq!(mine.text, theirs.text);
    assert_eq!(mine.projectile, theirs.projectile);
    assert_eq!((mine.hidden, &mine.category), (true, &theirs.category));
    assert_ne!(mine.name, theirs.name);
    let child = world.get(mine.children()[0]).unwrap();
    assert_eq!(child.code[0].module, "Spin");
}

#[test]
fn a_snapped_picture_fills_whole_cells_with_its_feet_in_a_cell_s_middle() {
    // A picture one cell wide (16 pixels on a 16-pixel grid, one unit):
    // its feet land in the middle of a cell, its left edge on a line.
    assert_eq!(snapped([0.3, 0.2], 1.0, 0.5), [0.5, 0.0]);
    assert_eq!(snapped([1.9, 1.6], 1.0, 0.5), [1.5, 2.0]);
    // Two cells wide: its feet on a line between its two cells.
    assert_eq!(snapped([0.3, 0.2], 1.0, 1.0), [0.0, 0.0]);
    // An odd number of pixels wide (3 pixels, a pixel a step): its edges
    // on whole pixels, its feet half a pixel off one.
    assert_eq!(snapped([4.2, 0.0], 1.0, 1.5), [4.5, 0.0]);
    // Nothing to fit: its feet on the step, as before.
    assert_eq!(snapped([0.3, 0.2], 1.0, 0.0), [0.0, 0.0]);
    assert_eq!(snapped([0.3, 0.2], 0.0, 0.5), [0.3, 0.2]);
}

#[test]
fn copies_are_laid_out_in_a_grid_from_the_bottom_left() {
    let mut world = World::default();
    let crate_ = world.spawn("Crate", Transform::at([2.0, 1.0]));
    let lid = world.spawn_child(crate_, "Lid", Transform::at([0.0, 1.0]));
    let copies = copies_in_grid(&mut world, crate_, 3, 2, [1.5, 2.0]);
    assert_eq!(copies.len(), 5, "six in all, itself counted");
    let places: Vec<[f32; 2]> = copies
        .iter()
        .map(|c| world.local(*c).unwrap().position)
        .collect();
    assert_eq!(places[0], [3.5, 1.0]);
    assert_eq!(places[1], [5.0, 1.0]);
    assert_eq!(places[2], [2.0, 3.0]);
    assert_eq!(places[4], [5.0, 3.0]);
    // Each with its children, and itself where it was.
    assert!(
        copies
            .iter()
            .all(|c| world.get(*c).unwrap().children().len() == 1)
    );
    assert_eq!(world.local(crate_).unwrap().position, [2.0, 1.0]);
    assert!(world.get(lid).is_some());
    // A grid of one makes none.
    assert!(copies_in_grid(&mut world, crate_, 1, 1, [1.0, 1.0]).is_empty());
}

#[test]
fn a_stretched_sprite_s_outline_is_stretched() {
    let sprite = Sprite {
        stretch: [2.0, 0.5],
        ..sprite_at([0.0, 0.0])
    };
    let outline = quad(&sprite, [16, 16], 16.0);
    assert_eq!(outline, [[-1.0, 0.0], [1.0, 0.0], [1.0, 0.5], [-1.0, 0.5]]);
}

#[test]
fn a_chain_duplicated_is_another_chain_and_its_end_stays_on_its_hook() {
    use game::joints::{Is, Joint};
    let mut world = World::default();
    let hook = world.spawn("Hook", Transform::default());
    let mut links = Vec::new();
    for _ in 0..3 {
        let link = world.spawn("Link", Transform::default());
        let to = links.last().copied().or(Some(hook));
        let joint = Joint {
            to,
            ..Joint::new(Is::Pin)
        };
        world.get_mut(link).unwrap().joint = Some(Box::new(joint));
        links.push(link);
    }
    let copies = duplicate(&mut world, &links);
    let to = |id| world.get(id).unwrap().joint.as_ref().unwrap().to;
    assert_eq!(
        copies.iter().map(|c| to(*c)).collect::<Vec<_>>(),
        [Some(hook), Some(copies[0]), Some(copies[1])]
    );
}

#[test]
fn a_grid_of_joined_things_is_joined_each_in_itself() {
    use game::joints::{Is, Joint};
    let mut world = World::default();
    let cart = world.spawn("Cart", Transform::at([1.0, 0.0]));
    let wheel = world.spawn_child(cart, "Wheel", Transform::at([0.5, 0.0]));
    let axle = Joint {
        to: Some(cart),
        ..Joint::new(Is::Wheel)
    };
    world.get_mut(wheel).unwrap().joint = Some(Box::new(axle));
    let hung = Joint {
        there: Some([1.0, 4.0]),
        ..Joint::new(Is::Rope)
    };
    world.get_mut(cart).unwrap().joint = Some(Box::new(hung));
    let copies = copies_in_grid(&mut world, cart, 3, 1, [10.0, 0.0]);
    for (n, copy) in copies.iter().enumerate() {
        let joint = |id: EntityId| world.get(id).unwrap().joint.as_deref().unwrap();
        let wheel = world.get(*copy).unwrap().children()[0];
        assert_eq!(joint(wheel).to, Some(*copy), "its own cart's");
        assert_eq!(joint(*copy).there, Some([11.0 + n as f32 * 10.0, 4.0]));
    }
}
