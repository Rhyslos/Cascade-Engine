use super::*;
use crate::in3d::{Known3, Shell3, Shells, dot};
use crate::lines3::Line3;

const KEY: &str = "0011223344556677";

/// Whether two ways go nearly the same.
fn is_alike(a: V3, b: V3) -> bool {
    dot(a, b) > 0.99 * length(a) * length(b)
}

/// A plank 2 m long the way of x, 0.5 m high and 0.1 m thick, of twelve triangles.
fn plank() -> Vec<[V3; 3]> {
    let at = |n: usize| {
        [
            if n & 1 == 0 { -1.0 } else { 1.0 },
            if n & 2 == 0 { 0.0 } else { 0.5 },
            if n & 4 == 0 { -0.05 } else { 0.05 },
        ]
    };
    let sides = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];
    sides
        .iter()
        .flat_map(|[a, b, c, d]| [[a, b, c], [a, c, d]])
        .map(|three| three.map(|n| at(*n)))
        .collect()
}

fn shells() -> Shells {
    let shell = Shell3::new(models::Shell::new(plank()));
    let known = Known3 {
        shell: Arc::new(shell),
        is: Arc::default(),
        moves: None,
        called: String::new(),
        worked: Arc::default(),
    };
    [(KEY.to_string(), known)].into()
}

fn with(line: &mut Line3, change: impl Fn(&mut Along3)) -> Arc<crate::laid3::Laid3> {
    let mut own = Along3::mine("Plank", KEY);
    change(&mut own);
    line.along = vec![own];
    line.laid(&shells())
}

fn holds(threes: &[[V3; 3]]) -> f32 {
    let each = threes.iter().map(|[a, b, c]| dot(*a, cross(*b, *c)) / 6.0);
    each.sum()
}

#[test]
fn its_long_side_goes_along_and_a_whole_number_fits() {
    let mut line = Line3::through(&[[0.0; 3], [0.0, 0.0, 9.0]]);
    let laid = with(&mut line, |_| {});
    let Some(Mine3::Copies(copies)) = &laid.mine[0] else {
        panic!("{:?}", laid.mine);
    };
    assert_eq!(copies.len(), 5, "4.5 of them, so five a little shorter");
    let ends = |copy: &Copy3| {
        let mut ends = [-1.0, 1.0].map(|x| copy.point([x, 0.0, 0.0])[2]);
        ends.sort_by(f32::total_cmp);
        ends
    };
    for (n, copy) in copies.iter().enumerate() {
        let [from, to] = ends(copy);
        assert!((from - 1.8 * n as f32).abs() < 1.0e-3, "{from}");
        assert!((to - 1.8 * (n + 1) as f32).abs() < 1.0e-3, "{to}");
        assert!(is_alike(copy.ways[1], [0.0, 1.0, 0.0]));
    }
    let laid = with(&mut line, |own| own.loose = true);
    assert!(matches!(&laid.mine[0], Some(Mine3::Copies(all)) if all.len() == 4));
    // Apart, none's stretched.
    let laid = with(&mut line, |own| own.every = 3.0);
    let Some(Mine3::Copies(copies)) = &laid.mine[0] else {
        panic!();
    };
    assert_eq!(copies.len(), 3);
    let [from, to] = ends(&copies[1]);
    assert!((from - 3.5).abs() < 1.0e-3 && (to - 5.5).abs() < 1.0e-3);
}

#[test]
fn one_after_another_they_meet_at_their_ends_round_a_bend_and_up_a_slope() {
    let mut line = Line3::through(&[[0.0; 3], [2.0, 0.5, 8.0], [10.0, 2.0, 10.0]]);
    let laid = with(&mut line, |own| own.beside = [0.0, 0.0]);
    let Some(Mine3::Copies(copies)) = &laid.mine[0] else {
        panic!();
    };
    assert!(copies.len() > 5);
    for two in copies.windows(2) {
        // Turned a quarter right, its right end's the one behind.
        let (a, b) = (
            two[0].point([-1.0, 0.0, 0.0]),
            two[1].point([1.0, 0.0, 0.0]),
        );
        let off = length(along(a, b, -1.0));
        assert!(off < 1.0e-3, "{off}");
        assert!(
            is_alike(two[0].ways[1], [0.0, 1.0, 0.0]),
            "upright on a slope"
        );
    }
}

#[test]
fn bent_it_is_cut_finer_and_stays_whole_and_as_big() {
    let mut line = Line3::through(&[[0.0; 3], [2.0, 0.0, 9.0], [11.0, 0.0, 9.0]]);
    for sharp in [false, true] {
        line.points[1].sharp = sharp;
        let laid = with(&mut line, |own| own.repeats = false);
        let shell = laid.shell.as_ref().unwrap().shell();
        let threes = shell.triangles();
        let much = 0.5 * 0.1 * laid.long;
        let has = holds(threes);
        assert!((has - much).abs() < 0.02 * much, "{has}, not {much}");
        // No corner's farther from the line than the plank's half thickness.
        let stops = &laid.stops;
        for at in threes.iter().flatten() {
            let level = [at[0], 0.0, at[2]];
            let off = stops.windows(2).map(|two| {
                let by = along(two[1].at, two[0].at, -1.0);
                let to = along(level, two[0].at, -1.0);
                let share = dot(to, by) / dot(by, by).max(1.0e-9);
                length(along(to, by, -share.clamp(0.0, 1.0)))
            });
            let off = off.fold(f32::MAX, f32::min);
            assert!(off < 0.075, "{off} at {at:?}");
        }
        // Nor is the middle of any edge along it: nothing's straight across a bend.
        for [a, b, c] in threes {
            for (a, b) in [(a, b), (b, c), (c, a)] {
                let at = along(*a, along(*b, *a, -1.0), 0.5);
                let level = [at[0], 0.0, at[2]];
                let off = stops.windows(2).map(|two| {
                    let by = along(two[1].at, two[0].at, -1.0);
                    let to = along(level, two[0].at, -1.0);
                    let share = dot(to, by) / dot(by, by).max(1.0e-9);
                    length(along(to, by, -share.clamp(0.0, 1.0)))
                });
                assert!(off.fold(f32::MAX, f32::min) < 0.075);
            }
        }
    }
}

#[test]
fn whats_with_each_corner_goes_along_and_one_not_known_yet_is_nothing() {
    let mut line = Line3::through(&[[0.0; 3], [2.0, 0.0, 9.0], [11.0, 0.0, 9.0]]);
    let laid = with(&mut line, |own| own.repeats = false);
    let corners: Vec<Own3> = plank()
        .iter()
        .flatten()
        .map(|at| (*at, [0.0, 0.0, 1.0], [at[0], at[1], 1.0, 1.0, 1.0, 1.0]))
        .collect();
    let threes: Vec<[u32; 3]> = (0..12).map(|n| [3 * n, 3 * n + 1, 3 * n + 2]).collect();
    let (made, threes) = laid.mine[0].as_ref().unwrap().lay(&corners, &threes);
    assert!(threes.len() > 60, "{}", threes.len());
    for (at, out, rest) in made {
        assert!((length(out) - 1.0).abs() < 1.0e-3);
        assert!((at[1] - rest[1]).abs() < 1.0e-3 && rest[0].abs() < 1.0001 && rest[5] == 1.0);
    }
    let unknown = line.laid(&Shells::new());
    assert!(unknown.shell.is_none() && unknown.mine[0].is_none());
}
