use crate::body::{Body, Key, Kind, Part};
use crate::joints::{Hold, Joint, Motor, Spring};
use crate::maths::{Place, Turn, V2, v2};
use crate::shapes::Shape;
use crate::space::{Settings, Space};
use std::collections::BTreeSet;

/// Numbers that are the same every run.
struct Numbers(u64);

impl Numbers {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * ((self.next() >> 40) as f32 / (1u64 << 24) as f32)
    }

    fn below(&mut self, count: u64) -> u64 {
        self.next() % count
    }
}

fn any_part(r: &mut Numbers) -> Part {
    let shape = match r.below(5) {
        0 => Shape::Round {
            at: v2(r.between(-0.2, 0.2), 0.0),
            radius: r.between(0.2, 0.8),
        },
        1 => Shape::Pill {
            from: v2(-0.4, 0.0),
            to: v2(r.between(0.0, 0.6), 0.0),
            radius: r.between(0.15, 0.4),
        },
        2 => Shape::Box {
            at: V2::ZERO,
            size: v2(r.between(0.3, 2.0), r.between(0.3, 1.5)),
            angle: r.between(0.0, 3.0),
            rounded: 0.1,
        },
        3 => Shape::outline(&[
            v2(-0.5, -0.5),
            v2(0.5, -0.5),
            v2(0.5, 0.0),
            v2(0.0, 0.1),
            v2(-0.1, 0.5),
            v2(-0.5, 0.5),
        ]),
        _ => Shape::boxed(v2(r.between(0.3, 1.5), r.between(0.3, 1.5))),
    };
    let mut part = Part::new(shape);
    part.surface.bounce = [0.0, 0.0, 0.5, 1.0][r.below(4) as usize];
    part.surface.grip = r.between(0.0, 1.0);
    part.surface.along = [0.0, 0.0, 0.0, 3.0][r.below(4) as usize];
    part.weight = r.between(0.2, 5.0);
    part
}

fn any_hold(r: &mut Numbers) -> Hold {
    let spring = Spring {
        hertz: r.between(0.5, 20.0),
        damping: r.between(0.0, 2.0),
    };
    let motor = Motor {
        speed: r.between(-10.0, 10.0),
        strength: r.between(0.0, 500.0),
    };
    let perhaps = r.below(2) == 0;
    let way = v2(r.between(-1.0, 1.0), 1.0);
    match r.below(6) {
        0 => Hold::Pin {
            limits: perhaps.then_some((-0.5, 0.7)),
            motor: (!perhaps).then_some(motor),
            spring: perhaps.then_some((spring, 0.1)),
        },
        1 => Hold::Reach {
            least: 0.0,
            most: r.between(0.5, 4.0),
            spring: perhaps.then_some((spring, 1.0)),
            motor: None,
        },
        2 => Hold::Slide {
            way,
            limits: Some((-1.0, 1.0)),
            motor: perhaps.then_some(motor),
            spring: None,
        },
        3 => Hold::Wheel {
            way,
            limits: perhaps.then_some((-0.3, 0.3)),
            spring: Some(spring),
            motor: Some(motor),
        },
        4 => Hold::Weld {
            gives: perhaps.then_some(spring),
            turns: None,
        },
        _ => Hold::Pull {
            spring,
            strength: r.between(1.0, 500.0),
            twist: if perhaps { 50.0 } else { 0.0 },
        },
    }
}

/// One thing done to the space that game code might do.
fn meddle(s: &mut Space, r: &mut Numbers, next: &mut Key) {
    let keys: Vec<Key> = s.keys().filter(|k| *k >= 10).collect();
    let some = |r: &mut Numbers| {
        keys.get(r.below(keys.len().max(1) as u64) as usize)
            .copied()
    };
    let at = Place::new(
        f64::from(r.between(-7.0, 7.0)),
        f64::from(r.between(-1.0, 12.0)),
    );
    let turn = Turn::by(r.between(-3.0, 3.0));
    match r.below(16) {
        0..=2 if keys.len() < 60 => {
            let kind = [
                Kind::Falls,
                Kind::Falls,
                Kind::Falls,
                Kind::Moved,
                Kind::Still,
            ];
            let kind = kind[r.below(5) as usize];
            let body = Body {
                kind,
                place: at,
                turn,
                moving: v2(r.between(-20.0, 20.0), r.between(-20.0, 20.0)),
                fast: r.below(4) == 0,
                lock_turn: r.below(8) == 0,
                ..Body::default()
            };
            let mut parts = vec![any_part(r)];
            if r.below(3) == 0 {
                parts.push(any_part(r));
            }
            if kind == Kind::Still && r.below(2) == 0 {
                parts[0].one_way = Some(v2(0.0, 1.0));
            }
            let _ = s.put(*next, body, parts);
            *next += 1;
        }
        3 => {
            if let Some(key) = some(r) {
                s.remove(key);
            }
        }
        4 => {
            if let Some(key) = some(r) {
                s.place(key, at, turn);
            }
        }
        5 | 6 => {
            if let Some(key) = some(r) {
                let knock = v2(r.between(-50.0, 50.0), r.between(-50.0, 50.0));
                s.knock(key, knock, Some(at));
            }
        }
        7 => {
            if let Some(key) = some(r) {
                s.set_moving(
                    key,
                    v2(r.between(-300.0, 300.0), 0.0),
                    r.between(-50.0, 50.0),
                );
            }
        }
        8 => {
            if let Some(key) = some(r) {
                s.hold(key, r.below(2) == 0);
            }
        }
        9..=11 => {
            if let Some(key) = some(r)
                && let Some(state) = s.state(key)
            {
                let by = v2(r.between(-0.5, 0.5), r.between(-0.5, 0.5));
                s.glide(key, state.place.moved(by), state.turn.turned(0.05));
            }
        }
        12 => {
            if let (Some(a), Some(b)) = (some(r), some(r)) {
                let joint = Joint {
                    a: (r.below(4) != 0).then_some(a),
                    b,
                    at_a: Place::new(f64::from(r.between(-1.0, 1.0)), 0.5),
                    at_b: v2(r.between(-1.0, 1.0), -0.5),
                    angle: 0.0,
                    hold: any_hold(r),
                    meet: r.below(2) == 0,
                    breaks_at: (r.below(3) == 0).then_some(2_000.0),
                    breaks_twisted: None,
                };
                s.put_joint(r.below(12), joint);
            }
        }
        13 => {
            s.take_joint(r.below(12));
        }
        14 => {
            if let Some(key) = some(r) {
                match r.below(5) {
                    0 => s.sleep(key),
                    1 => s.wake(key),
                    2 => {
                        s.drop_through(key);
                    }
                    3 => s.remake(key, |b| b.gravity = 1.0 - b.gravity),
                    _ => s.resurface(key, |_, p| p.surface.bounce = 0.0),
                }
            }
        }
        _ => {}
    }
}

/// Random things done to random bodies for a long while: nothing's lost,
/// nothing gets out, nothing hangs in the air asleep, and every beginning
/// has one end.
#[test]
fn whatever_is_done_to_it_it_holds_together() {
    for seed in 0..40 {
        let mut r = Numbers(seed);
        let mut s = Space::new(Settings::default());
        for (key, at, size) in [
            (1, (0.0, -5.0), (20.0, 6.0)),
            (2, (-10.0, 5.0), (4.0, 30.0)),
            (3, (10.0, 5.0), (4.0, 30.0)),
            (4, (0.0, 17.0), (20.0, 6.0)),
        ] {
            let body = Body {
                kind: Kind::Still,
                place: Place::new(at.0, at.1),
                ..Body::default()
            };
            s.put(key, body, vec![Part::new(Shape::boxed(v2(size.0, size.1)))])
                .unwrap();
        }
        let mut next = 10;
        let mut touching: BTreeSet<(Key, Key)> = BTreeSet::new();
        let seconds = [1.0 / 60.0, 1.0 / 60.0, 1.0 / 30.0, 1.0 / 144.0][seed as usize % 4];
        for tick in 0..1_500 {
            if tick % 3 == 0 && tick < 1_000 {
                meddle(&mut s, &mut r, &mut next);
            }
            let report = s.step(seconds).clone();
            assert!(
                report.lost.is_empty(),
                "seed {seed}, tick {tick}: {:?} lost",
                report.lost
            );
            for pair in &report.ended {
                assert!(
                    touching.remove(pair),
                    "seed {seed}, tick {tick}: {pair:?} ended twice"
                );
            }
            for pair in &report.began {
                assert!(
                    touching.insert(*pair),
                    "seed {seed}, tick {tick}: {pair:?} began twice"
                );
            }
            for (a, b) in &touching {
                assert!(
                    s.touch(*a, *b),
                    "seed {seed}, tick {tick}: ({a}, {b}) never ended"
                );
            }
        }
        for key in s.keys().collect::<Vec<_>>() {
            let state = s.state(key).unwrap();
            assert!(state.place.is_finite() && state.moving.is_finite());
            let falls = s
                .made(key)
                .is_some_and(|m| m.kind == Kind::Falls && !m.held && m.gravity > 0.0);
            if falls && !state.awake {
                let joined = s
                    .joints
                    .values()
                    .any(|j| j.made.a == Some(key) || j.made.b == key);
                assert!(
                    joined || !s.touching(key).is_empty(),
                    "seed {seed}: {key} hangs in the air at {:?}",
                    state.place
                );
            }
        }
    }
}
