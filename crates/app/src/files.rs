//! Reading and writing files. Every file Cascade reads goes through here,
//! with a limit, so a huge or wrong one never fills the memory before it's
//! refused; every one it writes goes through [`write_whole`].

pub(crate) use game::files::write_whole;
use std::io::Read;
use std::path::Path;

/// The largest picture's file read whole.
pub(crate) const MOST_PICTURE: usize = 64 << 20;

/// The file at `path`'s bytes, refusing one longer than `most` bytes.
pub(crate) fn read_bytes(path: &Path, most: usize) -> Result<Vec<u8>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    file.take(most as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > most {
        return Err(too_big(most));
    }
    Ok(bytes)
}

/// The file at `path`'s text, refusing one longer than `most` bytes or
/// that isn't text.
pub(crate) fn read_text(path: &Path, most: usize) -> Result<String, String> {
    String::from_utf8(read_bytes(path, most)?).map_err(|_| "it isn't text".to_string())
}

/// Why a file longer than `most` bytes is refused, in words.
fn too_big(most: usize) -> String {
    if most >= 1 << 20 {
        format!("it's bigger than {} MB", most >> 20)
    } else {
        format!("it's bigger than {} KB", (most >> 10).max(1))
    }
}

/// Copies the folder `from`, with what's in it, to `to` (made new), at
/// most 4 folders deep: for small folders such as a program's settings.
pub(crate) fn copy_folder(from: &Path, to: &Path) -> std::io::Result<()> {
    copy_inside(from, to, 4)
}

fn copy_inside(from: &Path, to: &Path, depth: usize) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_dir() && depth > 0 {
            copy_inside(&entry.path(), &target, depth - 1)?;
        } else if kind.is_file() {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "files_tests.rs"]
mod tests;
