//! A pack read as if its files were in a folder: the player's. Files beside
//! the game are read over it where it lets its players add them.

use crate::read::{Pack, Stream};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock};

#[derive(Debug)]
struct Mounted {
    /// The folder its files are as if in.
    root: PathBuf,
    pack: Arc<Pack>,
    /// The folder read before it.
    over: Option<PathBuf>,
}

/// The packs mounted, the last first. Almost always none (in the editor) or
/// one (in a finished game).
static MOUNTED: RwLock<Vec<Arc<Mounted>>> = RwLock::new(Vec::new());

/// Has `pack`'s files read as if they were in `root`, those in the folder
/// `over` before them: in place of what was mounted there.
pub fn mount(root: PathBuf, pack: Arc<Pack>, over: Option<PathBuf>) {
    let mut all = MOUNTED.write().unwrap_or_else(PoisonError::into_inner);
    all.retain(|m| m.root != root);
    all.insert(0, Arc::new(Mounted { root, pack, over }));
}

/// The pack whose files are as if in a folder `path` is in.
fn mounted(path: &Path) -> Option<Arc<Mounted>> {
    let all = MOUNTED.read().unwrap_or_else(PoisonError::into_inner);
    all.iter().find(|m| path.starts_with(&m.root)).cloned()
}

/// The folder a pack's files are as if in, for one of them.
pub fn root_of(path: &Path) -> Option<PathBuf> {
    mounted(path).map(|m| m.root.clone())
}

/// Whether the file at `path` is read from the folder over a pack, not from
/// it.
pub fn is_over(path: &Path) -> bool {
    mounted(path).is_some() && matches!(at(path), At::Disk(_))
}

/// Where the file at `path` is.
enum At {
    Disk(PathBuf),
    Pack(Arc<Pack>, String),
}

fn at(path: &Path) -> At {
    find(mounted(path).as_deref(), path)
}

fn find(mounted: Option<&Mounted>, path: &Path) -> At {
    let Some(mounted) = mounted else {
        return At::Disk(path.to_path_buf());
    };
    let Ok(inside) = path.strip_prefix(&mounted.root) else {
        return At::Disk(path.to_path_buf());
    };
    let mut parts = Vec::new();
    for part in inside.components() {
        match part {
            Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
            Component::CurDir => {}
            // Out of the folder: nothing of the game's, and no such file.
            _ => return At::Pack(Arc::clone(&mounted.pack), "..".to_string()),
        }
    }
    if let Some(over) = &mounted.over {
        let there = parts.iter().fold(over.clone(), |at, part| at.join(part));
        if there.is_file() {
            return At::Disk(there);
        }
    }
    let name = parts.join("/");
    // What the game itself writes isn't in its pack.
    if !mounted.pack.has(&name) && path.exists() {
        return At::Disk(path.to_path_buf());
    }
    let name = match mounted.pack.has(&name) {
        true => name,
        false => mounted.pack.spelt(&name).unwrap_or(&name).to_string(),
    };
    At::Pack(Arc::clone(&mounted.pack), name)
}

/// The bytes of the file at `path`, refusing one longer than `most`: in the
/// pack if it's there, or on the disk.
pub fn read(path: &Path, most: usize) -> Result<Vec<u8>, String> {
    let too_big = || match most >> 20 {
        0 => format!("it's bigger than {} KB", (most >> 10).max(1)),
        most => format!("it's bigger than {most} MB"),
    };
    match at(path) {
        At::Disk(path) => {
            let file = File::open(path).map_err(|e| e.to_string())?;
            let mut bytes = Vec::new();
            file.take(most as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            if bytes.len() > most {
                return Err(too_big());
            }
            Ok(bytes)
        }
        At::Pack(pack, name) => match pack.size_of(&name) {
            Some(size) if size > most as u64 => Err(too_big()),
            _ => pack.read(&name),
        },
    }
}

/// Whether there's a file at `path`.
pub fn is_file(path: &Path) -> bool {
    match at(path) {
        At::Disk(path) => path.is_file(),
        At::Pack(pack, name) => pack.has(&name),
    }
}

/// How many bytes the file at `path` has.
pub fn size_of(path: &Path) -> Option<u64> {
    match at(path) {
        At::Disk(path) => std::fs::metadata(path).ok().map(|m| m.len()),
        At::Pack(pack, name) => pack.size_of(&name),
    }
}

/// A file read as it's needed.
#[derive(Debug)]
pub enum Reading {
    /// On the disk.
    Disk(File),
    /// In the pack.
    Pack(Stream),
}

impl Reading {
    /// How many bytes it has.
    pub fn size(&self) -> io::Result<u64> {
        match self {
            Self::Disk(file) => Ok(file.metadata()?.len()),
            Self::Pack(file) => Ok(file.size()),
        }
    }
}

/// Opens the file at `path` to be read as it's needed.
pub fn open(path: &Path) -> io::Result<Reading> {
    match at(path) {
        At::Disk(path) => File::open(path).map(Reading::Disk),
        At::Pack(pack, name) => pack
            .open_file(&name)
            .map(Reading::Pack)
            .map_err(io::Error::other),
    }
}

impl Read for Reading {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Disk(file) => file.read(into),
            Self::Pack(file) => file.read(into),
        }
    }
}

impl Seek for Reading {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        match self {
            Self::Disk(file) => file.seek(to),
            Self::Pack(file) => file.seek(to),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn files_are_read_from_the_folder_over_it_first_and_the_disk_outside() {
        let folder = crate::tests::folder("mount");
        let path = folder.join("Farm.cpack");
        let items = [("art/hero.png", "packed"), ("code.txt", "code")];
        crate::tests::pack_of(&items, &path, None);
        let over = folder.join("mods");
        std::fs::create_dir_all(over.join("art")).unwrap();
        std::fs::write(over.join("art/hero.png"), "modded").unwrap();
        let root = folder.join("game");
        let mounted = Mounted {
            root: root.clone(),
            pack: Arc::new(Pack::open(&path).unwrap()),
            over: Some(over),
        };
        let said = |path: &Path| match find(Some(&mounted), path) {
            At::Disk(path) => std::fs::read_to_string(path).ok(),
            At::Pack(pack, name) => pack.read(&name).ok().map(|b| String::from_utf8(b).unwrap()),
        };
        assert_eq!(said(&root.join("art/hero.png")).as_deref(), Some("modded"));
        assert_eq!(said(&root.join("code.txt")).as_deref(), Some("code"));
        assert_eq!(said(&root.join("nothing.txt")), None);
        std::fs::write(folder.join("save.txt"), "mine").unwrap();
        assert_eq!(said(&folder.join("save.txt")).as_deref(), Some("mine"));
        assert_eq!(said(&root.join("../save.txt")), None, "never out of it");
        let _ = std::fs::remove_dir_all(folder);
    }
}
