use crate::history::*;
use crate::world::*;

fn names(world: &World) -> Vec<String> {
    let mut all: Vec<String> = world.iter().map(|(_, e)| e.name.clone()).collect();
    all.sort();
    all
}

#[test]
fn adding_is_undone_and_redone() {
    let mut world = World::default();
    let mut history = History::new(&world);
    world.spawn("Tree", Transform::default());
    history.commit(&world, "Add a tree");
    assert_eq!(history.next_undo(), Some("Add a tree"));
    assert_eq!(history.undo(&mut world).as_deref(), Some("Add a tree"));
    assert!(world.is_empty());
    assert_eq!(history.redo(&mut world).as_deref(), Some("Add a tree"));
    assert_eq!(names(&world), ["Tree"]);
}

#[test]
fn removing_a_family_is_undone_with_the_same_numbers() {
    let mut world = World::default();
    let knight = world.spawn("Knight", Transform::at([1.0, 0.0]));
    let sword = world.spawn_child(knight, "Sword", Transform::at([0.5, 0.0]));
    let mut history = History::new(&world);
    world.despawn(knight);
    history.commit(&world, "Remove the knight");
    assert!(world.get(sword).is_none());
    history.undo(&mut world);
    // The same numbers find them again, parent and child.
    assert_eq!(world.get(sword).unwrap().parent(), Some(knight));
    assert_eq!(world.world_transform(sword).unwrap().position, [1.5, 0.0]);
}

#[test]
fn a_new_entity_after_undo_never_takes_an_old_number() {
    let mut world = World::default();
    let mut history = History::new(&world);
    let tree = world.spawn("Tree", Transform::default());
    history.commit(&world, "Add");
    world.despawn(tree);
    history.commit(&world, "Remove");
    history.undo(&mut world);
    history.undo(&mut world);
    let rock = world.spawn("Rock", Transform::default());
    history.commit(&world, "Add a rock");
    assert!(world.get(rock).is_some());
    assert_eq!(world.len(), 1);
    assert_eq!(
        history.next_redo(),
        None,
        "doing something new forgets redo"
    );
}

#[test]
fn moving_is_undone() {
    let mut world = World::default();
    let tree = world.spawn("Tree", Transform::at([0.0, 0.0]));
    let mut history = History::new(&world);
    world.parts_mut(tree).unwrap().1.position = [3.0, 4.0];
    history.commit(&world, "Move");
    history.undo(&mut world);
    assert_eq!(world.local(tree).unwrap().position, [0.0, 0.0]);
}

#[test]
fn a_change_to_the_place_alone_is_a_step_undone_and_redone_exactly() {
    let mut world = World::default();
    let tree = world.spawn("Tree", Transform::at([1.0, 2.0]));
    let mut history = History::new(&world);
    let moved = Transform {
        rotation: 0.25,
        scale: 3.0,
        flip_x: true,
        ..Transform::at([7.5, -2.0])
    };
    *world.place_mut(tree).unwrap() = moved;
    history.commit_slots(&world, "Move", &[tree.slot()]);
    assert_eq!(history.next_undo(), Some("Move"), "a move alone is seen");
    history.undo(&mut world);
    assert_eq!(world.local(tree), Some(Transform::at([1.0, 2.0])));
    history.redo(&mut world);
    assert_eq!(world.local(tree), Some(moved));
    world.place_mut(tree).unwrap().position = [0.0, 0.0];
    history.commit(&world, "Move again");
    history.undo(&mut world);
    assert_eq!(world.local(tree), Some(moved), "commit sees it too");
}

#[test]
fn nothing_changed_is_no_step() {
    let mut world = World::default();
    world.spawn("Tree", Transform::default());
    let mut history = History::new(&world);
    history.commit(&world, "Nothing");
    assert_eq!(history.next_undo(), None);
    assert_eq!(history.undo(&mut world), None);
    assert_eq!(history.redo(&mut world), None);
}

#[test]
fn a_walk_of_many_ticks_is_one_step() {
    let mut world = World::default();
    let walker = world.spawn("Walker", Transform::at([0.0, 0.0]));
    let mut history = History::new(&world);
    let slot = walker.slot();
    for tick in 1..=60 {
        world.parts_mut(walker).unwrap().1.position = [tick as f32, 0.0];
        history.commit_slots(&world, "Walk", &[slot]);
    }
    history.undo(&mut world);
    assert_eq!(world.local(walker).unwrap().position, [0.0, 0.0]);
    assert_eq!(history.next_undo(), None);
    history.redo(&mut world);
    assert_eq!(world.local(walker).unwrap().position, [60.0, 0.0]);
}

#[test]
fn many_steps_undo_back_to_the_start_and_redo_to_the_end() {
    let mut world = World::default();
    let mut history = History::new(&world);
    let mut states = vec![names(&world)];
    let mut ids = Vec::new();
    for n in 0..30 {
        // Children go with their parents: only the living are removed.
        ids.retain(|id| world.get(*id).is_some());
        if n % 4 == 3 {
            world.despawn(ids.remove(0));
        } else {
            let parent = ids.last().copied().filter(|_| n % 3 == 0);
            let id = match parent {
                Some(p) => world.spawn_child(p, &format!("E{n}"), Transform::default()),
                None => world.spawn(&format!("E{n}"), Transform::default()),
            };
            ids.push(id);
        }
        history.commit(&world, &format!("Step {n}"));
        states.push(names(&world));
    }
    for state in states.iter().rev().skip(1) {
        history.undo(&mut world);
        assert_eq!(&names(&world), state);
    }
    for state in states.iter().skip(1) {
        history.redo(&mut world);
        assert_eq!(&names(&world), state);
    }
}

#[test]
fn only_the_newest_steps_are_kept() {
    let mut world = World::default();
    let mut history = History::new(&world);
    for n in 0..MOST_STEPS + 10 {
        world.spawn(&format!("E{n}"), Transform::default());
        history.commit(&world, "Add");
    }
    let mut undone = 0;
    while history.undo(&mut world).is_some() {
        undone += 1;
    }
    assert_eq!(undone, MOST_STEPS);
    assert_eq!(world.len(), 10);
}

mod random {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn undoing_everything_gives_back_the_world_exactly(ops in prop::collection::vec((0u8..4, 0usize..8), 1..40)) {
            let mut world = World::default();
            for n in 0..3 {
                world.spawn(&format!("Start {n}"), Transform::default());
            }
            let start = world.clone();
            let mut history = History::new(&world);
            for (n, (op, pick)) in ops.iter().enumerate() {
                let living: Vec<EntityId> = world.iter().map(|(id, _)| id).collect();
                let target = living.get(pick % living.len().max(1)).copied();
                match (op, target) {
                    (0, _) | (_, None) => {
                        world.spawn(&format!("E{n}"), Transform::default());
                    }
                    (1, Some(id)) => world.despawn(id),
                    (2, Some(id)) => {
                        world.spawn_child(id, &format!("C{n}"), Transform::default());
                    }
                    (_, Some(id)) => world.place_mut(id).unwrap().position = [n as f32, 1.0],
                }
                history.commit(&world, "Step");
            }
            let end = world.clone();
            while history.undo(&mut world).is_some() {}
            prop_assert_eq!(&world.slots, &start.slots);
            prop_assert_eq!(&world.places, &start.places);
            prop_assert_eq!(&world.free, &start.free);
            while history.redo(&mut world).is_some() {}
            prop_assert_eq!(&world.slots, &end.slots);
            prop_assert_eq!(&world.places, &end.places);
            prop_assert_eq!(&world.free, &end.free);
        }
    }
}

#[test]
fn a_world_is_saved_until_a_step_and_again_when_it_s_undone() {
    let mut world = World::default();
    let mut history = History::new(&world);
    assert!(history.is_saved(), "a new world has nothing to save");
    world.spawn("A", Transform::default());
    history.commit(&world, "Add A");
    assert!(!history.is_saved());
    history.mark_saved();
    assert!(history.is_saved());
    world.spawn("B", Transform::default());
    history.commit(&world, "Add B");
    assert!(!history.is_saved());
    history.undo(&mut world);
    assert!(history.is_saved(), "back where it was saved");
    history.undo(&mut world);
    assert!(!history.is_saved(), "before where it was saved");
    history.redo(&mut world);
    assert!(history.is_saved());
    // Something new after undoing: changed, even with as many steps.
    history.undo(&mut world);
    world.spawn("C", Transform::default());
    history.commit(&world, "Add C");
    assert!(!history.is_saved());
}

#[test]
fn nothing_changed_is_no_step_and_a_folded_step_counts_as_a_change() {
    let mut world = World::default();
    let id = world.spawn("A", Transform::default());
    let mut history = History::new(&world);
    history.commit(&world, "Nothing");
    assert!(history.is_saved());
    world.parts_mut(id).unwrap().1.position = [1.0, 0.0];
    history.commit_slots(&world, "Walk", &[id.slot()]);
    history.mark_saved();
    world.parts_mut(id).unwrap().1.position = [2.0, 0.0];
    history.commit_slots(&world, "Walk", &[id.slot()]);
    assert!(
        !history.is_saved(),
        "folded into the same step, but changed since saving"
    );
}

#[test]
fn the_steps_made_count_every_new_step_but_not_undoing() {
    let mut world = World::default();
    let mut history = History::new(&world);
    assert_eq!(history.steps_made(), 0);
    world.spawn("A", Transform::default());
    history.commit(&world, "Add A");
    assert_eq!(history.steps_made(), 1);
    history.undo(&mut world);
    history.redo(&mut world);
    assert_eq!(
        history.steps_made(),
        1,
        "undoing and redoing make no new step"
    );
    history.commit(&world, "Nothing");
    assert_eq!(history.steps_made(), 1, "nothing changed is no step");
}

#[test]
fn undoing_strokes_on_a_big_tile_map_keeps_only_what_they_touched() {
    use crate::tiles::TileMap;
    let mut world = World::default();
    let ground = world.spawn("Ground", Transform::default());
    let mut map = TileMap::new("0123456789abcdef", [16, 16]);
    for x in 0..300 {
        for y in 0..300 {
            map.set((x, y), Some("grass"));
        }
    }
    world.get_mut(ground).unwrap().tiles = Some(Box::new(map));
    let mut history = History::new(&world);
    let started = std::time::Instant::now();
    for stroke in 0..200 {
        let tiles = world.get_mut(ground).unwrap().tiles.as_deref_mut().unwrap();
        for x in 0..8 {
            tiles.set((x + stroke, stroke), Some("path"));
        }
        history.commit(&world, "Paint Ground");
    }
    let took = started.elapsed();
    while history.undo(&mut world).is_some() {}
    let tiles = world.get(ground).unwrap().tiles.as_deref().unwrap();
    assert_eq!(tiles.cells().filter(|(_, t)| *t == "path").count(), 0);
    assert_eq!(tiles.len(), 90_000);
    // 200 strokes over a 90,000-cell map: quick, since only the touched
    // chunks are copied and compared.
    assert!(took.as_secs_f64() < 5.0, "{took:?}");
}

#[test]
fn a_new_category_and_entities_put_in_it_are_one_step_undone_and_redone() {
    let mut world = World::default();
    let slime = world.spawn("Slime", Transform::default());
    let mut history = History::new(&world);
    world.categories.push("Enemies".to_string());
    world.get_mut(slime).unwrap().category = Some("Enemies".to_string());
    history.commit(&world, "Put Slime in Enemies");
    assert_eq!(
        history.undo(&mut world).as_deref(),
        Some("Put Slime in Enemies")
    );
    assert!(world.categories.is_empty());
    assert_eq!(world.get(slime).unwrap().category, None);
    history.redo(&mut world);
    assert_eq!(world.categories, ["Enemies"]);
    assert_eq!(
        world.get(slime).unwrap().category.as_deref(),
        Some("Enemies")
    );
    // Renaming a category alone is a step too.
    world.categories[0] = "Foes".to_string();
    history.commit(&world, "Rename Enemies");
    history.undo(&mut world);
    assert_eq!(world.categories, ["Enemies"]);
}

#[test]
fn a_level_s_music_is_undone_and_redone() {
    let mut world = World::default();
    let mut history = History::new(&world);
    world.music = Some(LevelMusic {
        sound: "Battle".into(),
        volume: 1.0,
    });
    history.commit(&world, "Play Battle as the level starts");
    world.music.as_mut().unwrap().volume = 0.5;
    history.commit(&world, "Change the level music's volume");
    assert_eq!(
        history.undo(&mut world).as_deref(),
        Some("Change the level music's volume")
    );
    assert_eq!(world.music.as_ref().unwrap().volume, 1.0);
    history.undo(&mut world);
    assert_eq!(world.music, None);
    history.redo(&mut world);
    assert_eq!(world.music.as_ref().unwrap().sound, "Battle");
}

#[test]
fn the_level_s_own_code_is_undone_and_redone() {
    let mut world = World::default();
    let mut history = History::new(&world);
    world
        .level_code
        .push(crate::code::Component::new("DayNight"));
    history.commit(&world, "Give the level DayNight");
    history.undo(&mut world);
    assert!(world.level_code.is_empty());
    history.redo(&mut world);
    assert_eq!(world.level_code.len(), 1);
}

#[test]
fn undoing_past_the_steps_kept_never_says_its_saved() {
    let mut world = World::default();
    let id = world.spawn("A", Transform::default());
    let mut history = History::new(&world);
    for n in 0..=MOST_STEPS {
        world.place_mut(id).unwrap().position[0] = n as f32 + 1.0;
        history.commit(&world, "Move");
    }
    while history.undo(&mut world).is_some() {}
    assert!(!history.is_saved());
    history.mark_saved();
    assert!(history.is_saved());
}
