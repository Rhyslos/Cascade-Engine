//! Opening and saving levels, saved entities and projects.

use super::doc_tabs::Front;
use super::{Editor, Leaving, console, copies, input_page, level_panel, new_files, snapping};
use crate::level_file;
use game::history::History;
use game::world::{Transform, World};
use std::path::PathBuf;

/// A file's name, for messages.
pub(super) fn file_name(path: &std::path::Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

impl Editor {
    /// Makes `world` the level being edited. A running game stops first.
    pub(super) fn show_level(&mut self, world: World) {
        self.stop();
        self.copy_files.clear();
        self.history = History::new(&world);
        self.world = world;
        self.forget_models_elsewhere();
        self.selection.clear();
        self.dragging = None;
        self.level = level_panel::LevelPanel::default();
        self.review.clear();
        self.watch.forget();
    }

    /// Asks for a new entity: with a project open, the New entity window
    /// (its templates and its name, made in the entities' folder);
    /// without one, an empty entity on a new tab, not saved yet.
    pub(super) fn ask_new_entity(&mut self) {
        if self.library.is_some() {
            self.ask_name(new_files::NewFile::Entity);
        } else {
            self.leave(Leaving::NewEntity);
        }
    }

    /// Starts a new entity file, not saved yet: one empty entity, named
    /// Entity, at the world's middle.
    pub(super) fn new_entity(&mut self) {
        let mut world = game::World::default();
        let id = world.spawn("Entity", Transform::default());
        if self.in_3d()
            && let Some(entity) = world.get_mut(id)
        {
            entity.in3d = Some(Box::default());
        }
        self.show_level(world);
        self.path = None;
        self.entity_file = true;
        self.camera.centre = [0.0, 0.0];
        self.message = Some(
            "A new entity: build it here, then save it as a .centity file to place copies of it in levels"
                .to_string(),
        );
    }

    /// The ending a saved entity open is saved as under a new name: a
    /// sprite's stays a sprite's.
    pub(super) fn entity_ending(&self) -> &'static str {
        let sprite = self
            .path
            .as_ref()
            .and_then(|p| p.extension())
            .is_some_and(|e| e.eq_ignore_ascii_case(level_file::SPRITE_EXTENSION));
        if sprite {
            level_file::SPRITE_EXTENSION
        } else {
            level_file::ENTITY_EXTENSION
        }
    }

    /// Saves the level to `path`, saying how it went.
    /// Whether it was saved.
    pub(super) fn save(&mut self, path: PathBuf) -> bool {
        let as_entity = level_file::is_entity_file(&path);
        if as_entity && let Some(why) = self.not_one_entity() {
            self.message = Some(format!("Couldn't save {}: {why}", file_name(&path)));
            return false;
        }
        if let Some(library) = &self.library {
            copies::own_parts(&mut self.world, library, &self.copy_files);
        }
        if let Err(why) = self.save_look() {
            self.message = Some(format!("Couldn't save the level's look, {why}"));
            return false;
        }
        let saved = level_file::save(&path, &self.write_tile_maps());
        self.message = Some(match &saved {
            Ok(()) => {
                let said = format!("Saved {}", file_name(&path));
                self.history.mark_saved();
                self.follow_folder(&path);
                self.entity_file = as_entity;
                self.path = Some(path);
                said
            }
            Err(why) => format!("Couldn't save {}: {why}", file_name(&path)),
        });
        saved.is_ok()
    }

    /// Opens the level or entity file at `path` on a tab of its own, or
    /// brings its tab to the front if it's open already.
    pub(super) fn open_in_tab(&mut self, path: PathBuf) {
        // A level opened comes in front of an effect's tab.
        self.put_behind(Front::Effect);
        match self.tab_of(&path) {
            Some(tab) => {
                self.switch_to(tab);
                self.message = Some(format!("{} is open", file_name(&path)));
            }
            None => self.open(path, true),
        }
    }

    /// Opens the level at `path`, on a new tab or in the one in front,
    /// saying how it went. One that can't be read leaves the tabs alone.
    pub(super) fn open(&mut self, path: PathBuf, new_tab: bool) {
        self.message = Some(match level_file::read(&path) {
            Ok(mut world) => {
                self.follow_folder(&path);
                self.read_tile_maps(&mut world);
                if let Some(library) = &self.library {
                    // An entity file being opened can't hold a copy of
                    // itself.
                    let mut visiting: Vec<String> = path
                        .strip_prefix(library.root())
                        .ok()
                        .and_then(|r| library.at(&r.to_string_lossy().replace('\\', "/")))
                        .and_then(|e| e.id.as_ref())
                        .map(|id| vec![id.as_str().to_string()])
                        .unwrap_or_default();
                    for why in copies::expand(&mut world, library, &mut visiting) {
                        self.console.add(console::Level::Warning, &why);
                    }
                }
                if new_tab {
                    self.add_tab();
                }
                self.show_level(world);
                self.remember_copy_files();
                let said = format!("Opened {}", file_name(&path));
                self.entity_file = level_file::is_entity_file(&path);
                self.path = Some(path);
                said
            }
            Err(why) => format!("Couldn't open {}: {why}", file_name(&path)),
        });
    }

    /// After a level at `path` is saved or opened: the Library keeps the
    /// project's folder while the level is inside it; a level outside
    /// leaves the project, and the Library shows its own folder.
    pub(super) fn follow_folder(&mut self, path: &std::path::Path) {
        if self
            .project
            .as_ref()
            .is_some_and(|p| path.starts_with(&p.root))
        {
            return;
        }
        self.project = None;
        if let Some(folder) = path.parent() {
            self.show_folder(folder);
        }
    }

    /// Opens the project at `path` (its folder or its project file): the
    /// Library shows its folder, its pixels are the game's, and its first
    /// level opens (an empty one if it's gone). Its name, or why it can't
    /// be opened.
    pub(crate) fn open_project(&mut self, path: &std::path::Path) -> Result<String, String> {
        // A project from before Cascade's own file endings is renamed to
        // them first.
        let root = crate::project::folder_of(path);
        let renamed = crate::old_endings::bring_up_to_date(&root)
            .map_err(|why| format!("its files couldn't be given Cascade's endings: {why}"))?;
        let path = match crate::old_endings::new_name(
            &path.file_name().unwrap_or_default().to_string_lossy(),
        ) {
            Some(new) if crate::project::is_project_file(path) => root.join(new),
            _ => path.to_path_buf(),
        };
        let project = crate::project::open(&path)?;
        if renamed > 0 {
            self.console.add(
                console::Level::Info,
                &format!("Gave {renamed} files Cascade's own endings (.clevel, .cge, .centity…)"),
            );
        }
        self.close_all_tabs();
        self.show_folder(&project.root);
        let main = project.main_level();
        let name = project.file.name.clone();
        self.take_up_project(project);
        if main.is_file() {
            self.open(main, false);
        } else {
            self.show_level(World::default());
            self.entity_file = false;
            self.message = Some(format!(
                "{name}'s first level is missing: a new one will be saved there"
            ));
            self.path = Some(main);
        }
        Ok(name)
    }

    /// Has everything be as `project`'s settings say, its Library shown.
    pub(super) fn take_up_project(&mut self, project: crate::project::Project) {
        // The last one's, before this one takes its place.
        self.keep_project();
        self.pixels = project.file.game.pixels();
        self.ticks_per_second = project.file.game.ticks();
        self.rules = project.file.game.rules();
        self.actions = match &project.file.actions {
            None if project.file.in_3d => game::input::Actions::in_3d(),
            saved => crate::project::actions_from(saved.as_deref()),
        };
        self.snapping = snapping::Snapping::from_kept(&project.file.grid);
        self.input_page = input_page::InputPage::default();
        self.project = Some(project);
    }

    /// Opens the level or entity file at `path` as the only tab, as the
    /// editor starts on it.
    pub(crate) fn open_alone(&mut self, path: PathBuf) {
        self.close_all_tabs();
        self.open(path, false);
    }
}
