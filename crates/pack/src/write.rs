//! Writing a pack. A file that's the same as in the last pack stays where it
//! was there, so whoever has that one downloads only what changed.

use crate::format::{ALIGNED, FIRST, Header, Index, Place, index_bytes, sum, tail};
use crate::lock::mix;
use crate::parts::part_path;
use crate::read::Pack;
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// How much time squeezing takes. What's read is as fast whichever it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Squeeze {
    /// The least.
    Fast,
    /// Most of what can be saved, for a little of the time.
    #[default]
    Balanced,
    /// All that can be saved.
    Smallest,
}

impl Squeeze {
    fn level(self) -> i32 {
        match self {
            Self::Fast => 3,
            Self::Balanced => 12,
            Self::Smallest => 19,
        }
    }
}

/// A file ready to go in a pack. Making it is the slow part, and can be done
/// for several at once.
#[derive(Debug, Clone)]
pub struct Stored {
    path: String,
    bytes: Vec<u8>,
    full: u64,
    squeezed: bool,
    sum: u128,
}

impl Stored {
    /// The file `path` (its place in the project) with these `bytes`,
    /// squeezed where that saves something. Without `squeeze` they're kept as
    /// they are: for music, which is read as it plays, and is squeezed
    /// already.
    pub fn new(path: &str, bytes: Vec<u8>, squeeze: Option<Squeeze>) -> Self {
        let full = bytes.len() as u64;
        let smaller = squeeze
            .and_then(|how| zstd::bulk::compress(&bytes, how.level()).ok())
            .filter(|small| small.len() + small.len() / 32 < bytes.len());
        let squeezed = smaller.is_some();
        let bytes = smaller.unwrap_or(bytes);
        Self {
            path: path.to_string(),
            full,
            squeezed,
            sum: sum(&bytes),
            bytes,
        }
    }

    /// How many bytes it takes in a pack.
    pub fn long(&self) -> u64 {
        self.bytes.len() as u64
    }
}

/// How a pack is written.
#[derive(Debug, Clone, Copy, Default)]
pub struct How {
    /// What its bytes are mixed with, so they aren't opened with ordinary
    /// tools: none leaves them as they are.
    pub key: Option<u64>,
    /// The most bytes in one file: 0 for one file, however big.
    pub part: u64,
}

/// What came of writing a pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    /// How many bytes it takes in all.
    pub long: u64,
    /// How many files it's in.
    pub parts: usize,
    /// How many of the game's files are where they were in the last one.
    pub stayed: usize,
}

/// Writes the pack `to` with these `files`, as `how` says: those that are as
/// they were in the pack `before` stay where they were.
pub fn write(
    to: &Path,
    files: impl IntoIterator<Item = Result<Stored, String>>,
    how: How,
    before: Option<&Pack>,
) -> Result<Made, String> {
    let mut writer = Writer::new(to, how)?;
    for stored in files {
        writer.add(stored?)?;
    }
    writer.finish(before)
}

/// A pack being written, a file at a time.
pub struct Writer {
    to: PathBuf,
    how: How,
    spool: Spool,
    out: BufWriter<File>,
    from: u64,
    waiting: Vec<Waiting>,
}

fn cant(e: io::Error) -> String {
    format!("the game's files can't be written ({e})")
}

impl Writer {
    /// Begins the pack `to`: there's nothing there until it's finished.
    pub fn new(to: &Path, how: How) -> Result<Self, String> {
        let spool = Spool(to.with_extension("making"));
        Ok(Self {
            to: to.to_path_buf(),
            how,
            out: BufWriter::new(File::create(&spool.0).map_err(cant)?),
            spool,
            from: 0,
            waiting: Vec::new(),
        })
    }

    /// Puts `stored` in it.
    pub fn add(&mut self, stored: Stored) -> Result<(), String> {
        self.out.write_all(&stored.bytes).map_err(cant)?;
        let long = stored.long();
        self.waiting.push(Waiting {
            path: stored.path,
            from: self.from,
            place: Place {
                at: 0,
                long,
                full: stored.full,
                squeezed: stored.squeezed,
                sum: stored.sum,
            },
        });
        self.from += long;
        Ok(())
    }

    /// Writes it whole: files that are as they were in the pack `before` stay
    /// where they were.
    pub fn finish(mut self, before: Option<&Pack>) -> Result<Made, String> {
        self.out.flush().map_err(cant)?;
        let Self {
            to,
            how,
            spool,
            out,
            waiting,
            ..
        } = self;
        drop(out);
        write_through(&spool.0, &to, waiting, how, before)
    }
}

/// The file they wait in until it's known where each goes: gone however it
/// ends.
struct Spool(PathBuf);

impl Drop for Spool {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// A file waiting in the spool, from `from` in it.
struct Waiting {
    path: String,
    from: u64,
    place: Place,
}

fn write_through(
    spool: &Path,
    to: &Path,
    mut waiting: Vec<Waiting>,
    how: How,
    before: Option<&Pack>,
) -> Result<Made, String> {
    waiting.sort_by(|a, b| a.path.cmp(&b.path));
    // Moved in the pack, a locked file's bytes are others: it's as if new.
    let before = before.filter(|pack| pack.header().key == how.key);
    let stayed = places(&mut waiting, before.map(Pack::index));
    let index: Index = waiting.iter().map(|w| (w.path.clone(), w.place)).collect();
    // Each place once: two files the same share theirs, and one with nothing
    // in it may be where another starts.
    waiting.retain(|w| w.place.long > 0);
    waiting.sort_by_key(|w| w.place.at);
    waiting.dedup_by_key(|w| w.place.at);
    let end = waiting
        .last()
        .map_or(FIRST, |w| rounded(w.place.at + w.place.long));

    let plain = index_bytes(&index);
    let mut squeezed = zstd::bulk::compress(&plain, 9).map_err(cant)?;
    let header = Header {
        key: how.key,
        part: how.part,
        index_at: end,
        index_long: squeezed.len() as u64,
        index_full: plain.len() as u64,
        index_sum: sum(&squeezed),
    };
    if let Some(key) = how.key {
        mix(key, end, &mut squeezed);
    }
    let mut out = Out::new(to, how.part).map_err(cant)?;
    out.write(&header.to_bytes()).map_err(cant)?;
    let mut spool = File::open(spool).map_err(cant)?;
    let mut bytes = Vec::new();
    for one in &waiting {
        out.fill_to(one.place.at).map_err(cant)?;
        bytes.resize(one.place.long as usize, 0);
        spool.seek(SeekFrom::Start(one.from)).map_err(cant)?;
        spool.read_exact(&mut bytes).map_err(cant)?;
        if let Some(key) = how.key {
            mix(key, one.place.at, &mut bytes);
        }
        out.write(&bytes).map_err(cant)?;
    }
    out.fill_to(end).map_err(cant)?;
    out.write(&squeezed).map_err(cant)?;
    let (long, parts) = out.finish().map_err(cant)?;
    Ok(Made {
        long,
        parts,
        stayed,
    })
}

fn rounded(at: u64) -> u64 {
    at.div_ceil(ALIGNED) * ALIGNED
}

/// Gives each file its place: where it was `before` if it's the same, in the
/// gaps between them, or after the rest. How many stayed.
fn places(files: &mut [Waiting], before: Option<&Index>) -> usize {
    let mut stayed = 0;
    if let Some(before) = before {
        for file in files.iter_mut() {
            let was = before.get(&file.path);
            if let Some(was) = was.filter(|was| Place { at: 0, ..**was } == file.place) {
                file.place.at = was.at;
                stayed += 1;
            }
        }
    }
    let mut shared: HashMap<(u128, bool), u64> = files
        .iter()
        .filter(|f| f.place.at > 0)
        .map(|f| ((f.place.sum, f.place.squeezed), f.place.at))
        .collect();
    // The gaps between those that stay, each its start and end.
    let mut taken: Vec<(u64, u64)> = files
        .iter()
        .filter(|f| f.place.at > 0)
        .map(|f| (f.place.at, rounded(f.place.at + f.place.long)))
        .collect();
    taken.sort_unstable();
    let mut gaps = Vec::new();
    let mut end = FIRST;
    for (from, to) in taken {
        if from > end {
            gaps.push((end, from));
        }
        end = end.max(to);
    }
    for file in files.iter_mut().filter(|f| f.place.at == 0) {
        let same = (file.place.sum, file.place.squeezed);
        if let Some(at) = shared.get(&same) {
            file.place.at = *at;
            continue;
        }
        let long = rounded(file.place.long);
        let gap = gaps.iter_mut().find(|(from, to)| to - from >= long);
        file.place.at = match gap {
            Some((from, _)) => {
                *from += long;
                *from - long
            }
            None => {
                end += long;
                end - long
            }
        };
        // One with nothing in it takes no room, and shares no place.
        if file.place.long > 0 {
            shared.insert(same, file.place.at);
        }
    }
    let empty: u64 = gaps.iter().map(|(from, to)| to - from).sum();
    // Mostly gaps, after many exports: everything is put in order again.
    if stayed > 0 && empty > 1 << 20 && empty > (end - FIRST) / 4 {
        for file in files.iter_mut() {
            file.place.at = 0;
        }
        return places(files, None);
    }
    stayed
}

/// A pack's files being written, one after another.
struct Out {
    first: PathBuf,
    part: u64,
    at: u64,
    parts: usize,
    file: BufWriter<File>,
}

impl Out {
    fn new(first: &Path, part: u64) -> io::Result<Self> {
        Ok(Self {
            first: first.to_path_buf(),
            part,
            at: 0,
            parts: 1,
            file: BufWriter::new(File::create(first)?),
        })
    }

    fn write(&mut self, mut bytes: &[u8]) -> io::Result<()> {
        while !bytes.is_empty() {
            let mut room = bytes.len();
            if self.part > 0 {
                if self.at == self.part * self.parts as u64 {
                    self.file.flush()?;
                    self.parts += 1;
                    let next = part_path(&self.first, self.parts);
                    self.file = BufWriter::new(File::create(next)?);
                }
                let left = self.part * self.parts as u64 - self.at;
                room = room.min(left as usize);
            }
            let (now, rest) = bytes.split_at(room);
            self.file.write_all(now)?;
            self.at += now.len() as u64;
            bytes = rest;
        }
        Ok(())
    }

    fn fill_to(&mut self, at: u64) -> io::Result<()> {
        const NOTHING: [u8; 4096] = [0; 4096];
        while self.at < at {
            let now = (at - self.at).min(NOTHING.len() as u64) as usize;
            self.write(&NOTHING[..now])?;
        }
        Ok(())
    }

    fn finish(mut self) -> io::Result<(u64, usize)> {
        self.file.flush()?;
        self.file.get_ref().sync_all()?;
        Ok((self.at, self.parts))
    }
}

/// Writes `to`: the program at `program`, with the pack at `pack` at its end.
pub fn append_to_program(program: &Path, pack: &Path, to: &Path) -> io::Result<()> {
    let mut out = BufWriter::new(File::create(to)?);
    let program = io::copy(&mut File::open(program)?, &mut out)?;
    let start = rounded(program);
    out.write_all(&vec![0; (start - program) as usize])?;
    let long = io::copy(&mut File::open(pack)?, &mut out)?;
    out.write_all(&tail(start, long))?;
    out.flush()?;
    out.get_ref().sync_all()
}
