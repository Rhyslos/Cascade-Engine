//! What can be told from a sound's samples: where it's heard, how loud it
//! is beside others, and where music can go round without a click.

use kira::Frame;

/// Under this, a sample is silence.
const SILENCE: f32 = 0.01;
/// Left before the first sound and after the last, in seconds, so nothing's
/// start or tail is cut.
const LEFT: (f64, f64) = (0.003, 0.03);
/// The stretch loudness is measured over, in seconds.
const STRETCH: f64 = 0.05;

/// The part of `frames` that's heard, in seconds at `rate` a second, with a
/// little left either side: none when it's silence all through.
pub fn heard(frames: &[Frame], rate: u32) -> Option<[f64; 2]> {
    let loud = |f: &Frame| f.left.abs() > SILENCE || f.right.abs() > SILENCE;
    let first = frames.iter().position(loud)?;
    let last = frames.iter().rposition(loud)?;
    let rate = f64::from(rate.max(1));
    Some([
        (first as f64 / rate - LEFT.0).max(0.0),
        ((last + 1) as f64 / rate + LEFT.1).min(frames.len() as f64 / rate),
    ])
}

/// How loud `frames` sound, by their loudest moment, and their highest
/// sample.
fn loudness(frames: &[Frame], rate: u32) -> (f32, f32) {
    let stretch = ((f64::from(rate) * STRETCH) as usize).max(1);
    let mut loudest = 0.0_f32;
    let mut peak = 0.0_f32;
    for part in frames.chunks(stretch) {
        let mut sum = 0.0;
        for f in part {
            sum += (f.left * f.left + f.right * f.right) * 0.5;
            peak = peak.max(f.left.abs()).max(f.right.abs());
        }
        loudest = loudest.max((sum / stretch as f32).sqrt());
    }
    (loudest, peak)
}

/// How loud to play each of these recordings (its samples and their rate)
/// so they sound equally loud: near their average, and never so loud that
/// one of them crackles. Silence stays as it is.
pub fn equal_gains(recordings: &[(&[Frame], u32)]) -> Vec<f32> {
    let measured: Vec<(f32, f32)> = recordings
        .iter()
        .map(|(frames, rate)| loudness(frames, *rate))
        .collect();
    let heard: Vec<(f32, f32)> = measured
        .iter()
        .copied()
        .filter(|(loud, peak)| *loud > 0.0 && *peak > 0.0)
        .collect();
    if heard.is_empty() {
        return vec![1.0; recordings.len()];
    }
    let average = heard.iter().map(|(loud, _)| loud).sum::<f32>() / heard.len() as f32;
    // How loud each could go before its highest sample is cut.
    let room = heard
        .iter()
        .map(|(loud, peak)| loud / peak)
        .fold(f32::MAX, f32::min);
    let goal = average.min(room);
    measured
        .iter()
        .map(|(loud, _)| {
            if *loud > 0.0 {
                (goal / loud).clamp(0.05, crate::game::LOUDEST)
            } else {
                1.0
            }
        })
        .collect()
}

/// How far to move where a part of music ends, in frames, so going back to
/// its start is smooth: the place in `end` that sounds most like `start`.
/// `start` is the music just round where the part begins, `end` round where
/// it ends, longer by as far as the end may move.
pub fn clean_join(start: &[Frame], end: &[Frame]) -> usize {
    let mono = |f: &Frame| f.left + f.right;
    let start: Vec<f32> = start.iter().map(mono).collect();
    let end: Vec<f32> = end.iter().map(mono).collect();
    if start.is_empty() || end.len() <= start.len() {
        return 0;
    }
    // The least difference, the middle weighing most: it's where the join is.
    let half = (start.len() as f32 / 2.0).max(1.0);
    let weight: Vec<f32> = (0..start.len())
        .map(|n| 1.05 - ((n as f32 - half) / half).abs())
        .collect();
    let mut best = (f32::MAX, 0);
    for at in 0..=end.len() - start.len() {
        let mut apart = 0.0;
        for ((a, b), w) in start.iter().zip(&end[at..]).zip(&weight) {
            apart += (a - b) * (a - b) * w;
            if apart >= best.0 {
                break;
            }
        }
        if apart < best.0 {
            best = (apart, at);
        }
    }
    best.1
}
