use super::*;

#[test]
fn only_what_changed_is_carried_to_the_others_picked() {
    let before = Area3::default();
    let after = Area3 {
        size: [12.0, 3.0, 10.0],
        heavy: 1.2,
        ..Area3::default()
    };
    let mut own = Area3 {
        size: [4.0, 5.0, 6.0],
        way: [1.0, 0.0, 0.0],
        ..Area3::default()
    };
    carry(&mut own, &before, &after, true);
    assert_eq!((own.size, own.heavy), ([6.0, 5.0, 6.0], 1.2));
    assert_eq!(own.way, [1.0, 0.0, 0.0]);
    carry(&mut own, &after, &Area3::new(What::Wind), false);
    assert_eq!((own.does, own.size), (What::Wind, [6.0, 5.0, 6.0]));
    assert_eq!(own.way, Area3::new(What::Wind).way);
}
