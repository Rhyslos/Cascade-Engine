use super::*;
use crate::colliders::{Collider, NEW_BOX};
use crate::world::Transform;

/// A zone 2 wide and 6 tall standing at 5 across (4 to 6, 0 to 6 up), and
/// a unit box standing in it at 2 up (4.5 to 5.5, 2 to 3).
fn pointable() -> (World, EntityId, EntityId) {
    let mut world = World::default();
    let zone = world.spawn("Zone", Transform::at([5.0, 0.0]));
    world.get_mut(zone).unwrap().zone = Some(crate::zones::Zone {
        shape: crate::zones::ZoneShape::Box {
            size: [2.0, 6.0],
            offset: [0.0, 3.0],
        },
        layers: 1,
        zones: false,
        area: None,
    });
    let coin = world.spawn("Coin", Transform::at([5.0, 2.0]));
    world.get_mut(coin).unwrap().collider = Some(Collider::solid(NEW_BOX));
    (world, zone, coin)
}

const PIXEL: f32 = 1.0 / 16.0;

fn button(held: bool, pressed: bool, released: bool) -> ActionState {
    ActionState {
        held,
        pressed,
        released,
        axis: [0.0, 0.0],
    }
}

#[test]
fn the_smallest_thing_under_the_mouse_is_pointed_at() {
    let (mut world, zone, coin) = pointable();
    assert_eq!(world.pointed_at([5.0, 2.5], 16.0), Some(coin));
    assert_eq!(world.pointed_at([4.2, 1.0], 16.0), Some(zone));
    assert_eq!(world.pointed_at([9.0, 1.0], 16.0), None);
    // A hidden one isn't pointed at: what's behind it is.
    world.get_mut(coin).unwrap().hidden = true;
    assert_eq!(world.pointed_at([5.0, 2.5], 16.0), Some(zone));
}

#[test]
fn the_mouse_coming_and_going_and_a_click_are_heard() {
    let (_, zone, coin) = pointable();
    let mut pointing = Pointing::default();
    let rest = button(false, false, false);
    assert_eq!(
        pointing.step(Some([4.2, 1.0]), Some(zone), rest, PIXEL),
        [(zone, PointerEvent::Entered)]
    );
    assert_eq!(
        pointing.step(Some([5.0, 2.5]), Some(coin), rest, PIXEL),
        [(zone, PointerEvent::Left), (coin, PointerEvent::Entered)]
    );
    // Down and up again on the coin, between two ticks: a click.
    assert_eq!(
        pointing.step(
            Some([5.0, 2.5]),
            Some(coin),
            button(false, true, true),
            PIXEL
        ),
        [(coin, PointerEvent::Clicked)]
    );
    // Down on it, up off it: no click.
    assert!(
        pointing
            .step(
                Some([5.0, 2.5]),
                Some(coin),
                button(true, true, false),
                PIXEL
            )
            .is_empty()
    );
    assert_eq!(
        pointing.step(Some([5.01, 2.5]), None, button(false, false, true), PIXEL),
        [(coin, PointerEvent::Left)]
    );
    assert_eq!(pointing, Pointing::default());
}

#[test]
fn a_press_that_moves_far_enough_is_a_drag_ending_wherever_it_lets_go() {
    let (_, _, coin) = pointable();
    let mut pointing = Pointing::default();
    pointing.step(
        Some([5.0, 2.5]),
        Some(coin),
        button(true, true, false),
        PIXEL,
    );
    // Two pixels isn't far enough.
    let moved = [5.0 + 2.0 * PIXEL, 2.5];
    assert!(
        pointing
            .step(Some(moved), Some(coin), button(true, false, false), PIXEL)
            .is_empty()
    );
    let further = [5.0 + 3.0 * PIXEL, 2.5];
    assert_eq!(
        pointing.step(Some(further), Some(coin), button(true, false, false), PIXEL),
        [(coin, PointerEvent::DragStarted)]
    );
    // Let go off it: the drag ends, and it isn't a click.
    assert_eq!(
        pointing.step(Some([9.0, 2.5]), None, button(false, false, true), PIXEL),
        [(coin, PointerEvent::Left), (coin, PointerEvent::DragEnded)]
    );
    // A press on nothing starts nothing.
    assert!(
        pointing
            .step(Some([9.0, 2.5]), None, button(true, true, false), PIXEL)
            .is_empty()
    );
    assert_eq!(pointing.pressed, None);
}
