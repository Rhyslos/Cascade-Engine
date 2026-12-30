//! The files a model names beside itself, and which names are taken: only
//! ordinary ones in its own folder or under it.

use std::path::PathBuf;

/// Finds files beside a model by the names it gives them.
pub trait Files {
    /// The first `most` bytes and no more of the file called `name`; none if
    /// there's no such file.
    fn read(&self, name: &str, most: u64) -> Option<Vec<u8>>;
}

/// There are none.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoFiles;

impl Files for NoFiles {
    fn read(&self, _: &str, _: u64) -> Option<Vec<u8>> {
        None
    }
}

/// Those in a folder on the disk.
#[derive(Debug, Clone)]
pub struct Folder(pub PathBuf);

impl Files for Folder {
    fn read(&self, name: &str, most: u64) -> Option<Vec<u8>> {
        use std::io::Read;
        let path = self.0.join(name);
        // Never a device or a pipe, which may never end.
        if !std::fs::metadata(&path).ok()?.is_file() {
            return None;
        }
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .ok()?
            .take(most)
            .read_to_end(&mut bytes)
            .ok()?;
        Some(bytes)
    }
}

/// Whether `name` is a file in the model's folder or under it: not elsewhere,
/// on another computer, or a device's name.
pub(crate) fn is_beside(name: &str) -> bool {
    !name.is_empty()
        && !name.contains([':', '\0'])
        && !name.starts_with(['/', '\\'])
        && name
            .split(['/', '\\'])
            .all(|part| part != ".." && !part.is_empty() && !is_device(part))
}

/// Whether Windows takes `part` of a path for something else than a file of
/// that name.
fn is_device(part: &str) -> bool {
    if part.ends_with(['.', ' ']) && part != "." {
        return true;
    }
    let stem = part.split('.').next().unwrap_or("").trim_end();
    let stem = stem.to_ascii_uppercase();
    let numbered = |device: &str| {
        stem.strip_prefix(device)
            .is_some_and(|n| n.chars().count() == 1 && n.chars().all(|c| c.is_numeric()))
    };
    matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || numbered("COM")
        || numbered("LPT")
}

/// `name` as a model writes it, as a file's name: `%20` is a space, and either
/// slash parts folders, and one it's in already goes unsaid.
pub(crate) fn plain(name: &str) -> String {
    let name = percent_encoding::percent_decode_str(name).decode_utf8_lossy();
    let name = name.replace('\\', "/");
    let parts: Vec<&str> = name.split('/').filter(|part| *part != ".").collect();
    parts.join("/")
}
