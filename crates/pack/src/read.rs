//! Reading a pack.

use crate::format::{HEADER, Header, Index, Place, TAIL_LONG, damaged, from_tail, index_from, sum};
use crate::lock::mix;
use crate::parts::Parts;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::Arc;

/// A finished game's files, each found by its place in the project
/// (`art/hero.png`).
#[derive(Debug)]
pub struct Pack {
    parts: Parts,
    header: Header,
    index: Index,
}

/// Where in the program at `path` the pack it ends with is, from its start,
/// and how long: none when it has none.
pub fn in_program(path: &Path) -> Option<(u64, u64)> {
    let file = File::open(path).ok()?;
    let long = file.metadata().ok()?.len();
    let program = Parts::inside(file, 0, long);
    // What signed the program comes after all else in it.
    let end = signature_at(&program).unwrap_or(long);
    // It's put on a round place, so there may be a few bytes between.
    (0..8.min(end)).find_map(|between| {
        let at = (end - between).checked_sub(TAIL_LONG as u64)?;
        let mut tail = [0; TAIL_LONG];
        program.read(at, &mut tail).ok()?;
        let (start, pack) = from_tail(&tail)?;
        (start.checked_add(pack)? == at).then_some((start, pack))
    })
}

/// Where a Windows program's signature starts, if it has one.
fn signature_at(program: &Parts) -> Option<u64> {
    let read = |at: u64| {
        let mut four = [0; 4];
        program.read(at, &mut four).ok()?;
        Some(u32::from_le_bytes(four))
    };
    if read(0)? & 0xffff != u32::from(u16::from_le_bytes(*b"MZ")) {
        return None;
    }
    let header = u64::from(read(0x3c)?);
    if read(header)? != u32::from_le_bytes(*b"PE\0\0") {
        return None;
    }
    let options = header + 24;
    // The fifth of its directories: 16 bytes later in a 64-bit program.
    let directories = match read(options)? & 0xffff {
        0x20b => options + 112,
        0x10b => options + 96,
        _ => return None,
    };
    let at = u64::from(read(directories + 4 * 8)?);
    (at > 0).then_some(at)
}

impl Pack {
    /// Opens the pack at `path`, with the files after it if it's in several;
    /// or the one the program at `path` ends with.
    pub fn open(path: &Path) -> Result<Self, String> {
        let cant = |e: io::Error| format!("its files can't be read ({e})");
        let file = File::open(path).map_err(cant)?;
        let long = file.metadata().map_err(cant)?.len();
        let is_pack = path.extension().is_some_and(|e| e == crate::EXTENSION);
        let parts = if is_pack {
            Parts::inside(file, 0, long)
        } else {
            let (start, long) =
                in_program(path).ok_or_else(|| "it has no game in it".to_string())?;
            Parts::inside(file, start, long)
        };
        let mut header = [0; HEADER];
        parts.read(0, &mut header).map_err(|_| damaged())?;
        let header = Header::from_bytes(&header)?;
        let parts = parts.with_the_rest(path, header.part).map_err(cant)?;
        let mut index = vec![0; header.index_long as usize];
        // One that isn't all there ends before its index.
        parts
            .read(header.index_at, &mut index)
            .map_err(|_| "some of its files are missing, or not all there".to_string())?;
        if let Some(key) = header.key {
            mix(key, header.index_at, &mut index);
        }
        if sum(&index) != header.index_sum {
            return Err(damaged());
        }
        let index = unsqueeze(&index, header.index_full).ok_or_else(damaged)?;
        let index = index_from(&index, header.index_at).ok_or_else(damaged)?;
        Ok(Self {
            parts,
            header,
            index,
        })
    }

    /// The places of its files in the project, sorted.
    pub fn paths(&self) -> Vec<&str> {
        let mut all: Vec<&str> = self.index.keys().map(String::as_str).collect();
        all.sort_unstable();
        all
    }

    /// Whether it has the file `path`.
    pub fn has(&self, path: &str) -> bool {
        self.index.contains_key(path)
    }

    /// The file called `path` but for which letters are capitals, as a disk may
    /// find it.
    pub fn spelt(&self, path: &str) -> Option<&str> {
        let small = path.to_lowercase();
        let mut names = self.index.keys().map(|name| name.as_str());
        names.find(|name| name.to_lowercase() == small)
    }

    /// How many bytes the file `path` has.
    pub fn size_of(&self, path: &str) -> Option<u64> {
        self.index.get(path).map(|place| place.full)
    }

    /// How many bytes the file `path` takes in it, squeezed.
    pub fn room_of(&self, path: &str) -> Option<u64> {
        self.index.get(path).map(|place| place.long)
    }

    /// How many files it's in.
    pub fn parts(&self) -> usize {
        self.parts.many()
    }

    /// How many bytes it takes in all.
    pub fn long(&self) -> u64 {
        self.parts.long()
    }

    /// Whether the file `path` is the same in `other`.
    pub fn is_same_in(&self, other: &Self, path: &str) -> bool {
        let sum = |pack: &Self| pack.index.get(path).map(|p| (p.sum, p.squeezed));
        sum(self).is_some() && sum(self) == sum(other)
    }

    pub(crate) fn header(&self) -> &Header {
        &self.header
    }

    pub(crate) fn index(&self) -> &Index {
        &self.index
    }

    /// The bytes of the file `path`, checked to be as they were packed.
    pub fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        let place = self.place(path)?;
        let stored = self.stored(place).ok_or_else(|| self.is_damaged(path))?;
        if !place.squeezed {
            return Ok(stored);
        }
        unsqueeze(&stored, place.full).ok_or_else(|| self.is_damaged(path))
    }

    fn place(&self, path: &str) -> Result<&Place, String> {
        self.index
            .get(path)
            .ok_or_else(|| format!("{path} isn't in the game's files"))
    }

    fn is_damaged(&self, path: &str) -> String {
        format!("{path} is damaged")
    }

    /// The bytes at `place` as they were before they were locked: none when
    /// they aren't those any more.
    pub(crate) fn stored(&self, place: &Place) -> Option<Vec<u8>> {
        let mut bytes = vec![0; usize::try_from(place.long).ok()?];
        self.parts.read(place.at, &mut bytes).ok()?;
        if let Some(key) = self.header.key {
            mix(key, place.at, &mut bytes);
        }
        (sum(&bytes) == place.sum).then_some(bytes)
    }

    /// Every file that isn't as it was packed.
    pub fn damaged_files(&self) -> Vec<&str> {
        let mut found: Vec<&str> = self
            .index
            .iter()
            .filter(|(_, place)| self.stored(place).is_none())
            .map(|(path, _)| path.as_str())
            .collect();
        found.sort_unstable();
        found
    }

    /// Opens the file `path` to be read as it's needed, once it's been
    /// checked: music, and other long files.
    pub fn open_file(self: &Arc<Self>, path: &str) -> Result<Stream, String> {
        let place = *self.place(path)?;
        if place.squeezed {
            let bytes = self.read(path)?;
            return Ok(Stream(From::Memory(io::Cursor::new(bytes))));
        }
        if self.stored(&place).is_none() {
            return Err(self.is_damaged(path));
        }
        Ok(Stream(From::Pack {
            pack: Arc::clone(self),
            place,
            at: 0,
        }))
    }
}

/// A file of a pack, read as it's needed.
#[derive(Debug)]
pub struct Stream(From);

#[derive(Debug)]
enum From {
    Memory(io::Cursor<Vec<u8>>),
    Pack {
        pack: Arc<Pack>,
        place: Place,
        at: u64,
    },
}

impl Stream {
    pub(crate) fn size(&self) -> u64 {
        match &self.0 {
            From::Memory(bytes) => bytes.get_ref().len() as u64,
            From::Pack { place, .. } => place.full,
        }
    }
}

impl Read for Stream {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        match &mut self.0 {
            From::Memory(bytes) => bytes.read(into),
            From::Pack { pack, place, at } => {
                let left = place.full.saturating_sub(*at);
                let now = left.min(into.len() as u64) as usize;
                let these = &mut into[..now];
                pack.parts.read(place.at + *at, these)?;
                if let Some(key) = pack.header.key {
                    mix(key, place.at + *at, these);
                }
                *at += now as u64;
                Ok(now)
            }
        }
    }
}

impl Seek for Stream {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        match &mut self.0 {
            From::Memory(bytes) => bytes.seek(to),
            From::Pack { place, at, .. } => {
                let now = match to {
                    SeekFrom::Start(to) => Some(to),
                    SeekFrom::End(by) => place.full.checked_add_signed(by),
                    SeekFrom::Current(by) => at.checked_add_signed(by),
                };
                *at = now.ok_or(io::ErrorKind::InvalidInput)?;
                Ok(*at)
            }
        }
    }
}

/// What `bytes` were before they were squeezed: `full` bytes, or none.
fn unsqueeze(bytes: &[u8], full: u64) -> Option<Vec<u8>> {
    let full = usize::try_from(full).ok()?;
    let read = zstd::bulk::decompress(bytes, full).ok()?;
    (read.len() == full).then_some(read)
}
