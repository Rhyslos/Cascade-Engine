use super::*;
use crate::colliders::NEW_BOX;
use crate::random::Random;
use crate::rays::{OneWay, Ray};
use physics::shapes::{Bit, Shape as Is};

const PER_UNIT: f32 = 16.0;

fn number(random: &mut Random, low: f32, high: f32) -> f32 {
    low + (high - low) * random.float() as f32
}

/// A random shape of any kind, near the middle.
fn any(random: &mut Random) -> Collider {
    let mut n = |low, high| number(random, low, high);
    let offset = [n(-1.0, 1.0), n(-1.0, 1.0)];
    let size = [n(0.2, 3.0), n(0.2, 3.0)];
    let kind = n(0.0, 4.0) as u32;
    let shape = match kind {
        0 => Shape::Box { size, offset },
        1 => Shape::Circle {
            radius: size[0] / 2.0,
            offset,
        },
        2 => Shape::Pill { size, offset },
        _ => {
            // Going round, in and out: never crossing itself.
            let count = n(3.0, 9.0) as u32;
            let points = (0..count).map(|i| {
                let turn = std::f32::consts::TAU * i as f32 / count as f32;
                let far = n(0.3, 1.8);
                [offset[0] + turn.cos() * far, offset[1] + turn.sin() * far]
            });
            Shape::Outline {
                holes: Vec::new(),
                points: points.collect(),
            }
        }
    };
    Collider {
        turns: n(0.0, 1.0) > 0.3,
        rounded: if n(0.0, 1.0) > 0.5 { n(0.0, 0.6) } else { 0.0 },
        ..Collider::solid(shape)
    }
}

fn place(random: &mut Random) -> Transform {
    let mut placed = Transform::at([number(random, -2.0, 2.0), number(random, -2.0, 2.0)]);
    placed.rotation = number(random, -4.0, 4.0);
    placed.scale = number(random, 0.4, 1.6);
    placed.flip_x = random.float() > 0.5;
    placed
}

/// The shape as the physics cuts it: worked out quite another way. None for
/// one too nearly touching itself to cut.
fn bits(placed: &Transform, collider: &Collider) -> Option<Vec<Bit>> {
    let real = real_of(placed, collider);
    let points: Vec<V2> = real
        .points
        .iter()
        .map(|p| *p + V2::from(real.middle))
        .collect();
    let shape = match points[..] {
        [at] => Is::Round {
            at,
            radius: real.round,
        },
        [from, to] => Is::Pill {
            from,
            to,
            radius: real.round,
        },
        _ => {
            let shape = Is::outline(&points);
            let mut bits = shape.bits().ok()?;
            for bit in &mut bits {
                *bit = bit.rounder(real.round);
            }
            return Some(bits);
        }
    };
    shape.bits().ok()
}

fn real_of(placed: &Transform, collider: &Collider) -> Real {
    Real::of(placed, collider).unwrap_or_else(|| {
        let Shape::Box { size, offset } = collider.shape else {
            panic!("only a box is plain");
        };
        Real::of_area(&crate::colliders::box_area(placed, size, offset))
    })
}

#[test]
fn overlapping_agrees_with_the_physics_own_shapes() {
    let mut random = Random::new(11);
    let mut both = [0, 0];
    for n in 0..10_000 {
        let (a, b) = (any(&mut random), any(&mut random));
        let (at, by) = (place(&mut random), place(&mut random));
        let (Some(ours), Some(theirs)) = (bits(&at, &a), bits(&by, &b)) else {
            continue;
        };
        let far = ours
            .iter()
            .flat_map(|a| {
                theirs
                    .iter()
                    .map(|b| physics::reaching::apart(a, b).far)
                    .collect::<Vec<_>>()
            })
            .fold(f32::INFINITY, f32::min);
        if far.abs() < 0.002 {
            continue;
        }
        let (one, other) = (real_of(&at, &a), real_of(&by, &b));
        assert_eq!(one.overlaps(&other), far < 0.0, "{n}: {far} {a:?} {b:?}");
        assert_eq!(other.overlaps(&one), far < 0.0, "{n}, the other way");
        both[usize::from(far < 0.0)] += 1;
    }
    assert!(
        both.iter().sum::<i32>() > 9_000 && both[1] > 1_000,
        "{both:?}"
    );
}

#[test]
fn a_line_through_anything_agrees_with_small_steps_along_it() {
    let mut random = Random::new(12);
    let mut hits = 0;
    for n in 0..10_000 {
        let (collider, placed) = (any(&mut random), place(&mut random));
        let real = real_of(&placed, &collider);
        let from = [
            number(&mut random, -7.0, 7.0),
            number(&mut random, -7.0, 7.0),
        ];
        let to = [
            number(&mut random, -7.0, 7.0),
            number(&mut random, -7.0, 7.0),
        ];
        let way = [to[0] - from[0], to[1] - from[1]];
        let steps = 400;
        let first = (0..=steps).find(|s| {
            let t = *s as f32 / steps as f32;
            real.holds([from[0] + way[0] * t, from[1] + way[1] * t])
        });
        match (first, real.met(from, way)) {
            (Some(0), met) => assert_eq!(met, None, "{n}: it starts inside"),
            (Some(step), Some((part, out))) => {
                hits += 1;
                let late = step as f32 / steps as f32 - part;
                // Met as it's gone into, or a sliver before that steps miss.
                assert!(late > -1.0e-3, "{n}: {late}");
                assert!(out[0] * way[0] + out[1] * way[1] < 1.0e-4, "{n}: {out:?}");
                let at = [from[0] + way[0] * part, from[1] + way[1] * part];
                let on = real.far(real.seen(at)) - real.round;
                assert!(on.abs() < 2.0e-3, "{n}: {on} off its edge");
            }
            (Some(step), None) => panic!("{n}: missed what it goes into at {step} {collider:?}"),
            // Steps may miss a corner it only nicks.
            (None, _) => {}
        }
    }
    assert!(hits > 1_000, "{hits}");
}

/// A world with one `shape` that turns, turned by `turn`, on its own.
fn one(shape: Shape, turn: f32) -> (World, EntityId) {
    let mut world = World::default();
    let mut placed = Transform::at([0.0, 0.0]);
    placed.rotation = turn;
    let id = world.spawn("Thing", placed);
    world.get_mut(id).unwrap().collider = Some(Collider {
        turns: true,
        ..Collider::solid(shape)
    });
    (world, id)
}

#[test]
fn rays_the_mouse_and_zones_see_the_shape_and_not_the_box_round_it() {
    let round = Shape::Circle {
        radius: 1.0,
        offset: [0.0, 0.0],
    };
    let (mut world, ball) = one(round, 0.0);
    let ray = |from: [f32; 2], to: [f32; 2]| Ray {
        from,
        to,
        layers: 1,
        one_way: OneWay::Always,
        caster: None,
        infinite: false,
    };
    // Past its shoulder, inside the box round it.
    let past = world.ray(ray([-3.0, 0.95], [-0.5, 0.95]), PER_UNIT);
    assert_eq!(past, None);
    let hit = world.ray(ray([-3.0, 0.6], [3.0, 0.6]), PER_UNIT).unwrap();
    assert!((hit.point[0] + 0.8).abs() < 1.0e-5, "{hit:?}");
    assert!((hit.normal[0] + 0.8).abs() < 1.0e-5 && (hit.normal[1] - 0.6).abs() < 1.0e-5);
    assert_eq!(world.pointed_at([0.9, 0.9], PER_UNIT), None);
    assert_eq!(world.pointed_at([0.6, 0.6], PER_UNIT), Some(ball));
    let zone = world.spawn("Zone", Transform::at([1.4, 1.4]));
    world.get_mut(zone).unwrap().zone = Some(crate::zones::Zone {
        shape: crate::zones::ZoneShape::Box {
            size: [1.2, 1.2],
            offset: [0.0, 0.0],
        },
        ..crate::zones::Zone::default()
    });
    assert!(
        world.inside(PER_UNIT).is_empty(),
        "its corner is by the ball"
    );
    world.place_mut(zone).unwrap().position = [1.2, 1.2];
    assert_eq!(world.inside(PER_UNIT).len(), 1);
}

#[test]
fn a_turned_box_is_met_where_it_is_and_one_switched_off_nowhere() {
    let long = Shape::Box {
        size: [4.0, 0.2],
        offset: [0.0, 0.0],
    };
    let (mut world, plank) = one(long, std::f32::consts::FRAC_PI_2);
    assert_eq!(world.pointed_at([0.0, 1.8], PER_UNIT), Some(plank));
    assert_eq!(world.pointed_at([1.8, 0.0], PER_UNIT), None);
    world.get_mut(plank).unwrap().collider.as_mut().unwrap().on = false;
    assert_eq!(world.pointed_at([0.0, 1.8], PER_UNIT), None);
    assert!(
        world
            .blocks_in([[-9.0, -9.0], [9.0, 9.0]], PER_UNIT)
            .is_empty()
    );
}

#[test]
fn an_upright_box_is_plain_and_asks_nothing_more() {
    let (mut world, _) = one(NEW_BOX, 0.0);
    let blocks = world.blocks_in([[-1.0, -1.0], [1.0, 1.0]], PER_UNIT);
    assert_eq!(blocks.len(), 1);
    assert!(blocks[0].plain && world.real(&blocks[0]).is_none());
}
