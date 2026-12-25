//! Sounds made smaller for a finished game: kept as Ogg Vorbis at so many
//! kilobits a second. Used only by an export.

use crate::read::{Decoder, ReadError, open};
use std::num::{NonZeroU8, NonZeroU32};
use std::path::Path;
use vorbis_rs::{VorbisBitrateManagementStrategy, VorbisEncoderBuilder};

/// The least and most kilobits a second a sound is kept at.
pub const KBPS: (u32, u32) = (32, 500);

/// What a sound file is, for choosing how to keep it: its length in seconds,
/// and how many kilobits a second it takes as it is.
pub fn takes(path: &Path) -> Result<(f64, f64), ReadError> {
    let file = open(path)?;
    let bytes = file.get_ref().size()?;
    let mut decoder = Decoder::new(file)?;
    let frames = match decoder.length(bytes) {
        Some(frames) => frames,
        None => {
            let (mut frames, mut some) = (0, Vec::new());
            while decoder.next_chunk(&mut some)? {
                frames += some.len() as u64;
                some.clear();
            }
            frames
        }
    };
    let seconds = decoder.info_with(frames).seconds();
    Ok((seconds, bytes as f64 * 8.0 / 1000.0 / seconds.max(0.001)))
}

/// The sound file at `path` as Ogg Vorbis at `kbps` kilobits a second for two
/// sides (half as many for one), as long as it was to the sample.
pub fn to_vorbis(path: &Path, kbps: u32) -> Result<Vec<u8>, ReadError> {
    let mut decoder = Decoder::new(open(path)?)?;
    let info = decoder.info_with(0);
    let sides: u8 = if info.channels == 1 { 1 } else { 2 };
    let bits = kbps.clamp(KBPS.0, KBPS.1) * 1000 * u32::from(sides) / 2;
    let cant = |e: vorbis_rs::VorbisError| ReadError::Encoding(format!("not made smaller ({e})"));
    let nothing = || ReadError::SampleRate(info.sample_rate);
    let rate = NonZeroU32::new(info.sample_rate).ok_or_else(nothing)?;
    let channels = NonZeroU8::new(sides).ok_or_else(nothing)?;
    let made = |how: VorbisBitrateManagementStrategy| {
        // The same every time, so a sound that's the same stays the same.
        VorbisEncoderBuilder::new_with_serial(rate, channels, Vec::new(), 1)
            .bitrate_management_strategy(how)
            .build()
    };
    let target_bitrate = NonZeroU32::new(bits).ok_or_else(nothing)?;
    let mut encoder = match made(VorbisBitrateManagementStrategy::Vbr { target_bitrate }) {
        Ok(encoder) => encoder,
        // A very low or high sample rate takes only some bitrates: about as
        // good is said instead.
        Err(_) => made(VorbisBitrateManagementStrategy::QualityVbr {
            target_quality: (kbps.min(256) as f32 / 320.0).min(0.8),
        })
        .map_err(cant)?,
    };
    let mut some = Vec::new();
    while decoder.next_chunk(&mut some)? {
        let left: Vec<f32> = some.iter().map(|f| f.left).collect();
        let right: Vec<f32> = some.iter().map(|f| f.right).collect();
        let all = [left, right];
        encoder
            .encode_audio_block(&all[..usize::from(sides)])
            .map_err(cant)?;
        some.clear();
    }
    encoder.finish().map_err(cant)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Samples, read_bytes};

    fn wav(path: &Path, sides: u16, frames: u32) {
        wav_at(path, sides, frames, 44_100);
    }

    fn wav_at(path: &Path, sides: u16, frames: u32, sample_rate: u32) {
        let spec = hound::WavSpec {
            channels: sides,
            sample_rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut out = hound::WavWriter::create(path, spec).unwrap();
        for n in 0..frames {
            for side in 0..sides {
                let pitch = 440.0 * f32::from(side + 1);
                let at = n as f32 * pitch * std::f32::consts::TAU / 44_100.0;
                out.write_sample((at.sin() * 12_000.0) as i16).unwrap();
            }
        }
        out.finalize().unwrap();
    }

    #[test]
    fn a_sound_of_any_sample_rate_is_made_smaller() {
        let path = std::env::temp_dir().join(format!("cas-rates-{}.wav", std::process::id()));
        for rate in [
            8_000, 11_025, 22_050, 32_000, 48_000, 88_200, 96_000, 192_000,
        ] {
            for sides in [1, 2] {
                wav_at(&path, sides, rate * 2, rate);
                for kbps in [32, 96, 160, 192, 500] {
                    let made = to_vorbis(&path, kbps);
                    let made = made.unwrap_or_else(|e| panic!("{rate} Hz, {sides}, {kbps}: {e}"));
                    let read = read_bytes(&made).unwrap();
                    assert_eq!(read.info.frames, u64::from(rate) * 2);
                }
            }
        }
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_sound_is_made_smaller_as_long_as_it_was_and_sounds_alike() {
        let path = std::env::temp_dir().join(format!("cas-squeeze-{}.wav", std::process::id()));
        for sides in [1, 2] {
            let frames = 100_003;
            wav(&path, sides, frames);
            let (seconds, kbps) = takes(&path).unwrap();
            assert!((seconds - 100_003.0 / 44_100.0).abs() < 0.001);
            assert!((kbps - 705.6 * f64::from(sides)).abs() < 3.0, "{kbps}");
            let small = to_vorbis(&path, 160).unwrap();
            assert!(small.len() * 6 < std::fs::metadata(&path).unwrap().len() as usize);
            assert_eq!(small, to_vorbis(&path, 160).unwrap(), "the same every time");
            let (was, now) = (
                read_bytes(&std::fs::read(&path).unwrap()).unwrap(),
                read_bytes(&small).unwrap(),
            );
            assert_eq!(now.info.frames, u64::from(frames));
            assert_eq!((now.info.sample_rate, now.info.channels), (44_100, sides));
            let (Samples::Memory(was), Samples::Memory(now)) = (was.samples, now.samples) else {
                panic!("they're short");
            };
            let off = was.iter().zip(now.iter());
            let off: f32 = off
                .map(|(a, b)| (a.left - b.left).abs() + (a.right - b.right).abs())
                .sum();
            assert!(off / (frames as f32) < 0.03, "{}", off / frames as f32);
        }
        let _ = std::fs::remove_file(&path);
    }
}
