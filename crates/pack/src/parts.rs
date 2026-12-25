//! A pack's bytes, whichever files they're in: one, several of the same size
//! one after another, or the end of a program.

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

/// The file number `n` of the pack at `first`, counted from 1: `Hollow.cpack`,
/// `Hollow.2.cpack`.
pub fn part_path(first: &Path, n: usize) -> PathBuf {
    if n <= 1 {
        first.to_path_buf()
    } else {
        first.with_extension(format!("{n}.{}", crate::EXTENSION))
    }
}

/// The files of a pack, read at any place by any thread at once.
#[derive(Debug)]
pub(crate) struct Parts {
    files: Vec<File>,
    /// How many bytes each but the last has: 0 when there's one.
    part: u64,
    /// Where the pack starts in the first.
    start: u64,
    long: u64,
}

impl Parts {
    /// The pack in `file` from `start` on, `long` bytes of it.
    pub(crate) fn inside(file: File, start: u64, long: u64) -> Self {
        Self {
            files: vec![file],
            part: 0,
            start,
            long,
        }
    }

    /// Opens the rest of the pack at `first`, each of its files `part` bytes.
    pub(crate) fn with_the_rest(mut self, first: &Path, part: u64) -> io::Result<Self> {
        if part == 0 {
            return Ok(self);
        }
        self.part = part;
        while self.long == part * self.files.len() as u64 {
            let next = part_path(first, self.files.len() + 1);
            // The last can be full too.
            let file = match File::open(next) {
                Ok(file) => file,
                Err(e) if e.kind() == io::ErrorKind::NotFound => break,
                Err(e) => return Err(e),
            };
            self.long += file.metadata()?.len().min(part);
            self.files.push(file);
        }
        Ok(self)
    }

    /// How many files it's in.
    pub(crate) fn many(&self) -> usize {
        self.files.len()
    }

    /// How many bytes it has.
    pub(crate) fn long(&self) -> u64 {
        self.long
    }

    /// Reads the bytes `at` from its start into `into`, all of them.
    pub(crate) fn read(&self, mut at: u64, mut into: &mut [u8]) -> io::Result<()> {
        let ends = io::ErrorKind::UnexpectedEof;
        if at
            .checked_add(into.len() as u64)
            .is_none_or(|end| end > self.long)
        {
            return Err(ends.into());
        }
        while !into.is_empty() {
            let (n, inside, room) = match self.part {
                0 => (0, self.start + at, u64::MAX),
                part => ((at / part) as usize, at % part, part - at % part),
            };
            let now = (into.len() as u64).min(room) as usize;
            let (these, rest) = into.split_at_mut(now);
            read_at(self.files.get(n).ok_or(ends)?, inside, these)?;
            at += now as u64;
            into = rest;
        }
        Ok(())
    }
}

/// Reads all of `into` from `at` in `file`, whoever else reads it too.
fn read_at(file: &File, mut at: u64, mut into: &mut [u8]) -> io::Result<()> {
    while !into.is_empty() {
        #[cfg(unix)]
        let read = std::os::unix::fs::FileExt::read_at(file, into, at);
        #[cfg(windows)]
        let read = std::os::windows::fs::FileExt::seek_read(file, into, at);
        match read {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => {
                at += n as u64;
                into = &mut into[n..];
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}
