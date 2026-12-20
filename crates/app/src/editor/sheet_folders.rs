//! A sprite sheet's folders: pieces sorted into folders shared by its
//! Cells and Assets, folders inside folders, each a path of names joined
//! by `/` (`Town/Paths`). A piece is in one folder at most; one in none
//! is at the top. These are the changes the drawer makes to them; the
//! drawer itself is `sheet_panel.rs`.

use super::cut_picture::Cutting;
use crate::sheet::{MOST_FOLDERS, PieceFolder, parent_of};

/// The path of the folder the piece with box `rect` is in, "" for none.
pub(super) fn folder_of(cutting: &Cutting, rect: [u32; 4]) -> &str {
    cutting
        .folders
        .iter()
        .find(|f| f.pieces.contains(&rect))
        .map_or("", |f| f.path.as_str())
}

/// The folders right inside the folder at `path` ("" the top), in order.
pub(super) fn subfolders<'a>(cutting: &'a Cutting, path: &str) -> Vec<&'a PieceFolder> {
    cutting
        .folders
        .iter()
        .filter(|f| f.parent() == path)
        .collect()
}

/// `name` inside the folder at `path`.
pub(super) fn joined(path: &str, name: &str) -> String {
    if path.is_empty() {
        name.to_string()
    } else {
        format!("{path}/{name}")
    }
}

/// Makes a new folder inside the folder at `inside`, named with the first
/// name free there (Folder, Folder2…); its path, or none when the sheet
/// has as many folders as it may.
pub(super) fn new_folder(cutting: &mut Cutting, inside: &str) -> Option<String> {
    if cutting.folders.len() >= MOST_FOLDERS {
        return None;
    }
    let taken: Vec<String> = subfolders(cutting, inside)
        .iter()
        .map(|f| f.name().to_string())
        .collect();
    let name = (1..)
        .map(|n| {
            if n == 1 {
                "Folder".to_string()
            } else {
                format!("Folder{n}")
            }
        })
        .find(|n| !taken.contains(n))
        .unwrap_or_default();
    let path = joined(inside, &name);
    cutting.folders.push(PieceFolder {
        path: path.clone(),
        pieces: Vec::new(),
    });
    Some(path)
}

/// Renames the folder at `path` to `name`, the folders inside it
/// following; its new path, or what's wrong with the name and how to fix
/// it.
pub(super) fn rename_folder(
    cutting: &mut Cutting,
    path: &str,
    name: &str,
) -> Result<String, String> {
    let parent = parent_of(path).to_string();
    let others: Vec<String> = subfolders(cutting, &parent)
        .iter()
        .filter(|f| f.path != path)
        .map(|f| f.name().to_string())
        .collect();
    if let Some(why) = folder_name_trouble(name, &others) {
        return Err(why);
    }
    let now = joined(&parent, name);
    for folder in &mut cutting.folders {
        if folder.path == path {
            folder.path.clone_from(&now);
        } else if let Some(rest) = folder.path.strip_prefix(&format!("{path}/")) {
            folder.path = format!("{now}/{rest}");
        }
    }
    Ok(now)
}

/// What's wrong with `name` for a folder beside folders named `others`,
/// and how to fix it.
fn folder_name_trouble(name: &str, others: &[String]) -> Option<String> {
    let usable = name.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && name.chars().all(|c| c.is_ascii_alphanumeric());
    if name.is_empty() {
        Some("A folder needs a name, like Paths".to_string())
    } else if !usable {
        Some(format!(
            "A folder's name is letters and digits, starting with a letter: {name} isn't. Try Paths2"
        ))
    } else if others.iter().any(|o| o == name) {
        Some(format!(
            "There's a folder called {name} here already: pick another name"
        ))
    } else {
        None
    }
}

/// Takes the folder at `path` away: its pieces and the folders inside it
/// move up into the folder it was in.
pub(super) fn delete_folder(cutting: &mut Cutting, path: &str) {
    let parent = parent_of(path).to_string();
    let Some(at) = cutting.folders.iter().position(|f| f.path == path) else {
        return;
    };
    let gone = cutting.folders.remove(at);
    for folder in &mut cutting.folders {
        if let Some(rest) = folder.path.strip_prefix(&format!("{path}/")) {
            folder.path = joined(&parent, rest);
        }
    }
    if let Some(up) = cutting.folders.iter_mut().find(|f| f.path == parent) {
        up.pieces.extend(gone.pieces);
    }
}

/// Puts the piece with box `rect` in the folder at `path` ("" the top),
/// out of any other.
pub(super) fn put_in_folder(cutting: &mut Cutting, rect: [u32; 4], path: &str) {
    for folder in &mut cutting.folders {
        folder.pieces.retain(|r| *r != rect);
    }
    if let Some(folder) = cutting.folders.iter_mut().find(|f| f.path == path) {
        folder.pieces.push(rect);
    }
}

#[cfg(test)]
#[path = "sheet_folders_tests.rs"]
mod tests;
