use super::*;
use crate::shapes::Shape;

/// Numbers that jump about, the same each time.
fn chances(mut seed: u32) -> impl FnMut() -> f32 {
    move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / 16_777_216.0
    }
}

fn whole(solid: &Shape, at: V3, turn: Turn, of: usize) -> Whole<'_> {
    Whole {
        solid,
        at,
        turn,
        of,
    }
}

#[test]
fn nothings_lost_as_it_shatters_and_each_bit_is_round_its_own_place() {
    let shapes = [
        Shape::a_box(2.0, 3.0, 1.0),
        Shape::a_box(2.0, 0.02, 2.0),
        Shape::ball(0.8),
        Shape::Pill {
            half: 0.5,
            round: 0.3,
        },
    ];
    for (n, shape) in shapes.iter().enumerate() {
        let turn = Turn::about(v3(0.3, 1.0, 0.2), 0.7);
        let one = [whole(shape, v3(4.0, 1.0, -2.0), turn, 7)];
        let own = Lump::of(shape, V3::ZERO, &M3::NONE).room();
        for seed in 1..12 {
            let round = places(&one, 24, None, &mut chances(seed));
            assert_eq!(round.len(), 24, "{n}");
            let bits = shattered(&one, &round, true);
            assert!(bits.len() > 18, "{n} {seed}: {}", bits.len());
            let all: f32 = bits.iter().map(|bit| bit.room).sum();
            assert!((all - own).abs() < 0.01 * own, "{n} {seed}: {all} {own}");
            for bit in &bits {
                assert!(bit.pieces.iter().all(|p| p.of == 7 && p.corners.len() >= 4));
                let far = |p: &V3| (*p - bit.middle).length();
                let nearest = round.iter().map(far).fold(f32::MAX, f32::min);
                let within = |p: &V3| bit.cuts.iter().all(|c| p.dot(c.out) <= c.far + 1e-4);
                assert!(round.iter().any(|p| within(p) && far(p) < nearest + 1.0));
                for corner in bit.pieces.iter().flat_map(|p| &p.corners) {
                    assert!(within(corner), "{n} {seed}");
                }
            }
        }
    }
}

#[test]
fn more_bits_are_near_where_its_hit() {
    let wall = Shape::a_box(10.0, 4.0, 0.3);
    let one = [whole(&wall, V3::ZERO, Turn::NONE, 0)];
    let hit = v3(-4.0, 1.0, 0.0);
    let round = places(&one, 32, Some(hit), &mut chances(3));
    let bits = shattered(&one, &round, true);
    let near = |bit: &&Bit| (bit.middle - hit).length() < 2.0;
    let (count, room) = (
        bits.iter().filter(near).count(),
        bits.iter().filter(near).map(|b| b.room).sum::<f32>(),
    );
    assert!(
        count > bits.len() / 4 && room < 0.3 * 12.0,
        "{count} {room}"
    );
}

#[test]
fn a_slice_goes_flat_through_all_its_solids() {
    // An arch: two legs and what lies over them.
    let (leg, over) = (Shape::a_box(1.0, 2.0, 1.0), Shape::a_box(5.0, 1.0, 1.0));
    let arch = [
        whole(&leg, v3(-2.0, 1.0, 0.0), Turn::NONE, 0),
        whole(&leg, v3(2.0, 1.0, 0.0), Turn::NONE, 1),
        whole(&over, v3(0.0, 2.5, 0.0), Turn::NONE, 2),
    ];
    let mut bits = sliced(&arch, v3(0.0, 1.0, 0.0), V3::UP, true);
    bits.sort_by(|a, b| a.room.total_cmp(&b.room));
    // Its feet are two bits, the rest one.
    let rooms: Vec<f32> = bits.iter().map(|b| b.room).collect();
    assert_eq!(bits.len(), 3, "{rooms:?}");
    assert!(
        (rooms[0] - 1.0).abs() < 1e-3 && (rooms[2] - 7.0).abs() < 1e-2,
        "{rooms:?}"
    );
    assert_eq!(bits[2].pieces.len(), 3);
    assert!((bits[2].middle.x).abs() < 1e-3);
    assert_eq!(sliced(&arch, v3(0.0, 1.0, 0.0), V3::UP, false).len(), 2);
    let misses = sliced(&arch, v3(0.0, 9.0, 0.0), V3::UP, true);
    assert_eq!(misses.len(), 1, "all of it on one side");
}
