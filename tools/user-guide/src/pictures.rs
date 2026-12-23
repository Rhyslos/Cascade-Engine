//! The manual's pictures: the editor's own, in `docs/manual/pictures/`,
//! taken by `tools/guide-pictures`, shown in a page as
//! `![What it shows](pictures/name.png)` with a caption line under it, and
//! written into the guide as data so it stays one file. One a page shows
//! must be there, and every one there must be shown by a page.

use std::collections::BTreeMap;
use std::path::Path;

/// Where the pictures are, from the repository's top folder.
pub const FOLDER: &str = "docs/manual/pictures";

/// How a page names one: a path from the page, in this folder.
pub const PREFIX: &str = "pictures/";

/// The command that takes the pictures again, for messages.
pub const RETAKE: &str = "tools/guide-pictures/take-pictures.sh";

/// The largest a picture may be: the repository and the guide both
/// carry it.
pub const LARGEST: usize = 200 * 1024;

/// A picture file bigger than this isn't read at all.
const LARGEST_READ: u64 = 16 << 20;

/// More pictures than this aren't read.
const MOST: usize = 500;

/// The eight bytes every PNG starts with.
const PNG_START: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

/// Every `.png` in the pictures folder, by file name. A missing folder
/// is no pictures.
pub fn read(root: &Path) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let folder = root.join(FOLDER);
    let mut pictures = BTreeMap::new();
    let Ok(listing) = std::fs::read_dir(&folder) else {
        return Ok(pictures);
    };
    for entry in listing {
        let entry = entry.map_err(|e| format!("Couldn't read {}: {e}", folder.display()))?;
        let path = entry.path();
        let Some(name) = path
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| n.ends_with(".png"))
        else {
            continue;
        };
        if pictures.len() >= MOST {
            return Err(format!("{FOLDER} has more than {MOST} pictures"));
        }
        let size = std::fs::metadata(&path)
            .map_err(|e| format!("Couldn't read {}: {e}", path.display()))?
            .len();
        if size > LARGEST_READ {
            return Err(format!(
                "{} is {size} bytes: far more than a picture should be",
                path.display()
            ));
        }
        let data =
            std::fs::read(&path).map_err(|e| format!("Couldn't read {}: {e}", path.display()))?;
        pictures.insert(name.to_string(), data);
    }
    Ok(pictures)
}

/// A PNG's width and height, from its header, or `None` when the bytes
/// aren't a PNG.
pub fn size(data: &[u8]) -> Option<(u32, u32)> {
    if data.len() < 24 || data[..8] != PNG_START || &data[12..16] != b"IHDR" {
        return None;
    }
    let number =
        |at: usize| u32::from_be_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]);
    Some((number(16), number(20))).filter(|(w, h)| *w > 0 && *h > 0)
}

/// What is wrong with a picture, if anything: it isn't a PNG, or it is
/// too large.
pub fn problem(name: &str, data: &[u8]) -> Option<String> {
    if size(data).is_none() {
        return Some(format!(
            "pictures/{name} isn't a PNG picture: take it again with {RETAKE}"
        ));
    }
    (data.len() > LARGEST).then(|| {
        format!(
            "pictures/{name} is {} KB, more than the {} KB a picture may be: crop it to what it \
             shows, or make it smaller",
            data.len() / 1024,
            LARGEST / 1024
        )
    })
}

/// A picture as an address the page can show without the network.
pub fn data_address(data: &[u8]) -> String {
    format!("data:image/png;base64,{}", crate::base64(data))
}

#[cfg(test)]
#[path = "pictures_tests.rs"]
mod tests;
