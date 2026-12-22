//! Writing files so none is ever left half written.

use std::path::{Path, PathBuf};

/// Writes `text` as the whole of the file at `path`: to a file beside it
/// (`<name>.saving`) first, then swapped in, so stopping part way leaves
/// the old file as it was. Its folder is made if it isn't there.
/// An empty text is refused for one of Cascade's own kinds of file, which
/// always has something in it: it couldn't be written out.
pub fn write_whole(path: &Path, text: impl AsRef<[u8]>) -> std::io::Result<()> {
    if text.as_ref().is_empty() && never_empty(path) {
        return Err(std::io::Error::other(
            "it couldn't be written out, so the file is as it was",
        ));
    }
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut beside = path.as_os_str().to_owned();
    beside.push(".saving");
    let beside = PathBuf::from(beside);
    std::fs::write(&beside, text)
        .and_then(|()| std::fs::rename(&beside, path))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&beside);
        })
}

/// Whether the file at `path` is one of Cascade's own kinds (`.clevel`,
/// `.cscreen`…), which starts with its format; game code may be empty.
fn never_empty(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.starts_with('c') && !["cas", "csv"].contains(&e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_written_whole_or_left_as_it_was() {
        let folder = std::env::temp_dir().join(format!("cascade-whole-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let file = folder.join("saves").join("one.csave");
        write_whole(&file, "first").unwrap();
        write_whole(&file, "second").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "second");
        // An empty one is a mistake, but not for game code.
        assert!(write_whole(&file, "").is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "second");
        assert!(write_whole(&folder.join("new.cas"), "").is_ok());
        // It can't be written beside: the old one stays.
        std::fs::create_dir(folder.join("saves").join("one.csave.saving")).unwrap();
        assert!(write_whole(&file, "third").is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "second");
        // It can't be swapped in: nothing's left beside.
        let taken = folder.join("taken");
        std::fs::create_dir_all(taken.join("inside")).unwrap();
        assert!(write_whole(&taken, "words").is_err());
        assert!(!folder.join("taken.saving").exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
