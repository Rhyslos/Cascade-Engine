use super::*;
use crate::shapes::Convex;

/// A box's triangles, facing out.
fn a_box(low: V3, high: V3) -> Vec<[V3; 3]> {
    let at = |x: usize, y: usize, z: usize| {
        v3([low.x, high.x][x], [low.y, high.y][y], [low.z, high.z][z])
    };
    let sides = [
        [at(0, 0, 0), at(0, 1, 0), at(1, 1, 0), at(1, 0, 0)],
        [at(1, 0, 1), at(1, 1, 1), at(0, 1, 1), at(0, 0, 1)],
        [at(0, 0, 1), at(0, 1, 1), at(0, 1, 0), at(0, 0, 0)],
        [at(1, 0, 0), at(1, 1, 0), at(1, 1, 1), at(1, 0, 1)],
        [at(0, 1, 0), at(0, 1, 1), at(1, 1, 1), at(1, 1, 0)],
        [at(0, 0, 1), at(0, 0, 0), at(1, 0, 0), at(1, 0, 1)],
    ];
    let two = |[a, b, c, d]: [V3; 4]| [[a, b, c], [a, c, d]];
    sides.into_iter().flat_map(two).collect()
}

/// What's turned round up: `line` its distance and height, one after another.
fn turned(line: &[(f32, f32)], count: usize) -> Vec<[V3; 3]> {
    let at = |n: usize, (round, up): (f32, f32)| {
        let turn = std::f64::consts::TAU * (n % count) as f64 / count as f64;
        let (s, c) = physics::maths::sine_and_cosine(turn);
        v3(round * s as f32, up, round * c as f32)
    };
    let mut made = Vec::new();
    for n in 0..count {
        for two in line.windows(2) {
            let [a, b] = [two[0], two[1]].map(|p| at(n, p));
            let [c, d] = [two[1], two[0]].map(|p| at(n + 1, p));
            made.extend([[a, b, c], [a, c, d]]);
        }
    }
    made
}

fn mug() -> Vec<[V3; 3]> {
    let line = [
        (0.0, 0.0),
        (0.5, 0.0),
        (0.5, 1.2),
        (0.42, 1.2),
        (0.42, 0.1),
        (0.0, 0.1),
    ];
    let mut made = turned(&line, 32);
    // Its handle.
    for (low, high) in [
        (v3(0.48, 0.85, -0.06), v3(0.8, 0.95, 0.06)),
        (v3(0.7, 0.3, -0.06), v3(0.8, 0.95, 0.06)),
        (v3(0.48, 0.3, -0.06), v3(0.8, 0.4, 0.06)),
    ] {
        made.extend(a_box(low, high));
    }
    made
}

fn chair() -> Vec<[V3; 3]> {
    let mut made = a_box(v3(-0.5, 0.9, -0.5), v3(0.5, 1.0, 0.5));
    made.extend(a_box(v3(-0.5, 1.0, -0.5), v3(0.5, 2.0, -0.42)));
    for (x, z) in [(-0.45, -0.45), (0.45, -0.45), (-0.45, 0.45), (0.45, 0.45)] {
        let half = v3(0.05, 0.0, 0.05);
        let at = v3(x, 0.0, z);
        made.extend(a_box(at - half, at + half + v3(0.0, 0.9, 0.0)));
    }
    made
}

/// An arch of stones, one drawn outline: 3 wide, 2 high.
fn arch() -> Vec<[V3; 3]> {
    let mut made = Vec::new();
    let count = 12;
    let at = |n: usize, round: f32, z: f32| {
        let turn = std::f64::consts::PI * n as f64 / count as f64;
        let (s, c) = physics::maths::sine_and_cosine(turn);
        v3(round * c as f32, 0.8 + round * s as f32, z)
    };
    let mut side = |[a, b, c, d]: [V3; 4]| made.extend([[a, b, c], [a, c, d]]);
    for n in 0..count {
        let of = |round: f32, z: f32| [at(n, round, z), at(n + 1, round, z)];
        let ([a, b], [c, d]) = (of(1.0, -0.3), of(1.5, -0.3));
        let ([e, f], [g, h]) = (of(1.0, 0.3), of(1.5, 0.3));
        side([a, b, d, c]);
        side([e, g, h, f]);
        side([c, d, h, g]);
        side([a, e, f, b]);
    }
    for x in [-1.5, 1.0] {
        made.extend(a_box(v3(x, 0.0, -0.3), v3(x + 0.5, 0.8, 0.3)));
    }
    made
}

/// Whether a ball `round` fits at `at` among `solids`.
fn is_free(solids: &[Sided], at: V3, round: f32) -> bool {
    use crate::maths::M3;
    let ball = crate::shapes::Shape::ball(round);
    solids.iter().all(|solid| {
        crate::general::far_apart(solid, &M3::NONE, ball.solid(), &M3::NONE, at).0 > 0.0
    })
}

fn room(solids: &[Sided]) -> f32 {
    solids.iter().map(|s| s.bulk().size).sum()
}

#[test]
fn a_mug_a_chair_and_an_arch_keep_their_holes() {
    let cut = carved(&mug(), 32);
    assert!(room(&cut) < 0.45, "it's {} and no more", room(&cut));
    assert!(
        is_free(&cut, v3(0.0, 0.7, 0.0), 0.3),
        "it can be poured into"
    );
    assert!(
        is_free(&cut, v3(0.6, 0.62, 0.0), 0.06),
        "a finger through its handle"
    );
    assert!(!is_free(&cut, v3(0.0, 0.05, 0.0), 0.02) && !is_free(&cut, v3(0.46, 0.6, 0.0), 0.02));
    let cut = carved(&chair(), 16);
    assert!((6..=7).contains(&cut.len()), "a seat, a back and four legs");
    assert!(is_free(&cut, v3(0.0, 0.45, 0.0), 0.35), "under it");
    assert!(is_free(&cut, v3(0.0, 1.5, 0.05), 0.4), "on it");
    let true_room = 0.1 + 0.08 + 4.0 * 0.009;
    let of = room(&cut) / true_room;
    assert!((of - 1.0).abs() < 0.04, "{of} of what it is");
    let cut = carved(&arch(), 24);
    assert!(is_free(&cut, v3(0.0, 0.8, 0.0), 0.85), "through it");
    assert!(!is_free(&cut, v3(0.0, 2.05, 0.0), 0.02) && !is_free(&cut, v3(1.25, 0.4, 0.0), 0.02));
}

#[test]
fn one_piece_is_whats_wrapped_round_and_a_plain_one_stays_whole() {
    let whole = carved(&chair(), 1);
    assert_eq!(whole.len(), 1);
    assert!(!is_free(&whole, v3(0.0, 0.45, 0.0), 0.35));
    let plain = carved(&a_box(V3::ZERO, v3(1.0, 2.0, 3.0)), 32);
    assert_eq!(plain.len(), 1);
    assert!((room(&plain) - 6.0).abs() < 1e-3);
    assert!(carved(&[], 8).is_empty());
    // A sheet with nothing inside it.
    let sheet = [[V3::ZERO, v3(1.0, 0.0, 0.0), v3(0.0, 1.0, 0.0)]];
    assert_eq!(carved(&sheet, 8).len(), 1);
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_models_are_cut() {
    let mut knot = Vec::new();
    for n in 0..40 {
        let turn = std::f64::consts::TAU * f64::from(n) / 40.0;
        let (s, c) = physics::maths::sine_and_cosine(turn);
        let at = v3(
            2.0 * c as f32,
            (3.0 * turn as f32 % 2.0) * 0.5,
            2.0 * s as f32,
        );
        knot.extend(
            turned(&[(0.0, 0.0), (0.3, 0.1), (0.3, 0.6), (0.0, 0.8)], 24)
                .into_iter()
                .map(|t| t.map(|p| p + at)),
        );
    }
    for (name, model) in [
        ("mug", mug()),
        ("chair", chair()),
        ("arch", arch()),
        ("knot", knot),
    ] {
        for count in [8, 24, 64] {
            let began = std::time::Instant::now();
            let made = carved(&model, count);
            println!(
                "scale | {name} of {} into {count} | {} solids in {:?}",
                model.len(),
                made.len(),
                began.elapsed()
            );
        }
    }
}
