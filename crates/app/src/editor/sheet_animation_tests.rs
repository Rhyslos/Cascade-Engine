use super::*;

fn piece(name: &str, x: u32) -> Piece {
    Piece {
        name: name.into(),
        x,
        y: 0,
        w: 16,
        h: 16,
    }
}

#[test]
fn frames_are_added_in_order_a_piece_may_come_twice_and_the_last_is_taken_out() {
    let mut making = Making::new("", &[]);
    assert_eq!(making.name, "Animation");
    let [a, b] = [[0, 0, 16, 16], [16, 0, 16, 16]];
    making.add(a);
    making.add(b);
    making.add(a);
    assert_eq!(making.frames, [a, b, a]);
    making.take_out(a);
    assert_eq!(making.frames, [a, b], "its last frame went");
    let taken = vec!["Animation".to_string()];
    assert_eq!(Making::new("Town", &taken).name, "Animation2");
}

#[test]
fn an_animation_needs_two_frames_and_a_name_no_piece_has() {
    let pieces = [piece("Water1", 0), piece("Water2", 16)];
    let mut making = Making::new("Town", &[]);
    making.add([0, 0, 16, 16]);
    assert!(making.made(&pieces, &[]).is_err(), "one frame");
    making.add([16, 0, 16, 16]);
    making.name = "Water1".into();
    assert!(making.made(&pieces, &[]).is_err(), "a piece's name");
    making.name = "Two words".into();
    assert!(
        making.made(&pieces, &[]).is_err(),
        "a name game code can't use"
    );
    making.name = "Water".into();
    making.plays = Plays::BackAndForth;
    let made = making.made(&pieces, &[]).unwrap();
    assert_eq!(made.frames.len(), 2);
    assert_eq!(made.folder, "Town");
    assert_eq!(made.plays, Plays::BackAndForth);
    // Changing it, its own name stays free.
    let again = Making::of(0, &made);
    assert!(again.made(&pieces, std::slice::from_ref(&made)).is_ok());
}

#[test]
fn the_player_steps_through_its_frames_as_they_play() {
    let mut making = Making::new("", &[]);
    for x in [0, 16, 32] {
        making.add([x, 0, 16, 16]);
    }
    making.speed = 2.0;
    making.started = 10.0;
    assert_eq!(making.shown(10.0), 0);
    assert_eq!(making.shown(11.0), 2);
    assert_eq!(making.shown(11.5), 0, "over and over");
    making.plays = Plays::Once;
    assert_eq!(making.shown(20.0), 2, "once: stays on the last");
    making.playing = false;
    making.at = 1;
    assert_eq!(making.shown(99.0), 1, "stopped: the frame stepped to");
}
