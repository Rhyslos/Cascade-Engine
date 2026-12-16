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
    docs.split("```\n")
        .skip(1)
        .step_by(2)
        .filter_map(|block| {
            let name = block.lines().next()?.strip_prefix("-- ")?.to_string();
            Some((name, block.to_string()))
        })
        .collect()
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
            "door.cas"
        ]
    );
    let names = Names {
        tags: vec!["Player".into()],
        ..Names::default()
    };
    // Loaded as the editor loads a project: a hidden first file bringing
    // in every file.
    let others: Vec<(String, String)> = files
        .iter()
        .map(|(path, text)| (crate::code::cas_name(path).unwrap(), text.clone()))
        .collect();
    let imported: Vec<String> = others.iter().map(|(n, _)| n.clone()).collect();
    let mut bridge = Bridge::cas_with_tables(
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
    .unwrap_or_else(|e| panic!("the recipes don't load: {e}"));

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
