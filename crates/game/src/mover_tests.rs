use super::as_before::ground;
use super::*;
use crate::character::Character;
use crate::colliders::{Collider, NEW_BOX};

const PER_UNIT: f32 = 16.0;

fn solid(world: &mut World, at: [f32; 2], turn: f32, shape: Shape) -> EntityId {
    let mut placed = Transform::at(at);
    placed.rotation = turn;
    let id = world.spawn("Thing", placed);
    world.get_mut(id).unwrap().collider = Some(Collider {
        turns: true,
        ..Collider::solid(shape)
    });
    id
}

/// A hero a unit square, or `shape`, standing at `at`.
fn hero(world: &mut World, at: [f32; 2], shape: Shape) -> EntityId {
    let id = world.spawn("Hero", Transform::at(at));
    world.get_mut(id).unwrap().collider = Some(Collider::solid(shape));
    id
}

fn place(world: &World, id: EntityId) -> [f32; 2] {
    world.world_transform(id).unwrap().position
}

/// A long hill going up to the right at `degrees` from the origin, solid
/// right through.
fn hill(world: &mut World, degrees: f32) -> EntityId {
    let rise = degrees.to_radians().tan();
    let points = vec![[0.0, 0.0], [20.0, 0.0], [20.0, 20.0 * rise]];
    solid(
        world,
        [0.0, 0.0],
        0.0,
        Shape::Outline {
            points,
            holes: Vec::new(),
        },
    )
}

const PILL: Shape = Shape::Pill {
    size: [0.8, 1.6],
    offset: [0.0, 0.8],
};

#[test]
fn it_never_goes_into_something_solid_that_stands_still() {
    let mut random = crate::random::Random::new(5);
    let mut inside = 0;
    for _ in 0..200 {
        let mut world = ground();
        let mut number = |low: f32, high: f32| low + (high - low) * random.float() as f32;
        for _ in 0..12 {
            let at = [number(-8.0, 8.0), number(0.5, 6.0)];
            let size = [number(0.3, 3.0), number(0.3, 2.0)];
            let turn = number(-3.0, 3.0);
            let offset = [0.0, 0.0];
            let shape = if number(0.0, 1.0) > 0.5 {
                Shape::Box { size, offset }
            } else {
                Shape::Pill { size, offset }
            };
            solid(&mut world, at, turn, shape);
        }
        let shape = if number(0.0, 1.0) > 0.5 {
            PILL
        } else {
            NEW_BOX
        };
        let hero = hero(&mut world, [number(-8.0, 8.0), 9.0], shape);
        for _ in 0..200 {
            let by = [number(-0.3, 0.3), number(-0.5, 0.3)];
            world.move_by(hero, by, PER_UNIT).unwrap();
            // Its middle, a slope may reach into its corners.
            let [x, y] = place(&world, hero);
            let core = [[x - 0.02, y + 0.05], [x + 0.02, y + 0.9]];
            let blocks = world.blocks_in(core, PER_UNIT);
            let is_in = blocks.iter().any(|b| {
                b.entity != hero
                    && b.line.is_none()
                    && match world.real(b) {
                        Some(real) => real.overlaps_area(&core),
                        None => crate::grid::meet(&b.area, &core),
                    }
            });
            inside += usize::from(is_in);
        }
    }
    assert_eq!(inside, 0, "times inside something");
}

#[test]
fn it_stands_still_on_any_slope_it_can_walk_and_on_a_crest_and_in_a_v() {
    for degrees in [3.0, 5.0, 6.0, 30.0, 45.0, 50.0] {
        for shape in [NEW_BOX, PILL] {
            let mut world = new_world();
            hill(&mut world, degrees);
            let hero = hero(&mut world, [8.0, 14.0], shape);
            for _ in 0..200 {
                world.move_by(hero, [0.0, -0.2], PER_UNIT);
            }
            let was = place(&world, hero);
            for _ in 0..200 {
                let touched = world.move_by(hero, [0.0, -0.2], PER_UNIT).unwrap();
                assert!(touched.ground && !touched.wall, "{degrees}");
            }
            assert_eq!(place(&world, hero), was, "{degrees}");
        }
    }
    let crate_shape = Shape::Box {
        size: [2.0, 2.0],
        offset: [0.0, 0.0],
    };
    let quarter = std::f32::consts::FRAC_PI_4;
    // A crest: a crate on its corner.
    let mut world = new_world();
    solid(&mut world, [0.0, 0.0], quarter, crate_shape.clone());
    let top = hero(&mut world, [0.0, 4.0], NEW_BOX);
    // A V: two of them side by side.
    solid(&mut world, [10.0, 0.0], quarter, crate_shape.clone());
    solid(&mut world, [12.5, 0.0], quarter, crate_shape);
    let between = hero(&mut world, [11.25, 4.0], NEW_BOX);
    for id in [top, between] {
        for _ in 0..100 {
            world.move_by(id, [0.0, -0.2], PER_UNIT);
        }
        let was = place(&world, id);
        for _ in 0..100 {
            assert!(world.move_by(id, [0.0, -0.2], PER_UNIT).unwrap().ground);
        }
        assert_eq!(place(&world, id), was);
    }
    assert!((place(&world, top)[1] - 2.0_f32.sqrt()).abs() < 0.01);
}

#[test]
fn it_walks_up_and_down_a_solid_hill_and_is_stopped_by_a_steep_one() {
    for shape in [NEW_BOX, PILL] {
        let mut world = new_world();
        hill(&mut world, 30.0);
        let flat = Shape::Box {
            size: [20.0, 1.0],
            offset: [-10.0, -0.5],
        };
        solid(&mut world, [0.0, 0.0], 0.0, flat);
        let hero = hero(&mut world, [-3.0, 0.0], shape);
        for _ in 0..100 {
            let touched = world.move_by(hero, [0.1, -0.05], PER_UNIT).unwrap();
            assert!(touched.ground && !touched.wall, "{:?}", place(&world, hero));
        }
        let [x, y] = place(&world, hero);
        assert!((x - 7.0).abs() < 0.01, "{x}");
        assert!((y - x * 30.0_f32.to_radians().tan()).abs() < 0.12, "{y}");
        for _ in 0..100 {
            let touched = world.move_by(hero, [-0.1, -0.05], PER_UNIT).unwrap();
            assert!(touched.ground && !touched.wall);
        }
        let [x, y] = place(&world, hero);
        assert!((x + 3.0).abs() < 0.01 && y.abs() < 1.0e-3, "{x} {y}");
    }
    let mut world = new_world();
    hill(&mut world, 60.0);
    let flat = Shape::Box {
        size: [20.0, 1.0],
        offset: [-10.0, -0.5],
    };
    solid(&mut world, [0.0, 0.0], 0.0, flat);
    let hero = hero(&mut world, [-3.0, 0.0], NEW_BOX);
    let mut walls = 0;
    for _ in 0..100 {
        walls += i32::from(world.move_by(hero, [0.1, -0.05], PER_UNIT).unwrap().wall);
    }
    let [x, y] = place(&world, hero);
    assert!(walls > 60 && (x + 0.5).abs() < 0.01 && y == 0.0, "{x} {y}");
}

/// Gives `id` a character changed by `set`, for its card's ways of moving.
fn set(world: &mut World, id: EntityId, set: fn(&mut Character)) {
    let mut character = Character {
        on: false,
        ..Character::default()
    };
    set(&mut character);
    world.get_mut(id).unwrap().character = Some(Box::new(character));
}

#[test]
fn it_climbs_steps_no_higher_than_its_card_says() {
    for (high, climbs) in [(0.3, true), (0.4, true), (0.5, false)] {
        let mut world = ground();
        let step = Shape::Box {
            size: [2.0, high],
            offset: [0.0, high / 2.0],
        };
        solid(&mut world, [0.0, 0.0], 0.0, step);
        let hero = hero(&mut world, [-3.0, 0.0], NEW_BOX);
        set(&mut world, hero, |c| c.climbs = 0.4);
        let mut walls = 0;
        for _ in 0..30 {
            let touched = world.move_by(hero, [0.1, -0.05], PER_UNIT).unwrap();
            walls += i32::from(touched.wall);
        }
        let [x, y] = place(&world, hero);
        if climbs {
            assert!(x.abs() < 0.01 && (y - high).abs() < 1.0e-4, "{x} {y}");
            assert_eq!(walls, 0);
        } else {
            assert!((x + 1.5).abs() < 1.0e-3 && walls > 10, "{x} {y}");
        }
    }
}

#[test]
fn it_walks_as_fast_along_a_slope_when_its_even() {
    let mut world = new_world();
    hill(&mut world, 45.0);
    let hero = hero(&mut world, [5.0, 5.0], NEW_BOX);
    set(&mut world, hero, |c| c.even = true);
    for _ in 0..50 {
        world.move_by(hero, [0.1, -0.05], PER_UNIT);
    }
    let [x, y] = place(&world, hero);
    let far = (x - 5.0).hypot(y - 5.0);
    assert!((far - 5.0).abs() < 0.02, "{far}");
}

#[test]
fn it_walks_all_the_way_round_a_planet() {
    let mut world = new_world();
    let round = Shape::Circle {
        radius: 5.0,
        offset: [0.0, 0.0],
    };
    solid(&mut world, [0.0, 0.0], 0.0, round);
    let hero = hero(&mut world, [0.0, 5.0], NEW_BOX);
    set(&mut world, hero, |c| c.leans = true);
    let mut ground = 0;
    let mut turned = 0.0;
    let mut was = 0.0;
    for _ in 0..400 {
        let [x, y] = place(&world, hero);
        // Its up is away from the planet's middle.
        let up = (-x).atan2(y);
        turned += (up - was + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        was = up;
        world.place_mut(hero).unwrap().rotation = up;
        let (sin, cos) = up.sin_cos();
        // Along by a tenth, and down.
        let by = [0.1 * cos + 0.1 * sin, 0.1 * sin - 0.1 * cos];
        ground += i32::from(world.move_by(hero, by, PER_UNIT).unwrap().ground);
        let [x, y] = place(&world, hero);
        let far = x.hypot(y);
        assert!((far - 5.0).abs() < 0.03, "{far} from its middle");
    }
    assert!(ground > 395, "{ground}");
    assert!(turned.abs() > std::f32::consts::TAU, "{turned}");
}

#[test]
fn what_it_stands_on_and_faces_is_remembered() {
    let mut world = ground();
    let id = hero(&mut world, [4.4, 0.0], NEW_BOX);
    world.move_by(id, [0.3, -0.1], PER_UNIT);
    let feet = &world.feet[&id];
    let on = feet.on.as_ref().unwrap();
    assert_eq!(on.normal, [0.0, 1.0]);
    assert!(on.cell.is_some());
    assert_eq!(feet.wall.map(|w| w.1), Some([-1.0, 0.0]));
}

#[test]
fn a_plank_that_turns_under_it_takes_it_along() {
    let mut world = new_world();
    let size = [6.0, 0.5];
    let plank = solid(
        &mut world,
        [0.0, 0.0],
        0.0,
        Shape::Box {
            size,
            offset: [0.0, 0.0],
        },
    );
    world
        .get_mut(plank)
        .unwrap()
        .collider
        .as_mut()
        .unwrap()
        .carries = true;
    let id = hero(&mut world, [2.0, 0.25], NEW_BOX);
    world.move_by(id, [0.0, -0.1], PER_UNIT);
    for _ in 0..40 {
        world.place_mut(plank).unwrap().rotation += 0.01;
        let touched = world.move_by(id, [0.0, -0.1], PER_UNIT).unwrap();
        assert!(touched.ground, "{:?}", place(&world, id));
    }
    let [x, y] = place(&world, id);
    let top = |x: f32| (0.25 + x * 0.4_f32.sin()) / 0.4_f32.cos();
    assert!(x < 2.0 && (y - top(x)).abs() < 0.03, "{x} {y} {}", top(x));
}

#[test]
fn a_belt_takes_it_along() {
    let mut world = ground();
    let map = world.iter().next().unwrap().0;
    let surface = crate::colliders::Surface {
        along: 3.0,
        ..crate::colliders::Surface::default()
    };
    world
        .get_mut(map)
        .unwrap()
        .collider
        .as_mut()
        .unwrap()
        .surface = Some(Box::new(surface));
    let id = hero(&mut world, [-5.0, 0.0], NEW_BOX);
    for _ in 0..61 {
        world.move_by(id, [0.0, -0.1], PER_UNIT);
    }
    let [x, _] = place(&world, id);
    assert!((x + 2.0).abs() < 0.01, "{x}");
}

#[test]
fn an_upright_box_s_place_is_what_the_grid_says() {
    // The frame turned a whole way round changes nothing it touches.
    let mut world = ground();
    let id = hero(&mut world, [4.0, 0.5], NEW_BOX);
    set(&mut world, id, |c| c.leans = true);
    world.place_mut(id).unwrap().rotation = std::f32::consts::TAU;
    let touched = world.move_by(id, [2.0, -1.0], PER_UNIT).unwrap();
    assert!(touched.ground && touched.wall);
    let [x, y] = place(&world, id);
    assert!((x - 4.5).abs() < 1.0e-3 && y.abs() < 1.0e-3, "{x} {y}");
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_1000_characters_by_full_movement() {
    let mut world = new_world();
    let mut map = crate::tiles::TileMap::new("tiles", [16, 16]);
    for x in -300..300 {
        for y in 1..5 {
            map.set((x, -y), Some("Grass"));
        }
    }
    let ground = world.spawn("Ground", Transform::default());
    let entity = world.get_mut(ground).unwrap();
    entity.tiles = Some(Box::new(map));
    entity.collider = Some(Collider::solid(Shape::Tiles));
    let ids: Vec<_> = (0..1_000)
        .map(|n| hero(&mut world, [n as f32 * 0.5 - 250.0, 0.0], NEW_BOX))
        .collect();
    let mut times: Vec<f64> = (0..60)
        .map(|n| {
            let by = if n % 2 == 0 { 0.1 } else { -0.1 };
            let start = std::time::Instant::now();
            for id in &ids {
                world.move_by(*id, [by, -0.1], PER_UNIT);
            }
            start.elapsed().as_secs_f64() * 1_000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    let ms = times[30];
    println!("scale | 1,000 characters by full movement, a tick | {ms:.2} ms (budget 3 ms)");
    assert!(ms < 3.0, "{ms:.2} ms, over its budget of 3 ms");
}

#[test]
fn seen_from_above_it_slides_round_things_alike_from_every_side() {
    let boxed = |size: [f32; 2]| Shape::Box {
        size,
        offset: [0.0, 0.0],
    };
    let round = Shape::Circle {
        radius: 2.0,
        offset: [0.0, 0.0],
    };
    for (shape, turn) in [
        (round, 0.0),
        (boxed([6.0, 2.0]), 0.3),
        (boxed([6.0, 2.0]), -0.3),
        (boxed([6.0, 2.0]), 1.1),
        (boxed([4.0, 2.0]), 0.0),
    ] {
        for go in [[0.1, 0.0], [0.1, -0.05], [0.05, -0.1], [0.0, -0.1]] {
            let mut first: Option<V2> = None;
            for quarter in 0..4 {
                let by = Turn::by(quarter as f32 * std::f32::consts::FRAC_PI_2);
                let turned = |p: [f32; 2]| <[f32; 2]>::from(by.turn(p.into()));
                let mut world = World::default();
                world.set_full_movement(true);
                world.set_gravity([0.0, 0.0]);
                let thing = solid(&mut world, [0.0, 0.0], turn + by.angle(), shape.clone());
                let hero = hero(&mut world, turned([-2.0, 3.2]), boxed([0.8, 0.8]));
                for n in 0..80 {
                    let way = if n < 40 { [0.0, -0.1] } else { go };
                    world.move_by(hero, turned(way), PER_UNIT);
                    let middle = place(&world, hero);
                    let own = Bit::plain(&corners_of(&[
                        [middle[0] - 0.4, middle[1] - 0.4],
                        [middle[0] + 0.4, middle[1] + 0.4],
                    ]));
                    let bit = world.own_bits(thing, PER_UNIT)[0];
                    let apart = physics::reaching::apart(&bit, &own).far;
                    assert!(apart > -0.01, "{apart} into it at {middle:?}");
                }
                let end = by.back(place(&world, hero).into());
                let first = *first.get_or_insert(end);
                let off = (end - first).length();
                assert!(
                    off < 0.15,
                    "{turn} {go:?} {quarter}: {end:?}, not {first:?}"
                );
            }
        }
    }
}
