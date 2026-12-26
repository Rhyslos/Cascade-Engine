//! The recipes in docs/recipes.md and docs/farming-recipes.md, checked:
//! every file of each loaded together, as a game would, and a level that
//! uses them all played.

use crate::bridge::{Bridge, Names};
use crate::colliders::{Collider, NEW_BOX};
use crate::input::Frame;
use crate::world::{EntityId, Transform, World};
use crate::zones::{Zone, ZoneShape};
use std::collections::BTreeMap;

/// Each file in docs/recipes.md: its name (from its first line) and text.
fn recipes() -> Vec<(String, String)> {
    files_in(include_str!("../../../docs/recipes.md"))
}

/// Each file in `docs`, a page of recipes.
fn files_in(docs: &str) -> Vec<(String, String)> {
    let docs = docs.replace("\r\n", "\n");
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
        zones: false,
        area: None,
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

/// The farming recipes loaded with the tables they name and `test`'s code.
fn farm(test: &str) -> Bridge {
    use crate::tiles::ValueKind;
    let table = |text: &str| crate::tables::read(text).unwrap();
    let tables = [
        ("Crops", "format = 1\nrow = \"Crop\"\ncolumns = [{ name = \"days\", kind = \"whole\" }, { name = \"item\", kind = \"words\" }]\nrows = [[\"Turnip\", 2, \"Turnip\"]]\n"),
        ("Items", "format = 1\nrow = \"Item\"\ncolumns = [{ name = \"name\", kind = \"words\" }, { name = \"price\", kind = \"whole\" }, { name = \"stack\", kind = \"whole\" }]\nrows = [[\"Turnip\", \"Turnip\", 40, 10], [\"Seeds\", \"Turnip seeds\", 5, 99]]\n"),
        ("Stops", "format = 1\nrow = \"Stop\"\ncolumns = [{ name = \"who\", kind = \"words\" }, { name = \"hour\", kind = \"whole\" }, { name = \"place\", kind = \"words\" }]\nrows = [[\"M0\", \"Mira\", 0, \"Home\"], [\"M9\", \"Mira\", 9, \"Pond\"]]\n"),
    ]
    .map(|(name, text)| (name.to_string(), table(text)));
    let names = Names {
        cell_values: vec![
            ("Tilled".into(), ValueKind::YesNo),
            ("Watered".into(), ValueKind::YesNo),
            ("Days".into(), ValueKind::Number),
            ("Crop".into(), ValueKind::Words),
        ],
        ..Names::default()
    };
    let others: Vec<(String, String)> = files_in(include_str!("../../../docs/farming-recipes.md"))
        .iter()
        .map(|(path, text)| (crate::code::cas_name(path).unwrap(), text.clone()))
        .chain([("test".to_string(), test.to_string())])
        .collect();
    let imported: Vec<String> = others.iter().map(|(n, _)| n.clone()).collect();
    Bridge::cas_with_tables(
        &crate::code::root(&imported),
        crate::code::ROOT,
        1,
        &[],
        BTreeMap::new(),
        &["Grass".to_string()],
        &names,
        &tables,
        &others,
    )
    .unwrap_or_else(|e| panic!("the recipes don't load: {e}"))
}

#[test]
fn the_farming_recipes_load_together_and_play_some_days() {
    let mut bridge = farm(
        r#"import World, Entity, Item, Crop from "game";
import Today, NewDay from "calendar";
import Field from "crops";
import Mine from "inventory";
import Shop from "shop";
import Fond from "friends";
single module Test {
    int ticks: 0;
    link NewDay: heard;
    method heard(int day) { print("day {day}, a {Today.calendar().weekday()}"); }
    update {
        ticks +: 1;
        is ticks == 2? then { play(); }
        is ticks == 3? then { Today.calendar().hour: 10; trade(); }
    }
    method play() {
        Field field: World.having(Field)[0].get(Field);
        print("{field.till([0, 0])} {field.till([0, 0])} {field.till([9, 9])}");
        print("{field.plant([0, 0], Crop.Turnip)} {field.plant([1, 0], Crop.Turnip)}");
        loop (int n in 1..2) {
            print("ripe: {field.pick([0, 0]) != nothing}");
            field.water([0, 0]);
            Today.calendar().nextDay();
        }
        print("picked {field.pick([0, 0])} {field.pick([0, 0]) == nothing}");
        Today.calendar().day: 85;
        print("{Today.calendar().season()} {Today.calendar().year()}");
        Today.calendar().day: 113;
        print("{Today.calendar().season()} {Today.calendar().year()}");
    }
    method trade() {
        Shop shop: World.having(Shop)[0].get(Shop);
        Mine.bag().gold: 20;
        print("{shop.buy(Item.Seeds, 3)} {shop.buy(Item.Seeds, 3)} {Mine.bag().gold}");
        print("{Mine.bag().add(Item.Turnip, 25)} {Mine.bag().lines().join(", ")}");
        print("{Mine.bag().add(Item.Turnip, 90)} {shop.sell(Item.Turnip, 5)} {Mine.bag().gold}");
        Fond.friends().talk("Mira");
        Fond.friends().talk("Mira");
        print("{Fond.friends().give("Mira", Item.Turnip, true)} {Fond.friends().give("Mira", Item.Turnip, true)}");
        print("{Fond.friends().hearts("Mira")} {Fond.friends().hearts("Tom")} {Mine.bag().count(Item.Turnip)}");
        Today.calendar().hour: 20;
        print("{shop.sell(Item.Turnip, 1)}");
        Today.calendar().hour: 10;
    }
}
end
"#,
    );
    let mut world = World::default();
    let player = world.spawn("Player", Transform::default());
    let ground = world.spawn("Ground", Transform::default());
    let mut map = crate::tiles::TileMap::new("t", [16, 16]);
    for cell in (0..8).flat_map(|x| (0..3).map(move |y| (x, y))) {
        map.set(cell, Some("Grass"));
    }
    world.get_mut(ground).unwrap().tiles = Some(Box::new(map));
    let mira = world.spawn("Mira", Transform::default());
    let called = |name: &str| {
        let value = crate::code::Saved::Text(name.to_string());
        vec![("called".to_string(), crate::code::Type::Text, value)]
    };
    for (name, at) in [("Home", [0.5, 0.5]), ("Pond", [6.5, 2.5])] {
        let place = world.spawn(name, Transform::at(at));
        bridge.put_on_with(place, "Place", called(name));
    }
    for module in ["Calendar", "Bag", "Friends", "Shop"] {
        bridge.put_on(player, module);
    }
    bridge.put_on(ground, "Field");
    bridge.put_on_with(mira, "Villager", called("Mira"));
    let play = |bridge: &mut Bridge, world: &mut World, tick: u64| {
        bridge
            .tick(world, &Frame::default(), tick)
            .unwrap_or_else(|e| panic!("tick {tick}: {e}"));
    };
    for tick in 1..=2 {
        play(&mut bridge, &mut world, tick);
    }
    assert_eq!(world.local(mira).unwrap().position, [0.5, 0.5]);
    for tick in 3..=300 {
        play(&mut bridge, &mut world, tick);
    }
    assert_eq!(
        world.local(mira).unwrap().position,
        [6.5, 2.5],
        "by the pond from 9"
    );
    let said = bridge.take_printed();
    assert_eq!(
        said,
        [
            "true false false",
            "true false",
            "ripe: false",
            "day 2, a Tuesday",
            "ripe: false",
            "day 3, a Wednesday",
            "picked Turnip true",
            "Winter 1",
            "Springtime 2",
            "true false 5",
            "true Turnip x25, Turnip seeds x3",
            "false true 105",
            "true false",
            "1 0 19",
            "false",
        ],
        "{said:#?}"
    );
}
