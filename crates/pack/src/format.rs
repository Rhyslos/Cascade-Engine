//! How a pack is laid out: its header, and its index.

use std::collections::HashMap;
use xxhash_rust::xxh3::{xxh3_64, xxh3_128};

/// What a pack starts with.
const MARK: &[u8; 8] = b"CASCPACK";
/// What ends a program with a pack in it.
const TAIL: &[u8; 8] = b"CASCTAIL";
/// How it's laid out: raised when that changes.
const VERSION: u32 = 1;
/// How long the header is.
pub(crate) const HEADER: usize = 80;
/// How long what ends a program with a pack is.
pub(crate) const TAIL_LONG: usize = 32;
/// Where the first file starts, and what each start is a multiple of.
pub(crate) const FIRST: u64 = 4096;
pub(crate) const ALIGNED: u64 = 16;
/// The most an index may take, and the most files in it: past it, it's
/// damaged.
const MOST_INDEX: u64 = 256 << 20;
/// The largest file.
pub(crate) const MOST_FILE: u64 = 4 << 30;

/// Where everything is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Header {
    /// What the bytes are mixed with: none when it isn't locked.
    pub(crate) key: Option<u64>,
    /// How many bytes each of its files has: 0 when it's in one.
    pub(crate) part: u64,
    pub(crate) index_at: u64,
    pub(crate) index_long: u64,
    pub(crate) index_full: u64,
    pub(crate) index_sum: u128,
}

/// Where a file of the pack is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Place {
    pub(crate) at: u64,
    /// How many bytes it takes there.
    pub(crate) long: u64,
    /// How many it has once it's read.
    pub(crate) full: u64,
    /// Whether it's squeezed.
    pub(crate) squeezed: bool,
    /// The sum of its bytes there, before they're locked.
    pub(crate) sum: u128,
}

/// The files of a pack, by their place in the project.
pub(crate) type Index = HashMap<String, Place>;

pub(crate) fn sum(bytes: &[u8]) -> u128 {
    xxh3_128(bytes)
}

pub(crate) fn damaged() -> String {
    "its files are damaged".to_string()
}

impl Header {
    pub(crate) fn to_bytes(self) -> [u8; HEADER] {
        let mut out = [0; HEADER];
        let mut at = 0;
        let mut put = |bytes: &[u8]| {
            out[at..at + bytes.len()].copy_from_slice(bytes);
            at += bytes.len();
        };
        put(MARK);
        put(&VERSION.to_le_bytes());
        put(&u32::from(self.key.is_some()).to_le_bytes());
        put(&self.part.to_le_bytes());
        put(&self.index_at.to_le_bytes());
        put(&self.index_long.to_le_bytes());
        put(&self.index_full.to_le_bytes());
        put(&self.index_sum.to_le_bytes());
        put(&self.key.unwrap_or(0).to_le_bytes());
        let sum = xxh3_64(&out[..HEADER - 8]);
        out[HEADER - 8..].copy_from_slice(&sum.to_le_bytes());
        out
    }

    pub(crate) fn from_bytes(bytes: &[u8; HEADER]) -> Result<Self, String> {
        let mut from = Reader(bytes);
        if from.take(8) != Some(MARK) {
            return Err("it isn't a game's pack".to_string());
        }
        let read = |from: &mut Reader<'_>| -> Option<(u32, Self, u64)> {
            let version = from.four()?;
            let locked = from.four()? == 1;
            let part = from.eight()?;
            let index_at = from.eight()?;
            let index_long = from.eight()?;
            let index_full = from.eight()?;
            let index_sum = from.sixteen()?;
            let key = from.eight()?;
            let header = Self {
                key: locked.then_some(key),
                part,
                index_at,
                index_long,
                index_full,
                index_sum,
            };
            Some((version, header, from.eight()?))
        };
        let (version, header, sum) = read(&mut from).ok_or_else(damaged)?;
        if version != VERSION {
            return Err("its files are for another version of the player".to_string());
        }
        let whole = sum == xxh3_64(&bytes[..HEADER - 8])
            && header.index_long <= MOST_INDEX
            && header.index_full <= MOST_INDEX
            && header.index_at.checked_add(header.index_long).is_some();
        whole.then_some(header).ok_or_else(damaged)
    }
}

/// What ends a program with a pack of `long` bytes in it, `at` its start.
pub(crate) fn tail(at: u64, long: u64) -> [u8; TAIL_LONG] {
    let mut out = [0; TAIL_LONG];
    out[..8].copy_from_slice(TAIL);
    out[8..16].copy_from_slice(&at.to_le_bytes());
    out[16..24].copy_from_slice(&long.to_le_bytes());
    let sum = xxh3_64(&out[..24]);
    out[24..].copy_from_slice(&sum.to_le_bytes());
    out
}

/// Where the pack is that a program ends with, by its last bytes: none when
/// they aren't what [`tail`] writes.
pub(crate) fn from_tail(bytes: &[u8; TAIL_LONG]) -> Option<(u64, u64)> {
    let mut from = Reader(bytes);
    let is_tail = from.take(8)? == TAIL;
    let (at, long) = (from.eight()?, from.eight()?);
    (is_tail && from.eight()? == xxh3_64(&bytes[..24])).then_some((at, long))
}

pub(crate) fn index_bytes(index: &Index) -> Vec<u8> {
    let mut paths: Vec<&String> = index.keys().collect();
    paths.sort();
    let mut out = Vec::new();
    out.extend((paths.len() as u64).to_le_bytes());
    for path in paths {
        let place = &index[path];
        out.extend((path.len() as u32).to_le_bytes());
        out.extend(path.as_bytes());
        out.extend(place.at.to_le_bytes());
        out.extend(place.long.to_le_bytes());
        out.extend(place.full.to_le_bytes());
        out.push(u8::from(place.squeezed));
        out.extend(place.sum.to_le_bytes());
    }
    out
}

/// The index `bytes` hold, of a pack whose files end before `end`.
pub(crate) fn index_from(bytes: &[u8], end: u64) -> Option<Index> {
    let mut from = Reader(bytes);
    let many = from.eight()?;
    let mut index = Index::with_capacity(many.min(1 << 20) as usize);
    for _ in 0..many {
        let long = from.four()? as usize;
        let path = std::str::from_utf8(from.take(long)?).ok()?.to_string();
        let place = Place {
            at: from.eight()?,
            long: from.eight()?,
            full: from.eight()?,
            squeezed: from.take(1)? == [1],
            sum: from.sixteen()?,
        };
        let is_inside = place.at >= FIRST && place.at.checked_add(place.long)? <= end;
        let is_its_size = place.squeezed || place.long == place.full;
        if !is_inside || !is_its_size || place.full > MOST_FILE {
            return None;
        }
        index.insert(path, place);
    }
    from.0.is_empty().then_some(index)
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, long: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(long)?;
        self.0 = rest;
        Some(taken)
    }

    fn four(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn eight(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }

    fn sixteen(&mut self) -> Option<u128> {
        Some(u128::from_le_bytes(self.take(16)?.try_into().ok()?))
    }
}
