//! Tests of where a screen goes on the game's picture.

use super::*;

fn frame(rect: [f32; 2], seen: [u32; 2]) -> Frame {
    Frame {
        rect: Rect::from_min_size(pos2(10.0, 20.0), rect.into()),
        resolution: [320, 180],
        seen,
    }
}

#[test]
fn a_screen_covers_the_game_s_own_picture() {
    let ground = frame([640.0, 360.0], [320, 180]).ground(None);
    assert_eq!(ground.origin, pos2(10.0, 20.0));
    assert_eq!((ground.scale, ground.size), (2.0, [320.0, 180.0]));
    // Its own design size, scaled to it.
    let ground = frame([640.0, 360.0], [320, 180]).ground(Some([1280, 720]));
    assert_eq!((ground.scale, ground.size), (0.5, [1280.0, 720.0]));
}

#[test]
fn a_window_showing_more_takes_the_screen_to_its_edges() {
    // Wider than the game: as big as before, out to both sides.
    let ground = frame([800.0, 360.0], [400, 180]).ground(None);
    assert_eq!(ground.origin, pos2(10.0, 20.0));
    assert_eq!((ground.scale, ground.size), (2.0, [400.0, 180.0]));
    // On its own design size too, and down as well as across.
    let ground = frame([640.0, 480.0], [320, 240]).ground(Some([640, 360]));
    assert_eq!((ground.scale, ground.size), (1.0, [640.0, 480.0]));
}

#[test]
fn a_stretched_picture_keeps_the_screen_s_shape_in_its_middle() {
    let ground = frame([960.0, 360.0], [320, 180]).ground(None);
    assert_eq!((ground.scale, ground.origin), (2.0, pos2(170.0, 20.0)));
    assert_eq!(ground.size, [320.0, 180.0]);
}
