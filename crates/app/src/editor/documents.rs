//! Several documents open at once, each on its own tab in the centre's
//! strip: a level or a saved entity (`.centity` file), with its own undo
//! history, what's picked, view (where the camera looks and its zoom),
//! changes not saved and game (playing, paused or stopped). The tab in
//! front is the one being worked on: its document lives in the editor's
//! own fields, so every panel works on it as before; the others wait here
//! (`Tabs`) and are swapped in when their tab is clicked. A game in a tab
//! that isn't in front is held where it is until its tab comes back.
//!
//! Opening a level or entity file opens it on a new tab, or brings its tab
//! to the front if it's open already; nothing open is replaced. The **+**
//! after the last tab starts a new entity on a tab of its own. Each tab's
//! × closes it, asking first if it has changes not saved; closing the
//! last one leaves a new entity in its place, so one is always open.

use super::doc_tabs::Front;
use super::{Drag, Editor, level_panel, play, properties, review, selection};
use game::Clock;
use game::history::History;
use game::world::{EntityId, World};
use render::Camera;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// One tab's document, while its tab isn't in front.
pub(super) struct Document {
    world: World,
    history: History,
    path: Option<PathBuf>,
    entity_file: bool,
    copy_files: HashMap<String, (World, EntityId)>,
    clock: Clock,
    game: Option<game::bridge::Bridge>,
    camera: Camera,
    look3: super::view3d::Look3,
    looked_before_play: Option<[f32; 2]>,
    review: review::Review,
    selection: selection::Selection,
    hovered: Option<EntityId>,
    dragging: Option<Drag>,
    level: level_panel::LevelPanel,
    pending: properties::Pending,
    play: play::PlayState,
    shapes: Vec<(EntityId, selection::Quad)>,
}

impl Document {
    /// An empty document, as a new tab starts.
    fn fresh() -> Self {
        Self {
            world: World::default(),
            history: History::new(&World::default()),
            path: None,
            entity_file: false,
            copy_files: HashMap::new(),
            clock: play::stopped_clock(),
            game: None,
            camera: Camera::default(),
            look3: super::view3d::Look3::default(),
            looked_before_play: None,
            review: review::Review::default(),
            selection: selection::Selection::default(),
            hovered: None,
            dragging: None,
            level: level_panel::LevelPanel::default(),
            pending: properties::Pending::default(),
            play: play::PlayState::default(),
            shapes: Vec::new(),
        }
    }

    /// Whether it has changes not saved, or changes made while playing
    /// waiting.
    fn unsaved(&self) -> bool {
        !self.history.is_saved() || !self.review.changes.is_empty()
    }
}

/// The open tabs, in order: the front one's place is empty, its document
/// being the editor's own.
pub(super) struct Tabs {
    docs: Vec<Option<Document>>,
    front: usize,
}

impl Tabs {
    /// The documents waiting behind the front one: each one's world and
    /// its file, to change what they show.
    pub(super) fn waiting_mut(
        &mut self,
    ) -> impl Iterator<Item = (&mut World, Option<&Path>, &mut History)> {
        self.docs
            .iter_mut()
            .flatten()
            .map(|d| (&mut d.world, d.path.as_deref(), &mut d.history))
    }
}

impl Default for Tabs {
    fn default() -> Self {
        Self {
            docs: vec![None],
            front: 0,
        }
    }
}

/// What a tab shows: its name, whether it's an entity file, whether it has
/// changes not saved, and whether it's in front.
pub(super) struct TabLook {
    pub(super) name: String,
    pub(super) entity_file: bool,
    pub(super) unsaved: bool,
    pub(super) front: bool,
}

/// A document's name: its file's, or what it's called before it's saved.
pub(super) fn name_of(path: Option<&Path>, entity_file: bool) -> String {
    path.and_then(Path::file_stem).map_or_else(
        || {
            if entity_file {
                super::UNSAVED_ENTITY.to_string()
            } else {
                super::UNSAVED_NAME.to_string()
            }
        },
        |n| n.to_string_lossy().into_owned(),
    )
}

/// The tab that comes to the front when tab `front` of `count` (two or
/// more) closes: the one after it, or before it if it was the last.
pub(super) fn next_front(front: usize, count: usize) -> usize {
    if front + 1 < count {
        front + 1
    } else {
        front - 1
    }
}

impl Editor {
    /// Swaps the front document with `doc`.
    fn swap_front(&mut self, doc: &mut Document) {
        use std::mem::swap;
        swap(&mut self.world, &mut doc.world);
        swap(&mut self.history, &mut doc.history);
        swap(&mut self.path, &mut doc.path);
        swap(&mut self.entity_file, &mut doc.entity_file);
        swap(&mut self.copy_files, &mut doc.copy_files);
        swap(&mut self.clock, &mut doc.clock);
        swap(&mut self.game, &mut doc.game);
        swap(&mut self.camera, &mut doc.camera);
        swap(&mut self.look3, &mut doc.look3);
        swap(&mut self.looked_before_play, &mut doc.looked_before_play);
        swap(&mut self.review, &mut doc.review);
        swap(&mut self.selection, &mut doc.selection);
        swap(&mut self.hovered, &mut doc.hovered);
        swap(&mut self.dragging, &mut doc.dragging);
        swap(&mut self.level, &mut doc.level);
        swap(&mut self.pending, &mut doc.pending);
        swap(&mut self.play, &mut doc.play);
        swap(&mut self.shapes, &mut doc.shapes);
    }

    /// Brings tab `index` to the front. A game playing in the tab left
    /// behind is held there; its keys are let go.
    pub(super) fn switch_to(&mut self, index: usize) {
        let front = self.tabs.front;
        if index == front || index >= self.tabs.docs.len() {
            return;
        }
        let Some(mut doc) = self.tabs.docs[index].take() else {
            return;
        };
        self.devices.release_all();
        self.painting.tool = None;
        self.swap_front(&mut doc);
        self.tabs.docs[front] = Some(doc);
        self.tabs.front = index;
        self.in_front = Front::Level;
        self.message = None;
        self.sights_stamp += 1;
        // Tile map files changed since this one last looked give their
        // tiles again.
        let files: Vec<String> = self
            .world
            .iter()
            .filter_map(|(_, e)| e.tiles.as_deref())
            .filter(|m| !m.file.is_empty())
            .map(|m| m.file.clone())
            .collect();
        self.tile_files_waiting.extend(files);
        // And its copies follow their files, changed in another tab since.
        let files: Vec<crate::library::AssetId> = self
            .copy_files
            .keys()
            .filter_map(|f| crate::library::AssetId::parse(f))
            .collect();
        self.follow_copy_files(&files);
    }

    /// Opens a new, empty tab after the others and brings it to the front.
    pub(super) fn add_tab(&mut self) {
        self.tabs.docs.push(Some(Document::fresh()));
        self.switch_to(self.tabs.docs.len() - 1);
    }

    /// The tab whose document is the file at `path`, if one is open.
    pub(super) fn tab_of(&self, path: &Path) -> Option<usize> {
        (0..self.tabs.docs.len()).find(|&n| {
            let open = match &self.tabs.docs[n] {
                None => self.path.as_deref(),
                Some(doc) => doc.path.as_deref(),
            };
            open == Some(path)
        })
    }

    /// The first tab with changes not saved, if any has.
    pub(super) fn first_unsaved(&self) -> Option<usize> {
        (0..self.tabs.docs.len()).find(|&n| match &self.tabs.docs[n] {
            None => self.has_unsaved(),
            Some(doc) => doc.unsaved(),
        })
    }

    /// Whether any tab has changes not saved.
    pub(crate) fn any_unsaved(&self) -> bool {
        self.first_unsaved().is_some() || self.first_unsaved_page().is_some()
    }

    /// Closes the tab in front, losing what it hasn't saved: the next tab
    /// comes to the front (the one before, if it was the last). Closing
    /// the only tab leaves a new entity in its place.
    pub(super) fn close_front_tab(&mut self) {
        // What it changed while playing goes with it.
        self.review.clear();
        self.stop();
        if self.tabs.docs.len() == 1 {
            self.new_entity();
            return;
        }
        let front = self.tabs.front;
        self.switch_to(next_front(front, self.tabs.docs.len()));
        self.tabs.docs.remove(front);
        if self.tabs.front > front {
            self.tabs.front -= 1;
        }
    }

    /// Closes tab `index`'s ×: one behind the front with nothing to lose
    /// closes where it is, leaving the front alone; otherwise it comes to
    /// the front, and closes there, asking first if it has changes.
    pub(super) fn close_tab(&mut self, index: usize) {
        if let Some(Some(doc)) = self.tabs.docs.get(index)
            && !doc.unsaved()
        {
            let name = name_of(doc.path.as_deref(), doc.entity_file);
            self.tabs.docs.remove(index);
            if self.tabs.front > index {
                self.tabs.front -= 1;
            }
            self.message = Some(format!("Closed {name}"));
            return;
        }
        self.switch_to(index);
        self.leave(super::Leaving::CloseTab);
    }

    /// Closes every tab, leaving one empty one in front for what opens
    /// next (a project's first level, the test scene).
    pub(super) fn close_all_tabs(&mut self) {
        self.stop();
        self.tabs = Tabs::default();
    }

    /// The file of the tab at `at`, if it's been saved to one.
    pub(super) fn tab_path(&self, at: usize) -> Option<std::path::PathBuf> {
        match self.tabs.docs.get(at)? {
            None => self.path.clone(),
            Some(doc) => doc.path.clone(),
        }
    }

    /// Which tab is in front, by its place.
    pub(super) fn tabs_front(&self) -> usize {
        self.tabs.front
    }

    /// What each tab shows, in order.
    pub(super) fn tab_looks(&self) -> Vec<TabLook> {
        self.tabs
            .docs
            .iter()
            .map(|doc| match doc {
                None => TabLook {
                    name: self.level_name(),
                    entity_file: self.entity_file,
                    unsaved: self.has_unsaved(),
                    front: true,
                },
                Some(doc) => TabLook {
                    name: name_of(doc.path.as_deref(), doc.entity_file),
                    entity_file: doc.entity_file,
                    unsaved: doc.unsaved(),
                    front: false,
                },
            })
            .collect()
    }

    /// After a file or folder moved from `from` to `to`: every tab whose
    /// file was it, or inside it, follows.
    pub(super) fn follow_move(&mut self, from: &Path, to: &Path) {
        let follow = |path: &mut Option<PathBuf>| {
            if let Some(open) = path
                && let Ok(rest) = open.strip_prefix(from)
            {
                *path = Some(to.join(rest));
            }
        };
        follow(&mut self.path);
        for doc in self.tabs.docs.iter_mut().flatten() {
            follow(&mut doc.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_is_named_after_its_file_or_what_it_is() {
        let level = PathBuf::from("levels/meadow.clevel");
        let slime = PathBuf::from("slime.centity");
        assert_eq!(name_of(Some(&level), false), "meadow");
        assert_eq!(name_of(Some(&slime), true), "slime");
        assert_eq!(name_of(None, false), super::super::UNSAVED_NAME);
        assert_eq!(name_of(None, true), super::super::UNSAVED_ENTITY);
    }

    #[test]
    fn closing_a_tab_brings_the_next_one_forward_or_the_one_before_the_last() {
        assert_eq!(next_front(0, 3), 1);
        assert_eq!(next_front(1, 3), 2);
        assert_eq!(next_front(2, 3), 1);
        assert_eq!(next_front(1, 2), 0);
    }

    #[test]
    fn another_project_opens_in_place_of_this_one() {
        let inside =
            std::env::temp_dir().join(format!("cas-switch-project-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&inside);
        std::fs::create_dir_all(&inside).unwrap();
        let farm = crate::project::create(&inside, "Farm").unwrap();
        let arena = crate::project::create(&inside, "Arena").unwrap();
        let mut editor = Editor::headless();
        editor.open_project(&farm.root).unwrap();
        let talk = game::conversations::write(&game::conversations::Conversation::default());
        std::fs::write(farm.root.join("Mira.cconv"), talk).unwrap();
        editor.library.as_mut().unwrap().rescan();
        editor.open_conversation("Mira.cconv");
        assert!(editor.conversation_page.is_some());
        editor.leave(crate::editor::unsaved::Leaving::Project(arena.root.clone()));
        // Its pages go with it, so nothing of it is saved into the next.
        assert!(editor.conversation_page.is_none());
        assert_eq!(editor.project.as_ref().unwrap().file.name, "Arena");
        assert_eq!(editor.message.as_deref(), Some("Opened Arena"));
        let _ = std::fs::remove_dir_all(&inside);
    }
}
