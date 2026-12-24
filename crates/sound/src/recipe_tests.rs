use crate::recipe::{self, Made, MadeKind, Picks, Recipe, Recording};
use crate::{Chooser, Samples, clean_join, equal_gains, heard};
use kira::Frame;
use proptest::prelude::*;

/// A sound of `n` recordings, each play the same but for which.
fn sound(n: usize) -> Recipe {
    Recipe {
        pitch_off: 0.0,
        volume_off: 0.0,
        recordings: (0..n).map(|n| Recording::new(format!("k{n}"))).collect(),
        ..Recipe::default()
    }
}

fn tone(frames: usize, loud: f32) -> Vec<Frame> {
    (0..frames)
        .map(|n| Frame::from_mono((n as f32 * 0.2).sin() * loud))
        .collect()
}

#[test]
fn a_sound_is_read_as_it_was_written() {
    let mut one = sound(3);
    one.recordings[1].part = Some([0.1, 0.4]);
    one.recordings[2].on = false;
    one.marks = Some([1.0, 2.5]);
    assert_eq!(recipe::read(&recipe::write(&one)).unwrap(), one);
    one.made = Some(Made::another(MadeKind::Bang, 9));
    assert_eq!(recipe::read(&recipe::write(&one)).unwrap(), one);
    assert_eq!(recipe::read("").unwrap(), Recipe::default());
    assert!(recipe::read("format = 99").unwrap_err().contains("newer"));
    assert!(recipe::read("volume = \"loud\"").is_err());
}

#[test]
fn every_recording_plays_before_one_comes_again_and_none_twice_running() {
    let recipe = sound(5);
    let mut chooser = Chooser::new(7);
    let mut last = usize::MAX;
    for round in 0..50 {
        let mut seen = [false; 5];
        for _ in 0..5 {
            let n = chooser.next(&recipe, f64::from(round)).unwrap().recording;
            assert_ne!(n, last);
            assert!(!seen[n], "each once a round");
            seen[n] = true;
            last = n;
        }
    }
    assert!(chooser.next(&sound(0), 0.0).is_none());
}

#[test]
fn in_order_they_go_round_past_one_switched_off() {
    let mut recipe = sound(3);
    recipe.picks = Picks::Order;
    recipe.recordings[1].on = false;
    let mut chooser = Chooser::new(1);
    let order: Vec<usize> = (0..4)
        .map(|_| chooser.next(&recipe, 0.0).unwrap().recording)
        .collect();
    assert_eq!(order, [0, 2, 0, 2]);
}

#[test]
fn coins_close_together_climb_and_start_over_after_a_rest() {
    let mut recipe = sound(1);
    recipe.climbs = true;
    let mut chooser = Chooser::new(1);
    let first = chooser.next(&recipe, 0.0).unwrap().rate;
    let second = chooser.next(&recipe, 0.3).unwrap().rate;
    assert!(second > first);
    for n in 0..20 {
        chooser.next(&recipe, 0.4 + f64::from(n) * 0.1);
    }
    let top = chooser.next(&recipe, 2.5).unwrap().rate;
    assert!((top - 2.0).abs() < 1e-9, "an octave up at most");
    assert_eq!(chooser.next(&recipe, 9.0).unwrap().rate, first);
}

#[test]
fn one_straight_after_another_is_too_soon() {
    let recipe = sound(1);
    let mut chooser = Chooser::new(1);
    assert!(!chooser.too_soon(&recipe, 0.0));
    chooser.next(&recipe, 0.0);
    assert!(chooser.too_soon(&recipe, 0.01));
    assert!(!chooser.too_soon(&recipe, 0.06));
}

#[test]
fn every_made_sound_is_heard_and_the_same_each_time() {
    for kind in MadeKind::ALL {
        let made = Made::another(kind, 3);
        let (one, two) = (made.sound(), made.sound());
        let (Samples::Memory(a), Samples::Memory(b)) = (&one.samples, &two.samples) else {
            panic!("a made sound is in memory");
        };
        assert_eq!(a, b, "{kind:?}");
        assert!(heard(a, one.info.sample_rate).is_some(), "{kind:?}");
        assert!(a.iter().all(|f| f.left.abs() <= 1.0));
    }
}

#[test]
fn silence_is_trimmed_from_both_ends() {
    let mut frames = vec![Frame::ZERO; 8_000];
    frames.extend(tone(8_000, 0.5));
    frames.extend(vec![Frame::ZERO; 8_000]);
    let [from, to] = heard(&frames, 8_000).unwrap();
    assert!((from - 0.997).abs() < 0.005, "{from}");
    assert!((to - 2.03).abs() < 0.005, "{to}");
    assert_eq!(heard(&frames[..100], 8_000), None);
}

#[test]
fn quiet_and_loud_recordings_come_out_equally_loud() {
    let (loud, quiet) = (tone(8_000, 0.8), tone(8_000, 0.2));
    let gains = equal_gains(&[(&loud, 8_000), (&quiet, 8_000), (&[], 8_000)]);
    // The quiet one can only be made twice as loud.
    assert!(
        gains[0] < 1.0 && gains[1] == 2.0 && gains[2] == 1.0,
        "{gains:?}"
    );
    let gains = equal_gains(&[(&loud, 8_000), (&tone(8_000, 0.5), 8_000)]);
    assert!((gains[0] * 0.8 - gains[1] * 0.5).abs() < 0.01, "{gains:?}");
}

#[test]
fn a_join_is_found_where_the_music_matches() {
    let music = tone(4_000, 0.5);
    let start = &music[1_000..1_200];
    // The same wave comes round every 2π / 0.2 frames.
    let moved = clean_join(start, &music[2_000..2_400]);
    let apart = (2_000 + moved - 1_000) as f32 * 0.2 / std::f32::consts::TAU;
    assert!((apart - apart.round()).abs() < 0.03, "{apart}");
    assert_eq!(clean_join(&[], &music), 0);
}

proptest! {
    #[test]
    fn a_damaged_sounds_file_never_crashes(text in "\\PC{0,200}") {
        let _ = recipe::read(&text);
    }

    #[test]
    fn whatever_numbers_a_file_has_it_plays_within_what_s_allowed(
        volume in any::<f32>(), off in any::<f32>(), gap in any::<f32>(), pitch in any::<f32>(),
    ) {
        let mut one = sound(2);
        one.volume = volume;
        one.pitch_off = off;
        one.gap = gap;
        one.made = Some(Made { pitch, ..Made::default() });
        one.tidy();
        let choice = Chooser::new(1).next(&one, 0.0).unwrap();
        prop_assert!((0.0..=2.0).contains(&choice.volume));
        prop_assert!((0.4..=1.6).contains(&choice.rate));
        prop_assert!(one.made.unwrap().sound().info.frames > 0);
    }
}
