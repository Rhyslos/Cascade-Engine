use super::*;
use crate::colliders::{Collider, NEW_BOX, Shape};
use crate::moving::{STEEPEST, STEEPEST_RANGE};
use crate::tiles::TileMap;
use crate::world::Transform;

const PER_UNIT: f32 = 16.0;

/// A world with ground: a tile map, solid, its cells a unit each, painted
/// from -10 to 10 across at row -1 (its top at 0), and a wall at x = 5
/// two cells high.
pub(crate) fn ground() -> World {
    let mut world = new_world();
    let id = world.spawn("Ground", Transform::default());
    let mut map = TileMap::new("tiles", [16, 16]);
    for x in -10..=10 {
        map.set((x, -1), Some("Grass"));
    }
    map.set((5, 0), Some("Grass"));
    map.set((5, 1), Some("Grass"));
    let entity = world.get_mut(id).unwrap();
    entity.tiles = Some(Box::new(map));
    entity.collider = Some(Collider::solid(Shape::Tiles));
    world
}

/// A character, a unit square standing on its feet at `at`.
fn character(world: &mut World, at: [f32; 2]) -> EntityId {
    let id = world.spawn("Hero", Transform::at(at));
    world.get_mut(id).unwrap().collider = Some(Collider::solid(NEW_BOX));
    id
}

fn place(world: &World, id: EntityId) -> [f32; 2] {
    world.world_transform(id).unwrap().position
}

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 1.0e-4 && (a[1] - b[1]).abs() < 1.0e-4
}

#[test]
fn it_lands_on_the_ground_however_fast_it_falls() {
    for fall in [0.5, 3.0, 1_000.0] {
        let mut world = ground();
        let hero = character(&mut world, [0.0, 2.0]);
        let touched = world.move_by(hero, [0.0, -fall], PER_UNIT).unwrap();
        let expected = if fall < 2.0 { 2.0 - fall } else { 0.0 };
        assert!(near(place(&world, hero), [0.0, expected]), "{fall}");
        assert_eq!(touched.ground, fall >= 2.0, "{fall}");
        assert!(!touched.wall && !touched.ceiling);
    }
}

#[test]
fn standing_still_on_the_ground_is_on_the_ground() {
    let mut world = ground();
    let hero = character(&mut world, [0.0, 0.0]);
    let touched = world.move_by(hero, [0.0, 0.0], PER_UNIT).unwrap();
    assert!(touched.ground);
    assert!(near(place(&world, hero), [0.0, 0.0]));
}

#[test]
fn walking_along_tiles_isnt_stopped_by_their_seams() {
    let mut world = ground();
    let hero = character(&mut world, [-3.0, 0.0]);
    for _ in 0..60 {
        let touched = world.move_by(hero, [0.05, -0.01], PER_UNIT).unwrap();
        assert!(touched.ground && !touched.wall);
    }
    assert!(near(place(&world, hero), [0.0, 0.0]));
}

#[test]
fn a_wall_stops_it_going_across() {
    let mut world = ground();
    let hero = character(&mut world, [3.0, 0.0]);
    let touched = world.move_by(hero, [10.0, 0.0], PER_UNIT).unwrap();
    assert!(touched.wall && touched.ground);
    // The wall's left side is at 5; the hero is half a unit wide each way.
    assert!(near(place(&world, hero), [4.5, 0.0]));
    // Leaving the wall isn't stopped.
    let touched = world.move_by(hero, [-1.0, 0.0], PER_UNIT).unwrap();
    assert!(!touched.wall);
    assert!(near(place(&world, hero), [3.5, 0.0]));
}

#[test]
fn a_ceiling_stops_it_going_up() {
    let mut world = ground();
    let roof = world.spawn("Roof", Transform::at([0.0, 3.0]));
    world.get_mut(roof).unwrap().collider = Some(Collider::solid(Shape::Box {
        size: [4.0, 1.0],
        offset: [0.0, 0.5],
    }));
    let hero = character(&mut world, [0.0, 0.0]);
    let touched = world.move_by(hero, [0.0, 5.0], PER_UNIT).unwrap();
    assert!(touched.ceiling && !touched.ground);
    assert!(near(place(&world, hero), [0.0, 2.0]));
}

#[test]
fn one_way_platforms_block_only_from_above() {
    let mut world = new_world();
    let shelf = world.spawn("Shelf", Transform::at([0.0, 2.0]));
    world.get_mut(shelf).unwrap().collider = Some(Collider {
        one_way: true,
        ..Collider::solid(Shape::Box {
            size: [4.0, 0.25],
            offset: [0.0, -0.125],
        })
    });
    let hero = character(&mut world, [0.0, 0.0]);
    // Jumping up through it from below.
    let touched = world.move_by(hero, [0.0, 2.5], PER_UNIT).unwrap();
    assert!(!touched.ceiling && !touched.ground);
    assert!(near(place(&world, hero), [0.0, 2.5]));
    // Coming down onto it.
    let touched = world.move_by(hero, [0.0, -1.0], PER_UNIT).unwrap();
    assert!(touched.ground);
    assert!(near(place(&world, hero), [0.0, 2.0]));
    // Walking off its side isn't a wall.
    let touched = world.move_by(hero, [5.0, 0.0], PER_UNIT).unwrap();
    assert!(!touched.wall && !touched.ground);
}

/// A one-way shelf four units wide, its top at 2, over `world`.
fn shelf(world: &mut World) -> EntityId {
    let shelf = world.spawn("Shelf", Transform::at([0.0, 2.0]));
    world.get_mut(shelf).unwrap().collider = Some(Collider {
        one_way: true,
        ..Collider::solid(Shape::Box {
            size: [4.0, 0.25],
            offset: [0.0, -0.125],
        })
    });
    shelf
}

#[test]
fn dropping_down_falls_through_a_one_way_platform_until_clear_of_it() {
    let mut world = ground();
    shelf(&mut world);
    let hero = character(&mut world, [0.0, 2.0]);
    assert!(world.move_by(hero, [0.0, -0.01], PER_UNIT).unwrap().ground);
    assert!(world.drop_down(hero, PER_UNIT));
    // It no longer stands on the shelf, and falls a little at a time
    // through it onto the ground below.
    let mut on_ground = false;
    for _ in 0..200 {
        on_ground = world.move_by(hero, [0.0, -0.02], PER_UNIT).unwrap().ground;
        if on_ground {
            break;
        }
    }
    assert!(on_ground);
    assert!(near(place(&world, hero), [0.0, 0.0]));
    // Clear of it, the shelf holds again: jumping up through it, it lands
    // back on top.
    world.move_by(hero, [0.0, 2.5], PER_UNIT);
    let touched = world.move_by(hero, [0.0, -1.0], PER_UNIT).unwrap();
    assert!(touched.ground);
    assert!(near(place(&world, hero), [0.0, 2.0]));
}

#[test]
fn dropping_down_is_nothing_on_solid_ground_or_in_the_air() {
    let mut world = ground();
    let hero = character(&mut world, [0.0, 0.0]);
    assert!(!world.drop_down(hero, PER_UNIT));
    assert!(world.move_by(hero, [0.0, -1.0], PER_UNIT).unwrap().ground);
    assert!(near(place(&world, hero), [0.0, 0.0]));
    world.move_by(hero, [0.0, 1.0], PER_UNIT);
    assert!(!world.drop_down(hero, PER_UNIT));
}

/// A platform two units wide, its top at 1, on `world`, carrying what
/// stands on it if `carries`.
fn lift(world: &mut World, carries: bool) -> EntityId {
    let lift = world.spawn("Lift", Transform::at([0.0, 1.0]));
    world.get_mut(lift).unwrap().collider = Some(Collider {
        carries,
        ..Collider::solid(Shape::Box {
            size: [2.0, 0.5],
            offset: [0.0, -0.25],
        })
    });
    lift
}

#[test]
fn a_platform_that_carries_takes_what_stands_on_it_along() {
    let mut world = new_world();
    let lift = lift(&mut world, true);
    let hero = character(&mut world, [0.5, 1.0]);
    assert!(world.move_by(hero, [0.0, -0.01], PER_UNIT).unwrap().ground);
    // Across, up and down, however it's moved: the hero goes with it,
    // still standing on it, on top of its own move.
    for (shift, own) in [
        ([1.0, 0.0], [0.0, -0.01]),
        ([0.0, 0.5], [0.25, -0.01]),
        ([-0.5, -0.75], [0.0, -0.01]),
    ] {
        let was = place(&world, hero);
        let at = world.local(lift).unwrap().position;
        world.parts_mut(lift).unwrap().1.position = [at[0] + shift[0], at[1] + shift[1]];
        assert!(
            world.move_by(hero, own, PER_UNIT).unwrap().ground,
            "{shift:?}"
        );
        let to = [was[0] + shift[0] + own[0], was[1] + shift[1]];
        assert!(
            near(place(&world, hero), to),
            "{shift:?}: {:?}",
            place(&world, hero)
        );
    }
}

#[test]
fn a_platform_that_doesnt_carry_leaves_what_stands_on_it_behind() {
    let mut world = new_world();
    let lift = lift(&mut world, false);
    let hero = character(&mut world, [0.5, 1.0]);
    world.move_by(hero, [0.0, -0.01], PER_UNIT);
    world.parts_mut(lift).unwrap().1.position = [1.0, 1.0];
    world.move_by(hero, [0.0, -0.01], PER_UNIT);
    assert!(near(place(&world, hero), [0.5, 1.0]));
}

#[test]
fn a_platform_moved_by_its_parent_carries_too_and_walls_still_stop() {
    let mut world = new_world();
    let mover = world.spawn("Mover", Transform::default());
    let lift = world.spawn_child(mover, "Lift", Transform::at([0.0, 1.0]));
    world.get_mut(lift).unwrap().collider = Some(Collider {
        carries: true,
        ..Collider::solid(Shape::Box {
            size: [2.0, 0.5],
            offset: [0.0, -0.25],
        })
    });
    let wall = world.spawn("Wall", Transform::at([2.0, 1.0]));
    world.get_mut(wall).unwrap().collider = Some(Collider::solid(Shape::Box {
        size: [1.0, 3.0],
        offset: [0.5, 0.0],
    }));
    let hero = character(&mut world, [0.5, 1.0]);
    world.move_by(hero, [0.0, -0.01], PER_UNIT);
    world.parts_mut(mover).unwrap().1.position = [3.0, 0.0];
    let touched = world.move_by(hero, [0.0, -0.01], PER_UNIT).unwrap();
    // The wall's left side is at 2; the hero is half a unit wide.
    assert!(
        near(place(&world, hero), [1.5, 0.99]),
        "{:?}",
        place(&world, hero)
    );
    assert!(!touched.ground, "the lift went on without it");
}

#[test]
fn half_off_a_ledge_is_still_on_the_ground() {
    let mut world = ground();
    // The ground ends at 11 (cell 10's right side); the hero's left side
    // is a sliver inside it.
    let hero = character(&mut world, [11.45, 0.0]);
    assert!(world.move_by(hero, [0.0, -0.1], PER_UNIT).unwrap().ground);
    assert!(near(place(&world, hero), [11.45, 0.0]));
    // Fully past it, it falls.
    let touched = world.move_by(hero, [0.1, -0.1], PER_UNIT).unwrap();
    assert!(!touched.ground);
    assert!(near(place(&world, hero), [11.55, -0.1]));
}

#[test]
fn only_colliders_on_a_shared_layer_block() {
    let mut world = ground();
    let hero = character(&mut world, [0.0, 0.0]);
    let ghost = character(&mut world, [2.0, 0.0]);
    // On the same layer, they block each other.
    assert!(world.move_by(hero, [3.0, 0.0], PER_UNIT).unwrap().wall);
    assert!(near(place(&world, hero), [1.0, 0.0]));
    // The other on layer 2 alone: the hero walks through it, and it
    // falls through the ground, which is on layer 1.
    world
        .get_mut(ghost)
        .unwrap()
        .collider
        .as_mut()
        .unwrap()
        .layers = 0b10;
    assert!(!world.move_by(hero, [3.0, 0.0], PER_UNIT).unwrap().wall);
    assert!(near(place(&world, hero), [4.0, 0.0]));
    assert!(!world.move_by(ghost, [0.0, -1.0], PER_UNIT).unwrap().ground);
    assert!(near(place(&world, ghost), [2.0, -1.0]));
}

#[test]
fn its_own_children_dont_block_it_and_a_child_moves_in_its_parents_terms() {
    let mut world = ground();
    let hero = character(&mut world, [0.0, 2.0]);
    let sword = world.spawn_child(hero, "Sword", Transform::at([0.0, -0.5]));
    world.get_mut(sword).unwrap().collider = Some(Collider::solid(NEW_BOX));
    // The sword under the hero doesn't hold it up.
    world.move_by(hero, [0.0, -1.0], PER_UNIT).unwrap();
    assert!(near(place(&world, hero), [0.0, 1.0]));

    let mut world = ground();
    let parent = world.spawn(
        "Big",
        Transform {
            scale: 2.0,
            flip_x: true,
            ..Transform::at([1.0, 5.0])
        },
    );
    let child = world.spawn_child(parent, "Small", Transform::default());
    world.get_mut(child).unwrap().collider = Some(Collider::solid(NEW_BOX));
    let touched = world.move_by(child, [0.0, -100.0], PER_UNIT).unwrap();
    assert!(touched.ground);
    // Its box is grown with its parent: two units, standing on the ground.
    assert!(near(place(&world, child), [1.0, 0.0]));
}

#[test]
fn parents_and_grandparents_never_block_it_but_brothers_and_sisters_do() {
    let mut world = new_world();
    // A grandparent and a parent, each a big solid box round the child.
    let grandparent = world.spawn("Ship", Transform::default());
    let parent = world.spawn_child(grandparent, "Deck", Transform::default());
    for id in [grandparent, parent] {
        world.get_mut(id).unwrap().collider = Some(Collider::solid(Shape::Box {
            size: [10.0, 0.5],
            offset: [0.0, -0.25],
        }));
    }
    let child = world.spawn_child(parent, "Sailor", Transform::at([0.0, 1.0]));
    world.get_mut(child).unwrap().collider = Some(Collider::solid(NEW_BOX));
    // Falling, neither its parent's box nor its grandparent's stops it.
    let touched = world.move_by(child, [0.0, -3.0], PER_UNIT).unwrap();
    assert!(!touched.ground);
    assert!(near(place(&world, child), [0.0, -2.0]));
    // Nor does it stop them: its grandparent moves down through it.
    world.parts_mut(child).unwrap().1.position = [0.0, -2.0];
    let touched = world.move_by(grandparent, [0.0, -5.0], PER_UNIT).unwrap();
    assert!(!touched.ground);

    // A brother still stands on his sister.
    let mut world = new_world();
    let parent = world.spawn("Family", Transform::default());
    let sister = world.spawn_child(parent, "Sister", Transform::default());
    let brother = world.spawn_child(parent, "Brother", Transform::at([0.0, 3.0]));
    for id in [sister, brother] {
        world.get_mut(id).unwrap().collider = Some(Collider::solid(NEW_BOX));
    }
    let touched = world.move_by(brother, [0.0, -5.0], PER_UNIT).unwrap();
    assert!(touched.ground);
    assert!(near(place(&world, brother), [0.0, 1.0]));
}

#[test]
fn something_already_overlapped_lets_it_out_and_nonsense_moves_nothing() {
    let mut world = ground();
    let hero = character(&mut world, [5.0, 0.5]);
    world.move_by(hero, [-3.0, 0.0], PER_UNIT).unwrap();
    assert!(near(place(&world, hero), [2.0, 0.5]));
    world
        .move_by(hero, [f32::NAN, f32::INFINITY], PER_UNIT)
        .unwrap();
    assert!(near(place(&world, hero), [2.0, 0.5]));
    world.despawn(hero);
    assert_eq!(world.move_by(hero, [1.0, 0.0], PER_UNIT), None);
}

#[test]
fn a_point_without_a_box_moves_and_lands_too() {
    let mut world = ground();
    let dot = world.spawn("Dot", Transform::at([0.5, 3.0]));
    let touched = world.move_by(dot, [0.0, -10.0], PER_UNIT).unwrap();
    assert!(touched.ground);
    assert!(near(place(&world, dot), [0.5, 0.0]));
}

#[test]
fn a_turned_character_doesn_t_sink_into_the_ground() {
    let mut world = ground();
    let hero = character(&mut world, [0.0, 0.0]);
    world.parts_mut(hero).unwrap().1.rotation = 0.3;
    for _ in 0..10 {
        let touched = world.move_by(hero, [0.1, -0.01], PER_UNIT).unwrap();
        assert!(touched.ground);
    }
    assert!(near(place(&world, hero), [1.0, 0.0]));
}

/// A hill: a line from (0, 0) up a 30° slope to (4, 2.31), flat to
/// (6, 2.31), down 45° to (8.31, 0), and a cliff up to (9, 5): steeper
/// than can be walked.
/// The ground's wall is taken away, as it stands where the hill does.
fn hill(world: &mut World) -> EntityId {
    let ground = world.iter().find(|(_, e)| e.name == "Ground").unwrap().0;
    let map = world.get_mut(ground).unwrap().tiles.as_deref_mut().unwrap();
    map.set((5, 0), None);
    map.set((5, 1), None);
    let rise = 4.0 * 30f32.to_radians().tan();
    let id = world.spawn("Hill", Transform::default());
    world.get_mut(id).unwrap().collider = Some(Collider::solid(Shape::Line {
        points: vec![
            [0.0, 0.0],
            [4.0, rise],
            [6.0, rise],
            [6.0 + rise, 0.0],
            [9.0, 5.0],
        ],
    }));
    id
}

/// Walks `id` across by `step` a tick for `ticks` ticks, falling as a
/// character does: what the last move touched.
fn walk(world: &mut World, id: EntityId, step: f32, ticks: usize) -> Touched {
    let mut touched = Touched::default();
    for _ in 0..ticks {
        touched = world.move_by(id, [step, -0.05], PER_UNIT).unwrap();
    }
    touched
}

#[test]
fn it_walks_up_and_down_a_hill_staying_on_the_ground() {
    let mut world = ground();
    hill(&mut world);
    let hero = character(&mut world, [-2.0, 0.0]);
    let rise = 4.0 * 30f32.to_radians().tan();
    // From the tiles onto the slope, and up it, on the ground all along.
    for _ in 0..40 {
        let touched = world.move_by(hero, [0.1, -0.05], PER_UNIT).unwrap();
        assert!(touched.ground, "at {:?}", place(&world, hero));
        assert!(!touched.wall);
    }
    let at = place(&world, hero);
    assert!((at[0] - 2.0).abs() < 1.0e-3, "{at:?}");
    assert!((at[1] - 2.0 / 4.0 * rise).abs() < 1.0e-3, "{at:?}");
    // Over the top, and down the 45° side without leaving the ground.
    for _ in 0..55 {
        let was = place(&world, hero);
        let touched = world.move_by(hero, [0.1, -0.05], PER_UNIT).unwrap();
        assert!(touched.ground, "from {was:?} to {:?}", place(&world, hero));
    }
    let at = place(&world, hero);
    assert!((at[0] - 7.5).abs() < 1.0e-3, "{at:?}");
    assert!((at[1] - (6.0 + rise - 7.5)).abs() < 1.0e-3, "{at:?}");
}

#[test]
fn a_slope_too_steep_to_walk_up_is_a_wall() {
    let mut world = ground();
    hill(&mut world);
    let rise = 4.0 * 30f32.to_radians().tan();
    let hero = character(&mut world, [6.0 + rise, 0.0]);
    let touched = walk(&mut world, hero, 0.1, 20);
    assert!(touched.wall && touched.ground);
    let at = place(&world, hero);
    assert!(
        (at[0] - (6.0 + rise)).abs() < 0.15 && at[1].abs() < 0.15,
        "{at:?}"
    );
}

#[test]
fn it_lands_on_a_slope_from_above_and_jumps_up_through_it() {
    let mut world = ground();
    hill(&mut world);
    let rise = 4.0 * 30f32.to_radians().tan();
    // Up through the slope from under it (inside the hill).
    let hero = character(&mut world, [2.0, 0.0]);
    let touched = world.move_by(hero, [0.0, 3.0], PER_UNIT).unwrap();
    assert!(!touched.ceiling);
    assert!(near(place(&world, hero), [2.0, 3.0]));
    // And down onto it, however fast.
    let touched = world.move_by(hero, [0.0, -100.0], PER_UNIT).unwrap();
    assert!(touched.ground);
    assert!(near(place(&world, hero), [2.0, rise / 2.0]));
}

#[test]
fn it_drops_down_through_a_line_and_walks_off_its_end() {
    let mut world = ground();
    let id = world.spawn("Ledge", Transform::default());
    world.get_mut(id).unwrap().collider = Some(Collider::solid(Shape::Line {
        points: vec![[-1.0, 2.0], [1.0, 2.0]],
    }));
    let hero = character(&mut world, [0.0, 3.0]);
    assert!(world.move_by(hero, [0.0, -5.0], PER_UNIT).unwrap().ground);
    assert!(near(place(&world, hero), [0.0, 2.0]));
    // Down through it.
    assert!(world.drop_down(hero, PER_UNIT));
    world.move_by(hero, [0.0, -5.0], PER_UNIT);
    assert!(near(place(&world, hero), [0.0, 0.0]));
    // Back up on it, and off its end: it falls.
    world.move_by(hero, [0.0, 3.0], PER_UNIT);
    world.move_by(hero, [0.0, -5.0], PER_UNIT);
    let touched = walk(&mut world, hero, 0.25, 6);
    assert!(!touched.ground);
    assert!(place(&world, hero)[1] < 2.0);
}

#[test]
fn a_ledge_line_overhead_isnt_a_wall() {
    let mut world = ground();
    let id = world.spawn("Ledge", Transform::default());
    world.get_mut(id).unwrap().collider = Some(Collider::solid(Shape::Line {
        points: vec![[1.0, 0.6], [3.0, 0.6]],
    }));
    let hero = character(&mut world, [0.0, 0.0]);
    let touched = walk(&mut world, hero, 0.1, 30);
    assert!(!touched.wall && touched.ground);
    assert!(near(place(&world, hero), [3.0, 0.0]));
}

#[test]
fn a_game_s_own_steepest_slope_makes_a_gentler_hill_a_wall() {
    let mut world = ground();
    hill(&mut world);
    world.set_steepest_slope(20.0);
    assert_eq!(world.steepest_slope(), 20.0);
    let hero = character(&mut world, [-2.0, 0.0]);
    // The 30° side is too steep now: it stops at its foot.
    let touched = walk(&mut world, hero, 0.1, 40);
    assert!(touched.wall && touched.ground);
    let at = place(&world, hero);
    assert!(at[0] < 0.2 && at[1].abs() < 0.15, "{at:?}");
    // Kept to what may be set, and back to the engine's own for no number.
    world.set_steepest_slope(120.0);
    assert_eq!(world.steepest_slope(), STEEPEST_RANGE.1);
    world.set_steepest_slope(f32::NAN);
    assert_eq!(world.steepest_slope(), STEEPEST);
}

#[test]
fn something_with_no_collider_never_slips_between_two_blocks() {
    let mut world = ground();
    // On the line between the wall's two cells (y = 1): stopped by it.
    let slime = world.spawn("Slime", Transform::at([0.0, 1.0]));
    world.move_by(slime, [10.0, 0.0], PER_UNIT).unwrap();
    assert!(
        near(place(&world, slime), [5.0, 1.0]),
        "{:?}",
        place(&world, slime)
    );
    // On the ground, it walks along it: the ground's top is no wall.
    let walker = world.spawn("Walker", Transform::at([-5.0, 0.0]));
    world.move_by(walker, [3.0, 0.0], PER_UNIT).unwrap();
    assert!(near(place(&world, walker), [-2.0, 0.0]));
    // Falling on the line between two ground cells (x = 2): it lands.
    let drop = world.spawn("Drop", Transform::at([2.0, 3.0]));
    world.move_by(drop, [0.0, -10.0], PER_UNIT).unwrap();
    assert!(
        near(place(&world, drop), [2.0, 0.0]),
        "{:?}",
        place(&world, drop)
    );
}

#[test]
fn floor_tiles_are_walked_over_and_the_others_block() {
    // A floor of Grass seen from above, a Stone wall at x = 4, all on one
    // map; the walker in the middle of the grass.
    let mut world = new_world();
    let room = world.spawn("Room", Transform::default());
    let mut map = TileMap::new("tiles", [16, 16]);
    for x in -2..=6 {
        for y in -2..=2 {
            map.set((x, y), Some("Grass"));
        }
    }
    for y in -2..=2 {
        map.set((4, y), Some("Stone"));
    }
    let entity = world.get_mut(room).unwrap();
    entity.tiles = Some(Box::new(map));
    entity.collider = Some(Collider {
        walked_over: vec!["Grass".to_string()],
        ..Collider::solid(Shape::Tiles)
    });
    let walker = character(&mut world, [0.5, 0.1]);
    // Standing on grass, it isn't stuck in it: it moves across freely…
    let touched = world.move_by(walker, [2.0, 0.0], PER_UNIT).unwrap();
    assert!(!touched.wall, "grass doesn't block");
    assert!(near(place(&world, walker), [2.5, 0.1]));
    // …until the stone.
    let touched = world.move_by(walker, [5.0, 0.0], PER_UNIT).unwrap();
    assert!(touched.wall, "stone blocks");
    assert!(place(&world, walker)[0] < 4.0);
}

#[test]
fn it_walks_up_a_tile_s_outlined_slope_onto_a_half_block() {
    use crate::tiles::Tile;
    let mut world = ground();
    let tile = |name: &str, outline: Vec<[f32; 2]>| Tile {
        plays: crate::tiles::Plays::Loop,
        random_start: false,
        folder: String::new(),
        pivot: None,
        one_way: false,
        others: Vec::new(),
        kept_off: false,
        stops_light: false,
        round: None,
        labels: Vec::new(),
        asset: None,
        part: None,
        outline,
        random: Vec::new(),
        weight: 1,
        stands: 0,
        frames: Vec::new(),
        speed: crate::tiles::FRAME_SPEED,
        joins: String::new(),
        sides: 0,
        name: name.into(),
        picture: "tiles".into(),
        at: [0, 0],
        solid: true,
        material: String::new(),
        strength: 0.0,
        tag: String::new(),
    };
    {
        let ground = world.iter().map(|(id, _)| id).next().unwrap();
        let map = world.get_mut(ground).unwrap().tiles.as_mut().unwrap();
        map.tiles = std::sync::Arc::new(vec![
            tile("Grass", Vec::new()),
            // Rising from the cell's bottom left to halfway up its right.
            tile("Slope", vec![[0.0, 16.0], [16.0, 8.0], [16.0, 16.0]]),
            // The cell's bottom half.
            tile(
                "Half",
                vec![[0.0, 8.0], [16.0, 8.0], [16.0, 16.0], [0.0, 16.0]],
            ),
        ]);
        map.set((0, 0), Some("Slope"));
        map.set((1, 0), Some("Half"));
    }
    let hero = character(&mut world, [-2.0, 0.0]);
    // Up the slope: halfway across it, a quarter up.
    for _ in 0..25 {
        let touched = world.move_by(hero, [0.1, -0.05], PER_UNIT).unwrap();
        assert!(
            touched.ground && !touched.wall,
            "at {:?}",
            place(&world, hero)
        );
    }
    let at = place(&world, hero);
    assert!(
        (at[0] - 0.5).abs() < 1.0e-3 && (at[1] - 0.25).abs() < 0.02,
        "{at:?}"
    );
    // On along the half block's top.
    for _ in 0..10 {
        let touched = world.move_by(hero, [0.1, -0.05], PER_UNIT).unwrap();
        assert!(
            touched.ground && !touched.wall,
            "at {:?}",
            place(&world, hero)
        );
    }
    let at = place(&world, hero);
    assert!(
        (at[0] - 1.5).abs() < 1.0e-3 && (at[1] - 0.5).abs() < 0.02,
        "{at:?}"
    );
}

/// A random world of boxes, platforms, lines, slopes and tiles, with
/// movers walked and dropped through it: where each is and what it touched,
/// after every move.
pub(crate) fn a_random_walk(seed: u64, mut world: World) -> Vec<([f32; 2], [bool; 3])> {
    let mut random = crate::random::Random::new(seed);
    let mut between = |low: i64, high: i64| random.int(low, high) as f32 / 8.0;
    let mut lifts = Vec::new();
    for n in 0..24 {
        let at = [between(-80, 80), between(0, 80)];
        let id = world.spawn("Thing", Transform::at(at));
        let shape = if n % 4 == 3 {
            let mut x = 0.0;
            let points = (0..5).map(|_| {
                x += between(4, 16);
                [x, between(-8, 8)]
            });
            Shape::Line {
                points: points.collect(),
            }
        } else {
            Shape::Box {
                size: [between(2, 24), between(1, 12)],
                offset: [0.0, between(-4, 4)],
            }
        };
        let mut collider = Collider::solid(shape);
        collider.one_way = n % 4 == 1;
        collider.carries = n % 3 == 0;
        collider.layers = if n % 7 == 6 { 2 } else { 1 };
        world.get_mut(id).unwrap().collider = Some(collider);
        if n % 3 == 0 {
            lifts.push((id, [between(-1, 1), between(-1, 1)]));
        }
    }
    let heroes: Vec<_> = (0..6)
        .map(|n| character(&mut world, [n as f32 * 2.0 - 5.0, 6.0]))
        .collect();
    let mut went = Vec::new();
    for tick in 0..240 {
        for (lift, by) in &lifts {
            let way = if tick / 60 % 2 == 0 { 1.0 } else { -1.0 };
            let place = world.place_mut(*lift).unwrap();
            place.position[0] += by[0] * way;
            place.position[1] += by[1] * way;
        }
        for hero in &heroes {
            let by = [between(-3, 3), between(-6, 3)];
            if between(0, 80) < 0.5 {
                world.drop_down(*hero, PER_UNIT);
            }
            let touched = world.move_by(*hero, by, PER_UNIT).unwrap();
            let sides = [touched.ground, touched.wall, touched.ceiling];
            went.push((place(&world, *hero), sides));
        }
    }
    went
}

/// Today's movement is kept as it is while bodies are built beside it: a
/// change here is a change to how made games play.
#[test]
fn random_walks_go_as_they_always_have() {
    let all = (0..300).map(|seed| {
        let mut seen = 0xcbf2_9ce4_8422_2325_u64;
        let mut world = ground();
        world.set_full_movement(false);
        for ([x, y], sides) in a_random_walk(seed, world) {
            let sides = sides.map(u32::from);
            for bits in [x.to_bits(), y.to_bits()].into_iter().chain(sides) {
                seen = (seen ^ u64::from(bits)).wrapping_mul(0x0100_0000_01b3);
            }
        }
        seen
    });
    let seen = all.fold(0_u64, |all, one| all.rotate_left(5) ^ one);
    assert_eq!(seen, 5_734_722_365_537_574_639);
}
