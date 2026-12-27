use super::*;
use crate::in3d::{In3d, Is3, Shape3};
use crate::solid3::{Body3, Collider3};
use crate::world::Transform;

fn put(world: &mut World, name: &str, is: In3d, on: Option<EntityId>) -> EntityId {
    let id = world.spawn(name, Transform::default());
    world.get_mut(id).unwrap().in3d = Some(Box::new(is));
    if on.is_some() {
        world.set_parent(id, on).unwrap();
    }
    id
}

fn area(at: V3, area: Area3) -> In3d {
    In3d {
        area: Some(Box::new(area)),
        ..In3d::at(at)
    }
}

fn tank(size: V3, full: f32) -> Area3 {
    Area3 {
        size,
        full: Some(full),
        ..Area3::default()
    }
}

fn hole(at: V3, turn: V3) -> In3d {
    In3d {
        turn,
        ..area(at, Area3::new(What::Opening))
    }
}

fn plate(at: V3, size: V3) -> In3d {
    In3d {
        shape: Some(Shape3 {
            is: Is3::Box,
            size,
            ..Shape3::default()
        }),
        collider: Some(Collider3::default()),
        ..In3d::at(at)
    }
}

fn steps(world: &mut World, seconds: f32) {
    for _ in 0..(seconds * 60.0).round() as u32 {
        world.step_bodies(1.0 / 60.0, 16.0);
    }
}

fn full(world: &World, id: EntityId) -> f32 {
    world.tank3(id).unwrap().full
}

fn change(world: &mut World, id: EntityId, change: impl FnOnce(&mut Area3)) {
    let is = world.get_mut(id).unwrap().in3d.as_deref_mut().unwrap();
    change(is.area.as_mut().unwrap());
}

#[test]
fn water_runs_from_a_tank_to_a_bath_while_its_open() {
    let mut world = World::default();
    let high = put(
        &mut world,
        "High",
        area([0.0, 2.0, 0.0], tank([2.0; 3], 0.75)),
        None,
    );
    let bath = put(
        &mut world,
        "Bath",
        area([2.0, 0.0, 0.0], tank([2.0, 4.0, 2.0], 0.0)),
        None,
    );
    let tap = put(
        &mut world,
        "Tap",
        hole([1.0, 2.1, 0.0], [0.0, 90.0, 0.0]),
        None,
    );
    change(&mut world, tap, |a| a.off = true);
    steps(&mut world, 1.0);
    assert_eq!((full(&world, high), full(&world, bath)), (0.75, 0.0));
    change(&mut world, tap, |a| a.off = false);
    assert_eq!(world.joins3(tap), Some([Some(high), Some(bath)]));
    steps(&mut world, 0.1);
    assert!(world.runs3(tap) > 0.5, "{}", world.runs3(tap));
    steps(&mut world, 20.0);
    let [a, b] = [full(&world, high) * 8.0, full(&world, bath) * 16.0];
    assert!((a + b - 6.0).abs() < 0.01, "none's lost: {a} {b}");
    let levels = [high, bath].map(|id| world.tank3(id).unwrap().level());
    assert!(
        (levels[0] - levels[1]).abs() < 0.02 || levels[0] < 2.2,
        "{levels:?}"
    );
    assert!(
        world
            .water3([2.0, 0.1, 0.0])
            .is_some_and(|at| (at - 1.4).abs() < 0.2)
    );
}

/// A ship 4 by 2 by 8 with a hold in it, on a deep sea whose surface is at 0.
fn afloat(world: &mut World) -> [EntityId; 2] {
    let sea = Area3 {
        size: [80.0, 40.0, 80.0],
        ..Area3::default()
    };
    put(world, "Sea", area([0.0, -40.0, 0.0], sea), None);
    let hull = In3d {
        body: Some(Body3 {
            weight: Some(24.0),
            ..Body3::default()
        }),
        ..plate([0.0, -0.8, 0.0], [4.0, 0.2, 8.0])
    };
    let ship = put(world, "Ship", hull, None);
    for (at, size) in [
        ([-1.9, 0.2, 0.0], [0.2, 1.8, 8.0]),
        ([1.9, 0.2, 0.0], [0.2, 1.8, 8.0]),
        ([0.0, 0.2, -3.9], [3.6, 1.8, 0.2]),
        ([0.0, 0.2, 3.9], [3.6, 1.8, 0.2]),
    ] {
        put(world, "Side", plate(at, size), Some(ship));
    }
    let hold = area([0.0, 0.2, 0.0], tank([3.6, 1.8, 7.6], 0.0));
    [ship, put(world, "Hold", hold, Some(ship))]
}

#[test]
fn a_ship_floats_by_its_hold_and_sinks_through_a_hole() {
    let mut world = World::default();
    let [ship, hold] = afloat(&mut world);
    let block = In3d {
        body: Some(Body3::default()),
        collider: Some(Collider3 {
            heavy: 0.4,
            ..Collider3::default()
        }),
        ..plate([0.0, 0.2, 0.0], [1.0, 0.5, 1.0])
    };
    let block = put(&mut world, "Cargo", block, None);
    steps(&mut world, 15.0);
    let high = |world: &World, id| world.place3(id).unwrap().at[1];
    let foot = high(&world, ship);
    assert!((foot + 0.76).abs() < 0.03, "{foot}");
    assert_eq!(full(&world, hold), 0.0, "nothing over its rim");
    // Its cargo lies dry on its floor, under the sea's level.
    let cargo = high(&world, block);
    assert!((cargo - foot - 0.2).abs() < 0.02, "{cargo} {foot}");
    let inside = world.place3(hold).unwrap().point([1.0, 0.3, 2.0]);
    assert!(inside[1] < -0.1 && world.water3(inside).is_none());
    assert_eq!(world.water3([8.0, 0.0, 0.0]), Some(0.0));
    // Saved and gone on from, it's as it was.
    let (text, _) = crate::level::write_played(&world, 0.0).unwrap();
    let mut again = crate::level::read(&text).unwrap();
    steps(&mut again, 1.0);
    assert!((high(&again, ship) - foot).abs() < 0.02);
    let leak = put(
        &mut world,
        "Leak",
        hole([1.9, 0.4, 2.0], [0.0, -90.0, 0.0]),
        Some(ship),
    );
    steps(&mut world, 10.0);
    let some = full(&world, hold);
    assert!(some > 0.05 && world.runs3(leak) > 0.1, "{some}");
    let cargo = high(&world, block);
    let level = world.tank3(hold).unwrap().level() as f32;
    assert!(
        (cargo + 0.2 - level).abs() < 0.15 || some < 0.15,
        "{cargo} {level}"
    );
    steps(&mut world, 120.0);
    assert!(high(&world, ship) < -5.0, "{}", high(&world, ship));
}

#[test]
fn a_tank_tipped_over_runs_out_but_not_one_with_a_lid() {
    for lid in [false, true] {
        let mut world = World::default();
        let tipped = In3d {
            turn: [0.0, 0.0, 90.0],
            ..area(
                [0.0, 5.0, 0.0],
                Area3 {
                    lid,
                    ..tank([2.0; 3], 0.5)
                },
            )
        };
        let tipped = put(&mut world, "Tipped", tipped, None);
        steps(&mut world, 5.0);
        let left = full(&world, tipped);
        assert!(if lid { left == 0.5 } else { left < 0.15 }, "{lid} {left}");
    }
}

#[test]
fn the_sample_harbours_ship_floats_sinks_and_the_cistern_fills_the_trough() {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../samples/harbour/main.clevel"
    );
    let mut world = crate::level::read(&std::fs::read_to_string(file).unwrap()).unwrap();
    let ids: Vec<(EntityId, String)> = world.iter().map(|(id, e)| (id, e.name.clone())).collect();
    let of = |name: &str| ids.iter().find(|(_, n)| n == name).unwrap().0;
    let holds = ["AftHold", "ForeHold"].map(of);
    steps(&mut world, 20.0);
    let up = |world: &World| world.place3(of("Ship")).unwrap().turn.0[1][1];
    let foot = world.place3(of("Ship")).unwrap().at[1];
    assert!(
        (foot + 1.0).abs() < 0.2 && up(&world) > 0.985,
        "{foot} {}",
        up(&world)
    );
    assert!(holds.iter().all(|id| full(&world, *id) < 0.001), "dry");
    assert!(
        full(&world, of("Trough")) > 0.8,
        "{}",
        full(&world, of("Trough"))
    );
    change(&mut world, of("Leak"), |a| a.off = false);
    steps(&mut world, 60.0);
    let [aft, fore] = holds.map(|id| full(&world, id));
    assert!(
        aft > 0.1 && fore > 0.1,
        "through the doorway too: {aft} {fore}"
    );
    // Pumped out with the leak shut, it's up again.
    change(&mut world, of("Leak"), |a| a.off = true);
    for id in holds {
        change(&mut world, id, |a| a.full = Some(0.0));
    }
    steps(&mut world, 15.0);
    let foot = world.place3(of("Ship")).unwrap().at[1];
    assert!((foot + 1.0).abs() < 0.35, "{foot}");
}
