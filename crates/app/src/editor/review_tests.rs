use super::*;
use proptest::prelude::*;

/// A level of three slimes, a picture on each.
fn level() -> (World, Vec<EntityId>) {
    let mut world = World::default();
    let ids = (0..3)
        .map(|n| {
            let id = world.spawn(&format!("Slime {n}"), Transform::at([n as f32, 0.0]));
            world.get_mut(id).unwrap().look = Some(Look::new("slime"));
            id
        })
        .collect();
    (world, ids)
}

#[test]
fn only_the_edit_is_recorded_never_what_the_game_moved() {
    let (mut world, ids) = level();
    let mut review = Review::default();
    review.start(&world);
    // The game moves the first slime, tick by tick.
    world.parts_mut(ids[0]).unwrap().1.position = [5.0, 5.0];
    review.game_changed(ids[0], &world);
    // The edit renames the second.
    world.get_mut(ids[1]).unwrap().name = "Bob".into();
    review.record(&world, "Rename Slime 1");
    assert_eq!(review.changes.len(), 1);
    assert_eq!(
        review.changes[0].edits,
        vec![(ids[1], Edit::Changed(vec![Field::Name("Bob".into())]))]
    );
    review.record(&world, "Nothing");
    assert_eq!(
        review.changes.len(),
        1,
        "an edit that changed nothing isn't a change"
    );
}

#[test]
fn tiles_the_game_paints_are_never_an_edit() {
    let (mut world, ids) = level();
    world.get_mut(ids[0]).unwrap().tiles = Some(Box::new(TileMap::new("tiles", [16, 16])));
    let mut review = Review::default();
    review.start(&world);
    let paint = |world: &mut World, at, tile| {
        let map = world.get_mut(ids[0]).unwrap().tiles.as_deref_mut().unwrap();
        map.set(at, Some(tile));
    };
    paint(&mut world, (0, 0), "Soil");
    review.game_changed(ids[0], &world);
    review.record(&world, "Nothing");
    assert!(
        review.changes.is_empty(),
        "the game's digging isn't a change"
    );
    paint(&mut world, (1, 0), "Grass");
    review.record(&world, "Paint 1 tile");
    assert_eq!(review.changes.len(), 1, "painting by hand is");
}

#[test]
fn a_cell_painted_by_hand_keeps_only_that_cell_never_the_game_s() {
    let (level, ids) = level();
    let mut level = level;
    level.get_mut(ids[0]).unwrap().tiles = Some(Box::new(TileMap::new("tiles", [16, 16])));
    let mut world = level.clone();
    let mut review = Review::default();
    review.start(&world);
    let paint = |world: &mut World, at, tile| {
        let map = world.get_mut(ids[0]).unwrap().tiles.as_deref_mut().unwrap();
        map.set(at, Some(tile));
    };
    // The game digs one cell, then a cell is painted by hand.
    paint(&mut world, (0, 0), "Soil");
    review.game_changed(ids[0], &world);
    paint(&mut world, (5, 0), "Grass");
    review.record(&world, "Paint 1 tile");
    review.stop();
    let change = review.take(0).unwrap();
    review.apply(&change, &mut level);
    let map = level.get(ids[0]).unwrap().tiles.as_deref().unwrap();
    assert_eq!(map.get((5, 0)), Some("Grass"), "the hand's cell is kept");
    assert_eq!(map.get((0, 0)), None, "the game's digging isn't");
}

#[test]
fn a_tint_changed_by_hand_keeps_only_the_tint_never_the_game_s_clip() {
    let (level, ids) = level();
    let mut level = level;
    let mut look = Look::new("slime");
    look.clips = Some(game::clips::Playing::new("walk-file", "Idle"));
    level.get_mut(ids[0]).unwrap().look = Some(look);
    let mut world = level.clone();
    let mut review = Review::default();
    review.start(&world);
    // The game sets the clip and the way it faces, then the tint is changed by hand.
    {
        let look = world.get_mut(ids[0]).unwrap().look.as_mut().unwrap();
        let playing = look.clips.as_mut().unwrap();
        playing.clip = "Walk".into();
        playing.facing = game::clips::Facing::Left;
    }
    review.game_changed(ids[0], &world);
    world.get_mut(ids[0]).unwrap().look.as_mut().unwrap().tint = [1.0, 0.5, 0.5, 1.0];
    review.record(&world, "Tint Slime 0");
    assert_eq!(
        review.changes[0].edits,
        vec![(
            ids[0],
            Edit::Changed(vec![Field::Tint([1.0, 0.5, 0.5, 1.0])])
        )]
    );
    review.stop();
    let change = review.take(0).unwrap();
    review.apply(&change, &mut level);
    let look = level.get(ids[0]).unwrap().look.as_ref().unwrap();
    assert_eq!(look.tint, [1.0, 0.5, 0.5, 1.0], "the hand's tint is kept");
    let playing = look.clips.as_ref().unwrap();
    assert_eq!(playing.clip, "Idle", "the game's clip isn't");
    assert_eq!(playing.facing, game::clips::Facing::Right);
}

#[test]
fn a_move_kept_after_stopping_moves_only_what_was_moved() {
    let (level, ids) = level();
    let mut world = level.clone();
    let mut review = Review::default();
    review.start(&world);
    world.parts_mut(ids[2]).unwrap().1.position = [9.0, 1.0];
    review.record(&world, "Move Slime 2");
    world.parts_mut(ids[0]).unwrap().1.position = [-4.0, 0.0];
    review.game_changed(ids[0], &world);
    review.stop();
    let mut level = level;
    let change = review.take(0).unwrap();
    review.apply(&change, &mut level);
    assert_eq!(level.local(ids[2]).unwrap().position, [9.0, 1.0]);
    assert_eq!(
        level.local(ids[0]).unwrap().position,
        [0.0, 0.0],
        "the game's move isn't kept"
    );
}

#[test]
fn added_and_removed_entities_are_kept_and_later_changes_follow_the_added_one() {
    let (level, ids) = level();
    let mut world = level.clone();
    let mut review = Review::default();
    review.start(&world);
    let added = world.spawn("New", Transform::at([3.0, 3.0]));
    let child = world.spawn_child(added, "Hat", Transform::at([0.0, 1.0]));
    review.record(&world, "Add New");
    world.get_mut(added).unwrap().name = "Newer".into();
    review.record(&world, "Rename New");
    world.despawn(ids[1]);
    review.record(&world, "Delete Slime 1");
    review.stop();

    let mut level = level;
    let names = |w: &World| {
        let mut n: Vec<String> = w.iter().map(|(_, e)| e.name.clone()).collect();
        n.sort();
        n
    };
    while let Some(change) = review.take(0) {
        review.apply(&change, &mut level);
    }
    assert_eq!(names(&level), ["Hat", "Newer", "Slime 0", "Slime 2"]);
    let (hat, _) = level.iter().find(|(_, e)| e.name == "Hat").unwrap();
    let (newer, _) = level.iter().find(|(_, e)| e.name == "Newer").unwrap();
    assert_eq!(
        level.get(hat).unwrap().parent(),
        Some(newer),
        "kept as its child"
    );
    let _ = child;
}

#[test]
fn a_change_thrown_away_comes_back_in_its_place_until_a_step_is_made() {
    let (mut world, ids) = level();
    let mut review = Review::default();
    review.start(&world);
    for (n, id) in ids.iter().enumerate() {
        world.parts_mut(*id).unwrap().1.scale = 2.0 + n as f32;
        review.record(&world, &format!("Scale {n}"));
    }
    review.stop();
    assert_eq!(review.throw_away(1, 7).as_deref(), Some("Scale 1"));
    assert_eq!(review.changes.len(), 2);
    assert_eq!(review.can_bring_back(8), None, "a step was made since");
    assert_eq!(review.bring_back(7).as_deref(), Some("Scale 1"));
    let order: Vec<&str> = review.changes.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(order, ["Scale 0", "Scale 1", "Scale 2"]);
    assert_eq!(review.picked, Some(1));
    assert_eq!(review.bring_back(7), None, "nothing more thrown away");
}

#[test]
fn picking_a_change_finds_what_it_touched_in_the_game_and_after_stopping() {
    let (level, ids) = level();
    let mut world = level.clone();
    let mut review = Review::default();
    review.start(&world);
    world.parts_mut(ids[0]).unwrap().1.rotation = 1.0;
    let added = world.spawn("New", Transform::default());
    review.record(&world, "Two things");
    assert_eq!(review.entities_of(0, &world), vec![ids[0], added]);
    assert_eq!(review.names_of(0, &world), ["Slime 0", "New"]);
    review.stop();
    assert_eq!(
        review.entities_of(0, &level),
        vec![ids[0]],
        "once stopped, what isn't in the level yet can't be picked"
    );
    assert!(review.entities_of(5, &level).is_empty());
}

#[test]
fn keeping_a_change_to_an_entity_already_gone_does_nothing() {
    let (level, ids) = level();
    let mut world = level.clone();
    let mut review = Review::default();
    review.start(&world);
    world.parts_mut(ids[0]).unwrap().1.flip_x = true;
    review.record(&world, "Mirror");
    let mut level = level;
    level.despawn(ids[0]);
    let before = level.clone();
    let change = review.take(0).unwrap();
    review.apply(&change, &mut level);
    assert_eq!(level.len(), before.len());
}

proptest! {
    /// Whatever edits are made while playing, keeping every change gives
    /// the level the edits made, with none of the game's moves.
    #[test]
    fn keeping_every_change_gives_the_edited_level(
        edits in prop::collection::vec((0usize..6, 0u8..6, -50i32..50), 1..30),
        game in prop::collection::vec((0usize..6, -50i32..50), 0..30),
    ) {
        let (level, _) = level();
        let mut playing = level.clone();
        let mut edited = level.clone();
        let mut review = Review::default();
        review.start(&playing);
        for (n, ((pick, what, v), moved)) in edits.iter().zip(game.iter().chain(std::iter::repeat(&(99, 0)))).enumerate() {
            let moving = playing.iter().map(|(id, _)| id).nth(moved.0);
            if let Some(id) = moving {
                let mut local = playing.local(id).unwrap();
                local.position[1] = moved.1 as f32;
                *playing.parts_mut(id).unwrap().1 = local;
                review.game_changed(id, &playing);
            }
            for w in [&mut playing, &mut edited] {
                let ids: Vec<EntityId> = w.iter().map(|(id, _)| id).collect();
                let Some(id) = ids.get(pick % ids.len().max(1)).copied() else {
                    if *what == 4 { w.spawn(&format!("Added {n}"), Transform::default()); }
                    continue;
                };
                match what {
                    0 => w.parts_mut(id).unwrap().1.position[0] = *v as f32,
                    1 => w.get_mut(id).unwrap().name = format!("Name {v}"),
                    2 => w.parts_mut(id).unwrap().1.scale = 1.0 + (*v as f32).abs(),
                    3 => w.get_mut(id).unwrap().look = None,
                    4 => { w.spawn(&format!("Added {n}"), Transform::at([*v as f32, 0.0])); }
                    _ => w.despawn(id),
                }
            }
            review.record(&playing, &format!("Edit {n}"));
        }
        review.stop();
        let mut kept = level.clone();
        while let Some(change) = review.take(0) {
            review.apply(&change, &mut kept);
        }
        let summary = |w: &World| {
            let mut s: Vec<(String, [i32; 1], i32, bool)> = w
                .iter_placed()
                .map(|(_, p, e)| (e.name.clone(), [p.position[0] as i32], p.scale as i32, e.look.is_some()))
                .collect();
            s.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
            s
        };
        prop_assert_eq!(summary(&kept), summary(&edited));
        for (_, p, _) in kept.iter_placed() {
            prop_assert_eq!(p.position[1], 0.0, "no game move is kept");
        }
    }
}

#[test]
fn what_the_game_took_away_is_never_part_of_an_edit() {
    let (mut world, ids) = level();
    let mut review = Review::default();
    review.start(&world);
    // The player picks up a coin: the game takes it away.
    world.despawn(ids[2]);
    review.game_removed(&world);
    // Then the player's place is typed in.
    world.parts_mut(ids[0]).unwrap().1.position = [3.0, 0.0];
    review.record(&world, "Change player's position");
    assert_eq!(
        review.changes[0].edits,
        vec![(ids[0], Edit::Changed(vec![Field::Across(3.0)]))],
        "the coin's going isn't the edit's"
    );
}

#[test]
fn in_3d_only_the_edit_is_kept_never_where_the_game_threw_it() {
    use game::in3d::{In3d, Shape3};
    use game::solid3::{Body3, Collider3, Going3};
    let mut level = World::default();
    let ball = level.spawn("Ball", Transform::at([0.0; 2]));
    level.get_mut(ball).unwrap().in3d = Some(Box::new(In3d {
        shape: Some(Shape3::default()),
        collider: Some(Collider3::default()),
        body: Some(Body3::default()),
        ..In3d::at([0.0, 5.0, 0.0])
    }));
    let mut world = level.clone();
    let mut review = Review::default();
    review.start(&world);
    let is = |world: &mut World, change: &dyn Fn(&mut In3d)| {
        change(world.get_mut(ball).unwrap().in3d.as_deref_mut().unwrap());
    };
    // The game has it fall.
    is(&mut world, &|is| {
        is.position = [1.0, 2.0, 0.0];
        is.body.as_mut().unwrap().going = Some(Going3::default());
    });
    review.game_changed(ball, &world);
    review.record(&world, "Nothing");
    assert!(review.changes.is_empty(), "falling isn't an edit");
    // It's made bouncier and moved forward by hand, and something's added.
    is(&mut world, &|is| {
        is.position[2] = 4.0;
        is.collider.as_mut().unwrap().bounce = 0.8;
    });
    review.record(&world, "Change Ball");
    let ramp = world.spawn("Ramp", Transform::at([0.0; 2]));
    let mut made = In3d::at([7.0, 0.0, 0.0]);
    made.shape = Some(Shape3::default());
    world.get_mut(ramp).unwrap().in3d = Some(Box::new(made.clone()));
    review.record(&world, "Add a shape");
    review.stop();
    for _ in 0..2 {
        let change = review.take(0).unwrap();
        review.apply(&change, &mut level);
    }
    let kept = level.in3d(ball).unwrap();
    assert_eq!(kept.position, [0.0, 5.0, 4.0]);
    assert_eq!(kept.collider.as_ref().unwrap().bounce, 0.8);
    assert!(kept.body.as_ref().unwrap().going.is_none());
    let (id, _) = level.iter().find(|(_, e)| e.name == "Ramp").unwrap();
    assert_eq!(level.in3d(id), Some(&made));
}
