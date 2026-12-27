use super::*;
use crate::general::far_apart;
use crate::maths::{Turn, v3};
use crate::shapes::tests::{Cone, ramp};
use crate::solids::{Barrel, Egg};
use std::sync::Arc;

/// Numbers that look thrown, the same every time.
pub(crate) struct Thrown(pub(crate) u64);

impl Thrown {
    pub(crate) fn from(&mut self, low: f32, high: f32) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        low + (high - low) * ((self.0 >> 40) as f32 / 16_777_216.0)
    }

    pub(crate) fn below(&mut self, count: u64) -> u64 {
        self.from(0.0, count as f32) as u64 % count
    }

    pub(crate) fn way(&mut self) -> V3 {
        loop {
            let v = v3(
                self.from(-1.0, 1.0),
                self.from(-1.0, 1.0),
                self.from(-1.0, 1.0),
            );
            if v.length() > 0.1 && v.length() < 1.0 {
                return v.direction().0;
            }
        }
    }

    pub(crate) fn turn(&mut self) -> Turn {
        // Now and then lying straight, as things in a level do.
        if self.from(0.0, 1.0) < 0.2 {
            return Turn::NONE;
        }
        let way = self.way();
        Turn::about(way, self.from(0.0, 6.0))
    }
}

fn some_shape(thrown: &mut Thrown) -> Shape {
    match thrown.from(0.0, 8.0) as u32 {
        0 => Shape::ball(thrown.from(0.1, 1.0)),
        1 => Shape::Pill {
            half: thrown.from(0.1, 1.5),
            round: thrown.from(0.05, 0.6),
        },
        2 => Shape::Box {
            half: v3(
                thrown.from(0.1, 1.0),
                thrown.from(0.1, 1.0),
                thrown.from(0.1, 1.0),
            ),
            rounded: 0.05,
        },
        3 => Shape::Other(Arc::new(Cone {
            high: thrown.from(0.3, 2.0),
            round: thrown.from(0.2, 1.0),
        })),
        5 => {
            let (half, round) = (thrown.from(0.05, 1.5), thrown.from(0.05, 1.0));
            Shape::Other(Arc::new(Barrel::new(half, round).unwrap()))
        }
        6 => {
            let mut size = || thrown.from(0.2, 1.0);
            let half = v3(size(), size(), size());
            Shape::Other(Arc::new(Egg::new(half).unwrap()))
        }
        7 => {
            let mut size = || thrown.from(0.2, 2.0);
            Shape::Other(Arc::new(ramp(size(), size(), size())))
        }
        _ => {
            let size = |t: &mut Thrown| 0.05 * 2.0f32.powf(t.from(0.0, 6.0));
            Shape::a_box(size(thrown), size(thrown), size(thrown))
        }
    }
}

/// The greatest gap along any of many ways, near `way` above all: how far
/// apart they are, looked for the slow and sure way.
fn sure(two: (&Shape, &M3, &Shape, &M3), apart: V3, way: V3, thrown: &mut Thrown) -> f32 {
    let (a, turn_a, b, turn_b) = two;
    let along = |way: V3| apart_along(a.solid(), turn_a, b.solid(), turn_b, apart, way);
    let mut best = (along(way), way);
    let mut look = |way: V3| {
        let told = along(way);
        if told > best.0 {
            best = (told, way);
        }
        best
    };
    for i in 0..3 {
        for way in [turn_a.ways[i], turn_b.ways[i]] {
            look(way);
            look(-way);
        }
        for j in 0..3 {
            if let (way, 0.05..) = turn_a.ways[i].cross(turn_b.ways[j]).direction() {
                look(way);
                look(-way);
            }
        }
    }
    for _ in 0..60 {
        look(thrown.way());
    }
    let mut wide = 0.3;
    for _ in 0..60 {
        let from = look(way).1;
        look((from + thrown.way() * wide).direction().0);
        wide *= 0.85;
    }
    best.0
}

/// Two thrown shapes near enough to touch, and how the second lies.
fn thrown_pair(thrown: &mut Thrown, boxes: bool) -> (Shape, Turn, Shape, Turn, V3) {
    let one = |t: &mut Thrown| loop {
        let shape = some_shape(t);
        let is_box = matches!(shape, Shape::Box { rounded: 0.0, .. });
        if is_box || !boxes {
            return shape;
        }
    };
    let (a, b) = (one(thrown), one(thrown));
    let (ta, tb) = (thrown.turn(), thrown.turn());
    let way = thrown.way();
    // From well into each other to a little apart.
    let along = |by: V3| apart_along(a.solid(), &ta.table(), b.solid(), &tb.table(), by, way);
    let far = -along(V3::ZERO);
    let small = least(a.solid().thin(), b.solid().thin());
    let into = thrown.from(-0.03, 0.6 * small);
    (a, ta, b, tb, way * (far - into))
}

#[test]
fn how_far_apart_two_shapes_are_is_what_the_sure_way_tells() {
    let mut thrown = Thrown(0x2545_f491_4f6c_dd1d);
    let cases = if cfg!(debug_assertions) {
        2_000
    } else {
        100_000
    };
    let (mut worst, mut off) = (0.0f32, 0);
    for n in 0..cases {
        let (a, ta, b, tb, apart) = thrown_pair(&mut thrown, false);
        let (ta, tb) = (ta.table(), tb.table());
        let (told, way) = far_apart(a.solid(), &ta, b.solid(), &tb, apart);
        assert!((way.length() - 1.0).abs() < 1.0e-4, "{n}: {way:?}");
        let sure = sure((&a, &ta, &b, &tb), apart, way, &mut thrown);
        if sure - told > 0.05 && worst < 0.05 {
            println!("{n}: {a:?} {b:?} {told} {sure} {way:?} {apart:?} {ta:?} {tb:?}");
        }
        worst = worst.max(sure - told);
        if sure - told > 0.004 {
            off += 1;
        }
    }
    assert!(off * 1_000 <= cases, "{off} of {cases} off, by {worst}");
    assert!(worst < 0.1, "by {worst}");
}

#[test]
fn boxes_touch_where_the_general_way_says() {
    let mut thrown = Thrown(77);
    let cases = if cfg!(debug_assertions) {
        2_000
    } else {
        100_000
    };
    let mut off = 0;
    for n in 0..cases {
        let (a, ta, b, tb, apart) = thrown_pair(&mut thrown, true);
        let (ta, tb) = (ta.table(), tb.table());
        let quick = touch(&a, &ta, &b, &tb, apart);
        let slow = general::touch(a.solid(), &ta, b.solid(), &tb, apart);
        if quick.is_none() || slow.is_none() {
            continue;
        }
        let along = |way: V3| apart_along(a.solid(), &ta, b.solid(), &tb, apart, way);
        let (p, q) = (along(quick.way), along(slow.way));
        // Neither is well into the other by a way that isn't there.
        if (p - q).abs() > 0.02 {
            off += 1;
        }
        assert!(p > q - 0.1 && q > p - 0.1, "{n}: {p} {q}");
    }
    assert!(off * 200 <= cases, "{off} of {cases}");
}

#[test]
fn every_touch_is_sound_and_the_same_from_either_side() {
    let mut thrown = Thrown(991);
    let cases = if cfg!(debug_assertions) {
        2_000
    } else {
        60_000
    };
    let (mut apart_way, mut touching, mut outside) = (0, 0, 0);
    for n in 0..cases {
        let (a, ta, b, tb, apart) = thrown_pair(&mut thrown, false);
        let (ta, tb) = (ta.table(), tb.table());
        let one = touch(&a, &ta, &b, &tb, apart);
        let other = touch(&b, &tb, &a, &ta, -apart);
        if one.is_none() || other.is_none() {
            continue;
        }
        touching += 1;
        assert!((one.way.length() - 1.0).abs() < 1.0e-3, "{n}");
        let names: Vec<u32> = one.points().iter().map(|p| p.name).collect();
        let mut once = names.clone();
        once.sort_unstable();
        once.dedup();
        for p in one.points() {
            assert!(p.gap <= MARGIN + 1.0e-5 && p.at.is_finite(), "{n}: {p:?}");
            // Near both: no farther out than either's skin.
            for (shape, turn, from) in [(&a, &ta, p.at), (&b, &tb, p.at - apart)] {
                let own = turn.back(from);
                let bounds = shape.solid().bounds(V3::ZERO, &Turn::NONE.table());
                let is = |room: f32| {
                    let own = crate::maths::Bounds::new(own, own);
                    bounds.grown(room + p.gap.abs()).holds(&own)
                };
                outside += usize::from(!is(0.04));
                assert!(is(0.3), "{n}: {a:?} {b:?} {ta:?} {tb:?} {apart:?} {one:?}");
            }
        }
        if (one.way + other.way).length() > 0.05 {
            apart_way += 1;
        }
    }
    // Only round things well into each other.
    assert!(outside * 1_000 <= touching, "{outside} of {touching}");
    // Only where two ways out are as good.
    assert!(apart_way * 50 <= touching, "{apart_way} of {touching}");
}

#[test]
fn a_crate_on_a_floor_touches_at_its_four_corners() {
    let floor = Shape::a_box(20.0, 1.0, 20.0);
    let none = Turn::NONE.table();
    let turn = Turn::about(V3::UP, 0.4).table();
    let crate_ = Shape::a_box(1.0, 1.0, 1.0);
    let seen = touch(&floor, &none, &crate_, &turn, v3(3.0, 0.999, -2.0));
    assert_eq!(seen.points().len(), 4);
    assert!((seen.way - V3::UP).length() < 1.0e-5);
    for p in seen.points() {
        assert!((p.gap + 0.001).abs() < 1.0e-5, "{p:?}");
        assert!((p.at.y - 0.4995).abs() < 1.0e-5, "{p:?}");
        let from = p.at - v3(3.0, 0.4995, -2.0);
        assert!((from.length() - 0.5f32.sqrt()).abs() < 1.0e-4);
    }
    // Turned a hair, its corners keep their names.
    let more = Turn::about(V3::UP, 0.401).table();
    let next = touch(&floor, &none, &crate_, &more, v3(3.0, 0.999, -2.0));
    let names = |t: &Touch| {
        let mut all: Vec<u32> = t.points().iter().map(|p| p.name).collect();
        all.sort_unstable();
        all
    };
    assert_eq!(names(&seen), names(&next));
}

#[test]
fn a_pill_lies_on_two_points_and_stands_on_one() {
    let floor = Shape::a_box(20.0, 1.0, 20.0);
    let pill = Shape::Pill {
        half: 0.6,
        round: 0.25,
    };
    let none = Turn::NONE.table();
    let laid = Turn::about(v3(0.0, 0.0, 1.0), std::f32::consts::FRAC_PI_2).table();
    let seen = touch(&floor, &none, &pill, &laid, v3(0.0, 0.749, 0.0));
    assert_eq!(seen.points().len(), 2);
    let along = seen.points()[0].at - seen.points()[1].at;
    assert!((along.length() - 1.2).abs() < 1.0e-3, "{along:?}");
    let stood = touch(&floor, &none, &pill, &none, v3(0.0, 1.349, 0.0));
    assert_eq!(stood.points().len(), 1);
    assert!((stood.points()[0].gap + 0.001).abs() < 1.0e-4);
}

#[test]
fn pills_along_each_other_touch_at_both_ends() {
    let pill = Shape::Pill {
        half: 1.0,
        round: 0.2,
    };
    let none = Turn::NONE.table();
    let seen = touch(&pill, &none, &pill, &none, v3(0.399, 0.5, 0.0));
    assert_eq!(seen.points().len(), 2);
    assert!((seen.way.x - 1.0).abs() < 1.0e-4);
    let long = (seen.points()[0].at - seen.points()[1].at).length();
    assert!((long - 1.5).abs() < 1.0e-3, "{long}");
}

#[test]
fn a_cone_from_outside_stands_on_its_foot() {
    let floor = Shape::a_box(20.0, 1.0, 20.0);
    let cone = Shape::Other(Arc::new(Cone {
        high: 2.0,
        round: 0.8,
    }));
    let none = Turn::NONE.table();
    let seen = touch(&floor, &none, &cone, &none, v3(1.0, 0.999, 1.0));
    assert_eq!(seen.points().len(), 4, "{seen:?}");
    assert!((seen.way - V3::UP).length() < 1.0e-4);
    let ground = seen.points().iter().fold(V3::ZERO, |s, p| s + p.at) * 0.25;
    assert!(
        (ground - v3(1.0, 0.4995, 1.0)).length() < 0.05,
        "{ground:?}"
    );
}
