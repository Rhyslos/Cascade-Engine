use super::*;
use crate::shapes::{Convex, Shape};

/// What's left of its energy, the greatest that ever was off, and when it first
/// turned over about its middle way.
fn spun(hard: V3, spin: V3, seconds: u32) -> (f32, f32, Option<f32>) {
    let ease = v3(1.0 / hard.x, 1.0 / hard.y, 1.0 / hard.z);
    let mut turn = Turn::about(v3(1.0, 2.0, 3.0), 0.7);
    let mut spin = turn.turn(spin);
    let energy = |turn: Turn, spin: V3| {
        let own = turn.back(spin);
        0.5 * own.dot(hard.each_by(own))
    };
    let store = |turn: Turn, spin: V3| turn.turn(hard.each_by(turn.back(spin)));
    let (first, kept) = (energy(turn, spin), store(turn, spin));
    let h = 1.0 / 720.0;
    let (mut worst, mut over) = (0.0f32, None);
    for n in 0..seconds * 720 {
        (turn, spin) = carried(turn, spin, hard, ease, h);
        worst = worst.max((energy(turn, spin) / first - 1.0).abs());
        if over.is_none() && turn.back(spin).y < 0.0 {
            over = Some(n as f32 * h);
        }
    }
    let now = store(turn, spin);
    assert!(
        (now - kept).length() < 0.01 * kept.length(),
        "its way holds"
    );
    (energy(turn, spin) / first, worst, over)
}

#[test]
fn a_flying_plank_pole_and_coin_keep_their_spin_for_a_minute() {
    let plank = Shape::a_box(1.0, 0.05, 0.3).bulk().hard.0;
    let pole = Shape::a_box(0.05, 3.0, 0.05).bulk().hard.0;
    let coin = Shape::a_box(0.3, 0.02, 0.3).bulk().hard.0;
    for (name, hard) in [("plank", plank), ("pole", pole), ("coin", coin)] {
        for fast in [5.0, 20.0, 50.0] {
            let spin = v3(0.3 * fast, fast, 0.1 * fast);
            let hard = v3(hard[0], hard[1], hard[2]);
            // It swings a little to and fro, and never creeps: no farther in a
            // minute than in a second.
            let (_, first, _) = spun(hard, spin, 1);
            let (_, worst, _) = spun(hard, spin, 60);
            assert!(worst < 0.03, "{name} at {fast}: {worst}");
            assert!(worst < first + 0.01, "{name} at {fast}: {first}, {worst}");
        }
    }
}

#[test]
fn something_spun_about_its_middle_way_turns_over_when_it_should() {
    // Worked out in far smaller steps, in more digits: 0.940 seconds.
    let (_, _, over) = spun(v3(0.6, 1.0, 1.4), v3(0.02, 20.0, 0.0), 5);
    let over = over.expect("it turns over");
    assert!((over - 0.94).abs() < 0.0094, "{over}");
}

#[test]
fn a_ball_and_a_cube_spin_evenly_and_a_plank_doesnt() {
    assert!(is_even(v3(1.0, 1.0, 1.0)));
    assert!(!is_even(v3(1.0, 1.0, 0.9)));
}
