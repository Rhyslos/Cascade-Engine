use super::*;
use crate::history::History;
use crate::world::{EntityId, Transform, World};

/// A unit box standing on `at`.
fn standing(at: [f32; 2]) -> Area {
    [[at[0] - 0.5, at[1]], [at[0] + 0.5, at[1] + 1.0]]
}

/// Every entity's box: a unit box standing on its place.
fn unit(_: EntityId, _: &crate::world::Entity, placed: &Transform) -> Option<Area> {
    Some(standing(placed.position))
}

/// The entities whose unit box meets `area`, by looking at every one.
fn every(world: &World, area: Area) -> Vec<EntityId> {
    world
        .iter()
        .filter(|(id, _)| {
            meet(
                &standing(world.world_transform(*id).unwrap().position),
                &area,
            )
        })
        .map(|(id, _)| id)
        .collect()
}

#[test]
fn finds_what_meets_a_box_and_nothing_else() {
    let mut world = World::default();
    let near = world.spawn("Near", Transform::at([1.0, 1.0]));
    let edge = world.spawn("Edge", Transform::at([5.0, 0.0]));
    let _far = world.spawn("Far", Transform::at([100.0, 100.0]));
    let found = world.seen_in([[0.0, 0.0], [4.5, 4.0]], 0, unit);
    assert_eq!(found, vec![near, edge], "touching the edge counts");
}

#[test]
fn what_is_found_is_in_the_order_of_its_numbers() {
    let mut grid = Grid::default();
    let mut world = World::default();
    let ids: Vec<_> = (0..20)
        .map(|n| world.spawn(&n.to_string(), Transform::default()))
        .collect();
    for id in ids.iter().rev() {
        grid.set(*id, [[0.0, 0.0], [9.0, 9.0]]);
    }
    assert_eq!(
        grid.find([[1.0, 1.0], [2.0, 2.0]]),
        ids,
        "each once, in order"
    );
}

#[test]
fn moving_removing_and_adding_keep_it_current() {
    let mut world = World::default();
    let a = world.spawn("A", Transform::at([0.0, 0.0]));
    let b = world.spawn("B", Transform::at([50.0, 0.0]));
    let here = [[-2.0, -2.0], [2.0, 2.0]];
    assert_eq!(world.seen_in(here, 0, unit), vec![a]);
    world.parts_mut(b).unwrap().1.position = [1.0, 0.0];
    assert_eq!(world.seen_in(here, 0, unit), vec![a, b], "moved in");
    world.parts_mut(a).unwrap().1.position = [-40.0, 0.0];
    assert_eq!(world.seen_in(here, 0, unit), vec![b], "moved out");
    world.despawn(b);
    assert!(world.seen_in(here, 0, unit).is_empty(), "removed");
    let c = world.spawn("C", Transform::at([0.5, 0.5]));
    assert_eq!(c.slot(), b.slot(), "the slot is reused");
    assert_eq!(
        world.seen_in(here, 0, unit),
        vec![c],
        "the new one, not the old"
    );
}

#[test]
fn children_move_with_their_parent() {
    let mut world = World::default();
    let parent = world.spawn("Parent", Transform::at([0.0, 0.0]));
    let child = world.spawn_child(parent, "Child", Transform::at([0.0, 2.0]));
    let grandchild = world.spawn_child(child, "Grandchild", Transform::at([0.0, 2.0]));
    let far = [[98.0, -10.0], [102.0, 10.0]];
    assert!(world.seen_in(far, 0, unit).is_empty());
    world.parts_mut(parent).unwrap().1.position = [100.0, 0.0];
    assert_eq!(world.seen_in(far, 0, unit), vec![parent, child, grandchild]);
}

#[test]
fn undo_and_redo_keep_it_current() {
    let mut world = World::default();
    let a = world.spawn("A", Transform::at([0.0, 0.0]));
    let mut history = History::new(&world);
    let here = [[-2.0, -2.0], [2.0, 2.0]];
    assert_eq!(world.seen_in(here, 0, unit), vec![a]);
    world.parts_mut(a).unwrap().1.position = [30.0, 0.0];
    let b = world.spawn("B", Transform::at([1.0, 0.0]));
    history.commit(&world, "Move and add");
    assert_eq!(world.seen_in(here, 0, unit), vec![b]);
    history.undo(&mut world);
    assert_eq!(world.seen_in(here, 0, unit), vec![a], "moved back, B gone");
    history.redo(&mut world);
    assert_eq!(world.seen_in(here, 0, unit), vec![b]);
}

#[test]
fn a_new_stamp_asks_every_entity_again() {
    let mut world = World::default();
    let a = world.spawn("A", Transform::at([0.0, 0.0]));
    let here = [[5.0, -1.0], [6.0, 1.0]];
    assert!(world.seen_in(here, 0, unit).is_empty());
    // The boxes are worked out differently now: everything is wider.
    let wide = |_: EntityId, _: &crate::world::Entity, placed: &Transform| {
        Some([
            [placed.position[0] - 10.0, placed.position[1]],
            [placed.position[0] + 10.0, placed.position[1] + 1.0],
        ])
    };
    assert!(
        world.seen_in(here, 0, wide).is_empty(),
        "same stamp: not asked"
    );
    assert_eq!(world.seen_in(here, 1, wide), vec![a], "a new stamp: asked");
}

#[test]
fn a_copy_makes_its_own_grid() {
    let mut world = World::default();
    let a = world.spawn("A", Transform::at([0.0, 0.0]));
    let here = [[-2.0, -2.0], [2.0, 2.0]];
    assert_eq!(world.seen_in(here, 0, unit), vec![a]);
    let mut copy = world.clone();
    copy.parts_mut(a).unwrap().1.position = [50.0, 0.0];
    assert!(copy.seen_in(here, 0, unit).is_empty());
    assert_eq!(
        world.seen_in(here, 0, unit),
        vec![a],
        "the first is untouched"
    );
}

#[test]
fn what_is_not_seen_is_never_found() {
    let mut world = World::default();
    let seen = world.spawn("Seen", Transform::default());
    world.spawn("Unseen", Transform::default());
    let only_seen = |id: EntityId, _: &crate::world::Entity, placed: &Transform| {
        (id == seen).then(|| standing(placed.position))
    };
    assert_eq!(
        world.seen_in([[-1.0, -1.0], [1.0, 1.0]], 0, only_seen),
        vec![seen]
    );
}

#[test]
fn big_boxes_and_nonsense_places() {
    let mut world = World::default();
    let ids: Vec<_> = (0..3)
        .map(|n| world.spawn(&n.to_string(), Transform::default()))
        .collect();
    let mut grid = Grid::default();
    grid.set(ids[0], [[-1.0e5, -1.0e5], [1.0e5, 1.0e5]]);
    grid.set(ids[1], [[f32::NAN, 0.0], [1.0, 1.0]]);
    grid.set(ids[2], [[1.0e30, 1.0e30], [1.0e30, 1.0e30]]);
    assert_eq!(grid.len(), 2, "a box that isn't real is left out");
    assert_eq!(
        grid.find([[0.0, 0.0], [1.0, 1.0]]),
        vec![ids[0]],
        "big, kept apart"
    );
    assert_eq!(
        grid.find([[1.0e30, 1.0e30], [1.0e30, 1.0e30]]),
        vec![ids[2]]
    );
    assert!(grid.find([[f32::NAN, 0.0], [1.0, 1.0]]).is_empty());
    assert_eq!(
        grid.find([[-1.0e30, -1.0e30], [1.0e30, 1.0e30]]),
        vec![ids[0], ids[2]],
        "a question bigger than the world"
    );
    grid.remove(ids[0]);
    grid.remove(ids[2]);
    assert!(grid.is_empty());
    assert!(grid.find([[-1.0e30, -1.0e30], [1.0e30, 1.0e30]]).is_empty());
}

mod random {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn the_grid_finds_what_looking_at_everything_finds(
            ops in prop::collection::vec((0u8..7, 0usize..12, -60.0f32..60.0, -60.0f32..60.0), 1..60),
            asks in prop::collection::vec((-60.0f32..60.0, -60.0f32..60.0, 0.0f32..30.0), 1..6),
        ) {
            let mut world = World::default();
            let mut history = History::new(&world);
            for (n, (op, pick, x, y)) in ops.iter().enumerate() {
                let living: Vec<EntityId> = world.iter().map(|(id, _)| id).collect();
                let target = living.get(pick % living.len().max(1)).copied();
                match (op, target) {
                    (0, _) | (_, None) => {
                        world.spawn(&n.to_string(), Transform::at([*x, *y]));
                    }
                    (1, Some(id)) => world.despawn(id),
                    (2, Some(id)) => {
                        world.spawn_child(id, &n.to_string(), Transform::at([*x / 4.0, *y / 4.0]));
                    }
                    (3, Some(_)) => {
                        history.commit(&world, "Step");
                        history.undo(&mut world);
                        prop_assert!(world.links_agree(), "links after undo");
                        history.redo(&mut world);
                    }
                    (4, Some(id)) => world.parts_mut(id).unwrap().1.rotation = *x,
                    (5, Some(id)) => {
                        let other = living.get((pick + 1) % living.len()).copied();
                        let _ = world.set_parent(id, other.filter(|o| *o != id));
                    }
                    (_, Some(id)) => world.parts_mut(id).unwrap().1.position = [*x, *y],
                }
                prop_assert!(world.links_agree(), "links after op {}", n);
                // Asked now and then, so changes pile up between asks.
                if n % 3 == 0 {
                    world.seen_in([[0.0, 0.0], [1.0, 1.0]], 0, unit);
                }
            }
            for (x, y, side) in asks {
                let area = [[x, y], [x + side, y + side]];
                prop_assert_eq!(world.seen_in(area, 0, unit), every(&world, area));
            }
        }
    }
}

/// A box of `size` (from the number at the end of its name) round its
/// place, as an entity standing at `placed` sees it.
fn sized(_: EntityId, entity: &Entity, placed: &Transform) -> Option<Area> {
    let size: f32 = entity.name.rsplit(' ').next()?.parse().ok()?;
    Some(around(placed, [[-size / 2.0, 0.0], [size / 2.0, size]]))
}

/// What's in `area`, found by looking at every entity: what the kept
/// grid must answer.
fn every_one_in(world: &World, area: Area) -> Vec<EntityId> {
    let mut found: Vec<EntityId> = world
        .iter()
        .filter(|(id, e)| {
            world
                .world_transform(*id)
                .and_then(|placed| sized(*id, e, &placed))
                .is_some_and(|a| meet(&a, &area))
        })
        .map(|(id, _)| id)
        .collect();
    found.sort_unstable();
    found
}

/// A number that looks random, from `n`.
fn mixed(n: u64) -> u64 {
    let mut x = n.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x ^= x >> 31;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^ (x >> 29)
}

#[test]
fn branches_kept_find_exactly_what_looking_at_every_one_finds() {
    for seed in 0..80u64 {
        let mut world = World::default();
        let mut n = seed * 1_000_003;
        let mut next = |below: u64| {
            n += 1;
            mixed(n) % below.max(1)
        };
        let mut ids: Vec<EntityId> = Vec::new();
        // A parent holding many things far apart, so its branch is split.
        let level = world.spawn("Level 1", Transform::default());
        ids.push(level);
        for k in 0..120 {
            let at = [next(200) as f32 - 100.0, next(200) as f32 - 100.0];
            let parent = if k % 3 == 0 {
                Some(level)
            } else if !ids.is_empty() && next(2) == 0 {
                Some(ids[next(ids.len() as u64) as usize])
            } else {
                None
            };
            let name = format!("Thing {}", next(4) + 1);
            let local = Transform::at(if parent.is_some() {
                [at[0] / 20.0, at[1] / 20.0]
            } else {
                at
            });
            let id = match parent {
                Some(p) => world.spawn_child(p, &name, local),
                None => world.spawn(&name, local),
            };
            ids.push(id);
        }
        let views = [
            [[-10.0, -10.0], [10.0, 10.0]],
            [[-100.0, -100.0], [100.0, 100.0]],
            [[30.0, -40.0], [55.0, -20.0]],
            [[-200.0, 5.0], [200.0, 6.0]],
        ];
        let mut log: Vec<String> = Vec::new();
        for tick in 0..60 {
            for _ in 0..25 {
                let live: Vec<EntityId> = world.iter().map(|(id, _)| id).collect();
                let id = live[next(live.len() as u64) as usize];
                let what = next(9);
                log.push(format!("t{tick} op{what} on {}", id.slot()));
                match what {
                    0 | 1 => {
                        if let Some(local) = world.place_mut(id) {
                            local.position[0] += next(9) as f32 - 4.0;
                            local.position[1] += next(9) as f32 - 4.0;
                        }
                    }
                    2 => {
                        if let Some(local) = world.place_mut(id) {
                            local.rotation += next(7) as f32 * 0.3;
                        }
                    }
                    3 => {
                        if let Some(local) = world.place_mut(id) {
                            local.scale = [0.5, 1.0, 2.0, 3.0][next(4) as usize];
                            local.flip_x = next(2) == 0;
                        }
                    }
                    4 => {
                        if let Some(e) = world.get_mut(id) {
                            e.name = format!("Thing {}", next(6) + 1);
                        }
                    }
                    5 => {
                        let other = live[next(live.len() as u64) as usize];
                        let _ = world.set_parent(id, if next(3) == 0 { None } else { Some(other) });
                    }
                    6 => {
                        if id != level && next(3) == 0 {
                            world.despawn(id);
                        }
                    }
                    7 => {
                        let at = Transform::at([next(40) as f32 - 20.0, next(40) as f32 - 20.0]);
                        let name = format!("New {}", next(4) + 1);
                        if next(2) == 0 {
                            world.spawn_child(id, &name, at);
                        } else {
                            world.spawn(&name, at);
                        }
                    }
                    _ => {
                        // Nothing seen of its own: its children still are.
                        if let Some(e) = world.get_mut(id) {
                            e.name = "Hollow".to_string();
                        }
                    }
                }
            }
            for view in views {
                let mut kept = world.seen_in(view, 1, sized);
                kept.sort_unstable();
                let every = every_one_in(&world, view);
                if kept != every {
                    for missing in every.iter().filter(|e| !kept.contains(e)) {
                        let mut chain = Vec::new();
                        let mut up = Some(*missing);
                        while let Some(at) = up {
                            let e = world.get(at).unwrap();
                            chain.push(format!("{} {:?} {}", at.slot(), world.local(at), e.name));
                            up = e.parent();
                        }
                        eprintln!("missing {}: {:#?}", missing.slot(), chain);
                    }
                    let tail: Vec<&String> = log.iter().rev().take(40).collect();
                    eprintln!("last ops: {tail:#?}");
                }
                assert_eq!(
                    kept,
                    every_one_in(&world, view),
                    "seed {seed}, tick {tick}, view {view:?}"
                );
            }
        }
    }
}

#[test]
fn colliders_kept_as_branches_block_exactly_what_every_one_blocks() {
    use crate::colliders::{Collider, Shape};
    for seed in 0..100u64 {
        let mut world = World::default();
        let mut n = seed * 7_919;
        let mut next = |below: u64| {
            n += 1;
            mixed(n) % below.max(1)
        };
        let mut ids = Vec::new();
        for _ in 0..80 {
            let at = Transform::at([next(60) as f32 - 30.0, next(60) as f32 - 30.0]);
            let id = match ids.len() {
                0 => world.spawn("Wall", at),
                len => {
                    if next(2) == 0 {
                        world.spawn_child(
                            ids[next(len as u64) as usize],
                            "Part",
                            Transform::at([next(5) as f32, 1.0]),
                        )
                    } else {
                        world.spawn("Wall", at)
                    }
                }
            };
            let shape = if next(4) == 0 {
                Shape::Line {
                    points: vec![
                        [0.0, 0.0],
                        [next(4) as f32, 1.0],
                        [next(3) as f32 - 3.0, 2.0],
                    ],
                }
            } else {
                Shape::Box {
                    size: [1.0 + next(4) as f32, 1.0 + next(3) as f32],
                    offset: [next(3) as f32 - 1.0, 0.5],
                }
            };
            world.get_mut(id).unwrap().collider = Some(Collider::solid(shape));
            ids.push(id);
        }
        for tick in 0..40 {
            for _ in 0..10 {
                let id = ids[next(ids.len() as u64) as usize];
                match next(5) {
                    0 => {
                        let other = ids[next(ids.len() as u64) as usize];
                        let _ = world.set_parent(id, if next(2) == 0 { None } else { Some(other) });
                    }
                    1 => {
                        if let Some(local) = world.place_mut(id) {
                            local.scale = [0.5, 1.0, 2.0][next(3) as usize];
                            local.flip_x = next(2) == 0;
                        }
                    }
                    _ => {
                        if let Some(local) = world.place_mut(id) {
                            local.position[0] += next(5) as f32 - 2.0;
                            local.rotation += next(3) as f32 * 0.4;
                        }
                    }
                }
            }
            let area = [[-12.0, -12.0], [12.0, 12.0]];
            let mut kept: Vec<EntityId> = world
                .blocks_in(area, 16.0)
                .iter()
                .map(|b| b.entity)
                .collect();
            kept.sort_unstable();
            kept.dedup();
            // Every collider asked in turn, as exactly as the grid's answer.
            let mut blocks = Vec::new();
            for (id, e) in world.iter() {
                if let Some(placed) = world.world_transform(id) {
                    crate::colliders::blocks(id, e, &placed, area, 16.0, &mut blocks);
                }
            }
            let mut every: Vec<EntityId> = blocks.iter().map(|b| b.entity).collect();
            every.sort_unstable();
            every.dedup();
            if kept != every {
                for missing in every.iter().filter(|e| !kept.contains(e)) {
                    let mut up = Some(*missing);
                    while let Some(at) = up {
                        let e = world.get(at).unwrap();
                        eprintln!(
                            "CHAIN {} {:?} {:?} world {:?}",
                            at.slot(),
                            world.local(at),
                            e.collider.as_ref().map(|c| c.shape.clone()),
                            world.world_transform(at).map(|t| t.position)
                        );
                        let k = world.kept_colliders();
                        let slot = at.slot();
                        eprintln!(
                            "KEPT {slot} entry {:?} own {:?} reach {:?} subs {:?} grid {:?}",
                            k.entry_of.get(slot),
                            k.own.get(slot),
                            k.reach.get(slot),
                            k.subs.get(slot),
                            k.grid.area(at)
                        );
                        up = e.parent();
                    }
                }
            }
            assert_eq!(kept, every, "seed {seed}, tick {tick}");
        }
    }
}

#[test]
fn a_chain_thousands_deep_is_kept_without_running_out_of_room() {
    // On a thread with little room, as a game's own may have: measuring
    // a chain never goes as deep as the chain.
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            let mut world = World::default();
            let top = world.spawn("Thing 1", Transform::default());
            let mut last = top;
            for _ in 0..5_000 {
                last = world.spawn_child(last, "Thing 1", Transform::at([1.0, 0.0]));
            }
            let all = [[-1.0, -1.0], [30_000.0, 2.0]];
            assert_eq!(world.seen_in(all, 0, sized).len(), 5_001);
            let near_end = [[4_990.0, 0.0], [4_995.0, 1.0]];
            assert_eq!(
                world.seen_in(near_end, 0, sized),
                every_one_in(&world, near_end)
            );
            if let Some(local) = world.place_mut(top) {
                local.position = [-5_000.0, 0.0];
            }
            let moved = [[-10.0, 0.0], [-5.0, 1.0]];
            assert_eq!(world.seen_in(moved, 0, sized), every_one_in(&world, moved));
            assert!(world.seen_in(near_end, 0, sized).is_empty());
        })
        .expect("a thread")
        .join()
        .expect("no overflow");
}

#[test]
fn a_crowded_branch_finds_exactly_what_every_one_finds() {
    let mut world = World::default();
    let parent = world.spawn("Holder 0.2", Transform::at([3.0, 3.0]));
    for at in 0..2_000u64 {
        let place = [
            (mixed(at) % 500) as f32 / 100.0,
            (mixed(at + 9_999) % 500) as f32 / 100.0,
        ];
        world.spawn_child(parent, "Bit 0.3", Transform::at(place));
    }
    for at in 0..200u64 {
        let x = (mixed(at * 3) % 900) as f32 / 100.0;
        let y = (mixed(at * 3 + 1) % 900) as f32 / 100.0;
        let area = [[x, y], [x + 0.4, y + 0.4]];
        assert_eq!(
            world.seen_in(area, 0, sized),
            every_one_in(&world, area),
            "area {area:?}"
        );
        if at % 20 == 0
            && let Some(local) = world.place_mut(parent)
        {
            local.rotation += 0.3;
        }
    }
}

#[test]
fn parts_are_placed_exactly_where_the_world_says_they_stand() {
    for seed in 0..40u64 {
        let mut world = World::default();
        let mut n = seed * 104_729;
        let mut next = |below: u64| {
            n += 1;
            mixed(n) % below.max(1)
        };
        let mut ids = vec![world.spawn("Root 1", Transform::default())];
        for _ in 0..60 {
            let mut local = Transform::at([next(9) as f32 * 0.37 - 1.5, next(7) as f32 * 0.71]);
            local.rotation = next(100) as f32 * 0.0731 - 3.0;
            local.scale = [0.6, 1.3, 1.9, -0.7][next(4) as usize];
            local.flip_x = next(3) == 0;
            let up = ids[next(ids.len() as u64) as usize];
            ids.push(world.spawn_child(up, "Part 0.5", local));
        }
        let mut seen_at = std::collections::HashMap::new();
        world.seen_in([[-1e6, -1e6], [1e6, 1e6]], 7, |id, e, placed| {
            seen_at.insert(id, *placed);
            sized(id, e, placed)
        });
        for id in &ids {
            let there = world.world_transform(*id).expect("there");
            if let Some(placed) = seen_at.get(id) {
                assert_eq!(*placed, there, "seed {seed}: {id:?} placed to the last bit");
            }
        }
    }
}

#[test]
fn far_flung_boxes_are_found_exactly_inside_and_beyond_the_plain_cells() {
    // Boxes scattered near and very far (well beyond the plain block of
    // cells, into the lookup table), moved across its edge and back, and
    // asked about in small, large and enormous areas.
    let mut grid = Grid::default();
    let mut boxes = std::collections::HashMap::new();
    let mut world = World::default();
    let ids: Vec<_> = (0..400)
        .map(|_| world.spawn("Box", Transform::default()))
        .collect();
    for round in 0..30u64 {
        for (n, id) in ids.iter().enumerate() {
            let seed = mixed(round * 1_000 + n as u64);
            if !seed.is_multiple_of(3) {
                continue;
            }
            let reach = [10.0, 1_000.0, 50_000.0, 3.0e6][(seed % 4) as usize];
            let x = (mixed(seed) % 20_001) as f32 / 10_000.0 * reach - reach;
            let y = (mixed(seed + 1) % 20_001) as f32 / 10_000.0 * reach - reach;
            let size = [0.5, 3.0, 40.0][(seed % 3) as usize];
            let area = [[x, y], [x + size, y + size]];
            if seed.is_multiple_of(17) {
                grid.remove(*id);
                boxes.remove(id);
            } else {
                grid.set(*id, area);
                boxes.insert(*id, area);
            }
        }
        for ask in 0..20u64 {
            let seed = mixed(round * 77 + ask);
            let reach = [20.0, 5_000.0, 1.0e6, 1.0e7][(seed % 4) as usize];
            let x = (mixed(seed) % 20_001) as f32 / 10_000.0 * reach - reach;
            let y = (mixed(seed + 2) % 20_001) as f32 / 10_000.0 * reach - reach;
            let size = reach / [1.0, 4.0, 50.0][(seed % 3) as usize];
            let area = [[x, y], [x + size, y + size]];
            let mut every: Vec<_> = boxes
                .iter()
                .filter(|(_, b)| crate::grid::meet(b, &area))
                .map(|(id, _)| *id)
                .collect();
            every.sort_unstable();
            assert_eq!(grid.find(area), every, "round {round}, ask {ask}: {area:?}");
        }
    }
    assert_eq!(grid.len(), boxes.len());
}
