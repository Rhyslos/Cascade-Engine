use super::*;
use crate::in3d::{In3d, Is3, Shape3, first_level};
use crate::kinds::Kind;
use crate::solid3::{Body3, Collider3};
use crate::world::{EntityId, Transform, World};

fn put(world: &mut World, name: &str, is: In3d) -> EntityId {
    let id = world.spawn(name, Transform::default());
    world.get_mut(id).unwrap().in3d = Some(Box::new(is));
    id
}

fn area(at: V3, area: Area3) -> In3d {
    In3d {
        area: Some(Box::new(area)),
        ..In3d::at(at)
    }
}

/// Half as high as it's wide: as wide as it's high, it would float on a corner.
fn crate_of(heavy: f32, at: V3) -> In3d {
    In3d {
        shape: Some(Shape3 {
            is: Is3::Box,
            size: [1.0, 0.5, 1.0],
            ..Shape3::default()
        }),
        collider: Some(Collider3 {
            heavy,
            ..Collider3::default()
        }),
        body: Some(Body3::default()),
        ..In3d::at(at)
    }
}

fn steps(world: &mut World, seconds: f32) {
    for _ in 0..(seconds * 60.0).round() as u32 {
        world.step_bodies(1.0 / 60.0, 16.0);
    }
}

fn high(world: &World, id: EntityId) -> f32 {
    world.place3(id).unwrap().at[1]
}

#[test]
fn a_crate_floats_in_a_pool_until_its_water_is_let_out() {
    let mut world = first_level();
    let pool = put(&mut world, "Pool", area([0.0; 3], Area3::default()));
    let light = put(&mut world, "Light", crate_of(0.5, [0.0, 4.0, 0.0]));
    let heavy = put(&mut world, "Heavy", crate_of(2.5, [2.0, 4.0, 0.0]));
    let dry = put(&mut world, "Dry", crate_of(0.5, [8.0, 4.0, 0.0]));
    steps(&mut world, 12.0);
    assert!((high(&world, light) - 2.75).abs() < 0.03, "half under 3");
    assert!(high(&world, heavy).abs() < 0.03, "on the bottom");
    assert!(high(&world, dry).abs() < 0.03, "beside it");
    let water = |world: &mut World, change: &dyn Fn(&mut In3d)| {
        let mut is = world.in3d(pool).unwrap().clone();
        change(&mut is);
        world.get_mut(pool).unwrap().in3d = Some(Box::new(is));
    };
    // Lower, then none at all: what slept in it wakes.
    water(&mut world, &|is| is.position[1] = -1.0);
    steps(&mut world, 8.0);
    assert!((high(&world, light) - 1.75).abs() < 0.03);
    water(&mut world, &|is| is.area.as_mut().unwrap().off = true);
    steps(&mut world, 3.0);
    assert!(high(&world, light).abs() < 0.03);
    water(&mut world, &|is| is.area.as_mut().unwrap().off = false);
    steps(&mut world, 8.0);
    assert!((high(&world, light) - 1.75).abs() < 0.03);
    world.despawn(pool);
    steps(&mut world, 3.0);
    assert!(high(&world, light).abs() < 0.03);
}

#[test]
fn each_kind_of_area_does_what_it_says_the_way_its_entity_is_turned() {
    let mut world = World::default();
    let far = |n: usize| 30.0 * n as f32;
    let all = [What::Wind, What::Gravity, What::Pull, What::Slow];
    let ids: Vec<EntityId> = all
        .into_iter()
        .enumerate()
        .map(|(n, does)| {
            let mut room = area([far(n), 0.0, 0.0], Area3::new(does));
            room.turn = [0.0, 90.0, 0.0];
            put(&mut world, does.name(), room);
            let mut one = crate_of(0.05, [far(n), 2.5, 0.0]);
            if does == What::Wind {
                one.body.as_mut().unwrap().gravity = 0.0;
            }
            put(&mut world, "One", one)
        })
        .collect();
    steps(&mut world, 0.4);
    let going = |n: usize| {
        let body = world.in3d(ids[n]).unwrap().body.clone();
        body.unwrap().going.unwrap().moving
    };
    let [x, _, z] = going(0);
    assert!(x > 1.0 && z.abs() < 0.01, "wind goes its way, turned");
    assert!((going(1)[1] - 2.0).abs() < 0.05, "falls up");
    let [_, y, _] = world.place3(ids[2]).unwrap().at;
    assert!((1.5..3.0).contains(&y), "held up near the middle: {y}");
    assert!(going(3)[1] > -6.0, "slowed: {:?}", going(3));
}

#[test]
fn an_area_is_kept_in_the_level_and_one_that_cant_be_is_refused() {
    let mut world = World::default();
    let wanted = area(
        [1.0, 0.0, 2.0],
        Area3 {
            way: [1.5, 0.0, 0.0],
            heavy: 1.2,
            ..Area3::default()
        },
    );
    let id = put(&mut world, "River", wanted.clone());
    assert_eq!(world.having(Kind::Area3), [id]);
    let again = crate::level::read(&crate::level::write(&world)).unwrap();
    let river = again.having(Kind::Area3)[0];
    assert_eq!(again.in3d(river), Some(&wanted));
    let bad = |change: fn(&mut Area3)| {
        let mut area = Area3::default();
        change(&mut area);
        area3_problem(&area).is_some()
    };
    assert!(!bad(|_| {}));
    assert!(bad(|a| a.size[1] = 0.0));
    assert!(bad(|a| a.heavy = f32::NAN));
    assert!(bad(|a| a.way[2] = 1.0e9));
    assert!(bad(|a| a.colour[0] = 2.0));
}

#[test]
fn in_the_sample_pool_each_floats_as_deep_as_it_weighs() {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../samples/pool/main.clevel"
    );
    let mut world = crate::level::read(&std::fs::read_to_string(file).unwrap()).unwrap();
    let ids: Vec<(EntityId, String)> = world.iter().map(|(id, e)| (id, e.name.clone())).collect();
    let of = |name: &str| ids.iter().find(|(_, n)| n == name).unwrap().0;
    steps(&mut world, 60.0);
    // Wood as high as it's wide floats on an edge, as it does.
    for (name, heavy) in [("Cork", 0.2), ("Ice", 0.92)] {
        let [low, top] = world.box3(of(name)).unwrap().map(|p| p[1]);
        let under = (3.0 - low) / (top - low);
        assert!((under - heavy).abs() < 0.03, "{name}: {under}");
    }
    for name in ["Brick", "Stone"] {
        let [low, _] = world.box3(of(name)).unwrap();
        assert!(low[1].abs() < 0.05, "{name}: {low:?}");
    }
    for (id, name) in &ids {
        let going = world.in3d(*id).and_then(|is| is.body.as_ref()?.going);
        assert!(going.is_none_or(|g| g.asleep), "{name}: {going:?}");
        if name.starts_with("Plank") {
            let up = world.place3(*id).unwrap().turn.0[1][1];
            assert!(up.abs() > 0.99, "{name} lies flat: {up}");
        }
    }
}

#[test]
fn an_area_is_felt_and_notices_only_on_its_layers_and_in_its_ball() {
    let mut world = first_level();
    let lifts = Area3 {
        size: [4.0; 3],
        way: [0.0, 10.0, 0.0],
        layers: 0b10,
        ball: true,
        ..Area3::new(What::Gravity)
    };
    let lifts = put(&mut world, "Lifts", area([0.0, 0.0, 0.0], lifts));
    let ids = [
        ([0.0, 1.0, 0.0], 0b10),
        ([0.8, 1.0, 0.8], 1),
        ([1.8, 0.0, 1.8], 0b10),
    ]
    .map(|(at, on)| {
        let mut is = crate_of(1.0, at);
        is.shape.as_mut().unwrap().size = [0.4; 3];
        is.collider.as_mut().unwrap().layers = on | 0b1;
        if on == 1 {
            is.collider.as_mut().unwrap().layers = 1;
        }
        put(&mut world, "Crate", is)
    });
    let inside: Vec<_> = world.inside(16.0).into_iter().collect();
    assert_eq!(
        inside,
        [(lifts, ids[0])],
        "not in a corner, nor on another layer"
    );
    steps(&mut world, 0.4);
    assert!(high(&world, ids[0]) > 1.4);
    assert!(high(&world, ids[1]) < 0.2 && high(&world, ids[2]) < 0.02);
    // Switched off, nobody's in it.
    let is = world.get_mut(lifts).unwrap().in3d.as_deref_mut().unwrap();
    is.area.as_mut().unwrap().off = true;
    assert!(world.inside(16.0).is_empty());
}

#[test]
fn a_crate_rides_waves_that_go_on_as_they_were_from_a_saved_game() {
    let mut world = World::default();
    let sea = Area3 {
        size: [80.0, 6.0, 80.0],
        waves: 0.5,
        heading: 90.0,
        ..Area3::default()
    };
    let sea = put(&mut world, "Sea", area([0.0, -6.0, 0.0], sea));
    let boat = put(&mut world, "Boat", crate_of(0.5, [0.0, -0.2, 0.0]));
    let (mut most, mut off) = (0.0_f32, 0.0_f32);
    for tick in 0..900 {
        steps(&mut world, 1.0 / 60.0);
        let at = world.place3(boat).unwrap().at;
        let water = world.water3(at).unwrap();
        if tick > 200 {
            most = most.max(water.abs());
            off = off.max((at[1] + 0.25 - water).abs());
        }
    }
    assert!(most > 0.2 && most <= 0.5, "{most}");
    assert!(off < 0.35, "it stays by the surface: {off}");
    assert_eq!(world.water3([50.0, 0.0, 0.0]), None, "past its side");
    // They go to the right, as told: what's there now is there later on.
    let (text, _) = crate::level::write_played(&world, 0.0).unwrap();
    let mut again = crate::level::read(&text).unwrap();
    let at = [3.0, 0.0, 4.0];
    let off = again.water3(at).unwrap() - world.water3(at).unwrap();
    assert!(off.abs() < 0.03, "{off}");
    steps(&mut again, 0.5);
    steps(&mut world, 0.5);
    // But for the ripples, which aren't kept.
    let off = again.water3(at).unwrap() - world.water3(at).unwrap();
    assert!(off.abs() < 0.03, "{off}");
    let calm = world.get_mut(sea).unwrap().in3d.as_mut().unwrap();
    calm.area.as_mut().unwrap().waves = 0.0;
    assert!(world.water3(at).unwrap().abs() < 0.03);
}

#[test]
fn a_splash_plays_its_moment_once_and_ripples_go_out_that_code_may_stir_too() {
    let mut world = World::default();
    let pool = Area3 {
        size: [20.0, 4.0, 20.0],
        splash: "splashes".into(),
        ..Area3::default()
    };
    let pool = put(&mut world, "Pool", area([0.0, -4.0, 0.0], pool));
    let boat = put(&mut world, "Boat", crate_of(0.5, [6.0, -0.25, 0.0]));
    steps(&mut world, 1.0);
    assert!(
        world.take_felt(1).is_empty(),
        "what lies in it doesn't splash"
    );
    assert!(!world.sea3(pool, 0.0).unwrap().is_stirred());
    let falls = put(&mut world, "Falls", crate_of(0.5, [0.0, 3.0, 0.0]));
    let mut told = Vec::new();
    for tick in 0..120 {
        steps(&mut world, 1.0 / 60.0);
        told.extend(world.take_felt(1000 * (tick + 1)));
    }
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!((told[0].moment.as_str(), told[0].on), ("splashes", falls));
    let sea = world.sea3(pool, 0.0).unwrap();
    assert!(sea.is_stirred());
    let highest = (0..40).map(|n| sea.high(0.2 * n as f32, 1.0).0.abs());
    assert!(highest.fold(0.0, f32::max) > 0.02);
    // Under the boat, by hand: it's lifted.
    let was = high(&world, boat);
    let at = world.place3(boat).unwrap().at;
    assert!(world.stir_water3([at[0], 0.0, at[2]], 1.5, 1.0));
    let lifted = (0..20).map(|_| {
        steps(&mut world, 1.0 / 60.0);
        high(&world, boat) - was
    });
    let lifted = lifted.fold(0.0, f32::max);
    assert!(lifted > 0.02, "{lifted}");
    assert!(!world.stir_water3([0.0, 9.0, 0.0], 1.0, 1.0), "over it");
}

#[test]
fn whats_under_water_is_known_and_how_water_looks_is_kept() {
    let mut world = World::default();
    let id = world.spawn("Sea", crate::world::Transform::default());
    let area = Area3 {
        clear: 12.0,
        ripples: 0.0,
        ..Area3::default()
    };
    world.get_mut(id).unwrap().in3d = Some(Box::new(crate::in3d::In3d {
        area: Some(Box::new(area)),
        ..Default::default()
    }));
    let clear = |at| world.under_water3(at).map(|area| area.clear);
    assert_eq!(clear([0.0, 1.0, 0.0]), Some(12.0));
    assert_eq!(clear([0.0, 3.5, 0.0]), None);
    assert_eq!(clear([6.0, 1.0, 0.0]), None);
    assert_eq!(clear([0.0, -0.5, 0.0]), None);
    let text = crate::level::write(&world);
    assert!(
        text.contains("clear = 12") && !text.contains("foam"),
        "{text}"
    );
    let wrong = Area3 {
        foam: 2.0,
        ..Area3::default()
    };
    assert!(area3_problem(&wrong).is_some());
}
