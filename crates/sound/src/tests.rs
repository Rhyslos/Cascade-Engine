//! Tests for reading sound files, their overviews and the device.

use crate::overview::Overview;
use crate::read::measure_file;
use crate::read::{MAX_FILE_BYTES, MAX_IN_MEMORY_SECONDS, MAX_SAMPLE_RATE, MIN_SAMPLE_RATE};
use crate::{Clip, Format, ReadError, Samples, SoundDevice, read_bytes, read_file};
use kira::Frame;
use proptest::prelude::*;
use std::io::Cursor;
use std::path::PathBuf;

/// A WAV file made in memory with hound: `channels` channels at `rate`,
/// holding `samples` (interleaved), as `bits`-bit whole numbers.
fn wav_int(rate: u32, channels: u16, bits: u16, samples: &[i32]) -> Vec<u8> {
    let spec = hound::WavSpec {
        channels,
        sample_rate: rate,
        bits_per_sample: bits,
        sample_format: hound::SampleFormat::Int,
    };
    let mut out = Cursor::new(Vec::new());
    let mut w = hound::WavWriter::new(&mut out, spec).unwrap();
    for &s in samples {
        match bits {
            8 => w.write_sample(s as i8).unwrap(),
            16 => w.write_sample(s as i16).unwrap(),
            _ => w.write_sample(s).unwrap(),
        }
    }
    w.finalize().unwrap();
    out.into_inner()
}

/// A 32-bit floating-point WAV file.
fn wav_float(rate: u32, channels: u16, samples: &[f32]) -> Vec<u8> {
    let spec = hound::WavSpec {
        channels,
        sample_rate: rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut out = Cursor::new(Vec::new());
    let mut w = hound::WavWriter::new(&mut out, spec).unwrap();
    for &s in samples {
        w.write_sample(s).unwrap();
    }
    w.finalize().unwrap();
    out.into_inner()
}

fn memory(clip: &Clip) -> &[Frame] {
    match &clip.samples {
        Samples::Memory(frames) => frames,
        Samples::Streamed(_) => panic!("expected the clip in memory"),
    }
}

pub(crate) fn data(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(name)
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

// --- WAV ------------------------------------------------------------

#[test]
fn a_mono_16_bit_wav_plays_on_both_sides() {
    let clip = read_bytes(&wav_int(44_100, 1, 16, &[0, 16_384, -32_768])).unwrap();
    assert_eq!(clip.info.format, Format::Wav);
    assert_eq!(clip.info.sample_rate, 44_100);
    assert_eq!(clip.info.channels, 1);
    assert_eq!(clip.info.frames, 3);
    let f = memory(&clip);
    assert!(close(f[1].left, 0.5) && close(f[1].right, 0.5));
    assert!(close(f[2].left, -1.0));
}

#[test]
fn a_stereo_wav_keeps_its_sides() {
    let clip = read_bytes(&wav_int(48_000, 2, 16, &[16_384, -16_384, 0, 8_192])).unwrap();
    let f = memory(&clip);
    assert_eq!(f.len(), 2);
    assert!(close(f[0].left, 0.5) && close(f[0].right, -0.5));
    assert!(close(f[1].left, 0.0) && close(f[1].right, 0.25));
}

#[test]
fn every_whole_number_size_reads_to_the_same_level() {
    for (bits, half) in [(8, 64), (16, 16_384), (24, 4_194_304), (32, 1_073_741_824)] {
        let clip = read_bytes(&wav_int(22_050, 1, bits, &[half])).unwrap();
        assert!(close(memory(&clip)[0].left, 0.5), "{bits}-bit");
    }
}

#[test]
fn floating_point_wav_is_read_and_cleaned() {
    let clip = read_bytes(&wav_float(
        48_000,
        1,
        &[0.25, f32::NAN, f32::INFINITY, 3.0, -7.0],
    ))
    .unwrap();
    let left: Vec<f32> = memory(&clip).iter().map(|f| f.left).collect();
    assert_eq!(left, [0.25, 0.0, 0.0, 1.0, -1.0]);
}

#[test]
fn the_edges_of_what_is_read() {
    // One sample, the lowest and highest rates.
    assert_eq!(
        read_bytes(&wav_int(MIN_SAMPLE_RATE, 1, 16, &[1]))
            .unwrap()
            .info
            .frames,
        1
    );
    assert_eq!(
        read_bytes(&wav_int(MAX_SAMPLE_RATE, 2, 16, &[1, 2]))
            .unwrap()
            .info
            .frames,
        1
    );
    // Silence is still a sound.
    let silence = read_bytes(&wav_int(8_000, 1, 16, &[0; 100])).unwrap();
    assert!(memory(&silence).iter().all(|f| f.left == 0.0));
}

#[test]
fn rates_outside_the_range_are_refused() {
    for rate in [MIN_SAMPLE_RATE - 1, MAX_SAMPLE_RATE + 1, 1] {
        assert_eq!(
            read_bytes(&wav_int(rate, 1, 16, &[1])).unwrap_err(),
            ReadError::SampleRate(rate)
        );
    }
}

#[test]
fn too_many_channels_are_refused_and_up_to_eight_mix_down() {
    let eight = read_bytes(&wav_int(8_000, 8, 16, &[16_384; 8])).unwrap();
    let f = memory(&eight)[0];
    assert!(close(f.left, 0.5) && close(f.right, 0.5));
    let nine = read_bytes(&wav_int(8_000, 9, 16, &[0; 9]));
    assert_eq!(nine.unwrap_err(), ReadError::Channels(9));
}

#[test]
fn a_wav_with_no_samples_is_empty() {
    assert_eq!(
        read_bytes(&wav_int(8_000, 1, 16, &[])).unwrap_err(),
        ReadError::Empty
    );
}

#[test]
fn a_cut_off_wav_keeps_its_whole_frames() {
    let mut bytes = wav_int(8_000, 2, 16, &[100, 200, 300, 400, 500, 600]);
    bytes.truncate(bytes.len() - 3); // the last frame is now incomplete
    let clip = read_bytes(&bytes).unwrap();
    assert_eq!(clip.info.frames, 2);
}

#[test]
fn files_that_arent_sound_are_refused() {
    assert_eq!(read_bytes(b"").unwrap_err(), ReadError::NotSound);
    assert_eq!(
        read_bytes(b"hello, this is text").unwrap_err(),
        ReadError::NotSound
    );
    assert_eq!(
        read_bytes(b"\x89PNG\r\n\x1a\n........").unwrap_err(),
        ReadError::NotSound
    );
    // Looks like WAV, isn't.
    let fake = read_bytes(b"RIFF\x04\x00\x00\x00WAVEjunkjunkjunk");
    assert!(
        matches!(fake.unwrap_err(), ReadError::Damaged(_)),
        "damaged header"
    );
    // Looks like Ogg, isn't.
    let fake = read_bytes(b"OggS\x00\x02\x00\x00\x00\x00\x00\x00\x00\x00junk");
    assert!(matches!(fake.unwrap_err(), ReadError::Damaged(_)));
}

#[test]
fn errors_say_what_happened_in_plain_words() {
    for e in [
        ReadError::NotSound,
        ReadError::TooBig(300 << 20),
        ReadError::SampleRate(4),
        ReadError::Channels(0),
        ReadError::Channels(12),
        ReadError::Encoding("12-bit whole numbers".into()),
        ReadError::Damaged("why".into()),
        ReadError::Empty,
        ReadError::TooLong,
        ReadError::Io("gone".into()),
    ] {
        let text = e.to_string();
        assert!(!text.is_empty() && !text.contains("Error"), "{text}");
    }
}

// --- Long sounds ----------------------------------------------------

/// A WAV a little longer than what's held in memory, at the lowest rate.
fn too_long_wav() -> Vec<u8> {
    let frames = (MAX_IN_MEMORY_SECONDS * u64::from(MIN_SAMPLE_RATE) + 10) as usize;
    let samples: Vec<i32> = (0..frames).map(|i| (i % 100) as i32 * 300).collect();
    wav_int(MIN_SAMPLE_RATE, 1, 16, &samples)
}

#[test]
fn a_sound_too_long_for_memory_is_refused_from_bytes_and_streamed_from_a_file() {
    let bytes = too_long_wav();
    assert_eq!(read_bytes(&bytes).unwrap_err(), ReadError::TooLong);

    let dir = test_dir("long");
    let path = dir.join("long.wav");
    std::fs::write(&path, &bytes).unwrap();
    let clip = read_file(&path).unwrap();
    assert!(clip.is_streamed());
    assert_eq!(
        clip.info.frames,
        MAX_IN_MEMORY_SECONDS * u64::from(MIN_SAMPLE_RATE) + 10
    );
    assert_eq!(clip.held(), 0, "nothing of it is held");
    assert!(clip.info.seconds() > MAX_IN_MEMORY_SECONDS as f64);
}

#[test]
fn a_file_bigger_than_the_limit_is_refused_before_reading() {
    let dir = test_dir("big");
    let path = dir.join("big.wav");
    let file = std::fs::File::create(&path).unwrap();
    file.set_len(MAX_FILE_BYTES + 1).unwrap(); // sparse: nothing is written
    assert_eq!(
        read_file(&path).unwrap_err(),
        ReadError::TooBig(MAX_FILE_BYTES + 1)
    );
}

/// A project can hold a folder, or a link to a device or a pipe, named
/// like a sound. A device never ends and a pipe nobody writes to never
/// opens, so each is refused at once, before it's opened, by everything
/// that opens a sound file. (If this test hangs, that check has gone.)
#[test]
fn only_an_ordinary_file_is_opened_as_a_sound() {
    let dir = test_dir("special");
    let (info, _) = measure_file(&data("tone_mono_44k.ogg")).unwrap();
    let folder = dir.join("folder.wav");
    std::fs::create_dir(&folder).unwrap();
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut odd = vec![folder];
    // Windows has no devices or pipes in a project's folder: Unix only.
    #[cfg(unix)]
    {
        let device = dir.join("zero.wav");
        std::os::unix::fs::symlink("/dev/zero", &device).unwrap();
        let pipe = dir.join("pipe.ogg");
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        assert!(made.unwrap().success(), "mkfifo");
        odd.extend([device, pipe]);
    }
    let refused = ReadError::Io("it isn't an ordinary file".into());
    for path in &odd {
        assert_eq!(read_file(path).unwrap_err(), refused, "{path:?}");
        assert_eq!(measure_file(path).unwrap_err(), refused, "{path:?}");
        let stream = crate::device::FileStream::open(path, info);
        assert_eq!(stream.err(), Some(refused.clone()), "{path:?}");
    }
    assert_eq!(
        refused.to_string(),
        "couldn't read it: it isn't an ordinary file"
    );
    // An ordinary file beside them still reads, and plays from its file.
    let good = dir.join("tone.ogg");
    std::fs::copy(data("tone_mono_44k.ogg"), &good).unwrap();
    assert_eq!(read_file(&good).unwrap().info, info);
    assert!(crate::device::FileStream::open(&good, info).is_ok());
}

/// A sound that's played from its file is opened again each time it
/// starts: one that has grown past the limit since it was measured is
/// refused then too.
#[test]
fn a_streamed_sound_grown_past_the_limit_is_refused_when_it_plays() {
    let dir = test_dir("grown");
    let path = dir.join("tone.ogg");
    std::fs::copy(data("tone_mono_44k.ogg"), &path).unwrap();
    let (info, _) = measure_file(&path).unwrap();
    assert!(crate::device::FileStream::open(&path, info).is_ok());
    let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.set_len(MAX_FILE_BYTES + 1).unwrap(); // sparse: nothing is written
    let stream = crate::device::FileStream::open(&path, info);
    assert_eq!(stream.err(), Some(ReadError::TooBig(MAX_FILE_BYTES + 1)));
}

#[test]
fn a_missing_file_is_an_error_not_a_crash() {
    assert!(matches!(
        read_file(&data("not-here.ogg")).unwrap_err(),
        ReadError::Io(_)
    ));
}

// --- Ogg Vorbis -----------------------------------------------------

#[test]
fn ogg_files_read_with_their_rates_and_lengths() {
    for (name, rate, channels, seconds) in [
        ("tone_mono_44k.ogg", 44_100, 1, 0.5),
        ("tone_stereo_48k.ogg", 48_000, 2, 0.75),
        ("silence_22k.ogg", 22_050, 1, 0.2),
    ] {
        let clip = read_file(&data(name)).unwrap();
        assert_eq!(clip.info.format, Format::Ogg, "{name}");
        assert_eq!(clip.info.sample_rate, rate, "{name}");
        assert_eq!(clip.info.channels, channels, "{name}");
        assert!(
            (clip.info.seconds() - seconds).abs() < 0.03,
            "{name}: {}",
            clip.info.seconds()
        );
        assert!(!clip.is_streamed());
    }
}

#[test]
fn an_ogg_tone_has_sound_in_it_and_silence_has_none() {
    let tone = read_file(&data("tone_mono_44k.ogg")).unwrap();
    let loudest = memory(&tone)
        .iter()
        .map(|f| f.left.abs())
        .fold(0.0, f32::max);
    assert!(loudest > 0.1, "{loudest}");
    let silence = read_file(&data("silence_22k.ogg")).unwrap();
    let loudest = memory(&silence)
        .iter()
        .map(|f| f.left.abs())
        .fold(0.0, f32::max);
    assert!(loudest < 0.01, "{loudest}");
}

#[test]
fn six_channel_ogg_is_mixed_down_to_one() {
    let clip = read_file(&data("tone_six_channels.ogg")).unwrap();
    assert_eq!(clip.info.channels, 6);
    assert!(memory(&clip).iter().all(|f| f.left == f.right));
}

#[test]
fn a_cut_off_ogg_is_an_error_or_shorter_never_a_crash() {
    let bytes = std::fs::read(data("tone_stereo_48k.ogg")).unwrap();
    for cut in [10, 60, 200, bytes.len() / 2, bytes.len() - 1] {
        if let Ok(clip) = read_bytes(&bytes[..cut]) {
            assert!(clip.info.seconds() <= 0.76);
        }
    }
}

/// Found by fuzzing: an Ogg file whose comment header claims billions of
/// comments made `lewton` ask for hundreds of gigabytes before reading
/// one. It's refused as damaged now, before `lewton` sees it.
#[test]
fn an_ogg_claiming_billions_of_comments_is_refused() {
    let bytes = std::fs::read(data("huge_comment_count.ogg")).unwrap();
    let err = read_bytes(&bytes).unwrap_err();
    assert!(matches!(err, ReadError::Damaged(_)), "{err}");
    // The file as the fuzzer left it is refused sooner, for its checksums
    // and stray bytes, which a fuzzing build doesn't look at. So the header
    // check is shown the comment header itself: the first packet of the
    // file's second page.
    let err = crate::vorbis_check::comments(&bytes[98..162]).unwrap_err();
    assert!(
        err.to_string().contains("more comments than it holds"),
        "{err}"
    );
}

#[test]
fn a_chained_ogg_is_refused_before_lewton_reads_its_second_stream() {
    // Regression (the Phase 7 review): a good sound followed by a hostile
    // one passed the header check, and lewton then asked for far more
    // memory than there is when it met the second stream.
    let bytes = std::fs::read(data("chained_huge_codebook.ogg")).unwrap();
    let err = read_bytes(&bytes).unwrap_err();
    assert!(err.to_string().contains("more than one sound"), "{err}");
    // Each half on its own is as before: the good one reads.
    let good = std::fs::read(data("tone_mono_44k.ogg")).unwrap();
    assert!(read_bytes(&good).is_ok());
    let mut twice = good.clone();
    twice.extend_from_slice(&good);
    assert!(
        read_bytes(&twice).is_err(),
        "the same stream twice is two streams"
    );
}

/// The weekly fuzzer's crash (issue #156), rebuilt: one stray byte between
/// a good sound and a second stream hid that stream from the header check,
/// which stopped at the byte, while the Ogg reader searched past it.
/// `lewton` then read the second stream's setup header, whose codebook
/// with no dimensions made it ask for room for 4,294,967,295 lookup values
/// (17,179,869,180 bytes) before reading one.
#[test]
fn a_second_stream_hidden_behind_a_stray_byte_is_refused() {
    let bytes = std::fs::read(data("chained_after_stray_byte.ogg")).unwrap();
    // The check first: without it, reading this file ends the program.
    let err = crate::vorbis_check::check(&mut std::io::Cursor::new(&bytes), |_| {}).unwrap_err();
    assert!(err.to_string().contains("stray bytes"), "{err}");
    assert_eq!(read_bytes(&bytes).unwrap_err(), err);
}

/// The second stream of `chained_after_stray_byte.ogg`, with its checksums.
fn hostile_stream() -> Vec<u8> {
    let bytes = std::fs::read(data("chained_after_stray_byte.ogg")).unwrap();
    let good = std::fs::read(data("tone_mono_44k.ogg")).unwrap();
    bytes[good.len() + 1..].to_vec()
}

/// Whether the header check refuses `bytes`. If it passes them, every
/// packet the Ogg reader finds in them must be of one stream, as `lewton`
/// reads the headers of any other it meets, unchecked.
fn refused_or_one_stream(bytes: &[u8]) -> bool {
    if crate::vorbis_check::check(&mut std::io::Cursor::new(bytes), |_| {}).is_err() {
        assert!(read_bytes(bytes).is_err());
        return true;
    }
    let mut packets = ogg::PacketReader::new(std::io::Cursor::new(bytes));
    let mut serials = std::iter::from_fn(|| packets.read_packet().ok().flatten())
        .map(|packet| packet.stream_serial());
    let first = serials.next();
    assert!(serials.all(|serial| Some(serial) == first));
    false
}

#[test]
fn no_gap_hides_a_second_stream() {
    let good = std::fs::read(data("tone_mono_44k.ogg")).unwrap();
    let hostile = hostile_stream();
    // Up to and past the 150 KB the Ogg reader searches for a page, and
    // gaps that look like the start of a page themselves.
    let lengths = (0..=64).chain([255, 1023, 1024, 1025, 150 << 10, (150 << 10) + 1, 1 << 20]);
    for len in lengths {
        for fill in [&b"\0"[..], b"O", b"Og", b"Ogg", b"OggS", b"\xFF"] {
            let gap = fill.iter().copied().cycle().take(len);
            let bytes: Vec<u8> = good
                .iter()
                .copied()
                .chain(gap)
                .chain(hostile.iter().copied())
                .collect();
            assert!(refused_or_one_stream(&bytes), "a gap of {len} {fill:?}");
        }
    }
}

#[test]
fn no_changed_page_header_hides_a_second_stream() {
    // A page whose first bytes changed isn't a page to the Ogg reader,
    // which passes over it to the next: the last page of the good sound
    // lost that way left the second stream next in line.
    let mut chained = std::fs::read(data("tone_mono_44k.ogg")).unwrap();
    chained.extend(hostile_stream());
    // Each page's header and its table of sizes.
    let pages = [0..28, 58..98, 3168..3218, 4139..4167, 4197..4226];
    for at in pages.into_iter().flatten() {
        for value in [0, 1, 2, b'O', b'S', 0xFF, chained[at] ^ 1, chained[at] ^ 2] {
            let mut bytes = chained.clone();
            bytes[at] = value;
            refused_or_one_stream(&bytes);
            // Whatever it is now, reading it comes back.
            let _ = read_bytes(&bytes);
        }
    }
    let mut bytes = chained.clone();
    bytes[3168] = b'o';
    let err = read_bytes(&bytes).unwrap_err();
    assert!(err.to_string().contains("stray bytes"), "{err}");
}

#[test]
fn stray_bytes_in_a_good_ogg_are_damage() {
    let good = std::fs::read(data("tone_mono_44k.ogg")).unwrap();
    // Between pages, however few: the same answer as after the last page.
    for (at, len) in [
        (58, 1),
        (3168, 1),
        (3168, 40),
        (good.len(), 27),
        (good.len(), 100),
    ] {
        let mut bytes = good.clone();
        bytes.splice(at..at, std::iter::repeat_n(0, len));
        let err = read_bytes(&bytes).map(|clip| clip.info).unwrap_err();
        assert!(
            err.to_string().contains("stray bytes"),
            "{len} at {at}: {err}"
        );
    }
    // Too few after the last page to be one: the Ogg reader refuses them.
    let mut bytes = good.clone();
    bytes.extend([0; 26]);
    assert!(matches!(read_bytes(&bytes), Err(ReadError::Damaged(_))));
}

/// Found by fuzzing too: a codebook claiming more lookup values than
/// there's memory for.
#[test]
fn an_ogg_with_a_huge_codebook_is_refused() {
    let bytes = std::fs::read(data("huge_codebook.ogg")).unwrap();
    let err = read_bytes(&bytes).unwrap_err();
    assert!(matches!(err, ReadError::Damaged(_)), "{err}");
    // As above: the setup header itself, the second packet of the file's
    // second page.
    let err = crate::vorbis_check::setup(&bytes[164..3648]).unwrap_err();
    assert!(err.to_string().contains("its setup is cut off"), "{err}");
}

#[test]
fn the_ogg_test_files_pass_the_header_check() {
    for name in [
        "tone_mono_44k.ogg",
        "tone_stereo_48k.ogg",
        "tone_six_channels.ogg",
        "silence_22k.ogg",
    ] {
        let mut file = std::io::Cursor::new(std::fs::read(data(name)).unwrap());
        crate::vorbis_check::check(&mut file, |_| {}).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}

// --- Overviews ------------------------------------------------------

#[test]
fn an_overview_counts_every_frame_and_finds_the_peaks() {
    let mut o = Overview::new();
    let frames: Vec<Frame> = (0..10_000)
        .map(|i| Frame::from_mono(if i == 7_000 { 0.9 } else { 0.0 }))
        .collect();
    o.add(&frames);
    assert_eq!(o.frames(), 10_000);
    let cols = o.columns(10);
    assert_eq!(cols.len(), 10);
    let peak = cols.iter().position(|&(_, hi)| hi > 0.8).unwrap();
    assert_eq!(peak, 7);
}

#[test]
fn an_empty_overview_draws_nothing() {
    assert!(Overview::new().columns(32).is_empty());
    let mut o = Overview::new();
    o.add(&[Frame::from_mono(0.5)]);
    assert!(o.columns(0).is_empty());
    assert_eq!(o.columns(4).len(), 4);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// However long the sound, the overview stays small, counts every
    /// frame, and its loudest column holds the loudest sample.
    #[test]
    fn overviews_stay_small_and_true(len in 1_usize..400_000, spike in 0.0_f64..1.0, height in 0.1_f32..1.0) {
        let at = ((len as f64) * spike) as usize % len;
        let frames: Vec<Frame> = (0..len).map(|i| Frame::from_mono(if i == at { height } else { 0.0 })).collect();
        let mut o = Overview::new();
        for chunk in frames.chunks(4096) {
            o.add(chunk);
        }
        prop_assert_eq!(o.frames(), len as u64);
        prop_assert!(o.columns(100_000).len() <= 100_000);
        let top = o.columns(64).iter().map(|&(_, hi)| hi).fold(f32::MIN, f32::max);
        prop_assert!((top - height).abs() < 1e-6);
    }

    /// Damaged files never crash the reader.
    #[test]
    fn damaged_wav_files_never_crash(flips in prop::collection::vec((0_usize..200, any::<u8>()), 0..12), cut in 0_usize..200) {
        let mut bytes = wav_int(44_100, 2, 16, &(0..60).collect::<Vec<i32>>());
        for (at, value) in flips {
            if at < bytes.len() {
                bytes[at] = value;
            }
        }
        bytes.truncate(cut.min(bytes.len()));
        let _ = read_bytes(&bytes);
    }

    #[test]
    fn damaged_ogg_files_never_crash(flips in prop::collection::vec((0_usize..6000, any::<u8>()), 1..8)) {
        let mut bytes = std::fs::read(data("tone_stereo_48k.ogg")).unwrap();
        for (at, value) in flips {
            let at = at % bytes.len();
            bytes[at] = value;
        }
        let _ = read_bytes(&bytes);
    }
}

// --- The device -----------------------------------------------------

#[test]
fn the_test_device_previews_and_stops() {
    let mut device = SoundDevice::for_tests();
    assert!(!device.is_silent());
    let clip = read_bytes(&wav_int(48_000, 1, 16, &[1_000; 4_800])).unwrap();
    device.preview(&clip).unwrap();
    assert!(device.previewing());
    assert!(device.preview_position().is_some());
    // A second preview replaces the first.
    device.preview(&clip).unwrap();
    assert!(device.previewing());
    device.stop_preview();
    assert!(!device.previewing());
    assert!(device.preview_position().is_none());
}

#[test]
fn a_long_sound_previews_from_its_file() {
    let dir = test_dir("stream");
    let path = dir.join("long.wav");
    std::fs::write(&path, too_long_wav()).unwrap();
    let clip = read_file(&path).unwrap();
    let mut device = SoundDevice::for_tests();
    device.preview(&clip).unwrap();
    assert!(device.previewing());
}

#[test]
fn measuring_matches_reading_and_the_measure_plays_streamed() {
    let dir = test_dir("measure");
    let short = dir.join("short.wav");
    std::fs::write(&short, wav_int(44_100, 2, 16, &[500; 2 * 4_410])).unwrap();
    let (info, overview) = measure_file(&short).unwrap();
    let clip = read_file(&short).unwrap();
    assert_eq!(info, clip.info);
    assert_eq!(overview, *clip.overview);
    // The Library plays what it measured straight from the file.
    let mut device = SoundDevice::for_tests();
    device.preview(&Clip::streamed(&short, info)).unwrap();
    assert!(device.previewing());

    let long = dir.join("long.wav");
    std::fs::write(&long, too_long_wav()).unwrap();
    let (info, overview) = measure_file(&long).unwrap();
    assert_eq!(info.frames, overview.frames());
    assert!(info.seconds() > MAX_IN_MEMORY_SECONDS as f64);

    std::fs::write(dir.join("bad.wav"), b"RIFF but not really").unwrap();
    assert!(measure_file(&dir.join("bad.wav")).is_err());
    assert!(matches!(
        measure_file(&dir.join("missing.wav")),
        Err(ReadError::Io(_))
    ));
}

#[test]
fn a_silent_device_does_nothing_without_failing() {
    let mut device = SoundDevice::silent();
    assert!(device.is_silent());
    let clip = read_bytes(&wav_int(48_000, 1, 16, &[1; 10])).unwrap();
    device.preview(&clip).unwrap();
    assert!(!device.previewing());
    device.stop_preview();
    assert!(format!("{device:?}").contains("silent"));
}

#[test]
fn the_extension_and_the_contents_name_the_format() {
    assert!(Format::is_sound_file(std::path::Path::new("a/b/Step.WAV")));
    assert!(Format::is_sound_file(std::path::Path::new("music.ogg")));
    assert!(!Format::is_sound_file(std::path::Path::new("music.mp3")));
    assert_eq!(Format::sniff(b"RIFF\0\0\0\0WAVE"), Some(Format::Wav));
    assert_eq!(Format::sniff(b"OggS"), Some(Format::Ogg));
    assert_eq!(Format::sniff(b"RIFF\0\0\0\0AVI "), None);
    assert_eq!(Format::Wav.name(), "WAV");
}

/// A new, empty folder for one test, removed when it's dropped.
pub(crate) struct TempFolder(PathBuf);

impl std::ops::Deref for TempFolder {
    type Target = std::path::Path;
    fn deref(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn test_dir(name: &str) -> TempFolder {
    let path = std::env::temp_dir().join(format!("cas-sound-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    TempFolder(path)
}

// --- The game's sounds ----------------------------------------------

mod game_sounds {
    use super::*;
    use crate::game::{How, LOUDEST, LeftOut, MAX_PLAYING, Volumes, decibels, placed};

    fn tone() -> Clip {
        read_file(&data("tone_mono_44k.ogg")).unwrap()
    }

    #[test]
    fn volumes_become_decibels_and_nonsense_is_as_the_file_is() {
        assert_eq!(decibels(1.0), kira::Decibels::IDENTITY);
        assert_eq!(decibels(0.0), kira::Decibels::SILENCE);
        assert!((decibels(0.5).0 + 6.02).abs() < 0.01);
        assert!((decibels(LOUDEST * 10.0).0 - decibels(LOUDEST).0).abs() < 1e-6);
        assert_eq!(decibels(f32::NAN), kira::Decibels::IDENTITY);
        assert_eq!(decibels(-3.0), kira::Decibels::SILENCE);
    }

    #[test]
    fn a_placed_sound_fades_with_distance_and_pans_to_its_side() {
        assert_eq!(placed([0.0, 0.0], [0.0, 0.0], 20.0), Some((1.0, 0.0)));
        let (volume, pan) = placed([5.0, 0.0], [0.0, 0.0], 20.0).unwrap();
        assert!((volume - 0.75).abs() < 1e-6 && (pan - 0.5).abs() < 1e-6);
        let (_, pan) = placed([-15.0, 0.0], [0.0, 0.0], 20.0).unwrap();
        assert_eq!(pan, -1.0, "fully left past half its reach");
        assert_eq!(
            placed([0.0, 25.0], [0.0, 0.0], 20.0),
            None,
            "too far to hear"
        );
        assert_eq!(placed([f32::NAN, 0.0], [0.0, 0.0], 20.0), None);
        assert_eq!(placed([1.0, 0.0], [0.0, 0.0], 0.0), None);
    }

    /// As loud as `volume`, and nothing else out of the ordinary.
    fn loud(volume: f32) -> How {
        How {
            volume,
            ..How::default()
        }
    }

    #[test]
    fn past_the_most_at_once_the_quietest_gives_way() {
        let mut device = SoundDevice::for_tests();
        let clip = tone();
        let quiet = device.play_sound(&clip, &loud(0.2)).unwrap();
        for _ in 1..MAX_PLAYING {
            device.play_sound(&clip, &loud(0.5)).unwrap();
        }
        assert_eq!(device.game_sounds_playing(), MAX_PLAYING);
        assert_eq!(
            device.play_sound(&clip, &loud(0.1)),
            Err(LeftOut::TooMany),
            "quieter than all of them"
        );
        assert!(device.is_playing(quiet));
        let louder = device.play_sound(&clip, &loud(1.0)).unwrap();
        assert!(!device.is_playing(quiet) && device.is_playing(louder));
        assert_eq!(device.game_sounds_playing(), MAX_PLAYING);
        device.pause_game_sounds(true);
        device.pause_game_sounds(false);
        device.stop_game_sounds();
        assert_eq!(device.game_sounds_playing(), 0);
    }

    #[test]
    fn past_its_own_limit_a_sounds_oldest_gives_way() {
        let mut device = SoundDevice::for_tests();
        let clip = tone();
        let step = How {
            limit: Some(crate::game::Limit { of: 7, most: 2 }),
            ..How::default()
        };
        let first = device.play_sound(&clip, &step).unwrap();
        let other = device.play_sound(&clip, &loud(0.1)).unwrap();
        let second = device.play_sound(&clip, &step).unwrap();
        let third = device.play_sound(&clip, &step).unwrap();
        assert!(!device.is_playing(first));
        assert!(
            [other, second, third]
                .iter()
                .all(|id| device.is_playing(*id))
        );
        let quieter = How {
            volume: 0.5,
            ..step
        };
        assert_eq!(device.play_sound(&clip, &quieter), Err(LeftOut::TooMany));
    }

    #[test]
    fn a_sound_nobody_could_hear_isnt_started() {
        let mut device = SoundDevice::for_tests();
        assert_eq!(device.play_sound(&tone(), &loud(0.0)), Err(LeftOut::Quiet));
        assert_eq!(device.game_sounds_playing(), 0);
    }

    #[test]
    fn a_playing_sound_is_changed_and_stopped() {
        let mut device = SoundDevice::for_tests();
        let how = How {
            part: Some((0.0, 0.1)),
            over: Some((0.02, 0.08)),
            rate: 1.5,
            ..How::default()
        };
        let id = device.play_sound(&tone(), &how).unwrap();
        assert!(device.change_sound(id, 0.3, -0.5));
        assert!(device.is_playing(id));
        device.stop_sound(id, 0.1);
        assert!(!device.is_playing(id) && !device.change_sound(id, 1.0, 0.0));
        device.set_volumes(Volumes {
            everything: 0.5,
            ..Volumes::default()
        });
    }

    #[test]
    fn music_that_ended_by_itself_can_be_played_again() {
        let mut device = SoundDevice::for_tests();
        let clip = tone();
        device.play_music("a", &clip, &loud(1.0), 0.0).unwrap();
        for _ in 0..2_000 {
            device.process_for_tests();
        }
        assert_eq!(device.music(), None, "it's over");
        device.play_music("a", &clip, &loud(1.0), 0.0).unwrap();
        assert_eq!(device.music(), Some("a"));
    }

    #[test]
    fn music_loops_gives_way_to_the_next_and_carries_on_when_the_same() {
        let mut device = SoundDevice::for_tests();
        let clip = tone();
        let over = How::over_and_over(&clip);
        device.play_music("a", &clip, &over, 0.5).unwrap();
        assert_eq!(device.music(), Some("a"));
        device.play_music("a", &clip, &loud(0.5), 0.5).unwrap();
        assert_eq!(device.music(), Some("a"));
        device.play_music("b", &clip, &over, 0.5).unwrap();
        assert_eq!(device.music(), Some("b"));
        device.set_music_volume(0.2);
        device.stop_music(0.5);
        assert_eq!(device.music(), None);
        device.play_music("a", &clip, &over, 0.5).unwrap();
        device.stop_game_sounds();
        assert_eq!(device.music(), None, "Stop ends the music too");
    }

    #[test]
    fn a_silent_device_plays_the_game_nothing_without_failing() {
        let mut device = SoundDevice::silent();
        let clip = tone();
        assert_eq!(device.play_sound(&clip, &loud(1.0)), Err(LeftOut::Silent));
        device.play_music("a", &clip, &loud(1.0), 0.5).unwrap();
        assert_eq!(device.music(), None);
        assert_eq!(device.game_sounds_playing(), 0);
        device.stop_game_sounds();
    }

    #[test]
    fn a_long_oggs_length_is_known_without_reading_it() {
        let path = data("tone_many_pages.ogg");
        let read = read_file(&path).unwrap();
        let mut stream =
            crate::vorbis_stream::VorbisStream::open(std::fs::File::open(&path).unwrap(), 0)
                .unwrap()
                .0;
        assert_eq!(stream.length(), Some(read.info.frames));
        assert!(stream.next_packet().is_ok());
    }
}

#[test]
fn the_speed_tests_mixing_times_many_sounds_playing() {
    let one = crate::time_mixing(1).expect("one sound starts");
    let fifty = crate::time_mixing(50).expect("fifty sounds start");
    assert!(one > 0.0 && fifty > 0.0, "{one} {fifty}");
    // Past the most sounds at once, nothing is timed.
    assert_eq!(crate::time_mixing(crate::game::MAX_PLAYING + 1), None);
}
