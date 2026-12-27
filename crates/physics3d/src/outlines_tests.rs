use super::*;
use crate::solids::Barrel;
use std::sync::Arc;

#[test]
fn whats_square_shows_its_edges_and_whats_round_rings() {
    let count = |shape: &Shape| outline(shape).len();
    assert_eq!(count(&Shape::a_box(1.0, 2.0, 3.0)), 12);
    assert_eq!(count(&Shape::ball(0.5)), 3 * RING);
    let pill = Shape::Pill {
        half: 0.5,
        round: 0.2,
    };
    assert_eq!(count(&pill), 3 * RING);
    // Its two rims, and none along its side.
    let barrel = Shape::Other(Arc::new(Barrel::new(1.0, 0.5).unwrap()));
    let lines = outline(&barrel);
    assert!(lines.len() >= 24, "{}", lines.len());
    assert!(lines.iter().all(|[a, b]| (a.y - b.y).abs() < 1.0e-4));
    let far = lines.iter().map(|[a, _]| a.length());
    assert!(far.fold(0.0, f32::max) < 1.2);
}
