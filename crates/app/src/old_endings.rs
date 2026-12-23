//! Projects made before Cascade had its own file endings (`.vlevel`,
//! `.vge`, `.vmeta`, `.entity`…) are brought up to date as they open: each
//! file is renamed to its new ending (`.clevel`, `.cge`, `.cmeta`,
//! `.centity`…), and the project file's first level follows. Nothing else
//! inside the files names an ending, so nothing else changes.

use std::path::Path;

/// Each old ending and the one that took its place.
const ENDINGS: [(&str, &str); 14] = [
    ("vlevel", "clevel"),
    ("vge", "cge"),
    ("vmeta", "cmeta"),
    ("vclips", "canim"),
    ("cclips", "canim"),
    ("vconv", "cconv"),
    ("vscreen", "cscreen"),
    ("veffect", "ceffect"),
    ("vmap", "cmap"),
    ("vsave", "csave"),
    ("vtext", "ctext"),
    ("vskeleton", "cskeleton"),
    ("vtable", "ctable"),
    ("entity", "centity"),
];

/// A project file's old ending, still recognised so an old project can be
/// found and opened.
pub(crate) const OLD_PROJECT: &str = "vge";

/// A file's name with every old ending after its first part changed to
/// the new one (`hero.png.vmeta` is `hero.png.cmeta`, `level.vlevel.vmeta`
/// is `level.clevel.cmeta`), or `None` if it has none.
pub(crate) fn new_name(name: &str) -> Option<String> {
    let mut parts = name.split('.');
    let first = parts.next()?;
    let mut changed = false;
    let mut renamed = first.to_string();
    for part in parts {
        renamed.push('.');
        match ENDINGS
            .iter()
            .find(|(old, _)| part.eq_ignore_ascii_case(old))
        {
            Some((_, new)) => {
                renamed.push_str(new);
                changed = true;
            }
            None => renamed.push_str(part),
        }
    }
    changed.then_some(renamed)
}

/// Renames every file under `root` with an old ending to its new one (a
/// file whose new name is taken already is left alone), then points the
/// project file's first level at its new name. How many files were
/// renamed, or the first that couldn't be and why.
pub(crate) fn bring_up_to_date(root: &Path) -> Result<usize, String> {
    let mut renamed = 0;
    rename_in(root, &mut renamed)?;
    if renamed > 0 {
        follow_in_project_file(root)?;
    }
    Ok(renamed)
}

/// Renames the files with old endings in `folder` and the folders in it.
fn rename_in(folder: &Path, renamed: &mut usize) -> Result<(), String> {
    let Ok(list) = std::fs::read_dir(folder) else {
        return Ok(());
    };
    for item in list.flatten() {
        let name = item.file_name().to_string_lossy().into_owned();
        let Ok(kind) = item.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if name != ".git" {
                rename_in(&item.path(), renamed)?;
            }
            continue;
        }
        let Some(new) = new_name(&name) else {
            continue;
        };
        let to = folder.join(&new);
        if to.exists() {
            continue;
        }
        std::fs::rename(item.path(), &to)
            .map_err(|why| format!("{name} couldn't be renamed {new}: {why}"))?;
        *renamed += 1;
    }
    Ok(())
}

/// The project file's `main` level, named with an old ending, changed to
/// its new one.
fn follow_in_project_file(root: &Path) -> Result<(), String> {
    let Ok(list) = std::fs::read_dir(root) else {
        return Ok(());
    };
    for item in list.flatten() {
        let path = item.path();
        if !crate::project::is_project_file(&path) {
            continue;
        }
        let Ok(text) = crate::files::read_text(&path, crate::project::MAX_BYTES) else {
            continue;
        };
        let mut changed = text.clone();
        for (old, new) in ENDINGS {
            changed = changed.replace(&format!(".{old}\""), &format!(".{new}\""));
        }
        if changed != text {
            crate::files::write_whole(&path, changed)
                .map_err(|why| format!("its project file couldn't be updated: {why}"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "old_endings_tests.rs"]
mod tests;
