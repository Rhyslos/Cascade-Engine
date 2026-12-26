use super::*;
use crate::body::Body;
use crate::colliders::{NEW_BOX, Shape};
use crate::tiles::{Tile, TileMap};
use crate::world::Transform;

const PER_UNIT: f32 = 16.0;
const TICK: f32 = 1.0 / 60.0;

fn material(name: &str) -> Material {
    Material {
        name: name.to_string(),
        ..Material::default()
    }
}

fn of(name: &str) -> Option<Box<Surface>> {
    Some(Box::new(Surface {
        material: name.to_string(),
        ..Surface::default()
    }))
}

fn floor(world: &mut World, made_of: &str) -> EntityId {
    let id = world.spawn("Floor", Transform::at([0.0, -0.5]));
    world.get_mut(id).unwrap().collider = Some(Collider {
        surface: of(made_of),
        ..Collider::solid(Shape::Box {
            size: [80.0, 1.0],
            offset: [0.0, 0.0],
        })
    });
    id
}

fn thing(world: &mut World, at: [f32; 2], shape: Shape, made_of: &str) -> EntityId {
    let id = world.spawn("Thing", Transform::at(at));
    let entity = world.get_mut(id).unwrap();
    entity.collider = Some(Collider {
        surface: of(made_of),
        turns: true,
        ..Collider::solid(shape)
    });
    entity.body = Some(Box::default());
    id
}

const BALL: Shape = Shape::Circle {
    radius: 0.5,
    offset: [0.0, 0.0],
};

fn place(world: &World, id: EntityId) -> [f32; 2] {
    world.world_transform(id).unwrap().position
}

#[test]
fn a_ball_bounces_back_to_the_height_its_bounce_says() {
    for bounce in [0.3, 0.5, 0.75, 0.9] {
        let mut world = World::default();
        world.set_materials(Materials::new(&[Material {
            bounce,
            wins: true,
            ..material("Rubber")
        }]));
        floor(&mut world, "");
        let ball = thing(&mut world, [0.0, 5.5], BALL, "Rubber");
        world.get_mut(ball).unwrap().body = Some(Box::new(Body::default()));
        let (mut hit, mut highest) = (false, 0.0_f32);
        let mut last = 5.5;
        for _ in 0..240 {
            world.step_bodies(TICK, PER_UNIT);
            let y = place(&world, ball)[1];
            if hit && y < last {
                break;
            }
            hit |= y > last;
            if hit {
                highest = highest.max(y - 0.5);
            }
            last = y;
        }
        let said = 5.0 * bounce * bounce;
        assert!(
            (highest - said).abs() < 0.05 * 5.0,
            "bounce {bounce} came back to {highest}, not {said}"
        );
    }
}

#[test]
fn a_settled_pile_is_silent_and_a_falling_one_is_heard_now_and_then() {
    let mut world = World::default();
    let hits = ["soft", "middling", "hard"].map(String::from);
    world.set_materials(Materials::new(&[Material {
        hits,
        slides: "scrape".into(),
        ..material("Wood")
    }]));
    floor(&mut world, "Wood");
    for n in 0..40 {
        let at = [(n % 5) as f32 * 1.1 - 2.0, 1.0 + (n / 5) as f32 * 1.6];
        thing(&mut world, at, NEW_BOX, "Wood");
    }
    let mut heard = Vec::new();
    for tick in 0..900 {
        world.step_bodies(TICK, PER_UNIT);
        heard.extend(world.take_felt(tick).into_iter().map(|h| (tick, h.moment)));
    }
    assert!(heard.len() >= 4, "{heard:?}");
    // Never more often than every few ticks, however many land at once.
    assert!(heard.windows(2).all(|w| w[1].0 >= w[0].0 + HIT_APART));
    let late = heard.iter().filter(|(tick, _)| *tick > 600).count();
    assert_eq!(late, 0, "a pile at rest is silent: {heard:?}");
    assert!(world.sliding.is_empty(), "{:?}", world.sliding);
}

#[test]
fn a_harder_hit_plays_a_harder_moment() {
    let wood = Material {
        hits: ["soft", "", "hard"].map(String::from),
        ..material("Wood")
    };
    assert_eq!(wood.hit_at(1.0), None);
    assert_eq!(wood.hit_at(3.0), Some("soft"));
    assert_eq!(wood.hit_at(8.0), None, "no middling moment chosen");
    assert_eq!(wood.hit_at(20.0), Some("hard"));
}

#[test]
fn what_s_dragged_is_heard_as_long_as_it_slides() {
    let mut world = World::default();
    world.set_materials(Materials::new(&[Material {
        slides: "scrape".into(),
        ..material("Stone")
    }]));
    floor(&mut world, "Stone");
    let one = thing(&mut world, [0.0, 0.0], NEW_BOX, "");
    world.step_bodies(TICK, PER_UNIT);
    world.set_speed(one, Some([6.0, 0.0]), None, PER_UNIT);
    for _ in 0..3 {
        world.step_bodies(TICK, PER_UNIT);
    }
    let heard = world.sliding_heard([0.0, 0.0]);
    assert_eq!(heard.len(), 1);
    assert!(heard[0].0 == "scrape" && heard[0].1.id == one && heard[0].1.volume > 0.5);
    for _ in 0..120 {
        world.step_bodies(TICK, PER_UNIT);
    }
    assert!(world.sliding_heard([0.0, 0.0]).is_empty());
    // A ball rolls, and doesn't slide.
    let ball = thing(&mut world, [5.0, 0.5], BALL, "");
    world.set_speed(ball, Some([4.0, 0.0]), Some(-8.0), PER_UNIT);
    for _ in 0..30 {
        world.step_bodies(TICK, PER_UNIT);
    }
    assert!(
        world.sliding_heard([0.0, 0.0]).is_empty(),
        "{:?}",
        world.sliding
    );
}

fn tile(name: &str, made_of: &str) -> Tile {
    let text =
        format!("name = \"{name}\"\npicture = \"p\"\nat = [0, 0]\nmaterial = \"{made_of}\"\n");
    toml::from_str(&text).unwrap()
}

/// A floor of tiles, stone to the left of 0 and ice to the right, its top at
/// 0.
fn stone_and_ice(world: &mut World) -> EntityId {
    let id = world.spawn("Ground", Transform::at([0.0, 0.0]));
    let mut map = TileMap::new("tiles", [16, 16]);
    map.tiles = std::sync::Arc::new(vec![tile("Stone", "Stone"), tile("Ice", "Ice")]);
    for x in -30..30 {
        map.set((x, -1), Some(if x < 0 { "Stone" } else { "Ice" }));
    }
    let entity = world.get_mut(id).unwrap();
    entity.tiles = Some(Box::new(map));
    entity.collider = Some(Collider::solid(Shape::Tiles));
    id
}

#[test]
fn a_crate_stops_on_stone_and_slides_on_ice_and_nothing_trips_between() {
    let mut world = World::default();
    world.set_materials(Materials::new(&Material::ready_made()));
    stone_and_ice(&mut world);
    let far = |world: &mut World, from: f32| {
        let one = thing(world, [from, 0.0], NEW_BOX, "Ice");
        world.step_bodies(TICK, PER_UNIT);
        world.set_speed(one, Some([5.0, 0.0]), None, PER_UNIT);
        let mut highest = 0.0_f32;
        for _ in 0..90 {
            world.step_bodies(TICK, PER_UNIT);
            highest = highest.max(place(world, one)[1].abs());
        }
        let went = place(world, one)[0] - from;
        world.despawn(one);
        (went, highest)
    };
    let (stone, _) = far(&mut world, -25.0);
    let (ice, _) = far(&mut world, 5.0);
    assert!(ice > stone * 2.0, "stone {stone}, ice {ice}");
    let (_, highest) = far(&mut world, -0.8);
    assert!(highest < 0.02, "it tripped where they meet: {highest}");
}

#[test]
fn a_material_changed_while_playing_is_felt_at_once() {
    let mut world = World::default();
    world.set_materials(Materials::new(&Material::ready_made()));
    let map = stone_and_ice(&mut world);
    let one = thing(&mut world, [-20.0, 0.0], NEW_BOX, "Stone");
    for _ in 0..30 {
        world.step_bodies(TICK, PER_UNIT);
    }
    assert_eq!(
        world.ground_material(one, PER_UNIT).as_deref(),
        Some("Stone")
    );
    let conveyor = Material {
        along: 3.0,
        ..material("Stone")
    };
    world.set_materials(Materials::new(&[conveyor]));
    for _ in 0..90 {
        world.step_bodies(TICK, PER_UNIT);
    }
    let gone = place(&world, one)[0] + 20.0;
    assert!(gone > 2.0, "the belt takes it along: {gone}");
    let _ = map;
}

#[test]
fn a_round_conveyor_takes_what_s_on_it_over_its_top() {
    let mut world = World::default();
    let wheel = world.spawn("Wheel", Transform::at([0.0, -3.0]));
    world.get_mut(wheel).unwrap().collider = Some(Collider {
        surface: Some(Box::new(Surface {
            along: 4.0,
            ..Surface::default()
        })),
        ..Collider::solid(Shape::Circle {
            radius: 3.0,
            offset: [0.0, 0.0],
        })
    });
    let one = thing(&mut world, [-0.5, 0.05], NEW_BOX, "");
    for _ in 0..40 {
        world.step_bodies(TICK, PER_UNIT);
    }
    assert!(place(&world, one)[0] > 0.6, "{:?}", place(&world, one));
}

#[test]
fn a_material_is_saved_and_its_own_numbers_kept_beside_it() {
    let mut world = World::default();
    let one = thing(&mut world, [0.0, 0.0], NEW_BOX, "Wood");
    let text = crate::level::write(&world);
    assert!(text.contains("material = \"Wood\""), "{text}");
    let back = crate::level::read(&text).unwrap();
    assert_eq!(
        back.get(one).unwrap().collider,
        world.get(one).unwrap().collider
    );
    let written = toml::to_string(&Material::ready_made()[0]).unwrap();
    assert!(
        !written.contains("hits") && written.contains("grip = 0.03"),
        "{written}"
    );
    let read: Material = toml::from_str(&written).unwrap();
    assert_eq!(read, Material::ready_made()[0]);
    assert!(
        Material::ready_made()
            .iter()
            .all(|m| material_problem(m).is_none())
    );
}

/// How far a hero goes on after running and letting go, on a floor made of
/// `made_of`, and what game code hears it's made of.
fn slid(made_of: &str) -> (f32, Vec<String>) {
    use crate::bridge::{Bridge, Names};
    use crate::input::{Actions, Devices};
    let mut world = World::default();
    world.set_full_movement(true);
    world.set_materials(Materials::new(&Material::ready_made()));
    floor(&mut world, made_of);
    let hero = world.spawn("Hero", Transform::at([-10.0, 0.0]));
    let entity = world.get_mut(hero).unwrap();
    entity.collider = Some(Collider::solid(NEW_BOX));
    entity.character = Some(Box::default());
    let names = Names {
        materials: vec!["Ice".into(), "Stone".into()],
        ..Names::default()
    };
    let source = "import Entity, Material, World, Hit, Colliders from \"game\";\n\nmodule Own {\n    init {\n        after 0.5 {\n            print(entity.groundMaterial(), entity.material);\n            entity.material: Material.Ice;\n            print(entity.material, entity.grip);\n            Hit hit: Colliders.lineTrace([0, 3], [0, -3]);\n            print(hit.material);\n        }\n    }\n}\nend\n";
    let clips = BTreeMap::new();
    let mut bridge =
        Bridge::cas_with_tables(source, "own.cas", 1, &[], clips, &[], &names, &[], &[]).unwrap();
    bridge.put_on(hero, "Own");
    let actions = Actions::default();
    let mut devices = Devices::default();
    let mut from = 0.0;
    for tick in 1..=150 {
        devices.set("D", tick < 90);
        let frame = devices.sample(&actions);
        bridge.tick(&mut world, &frame, tick).unwrap();
        if tick == 90 {
            from = place(&world, hero)[0];
        }
    }
    (place(&world, hero)[0] - from, bridge.take_printed())
}

#[test]
fn a_hero_slides_on_ice_and_game_code_knows_what_it_s_on() {
    let (stone, said) = slid("Stone");
    assert_eq!(said, ["Stone nothing", "Ice 0.03", "Stone"]);
    let (ice, _) = slid("Ice");
    assert!(stone < 1.0 && ice > stone + 1.0, "stone {stone}, ice {ice}");
}

#[test]
fn what_s_under_the_feet_is_the_tile_there_not_the_first_beside_it() {
    let mut world = World::default();
    world.set_full_movement(true);
    world.set_materials(Materials::new(&Material::ready_made()));
    stone_and_ice(&mut world);
    let hero = world.spawn("Hero", Transform::at([-0.2, 0.0]));
    world.get_mut(hero).unwrap().collider = Some(Collider::solid(NEW_BOX));
    for (x, wanted) in [(-0.2, "Stone"), (0.2, "Ice"), (1.5, "Ice"), (-1.5, "Stone")] {
        world.place_mut(hero).unwrap().position = [x, 0.0];
        world.move_by(hero, [0.0, -0.1], PER_UNIT);
        let made_of = world.ground_material(hero, PER_UNIT);
        assert_eq!(made_of.as_deref(), Some(wanted), "at {x}");
        let feet = &world.feet[&hero];
        let grip = world.materials().get(wanted).unwrap().grip;
        assert_eq!(feet.on.as_ref().unwrap().grip, grip, "at {x}");
    }
    let looking = crate::asking::Looking::default();
    let ball = crate::asking::Asked::Circle([0.5, 3.0], 0.2);
    let hits = world.sweep_all(&ball, [0.0, -5.0], &looking, PER_UNIT);
    let ground = hits.iter().find(|h| h.entity != hero).unwrap();
    assert_eq!(ground.cell, Some((0, -1)));
}
