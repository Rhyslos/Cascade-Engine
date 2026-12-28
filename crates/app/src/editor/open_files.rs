//! The files of one kind open on their pages, each on its tab, and the one in
//! front: what a page of such files needs of opening, closing, stepping back
//! and following a file that moves.

use super::steps::Steps;
use super::used_by::UsedBy;
use crate::library::AssetId;
use eframe::egui::Ui;

/// One open on its page: what's in it is a `T`.
pub(super) struct OpenFile<T> {
    pub(super) unsaved: bool,
    /// Its place in the project.
    pub(super) path: String,
    pub(super) name: String,
    pub(super) id: Option<AssetId>,
    pub(super) file: T,
    pub(super) steps: Steps<T>,
    pub(super) used: UsedBy,
}

/// All of them.
pub(super) struct OpenFiles<T> {
    open: Vec<OpenFile<T>>,
    front: Option<usize>,
}

impl<T> Default for OpenFiles<T> {
    fn default() -> Self {
        Self {
            open: Vec::new(),
            front: None,
        }
    }
}

impl<T: Clone + PartialEq> OpenFiles<T> {
    /// How many there are.
    pub(super) fn count(&self) -> usize {
        self.open.len()
    }

    /// The one at `at`: its place, its name and whether it has changes not
    /// saved.
    pub(super) fn tab(&self, at: usize) -> Option<(&str, &str, bool)> {
        let one = self.open.get(at)?;
        Some((&one.path, &one.name, one.unsaved))
    }

    /// The one at `at`.
    pub(super) fn get(&self, at: usize) -> Option<&OpenFile<T>> {
        self.open.get(at)
    }

    /// The one at `at`, to change.
    pub(super) fn get_mut(&mut self, at: usize) -> Option<&mut OpenFile<T>> {
        self.open.get_mut(at)
    }

    /// Which the one at `path` is, if it's open.
    pub(super) fn find(&self, path: &str) -> Option<usize> {
        self.open.iter().position(|one| one.path == path)
    }

    /// Opens another: where it is now.
    pub(super) fn add(
        &mut self,
        (path, name): (&str, &str),
        id: Option<AssetId>,
        file: T,
    ) -> usize {
        self.open.push(OpenFile {
            unsaved: false,
            path: path.to_string(),
            name: name.to_string(),
            id,
            file,
            steps: Steps::default(),
            used: UsedBy::default(),
        });
        self.open.len() - 1
    }

    /// Brings the one at `at` to the front.
    pub(super) fn bring(&mut self, at: usize) {
        self.front = Some(at);
    }

    /// Which is in front.
    pub(super) fn front_at(&self) -> Option<usize> {
        self.front.filter(|at| *at < self.open.len())
    }

    /// The one in front.
    pub(super) fn front(&self) -> Option<&OpenFile<T>> {
        self.open.get(self.front?)
    }

    /// The one in front, to change.
    pub(super) fn front_mut(&mut self) -> Option<&mut OpenFile<T>> {
        self.open.get_mut(self.front?)
    }

    /// Closes the one at `path`: it, if it was open.
    pub(super) fn close(&mut self, path: &str) -> Option<OpenFile<T>> {
        let at = self.find(path)?;
        let closed = self.open.remove(at);
        self.front = match self.front {
            _ if self.open.is_empty() => None,
            Some(front) if front > at => Some(front - 1),
            Some(front) => Some(front.min(self.open.len() - 1)),
            None => None,
        };
        Some(closed)
    }

    /// Follows a file's move from `from` to `to` (or its folder's).
    pub(super) fn moved(&mut self, from: &str, to: &str) {
        for one in &mut self.open {
            if super::table_page::follow_path(&mut one.path, from, to) {
                let file = one.path.rsplit('/').next().unwrap_or(&one.path);
                one.name = file.split('.').next().unwrap_or(file).to_string();
            }
        }
    }

    /// Whether the one in front has a change to undo (`back`) or redo.
    pub(super) fn can_step(&self, back: bool) -> bool {
        self.front().is_some_and(|one| one.steps.can(back))
    }

    /// Undoes (`back`) or redoes a change to the one in front; what the status
    /// bar says.
    pub(super) fn step(&mut self, back: bool) -> String {
        let Some(one) = self.front_mut() else {
            return String::new();
        };
        let done = one.steps.step(back, &mut one.file);
        one.unsaved |= done;
        super::steps::said(done, back, &one.name)
    }

    /// Notes a change to the one in front, that was as `before`, as a step once
    /// it settles; whether there is one.
    pub(super) fn watch(&mut self, ui: &Ui, before: T) -> bool {
        let settled = !ui.input(|i| i.pointer.any_down()) && !ui.ctx().text_edit_focused();
        let Some(one) = self.front_mut() else {
            return false;
        };
        let changed = one.file != before;
        one.unsaved |= changed;
        one.steps.watch(before, &one.file, settled);
        changed
    }
}
