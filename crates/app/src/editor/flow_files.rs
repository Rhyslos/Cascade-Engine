//! Flows as files of the project: making one, opening one, and renaming one,
//! which its entities, links and the other flows follow, since a flow's name
//! is its module's.

use super::Editor;
use crate::library::Kind;

/// Whether `file` (a module's, as shown) is a flow.
pub(super) fn is_flow(file: &str) -> bool {
    crate::library::Kind::of(std::path::Path::new(file)) == crate::library::Kind::Flow
}

impl Editor {
    /// Makes a flow called `stem` in the folder asked for, a Begin play
    /// waiting on its page, and opens it: the module it makes.
    pub(super) fn new_flow_file(&mut self, stem: &str) -> Option<String> {
        let folder = self.new_file_folder();
        let library = self.library.as_mut()?;
        let name = format!("{stem}{}", super::new_files::NewFile::Flow.ending());
        let path = if folder.is_empty() {
            name.clone()
        } else {
            format!("{folder}/{name}")
        };
        let text = game::flow::write(&game::flow::starter());
        if let Err(why) = crate::files::write_whole(&library.root().join(&path), text) {
            self.message = Some(format!("Couldn't make {name}: {why}"));
            return None;
        }
        library.rescan();
        self.library_panel.picked = Some(path.clone());
        self.message = Some(format!("Made the flow {stem}"));
        self.open_flow(&path);
        Some(stem.to_string())
    }

    /// Why a flow can't be called `stem`: something in the game's code, or
    /// of the engine's, is.
    pub(super) fn flow_name_clash(&self, stem: &str) -> Option<String> {
        let checked = self.code.last.as_ref()?;
        let theirs = checked.modules.iter().any(|m| m.name == stem)
            || checked.singles.iter().any(|m| m.name == stem);
        if theirs {
            return Some(format!(
                "The game's code has a {stem} already: pick another name."
            ));
        }
        checked
            .known
            .library
            .contains(stem)
            .then(|| format!("The engine has a {stem} of its own: pick another name."))
    }

    /// The flows open whose files went from `from` to `to`, or are in a folder
    /// that did, are saved there from now on.
    pub(super) fn follow_flow_path(&mut self, from: &str, to: &str) {
        for page in &mut self.flows {
            let now = if page.path == from {
                to.to_string()
            } else if let Some(rest) = page.path.strip_prefix(from).filter(|r| r.starts_with('/')) {
                format!("{to}{rest}")
            } else {
                continue;
            };
            page.moved_to(&now);
        }
    }

    /// After a flow's file went from `was` to `to`: its component on every
    /// entity, the links to it and the flows about it follow its new name,
    /// in what's open (one step each) and in every other file.
    pub(super) fn follow_flow_rename(&mut self, was: &str, to: &str) {
        let stem = |path: &str| {
            let name = path.rsplit('/').next().unwrap_or(path);
            name.split('.').next().unwrap_or(name).to_string()
        };
        let (was, now) = (stem(was), stem(to));
        if was == now {
            return;
        }
        for page in &mut self.flows {
            page.flow.rename_module(&was, &now);
        }
        let step = format!("Rename {was} to {now}");
        let mut open: Vec<std::path::PathBuf> = Vec::new();
        if self.world.rename_module(&was, &now) {
            self.commit(&step);
        }
        open.extend(self.path.clone());
        for (world, file, history) in self.tabs.waiting_mut() {
            if world.rename_module(&was, &now) {
                history.commit(world, &step);
            }
            open.extend(file.map(std::path::Path::to_path_buf));
        }
        let Some(library) = &mut self.library else {
            return;
        };
        let entries: Vec<(Kind, std::path::PathBuf)> = library
            .entries()
            .iter()
            .map(|e| (e.kind, library.full_path(e)))
            .collect();
        let mut trouble = Vec::new();
        for (kind, full) in entries {
            let done = match kind {
                Kind::Level | Kind::Entity | Kind::Sprite if !open.contains(&full) => {
                    crate::level_file::read(&full).and_then(|mut world| {
                        if world.rename_module(&was, &now) {
                            crate::level_file::save(&full, &world)
                        } else {
                            Ok(())
                        }
                    })
                }
                Kind::Flow => super::piece_names::rewrite(
                    &full,
                    game::flow::read,
                    game::flow::write,
                    |flow| flow.rename_module(&was, &now),
                )
                .map(|_| ()),
                _ => Ok(()),
            };
            if let Err(why) = done {
                trouble.push(format!("{}: {why}", full.display()));
            }
        }
        library.rescan();
        if !trouble.is_empty() {
            self.message = Some(format!(
                "{step}, but couldn't change {}",
                trouble.join("; ")
            ));
        }
    }
}

#[cfg(test)]
#[path = "flow_files_tests.rs"]
mod tests;
