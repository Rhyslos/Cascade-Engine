//! Sound for Cascade: Kira does the playing and mixing, and this crate wraps
//! it, so nothing else sees Kira's types. It reads WAV and Ogg Vorbis files
//! itself, through `hound` and `lewton`, within limits ([`read`]), so every
//! file is read as if it were damaged or hostile and never crashes the
//! editor. Remade from the earlier engine's sound, keeping only what Cascade
//! needs: reading, the device and the Library's preview ([`SoundDevice`]),
//! the game's sounds and music ([`game`]), and sounds as people make them
//! ([`recipe`]): several recordings of one thing, or made from a few numbers.
//!
//! Sound never changes the game: nothing here reads or writes game state.

mod card;
mod choosing;
mod device;
pub mod game;
mod listening;
mod making;
mod overview;
pub mod read;
pub mod recipe;
#[cfg(test)]
mod recipe_tests;
mod squeeze;
#[cfg(test)]
mod tests;
mod vorbis_check;
mod vorbis_stream;

pub use card::{Output, Wait};
pub use choosing::{Choice, Chooser};
pub use device::{SoundDevice, time_mixing};
pub use listening::{clean_join, equal_gains, heard};
pub use overview::Overview;
pub use read::{
    Clip, ClipInfo, Format, ReadError, Samples, measure_file, read_bytes, read_excerpt, read_file,
};
pub use squeeze::{KBPS, takes, to_vorbis};
