//! Making new files from the Library: the kinds its New menu offers
//! (`NewFile`), each with its kind's icon and colour, and the window that
//! asks for a new file's name before it's made (`ask_name`,
//! `naming_dialog`), so a code file's module, a screen's or a
//! conversation's name in game code, is right from the start.

use super::Editor;
use super::library_panel::{kind_colour, kind_icon};
use super::templates::Template;
use crate::library::Kind;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets::{self, DialogHead, NameAnswer};
use eframe::egui::Ui;

/// A kind of file the Library's New menu makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NewFile {
    Folder,
    Level,
    Entity,
    /// A saved entity made to show one picture.
    Sprite,
    Table,
    Screen,
    Conversation,
    Skeleton,
    Effect,
    Sound,
    /// A moment.
    Moment,
    Material,
    Look,
    States,
    TileMap,
    Code,
    Flow,
    /// The level open, saved under a new name (Save as).
    LevelAs,
    /// The entity file open, saved under a new name (Save as).
    EntityAs,
    /// The sprite file open, saved under a new name (Save as).
    SpriteAs,
}

impl NewFile {
    /// In the New menu's order.
    pub(super) const ALL: [Self; 17] = [
        Self::Folder,
        Self::Level,
        Self::Entity,
        Self::Sprite,
        Self::Table,
        Self::Screen,
        Self::Conversation,
        Self::Skeleton,
        Self::Effect,
        Self::Sound,
        Self::Moment,
        Self::Material,
        Self::Look,
        Self::States,
        Self::TileMap,
        Self::Code,
        Self::Flow,
    ];

    /// What it's called, in "New …".
    pub(super) fn word(self) -> &'static str {
        match self {
            Self::Folder => "folder",
            Self::Level | Self::LevelAs => "level",
            Self::Entity | Self::EntityAs => "entity",
            Self::Sprite | Self::SpriteAs => "sprite",
            Self::Table => "table",
            Self::Screen => "screen",
            Self::Conversation => "conversation",
            Self::Skeleton => "skeleton",
            Self::Effect => "effect",
            Self::Sound => "sound",
            Self::Moment => "moment",
            Self::Material => "material",
            Self::Look => "look",
            Self::States => "page of states",
            Self::TileMap => "tile map",
            Self::Code => "code file",
            Self::Flow => "flow",
        }
    }

    /// The kind of file it makes, for its icon and colour.
    pub(super) fn kind(self) -> Kind {
        match self {
            Self::Folder => Kind::Folder,
            Self::Level | Self::LevelAs => Kind::Level,
            Self::Entity | Self::EntityAs => Kind::Entity,
            Self::Sprite | Self::SpriteAs => Kind::Sprite,
            Self::Table => Kind::Table,
            Self::Screen => Kind::Screen,
            Self::Conversation => Kind::Conversation,
            Self::Skeleton => Kind::Skeleton,
            Self::Effect => Kind::Effect,
            Self::Sound => Kind::MadeSound,
            Self::Moment => Kind::Moment,
            Self::Material => Kind::Material,
            Self::Look => Kind::Look,
            Self::States => Kind::States,
            Self::TileMap => Kind::TileMap,
            Self::Code => Kind::Code,
            Self::Flow => Kind::Flow,
        }
    }

    /// Its file's ending, with the dot; none for a folder.
    pub(super) fn ending(self) -> String {
        let ending = match self {
            Self::Folder => return String::new(),
            Self::Level | Self::LevelAs => crate::level_file::EXTENSION,
            Self::Entity | Self::EntityAs => crate::level_file::ENTITY_EXTENSION,
            Self::Sprite | Self::SpriteAs => crate::level_file::SPRITE_EXTENSION,
            Self::Table => game::tables::EXTENSION,
            Self::Screen => game::screens::EXTENSION,
            Self::Conversation => game::conversations::EXTENSION,
            Self::Skeleton => game::skeletons::EXTENSION,
            Self::Effect => game::effects::EXTENSION,
            Self::Sound => sound::recipe::EXTENSION,
            Self::Moment => game::moments::EXTENSION,
            Self::Material => game::material_files::EXTENSION,
            Self::Look => game::look_files::EXTENSION,
            Self::States => game::states3::EXTENSION,
            Self::TileMap => game::tiles::EXTENSION,
            Self::Code => "cas",
            Self::Flow => game::flow::EXTENSION,
        };
        format!(".{ending}")
    }

    /// The name offered at first.
    pub(super) fn first_name(self) -> &'static str {
        match self {
            Self::Folder => "Folder",
            Self::Level | Self::LevelAs => "Level",
            Self::Entity | Self::EntityAs => "Entity",
            Self::Sprite | Self::SpriteAs => "Sprite",
            Self::Table => "Table",
            Self::Screen => "Screen",
            Self::Conversation => "Talk",
            Self::Skeleton => "Skeleton",
            Self::Effect => "Effect",
            Self::Sound => "Coin",
            Self::Moment => "Hit",
            Self::Material => "Material",
            Self::Look => "Clear",
            Self::States => "HeroMoves",
            Self::TileMap => "Ground",
            Self::Code => "Code",
            Self::Flow => "Flow",
        }
    }
}

/// A new file's name being asked for.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Naming {
    pub(super) new: NewFile,
    pub(super) typed: String,
    /// Whether it opened this frame, its name all chosen.
    first: bool,
    /// What a new code file is for: where its module goes once it's made.
    pub(super) code_for: CodeFor,
    /// The template a new entity starts from.
    pub(super) template: Template,
    /// The folder it's made in, by its place in the Library (empty for the
    /// project's top folder).
    pub(super) folder: String,
    /// Whether a new entity or sprite is placed in the level once made
    /// (Create › Entity or Sprite on the ribbon), rather than opened.
    pub(super) place: bool,
}

/// What a new code file is for, by where it was asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CodeFor {
    /// The Library: a component, put on nothing yet.
    Library,
    /// + Code on an entity: its module put on that entity.
    Entity(game::world::EntityId),
    /// + Code in the level's own code: its module put on the level.
    Level,
    /// + Code in the code for the whole game: a single module.
    Game,
}

/// The longest name a new file may have.
const LONGEST: usize = 64;

/// What `typed` would make as a `new` file (a note to show), or why it
/// can't be its name; `taken` says whether a file of that name is already
/// in the folder.
pub(super) fn check_name(
    new: NewFile,
    typed: &str,
    taken: &dyn Fn(&str) -> bool,
) -> Result<String, String> {
    let stem = typed.trim();
    if stem.is_empty() {
        return Err("Give it a name.".to_string());
    }
    if stem.chars().count() > LONGEST {
        return Err(format!("Use at most {LONGEST} letters."));
    }
    if stem.starts_with('.')
        || !stem
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
    {
        return Err("Use letters, digits, spaces, - and _.".to_string());
    }
    let file = format!("{stem}{}", new.ending());
    if taken(&file) {
        return Err(format!("There's already {file} here."));
    }
    let letter_first = stem.chars().next().is_some_and(|c| c.is_ascii_alphabetic());
    match new {
        NewFile::Code => {
            if !letter_first {
                return Err("Start it with a letter: its module is named after it.".to_string());
            }
            let module = crate::code::module_name(stem);
            Ok(format!("Makes {file}, with the module {module}."))
        }
        NewFile::Flow => {
            if !game::flow::usable_name(stem) {
                return Err(
                    "A flow's name is used by game code: start it with a letter, then letters and digits only."
                        .to_string(),
                );
            }
            Ok(format!("Makes {file}."))
        }
        NewFile::Screen | NewFile::Conversation => {
            if !game::bridge::usable_action(stem) {
                let state = if new == NewFile::Screen {
                    "ScreenFile"
                } else {
                    "Conversation"
                };
                return Err(format!(
                    "Game code names it {state}.{}, so use letters, digits and _, starting with a letter.",
                    if letter_first { stem } else { "Name" }
                ));
            }
            Ok(format!("Makes {file}."))
        }
        NewFile::Folder => Ok(format!("Makes the folder {stem}.")),
        _ => Ok(format!("Makes {file}.")),
    }
}

impl Editor {
    /// Asks for a new file's name, starting with its kind's first free
    /// name (Code, Code 2…), before making it in its kind's folder
    /// ([`Editor::home_folder`]): for a new file asked for away from the
    /// Library, whatever folder the Library happens to show.
    pub(super) fn ask_name(&mut self, new: NewFile) {
        let folder = self.home_folder(new.kind());
        self.ask_name_in(new, folder, new.first_name());
    }

    /// Asks for a new file's name, starting with `first` (or the first of
    /// "`first` 2"… not taken), before making it in `folder`.
    pub(super) fn ask_name_in(&mut self, new: NewFile, folder: String, first: &str) {
        let typed = self.free_name(new, first, &folder);
        self.library_panel.naming = Some(Naming {
            new,
            typed,
            first: true,
            code_for: CodeFor::Library,
            template: Template::Empty,
            folder,
            place: false,
        });
    }

    /// Create › Entity's template `template`: asks the new entity file's
    /// name, with the template chosen, then makes it in the entities'
    /// folder and places a copy in the middle of the view.
    pub(super) fn ask_entity_to_place(&mut self, template: Template) {
        let folder = self.home_folder(NewFile::Entity.kind());
        self.ask_name_in(NewFile::Entity, folder, template.first_name());
        if let Some(naming) = &mut self.library_panel.naming {
            naming.template = template;
            naming.place = true;
        }
    }

    /// Create › Sprite: asks the new sprite file's name, then makes it in
    /// the sprites' folder and places a copy in the middle of the view.
    pub(super) fn ask_sprite_to_place(&mut self) {
        let folder = self.home_folder(Kind::Sprite);
        self.ask_name_in(NewFile::Sprite, folder, NewFile::Sprite.first_name());
        if let Some(naming) = &mut self.library_panel.naming {
            naming.place = true;
        }
    }

    /// Where a new file of `kind` goes when the Library didn't choose: a
    /// folder at the project's top named for its kind (`code`, `screens`,
    /// `entities`…, any capitals), if the project has one, otherwise the
    /// project's top folder.
    pub(super) fn home_folder(&self, kind: Kind) -> String {
        let names: &[&str] = match kind {
            Kind::Code | Kind::Flow => &["code", "scripts"],
            Kind::Entity => &["entities", "entity"],
            Kind::Sprite => &["sprites", "entities", "entity"],
            Kind::Screen => &["screens", "ui"],
            Kind::Table => &["tables", "data"],
            Kind::Conversation => &["conversations", "dialogue"],
            Kind::Skeleton => &["skeletons"],
            Kind::Effect => &["effects"],
            Kind::TileMap => &["tilemaps", "maps"],
            Kind::Level => &["levels"],
            Kind::Picture => &["art", "pictures", "images", "sprites"],
            Kind::Moment => &["moments", "effects"],
            Kind::Material => &["materials"],
            Kind::Look => &["looks"],
            Kind::States => &["states"],
            Kind::Sound | Kind::MadeSound => &["sounds", "audio", "sound"],
            Kind::Font => &["fonts"],
            Kind::Model => &["models", "meshes"],
            _ => &[],
        };
        let Some(library) = &self.library else {
            return String::new();
        };
        names
            .iter()
            .find_map(|name| {
                library.entries().iter().find(|e| {
                    e.kind == Kind::Folder
                        && !e.path.contains('/')
                        && e.path.eq_ignore_ascii_case(name)
                })
            })
            .map(|e| e.path.clone())
            .unwrap_or_default()
    }

    /// `first`, or the first of "`first` 2", "`first` 3"… not taken in
    /// `folder` by a `new` file.
    fn free_name(&self, new: NewFile, first: &str, folder: &str) -> String {
        // A flow's name is one game code uses, so no space goes in it.
        let gap = if new == NewFile::Flow { "" } else { " " };
        let taken = |name: &str| self.name_taken(&format!("{name}{}", new.ending()), folder);
        game::names::free_with(first, gap, taken)
    }

    /// The folder a file being made now goes in: the one its name was
    /// asked for in, or the Library's open folder.
    pub(super) fn new_file_folder(&self) -> String {
        self.making_in
            .clone()
            .unwrap_or_else(|| self.library_panel.folder.clone())
    }

    /// Why a new entity called `stem` can't start from `template`, if it
    /// can't: its built-in code's modules, named after it, would clash with
    /// the game's code.
    pub(super) fn template_clash(&self, template: Template, stem: &str) -> Option<String> {
        let module = crate::code::module_name(stem);
        let checked = self.code.last.as_ref()?;
        template.modules(&module).into_iter().find_map(|name| {
            let taken = checked.modules.iter().any(|m| m.name == name)
                || checked.singles.iter().any(|m| m.name == name);
            taken.then(|| {
                format!("The game's code has a {name} already: its code is named after the entity, so pick another name.")
            })
        })
    }

    /// New entity's templates over its name: a tile each, a click picking
    /// one and offering its name, and what the one picked does and is made
    /// of under them.
    fn template_picker(&self, ui: &mut Ui, naming: &mut Naming) {
        // They're all of 2D things.
        if self.in_3d() {
            return;
        }
        widgets::label(ui, "Start from", text::small(), colour::TEXT_META);
        let across = 4;
        let gap = size::TEMPLATE_GAP;
        let width = (ui.available_width() - gap * (across - 1) as f32) / across as f32;
        for row in Template::ALL.chunks(across) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for &template in row {
                    let tile = widgets::template_tile(
                        ui,
                        width,
                        template.icon(),
                        template.label(),
                        naming.template == template,
                        template == Template::Empty,
                    );
                    if tile.clicked() && naming.template != template {
                        naming.template = template;
                        naming.typed =
                            self.free_name(NewFile::Entity, template.first_name(), &naming.folder);
                        naming.first = true;
                    }
                }
            });
        }
        ui.add_space(size::GAP);
        let picked = naming.template;
        widgets::card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = size::ROW_GAP;
            widgets::label(ui, picked.label(), text::card_name(), colour::TEXT_EMPHASIS);
            widgets::sentence(ui, picked.about());
            let mut chips: Vec<String> = picked.parts().iter().map(|p| p.to_string()).collect();
            if let Some(tag) = picked.tag() {
                chips.push(format!("Tag: {tag}"));
            }
            if !chips.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for chip in &chips {
                        widgets::tag_chip(ui, chip, false);
                    }
                });
            }
        });
    }

    /// Asks a new code file's name, for + Code: once it's made, its module
    /// goes where `code_for` says. It's made in the code's folder, named
    /// after what it's for: the entity (`Knight`), the level, or `Game`.
    /// `new` is what kind of code: a code file or a flow.
    pub(super) fn ask_code_for(&mut self, new: NewFile, code_for: CodeFor) {
        let first = match code_for {
            CodeFor::Entity(id) => self
                .world
                .get(id)
                .map(|e| crate::code::module_name(&e.name))
                .unwrap_or_else(|| "Code".to_string()),
            CodeFor::Level => self
                .path
                .as_deref()
                .and_then(std::path::Path::file_stem)
                .map(|s| format!("{}Rules", crate::code::module_name(&s.to_string_lossy())))
                .unwrap_or_else(|| "LevelRules".to_string()),
            CodeFor::Game => "Game".to_string(),
            CodeFor::Library => "Code".to_string(),
        };
        let folder = self.home_folder(Kind::Code);
        self.ask_name_in(new, folder, &first);
        if let Some(naming) = &mut self.library_panel.naming {
            naming.code_for = code_for;
        }
    }

    /// Whether `folder` holds a file called `file`.
    pub(super) fn name_taken(&self, file: &str, folder: &str) -> bool {
        self.library
            .as_ref()
            .is_some_and(|library| library.root().join(folder).join(file).exists())
    }

    /// The window asking for a new file's name, while it's open; the file
    /// made once the name is given.
    pub(super) fn naming_dialog(&mut self, ctx: &eframe::egui::Context) {
        let Some(mut naming) = self.library_panel.naming.take() else {
            return;
        };
        let mut checked = check_name(naming.new, &naming.typed, &|file| {
            self.name_taken(file, &naming.folder)
        });
        // Where it goes, said under its name.
        if let Ok(note) = &mut checked
            && naming.new != NewFile::Folder
        {
            let place = if naming.folder.is_empty() {
                "the project's top folder".to_string()
            } else {
                naming.folder.replace('/', " › ")
            };
            note.push_str(&format!(" It goes in {place}."));
        }
        if naming.new == NewFile::Flow
            && checked.is_ok()
            && let Some(why) = self.flow_name_clash(naming.typed.trim())
        {
            checked = Err(why);
        }
        if naming.new == NewFile::Entity
            && checked.is_ok()
            && let Some(why) = self.template_clash(naming.template, naming.typed.trim())
        {
            checked = Err(why);
        }
        let (note, why) = match &checked {
            Ok(note) => (note.clone(), None),
            Err(why) => (String::new(), Some(why.as_str())),
        };
        let kind = naming.new.kind();
        let title = match naming.new {
            NewFile::LevelAs | NewFile::EntityAs | NewFile::SpriteAs => {
                format!("Save the {} as", naming.new.word())
            }
            _ => format!("New {}", naming.new.word()),
        };
        let answer = if naming.new == NewFile::Entity {
            let head = DialogHead {
                // Its own: a window keeps the height it had under its id.
                id: "new entity name",
                icon: kind_icon(kind),
                ink: kind_colour(kind),
                title: &title,
                width: size::DIALOG_W,
            };
            let mut typed = naming.typed.clone();
            let mut picking = naming.clone();
            let answer = widgets::name_dialog_with(
                ctx,
                &head,
                |ui| self.template_picker(ui, &mut picking),
                &mut typed,
                naming.first,
                &note,
                why,
            );
            if picking.template != naming.template {
                naming.template = picking.template;
                naming.typed = picking.typed;
                naming.first = true;
                self.library_panel.naming = Some(naming);
                return;
            }
            naming.typed = typed;
            answer
        } else {
            widgets::name_dialog(
                ctx,
                "new file name",
                kind_icon(kind),
                kind_colour(kind),
                &title,
                &mut naming.typed,
                naming.first,
                &note,
                why,
            )
        };
        naming.first = false;
        match answer {
            NameAnswer::Typing => self.library_panel.naming = Some(naming),
            NameAnswer::Cancel => {}
            NameAnswer::Make => {
                if checked.is_ok() {
                    self.making_in = Some(naming.folder.clone());
                    if naming.place && naming.new == NewFile::Entity {
                        self.place_new_entity(naming.typed.trim(), naming.template);
                    } else if naming.place && naming.new == NewFile::Sprite {
                        self.place_new_sprite(naming.typed.trim());
                    } else {
                        self.make_new(
                            naming.new,
                            naming.typed.trim(),
                            naming.code_for,
                            naming.template,
                        );
                    }
                    self.making_in = None;
                } else {
                    self.library_panel.naming = Some(naming);
                }
            }
        }
    }

    /// Makes a `new` file called `stem` in the folder its name was asked
    /// for in, and opens it.
    fn make_new(&mut self, new: NewFile, stem: &str, code_for: CodeFor, template: Template) {
        match new {
            NewFile::Folder => self.new_folder_named(stem),
            NewFile::Level => self.new_level_file(stem),
            NewFile::LevelAs | NewFile::EntityAs | NewFile::SpriteAs => {
                self.save_as_named(new, stem);
            }
            NewFile::Entity => self.new_entity_file(stem, template),
            NewFile::Sprite => self.new_sprite_file(stem),
            NewFile::Table => self.new_table_file(stem),
            NewFile::Screen => self.new_screen_file(stem),
            NewFile::Conversation => self.new_conversation_file(stem),
            NewFile::Skeleton => self.new_skeleton_file(stem),
            NewFile::Effect => self.new_effect_file(stem),
            NewFile::Sound => self.new_sound_file(stem),
            NewFile::Moment => self.new_moment_file(stem),
            NewFile::Material => self.new_material_file(stem),
            NewFile::Look => self.new_look_file(stem),
            NewFile::States => self.new_states_file(stem),
            NewFile::TileMap => self.new_tile_map_file_named(stem),
            NewFile::Code | NewFile::Flow => {
                let made = if new == NewFile::Flow {
                    self.new_flow_file(stem)
                } else {
                    self.new_code_file(stem, code_for == CodeFor::Game)
                };
                match (made, code_for) {
                    (Some(module), CodeFor::Entity(id)) => self.add_component(id, &module),
                    (Some(module), CodeFor::Level) => self.add_level_code(&module),
                    _ => {}
                }
            }
        }
    }

    /// Makes a level called `stem` in the folder asked for, empty or, in 3D,
    /// with a sun, a floor and a camera, and opens it on a tab of its own.
    pub(super) fn new_level_file(&mut self, stem: &str) {
        let folder = self.new_file_folder();
        let level = if self.in_3d() {
            game::in3d::first_level()
        } else {
            game::World::default()
        };
        let Some(library) = &mut self.library else {
            return;
        };
        let full = library
            .root()
            .join(&folder)
            .join(format!("{stem}{}", NewFile::Level.ending()));
        if let Err(why) = crate::level_file::save(&full, &level) {
            self.message = Some(format!("Couldn't make {stem}: {why}"));
            return;
        }
        library.rescan();
        self.open_in_tab(full);
        self.message = Some(format!("Made the level {stem}"));
    }

    /// Saves the level or entity file open as `stem` in the folder asked
    /// for, and goes on with that file. A level's tile maps become its
    /// own, kept in it, so painting the new level never changes the old.
    pub(super) fn save_as_named(&mut self, new: NewFile, stem: &str) {
        let folder = self.new_file_folder();
        let Some(library) = &self.library else {
            return;
        };
        let full = library
            .root()
            .join(&folder)
            .join(format!("{stem}{}", new.ending()));
        if new == NewFile::LevelAs && self.path.is_some() {
            let ids: Vec<game::world::EntityId> = self.world.iter().map(|(id, _)| id).collect();
            for id in ids {
                if let Some(map) = self.world.get_mut(id).and_then(|e| e.tiles.as_deref_mut()) {
                    map.file.clear();
                }
            }
        }
        let saved = self.save(full);
        self.saved_as(saved);
    }

    /// Asks for a name to save the level or entity file open as, beside
    /// it (or in its kind's folder, for one not saved yet): the editor's
    /// own window, so it works whatever the computer offers.
    pub(super) fn ask_save_as(&mut self, name: &str) {
        let new = if self.entity_file {
            if self.entity_ending() == crate::level_file::SPRITE_EXTENSION {
                NewFile::SpriteAs
            } else {
                NewFile::EntityAs
            }
        } else {
            NewFile::LevelAs
        };
        let beside = self.library.as_ref().and_then(|library| {
            let parent = self.path.as_deref()?.parent()?;
            let inside = parent.strip_prefix(library.root()).ok()?;
            Some(inside.to_string_lossy().replace('\\', "/"))
        });
        let folder = beside.unwrap_or_else(|| self.home_folder(new.kind()));
        self.ask_name_in(new, folder, name);
    }

    /// Makes a folder called `stem` in the folder asked for.
    fn new_folder_named(&mut self, stem: &str) {
        let folder = self.new_file_folder();
        let Some(library) = &mut self.library else {
            return;
        };
        self.message = Some(match library.new_folder(&folder, stem) {
            Ok(path) => {
                self.library_panel.picked = Some(path);
                format!("Made {stem}")
            }
            Err(why) => format!("Couldn't make {stem}: {why}"),
        });
    }
}

#[cfg(test)]
#[path = "new_files_tests.rs"]
mod tests;
