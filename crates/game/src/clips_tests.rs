use super::*;
use proptest::prelude::*;

fn frames(stem: &str, n: usize) -> Vec<String> {
    (1..=n).map(|i| format!("{stem} {i}")).collect()
}

fn sample() -> Clips {
    let mut walk = Clip::new("Walk", frames("knight", 4));
    walk.set_ways(Ways::Four);
    walk.directions[2].frames = frames("knight left", 4);
    walk.events.push(Event {
        frame: 2,
        name: "step".to_string(),
    });
    let mut attack = Clip::new("Attack", frames("knight", 3));
    attack.looping = false;
    attack.fps = 12.0;
    Clips {
        looks: vec![ClipLook {
            name: "Red".to_string(),
            picture: "0123456789abcdef".to_string(),
        }],
        clips: vec![walk, attack],
        ..Clips::new("fedcba9876543210")
    }
}

#[test]
fn a_clips_file_is_written_and_read_back_whole() {
    let clips = sample();
    let text = write(&clips);
    assert!(
        text.contains("[[clip]]") && text.contains("loop = false"),
        "{text}"
    );
    assert_eq!(read(&text).unwrap(), clips);
}

#[test]
fn a_frame_goes_round_while_looping_and_holds_once_done() {
    let clips = sample();
    let walk = clips.clip("Walk").unwrap();
    assert_eq!(walk.frame_at(0.0, 4), 0);
    assert_eq!(walk.frame_at(0.13, 4), 1, "8 frames a second");
    assert_eq!(walk.frame_at(0.5, 4), 0, "round again");
    let attack = clips.clip("Attack").unwrap();
    assert_eq!(attack.frame_at(10.0, 3), 2, "held on the last");
    assert_eq!(attack.frame_at(f64::NAN, 3), 0);
    assert_eq!(attack.frame_at(-5.0, 3), 0);
    assert_eq!(attack.frame_at(1e300, 3), 2);
    assert_eq!(walk.frame_at(1.0, 0), 0, "no frames");
}

#[test]
fn a_slant_in_a_clip_of_four_ways_shows_its_side() {
    let mut walk = Clip::new("Walk", vec!["right".to_string()]);
    walk.set_ways(Ways::Four);
    for d in &mut walk.directions {
        d.frames = vec![format!("{:?}", d.facing)];
    }
    for (slant, side) in [
        (Facing::UpRight, "Right"),
        (Facing::DownRight, "Right"),
        (Facing::UpLeft, "Left"),
        (Facing::DownLeft, "Left"),
    ] {
        assert_eq!(walk.frames(slant)[0], side);
    }
}

#[test]
fn a_facing_shows_its_own_frames_or_the_nearest_direction_s() {
    let clips = sample();
    let walk = clips.clip("Walk").unwrap();
    assert_eq!(walk.frames(Facing::Left)[0], "knight left 1");
    assert_eq!(walk.frames(Facing::Right)[0], "knight 1");
    // Four ways: down-left is as near left as down; either is fine, but
    // it's one of the two.
    let near = &walk.frames(Facing::UpLeft)[0];
    assert!(near == "knight left 1" || near == "knight 1");
    let attack = clips.clip("Attack").unwrap();
    assert_eq!(
        attack.frames(Facing::Up)[0],
        "knight 1",
        "one way: the same frames every way"
    );
}

#[test]
fn changing_ways_keeps_the_frames_of_directions_it_had() {
    let mut clip = Clip::new("Walk", frames("k", 2));
    clip.set_ways(Ways::Eight);
    assert_eq!(clip.directions.len(), 8);
    // Until it has frames of its own, a way shows the nearest that has.
    assert!(clip.directions[1..].iter().all(|d| d.frames.is_empty()));
    assert_eq!(clip.frames(Facing::Up), frames("k", 2).as_slice());
    clip.directions[4].frames = frames("left", 2);
    clip.set_ways(Ways::Four);
    assert_eq!(clip.directions.len(), 4);
    assert_eq!(clip.frames(Facing::Left), frames("left", 2).as_slice());
    clip.set_ways(Ways::One);
    assert_eq!(clip.directions.len(), 1);
    assert_eq!(clip.directions[0].facing, Facing::Right);
}

#[test]
fn free_names_count_up() {
    let clips = sample();
    assert_eq!(clips.free_name("Jump"), "Jump");
    assert_eq!(clips.free_name("Walk"), "Walk2");
}

#[test]
fn damaged_and_doubtful_files_are_refused_saying_why() {
    let cases = [
        ("format = 99", "newer"),
        ("this isn't = [toml", "damaged"),
        (
            "format = 1\n[[clip]]\nname = \"A\"\n[[clip]]\nname = \"A\"",
            "two animations",
        ),
        ("format = 1\n[[clip]]\nname = \"\"", "name"),
        ("format = 1\n[[clip]]\nname = \"A\"\nfps = 0.0", "speed"),
        ("format = 1\n[[clip]]\nname = \"A\"\nfps = nan", "speed"),
        (
            "format = 1\n[[clip]]\nname = \"A\"\n[[clip.event]]\nframe = 1\nname = \" \"",
            "name",
        ),
        ("format = 1\nsurprise = 1", "damaged"),
    ];
    for (text, why) in cases {
        let refused = read(text).unwrap_err();
        assert!(refused.0.contains(why), "{text:?}: {refused}");
    }
    assert!(read(&"#".repeat(MAX_BYTES + 1)).is_err());
    assert_eq!(read("").unwrap(), Clips::new(""));
}

proptest! {
    #[test]
    fn any_text_reads_as_clips_or_says_why(text in ".{0,400}") {
        let _ = read(&text);
    }

    #[test]
    fn a_damaged_real_file_never_crashes(cut in 0usize..2000, junk in ".{0,12}") {
        let text = write(&sample());
        let cut = cut.min(text.len());
        let cut = (0..=cut).rev().find(|n| text.is_char_boundary(*n)).unwrap_or(0);
        let _ = read(&format!("{}{junk}{}", &text[..cut], &text[cut..]));
    }

    #[test]
    fn any_clip_s_frame_is_one_of_its_frames(seconds in -10.0f64..1e6, count in 1usize..50, fps in 0.1f32..120.0, looping: bool) {
        let clip = Clip { fps, looping, ..Clip::new("A", Vec::new()) };
        prop_assert!(clip.frame_at(seconds, count) < count);
    }
}

#[test]
fn a_playing_look_shows_its_clip_s_frame_facing_its_way_in_its_look() {
    let mut clips = Clips::new("hero");
    let mut walk = Clip::new("Walk", vec!["r1".to_string(), "r2".to_string()]);
    walk.fps = 4.0;
    walk.set_ways(Ways::Four);
    walk.directions[1].frames = vec!["d1".to_string(), "d2".to_string()];
    clips.clips.push(walk);
    clips.looks.push(ClipLook {
        name: "Red".to_string(),
        picture: "red".to_string(),
    });
    let mut playing = Playing::new("file", "Walk");
    assert_eq!(clips.shown(&playing, 0.0), Some(("hero", "r1")));
    assert_eq!(clips.shown(&playing, 0.3), Some(("hero", "r2")));
    playing.started = 0.25;
    assert_eq!(
        clips.shown(&playing, 0.3),
        Some(("hero", "r1")),
        "from when it started"
    );
    playing.facing = Facing::Down;
    playing.look = Some("Red".to_string());
    assert_eq!(clips.shown(&playing, 0.3), Some(("red", "d1")));
    playing.look = Some("Blue".to_string());
    assert_eq!(clips.shown(&playing, 0.3), None, "a look that isn't there");
    playing.look = None;
    playing.clip = "Run".to_string();
    assert_eq!(clips.shown(&playing, 0.3), None, "a clip that isn't there");
}

#[test]
fn frames_between_ticks_come_once_and_a_clip_played_once_ends() {
    let mut clip = Clip::new("Walk", vec![]);
    clip.fps = 10.0;
    assert_eq!(clip.frames_between(None, 0.0, 3), vec![0]);
    assert_eq!(clip.frames_between(Some(0.0), 0.05, 3), Vec::<usize>::new());
    assert_eq!(clip.frames_between(Some(0.05), 0.15, 3), vec![1]);
    assert_eq!(
        clip.frames_between(Some(0.15), 1.0, 3),
        vec![2, 0, 1],
        "at most once each"
    );
    clip.looping = false;
    assert_eq!(
        clip.frames_between(Some(0.15), 1.0, 3),
        vec![2],
        "held after the last"
    );
    assert_eq!(clip.frames_between(None, 0.0, 0), Vec::<usize>::new());
    // Three frames at ten a second end at 0.3 s, once.
    assert!(!clip.ends_between(None, 0.25, 3));
    assert!(clip.ends_between(Some(0.25), 0.3, 3));
    assert!(
        clip.ends_between(None, 2.0, 3),
        "ended before it was first asked"
    );
    assert!(!clip.ends_between(Some(0.3), 2.0, 3), "never again");
    assert!(!clip.ends_between(None, 1.0, 0));
    clip.looping = true;
    assert!(
        !clip.ends_between(None, 5.0, 3),
        "a clip that loops never ends"
    );
}

#[test]
fn a_held_frame_shows_for_its_steps_and_comes_once() {
    let mut clip = Clip::new(
        "Swing",
        vec!["a".to_string(), "b".to_string(), "c".to_string()],
    );
    clip.fps = 10.0;
    clip.set_hold(1, 3);
    assert_eq!(clip.holds, [1, 3]);
    assert_eq!(clip.steps(3), 5);
    // a for 0.1 s, b for 0.3 s, c for 0.1 s, then round again.
    let shown: Vec<usize> = (0..6)
        .map(|n| clip.frame_at(n as f64 * 0.1 + 0.01, 3))
        .collect();
    assert_eq!(shown, [0, 1, 1, 1, 2, 0]);
    // b comes once, at its first step.
    assert_eq!(clip.frames_between(None, 0.45, 3), [0, 1, 2]);
    assert_eq!(
        clip.frames_between(Some(0.15), 0.35, 3),
        Vec::<usize>::new()
    );
    // Played once, it ends when the held time is up.
    clip.looping = false;
    assert!(!clip.ends_between(None, 0.45, 3));
    assert!(clip.ends_between(Some(0.45), 0.55, 3));
    // Back to 1: the list shrinks.
    clip.set_hold(1, 1);
    assert!(clip.holds.is_empty());
    // Read and written back, and refused out of range.
    let mut clips = Clips::new("0123456789abcdef");
    clip.set_hold(2, 4);
    clips.clips.push(clip);
    let text = write(&clips);
    assert_eq!(read(&text).unwrap(), clips);
    let wrong = text.replace("holds = [1, 1, 4]", "holds = [1, 99]");
    assert!(read(&wrong).is_err(), "{text}");
}

#[test]
fn mirroring_shows_right_s_frames_facing_left_and_is_off_at_first() {
    let mut clip = Clip::new("Walk", Vec::new());
    clip.add_frames(
        Ways::Eight,
        vec![
            (Facing::Right, frames("right", 2)),
            (Facing::DownRight, frames("slant", 2)),
            (Facing::Left, frames("left", 2)),
        ],
        true,
    );
    assert_eq!(clip.frames(Facing::Left), frames("left", 2).as_slice());
    assert!(!clip.mirrors && !clip.flips(Facing::Left));
    clip.mirrors = true;
    assert_eq!(clip.frames(Facing::Left), frames("right", 2).as_slice());
    assert_eq!(clip.frames(Facing::DownLeft), frames("slant", 2).as_slice());
    assert!(clip.flips(Facing::Left) && !clip.flips(Facing::Right));
    // Its own frames for left are kept for when it's turned off.
    clip.mirrors = false;
    assert_eq!(clip.frames(Facing::Left), frames("left", 2).as_slice());
}

#[test]
fn frames_are_added_after_those_there_or_in_their_place() {
    let mut clip = Clip::new("Walk", frames("k", 1));
    clip.set_hold(0, 3);
    let more = vec![
        (Facing::Right, frames("r", 1)),
        (Facing::Up, frames("u", 1)),
    ];
    clip.add_frames(Ways::Four, more.clone(), false);
    assert_eq!(clip.own_frames(Facing::Right).len(), 2);
    assert_eq!(clip.own_frames(Facing::Up), frames("u", 1).as_slice());
    assert!(clip.own_frames(Facing::Down).is_empty());
    clip.add_frames(Ways::Four, more, true);
    assert_eq!(clip.own_frames(Facing::Right), frames("r", 1).as_slice());
    assert!(clip.holds.is_empty());
    // Fewer ways added to never takes any away.
    clip.add_frames(Ways::One, vec![(Facing::Right, frames("x", 1))], false);
    assert_eq!(clip.ways, Ways::Four);
}
