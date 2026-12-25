//! A finished game's files in one: written by an export ([`write`]) and read
//! by the player ([`Pack`]), found at once by their place in the project.
//! Mounted ([`mount`]), they're read as if they were in a folder, by
//! whatever reads files through [`read`] and [`open`].
//!
//! A pack is a header, the files' bytes, and an index of where each is, in
//! one file, several of the same size, or at the end of the game's program.
//! Each file is squeezed by itself, so any one is read without the others,
//! and one stays where it was in the last export's pack if it's the same.

mod format;
mod lock;
mod mount;
mod parts;
mod read;
mod write;

#[cfg(test)]
mod tests;

pub use mount::{Reading, is_file, is_over, mount, open, read, root_of, size_of};
pub use parts::part_path;
pub use read::{Pack, Stream, in_program};
pub use write::{How, Made, Squeeze, Stored, Writer, append_to_program, write};

/// A pack's file's ending.
pub const EXTENSION: &str = "cpack";
