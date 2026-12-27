//! Bringing files into the project from elsewhere on the computer:
//! pictures, sounds, fonts and 3D models. File › Import… and the Library's right-click
//! Import… show the computer's window for picking files (on a thread of its
//! own, so the editor keeps drawing), and files dropped onto the editor's
//! window are brought in too. Each is copied, never moved: into the folder
//! the Library shows when it's chosen there (or dropped on the Library),
//! otherwise into its kind's folder at the project's top (`art`, `sounds`,
//! `fonts`…) or the top folder. A name the folder has already gets a number
//! (`coin 2.png`). A model that needs files beside it gets a folder of its
//! own, with them in it. A file of a kind the project can't use is left out, and
//! the editor says which kinds it can.

use super::Editor;
use crate::library::Kind;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

/// The computer's window for picking files, while one is open: the folder
/// they go in (none for their kinds' own), and the answer coming.
#[derive(Debug, Default)]
pub(crate) struct ImportWindow {
    open: Option<(Option<String>, Receiver<Picked>)>,
}

/// The files picked, and whether the window never showed.
type Picked = (Vec<PathBuf>, bool);

/// An answer this quick, with nothing picked, means no window was shown.
const TOO_QUICK: std::time::Duration = std::time::Duration::from_millis(400);

/// The kinds of file brought in, with their endings.
const BROUGHT: [(Kind, &[&str]); 4] = [
    (Kind::Picture, &["png"]),
    (Kind::Sound, &["wav", "ogg"]),
    (Kind::Font, &["ttf", "otf"]),
    (Kind::Model, &models::EXTENSIONS),
];

/// What to say when a file can't be used.
const KINDS_WORDS: &str =
    "pictures (.png), sounds (.wav, .ogg), fonts (.ttf, .otf) and 3D models (.glb, .gltf, .obj)";

/// The kind of the file at `path`, if it's one brought in.
pub(super) fn kind_brought(path: &Path) -> Option<Kind> {
    let kind = Kind::of(path);
    BROUGHT.iter().any(|(k, _)| *k == kind).then_some(kind)
}

/// `name` in `folder`, or `stem 2.ext`, `stem 3.ext`… if it's taken there.
pub(super) fn free_place(folder: &Path, name: &str) -> PathBuf {
    let first = folder.join(name);
    if !first.exists() {
        return first;
    }
    let path = Path::new(name);
    let stem = path
        .file_stem()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let ending = path
        .extension()
        .map_or_else(String::new, |e| format!(".{}", e.to_string_lossy()));
    (2..)
        .map(|n| folder.join(format!("{stem} {n}{ending}")))
        .find(|p| !p.exists())
        .unwrap_or(first)
}

/// Copies the model at `path`, called `name`, into the folder `into`, with what
/// it needs beside it, in a folder of its own then: where it is now. What it
/// needs and isn't there is `trouble`.
fn copy_model(
    path: &Path,
    into: &Path,
    name: &str,
    trouble: &mut Vec<String>,
) -> std::io::Result<PathBuf> {
    let needs = crate::model_needs::of(path);
    if needs.is_empty() {
        let place = free_place(into, name);
        return std::fs::copy(path, &place).map(|_| place);
    }
    let stem = Path::new(name).file_stem().unwrap_or_default();
    let home = free_place(into, &stem.to_string_lossy());
    std::fs::create_dir_all(&home)?;
    let from = path.parent().unwrap_or(Path::new(""));
    let mut missing = Vec::new();
    for need in &needs {
        let to = home.join(need);
        if let Some(folder) = to.parent() {
            std::fs::create_dir_all(folder)?;
        }
        if !from.join(need).is_file() {
            missing.push(need.as_str());
        } else if let Err(why) = std::fs::copy(from.join(need), to) {
            trouble.push(format!("{need} couldn't be copied: {why}"));
        }
    }
    if !missing.is_empty() {
        trouble.push(format!(
            "{name} needs {}, which {} beside it: put {} in {} in the project",
            missing.join(", "),
            if missing.len() == 1 {
                "isn't"
            } else {
                "aren't"
            },
            if missing.len() == 1 { "it" } else { "them" },
            home.file_name().unwrap_or_default().to_string_lossy(),
        ));
    }
    let place = home.join(name);
    std::fs::copy(path, &place).map(|_| place)
}

impl Editor {
    /// Shows the computer's window for picking files to bring in, into
    /// `folder` (its place in the Library), or each into its kind's folder.
    pub(super) fn ask_import(&mut self, folder: Option<String>) {
        if self.library.is_none() {
            self.message = Some("Open a project to bring files into it.".to_string());
            return;
        }
        if self.import_window.open.is_some() {
            return;
        }
        let (sender, receiver) = channel();
        std::thread::spawn(move || {
            let asked = std::time::Instant::now();
            let mut window =
                rfd::FileDialog::new().set_title("Import pictures, sounds, fonts and models");
            let every: Vec<&str> = BROUGHT
                .iter()
                .flat_map(|(_, e)| e.iter().copied())
                .collect();
            window = window
                .add_filter("All that can be imported", &every)
                .add_filter("Pictures", &["png"])
                .add_filter("Sounds", &["wav", "ogg"])
                .add_filter("Fonts", &["ttf", "otf"])
                .add_filter("3D models", &models::EXTENSIONS);
            let picked = window.pick_files().unwrap_or_default();
            let unseen = picked.is_empty() && asked.elapsed() < TOO_QUICK;
            let _ = sender.send((picked, unseen));
        });
        self.import_window.open = Some((folder, receiver));
    }

    /// Takes in the files picked, once the window closes, and any files
    /// dropped onto the editor's window: onto the Library, into the folder
    /// it shows.
    pub(super) fn keep_importing(&mut self, ctx: &eframe::egui::Context) {
        if let Some((folder, receiver)) = &self.import_window.open
            && let Ok((picked, unseen)) = receiver.try_recv()
        {
            let folder = folder.clone();
            self.import_window.open = None;
            if unseen {
                self.message = Some(
                    "No window for picking files could be shown here: drop the files onto the editor instead.".to_string(),
                );
            } else if !picked.is_empty() {
                self.import_files(&picked, folder.as_deref());
            }
        }
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        if !dropped.is_empty() {
            let over_library = ctx
                .input(|i| i.pointer.latest_pos())
                .is_some_and(|at| self.library_room.contains(at));
            let folder = over_library.then(|| self.library_panel.folder.clone());
            self.import_files(&dropped, folder.as_deref());
        }
    }

    /// Copies the files at `paths` into the project: into `folder` (its
    /// place in the Library), or each into its kind's folder. Says what
    /// came in and what was left out.
    pub(super) fn import_files(&mut self, paths: &[PathBuf], folder: Option<&str>) {
        let homes: Vec<(Kind, String)> = BROUGHT
            .iter()
            .map(|(kind, _)| (*kind, self.home_folder(*kind)))
            .collect();
        let Some(library) = &mut self.library else {
            self.message = Some("Open a project to bring files into it.".to_string());
            return;
        };
        let root = library.root().to_path_buf();
        let mut brought: Vec<String> = Vec::new();
        let mut left_out: Vec<String> = Vec::new();
        let mut trouble: Vec<String> = Vec::new();
        // What a model among them needs comes with it, not by itself too.
        let mut with_models: Vec<PathBuf> = Vec::new();
        for path in paths {
            if kind_brought(path) == Some(Kind::Model) {
                let folder = path.parent().unwrap_or(Path::new(""));
                let needs = crate::model_needs::of(path);
                with_models.extend(needs.iter().map(|name| folder.join(name)));
            }
        }
        for path in paths {
            if with_models.contains(path) {
                continue;
            }
            let name = path
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            let Some(kind) = kind_brought(path).filter(|_| path.is_file()) else {
                left_out.push(name);
                continue;
            };
            if path.starts_with(&root) {
                trouble.push(format!("{name} is in the project already"));
                continue;
            }
            let into = folder
                .map(str::to_string)
                .or_else(|| {
                    homes
                        .iter()
                        .find(|(k, _)| *k == kind)
                        .map(|(_, f)| f.clone())
                })
                .unwrap_or_default();
            let into = root.join(&into);
            let copied = if kind == Kind::Model {
                copy_model(path, &into, &name, &mut trouble)
            } else {
                let place = free_place(&into, &name);
                std::fs::copy(path, &place).map(|_| place)
            };
            match copied {
                Ok(place) => brought.push(
                    place
                        .strip_prefix(&root)
                        .map_or(name.clone(), |p| p.to_string_lossy().replace('\\', "/")),
                ),
                Err(why) => trouble.push(format!("{name} couldn't be copied: {why}")),
            }
        }
        library.rescan();
        if let Some(first) = brought.first() {
            self.library_panel.picked = Some(first.clone());
        }
        let mut said = match brought.as_slice() {
            [] => String::new(),
            [one] => format!("Brought in {one}"),
            many => format!("Brought in {} files", many.len()),
        };
        if !left_out.is_empty() {
            if !said.is_empty() {
                said.push_str(". ");
            }
            said.push_str(&format!(
                "Left out {}: the project uses {KINDS_WORDS}",
                left_out.join(", ")
            ));
        }
        if !trouble.is_empty() {
            if !said.is_empty() {
                said.push_str(". ");
            }
            said.push_str(&trouble.join("; "));
        }
        self.message = Some(said);
    }
}

#[cfg(test)]
#[path = "importing_tests.rs"]
mod tests;
