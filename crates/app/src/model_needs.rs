//! The files a 3D model needs beside it: what comes with it into a project, and
//! into a finished game.

use std::path::Path;

/// The most of a file looked through.
const MOST: usize = 512 << 20;

/// The files the model at `path` needs, by their places from its folder, each
/// once: its own, and those of its materials' files.
pub(crate) fn of(path: &Path) -> Vec<String> {
    let ending = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    // Everything's in a .glb, or nearly: it's read all the same.
    let Ok(bytes) = crate::files::read_bytes(path, MOST) else {
        return Vec::new();
    };
    let mut found = models::needs(&bytes, &ending);
    let folder = path.parent().unwrap_or(Path::new(""));
    let materials: Vec<String> = found
        .iter()
        .filter(|name| name.to_lowercase().ends_with(".mtl"))
        .cloned()
        .collect();
    for name in materials {
        if let Ok(bytes) = crate::files::read_bytes(&folder.join(name), MOST) {
            found.extend(models::library_needs(&bytes));
        }
    }
    found.sort();
    found.dedup();
    found
}
