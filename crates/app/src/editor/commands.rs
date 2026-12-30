//! What a key or a menu asks for (`Command`), the keys that ask it, and
//! doing it: undo and redo, adding, deleting and framing.

use super::doc_tabs::Front;
use super::{BottomTab, Editor, new_files, play, selection, steps};
use crate::level_file::{self, Purpose};
use eframe::egui::{self, Rect};
use game::world::{Transform, World};

/// How much of the view what's framed may take, each way.
pub(super) const FRAMED_SHARE: f32 = 0.6;

/// The middle of `points`, and the closest zoom step at which they fit in
/// [`FRAMED_SHARE`] of a picture `resolution` pixels at `per_unit` pixels
/// a unit; none for no points.
pub(super) fn framing(
    points: &[[f32; 2]],
    per_unit: f32,
    resolution: [u32; 2],
) -> Option<([f32; 2], f32)> {
    let first = *points.first()?;
    let (least, most) = points.iter().fold((first, first), |(l, m), p| {
        (
            [l[0].min(p[0]), l[1].min(p[1])],
            [m[0].max(p[0]), m[1].max(p[1])],
        )
    });
    let centre = [(least[0] + most[0]) / 2.0, (least[1] + most[1]) / 2.0];
    let size = [most[0] - least[0], most[1] - least[1]];
    let fits = |zoom: f32| {
        (0..2).all(|n| size[n] * per_unit * zoom <= resolution[n] as f32 * FRAMED_SHARE)
    };
    let zoom = render::ZOOMS
        .iter()
        .rev()
        .copied()
        .find(|zoom| fits(*zoom))
        .unwrap_or(render::ZOOMS[0]);
    Some((centre, zoom))
}

/// What the File menu, the ribbon or a key asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Command {
    Open,
    /// Starts a new entity file.
    NewEntity,
    /// Asks a new file's name, then makes it where its kind goes.
    New(new_files::NewFile),
    /// Saves the first picked entity as an entity file, making it a copy.
    SaveAsEntityFile,
    /// Opens the file of the copy the first picked entity is, or is in.
    OpenCopyFile,
    Save,
    SaveAs,
    Undo,
    Redo,
    /// Brings pictures, sounds and fonts into the project.
    Import,
    AddEntity,
    /// Adds a camera in the middle of the view.
    AddCamera,
    AddSprite,
    /// Stands what's picked in a 3D level on what's under it.
    PutDown,
    /// Adds a shape to a 3D level.
    AddShape(game::in3d::Is3),
    /// Adds an area to a 3D level: water, wind…
    AddArea(game::areas::What),
    /// Add ground of hills to a 3D level.
    AddGround,
    /// Take up the Line tool, to draw one in a 3D level.
    AddLine,
    /// Adds a character to a 3D level.
    AddCharacter,
    /// Adds the sun and sky to a 3D level.
    AddSun,
    /// Adds a lamp to a 3D level, or a spotlight.
    AddLight {
        /// A cone of light, not one that shines all round.
        is_spot: bool,
    },
    /// Adds a path in the middle of the view, to draw its points.
    AddPath,
    Play,
    Stop,
    Pause,
    Step,
    Delete,
    Duplicate,
    /// Takes up the scatter brush with what's picked.
    Scatter,
    /// Lets the picked bodies, or all of them, settle where they fall.
    Settle,
    /// Lines up what's picked.
    Align(super::aligning::Align),
    Frame,
    Deselect,
    Rename,
    /// Fold the bottom panel, or open it again.
    FoldDrawer,
    /// Open the user guide.
    Documentation,
    /// Opens the Export page.
    Export,
    /// Makes the last export again.
    ExportAgain,
}

/// The list the Delete key works on: the one clicked in last, so a file
/// picked in the Library is deleted and not the entity picked in the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum KeysOn {
    /// The level: its view and the Level list (the picked entities).
    #[default]
    Level,
    /// The Library's picked file or folder.
    Library,
    /// The effects list: the effect in front.
    Effects,
    /// The sounds list: the sound in front.
    Sounds,
    /// The moments list: the moment in front.
    Moments,
    /// Project settings › Input: the picked action.
    Input,
    /// The pictures list beside a picture's tab: the picture shown.
    Pictures,
    /// The sprite sheets list beside a sheet's page: the sheet open.
    Sheets,
    /// A sprite sheet's picture: the picked box.
    SheetBoard,
    /// The conversations list: the conversation open.
    Conversations,
    /// The speakers list: the picked speaker.
    Speakers,
    /// A conversation's or a flow's graph: the picked node.
    Nodes,
    /// The lists beside a flow: what's picked there.
    FlowLists,
    /// A tile map's page: the picked tile.
    Tiles,
    /// An animation's timeline on a model's page: what's picked there.
    Marks,
}

/// Whether a mouse button was pressed in `area` this frame.
pub(super) fn pressed_in(ui: &egui::Ui, area: Rect) -> bool {
    ui.input(|i| {
        i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|at| area.contains(at))
    })
}

/// The editor's keys, taken from this frame's input: the longer keys
/// first, as Ctrl + Z would also take Ctrl + Shift + Z. While a field is
/// being typed in, the level's own keys (Delete, F, Esc) are the field's.
pub(super) fn keys(input: &mut egui::InputState, typing: bool) -> Option<Command> {
    let plain = |input: &egui::InputState, key| {
        crate::ui::widgets::pressed_alone(input, key) && input.modifiers.is_none()
    };
    if !typing {
        if plain(input, egui::Key::Delete) {
            return Some(Command::Delete);
        }
        if plain(input, egui::Key::F) {
            return Some(Command::Frame);
        }
        if plain(input, egui::Key::End) {
            return Some(Command::PutDown);
        }
        if plain(input, egui::Key::Escape) {
            return Some(Command::Deselect);
        }
        if plain(input, egui::Key::F2) {
            return Some(Command::Rename);
        }
        if input.consume_shortcut(&DUPLICATE) {
            return Some(Command::Duplicate);
        }
    }
    if input.consume_key(egui::Modifiers::NONE, egui::Key::F1) {
        return Some(Command::Documentation);
    }
    if input.consume_shortcut(&FOLD_DRAWER) {
        return Some(Command::FoldDrawer);
    }
    if input.consume_shortcut(&REDO_SHIFT) || input.consume_shortcut(&REDO) {
        Some(Command::Redo)
    } else if input.consume_shortcut(&UNDO) {
        Some(Command::Undo)
    } else if input.consume_shortcut(&SAVE_AS) {
        Some(Command::SaveAs)
    } else if input.consume_shortcut(&SAVE) {
        Some(Command::Save)
    } else if input.consume_shortcut(&OPEN) {
        Some(Command::Open)
    } else {
        None
    }
}

/// `base`, then `base 2`, `base 3`…: the first name no entity in `world`
/// has.
pub(super) fn free_name(world: &World, base: &str) -> String {
    let taken: std::collections::HashSet<&str> =
        world.iter().map(|(_, e)| e.name.as_str()).collect();
    game::names::free_with(base, " ", |name| taken.contains(name))
}

/// Folds the bottom panel, or opens it again.
pub(super) const FOLD_DRAWER: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Space);

/// The keys for the File menu's rows.
pub(super) const OPEN: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::O);

pub(super) const SAVE: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::S);

pub(super) const SAVE_AS: egui::KeyboardShortcut = egui::KeyboardShortcut::new(
    egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT),
    egui::Key::S,
);

pub(super) const DUPLICATE: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::D);

pub(super) const UNDO: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Z);

pub(super) const REDO: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Y);

pub(super) const REDO_SHIFT: egui::KeyboardShortcut = egui::KeyboardShortcut::new(
    egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT),
    egui::Key::Z,
);

/// Why `world` can't be saved as an entity file, if it can't: it must have
/// exactly one entity at the top.
pub(super) fn not_one_entity(world: &game::World) -> Option<String> {
    let tops: Vec<&str> = world
        .iter()
        .filter(|(_, e)| e.parent().is_none())
        .map(|(_, e)| e.name.as_str())
        .collect();
    match tops.as_slice() {
        [_] => None,
        [] => Some(
            "An entity file holds one entity, and this has none: Create › Entity makes one"
                .to_string(),
        ),
        [first, rest @ ..] => Some(format!(
            "An entity file holds one entity at the top, and this has {}: drag {} under {first} in the Level list",
            tops.len(),
            rest.join(", ")
        )),
    }
}

/// Puts `id`, just made at the top of an entity file, under the file's one
/// entity, keeping where it is in the world.
pub(super) fn under_the_top(world: &mut game::World, id: game::world::EntityId) {
    let root = world
        .iter()
        .find(|(other, e)| *other != id && e.parent().is_none())
        .map(|(other, _)| other);
    let Some(root) = root else {
        return;
    };
    let at = world.world_transform(id).map(|t| t.position);
    let in_3d = world.place3(id);
    if world.set_parent(id, Some(root)).is_ok()
        && let (Some(at), Some(parent)) = (at, world.world_transform(root))
        && let Some(place) = world.place_mut(id)
    {
        place.position = parent.into_local(at);
    }
    if let Some(place) = in_3d {
        world.put3(id, &place);
    }
}

impl Editor {
    /// With a page in front other than a level's, whether it has a change
    /// to undo and to redo.
    pub(super) fn page_steps(&self) -> Option<[bool; 2]> {
        let can = |back: bool| match self.front() {
            Front::Effect => Some(self.effects.can_step(back)),
            Front::Sound => Some(self.sound_page.can_step(back)),
            Front::Moment => Some(self.moment_page.can_step(back)),
            Front::Material => Some(self.material_page.files.can_step(back)),
            Front::States => Some(self.states_page.files.can_step(back)),
            Front::Model => Some(self.model_page.files.can_step(back)),
            Front::Table(at) => Some(self.tables.get(at)?.can_step(back)),
            Front::Clips => Some(self.clips_page.as_ref()?.can_step(back)),
            Front::Screen => Some(self.screen_page.as_ref()?.can_step(back)),
            Front::TileMap => Some(self.tile_map_page.as_ref()?.can_step(back)),
            Front::Sheet => Some(self.sheet_page.as_ref()?.can_step(back)),
            Front::Skeleton => Some(self.skeleton_page.as_ref()?.can_step(back)),
            Front::Conversation => Some(self.conversation_page.as_ref()?.can_step(back)),
            Front::Flow => Some(self.front_flow()?.steps.can(back)),
            Front::Settings | Front::Export | Front::Translations => Some(false),
            Front::Level | Front::Game | Front::Picture | Front::Code => None,
        };
        Some([can(true)?, can(false)?])
    }

    /// Lets go of every drag in the view and on the Clips page, as an undo
    /// or redo comes, so it isn't written over by the drag going on. What's
    /// dragged in 3D stays so till then, and is what's undone.
    pub(super) fn let_go_of_drags(&mut self) {
        self.path_points.let_go();
        if let Some(drag) = self.dragged3.take() {
            self.let_go3(&drag);
        }
        self.let_go_of_line3();
        self.let_go_of_pull3();
        self.end_stroke3();
        self.area_shaping.let_go();
        self.shaping.let_go();
        self.collider_shaping.let_go();
        self.ends_dragged.let_go();
        if let Some(page) = &mut self.clips_page {
            page.hitboxes.let_go();
        }
    }

    /// Undoes or redoes the last step, saying which.
    pub(super) fn step(&mut self, back: bool) {
        self.let_go_of_drags();
        let said = match self.front() {
            Front::Effect => self.step_effect(back),
            Front::Sound => self.step_sound(back),
            Front::Moment => self.step_moment(back),
            Front::Material => self.step_material(back),
            Front::States => self.step_states(back),
            Front::Model => self.step_model(back),
            Front::Table(_) => self.step_table(back),
            Front::Clips => match &mut self.clips_page {
                Some(page) => {
                    let done = page.step(back);
                    page.unsaved |= done;
                    steps::said(done, back, page.name())
                }
                None => String::new(),
            },
            Front::Screen => self.step_screen(back),
            Front::Skeleton => self.step_skeleton(back),
            Front::TileMap => self.step_tile_map(back),
            Front::Sheet => self.step_sheet(back),
            Front::Conversation => self.step_conversation(back),
            Front::Flow => self.step_flow(back),
            Front::Settings | Front::Export | Front::Translations => return,
            Front::Level | Front::Game | Front::Picture | Front::Code => {
                self.step_level(back);
                return;
            }
        };
        self.message = Some(said);
    }

    /// Undoes (`back`) or redoes a change to the level.
    pub(super) fn step_level(&mut self, back: bool) {
        if back && let Some(name) = self.review.bring_back(self.history.steps_made()) {
            self.bottom_tab = BottomTab::Changes;
            self.message = Some(format!("Brought back: {name}"));
            return;
        }
        if self.running() {
            self.message = Some(
                "Stop the game to undo: changes made while playing wait in Changes".to_string(),
            );
            return;
        }
        let done = if back {
            self.history.undo(&mut self.world)
        } else {
            self.history.redo(&mut self.world)
        };
        self.message = Some(match (done, back) {
            (Some(name), true) => format!("Undid: {name}"),
            (Some(name), false) => format!("Redid: {name}"),
            (None, true) => "Nothing to undo".to_string(),
            (None, false) => "Nothing to redo".to_string(),
        });
        self.selection.keep_in(&self.world);
    }

    /// Does what the File menu, the ribbon or a key asked. While the game
    /// runs, saving waits for Stop, and Undo only brings back a change
    /// thrown away.
    pub(super) fn carry_out(&mut self, command: Command) {
        if matches!(command, Command::Save | Command::SaveAs) && self.running() {
            self.message = Some(play::STOP_FIRST.to_string());
            return;
        }
        // Ctrl + S on a page's tab saves that page, not the level behind it.
        if command == Command::Save && self.save_page_in_front() {
            return;
        }
        match (command, &self.path) {
            (Command::FoldDrawer, _) => self.drawer_open = !self.drawer_open,
            (Command::Export, _) => self.show_exports(),
            (Command::ExportAgain, _) => self.make_export_again(),
            (Command::Documentation, _) => {
                self.message = Some(match crate::guide::open() {
                    Ok(()) => "Opened the guide in your browser".to_string(),
                    Err(why) => why,
                });
            }
            (Command::Undo, _) => self.step(true),
            (Command::Redo, _) => self.step(false),
            (Command::AddShape(is), _) => self.add_shape3(is),
            (Command::AddArea(does), _) => self.add_area3(does),
            (Command::AddGround, _) => self.add_ground3(),
            (Command::AddLine, _) => self.begin_line3(),
            (Command::PutDown, _) => self.put_down3(),
            (Command::AddCharacter, _) => self.add_character3(),
            (Command::AddSun, _) => self.add_sun3(),
            (Command::AddLight { is_spot }, _) => self.add_light3(is_spot),
            (Command::AddCamera, _) if self.in_3d() => self.add_camera3(),
            (Command::AddEntity, _) if self.in_3d() => {
                let made = game::in3d::In3d::at(self.new_place3());
                self.add3("Entity", "Add an entity", made);
            }
            (Command::AddEntity, _) => self.add_entity(self.camera.centre),
            (Command::AddCamera, _) => self.add_camera(self.camera.centre),
            (Command::AddSprite, _) => self.add_sprite(self.camera.centre),
            (Command::AddPath, _) => self.add_path(self.camera.centre),
            (Command::Play, _) => self.play(),
            (Command::Stop, _) => self.stop(),
            (Command::Pause, _) => self.pause(),
            (Command::Step, _) => self.step_once(),
            (Command::Settle, _) => self.settle_bodies(),
            // Delete works on the list clicked in last; the others handle
            // their own.
            (Command::Delete, _) if self.keys_on == KeysOn::Level => self.delete_selection(),
            (Command::Delete, _) => {}
            (Command::Duplicate, _) => self.duplicate_selection(),
            (Command::Scatter, _) => self.take_up_scatter(),
            (Command::Align(align), _) => self.align(align),
            (Command::Frame, _) => self.frame_selection(),
            (Command::Deselect, _) => self.selection.clear(),
            (Command::Rename, _) => {
                if let Some(id) = self.selection.ids().first().copied()
                    && let Some(entity) = self.world.get(id)
                {
                    let name = entity.name.clone();
                    self.level.rename(id, &name);
                }
            }
            (Command::Open, _) => self
                .file_window
                .ask(Purpose::Open, "", level_file::EXTENSION),
            (Command::NewEntity, _) => self.ask_new_entity(),
            (Command::New(new), _) => {
                if self.library.is_some() {
                    self.ask_name(new);
                } else {
                    self.message = Some(format!(
                        "A new {} goes in a project: open one, or save the level first",
                        new.word()
                    ));
                }
            }
            (Command::Import, _) => self.ask_import(None),
            (Command::OpenCopyFile, _) => {
                if let Some(id) = self.selection.ids().first().copied() {
                    self.open_copy_file(id);
                }
            }
            (Command::SaveAsEntityFile, _) => {
                if let Some(id) = self.selection.ids().first().copied() {
                    self.save_as_entity_file(id);
                }
            }
            (Command::Save, Some(path)) => {
                self.save(path.clone());
            }
            (Command::Save | Command::SaveAs, _) => {
                // An entity file is named after its entity, as it starts.
                let first = || {
                    self.world
                        .iter()
                        .find(|(_, e)| e.parent().is_none())
                        .map(|(_, e)| e.name.clone())
                };
                let name = self
                    .path
                    .as_ref()
                    .and_then(|p| p.file_stem())
                    .map(|n| n.to_string_lossy().into_owned())
                    .or_else(|| self.entity_file.then(first).flatten())
                    .unwrap_or_else(|| "Level".to_string());
                let extension = if self.entity_file {
                    self.entity_ending()
                } else {
                    level_file::EXTENSION
                };
                // In a project, the editor's own window, into the Library's
                // open folder; without one, the computer's.
                if self.library.is_some() {
                    self.ask_save_as(&name);
                } else {
                    self.file_window.ask(Purpose::Save, &name, extension);
                }
            }
        }
    }

    /// In an entity file, puts `id`, just made at the top, under the
    /// file's one entity, keeping where it is in the world.
    pub(super) fn put_under_the_top(&mut self, id: game::world::EntityId) {
        if self.entity_file {
            under_the_top(&mut self.world, id);
        }
    }

    /// Why what's open can't be saved as an entity file, if it can't.
    pub(super) fn not_one_entity(&self) -> Option<String> {
        not_one_entity(&self.world)
    }

    /// Adds a slime to the level with its feet at `place`.
    pub(super) fn add_sprite(&mut self, place: [f32; 2]) {
        let name = free_name(&self.world, "Sprite");
        let sprite = self.world.spawn(&name, Transform::at(place));
        if let Some(entity) = self.world.get_mut(sprite) {
            entity.look = Some(game::world::Look::new(game::world::NO_PICTURE));
        }
        self.put_under_the_top(sprite);
        self.commit("Add a sprite");
        self.selection.only(sprite);
        self.level.rename(sprite, &name);
    }

    /// Adds a camera at `place`, picked: active if the level has no active
    /// camera yet, so the first one is the one the game looks through.
    pub(super) fn add_camera(&mut self, place: [f32; 2]) {
        let name = free_name(&self.world, "Camera");
        let active = self.world.active_camera().is_none();
        let camera = self.world.spawn(&name, Transform::at(place));
        if let Some(entity) = self.world.get_mut(camera) {
            entity.camera = Some(Box::new(game::cameras::Camera {
                active,
                ..game::cameras::Camera::default()
            }));
        }
        self.put_under_the_top(camera);
        self.commit("Add a camera");
        self.selection.only(camera);
        self.level.rename(camera, &name);
    }

    /// Adds a path at `place`, with no points yet, picked so its points are
    /// drawn next in the view (`path_points.rs`); one undo step.
    pub(super) fn add_path(&mut self, place: [f32; 2]) {
        let name = free_name(&self.world, "Path");
        let path = self.world.spawn(&name, Transform::at(place));
        if let Some(entity) = self.world.get_mut(path) {
            entity.path = Some(game::paths::Path::default());
        }
        self.put_under_the_top(path);
        self.commit("Add a path");
        self.selection.only(path);
        self.message = Some("Click in the view to place the path's points; Enter ends it, the first point closes it".into());
    }

    /// Adds an empty entity at `place`, with only a name and a place: to
    /// group things under, or to mark a spot. Picked; one undo step.
    pub(super) fn add_entity(&mut self, place: [f32; 2]) {
        let name = free_name(&self.world, "Entity");
        let entity = self.world.spawn(&name, Transform::at(place));
        self.put_under_the_top(entity);
        self.commit("Add an entity");
        self.selection.only(entity);
        // Named as it's made: its row in the Level list waits for a name.
        self.level.rename(entity, &name);
    }

    /// Deletes what's picked, with its children: one undo step.
    pub(super) fn delete_selection(&mut self) {
        // A copy's children from its file are the file's: not deleted here.
        let ids: Vec<_> = selection::tops(&self.world, self.selection.ids())
            .into_iter()
            .filter(|id| !self.world.get(*id).is_some_and(|e| e.in_copy))
            .collect();
        if ids.is_empty() {
            if !self.selection.ids().is_empty() {
                self.message = Some(
                    "That's from a copy's file: open the file to delete it (right-click › Open its file)"
                        .to_string(),
                );
            }
            return;
        }
        let name = selection::step_name(&self.world, "Delete", &ids);
        selection::delete(&mut self.world, &ids);
        self.commit(&name);
        self.selection.clear();
        self.message = Some(name);
    }

    /// Copies what's picked, with its children, and picks the copies:
    /// one undo step.
    pub(super) fn duplicate_selection(&mut self) {
        let ids = selection::tops(&self.world, self.selection.ids());
        if ids.is_empty() {
            return;
        }
        let name = selection::step_name(&self.world, "Duplicate", &ids);
        let copies = selection::duplicate(&mut self.world, &ids);
        self.commit(&name);
        self.selection.set(copies);
        self.message = Some(name);
    }

    /// Saves the page in front, if a page's tab is, saying so; whether one
    /// was.
    pub(super) fn save_page_in_front(&mut self) -> bool {
        let Some(saved) = self.save_front_page() else {
            return false;
        };
        if saved {
            let name = self
                .open_doc_tabs()
                .into_iter()
                .map(|t| self.doc_tab_look(t, &[]))
                .find(|(_, _, front)| *front)
                .map(|(_, name, _)| name);
            if let Some(name) = name {
                self.message = Some(format!("Saved {name}"));
            }
        }
        true
    }

    /// Centres the view on what's picked (a tile map's painted cells), at
    /// the closest zoom step that shows all of it.
    pub(super) fn frame_selection(&mut self) {
        if self.in_3d() {
            self.frame3();
            return;
        }
        let mut points: Vec<[f32; 2]> = Vec::new();
        for id in self.selection.ids() {
            // A tile map: its painted cells, not where it stands.
            let painted = self
                .world
                .get(*id)
                .and_then(|e| e.tiles.as_deref())
                .and_then(|map| {
                    let placed = self.world.world_transform(*id)?;
                    game::tiles::painted_area(map, &placed, self.pixels.per_unit)
                });
            if let Some([[x0, y0], [x1, y1]]) = painted {
                points.extend([[x0, y0], [x1, y1]]);
                continue;
            }
            match self.shapes.iter().find(|(shape, _)| shape == id) {
                Some((_, quad)) => points.extend(quad),
                // Nothing drawn for it (no look): its place alone.
                None => points.extend(self.world.world_transform(*id).map(|t| t.position)),
            }
        }
        if let Some((centre, zoom)) = framing(&points, self.pixels.per_unit, self.pixels.resolution)
        {
            self.camera.centre = centre;
            self.camera.zoom = zoom;
        }
    }

    /// Gives the Delete key to `on` when a mouse button is pressed in
    /// `area` this frame.
    pub(super) fn claim_keys(&mut self, ui: &egui::Ui, area: Rect, on: KeysOn) {
        if pressed_in(ui, area) {
            self.keys_on = on;
        }
    }

    /// Whether Delete (or Backspace) was pressed, nothing being typed, while
    /// `on` has the key.
    pub(super) fn delete_key_on(&self, ui: &egui::Ui, on: KeysOn) -> bool {
        self.keys_on == on && crate::ui::widgets::delete_pressed(ui)
    }
}
