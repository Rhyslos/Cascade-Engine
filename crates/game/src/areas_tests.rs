use super::*;
use crate::body::Body;
use crate::character::Character;
use crate::colliders::{Collider, NEW_BOX};
use crate::input::{Actions, Devices};

const PER_UNIT: f32 = 16.0;
const TICK: f32 = 1.0 / 60.0;

fn zone(world: &mut World, at: [f32; 2], size: [f32; 2], area: ZoneArea) -> EntityId {
    let id = world.spawn("Area", Transform::at(at));
    world.get_mut(id).unwrap().zone = Some(Zone {
        shape: ZoneShape::Box {
            size,
            offset: [0.0, 0.0],
        },
        area: Some(Box::new(area)),
        ..Zone::default()
    });
    id
}

fn still(world: &mut World, at: [f32; 2], size: [f32; 2]) -> EntityId {
    let id = world.spawn("Wall", Transform::at(at));
    let offset = [0.0, 0.0];
    let shape = crate::colliders::Shape::Box { size, offset };
    world.get_mut(id).unwrap().collider = Some(Collider::solid(shape));
    id
}

fn loose(world: &mut World, at: [f32; 2]) -> EntityId {
    let id = still(world, at, [1.0, 1.0]);
    let entity = world.get_mut(id).unwrap();
    entity.collider.as_mut().unwrap().turns = true;
    entity.body = Some(Box::<Body>::default());
    id
}

fn hero(world: &mut World, at: [f32; 2], top_down: bool) -> EntityId {
    let id = world.spawn("Hero", Transform::at(at));
    let entity = world.get_mut(id).unwrap();
    entity.collider = Some(Collider::solid(NEW_BOX));
    entity.character = Some(Box::new(Character {
        top_down,
        ..Character::default()
    }));
    id
}

fn run(world: &mut World, ticks: u32, keys: &[&str]) {
    let mut devices = Devices::default();
    for key in keys {
        devices.set(key, true);
    }
    for _ in 0..ticks {
        world.step_bodies(TICK, PER_UNIT);
        let frame = devices.sample(&Actions::default());
        world.run_characters(&frame, TICK, PER_UNIT, 0.0);
    }
}

fn place(world: &World, id: EntityId) -> [f32; 2] {
    world.world_transform(id).unwrap().position
}

fn area_of(world: &mut World, id: EntityId) -> &mut ZoneArea {
    let zone = world.get_mut(id).unwrap().zone.as_mut().unwrap();
    zone.area.as_deref_mut().unwrap()
}

#[test]
fn an_area_s_gravity_lifts_and_lets_go_of_what_sleeps_in_it() {
    let mut world = World::default();
    still(&mut world, [0.0, -0.5], [40.0, 1.0]);
    let one = loose(&mut world, [0.0, 0.5]);
    let away = loose(&mut world, [10.0, 0.5]);
    run(&mut world, 120, &[]);
    assert!(world.get(one).unwrap().body.as_ref().unwrap().asleep);
    let up = ZoneArea::new(What::Gravity);
    let lift = zone(&mut world, [0.0, 5.0], [4.0, 60.0], up);
    run(&mut world, 60, &[]);
    assert!(place(&world, one)[1] > 3.0, "it wakes and rises");
    assert!(place(&world, away)[1] < 0.6);
    // Weightless, it hangs, and sleeps; switched off, it falls.
    area_of(&mut world, lift).way = [0.0, 0.0];
    world.set_speed(one, Some([0.0, 0.0]), Some(0.0), PER_UNIT);
    run(&mut world, 120, &[]);
    let high = place(&world, one)[1];
    let body = world.get(one).unwrap().body.as_ref().unwrap();
    assert!(high > 3.0 && body.asleep, "{high} {body:?}");
    area_of(&mut world, lift).off = true;
    run(&mut world, 120, &[]);
    assert!(place(&world, one)[1] < 0.6);
}

#[test]
fn of_two_gravities_the_one_that_goes_first_is_felt_and_added_ones_add() {
    let mut world = World::default();
    let one = loose(&mut world, [0.0, 0.0]);
    let low = ZoneArea {
        way: [5.0, 0.0],
        ..ZoneArea::new(What::Gravity)
    };
    let high = ZoneArea {
        way: [0.0, 7.0],
        first: 1,
        ..low.clone()
    };
    let more = ZoneArea {
        way: [1.0, 0.0],
        adds: true,
        ..low.clone()
    };
    for area in [low, high, more] {
        zone(&mut world, [0.0, 0.0], [100.0, 100.0], area);
    }
    let (gravity, _) = world.felt_there(one, PER_UNIT);
    assert!(
        (gravity[0] - 1.0).abs() < 0.01 && (gravity[1] - 7.0).abs() < 0.01,
        "{gravity:?}"
    );
    run(&mut world, 60, &[]);
    let ([vx, vy], _) = world.speed_of(one).unwrap();
    assert!(
        (vx - 1.0).abs() < 0.1 && (vy - 7.0).abs() < 0.1,
        "{vx} {vy}"
    );
}

#[test]
fn a_magnet_takes_only_what_s_tagged_or_made_of_it() {
    let mut world = World::default();
    world.set_gravity([0.0, 0.0]);
    let (plain, tagged) = (
        loose(&mut world, [3.0, 0.0]),
        loose(&mut world, [-3.0, 0.0]),
    );
    world.get_mut(tagged).unwrap().tags.push("Iron".to_string());
    let magnet = ZoneArea {
        tags: vec!["Iron".to_string()],
        at: [0.0, 0.0],
        reach: 0.0,
        ..ZoneArea::new(What::Pull)
    };
    zone(&mut world, [0.0, 0.0], [20.0, 20.0], magnet);
    run(&mut world, 15, &[]);
    assert!((place(&world, plain)[0] - 3.0).abs() < 0.001);
    assert!(place(&world, tagged)[0] > -2.0);
}

#[test]
fn a_hero_is_blown_floats_swims_and_hangs_in_an_updraft() {
    let mut world = World::default();
    world.set_full_movement(true);
    still(&mut world, [0.0, -0.5], [200.0, 1.0]);
    let one = hero(&mut world, [0.0, 0.0], false);
    run(&mut world, 30, &[]);
    let wind = zone(
        &mut world,
        [0.0, 5.0],
        [60.0, 12.0],
        ZoneArea::new(What::Wind),
    );
    run(&mut world, 60, &[]);
    let blown = place(&world, one)[0];
    assert!((0.5..3.0).contains(&blown), "standing in the wind: {blown}");
    area_of(&mut world, wind).off = true;
    run(&mut world, 60, &[]);
    let calm = place(&world, one)[0];
    run(&mut world, 60, &[]);
    assert!(
        (place(&world, one)[0] - calm).abs() < 0.01,
        "it lets go of him"
    );
    // Water: he floats at its top, and swims up with a jump.
    let pool = zone(
        &mut world,
        [60.0, 4.0],
        [20.0, 8.0],
        ZoneArea::new(What::Water),
    );
    *world.place_mut(one).unwrap() = Transform::at([60.0, 1.0]);
    run(&mut world, 300, &[]);
    let (_, under) = world.felt_there(one, PER_UNIT);
    let floats = place(&world, one)[1];
    assert!(
        (0.5..0.8).contains(&under) && floats > 6.8,
        "{under} {floats}"
    );
    area_of(&mut world, pool).heavy = 0.8;
    run(&mut world, 240, &[]);
    assert!(place(&world, one)[1] < 0.1, "lighter water lets him sink");
    run(&mut world, 1, &["Space"]);
    run(&mut world, 10, &["Space"]);
    assert!(place(&world, one)[1] > 0.6, "a stroke");
    let up = ZoneArea {
        way: [0.0, 16.0],
        strength: 2.0,
        ..ZoneArea::new(What::Wind)
    };
    zone(&mut world, [-60.0, 10.0], [6.0, 20.0], up);
    *world.place_mut(one).unwrap() = Transform::at([-60.0, 1.0]);
    run(&mut world, 60, &[]);
    assert!(place(&world, one)[1] > 3.0, "the draught lifts him");
}

#[test]
fn someone_seen_from_above_is_carried_by_a_current() {
    let mut world = World::default();
    let one = hero(&mut world, [0.0, 0.0], true);
    let river = ZoneArea {
        way: [4.0, 0.0],
        ..ZoneArea::new(What::Water)
    };
    zone(&mut world, [0.0, 0.0], [100.0, 10.0], river);
    run(&mut world, 60, &[]);
    let [x, _] = place(&world, one);
    assert!(x > 0.8, "{x}");
}

#[test]
fn a_blast_pushes_what_it_reaches_and_walls_shelter() {
    let mut world = World::default();
    world.set_gravity([0.0, 0.0]);
    let near = loose(&mut world, [2.0, 0.0]);
    let far = loose(&mut world, [-4.0, 0.0]);
    let out = loose(&mut world, [0.0, 9.0]);
    let behind = loose(&mut world, [0.0, -4.0]);
    still(&mut world, [0.0, -2.0], [4.0, 0.5]);
    let who = hero(&mut world, [0.0, 3.0], false);
    world.step_bodies(TICK, PER_UNIT);
    let pushed = world.blast([0.0, 0.0], 6.0, 20.0, true, PER_UNIT);
    assert_eq!(pushed.len(), 3, "{pushed:?}");
    let speed = |world: &World, id| length(world.speed_of(id).unwrap().0);
    assert!(speed(&world, near) > speed(&world, far) && speed(&world, far) > 1.0);
    assert!(speed(&world, out) == 0.0 && speed(&world, behind) == 0.0);
    assert!(world.get(who).unwrap().character.as_ref().unwrap().moving[1] > 1.0);
    assert!(
        world
            .blast([0.0, 0.0], 6.0, 20.0, false, PER_UNIT)
            .contains(&behind)
    );
}

#[test]
fn an_area_is_saved_with_its_zone() {
    let mut world = World::default();
    let area = ZoneArea {
        varies: 0.5,
        tags: vec!["Iron".to_string()],
        first: 3,
        ..ZoneArea::new(What::Pull)
    };
    zone(&mut world, [1.0, 2.0], [3.0, 4.0], area.clone());
    let text = crate::level::write(&world);
    let back = crate::level::read(&text).unwrap();
    let (_, entity) = back.iter().next().unwrap();
    assert_eq!(entity.zone.as_ref().unwrap().area.as_deref(), Some(&area));
    let broken = text.replace("varies = 0.5", "varies = 9.0");
    assert!(crate::level::read(&broken).unwrap_err().0.contains("gusts"));
}

#[test]
fn a_gust_goes_smoothly_between_nothing_and_all() {
    let mut last = gust(3, 0.0);
    let (mut least, mut most) = (1.0_f32, 0.0_f32);
    for n in 1..5_000 {
        let now = gust(3, f64::from(n) * 0.01);
        assert!((now - last).abs() < 0.02);
        (least, most) = (least.min(now), most.max(now));
        last = now;
    }
    assert!(least < 0.1 && most > 0.9, "{least} {most}");
}

#[test]
fn areas_kept_as_looked_at_are_as_looked_at_anew_whatever_changes() {
    let mut random = crate::random::Random::new(11);
    for _ in 0..30 {
        let mut world = World::default();
        let mut all: Vec<EntityId> = Vec::new();
        for step in 0..60 {
            let any = |random: &mut crate::random::Random| {
                (!all.is_empty()).then(|| all[random.int(0, all.len() as i64 - 1) as usize])
            };
            let (one, two) = (any(&mut random), any(&mut random));
            let far = random.int(-9, 9) as f32;
            match (random.int(0, 9), one, two) {
                (0..=2, ..) | (_, None, _) => {
                    let does = What::ALL[random.int(0, 4) as usize];
                    let id = zone(&mut world, [far, 0.0], [4.0, 4.0], ZoneArea::new(does));
                    if random.int(0, 2) == 0 {
                        world.get_mut(id).unwrap().zone = None;
                    }
                    all.push(id);
                }
                (3, Some(one), _) => world.place_mut(one).unwrap().position[1] = far,
                (4, Some(one), two) => drop(world.set_parent(one, two)),
                (5, Some(one), _) => {
                    world.despawn(one);
                    all.retain(|id| world.get(*id).is_some());
                }
                (6, Some(one), _) => {
                    let zone = world.get_mut(one).unwrap().zone.as_mut();
                    if let Some(area) = zone.and_then(|z| z.area.as_deref_mut()) {
                        area.off = !area.off;
                        area.first = far as i32;
                    }
                }
                (7, Some(one), _) => {
                    let made = ZoneArea::new(What::Pull);
                    let zone = world.get_mut(one).unwrap().zone.get_or_insert_default();
                    zone.area = zone.area.is_none().then(|| Box::new(made));
                }
                // More than are listed one by one.
                (8, ..) => (0..70).for_each(|_| {
                    world.spawn("Leaf", Transform::default());
                }),
                _ => world.step_bodies(TICK, PER_UNIT).0.clear(),
            }
            let mut anew = world.clone();
            anew.areas = KnownAreas::default();
            assert_eq!(world.know_areas(), anew.know_areas(), "{step}");
            assert_eq!(world.areas.known, anew.areas.known, "{step}");
            let ids = |world: &mut World| -> Vec<(EntityId, String)> {
                let now = world.areas_now();
                now.iter()
                    .map(|p| (p.id, format!("{:?}", p.area)))
                    .collect()
            };
            assert_eq!(ids(&mut world), ids(&mut anew), "{step}");
        }
    }
}

#[test]
fn a_magnet_is_counted_in_the_gravity_of_what_it_pulls() {
    let mut world = World::default();
    let materials = crate::materials::Material::ready_made();
    world.set_materials(crate::materials::Materials::new(&materials));
    let magnet = ZoneArea {
        material: "Metal".into(),
        ..ZoneArea::new(What::Pull)
    };
    zone(&mut world, [0.0, 0.0], [8.0, 8.0], magnet);
    let [plain, metal] = ["", "Metal"].map(|made_of| {
        let one = loose(&mut world, [0.0, -2.0]);
        let collider = world.get_mut(one).unwrap().collider.as_mut().unwrap();
        collider.surface = Some(Box::new(crate::colliders::Surface {
            material: made_of.into(),
            ..Default::default()
        }));
        world.felt_there(one, PER_UNIT).0[1]
    });
    assert!(plain == -50.0 && metal > plain + 10.0, "{plain} {metal}");
}
