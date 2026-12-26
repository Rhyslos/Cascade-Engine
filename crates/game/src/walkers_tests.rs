use super::*;
use crate::bodies::Happened;
use crate::body::Body as Part;
use crate::colliders::{Collider, NEW_BOX, Shape};
use crate::world::{Transform, World};

const PER_UNIT: f32 = 16.0;
const TICK: f32 = 1.0 / 60.0;

/// A world on full movement with wide ground, its top at 0.
fn wide() -> World {
    let mut world = World::default();
    world.set_full_movement(true);
    let ground = world.spawn("Ground", Transform::at([0.0, -1.0]));
    world.get_mut(ground).unwrap().collider = Some(Collider::solid(Shape::Box {
        size: [400.0, 2.0],
        offset: [0.0, 0.0],
    }));
    world
}

fn boxed(world: &mut World, at: [f32; 2], size: [f32; 2], weight: f32) -> EntityId {
    let id = world.spawn("Crate", Transform::at(at));
    let entity = world.get_mut(id).unwrap();
    entity.collider = Some(Collider {
        turns: true,
        ..Collider::solid(Shape::Box {
            size,
            offset: [0.0, size[1] / 2.0],
        })
    });
    entity.body = Some(Box::new(Part {
        weight: Some(weight),
        ..Part::default()
    }));
    id
}

fn hero(world: &mut World, at: [f32; 2]) -> EntityId {
    let id = world.spawn("Hero", Transform::at(at));
    let entity = world.get_mut(id).unwrap();
    entity.collider = Some(Collider::solid(NEW_BOX));
    entity.character = Some(Box::new(Character {
        on: false,
        ..Character::default()
    }));
    id
}

fn place(world: &World, id: EntityId) -> [f32; 2] {
    world.world_transform(id).unwrap().position
}

fn moving(world: &World, id: EntityId) -> [f32; 2] {
    world.get(id).unwrap().body.as_ref().unwrap().moving
}

/// Ticks for `seconds`, the hero walking at `speed` and falling.
fn walk(world: &mut World, hero: EntityId, speed: f32, seconds: f32) {
    let mut fall = 0.0;
    for _ in 0..(seconds / TICK).round() as u32 {
        world.step_bodies(TICK, PER_UNIT);
        fall -= 50.0 * TICK;
        let by = [speed * TICK, fall * TICK];
        if world.move_by(hero, by, PER_UNIT).unwrap().ground {
            fall = 0.0;
        }
    }
}

#[test]
fn heavier_things_are_pushed_slower_and_too_heavy_ones_not_at_all() {
    for (weight, speed, room) in [
        (0.3, 5.1, 0.3),
        (1.0, 3.0, 0.2),
        (1.8, 0.6, 0.15),
        (3.0, 0.0, 0.02),
    ] {
        let mut world = wide();
        let hero = hero(&mut world, [0.0, 0.0]);
        let one = boxed(&mut world, [1.5, 0.0], [1.0, 1.0], weight);
        walk(&mut world, hero, 6.0, 1.5);
        let from = place(&world, one)[0];
        walk(&mut world, hero, 6.0, 1.0);
        let went = place(&world, one)[0] - from;
        assert!((went - speed).abs() < room, "{weight}: {went}, not {speed}");
        let gap = place(&world, one)[0] - place(&world, hero)[0] - 1.0;
        assert!(gap.abs() < 0.03, "{weight}: {gap} apart");
        assert!(place(&world, one)[1].abs() < 0.02, "it stays flat");
    }
}

#[test]
fn a_row_of_two_is_as_heavy_as_both_and_a_wall_stops_them() {
    let mut world = wide();
    let hero = hero(&mut world, [0.0, 0.0]);
    boxed(&mut world, [1.5, 0.0], [1.0, 1.0], 0.8);
    let far = boxed(&mut world, [2.6, 0.0], [1.0, 1.0], 0.8);
    let wall = world.spawn("Wall", Transform::at([8.0, 0.0]));
    world.get_mut(wall).unwrap().collider = Some(Collider::solid(Shape::Box {
        size: [1.0, 4.0],
        offset: [0.0, 2.0],
    }));
    walk(&mut world, hero, 6.0, 1.0);
    let from = place(&world, far)[0];
    walk(&mut world, hero, 6.0, 1.0);
    let went = place(&world, far)[0] - from;
    assert!((went - 1.2).abs() < 0.2, "{went}");
    walk(&mut world, hero, 6.0, 5.0);
    let (at, me) = (place(&world, far)[0], place(&world, hero)[0]);
    assert!((at - 7.0).abs() < 0.02, "{at} against the wall");
    assert!((me - 5.0).abs() < 0.04, "{me} behind them");
}

#[test]
fn it_pushes_the_same_seen_from_above() {
    let mut world = World::default();
    world.set_full_movement(true);
    world.set_gravity([0.0, 0.0]);
    let hero = hero(&mut world, [0.0, 0.0]);
    let mut ways = Vec::new();
    for way in [[1.0_f32, 0.0_f32], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]] {
        world.place_mut(hero).unwrap().position = [0.0, 0.0];
        let one = boxed(&mut world, [way[0] * 1.5, way[1] * 1.5], [1.0, 1.0], 1.0);
        let entity = world.get_mut(one).unwrap();
        entity.body.as_mut().unwrap().drag = 30.0;
        let mut from = [0.0, 0.0];
        for tick in 0..120 {
            if tick == 60 {
                from = place(&world, one);
            }
            world.step_bodies(TICK, PER_UNIT);
            let by = way.map(|w| w * 6.0 * TICK);
            let touched = world.move_by(hero, by, PER_UNIT).unwrap();
            assert!(!touched.wall && !touched.ground && !touched.ceiling);
        }
        let to = place(&world, one);
        ways.push((to[0] - from[0]).hypot(to[1] - from[1]));
        world.despawn(one);
    }
    for went in &ways {
        assert!((went - 3.0).abs() < 0.3, "{ways:?}");
    }
}

#[test]
fn something_heavy_shoves_it_and_something_light_doesnt() {
    for (weight, least, most) in [(20.0, 1.0, 20.0), (0.1, 0.0, 0.25)] {
        let mut world = wide();
        let hero = hero(&mut world, [0.0, 0.0]);
        let ball = world.spawn("Ball", Transform::at([-4.0, 0.0]));
        let entity = world.get_mut(ball).unwrap();
        entity.collider = Some(Collider::solid(Shape::Circle {
            radius: 0.5,
            offset: [0.0, 0.5],
        }));
        entity.body = Some(Box::new(Part {
            weight: Some(weight),
            moving: [8.0, 0.0],
            spinning: -16.0,
            ..Part::default()
        }));
        walk(&mut world, hero, 0.0, 1.2);
        let went = place(&world, hero)[0];
        assert!((least..=most).contains(&went), "{weight}: shoved {went}");
        let gap = went - place(&world, ball)[0];
        assert!(gap > 0.9, "{weight}: {gap} apart");
    }
}

#[test]
fn what_stands_firm_is_never_shoved() {
    let mut world = wide();
    let hero = hero(&mut world, [0.0, 0.0]);
    world
        .get_mut(hero)
        .unwrap()
        .character
        .as_mut()
        .unwrap()
        .firm = true;
    let one = boxed(&mut world, [-3.0, 0.0], [1.0, 1.0], 20.0);
    world.get_mut(one).unwrap().body.as_mut().unwrap().moving = [14.0, 0.0];
    walk(&mut world, hero, 0.0, 1.0);
    let went = place(&world, hero)[0];
    assert!(went.abs() < 0.01, "{went}");
}

#[test]
fn it_stands_on_a_stack_without_a_tremble() {
    let mut world = wide();
    for n in 0..5 {
        boxed(&mut world, [0.0, n as f32], [1.0, 1.0], 1.0);
    }
    let hero = hero(&mut world, [0.2, 6.0]);
    walk(&mut world, hero, 0.0, 3.0);
    let was = place(&world, hero);
    assert!((was[1] - 5.0).abs() < 0.02, "{was:?}");
    let mut most = 0.0_f32;
    let mut ground = 0;
    for _ in 0..3_600 {
        world.step_bodies(TICK, PER_UNIT);
        ground += u32::from(world.move_by(hero, [0.0, -0.014], PER_UNIT).unwrap().ground);
        let [x, y] = place(&world, hero);
        most = most.max((x - was[0]).abs()).max((y - was[1]).abs());
    }
    assert!(most < 0.005, "{most}");
    assert_eq!(ground, 3_600);
}

#[test]
fn a_heavy_load_on_its_head_stays_there() {
    let mut world = wide();
    let hero = hero(&mut world, [0.0, 0.0]);
    let load = boxed(&mut world, [0.0, 1.5], [1.0, 1.0], 20.0);
    walk(&mut world, hero, 0.0, 3.0);
    let up = place(&world, load)[1];
    assert!((up - 1.0).abs() < 0.03, "{up}");
    assert!(place(&world, hero)[1].abs() < 1.0e-3);
    // And standing on a crate, that carries them both.
    let mut world = wide();
    let under = boxed(&mut world, [0.0, 0.0], [2.0, 1.0], 2.0);
    let hero = self::hero(&mut world, [0.0, 1.0]);
    let load = boxed(&mut world, [0.0, 2.5], [1.0, 1.0], 4.0);
    walk(&mut world, hero, 0.0, 3.0);
    let ups = [under, hero, load].map(|id| place(&world, id)[1]);
    assert!(
        ups[0].abs() < 0.03 && (ups[1] - 1.0).abs() < 0.03,
        "{ups:?}"
    );
    assert!((ups[2] - 2.0).abs() < 0.05, "{ups:?}");
}

#[test]
fn it_cant_sail_a_raft_by_pushing_what_is_on_it() {
    let mut world = wide();
    let raft = boxed(&mut world, [0.0, 0.0], [10.0, 0.5], 5.0);
    let slippery = crate::colliders::Surface {
        grip: 0.0,
        ..crate::colliders::Surface::default()
    };
    let collider = world.get_mut(raft).unwrap().collider.as_mut().unwrap();
    collider.surface = Some(Box::new(crate::colliders::Surface {
        grip: 0.6,
        ..slippery.clone()
    }));
    let ground = world.iter().next().unwrap().0;
    let collider = world.get_mut(ground).unwrap().collider.as_mut().unwrap();
    collider.surface = Some(Box::new(slippery));
    let hero = hero(&mut world, [-3.0, 0.5]);
    boxed(&mut world, [-1.8, 0.5], [1.0, 1.0], 3.5);
    walk(&mut world, hero, 6.0, 4.0);
    let speed = moving(&world, raft)[0];
    assert!(speed.abs() < 1.5, "the raft goes at {speed}");
}

#[test]
fn it_rides_a_turning_plank_and_a_seesaw_tips_under_it() {
    let mut world = wide();
    let post = world.spawn("Post", Transform::at([0.0, 0.0]));
    world.get_mut(post).unwrap().collider = Some(Collider::solid(Shape::Box {
        size: [0.4, 1.0],
        offset: [0.0, 0.5],
    }));
    let plank = boxed(&mut world, [0.0, 1.0], [6.0, 0.3], 2.0);
    let hero = hero(&mut world, [1.2, 1.35]);
    let mut tipped = 0.0_f32;
    let mut fall = 0.0;
    let mut ground = 0;
    for _ in 0..90 {
        world.step_bodies(TICK, PER_UNIT);
        fall -= 50.0 * TICK;
        if world
            .move_by(hero, [0.0, fall * TICK], PER_UNIT)
            .unwrap()
            .ground
        {
            fall = 0.0;
            ground += 1;
        }
        tipped = tipped.min(world.world_transform(plank).unwrap().rotation);
    }
    assert!(tipped < -0.2, "it tipped by {tipped}");
    assert!(ground > 80, "on it {ground} ticks of 90");
}

#[test]
fn a_lift_takes_it_up_and_doesnt_press_it_through_the_floor() {
    let mut world = wide();
    let lift = world.spawn("Lift", Transform::at([0.0, 5.0]));
    world.get_mut(lift).unwrap().collider = Some(Collider {
        carries: true,
        ..Collider::solid(Shape::Box {
            size: [3.0, 0.5],
            offset: [0.0, 0.0],
        })
    });
    // Something with a body, so there's physics.
    boxed(&mut world, [20.0, 0.0], [1.0, 1.0], 1.0);
    let hero = hero(&mut world, [0.0, 0.0]);
    let mut crushed = 0;
    for _ in 0..180 {
        world.place_mut(lift).unwrap().position[1] -= 0.04;
        let (_, happened) = world.step_bodies(TICK, PER_UNIT);
        crushed += happened
            .iter()
            .filter(|h| {
                matches!(h, crate::bodies::Happened::Crushed { who, by } if (*who, *by) == (hero, lift))
            })
            .count();
        world.move_by(hero, [0.0, -0.1], PER_UNIT);
    }
    assert_eq!(crushed, 1, "told once");
    assert!(place(&world, hero)[1] >= 0.0);
    // Going up with someone on it.
    world.place_mut(lift).unwrap().position[1] = 0.0;
    world.place_mut(hero).unwrap().position = [0.0, 0.3];
    for _ in 0..60 {
        world.place_mut(lift).unwrap().position[1] += 0.05;
        world.step_bodies(TICK, PER_UNIT);
        world.move_by(hero, [0.0, -0.1], PER_UNIT);
    }
    let up = place(&world, hero)[1];
    assert!((up - 3.25).abs() < 0.06, "{up}");
}

#[test]
fn someone_sent_somewhere_goes_round_a_crate_put_in_their_way() {
    let mut world = World::default();
    world.set_full_movement(true);
    world.set_gravity([0.0, 0.0]);
    let floor = world.spawn("Floor", Transform::default());
    let mut map = crate::tiles::TileMap::new("tiles", [16, 16]);
    for x in -5..15 {
        for y in -5..5 {
            map.set((x, y), Some("Grass"));
        }
    }
    world.get_mut(floor).unwrap().tiles = Some(Box::new(map));
    let mira = world.spawn("Mira", Transform::at([0.5, 0.2]));
    world.get_mut(mira).unwrap().collider = Some(Collider::solid(Shape::Box {
        size: [0.6, 0.4],
        offset: [0.0, 0.2],
    }));
    let mut ahead = world.find_way(mira, [9.5, 0.2], PER_UNIT).unwrap();
    ahead.reverse();
    world.get_mut(mira).unwrap().walk = Some(Box::new(crate::routes::Walk {
        ahead,
        speed: 3.0,
        stuck: 0.0,
    }));
    let one = boxed(&mut world, [5.0, -1.0], [1.0, 3.0], 50.0);
    world.get_mut(one).unwrap().body.as_mut().unwrap().drag = 40.0;
    let mut ticks = 0;
    while world.get(mira).unwrap().walk.is_some() && ticks < 1_200 {
        world.step_bodies(TICK, PER_UNIT);
        world.walk_ways(TICK, 0.0, PER_UNIT);
        ticks += 1;
    }
    let [x, _] = place(&world, mira);
    assert!((x - 9.5).abs() < 0.01, "{x} after {ticks} ticks");
    let moved = place(&world, one)[0] - 5.0;
    assert!(moved.abs() < 0.2, "the crate went {moved}");
}

/// The keys of a new project's Move and Jump, held or not.
struct Keys {
    actions: crate::input::Actions,
    devices: crate::input::Devices,
}

impl Keys {
    fn new() -> Self {
        Self {
            actions: crate::input::Actions::default(),
            devices: crate::input::Devices::default(),
        }
    }

    /// A tick with the ready-made characters on, right and jump held or not.
    fn play(&mut self, world: &mut World, right: bool, jump: bool) -> Vec<crate::character::Did> {
        self.devices.set("D", right);
        self.devices.set("Space", jump);
        let frame = self.devices.sample(&self.actions);
        world.step_bodies(TICK, PER_UNIT);
        let (_, did) = world.run_characters(&frame, TICK, PER_UNIT, 0.0);
        did.into_iter().map(|(_, d)| d).collect()
    }
}

#[test]
fn a_character_that_is_a_body_runs_jumps_and_is_knocked_about() {
    use crate::character::Did;
    let mut keys = Keys::new();
    let mut world = wide();
    let hero = hero(&mut world, [0.0, 0.0]);
    let entity = world.get_mut(hero).unwrap();
    entity.character = Some(Box::default());
    entity.body = Some(Box::new(Part {
        upright: true,
        ..Part::default()
    }));
    for _ in 0..60 {
        keys.play(&mut world, true, false);
    }
    assert!((moving(&world, hero)[0] - 6.0).abs() < 0.6);
    let mut did = keys.play(&mut world, false, true);
    let mut top = 0.0_f32;
    for _ in 0..90 {
        did.extend(keys.play(&mut world, false, true));
        top = top.max(place(&world, hero)[1]);
    }
    assert!((top - 3.0).abs() < 0.25, "it jumped {top}");
    assert_eq!(did, [Did::Jumped, Did::Landed]);
    let from = place(&world, hero)[0];
    boxed(&mut world, [from - 3.0, 0.0], [1.0, 1.0], 10.0);
    let rammer = world.iter().last().unwrap().0;
    world.get_mut(rammer).unwrap().body.as_mut().unwrap().moving = [20.0, 0.0];
    for _ in 0..30 {
        keys.play(&mut world, false, false);
    }
    assert!(place(&world, hero)[0] > from + 0.5, "knocked along");
}

#[test]
fn it_leaves_a_moving_platform_with_the_speed_its_card_keeps() {
    for (keeps, least, most) in [
        (Keeps::All, 2.0, 2.6),
        (Keeps::Up, -0.01, 0.35),
        (Keeps::Nothing, -0.01, 0.35),
    ] {
        let mut keys = Keys::new();
        let mut world = wide();
        let cart = world.spawn("Cart", Transform::at([0.0, 1.0]));
        world.get_mut(cart).unwrap().collider = Some(Collider {
            carries: true,
            ..Collider::solid(Shape::Box {
                size: [3.0, 0.5],
                offset: [0.0, 0.0],
            })
        });
        let hero = hero(&mut world, [0.0, 1.25]);
        world.get_mut(hero).unwrap().character = Some(Box::new(Character {
            keeps,
            ..Character::default()
        }));
        let mut jumped = 0.0;
        for tick in 0..60 {
            world.place_mut(cart).unwrap().position[0] += 4.0 * TICK;
            if tick == 30 {
                jumped = place(&world, hero)[0];
            }
            keys.play(&mut world, false, tick >= 30);
        }
        let went = place(&world, hero)[0] - jumped;
        assert!((least..=most).contains(&went), "{keeps:?}: {went}");
    }
}

#[test]
fn a_lip_is_walked_over_and_a_block_isnt() {
    for (high, over) in [(0.05, true), (0.12, true), (0.3, false)] {
        for loose in [false, true] {
            let mut world = wide();
            let plank = boxed(&mut world, [4.0, 0.0], [3.0, high], 50.0);
            if !loose {
                world.get_mut(plank).unwrap().body = None;
            }
            let hero = hero(&mut world, [0.0, 0.0]);
            walk(&mut world, hero, 6.0, 1.5);
            let at = place(&world, hero)[0];
            assert_eq!(at > 6.0, over, "{high}, a body: {loose}: {at}");
        }
    }
}

#[test]
fn it_walks_onto_a_hanging_bridge_still_or_swinging() {
    for swings in [false, true] {
        let mut world = World::default();
        world.set_full_movement(true);
        for x in [-10.0, 21.0] {
            let bank = world.spawn("Bank", Transform::at([x, -1.0]));
            world.get_mut(bank).unwrap().collider = Some(Collider::solid(Shape::Box {
                size: [22.0, 2.0],
                offset: [0.0, 0.0],
            }));
        }
        let mut last = None;
        for n in 0..9 {
            let [a, b] = [n, n + 1].map(|n| {
                let along = n as f32 / 4.5 - 1.0;
                [5.5 + along * 4.5, (along * along - 1.0) * 0.5 - 0.1]
            });
            let place = Transform {
                rotation: (b[1] - a[1]).atan2(b[0] - a[0]),
                ..Transform::at([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0])
            };
            let plank = world.spawn("Plank", place);
            let pin = |at, to| {
                Some(Box::new(crate::joints::Joint {
                    at: [at, 0.0],
                    to,
                    ..crate::joints::Joint::new(crate::joints::Is::Pin)
                }))
            };
            let entity = world.get_mut(plank).unwrap();
            entity.collider = Some(Collider {
                turns: true,
                ..Collider::solid(Shape::Box {
                    size: [1.0, 0.25],
                    offset: [0.0, 0.0],
                })
            });
            if swings {
                entity.body = Some(Box::default());
                entity.joint = pin(-0.5, last);
            }
            last = Some(plank);
            if swings && n == 8 {
                let end = world.spawn("End", Transform::at([0.0, 0.0]));
                world.set_parent(end, last).unwrap();
                *world.place_mut(end).unwrap() = Transform::at([0.0, 0.0]);
                world.get_mut(end).unwrap().joint = pin(0.5, None);
            }
        }
        let hero = hero(&mut world, [-1.0, 0.0]);
        walk(&mut world, hero, 6.0, 2.5);
        let [x, y] = place(&world, hero);
        assert!(x > 11.0 && y.abs() < 0.01, "swings: {swings}: {x} {y}");
    }
}

#[test]
fn a_push_moves_a_character_that_is_a_body() {
    let mut world = wide();
    let me = hero(&mut world, [0.0, 0.0]);
    let entity = world.get_mut(me).unwrap();
    entity.character.as_mut().unwrap().on = true;
    entity.body = Some(Box::default());
    run_keys(&mut world, 10);
    world.push_character(me, [0.0, 10.0], PER_UNIT);
    run_keys(&mut world, 5);
    assert!(place(&world, me)[1] > 0.3, "{:?}", place(&world, me));
    run_keys(&mut world, 60);
    // Along, it slows as any other character's does; and a knock is alike.
    let from = place(&world, me)[0];
    world.push_character(me, [8.0, 0.0], PER_UNIT);
    run_keys(&mut world, 30);
    let went = place(&world, me)[0] - from;
    assert!((0.6..1.0).contains(&went), "pushed {went}");
    let weight = world.weight_of(me).unwrap().0;
    world.knock(me, [-8.0 * weight, 0.0], None, PER_UNIT);
    run_keys(&mut world, 30);
    let back = place(&world, me)[0] - from;
    assert!(back.abs() < 0.1, "knocked back to {back}");
}

fn run_keys(world: &mut World, ticks: u32) {
    let frame = crate::input::Devices::default().sample(&crate::input::Actions::default());
    for _ in 0..ticks {
        world.step_bodies(TICK, PER_UNIT);
        world.run_characters(&frame, TICK, PER_UNIT, 0.0);
    }
}

/// A cart whose only collider is its child's, a unit square with its feet at
/// its place.
fn cart(world: &mut World, at: [f32; 2], weight: f32) -> (EntityId, EntityId) {
    let cart = world.spawn("Cart", Transform::at(at));
    world.get_mut(cart).unwrap().body = Some(Box::new(Part {
        weight: Some(weight),
        ..Part::default()
    }));
    let part = world.spawn_child(cart, "Bed", Transform::default());
    world.get_mut(part).unwrap().collider = Some(Collider::solid(Shape::Box {
        size: [1.0, 1.0],
        offset: [0.0, 0.5],
    }));
    (cart, part)
}

#[test]
fn a_body_s_child_is_pushed_ridden_and_passed_through_as_the_body_is() {
    let mut world = wide();
    let me = hero(&mut world, [0.0, 0.0]);
    let (one, _) = cart(&mut world, [1.5, 0.0], 0.3);
    walk(&mut world, me, 6.0, 1.0);
    let went = place(&world, one)[0];
    assert!(went > 4.0, "pushed by its child to {went}");
    assert_eq!(world.pushed_by(me), Some(one));

    // On top of it, he weighs on it and goes where it goes.
    let mut world = wide();
    let me = hero(&mut world, [0.0, 1.0]);
    let (one, _) = cart(&mut world, [0.0, 0.0], 5.0);
    walk(&mut world, me, 0.0, 0.2);
    for _ in 0..60 {
        world.set_speed(one, Some([3.0, 0.0]), None, PER_UNIT);
        walk(&mut world, me, 0.0, TICK);
    }
    let [x, y] = place(&world, me);
    let carried = place(&world, one)[0];
    assert!(carried > 2.0, "{carried}");
    assert!(
        (x - carried).abs() < 0.1 && (y - 1.0).abs() < 0.05,
        "{x} {y}"
    );
    assert_eq!(world.stands_on(me).unwrap().0, one);
    let pressed: f32 = world.contacts(one).iter().map(|c| c.push).sum();
    assert!(pressed > 5.5 * 50.0, "he weighs on it: {pressed}");

    // Told to pass through the cart, he passes through all of it.
    let mut world = wide();
    let me = hero(&mut world, [0.0, 0.0]);
    let (one, _) = cart(&mut world, [1.5, 0.0], 5.0);
    world.set_never_meet(me, one, true);
    walk(&mut world, me, 6.0, 1.0);
    assert!(place(&world, me)[0] > 5.5, "{:?}", place(&world, me));
}

#[test]
fn pushing_goes_as_fast_whatever_the_ticks_a_second() {
    let went = [10, 30, 60, 240].map(|ticks| {
        let tick = 1.0 / ticks as f32;
        let mut world = wide();
        world.tick = tick;
        let hero = hero(&mut world, [0.0, 0.0]);
        let one = boxed(&mut world, [1.5, 0.0], [1.0, 1.0], 1.0);
        for _ in 0..ticks * 3 {
            world.step_bodies(tick, PER_UNIT);
            world.move_by(hero, [6.0 * tick, -0.1], PER_UNIT);
        }
        place(&world, one)[0]
    });
    let usual = went[2];
    assert!(
        went.iter().all(|w| (w - usual).abs() < 0.1 * usual),
        "{went:?}"
    );
}

#[test]
fn something_solid_from_above_that_rises_always_catches_who_falls_on_it() {
    for (up, from) in (0..10).flat_map(|n| [2.0, 4.0, 8.0].map(|up| (up, n as f32 * 0.013))) {
        let mut world = wide();
        boxed(&mut world, [30.0, 0.0], [1.0, 1.0], 1.0);
        let hero = hero(&mut world, [0.0, 4.0 + from]);
        let lift = world.spawn("Lift", Transform::at([0.0, 0.5]));
        world.get_mut(lift).unwrap().collider = Some(Collider {
            one_way: true,
            carries: true,
            ..Collider::solid(Shape::Box {
                size: [4.0, 0.25],
                offset: [0.0, 0.0],
            })
        });
        let mut fall = 0.0;
        for _ in 0..90 {
            world.place_mut(lift).unwrap().position[1] += up * TICK;
            world.step_bodies(TICK, PER_UNIT);
            fall -= 30.0 * TICK;
            if world
                .move_by(hero, [0.0, fall * TICK], PER_UNIT)
                .unwrap()
                .ground
            {
                fall = 0.0;
            }
        }
        let over = place(&world, hero)[1] - place(&world, lift)[1] - 0.125;
        assert!(over.abs() < 0.01, "{up} {from}: {over} over it");
    }
}

#[test]
fn walking_into_the_side_of_what_it_stands_on_goes_nowhere() {
    let mut world = wide();
    let hero = hero(&mut world, [0.0, 0.5]);
    let raft = boxed(&mut world, [0.0, 0.0], [6.0, 0.5], 4.0);
    world
        .get_mut(raft)
        .unwrap()
        .collider
        .as_mut()
        .unwrap()
        .surface = Some(Box::new(crate::colliders::Surface {
        grip: 0.0,
        ..Default::default()
    }));
    let side = world.spawn_child(raft, "Side", Transform::at([2.0, 0.5]));
    world.get_mut(side).unwrap().collider = Some(Collider::solid(Shape::Box {
        size: [0.5, 2.0],
        offset: [0.0, 1.0],
    }));
    walk(&mut world, hero, 6.0, 3.0);
    let ([went, _], [me, _]) = (place(&world, raft), place(&world, hero));
    assert!(went.abs() < 0.5, "the raft went to {went}");
    assert!((me - went - 1.25).abs() < 0.05, "he's at its side: {me}");
}

#[test]
fn down_between_two_steep_things_it_stands_and_can_jump() {
    let mut world = World::default();
    world.set_full_movement(true);
    for side in [-1.0_f32, 1.0] {
        let at = Transform {
            rotation: side * 1.2,
            ..Transform::at([side * 1.6, 0.0])
        };
        let slab = world.spawn("Slab", at);
        world.get_mut(slab).unwrap().collider = Some(Collider {
            turns: true,
            ..Collider::solid(Shape::Box {
                size: [6.0, 1.0],
                offset: [0.0, 0.0],
            })
        });
    }
    let hero = hero(&mut world, [0.1, 3.0]);
    let mut landed = 0;
    for _ in 0..120 {
        let touched = world.move_by(hero, [0.0, -0.1], PER_UNIT).unwrap();
        landed = if touched.ground { landed + 1 } else { 0 };
    }
    assert!(landed > 30, "{landed} at {:?}", place(&world, hero));
    assert!(place(&world, hero)[1] > -3.0);
    // As surely at quick ticks, when each fall begins with a hair's breadth.
    let slow = [0.0, -0.0008];
    let stands = |world: &mut World| world.move_by(hero, slow, PER_UNIT).unwrap().ground;
    (0..200).for_each(|_| _ = stands(&mut world));
    assert!((0..30).all(|_| stands(&mut world)));
    world.place_mut(hero).unwrap().position = [0.0, 9.0];
    assert!(!(0..30).any(|_| stands(&mut world)), "it only falls slowly");
}

#[test]
fn a_lift_presses_on_someone_and_is_touched_in_a_level_with_no_body_in_it() {
    let mut world = wide();
    let me = hero(&mut world, [0.0, 0.0]);
    let lift = world.spawn("Lift", Transform::at([0.0, 3.0]));
    let entity = world.get_mut(lift).unwrap();
    entity.collider = Some(Collider {
        carries: true,
        ..Collider::solid(Shape::Box {
            size: [2.0, 0.5],
            offset: [0.0, -0.25],
        })
    });
    let mut happened = Vec::new();
    for n in 0..400 {
        // Down onto him and into the floor, and up again.
        let up: f32 = if n < 200 { -1.0 } else { 1.0 };
        let y = &mut world.place_mut(lift).unwrap().position[1];
        *y = (*y + up * 2.0 * TICK).clamp(0.0, 2.0);
        happened.extend(world.step_bodies(TICK, PER_UNIT).1);
        world.move_by(me, [0.0, -0.05], PER_UNIT);
    }
    let crushed = |h: &&Happened| **h == Happened::Crushed { who: me, by: lift };
    assert_eq!(happened.iter().filter(crushed).count(), 1);
    let touched = |h: &Happened| matches!(h, Happened::Touched(a, b) if (*a, *b) == (me, lift) || (*a, *b) == (lift, me));
    assert!(happened.iter().any(touched), "{happened:?}");
    // It passed through him, and then took him up.
    let [_, y] = place(&world, me);
    assert!((y - 2.0).abs() < 0.05, "{y}");
}

#[test]
fn whats_fallen_asleep_against_someone_is_pushed_again() {
    for round in [false, true] {
        let mut world = wide();
        let load = boxed(&mut world, [2.0, 0.0], [0.8, 0.8], 0.8);
        if round {
            let collider = world.get_mut(load).unwrap().collider.as_mut().unwrap();
            collider.shape = Shape::Circle {
                radius: 0.4,
                offset: [0.0, 0.4],
            };
        }
        // In each other, they're eased apart, and left just touching.
        let hero = hero(&mut world, [1.5, 0.0]);
        walk(&mut world, hero, 0.0, 4.0);
        assert!(world.get(load).unwrap().body.as_ref().unwrap().asleep);
        let at = place(&world, hero)[0];
        walk(&mut world, hero, 4.0, 1.0);
        let went = place(&world, hero)[0] - at;
        assert!(went > 2.0, "round: {round}: he went {went}");
    }
}
