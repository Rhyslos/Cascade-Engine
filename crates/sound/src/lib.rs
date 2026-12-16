//! Sound for Cascade: Kira does the playing and mixing, and this crate wraps
//! it, so nothing else sees Kira's types. It reads WAV and Ogg Vorbis files
//! itself, through `hound` and `lewton`, within limits ([`read`]), so every
//! file is read as if it were damaged or hostile and never crashes the
//! editor. Remade from the earlier engine's sound, keeping only what Cascade
//! needs: reading, the device and the Library's preview ([`SoundDevice`]),
//! and the game's sounds and music ([`game`]).
//!
//! Sound never changes the game: nothing here reads or writes game state.

mod device;
pub mod game;
mod ordinary_file;
mod overview;
pub mod read;
#[cfg(test)]
mod tests;
mod vorbis_check;
mod vorbis_stream;

pub use device::{SoundDevice, time_mixing};
pub use read::{Clip, ClipInfo, Format, ReadError, Samples, read_bytes, read_file};
