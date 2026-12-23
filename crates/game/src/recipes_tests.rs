//! The recipes in docs/recipes.md, checked: every file there loaded
//! together, as a game would, and a level that uses them all played.

use crate::bridge::{Bridge, Names};
use crate::colliders::{Collider, NEW_BOX};
use crate::input::Frame;
use crate::world::{EntityId, Transform, World};
use crate::zones::{Zone, ZoneShape};
use std::collections::BTreeMap;

/// Each file in docs/recipes.md: its name (from its first line) and text.
fn recipes() -> Vec<(String, String)> {
    let docs = include_str!("../../../docs/recipes.md").replace("\r\n", "\n");
    docs.split("```cas\n")
        .skip(1)
        .filter_map(|block| {
            let block = block.split("```").next()?;
            let name = block.lines().next()?.strip_prefix("-- ")?.to_string();
            Some((name, block.to_string()))
        })
        .collect()
}

/// Every recipe loaded as the editor loads a project: a hidden first file
/// bringing in every file.
fn loaded() -> Bridge {
    loaded_with(&[])
}

/// The same with files of a test's own, each its name and text.
fn loaded_with(more: &[(&str, &str)]) -> Bridge {
    let names = Names {
        tags: vec!["Player".into()],
        ..Names::default()
    };
    let others: Vec<(String, String)> = recipes()
        .iter()
        .map(|(path, text)| (crate::code::cas_name(path).unwrap(), text.clone()))
        .chain(more.iter().map(|(n, t)| (n.to_string(), t.to_string())))
        .collect();
    let imported: Vec<String> = others.iter().map(|(n, _)| n.clone()).collect();
    Bridge::cas_with_tables(
        &crate::code::root(&imported),
        crate::code::ROOT,
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &others,
    )
    .unwrap_or_else(|e| panic!("the recipes don't load: {e}"))
}

/// A zone `size` across at `at`, on layer 1.
fn zone(world: &mut World, name: &str, at: [f32; 2], size: [f32; 2]) -> EntityId {
    let id = world.spawn(name, Transform::at(at));
    world.get_mut(id).unwrap().zone = Some(Zone {
        shape: ZoneShape::Box {
            size,
            offset: [0.0, 0.0],
        },
        layers: 1,
    });
    id
}

#[test]
fn the_recipes_load_together_and_play() {
    let files = recipes();
    let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "health.cas",
            "hazard.cas",
            "checkpoint.cas",
            "coin.cas",
            "door.cas",
            "crumble.cas",
            "landing.cas",
            "rising.cas",
            "feel.cas"
        ]
    );
    let mut bridge = loaded();

    // The player stands in a hazard that kills it at once, and in a
    // checkpoint, a coin, a key and the door the key opens.
    let mut world = World::default();
    let player = world.spawn("Player", Transform::at([0.0, 1.0]));
    {
        let e = world.get_mut(player).unwrap();
        e.collider = Some(Collider::solid(NEW_BOX));
        e.tags.push("Player".into());
    }
    let checkpoint = zone(&mut world, "Checkpoint", [3.0, 1.0], [10.0, 6.0]);
    let coin = zone(&mut world, "Coin", [0.0, 1.0], [1.0, 1.0]);
    let key = zone(&mut world, "Key", [0.0, 1.0], [1.0, 1.0]);
    let door = zone(&mut world, "Door", [0.5, 1.0], [2.0, 2.0]);
    let hazard = zone(&mut world, "Hazard", [0.0, 1.0], [2.0, 2.0]);
    bridge.put_on(player, "Health");
    bridge.put_on(player, "Player");
    bridge.put_on(checkpoint, "Checkpoint");
    bridge.put_on(coin, "Coin");
    bridge.put_on(key, "Key");
    bridge.put_on(door, "Door");
    bridge.put_on_with(
        hazard,
        "Hazard",
        vec![(
            "damage".to_string(),
            crate::code::Type::Int,
            crate::code::Saved::Int(3),
        )],
    );
    for tick in 1..=3 {
        bridge
            .tick(&mut world, &Frame::default(), tick)
            .unwrap_or_else(|e| panic!("tick {tick}: {e}"));
    }
    let said = bridge.take_printed().join("\n");
    // Collected, taken, opened.
    assert!(world.get(coin).is_none(), "the coin is taken. {said}");
    assert!(world.get(key).is_none(), "the key is taken. {said}");
    assert!(world.get(door).is_none(), "the door opens with it. {said}");
    // Killed by the hazard, and back at the checkpoint it walked through.
    assert_eq!(
        world.local(player).unwrap().position,
        [3.0, 1.0],
        "the player comes back at the checkpoint. {said}"
    );
}

#[test]
fn a_crumbling_platform_falls_after_its_shake_and_comes_back() {
    let mut bridge = loaded();
    let mut world = World::default();
    let player = world.spawn("Player", Transform::at([0.0, 1.0]));
    world.get_mut(player).unwrap().tags.push("Player".into());
    world.get_mut(player).unwrap().collider = Some(Collider::solid(NEW_BOX));
    let platform = zone(&mut world, "Crumble", [0.0, 0.5], [3.0, 2.0]);
    world.get_mut(platform).unwrap().collider = Some(Collider::solid(NEW_BOX));
    world.get_mut(platform).unwrap().look = Some(crate::world::Look::new("rock"));
    bridge.put_on(platform, "Crumble");
    bridge.put_on(player, "Health");
    let frame = Frame::default();
    let layers = |world: &World| {
        world
            .get(platform)
            .unwrap()
            .collider
            .as_ref()
            .unwrap()
            .layers
    };
    let before = layers(&world);
    // Shakes for half a second (30 ticks), then falls.
    for tick in 1..=40 {
        bridge.tick(&mut world, &frame, tick).unwrap();
    }
    assert_ne!(layers(&world), before, "it falls away");
    assert!(world.get(platform).unwrap().hidden);
    // Back three seconds later.
    for tick in 41..=230 {
        bridge.tick(&mut world, &frame, tick).unwrap();
    }
    assert_eq!(layers(&world), before, "it comes back");
    assert!(!world.get(platform).unwrap().hidden);
}

#[test]
fn falling_out_goes_back_to_the_last_landing_and_the_camera_only_rises() {
    let mut bridge = loaded();
    let mut world = World::default();
    let player = world.spawn("Player", Transform::at([2.0, 5.0]));
    world.get_mut(player).unwrap().tags.push("Player".into());
    let camera = world.spawn("Camera", Transform::at([0.0, 0.0]));
    bridge.put_on(player, "SafeLanding");
    bridge.put_on(camera, "RisingCamera");
    let frame = Frame::default();
    bridge.tick(&mut world, &frame, 1).unwrap();
    assert_eq!(world.local(camera).unwrap().position, [2.0, 5.0]);
    // Down a little: the camera stays up.
    world.place_mut(player).unwrap().position = [4.0, 1.0];
    bridge.tick(&mut world, &frame, 2).unwrap();
    assert_eq!(world.local(camera).unwrap().position, [4.0, 5.0]);
    // Out of the level: back where it started, its last landing so far.
    world.place_mut(player).unwrap().position = [4.0, -30.0];
    bridge.tick(&mut world, &frame, 3).unwrap();
    assert_eq!(world.local(player).unwrap().position, [2.0, 5.0]);
}

#[test]
fn a_hit_flashes_and_stops_the_game_and_a_landing_squashes() {
    let mut bridge = loaded_with(&[(
        "try",
        "import Feel from \"feel\";
module Try {
    private int ticks: 0;
    update {
        ticks +: 1;
        Feel feel: entity.get(Feel);
        is ticks == 1? then { feel.hit(); }
        is ticks == 30? then { feel.landed(); }
    }
}
end
",
    )]);
    let mut world = World::default();
    let slime = world.spawn("Slime", Transform::at([0.0, 0.0]));
    world.get_mut(slime).unwrap().look = Some(crate::world::Look::new("slime"));
    bridge.put_on(slime, "Feel");
    bridge.put_on(slime, "Try");
    let frame = Frame::default();
    let look = |world: &World| world.get(slime).unwrap().look.clone().unwrap();
    bridge.tick(&mut world, &frame, 1).unwrap();
    assert_eq!(look(&world).flash, [1.0; 4], "white at once");
    // Stopped for its moment, white all through it and a little longer.
    let (mut held, mut white, mut flattest) = (0, 0, 1.0_f32);
    for tick in 2..=60 {
        bridge.tick(&mut world, &frame, tick).unwrap();
        held += u32::from(bridge.is_held());
        white += u32::from(look(&world).flash[3] > 0.0);
        flattest = flattest.min(look(&world).stretch[1]);
    }
    assert!((3..=5).contains(&held), "stopped for {held} ticks");
    assert!((8..=11).contains(&white), "white for {white} ticks");
    assert!(flattest < 0.8, "lands flat: {flattest}");
    assert_eq!(look(&world).stretch, [1.0, 1.0], "and back");
}
