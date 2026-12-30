//! The Library, in the bottom panel: the files of the project's folder
//! (or, without a project, of the level's). Its
//! folders down the left, and the folder in front as tiles, each a
//! picture's thumbnail or a kind's icon over its name and kind. A
//! double-click opens a folder or a level, or cuts a picture into pieces;
//! a right-click renames; a picture
//! dragged into the view is placed there, picked, as one undo step. Changes
//! made outside the editor show within a second.

use super::commands::KeysOn;
use super::doc_tabs::Front;
use super::{Editor, selection};
use crate::library::{AssetId, Entry, Kind, Library};
use crate::pictures::{self, Picture};
use crate::ui::fields::{self, Renamed};
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, Id, Rect, Sense, pos2, vec2};
use game::world::{Look, Transform};
use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime};

/// How often the folder is looked at again.
const LOOK_EVERY: Duration = Duration::from_secs(1);
/// The most pixels a picture's side may have to be shown.
pub(super) const PICTURE_MOST: u32 = 8192;
/// A thumbnail's side, in pixels.
const THUMBNAIL: u32 = 96;

/// A Library tile being dragged: towards the view to place it (a picture
/// or a tile map), or onto a folder to move it there (anything).
#[derive(Debug, Clone)]
pub(super) struct Dragged {
    /// Its ID, if it has one (a folder doesn't).
    pub(super) id: Option<AssetId>,
    pub(super) name: String,
    pub(super) kind: Kind,
    /// Its place in the Library.
    pub(super) path: String,
}

impl Dragged {
    /// The file `entry`, dragged.
    pub(super) fn of(entry: &Entry) -> Self {
        Self {
            id: entry.id,
            name: entry.stem().to_string(),
            kind: entry.kind,
            path: entry.path.clone(),
        }
    }
}

/// What the Library remembers between frames.
#[derive(Default)]
pub(super) struct LibraryPanel {
    /// The folder looked into, with `/` between folders; empty for the
    /// top.
    pub(super) folder: String,
    /// The tile picked.
    pub(super) picked: Option<String>,
    /// Whether New code starts the file with an example to work from
    /// (the right-click menu's With an example), rather than empty.
    pub(super) code_example: bool,
    /// A new file's name being asked for, before it's made.
    pub(super) naming: Option<super::new_files::Naming>,
    /// A picture clicked in the Library, shown in Properties while nothing
    /// in the level is picked (its place in the Library).
    pub(super) shown: Option<String>,
    /// The tile being renamed, what's typed, and whether it started this
    /// frame.
    pub(super) renaming: Option<(String, String, bool)>,
    /// When the folder was last looked at.
    looked: Option<Instant>,
    /// The look over the folder running on a thread of its own, if one is.
    looking: Option<std::sync::mpsc::Receiver<crate::library::Walk>>,
    /// Pictures' thumbnails, by ID, with when their file last changed.
    thumbnails: HashMap<AssetId, (egui::TextureHandle, Option<SystemTime>)>,
    /// Pictures whole, for drawing their pieces: by ID, with their size
    /// and when their file last changed.
    whole: HashMap<AssetId, (egui::TextureHandle, [u32; 2], Option<SystemTime>)>,
}

impl LibraryPanel {
    /// Lets go of the pictures on the graphics card, to be read again.
    pub(super) fn forget_pictures(&mut self) {
        self.thumbnails.clear();
        self.whole.clear();
    }
}

impl Editor {
    /// Looks at the Library's folder again once a second; pictures that
    /// changed are shown anew.
    pub(super) fn keep_library_current(&mut self, ctx: &egui::Context) {
        let Some(library) = &mut self.library else {
            return;
        };
        // Look again even while nothing on screen moves, so a file added
        // outside shows without the mouse having to move first.
        ctx.request_repaint_after(LOOK_EVERY);
        let due = self
            .library_panel
            .looked
            .is_none_or(|at| at.elapsed() >= LOOK_EVERY);
        if !due {
            return;
        }
        // The folder is looked over on a thread of its own, so a big one
        // never makes the editor stutter; what it found is taken in on a
        // later frame, and only when something changed.
        let changes = match self.library_panel.looking.as_ref().map(|r| r.try_recv()) {
            Some(Ok(walk)) => {
                self.library_panel.looking = None;
                library.take_in(walk)
            }
            Some(Err(std::sync::mpsc::TryRecvError::Empty)) => {
                ctx.request_repaint_after(Duration::from_millis(50));
                return;
            }
            Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => {
                self.library_panel.looking = None;
                return;
            }
            None => {
                let (send, receive) = std::sync::mpsc::channel();
                let root = library.root().to_path_buf();
                let since = library.revision();
                std::thread::spawn(move || {
                    let _ = send.send(Library::walk_folder(&root, since));
                });
                self.library_panel.looking = Some(receive);
                return;
            }
        };
        self.library_panel.looked = Some(Instant::now());
        let touched = !changes.is_empty();
        if touched {
            // A picture may have changed size, or been cut again.
            self.sights_stamp += 1;
        }
        self.show_files_anew(&changes.changed);
        let Some(library) = &self.library else {
            return;
        };
        // A clips file gone or back: read them again as they're needed.
        if !changes.removed.is_empty() || !changes.added.is_empty() {
            self.clips_files.clear();
            self.skeleton_files.clear();
        }
        for (from, to) in &changes.moved {
            if self.library_panel.folder == *from {
                self.library_panel.folder = to.clone();
            }
        }
        if !library
            .at(&self.library_panel.folder)
            .is_some_and(|e| e.kind == Kind::Folder)
        {
            self.library_panel.folder.clear();
        }
        for (from, to) in &changes.moved {
            self.follow_first_level(from, to);
        }
        if touched {
            self.follow_table_files();
            self.follow_screen_file();
            self.follow_clips_file();
            let changed = changes.changed.clone();
            self.follow_tile_files(&changed);
            self.follow_copy_files(&changed);
        }
    }

    /// Lets go of what was read from the files `changed`, so they're read
    /// again as they're shown.
    pub(super) fn show_files_anew(&mut self, changed: &[AssetId]) {
        for id in changed {
            if let (Some((Some(old), _)), Some(renderer)) =
                (self.pictures.remove(id.as_str()), &mut self.renderer)
            {
                super::palettes::forget_picture(renderer, &mut self.recoloured, old);
            }
            self.clips_files.remove(id.as_str());
            self.skeleton_files.remove(id.as_str());
            self.library_panel.thumbnails.remove(id);
            self.library_panel.whole.remove(id);
        }
    }

    /// Shows the folder at `root` in the Library, if it isn't already.
    pub(super) fn show_folder(&mut self, root: &std::path::Path) {
        if self.library.as_ref().is_some_and(|l| l.root() == root) {
            return;
        }
        self.show_library(Library::open(root));
    }

    /// Shows `library`, letting go of all that was the last one's.
    pub(super) fn show_library(&mut self, library: Library) {
        self.library = Some(library);
        self.library_panel = LibraryPanel::default();
        self.library_panel.looked = Some(Instant::now());
        for (old, _) in std::mem::take(&mut self.pictures).into_values() {
            if let (Some(old), Some(renderer)) = (old, &mut self.renderer) {
                super::palettes::forget_picture(renderer, &mut self.recoloured, old);
            }
        }
        self.recoloured.clear();
        self.clips_files.clear();
        self.skeleton_files.clear();
        self.models = super::model_files::ModelFiles::default();
        self.sights_stamp += 1;
        self.clips_page = None;
        self.skeleton_page = None;
        self.tile_map_page = None;
        // Another project's effects aren't this one's.
        self.effects = super::effects_tab::EffectsTab::default();
        self.sound_page = super::sound_page::SoundPage::default();
        self.placed_sounds.leave(&mut self.sounds);
        self.sounds.leave_project();
        self.moment_page = super::moment_page::MomentPage::default();
        self.material_page = super::material_page::MaterialPage::default();
        self.states_page = super::states_page::StatesPage::default();
        self.model_page = super::model_page::ModelPage::default();
        self.in_front = Front::Level;
        self.tables.clear();
        self.flows.clear();
        self.flow_cas = None;
        self.watching = super::flow_watch::Watching::default();
        // Its stops are at lines of its own files.
        self.stops = super::stops::Stops::default();
        // Left open, they'd be saved into this project.
        self.screen_page = None;
        self.screens_behind.clear();
        self.conversation_page = None;
        self.conversations_behind.clear();
        self.translations_page = None;
        self.picture_view = None;
        self.sheet_page = None;
        self.code_page = None;
        self.in_front = Front::Level;
    }

    /// Draws the Library over `area`, under the bottom panel's bar.
    pub(super) fn library_panel(&mut self, ui: &mut egui::Ui, area: Rect) {
        // Clicked in, the Library has the Delete key: it deletes the picked
        // file or folder (to the Recycle Bin), as its menu's Delete does.
        self.claim_keys(ui, area, KeysOn::Library);
        if self.delete_key_on(ui, KeysOn::Library)
            && let Some(picked) = self.library_panel.picked.clone()
        {
            self.delete_file(&picked);
        }
        self.library_room = area;
        let Some(library) = &self.library else {
            let mut room =
                ui.new_child(egui::UiBuilder::new().max_rect(area.shrink(size::ROW_PAD)));
            widgets::sentence(
                &mut room,
                "The Library shows the files in the level's folder. Save the level or open one, or choose a folder.",
            );
            room.add_space(size::GAP);
            if widgets::plain(&mut room, "Choose a folder…").clicked() {
                self.file_window.ask(
                    crate::level_file::Purpose::Folder,
                    "",
                    crate::level_file::EXTENSION,
                );
            }
            return;
        };
        let folders = Rect::from_min_max(
            area.min,
            pos2(area.left() + size::LIBRARY_FOLDERS_W, area.bottom()),
        );
        let tiles = Rect::from_min_max(pos2(folders.right() + size::LINE, area.top()), area.max);
        ui.painter().vline(
            folders.right() + 0.5,
            area.y_range(),
            egui::Stroke::new(size::LINE, colour::LINE),
        );
        let mut open_folder: Option<String> = None;
        let mut folder_drop: Option<(String, String)> = None;
        let mut folder_new = false;
        let root_name = library.root().file_name().map_or_else(
            || library.root().display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        let mut left = ui.new_child(egui::UiBuilder::new().max_rect(folders));
        left.set_clip_rect(folders);
        egui::ScrollArea::vertical()
            .id_salt("library folders")
            .auto_shrink([false, false])
            .show(&mut left, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let mut rows: Vec<(String, String, usize)> =
                    vec![(String::new(), root_name.clone(), 0)];
                rows.extend(
                    library
                        .entries()
                        .iter()
                        .filter(|e| e.kind == Kind::Folder)
                        .map(|e| {
                            (
                                e.path.clone(),
                                e.name().to_string(),
                                e.path.matches('/').count() + 1,
                            )
                        }),
                );
                for (path, name, depth) in rows {
                    let front = path == self.library_panel.folder;
                    let (row, _) = crate::ui::frame::folder_row(ui, &name, depth, front, None, "");
                    if row.clicked() {
                        open_folder = Some(path.clone());
                    }
                    // A folder row takes what's dragged onto it too.
                    if let Some(dragged) = egui::DragAndDrop::payload::<Dragged>(ui.ctx())
                        && dragged.path != path
                        && row.contains_pointer()
                    {
                        ui.painter().rect_stroke(
                            row.rect.shrink(1.0),
                            3.0,
                            egui::Stroke::new(1.0, colour::ACCENT),
                            egui::StrokeKind::Inside,
                        );
                        if ui.input(|i| i.pointer.any_released()) {
                            egui::DragAndDrop::clear_payload(ui.ctx());
                            folder_drop = Some((dragged.path.clone(), path.clone()));
                        }
                    }
                    row.context_menu(|ui| {
                        ui.set_width(size::FILE_MENU_W);
                        if widgets::menu_row_icon(
                            ui,
                            Icon::Library,
                            colour::KIND_FOLDER,
                            "New folder",
                            "",
                        )
                        .clicked()
                        {
                            open_folder = Some(path.clone());
                            folder_new = true;
                            ui.close();
                        }
                    });
                }
            });
        let inside: Vec<Entry> = library
            .inside(&self.library_panel.folder)
            .cloned()
            .collect();
        let head = Rect::from_min_size(tiles.min, vec2(tiles.width(), size::LIBRARY_HEAD_H));
        let trail = if self.library_panel.folder.is_empty() {
            root_name.clone()
        } else {
            format!(
                "{root_name} › {}",
                self.library_panel.folder.replace('/', " › ")
            )
        };
        let head_room = head.shrink2(vec2(size::ROW_PAD, 0.0));
        widgets::words(
            ui,
            head_room,
            Align2::LEFT_CENTER,
            &trail,
            text::row(),
            colour::TEXT_PRIMARY,
        );
        let count = match inside.len() {
            1 => "1 item".to_string(),
            n => format!("{n} items"),
        };
        widgets::words(
            ui,
            head_room,
            Align2::RIGHT_CENTER,
            &count,
            text::row(),
            colour::TEXT_META,
        );
        let grid = Rect::from_min_max(pos2(tiles.left(), head.bottom()), tiles.max);
        let mut right =
            ui.new_child(egui::UiBuilder::new().max_rect(grid.shrink2(vec2(size::ROW_PAD, 0.0))));
        right.set_clip_rect(grid);
        let mut opened: Option<Entry> = None;
        let mut placed: Option<Entry> = None;
        let mut make_clips: Option<String> = None;
        let mut sheet: Option<String> = None;
        let mut sprite: Option<String> = None;
        let mut made_sound: Option<String> = None;
        let mut renamed: Option<(String, String)> = None;
        let mut deleted: Option<String> = None;
        let mut duplicated: Option<String> = None;
        let mut moved: Option<(String, String)> = None;
        let mut asked_new: Option<super::new_files::NewFile> = None;
        let room = ui.interact(grid, ui.id().with("library room"), Sense::click());
        egui::ScrollArea::vertical()
            .id_salt("library tiles")
            .auto_shrink([false, false])
            .show(&mut right, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing =
                        vec2(size::LIBRARY_TILE_GAP, size::LIBRARY_TILE_GAP);
                    if inside.is_empty() {
                        widgets::sentence(ui, "Nothing in this folder yet.");
                    }
                    for entry in &inside {
                        let outcome = self.tile(ui, entry);
                        match outcome {
                            TileOutcome::Open => opened = Some(entry.clone()),
                            TileOutcome::Place => placed = Some(entry.clone()),
                            TileOutcome::MakeClips => make_clips = Some(entry.path.clone()),
                            TileOutcome::Sheet => sheet = Some(entry.path.clone()),
                            TileOutcome::Sprite => sprite = Some(entry.path.clone()),
                            TileOutcome::MadeSound => made_sound = Some(entry.path.clone()),
                            TileOutcome::Renamed(name) => {
                                renamed = Some((entry.path.clone(), name))
                            }
                            TileOutcome::Delete => deleted = Some(entry.path.clone()),
                            TileOutcome::Duplicate => duplicated = Some(entry.path.clone()),
                            TileOutcome::MoveHere(what) => moved = Some((what, entry.path.clone())),
                            TileOutcome::Nothing => {}
                        }
                    }
                });
            });
        // The room round the tiles: a right-click makes a folder. Made
        // under the tiles, so a tile's own menu wins over it.
        let mut import_here = false;
        room.context_menu(|ui| {
            ui.set_width(size::FILE_MENU_W);
            if widgets::menu_row(ui, "Import…", "").clicked() {
                import_here = true;
                ui.close();
            }
            widgets::menu_line(ui);
            for new in super::new_files::NewFile::ALL {
                let kind = new.kind();
                let label = format!("New {}", new.word());
                if widgets::menu_row_icon(ui, kind_icon(kind), kind_colour(kind), &label, "")
                    .clicked()
                {
                    asked_new = Some(new);
                    ui.close();
                }
            }
            // Whether New code starts with an example: kept until changed.
            crate::ui::fields::checkbox_row(
                ui,
                "With an example",
                &mut self.library_panel.code_example,
            );
        });
        if import_here {
            self.ask_import(Some(self.library_panel.folder.clone()));
        }
        if let Some(path) = open_folder {
            self.library_panel.folder = path;
        }
        let moved = moved.or(folder_drop);
        if folder_new {
            asked_new = Some(super::new_files::NewFile::Folder);
        }
        // Asked for in the Library: made in the folder it shows.
        if let Some(new) = asked_new {
            let folder = self.library_panel.folder.clone();
            self.ask_name_in(new, folder, new.first_name());
        }
        if let Some(path) = deleted {
            self.delete_file(&path);
        }
        if let Some(path) = duplicated {
            self.duplicate_file(&path);
        }
        if let Some((what, into)) = moved {
            self.move_file(&what, &into);
        }
        if let Some(path) = make_clips {
            self.make_clips(&path);
        }
        if let Some(path) = made_sound {
            self.sound_from(&path);
        }
        if let Some(path) = sprite {
            self.new_sprite_of(&path);
        }
        if let Some(path) = sheet {
            self.new_sheet_of(&path);
        }
        if let Some((path, name)) = renamed {
            self.rename_file(&path, &name);
        }
        if let Some(entry) = placed {
            let place = self.new_place3();
            self.place_model(&Dragged::of(&entry), place);
        }
        if let Some(entry) = opened {
            self.open_entry(&entry);
        }
    }

    /// Opens a file of the Library as its kind is opened: a folder shown,
    /// a level opened, a picture cut, clips opened on their page. From a
    /// double-click here, or the search.
    /// Makes an entity file in the folder asked for, one empty
    /// entity named Entity (Entity 2.centity if Entity.centity is taken), and
    /// opens it to be built, unless the level has unsaved changes to ask
    /// about first.
    pub(super) fn new_entity_file(&mut self, stem: &str, template: super::templates::Template) {
        if let Some((full, _)) = self.write_entity_file(stem, template) {
            self.leave(super::Leaving::Level(full));
        }
    }

    /// Makes the entity file `stem` from `template` and places a copy of it
    /// in the middle of the view, picked: Create › Entity's templates.
    pub(super) fn place_new_entity(&mut self, stem: &str, template: super::templates::Template) {
        if let Some((_, path)) = self.write_entity_file(stem, template) {
            self.place_made(stem, Kind::Entity, path);
        }
    }

    /// Places a copy of the saved entity just made at `path` (its place in
    /// the Library) in the middle of the view, picked.
    fn place_made(&mut self, stem: &str, kind: Kind, path: String) {
        let id = self
            .library
            .as_ref()
            .and_then(|l| l.at(&path))
            .and_then(|e| e.id);
        let dragged = Dragged {
            id,
            name: stem.to_string(),
            kind,
            path,
        };
        self.place_copy(&dragged, self.camera.centre);
    }

    /// Makes the sprite file `stem`, with no picture yet, in the folder
    /// asked for, and opens it: the Library's New › Sprite.
    pub(super) fn new_sprite_file(&mut self, stem: &str) {
        let folder = self.new_file_folder();
        if let Some((full, _)) = self.write_sprite_file(stem, &folder, game::world::NO_PICTURE) {
            self.leave(super::Leaving::Level(full));
        }
    }

    /// Makes the sprite file `stem`, with no picture yet, and places a copy
    /// of it in the middle of the view: Create › Sprite on the ribbon.
    pub(super) fn place_new_sprite(&mut self, stem: &str) {
        let folder = self.new_file_folder();
        if let Some((_, path)) = self.write_sprite_file(stem, &folder, game::world::NO_PICTURE) {
            self.place_made(stem, Kind::Sprite, path);
        }
    }

    /// Makes a sprite showing the picture at `picture` (its place in the
    /// Library), named after it, in the sprites' folder, and opens it with
    /// its Atlas: a picture's Create sprite.
    pub(super) fn new_sprite_of(&mut self, picture: &str) {
        let Some(entry) = self.library.as_ref().and_then(|l| l.at(picture)).cloned() else {
            return;
        };
        let Some(id) = entry.id else {
            return;
        };
        let folder = self.home_folder(Kind::Sprite);
        let stem = super::piece_names::code_name(entry.stem());
        let stem = (1..)
            .map(|n| match n {
                1 => stem.clone(),
                n => format!("{stem}{n}"),
            })
            .find(|stem| {
                let name = format!("{stem}.{}", crate::level_file::SPRITE_EXTENSION);
                !self.name_taken(&name, &folder)
            })
            .unwrap_or_default();
        if let Some((full, _)) = self.write_sprite_file(&stem, &folder, id.as_str()) {
            self.leave(super::Leaving::Level(full.clone()));
            // Opened, its Atlas next, to cut out the shape it shows.
            if self.path.as_deref() == Some(full.as_path()) {
                self.atlas_asked = self
                    .world
                    .iter()
                    .find(|(_, e)| e.parent().is_none())
                    .map(|(id, _)| id);
            }
        }
    }

    /// Writes the sprite file `stem` in `folder`, showing `picture` (by its
    /// ID): its full path and its place in the Library, or nothing (said).
    fn write_sprite_file(
        &mut self,
        stem: &str,
        folder: &str,
        picture: &str,
    ) -> Option<(std::path::PathBuf, String)> {
        let library = self.library.as_mut()?;
        let name = format!("{stem}.{}", crate::level_file::SPRITE_EXTENSION);
        let full = library.root().join(folder).join(&name);
        if let Err(why) = crate::level_file::save(&full, &sprite_world(stem, picture)) {
            self.message = Some(format!("Couldn't make {name}: {why}"));
            return None;
        }
        library.rescan();
        let path = if folder.is_empty() {
            name
        } else {
            format!("{folder}/{name}")
        };
        Some((full, path))
    }

    /// Writes the entity file `stem` from `template` in the folder asked
    /// for: its full path and its place in the Library, or nothing (said).
    fn write_entity_file(
        &mut self,
        stem: &str,
        template: super::templates::Template,
    ) -> Option<(std::path::PathBuf, String)> {
        if template.needs_player_tag() {
            self.keep_tag(super::templates::PLAYER_TAG);
        }
        let folder = self.new_file_folder();
        let in_3d = self.in_3d();
        let library = self.library.as_mut()?;
        let extension = crate::level_file::ENTITY_EXTENSION;
        let name = format!("{stem}.{extension}");
        let full = library.root().join(&folder).join(&name);
        let module = crate::code::module_name(stem);
        let mut world = template.world(stem, &module);
        if in_3d {
            let ids: Vec<_> = world.iter().map(|(id, _)| id).collect();
            for id in ids {
                if let Some(entity) = world.get_mut(id) {
                    entity.in3d = Some(Box::default());
                }
            }
        }
        let code = template.code(&module);
        if let Err(why) = crate::level_file::save_with_built_in(&full, &world, code.as_deref()) {
            self.message = Some(format!("Couldn't make {name}: {why}"));
            return None;
        }
        library.rescan();
        let path = if folder.is_empty() {
            name
        } else {
            format!("{folder}/{name}")
        };
        Some((full, path))
    }

    pub(super) fn open_entry(&mut self, entry: &Entry) {
        match entry.kind {
            Kind::Folder => {
                self.library_panel.folder = entry.path.clone();
                self.bottom_tab = super::BottomTab::Library;
                self.drawer_open = true;
            }
            Kind::Level | Kind::Entity | Kind::Sprite => {
                if let Some(library) = &self.library {
                    let full = library.full_path(entry);
                    self.leave(super::Leaving::Level(full));
                }
            }
            Kind::Picture => self.open_picture(&entry.path),
            Kind::Sheet => self.open_sheet(&entry.path),
            Kind::Clips => self.open_clips(&entry.path),
            Kind::Table => self.open_table(&entry.path),
            Kind::Screen => self.open_screen(&entry.path),
            Kind::Conversation => self.open_conversation(&entry.path),
            Kind::Code => self.open_code(&entry.path),
            Kind::Flow => self.open_flow(&entry.path),
            Kind::Skeleton => self.open_skeleton(&entry.path),
            Kind::Effect => self.open_effect(&entry.path),
            Kind::TileMap => self.open_tile_map(&entry.path),
            Kind::Sound => self.play_sound_file(&entry.path),
            Kind::MadeSound => self.open_sound(&entry.path),
            Kind::Moment => self.open_moment(&entry.path),
            Kind::Material => self.open_material_file(&entry.path),
            Kind::Look => self.wear_look_file(&entry.path),
            Kind::States => self.open_states_file(&entry.path),
            Kind::Model => self.open_model(&entry.path),
            Kind::ModelPart | Kind::Project | Kind::Font | Kind::Lines | Kind::Other => {
                // Shown in the Library, picked.
                self.library_panel.folder = entry
                    .path
                    .rsplit_once('/')
                    .map(|(folder, _)| folder.to_string())
                    .unwrap_or_default();
                self.library_panel.picked = Some(entry.path.clone());
                self.bottom_tab = super::BottomTab::Library;
                self.drawer_open = true;
            }
        }
    }

    /// One tile: picked by a click, opened by a double-click, renamed
    /// from its right-click menu, dragged if it's a picture.
    fn tile(&mut self, ui: &mut egui::Ui, entry: &Entry) -> TileOutcome {
        let tile = vec2(
            size::LIBRARY_TILE,
            size::LIBRARY_TILE + size::LIBRARY_TILE_WORDS,
        );
        let (rect, response) = ui.allocate_exact_size(tile, Sense::click_and_drag());
        let picked = self.library_panel.picked.as_deref() == Some(entry.path.as_str());
        let square = Rect::from_min_size(rect.min, vec2(size::LIBRARY_TILE, size::LIBRARY_TILE));
        widgets::tile_back(ui, square, picked, response.hovered());
        let is_model = entry.kind == Kind::Model;
        let is_material = entry.kind == Kind::Material;
        let thumbnail = if is_model {
            self.model_picture(ui.ctx(), entry).map(|t| (t, [1, 1]))
        } else if is_material {
            self.material_ball(entry).map(|t| (t, [1, 1]))
        } else {
            let is_picture = entry.kind.is_picture();
            is_picture
                .then(|| self.thumbnail(ui.ctx(), entry))
                .flatten()
        };
        match thumbnail {
            Some((texture, [w, h])) => {
                let room = square.shrink(size::GAP);
                let fit = (room.width() / w as f32).min(room.height() / h as f32);
                let shown = Rect::from_center_size(room.center(), vec2(w as f32, h as f32) * fit);
                egui::Image::new((texture, shown.size()))
                    .texture_options(if is_model || is_material {
                        egui::TextureOptions::LINEAR
                    } else {
                        egui::TextureOptions::NEAREST
                    })
                    .paint_at(ui, shown);
            }
            None => {
                let icon = kind_icon(entry.kind);
                let spot = Rect::from_center_size(
                    square.center(),
                    vec2(size::LIBRARY_ICON, size::LIBRARY_ICON),
                );
                icons::icon(ui.painter(), spot, icon, kind_colour(entry.kind));
            }
        }
        let name_row = Rect::from_min_size(
            pos2(rect.left(), square.bottom() + 2.0),
            vec2(rect.width(), 16.0),
        );
        let kind_row = Rect::from_min_size(
            pos2(rect.left(), name_row.bottom()),
            vec2(rect.width(), 14.0),
        );
        let renaming =
            matches!(&self.library_panel.renaming, Some((path, ..)) if *path == entry.path);
        let mut outcome = TileOutcome::Nothing;
        if renaming {
            if let Some((_, typed, first)) = &mut self.library_panel.renaming {
                let field = name_row.expand2(vec2(2.0, 2.0));
                let answer = fields::rename_in(
                    ui,
                    field,
                    Id::new(("rename file", &entry.path)),
                    entry.name(),
                    typed,
                    *first,
                );
                *first = false;
                match answer {
                    Renamed::Typing => {}
                    Renamed::Leave => self.library_panel.renaming = None,
                    Renamed::Keep(name) => {
                        self.library_panel.renaming = None;
                        outcome = TileOutcome::Renamed(name);
                    }
                }
            }
        } else {
            let shown = shortened(ui, entry.name(), rect.width());
            let ink = if picked {
                colour::TEXT_EMPHASIS
            } else {
                colour::TEXT_BODY
            };
            widgets::words(
                ui,
                name_row,
                Align2::LEFT_CENTER,
                &shown,
                text::tile_name(),
                ink,
            );
        }
        let dot = Rect::from_center_size(
            pos2(kind_row.left() + 3.5, kind_row.center().y),
            vec2(7.0, 7.0),
        );
        ui.painter().rect_filled(dot, 2.0, kind_colour(entry.kind));
        let kind_words = Rect::from_min_max(pos2(dot.right() + 4.0, kind_row.top()), kind_row.max);
        widgets::words_cut(
            ui,
            kind_words,
            Align2::LEFT_CENTER,
            entry.kind.word(),
            text::tile_name(),
            colour::TEXT_META,
        );
        if response.clicked() {
            self.library_panel.picked = Some(entry.path.clone());
            // A picture clicked shows in Properties, the level's pick let
            // go; anything else leaves Properties as it is.
            if entry.kind == Kind::Picture {
                self.library_panel.shown = Some(entry.path.clone());
                self.selection.clear();
            }
        }
        if response.double_clicked() {
            outcome = TileOutcome::Open;
        }
        if response.drag_started_by(egui::PointerButton::Primary) {
            egui::DragAndDrop::set_payload(ui.ctx(), Dragged::of(entry));
        }
        // A folder takes what's dragged onto it.
        if entry.kind == Kind::Folder
            && let Some(dragged) = egui::DragAndDrop::payload::<Dragged>(ui.ctx())
            && dragged.path != entry.path
            && response.contains_pointer()
        {
            ui.painter().rect_stroke(
                rect,
                egui::CornerRadius::same(size::radius::CARD),
                egui::Stroke::new(2.0, colour::ACCENT),
                egui::StrokeKind::Inside,
            );
            if ui.input(|i| i.pointer.any_released()) {
                egui::DragAndDrop::clear_payload(ui.ctx());
                outcome = TileOutcome::MoveHere(dragged.path.clone());
            }
        }
        response.on_hover_text(&entry.path).context_menu(|ui| {
            ui.set_width(size::FILE_MENU_W);
            self.library_panel.picked = Some(entry.path.clone());
            let open = match entry.kind {
                Kind::Folder => Some("Open the folder"),
                Kind::Level => Some("Open the level"),
                Kind::Entity => Some("Open the entity"),
                Kind::Sprite => Some("Open the sprite"),
                Kind::Picture => Some("Open the picture"),
                Kind::Sheet => Some("Open the sprite sheet"),
                Kind::Clips => Some("Open the animations"),
                Kind::Table => Some("Open the table"),
                Kind::Screen => Some("Open the screen"),
                Kind::Code => Some("Open code"),
                Kind::Flow => Some("Open the flow"),
                Kind::TileMap => Some("Open its tiles, or drag it into the level to paint with it"),
                Kind::Skeleton => Some("Open the skeleton"),
                Kind::Effect => Some("Open the effect"),
                Kind::Sound => Some("Play the sound"),
                Kind::MadeSound => Some("Open the sound"),
                Kind::Moment => Some("Open the moment"),
                Kind::Material => Some("Open the material"),
                Kind::Look => Some("Give the level this look"),
                Kind::States => Some("Open the page"),
                Kind::Model => Some("Open the model"),
                Kind::ModelPart | Kind::Project | Kind::Font | Kind::Lines | Kind::Other => None,
                Kind::Conversation => Some("Open the conversation"),
            };
            if let Some(open) = open
                && widgets::menu_row(ui, open, "").clicked()
            {
                outcome = TileOutcome::Open;
                ui.close();
            }
            if is_model && widgets::menu_row(ui, "Place it in the level", "").clicked() {
                outcome = TileOutcome::Place;
                ui.close();
            }
            if entry.kind == Kind::Sound
                && widgets::menu_row(ui, "Make a sound from it", "").clicked()
            {
                outcome = TileOutcome::MadeSound;
                ui.close();
            }
            if entry.kind == Kind::Picture && widgets::menu_row(ui, "Create sprite", "").clicked() {
                outcome = TileOutcome::Sprite;
                ui.close();
            }
            if entry.kind == Kind::Picture
                && widgets::menu_row(ui, "Create sprite sheet", "").clicked()
            {
                outcome = TileOutcome::Sheet;
                ui.close();
            }
            // A cut picture's pieces, which are a clip's frames, are its sheet's.
            let has_frames = matches!(entry.kind, Kind::Picture | Kind::Sheet);
            if has_frames && widgets::menu_row(ui, "Make animations", "").clicked() {
                outcome = TileOutcome::MakeClips;
                ui.close();
            }
            if widgets::menu_row(ui, "Rename", "").clicked() {
                self.library_panel.renaming =
                    Some((entry.path.clone(), entry.name().to_string(), true));
                ui.close();
            }
            if entry.kind != Kind::Folder && widgets::menu_row(ui, "Duplicate", "").clicked() {
                outcome = TileOutcome::Duplicate;
                ui.close();
            }
            if widgets::menu_row(ui, "Delete", "Delete").clicked() {
                outcome = TileOutcome::Delete;
                ui.close();
            }
        });
        outcome
    }

    /// A picture's thumbnail and its size, made the first time it's shown
    /// and again when its file changes.
    /// The thumbnail of each of `choices` (a picture's key and name), in
    /// their order: none for one with nothing to see, such as No picture.
    pub(super) fn picture_thumbs(
        &mut self,
        ctx: &egui::Context,
        choices: &[(String, String)],
    ) -> Vec<Option<(egui::TextureId, [u32; 2])>> {
        choices
            .iter()
            .map(|(key, _)| {
                let id = AssetId::parse(key)?;
                let entry = self.library.as_ref()?.get(&id)?.clone();
                self.thumbnail(ctx, &entry)
            })
            .collect()
    }

    fn thumbnail(
        &mut self,
        ctx: &egui::Context,
        entry: &Entry,
    ) -> Option<(egui::TextureId, [u32; 2])> {
        let id = entry.id.as_ref()?;
        let modified = self.library.as_ref()?.pixels_modified(entry);
        if let Some((texture, when)) = self.library_panel.thumbnails.get(id)
            && *when == modified
        {
            let [w, h] = texture.size();
            return Some((texture.id(), [w as u32, h as u32]));
        }
        let full = self.library.as_ref()?.pixels_path(entry);
        let picture = read_picture(&full).ok()?;
        let small = if picture.width().max(picture.height()) > THUMBNAIL {
            image::imageops::thumbnail(
                &picture,
                THUMBNAIL,
                THUMBNAIL * picture.height() / picture.width().max(1),
            )
        } else {
            picture
        };
        let size = [small.width() as usize, small.height() as usize];
        let image = egui::ColorImage::from_rgba_unmultiplied(size, small.as_raw());
        let texture = ctx.load_texture(
            format!("thumbnail {}", id.as_str()),
            image,
            egui::TextureOptions::NEAREST,
        );
        let shown = (texture.id(), [size[0] as u32, size[1] as u32]);
        self.library_panel
            .thumbnails
            .insert(*id, (texture, modified));
        Some(shown)
    }

    /// Shows the file at `path` in the Library, picked, its folder open.
    pub(super) fn show_in_library(&mut self, path: &str) {
        self.library_panel.folder = path
            .rsplit_once('/')
            .map_or(String::new(), |(folder, _)| folder.to_string());
        self.library_panel.picked = Some(path.to_string());
        self.bottom_tab = super::BottomTab::Library;
    }

    /// The folder the Library is showing, with `/` between folders; empty
    /// for the top.
    pub(super) fn library_folder(&self) -> &str {
        &self.library_panel.folder
    }

    /// The picture with `id` whole, for drawing its pieces in the
    /// interface, and its size: made the first time and when it changes.
    pub(super) fn full_texture(
        &mut self,
        ctx: &egui::Context,
        id: &AssetId,
    ) -> Option<(egui::TextureId, [u32; 2])> {
        let library = self.library.as_ref()?;
        let entry = library.get(id)?;
        let modified = library.pixels_modified(entry);
        if let Some((texture, size, when)) = self.library_panel.whole.get(id)
            && *when == modified
        {
            return Some((texture.id(), *size));
        }
        let picture = read_picture_with(
            &library.pixels_path(entry),
            &mut self.open_sheets.borrow_mut(),
        )
        .ok()?;
        let size = [picture.width(), picture.height()];
        let texture = ctx.load_texture(
            format!("whole {}", id.as_str()),
            egui::ColorImage::from_rgba_unmultiplied(
                [size[0] as usize, size[1] as usize],
                picture.as_raw(),
            ),
            egui::TextureOptions::NEAREST,
        );
        let shown = (texture.id(), size);
        self.library_panel
            .whole
            .insert(*id, (texture, size, modified));
        Some(shown)
    }

    /// Renames the file or folder at `path` to `name` (with its
    /// extension), saying so: every page open on it follows. Its new
    /// place, if it was renamed.
    pub(super) fn rename_file(&mut self, path: &str, name: &str) -> Option<String> {
        let in_3d = self.in_3d();
        let library = self.library.as_mut()?;
        let from_full = library.root().join(path);
        let material = library
            .at(path)
            .filter(|entry| in_3d && entry.kind == Kind::Material)
            .and_then(|entry| Some((entry.stem().to_string(), entry.id?.as_str().to_string())));
        match library.rename(path, name) {
            Ok(to) => {
                let to_full = library.root().join(&to);
                self.follow_move(&from_full, &to_full);
                self.follow_table_move(path, &to);
                self.follow_file_in_tables(path, &to);
                self.follow_flow_path(path, &to);
                self.follow_first_level(path, &to);
                if super::flow_files::is_flow(path) {
                    self.follow_flow_rename(path, &to);
                }
                if self.library_panel.picked.as_deref() == Some(path) {
                    self.library_panel.picked = Some(to.clone());
                }
                self.message = Some(format!("Renamed to {}", name.trim()));
                if let Some((was, key)) = material {
                    self.follow_material_file(&was, &key);
                }
                Some(to)
            }
            Err(why) => {
                self.message = Some(format!("Couldn't rename it: {why}"));
                None
            }
        }
    }

    /// Copies the file at `path` beside it, saying so; the copy's place.
    pub(super) fn duplicate_file(&mut self, path: &str) -> Option<String> {
        // A tile map open with changes is copied as its page shows it.
        if self
            .tile_map_page
            .as_ref()
            .is_some_and(|p| p.unsaved && p.path == path)
        {
            self.save_tile_map();
        }
        let library = self.library.as_mut()?;
        match library.duplicate(path) {
            Ok(to) => {
                let name = to.rsplit('/').next().unwrap_or(&to).to_string();
                self.message = Some(format!("Made {name}"));
                self.library_panel.picked = Some(to.clone());
                // A copied tile map opens on its page, to be made into
                // something of its own.
                if library.at(&to).is_some_and(|e| e.kind == Kind::TileMap) {
                    self.open_tile_map(&to);
                    self.message = Some(format!("Made {name}, a copy to change"));
                }
                Some(to)
            }
            Err(why) => {
                self.message = Some(format!("Couldn't copy it: {why}"));
                None
            }
        }
    }

    /// Moves the file or folder at `path` to the Recycle Bin, saying so.
    /// An open level stays open, and is written again when saved.
    pub(super) fn delete_file(&mut self, path: &str) {
        let Some(library) = &mut self.library else {
            return;
        };
        let name = path.rsplit('/').next().unwrap_or(path).to_string();
        self.message = Some(match library.delete(path) {
            Ok(()) => {
                if self.library_panel.picked.as_deref() == Some(path) {
                    self.library_panel.picked = None;
                }
                format!("Moved {name} to the Recycle Bin")
            }
            Err(why) => format!("Couldn't delete {name}: {why}"),
        });
    }

    /// Moves the file or folder at `what` into the folder `into`, saying
    /// so. Every open tab follows if its file was what moved, or inside it.
    pub(super) fn move_file(&mut self, what: &str, into: &str) {
        let Some(library) = &mut self.library else {
            return;
        };
        let from_full = library.root().join(what);
        let name = what.rsplit('/').next().unwrap_or(what).to_string();
        let mut moved = None;
        self.message = Some(match library.move_into(what, into) {
            Ok(to) => {
                let to_full = library.root().join(&to);
                self.follow_move(&from_full, &to_full);
                self.follow_table_move(what, &to);
                self.follow_flow_path(what, &to);
                moved = Some(to.clone());
                self.library_panel.picked = Some(to);
                let place = if into.is_empty() {
                    "the top folder"
                } else {
                    into
                };
                format!("Moved {name} into {place}")
            }
            Err(why) => format!("Couldn't move {name}: {why}"),
        });
        if let Some(to) = moved {
            self.follow_first_level(what, &to);
        }
    }

    /// After a file or folder moved from `from` to `to`: the first level
    /// keeps being it, if it was that or inside it.
    fn follow_first_level(&mut self, from: &str, to: &str) {
        let Some(project) = &mut self.project else {
            return;
        };
        let main = &project.file.main;
        let rest = main.strip_prefix(from);
        let Some(rest) = rest.filter(|rest| rest.is_empty() || rest.starts_with('/')) else {
            return;
        };
        project.file.main = format!("{to}{rest}");
        if let Err(why) = project.save() {
            self.message = Some(format!("Couldn't keep the first level: {why}"));
        }
    }

    /// Places the picture `dragged` was dragged from at `place` in the
    /// world, as a new entity named after it, picked: one undo step.
    pub(super) fn place_picture(&mut self, dragged: &Dragged, place: [f32; 2]) {
        let Some(key) = &dragged.id else {
            return;
        };
        let name = selection::next_free_name(&self.world, &dragged.name);
        let name = if self.world.iter().any(|(_, e)| e.name == dragged.name) {
            name
        } else {
            dragged.name.clone()
        };
        let id = self.world.spawn(&name, Transform::at(place));
        if let Some(entity) = self.world.get_mut(id) {
            entity.look = Some(Look::new(key.as_str()));
        }
        let step = format!("Add {name}");
        self.commit(&step);
        self.selection.only(id);
        self.message = Some(step);
    }
}

/// A kind's colour: its dot under a tile, and its icon.
pub(super) fn kind_colour(kind: Kind) -> egui::Color32 {
    match kind {
        Kind::Folder => colour::KIND_FOLDER,
        Kind::Picture | Kind::Sheet => colour::KIND_PICTURE,
        Kind::Level => colour::KIND_LEVEL,
        Kind::Entity | Kind::Sprite => colour::KIND_ENTITY,
        Kind::Clips => colour::KIND_CLIPS,
        Kind::TileMap => colour::KIND_TILE_MAP,
        Kind::Table => colour::KIND_TABLE,
        Kind::Screen => colour::KIND_SCREEN,
        Kind::Skeleton => colour::KIND_SKELETON,
        Kind::Effect => colour::KIND_EFFECT,
        Kind::Sound => colour::SUCCESS,
        Kind::MadeSound => colour::KIND_SOUND,
        Kind::Moment => colour::KIND_MOMENT,
        Kind::Material => colour::KIND_MATERIAL,
        Kind::Look => colour::KIND_LOOK,
        Kind::States => colour::KIND_STATES,
        Kind::Code => colour::KIND_CODE,
        Kind::Flow => colour::KIND_FLOW,
        Kind::Project => colour::ACCENT,
        Kind::Conversation => colour::KIND_CONVERSATION,
        Kind::Model => colour::KIND_MODEL,
        Kind::Font | Kind::Lines | Kind::ModelPart | Kind::Other => colour::TEXT_META,
    }
}

/// A kind of file's icon, on its tile and in the New menu.
pub(super) fn kind_icon(kind: Kind) -> Icon {
    match kind {
        Kind::Folder => Icon::Library,
        Kind::Level => Icon::LevelFile,
        Kind::Entity => Icon::EntityFile,
        Kind::Sprite => Icon::Sprite,
        Kind::Clips => Icon::Clips,
        Kind::TileMap => Icon::TileMap,
        Kind::Table => Icon::Table,
        Kind::Screen => Icon::Rectangle,
        Kind::Skeleton => Icon::Bones,
        Kind::Effect => Icon::Sparkle,
        Kind::Sound | Kind::MadeSound => Icon::Sound,
        Kind::Moment => Icon::Moment,
        Kind::Material => Icon::Ball,
        Kind::Look => Icon::Contrast,
        Kind::States => Icon::State,
        Kind::Code => Icon::CodeFile,
        Kind::Flow => Icon::Flow,
        Kind::Project => Icon::Properties,
        Kind::Conversation => Icon::Talk,
        Kind::Sheet => Icon::TileMap,
        Kind::Model => Icon::Cube,
        Kind::Picture | Kind::Font | Kind::Lines | Kind::ModelPart | Kind::Other => Icon::TextFile,
    }
}

/// What a tile asked for.
enum TileOutcome {
    Nothing,
    Open,
    /// Put the model in the level.
    Place,
    MakeClips,
    /// Make a sprite sheet of the picture.
    Sheet,
    /// Make a sprite showing the picture.
    Sprite,
    /// Make a sound from the sound file.
    MadeSound,
    Renamed(String),
    /// Moved to the Recycle Bin.
    Delete,
    /// Copied beside itself.
    Duplicate,
    /// The file or folder at this place was dropped onto this folder.
    MoveHere(String),
}

/// `name` cut to fit `width` in a tile's words, ending with "…".
fn shortened(ui: &egui::Ui, name: &str, width: f32) -> String {
    if widgets::width_of(ui, name, text::tile_name()) <= width {
        return name.to_string();
    }
    let mut chars: Vec<char> = name.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let tried: String = chars.iter().collect::<String>() + "…";
        if widgets::width_of(ui, &tried, text::tile_name()) <= width {
            return tried;
        }
    }
    "…".to_string()
}

/// The PNG at `path`, read whole as red, green, blue and see-through
/// bytes, or why it can't be: not a picture, damaged, or bigger than
/// [`PICTURE_MOST`] pixels a side.
pub(crate) fn read_picture(path: &std::path::Path) -> Result<image::RgbaImage, String> {
    read_picture_with(path, &mut pictures::OpenSheets::default())
}

/// [`read_picture`], a finished game's sheet unpacked only once for all that
/// are read with the same `sheets`.
pub(super) fn read_picture_with(
    path: &std::path::Path,
    sheets: &mut pictures::OpenSheets,
) -> Result<image::RgbaImage, String> {
    let bytes = crate::files::read_bytes(path, crate::files::MOST_PICTURE)?;
    let damaged = || "it's damaged".to_string();
    match pictures::read(&bytes).ok_or_else(damaged)? {
        Picture::Png => read_picture_bytes(&bytes),
        Picture::Alone { size, kept, pixels } => {
            pictures::whole(size, kept, &pixels).ok_or_else(damaged)
        }
        Picture::OnSheet { sheet, at } => {
            let root = pack::root_of(path).ok_or_else(damaged)?;
            sheets.picture(&root, sheet, at)
        }
    }
}

/// [`read_picture`] on bytes already read.
pub(super) fn read_picture_bytes(bytes: &[u8]) -> Result<image::RgbaImage, String> {
    let reader =
        image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Png);
    let (w, h) = reader
        .into_dimensions()
        .map_err(|_| "it isn't a PNG picture".to_string())?;
    if w == 0 || h == 0 || w > PICTURE_MOST || h > PICTURE_MOST {
        return Err(format!(
            "it's {w} by {h} pixels; the most is {PICTURE_MOST} a side"
        ));
    }
    image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map(|p| p.to_rgba8())
        .map_err(|e| format!("it's damaged ({e})"))
}

/// A new sprite's file: one entity called `name` showing `picture`.
pub(super) fn sprite_world(name: &str, picture: &str) -> game::World {
    let mut world = game::World::default();
    let top = world.spawn(name, game::world::Transform::default());
    if let Some(entity) = world.get_mut(top) {
        entity.look = Some(game::world::Look::new(picture));
    }
    world
}

#[cfg(test)]
#[path = "library_panel_tests.rs"]
mod tests;
