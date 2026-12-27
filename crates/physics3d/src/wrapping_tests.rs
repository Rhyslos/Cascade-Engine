use super::*;
use crate::body::{Body, Kind, Part};
use crate::general;
use crate::maths::{M3, Place, Turn, V3, v3};
use crate::shapes::{Convex, Shape, Side};
use crate::space::{Settings, Space};
use std::sync::Arc;

/// Numbers that look thrown, the same every time.
struct Thrown(u64);

impl Thrown {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    fn from(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.next()
    }

    fn way(&mut self) -> V3 {
        loop {
            let v = v3(
                self.from(-1.0, 1.0),
                self.from(-1.0, 1.0),
                self.from(-1.0, 1.0),
            );
            if (0.01..1.0).contains(&v.length_squared()) {
                return v.unit_or(V3::UP);
            }
        }
    }
}

/// Points of one kind or another: in a room, on a ball, on a few flats, in a
/// grid with many the same, nearly flat, and flat.
fn cloud(thrown: &mut Thrown) -> Vec<V3> {
    let count = thrown.from(1.0, 40.0) as usize;
    let size = 10.0f32.powf(thrown.from(-2.0, 2.0));
    let kind = thrown.from(0.0, 6.0) as u32;
    let flats: Vec<V3> = (0..5).map(|_| thrown.way()).collect();
    (0..count)
        .map(|n| {
            let p = v3(
                thrown.from(-1.0, 1.0),
                thrown.from(-1.0, 1.0),
                thrown.from(-1.0, 1.0),
            );
            let p = match kind {
                0 => p,
                1 => p.unit_or(V3::UP),
                2 => {
                    let out = flats[n % 5];
                    p + out * (0.5 - out.dot(p))
                }
                3 => v3(p.x.round(), p.y.round(), p.z.round()),
                4 => v3(p.x, p.y * 0.002, p.z),
                _ => v3(p.x, 0.3 * p.x, p.z),
            };
            p * size
        })
        .collect()
}

#[test]
fn any_cloud_gives_a_sound_solid_or_says_why_not() {
    let mut thrown = Thrown(11);
    let many = if cfg!(debug_assertions) {
        2_000
    } else {
        100_000
    };
    let (mut made, mut refused) = (0, 0);
    for n in 0..many {
        let points = cloud(&mut thrown);
        let solid = match Sided::wrapped(&points) {
            Ok(solid) => solid,
            Err(why) => {
                assert!(!why.to_string().is_empty());
                refused += 1;
                continue;
            }
        };
        made += 1;
        let size = points.iter().fold(0.0f32, |s, p| s.max(p.length()));
        // Nothing's out of it by more than it says, any way it's looked.
        for _ in 0..4 {
            let way = thrown.way();
            let far = |all: &mut dyn Iterator<Item = V3>| {
                all.fold(f32::NEG_INFINITY, |m, p| m.max(p.dot(way)))
            };
            let told = solid.farthest(way).dot(way);
            let is = far(&mut points.iter().copied());
            assert!((told - is).abs() < 0.2 * size, "{n}: {told} {is} of {size}");
        }
        let bulk = solid.bulk();
        assert!(bulk.size > 0.0 && bulk.middle.is_finite());
        // As much of it on every side of its middle.
        let mut skin = V3::ZERO;
        solid.skin(&mut |[a, b, c]| skin += (b - a).cross(c - a));
        assert!(
            skin.length() < 1.0e-3 * size * size,
            "{n}: it's open: {skin:?}"
        );
    }
    assert!(made > many / 3 && refused > many / 20, "{made} {refused}");
}

#[test]
fn a_box_of_points_is_a_box_whatever_order_they_come_in() {
    let mut points: Vec<V3> = Vec::new();
    for n in 0..125 {
        let one = |n: usize| (n % 5) as f32 * 0.25 - 0.5;
        points.push(v3(2.0 * one(n), one(n / 5), one(n / 25)));
    }
    let first = Sided::wrapped(&points).unwrap();
    let mut sides = 0;
    first.flats(&mut |out, _| {
        sides += 1;
        assert!(out.sizes().dot(v3(1.0, 1.0, 1.0)) < 1.000_1, "{out:?}");
    });
    assert_eq!(sides, 6);
    let mut side = Side::default();
    first.side(V3::UP, &mut side);
    assert_eq!(side.corners().len(), 4);
    assert!((first.bulk().size - 2.0).abs() < 1.0e-4);
    let mut thrown = Thrown(3);
    for _ in 0..20 {
        for n in (1..points.len()).rev() {
            points.swap(n, thrown.from(0.0, n as f32) as usize);
        }
        assert_eq!(Sided::wrapped(&points).unwrap(), first);
    }
}

#[test]
fn what_cant_be_wrapped_says_why() {
    let says = |points: &[V3]| Sided::wrapped(points).unwrap_err().to_string();
    assert!(says(&[V3::ZERO; 9]).contains("four points"));
    let line: Vec<V3> = (0..9).map(|n| v3(n as f32, 0.0, 0.0)).collect();
    assert!(says(&line).contains("flat or in a line"));
    let flat: Vec<V3> = (0..9)
        .map(|n| v3((n % 3) as f32, 0.0, (n / 3) as f32))
        .collect();
    assert!(says(&flat).contains("flat or in a line"));
    assert!(says(&[v3(f32::NAN, 0.0, 0.0); 4]).contains("ordinary"));
}

/// A rock: points on a ball pushed about.
fn rock(thrown: &mut Thrown, size: f32) -> Shape {
    let points: Vec<V3> = (0..40)
        .map(|_| thrown.way() * (size * thrown.from(0.6, 1.0)))
        .collect();
    Shape::Other(Arc::new(Sided::wrapped(&points).unwrap()))
}

#[test]
fn edges_that_pass_two_millimetres_apart_dont_touch() {
    // Two wedges, edge over edge, turned against each other every way.
    let wedge = Sided::wrapped(&[
        v3(-1.0, 0.0, 0.0),
        v3(1.0, 0.0, 0.0),
        v3(-1.0, -0.6, -0.5),
        v3(1.0, -0.6, -0.5),
        v3(-1.0, -0.6, 0.5),
        v3(1.0, -0.6, 0.5),
    ])
    .unwrap();
    for n in 1..90 {
        let turn = Turn::about(V3::UP, n as f32 * std::f32::consts::PI / 90.0);
        let over = turn.then(Turn::about(v3(1.0, 0.0, 0.0), std::f32::consts::PI));
        let apart = v3(0.0, 0.002, 0.0);
        let (far, way) = general::far_apart(&wedge, &M3::NONE, &wedge, &over.table(), apart);
        assert!((far - 0.002).abs() < 2.0e-4, "{n}: {far}");
        assert!(way.y > 0.999, "{n}: {way:?}");
        let touch = general::touch(&wedge, &M3::NONE, &wedge, &over.table(), apart);
        assert!((touch.nearest() - 0.002).abs() < 2.0e-4, "{n}: {touch:?}");
    }
}

fn rocks(space: &mut Space, many: u64) {
    let ground = Body {
        kind: Kind::Still,
        place: Place::new(0.0, -1.0, 0.0),
        ..Body::default()
    };
    let floor = Part::new(Shape::a_box(200.0, 2.0, 200.0));
    space.put(1 << 48, ground, vec![floor]).unwrap();
    let mut thrown = Thrown(5);
    for n in 0..many {
        let at = v3(
            (n % 6) as f32 * 1.1 + thrown.from(-0.2, 0.2),
            0.8 + 1.1 * (n / 36) as f32,
            (n / 6 % 6) as f32 * 1.1 + thrown.from(-0.2, 0.2),
        );
        let body = Body {
            place: Place::at(at),
            turn: Turn::about(thrown.way(), thrown.from(0.0, 3.0)),
            spin_slows: 0.1,
            ..Body::default()
        };
        let size = thrown.from(0.35, 0.6);
        space
            .put(1 + n, body, vec![Part::new(rock(&mut thrown, size))])
            .unwrap();
    }
}

#[test]
fn a_heap_of_rocks_comes_to_rest() {
    let mut space = Space::new(Settings::default());
    rocks(&mut space, 200);
    for _ in 0..60 * 12 {
        space.step(1.0 / 60.0);
    }
    let mut asleep = 0;
    for n in 0..200 {
        let state = space.state(1 + n).unwrap();
        assert!(state.middle.y > 0.05, "{n} sank: {:?}", state.middle);
        asleep += i32::from(!state.awake);
    }
    assert!(asleep >= 195, "{asleep} of 200 rest");
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_rocks() {
    let mut space = Space::new(Settings::default());
    rocks(&mut space, 300);
    let mut resting = None;
    let mut took = Vec::new();
    for n in 0..60 * 14 {
        let start = std::time::Instant::now();
        space.step(1.0 / 60.0);
        took.push(start.elapsed().as_secs_f64() * 1.0e3);
        if resting.is_none() && space.counts().awake == 0 {
            resting = Some(n as f32 / 60.0);
        }
    }
    let falling = took[60..180].iter().sum::<f64>() / 120.0;
    let most = took.iter().copied().fold(0.0, f64::max);
    println!(
        "scale | 300 rocks | {falling:.2} ms a tick falling, {most:.2} the slowest (budget 3 ms), at rest after {resting:?} s"
    );
}
