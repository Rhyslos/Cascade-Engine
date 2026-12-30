//! Components written in code, in the editor: the game's
//! code checked on a thread of its own as its files change
//! ([`crate::code::Checker`]), the Library's New code and Open code, and
//! each component's card in Properties, as Solis's: its file and Open code,
//! then its fields as settings, under their groups' headings, a slider for
//! a field with a range, its tip and range under it, and what a value kept
//! from before (a field renamed or removed in code) is, with Forget it.

use super::Editor;
use super::flow_files::is_flow;
use super::new_files::NewFile;
use super::properties::Pending;
use crate::code::Checked;
use crate::ui::fields::{self, Axis, Number};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui;
use game::code::{Component, Field, Module, Saved, Trouble, Type};
use game::world::{EntityId, World};

/// A file's name as game code has it: its name with a capital first
/// letter, so `arena.clevel` is `LevelFile.Arena` as `Bullet.centity` is
/// `EntityFile.Bullet`; none for a name Cas can't use.
pub(crate) fn game_name(stem: &str) -> Option<String> {
    let mut letters = stem.chars();
    let first = letters.next()?;
    let name: String = first.to_uppercase().chain(letters).collect();
    game::bridge::usable_action(&name).then_some(name)
}

/// The files of `kind`, each by its name in game code ([`game_name`],
/// each once: the first in the Library keeps it) and what `value` gives
/// for it; files with no value are left out.
/// Whether game code names a file of kind `kind` as one of `named`'s: a
/// sprite is an `EntityFile`, as any saved entity is, and a sound made from
/// recordings a `SoundFile`, as each recording is.
fn named_as(kind: crate::library::Kind, named: crate::library::Kind) -> bool {
    use crate::library::Kind;
    kind == named
        || (named == Kind::Entity && kind.is_entity())
        || (named == Kind::Sound && kind == Kind::MadeSound)
}

fn named_files(
    library: &crate::library::Library,
    kind: crate::library::Kind,
    value: impl Fn(&crate::library::Entry) -> Option<String>,
) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    let mut taken = std::collections::HashSet::new();
    for entry in library.entries().iter().filter(|e| named_as(e.kind, kind)) {
        let (Some(name), Some(value)) = (game_name(entry.stem()), value(entry)) else {
            continue;
        };
        if taken.insert(name.clone()) {
            found.push((name, value));
        }
    }
    found
}

/// The states naming the project's files in game code, by the kind of file
/// each names.
const FILE_STATES: [(crate::library::Kind, &str, &str); 6] = [
    (crate::library::Kind::Entity, "EntityFile", "saved entities"),
    (crate::library::Kind::Level, "LevelFile", "levels"),
    (
        crate::library::Kind::Clips,
        "AnimationsFile",
        "animations files",
    ),
    (crate::library::Kind::Sound, "SoundFile", "sounds"),
    (crate::library::Kind::Effect, "EffectFile", "effects"),
    (crate::library::Kind::Moment, "Moment", "moments"),
];

/// Files whose names in game code clash with another's of their kind (`arena`
/// and `Arena` are both `LevelFile.Arena`): each one after the first is a
/// warning, as game code can't reach it.
pub(super) fn name_clashes(library: &crate::library::Library) -> Vec<super::problems::Problem> {
    let mut found = Vec::new();
    let made: std::collections::HashSet<String> = library
        .entries()
        .iter()
        .filter(|e| e.kind == crate::library::Kind::MadeSound)
        .filter_map(|e| game_name(e.stem()))
        .collect();
    for (kind, state, what) in FILE_STATES {
        let mut first: Vec<(String, String)> = Vec::new();
        for entry in library.entries().iter().filter(|e| named_as(e.kind, kind)) {
            let Some(name) = game_name(entry.stem()) else {
                continue;
            };
            // A sound may be named after a recording of its own.
            if entry.kind == crate::library::Kind::Sound && made.contains(&name) {
                continue;
            }
            match first.iter().find(|(n, _)| *n == name) {
                None => first.push((name, entry.name().to_string())),
                Some((_, other)) => found.push(super::problems::Problem {
                    weight: super::problems::Weight::Warning,
                    words: format!(
                        "{} and {other} are both `{state}.{name}` in game code, as {what} are named with a capital first letter, so code can only reach {other}. Rename one, such as to {name}2.",
                        entry.name()
                    ),
                    place: entry.name().to_string(),
                    cause: super::problems::Cause::File(entry.path.clone()),
                }),
            }
        }
    }
    found
}

/// The project's saved entity files game code can make, each by its name
/// (as `EntityFile` names it) and its ID.
pub(super) fn thing_files(library: &crate::library::Library) -> Vec<(String, String)> {
    named_files(library, crate::library::Kind::Entity, |e| {
        Some(e.id.as_ref()?.as_str().to_string())
    })
}

/// The project's sounds game code can play, each by its name (as
/// `SoundFile` names it) and its path in the project. One made from
/// recordings comes before a sound file by the same name, which it's most
/// often made from.
pub(super) fn sound_files(library: &crate::library::Library) -> Vec<(String, String)> {
    use crate::library::Kind;
    let mut found = named_files(library, Kind::MadeSound, |e| Some(e.path.clone()));
    let taken: std::collections::HashSet<String> = found.iter().map(|(n, _)| n.clone()).collect();
    found.extend(
        named_files(library, Kind::Sound, |e| {
            (e.kind == Kind::Sound).then(|| e.path.clone())
        })
        .into_iter()
        .filter(|(name, _)| !taken.contains(name)),
    );
    found
}

/// The project's levels game code can go to, each by its name (as
/// `LevelFile` names it) and its path in the project.
pub(super) fn level_files(library: &crate::library::Library) -> Vec<(String, String)> {
    named_files(library, crate::library::Kind::Level, |e| {
        Some(e.path.clone())
    })
}

/// The folder in a project the game keeps its saves in while playing in
/// the editor: hidden from the Library, as names starting with a dot are.
pub(crate) const SAVES: &str = ".saves";

/// The project's screens, each by its name (as `ScreenFile` names it, so
/// one Cas can use, each once) and its path in the project.
pub(super) fn screen_files(library: &crate::library::Library) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    for entry in library.entries() {
        if entry.kind != crate::library::Kind::Screen {
            continue;
        }
        let name = entry.stem().to_string();
        if game::bridge::usable_action(&name) && !found.iter().any(|(n, _)| *n == name) {
            found.push((name, entry.path.clone()));
        }
    }
    found
}

/// The project's conversations, each by its name (as `Conversation` names
/// it, so one Cas can use, each once) and its path in the project.
pub(super) fn conversation_files(library: &crate::library::Library) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    for entry in library.entries() {
        if entry.kind != crate::library::Kind::Conversation {
            continue;
        }
        let name = entry.stem().to_string();
        if game::bridge::usable_action(&name) && !found.iter().any(|(n, _)| *n == name) {
            found.push((name, entry.path.clone()));
        }
    }
    found
}

/// The project's effects game code can play, each by its name (as
/// `EffectFile` names it) and its file's ID.
pub(super) fn effect_files(library: &crate::library::Library) -> Vec<(String, String)> {
    named_files(library, crate::library::Kind::Effect, |e| {
        Some(e.id.as_ref()?.as_str().to_string())
    })
}

/// The project's moments game code can play, each by its name (as
/// `Moment` names it) and its file's ID.
pub(super) fn moment_files(library: &crate::library::Library) -> Vec<(String, String)> {
    named_files(library, crate::library::Kind::Moment, |e| {
        Some(e.id.as_ref()?.as_str().to_string())
    })
}

/// The project's looks for the picture, each by its name (as `Look` names it in a
/// 3D game) and its file's ID.
pub(super) fn look_files(library: &crate::library::Library) -> Vec<(String, String)> {
    named_files(library, crate::library::Kind::Look, |e| {
        Some(e.id.as_ref()?.as_str().to_string())
    })
}

/// The project's skeletons, each by its name (as `Bone` groups them, so
/// one Cas can use, each once), its file's ID and its path in the
/// project.
pub(super) fn skeleton_files(library: &crate::library::Library) -> Vec<(String, String, String)> {
    let mut found: Vec<(String, String, String)> = Vec::new();
    for entry in library.entries() {
        if entry.kind != crate::library::Kind::Skeleton {
            continue;
        }
        let (name, Some(id)) = (entry.stem().to_string(), &entry.id) else {
            continue;
        };
        if game::bridge::usable_action(&name) && !found.iter().any(|(n, _, _)| *n == name) {
            found.push((name, id.as_str().to_string(), entry.path.clone()));
        }
    }
    found
}

/// The pieces the project's pictures are cut into, by name, each once and
/// sorted: game code's `Piece`.
pub(super) fn picture_pieces(library: &crate::library::Library) -> Vec<String> {
    let names: std::collections::BTreeSet<&str> = library
        .pictures()
        .flat_map(|e| e.pieces.iter().map(|p| p.name.as_str()))
        .collect();
    names.into_iter().map(str::to_string).collect()
}

/// The project's clips files, each by its name (as `ClipsFile` names it)
/// and its file's ID.
pub(super) fn clips_files(library: &crate::library::Library) -> Vec<(String, String)> {
    named_files(library, crate::library::Kind::Clips, |e| {
        Some(e.id.as_ref()?.as_str().to_string())
    })
}

/// The icon and colour of the code in `file`: a code file's or a flow's.
pub(super) fn code_icon(file: &str) -> (Icon, egui::Color32) {
    if is_flow(file) {
        (Icon::Flow, colour::KIND_FLOW)
    } else {
        (Icon::CodeFile, colour::KIND_CODE)
    }
}

/// What a button opening the code in `file` says.
fn open_words(file: &str) -> &'static str {
    if is_flow(file) {
        "Open the flow"
    } else {
        "Open code"
    }
}

impl Editor {
    /// What checking the game's code needs now: the test scene's own code
    /// while it's open (no Library), otherwise the `.cas` files in the
    /// Library's folder; and the game's names game code's library holds.
    pub(super) fn code_input(&mut self) -> crate::code::Input {
        let actions: Vec<String> = self.actions.0.keys().cloned().collect();
        let clips = self.project_clip_names();
        let tiles = self.game_tiles();
        let of_models = match self.library.as_ref().filter(|_| self.in_3d()) {
            Some(library) => self.models.names(library),
            None => Default::default(),
        };
        let clips = clips.with(&of_models.1);
        let asks = self.all_asks();
        let Some(library) = &self.library else {
            return crate::scene::code_input(&actions, clips, &tiles);
        };
        crate::code::Input {
            watch: self.flows_watched(),
            whose: crate::code::Whose::Project(
                library
                    .entries()
                    .iter()
                    .filter(|e| {
                        matches!(
                            e.kind,
                            crate::library::Kind::Code
                                | crate::library::Kind::Flow
                                | crate::library::Kind::Entity
                                | crate::library::Kind::Sprite
                        )
                    })
                    .map(|e| (e.path.clone(), library.full_path(e)))
                    .collect(),
            ),
            folder: Some(library.root().to_path_buf()),
            actions,
            clips,
            tiles,
            names: game::bridge::Names {
                in_3d: self.in_3d(),
                stops: false,
                features: self
                    .project
                    .as_ref()
                    .map(|p| p.file.features())
                    .unwrap_or_default(),
                features_on: self
                    .alone
                    .as_ref()
                    .map(|a| a.features.clone())
                    .unwrap_or_default(),
                tags: self
                    .project
                    .as_ref()
                    .map(|p| p.file.tags.clone())
                    .unwrap_or_default(),
                layers: self
                    .project
                    .as_ref()
                    .map(|p| p.file.layers.clone())
                    .unwrap_or_default(),
                draw_layers: self
                    .project_drawing()
                    .layers
                    .into_iter()
                    .map(|l| l.name)
                    .collect(),
                things: thing_files(library)
                    .into_iter()
                    .map(|(name, _)| name)
                    .collect(),
                levels: level_files(library)
                    .into_iter()
                    .map(|(name, _)| name)
                    .collect(),
                screens: Vec::new(),
                screen_events: Vec::new(),
                kept_events: Vec::new(),
                text_keys: Vec::new(),
                languages: Vec::new(),
                bones: of_models.0,
                bone_clips: Vec::new(),
                models: of_models.1,
                asks,
                pieces: picture_pieces(library),
                looks: library
                    .entries()
                    .iter()
                    .flat_map(|e| e.looks.iter().map(|l| l.name.clone()))
                    .collect(),
                palettes: self
                    .project_palettes()
                    .iter()
                    .map(|p| p.name.clone())
                    .collect(),
                materials: self.material_names(),
                clips_files: clips_files(library),
                effects: effect_files(library)
                    .into_iter()
                    .map(|(name, _)| name)
                    .collect(),
                look_files: look_files(library)
                    .into_iter()
                    .map(|(name, _)| name)
                    .collect(),
                moments: moment_files(library)
                    .into_iter()
                    .map(|(name, _)| name)
                    .collect(),
                sounds: sound_files(library)
                    .into_iter()
                    .map(|(name, _)| name)
                    .collect(),
                saves: self.saves_folder(),
                window: self.window_own(),
                conversations: Vec::new(),
                speakers: self
                    .project
                    .as_ref()
                    .map(|p| p.file.speakers.iter().map(|s| s.name.clone()).collect())
                    .unwrap_or_default(),
                cell_values: self.game_cell_values(),
            },
            skeleton_files: skeleton_files(library)
                .into_iter()
                .map(|(name, key, path)| (name, key, library.root().join(path)))
                .collect(),
            screen_files: screen_files(library)
                .into_iter()
                .map(|(name, path)| (name, library.root().join(path)))
                .collect(),
            conversation_files: conversation_files(library)
                .into_iter()
                .map(|(name, path)| (name, library.root().join(path)))
                .collect(),
            tables: library
                .table_files()
                .map(|e| (e.name().to_string(), library.full_path(e)))
                .collect(),
            lines_files: self
                .project
                .as_ref()
                .map(|p| p.file.languages())
                .unwrap_or_else(|| vec![game::lines::FIRST_LANGUAGE.to_string()])
                .into_iter()
                .map(|code| {
                    let path = library
                        .root()
                        .join(game::lines::FOLDER)
                        .join(format!("{code}.{}", game::lines::EXTENSION));
                    (code, path)
                })
                .collect(),
        }
    }

    /// Keeps the game's code checked: asks again when its files or the
    /// game's names changed, and takes in a finished check.
    pub(super) fn look_at_code(&mut self) {
        let input = self.code_input();
        let revision = self.library.as_ref().map_or(0, |l| l.revision());
        self.code.want(input, revision);
    }

    /// While the game runs, puts the code last checked into it when its
    /// files changed since it started (a `.cas` file saved), keeping every
    /// value: the Console says what changed, or the new code's mistakes,
    /// the game going on with the code it had.
    pub(super) fn reload_while_playing(&mut self) {
        // Half way through a tick, new code waits for its end.
        if self.stops.now.is_some() {
            return;
        }
        let (Some(bridge), Some(checked)) = (&mut self.game, &self.code.last) else {
            return;
        };
        let (text, shown) = &checked.main;
        // Files added since Play (a sound, a saved entity) are names the
        // new code may use.
        let names_changed = bridge.take_new_names(&checked.names, &checked.tables);
        if !names_changed && bridge.runs(text, &checked.others) {
            return;
        }
        let said = match bridge.reload(text, shown, &checked.others) {
            Ok(game::bridge::Reloaded::In { summary, lines }) => {
                let mut said = vec![(
                    super::console::Level::Info,
                    format!("Game code reloaded: {summary}"),
                )];
                said.extend(lines.into_iter().map(|l| (super::console::Level::Info, l)));
                said
            }
            Ok(game::bridge::Reloaded::Mistakes { message, mistakes }) => {
                // Code that couldn't go in is an error: the Console's count
                // shows it while the game goes on with the old code.
                let mut said = vec![(super::console::Level::Error, message)];
                said.extend(
                    mistakes
                        .into_iter()
                        .map(|m| (super::console::Level::Error, m)),
                );
                said
            }
            Err(why) => vec![(
                super::console::Level::Error,
                format!("Game code couldn't take the new code: {why}"),
            )],
        };
        if let Some((_, first)) = said.first() {
            self.message = Some(first.clone());
        }
        for (level, words) in said {
            self.console.add(level, &words);
        }
        self.give_stops();
    }

    /// The game's code as last checked, if it has been.
    pub(super) fn checked_code(&self) -> Option<&Checked> {
        self.code.last.as_ref()
    }

    /// Makes a `.cas` file in the folder asked for (`Code.cas`, or
    /// `Code 2.cas` if that's taken), one module named after it, empty or
    /// with an example (the menu's With an example), and opens it.
    pub(super) fn new_code_file(&mut self, stem: &str, single: bool) -> Option<String> {
        let folder = self.new_file_folder();
        let Some(library) = &mut self.library else {
            return None;
        };
        let name = format!("{stem}.cas");
        let full = library.root().join(&folder).join(&name);
        let module = crate::code::module_name(stem);
        let text = if single {
            let path = if folder.is_empty() {
                stem.to_string()
            } else {
                format!("{folder}/{stem}")
            };
            crate::code::single_starter(&module, &path)
        } else {
            crate::code::starter(&module, self.library_panel.code_example)
        };
        if let Err(why) = crate::files::write_whole(&full, text) {
            self.message = Some(format!("Couldn't make {name}: {why}"));
            return None;
        }
        library.rescan();
        let path = if folder.is_empty() {
            name.clone()
        } else {
            format!("{folder}/{name}")
        };
        self.library_panel.picked = Some(path.clone());
        self.message = Some(format!("Made {name}, with the module {module}"));
        self.open_code(&path);
        Some(module)
    }

    /// Opens the `.cas` file at `path` in the Library on the code page.
    pub(super) fn open_code(&mut self, path: &str) {
        self.open_code_file(path);
    }

    /// Opens the `.cas` file at `path` in the Library in the computer's
    /// program for it, as the code page's Open elsewhere asks.
    pub(super) fn open_code_elsewhere(&mut self, path: &str) {
        let Some(library) = &self.library else {
            return;
        };
        let full = library.root().join(path);
        self.message = Some(match crate::code::open_outside(&full) {
            Ok(()) => format!("Opened {path}"),
            Err(why) => format!("Couldn't open {path}: {why}"),
        });
    }

    /// Opens the file the module `module` is written in; in the test scene,
    /// says its code is built in.
    pub(super) fn open_code_of(&mut self, file: &str) {
        if let Some(entity_file) = game::code::built_in_file(file) {
            let entity_file = entity_file.to_string();
            self.open_built_in(&entity_file);
        } else if self.library.is_none() {
            self.message = Some(
                "The test scene's code is built into Cascade, so it can't be opened.".to_string(),
            );
        } else if is_flow(file) {
            self.open_flow(file);
        } else {
            self.open_code(file);
        }
    }

    /// Puts the module `module` on the entity `id` as a component, its
    /// fields as their code starts them: one undo step. An entity has one
    /// of each module.
    pub(super) fn add_component(&mut self, id: EntityId, module: &str) {
        let Some(entity) = self.world.get_mut(id) else {
            return;
        };
        if entity.in_copy {
            self.message = Some(format!(
                "{} is from a saved entity's file: give it components in the file.",
                entity.name
            ));
            return;
        }
        if entity.code.iter().any(|c| c.module == module) {
            self.message = Some(format!("{} already has {module}", entity.name));
            return;
        }
        entity.code.push(Component::new(module));
        let step = format!("Give {} {module}", entity.name);
        self.commit(&step);
        self.message = Some(step);
    }

    /// Puts the module `module` on the level as its own code, its fields as
    /// their code starts them: one undo step. A level has one of each.
    pub(super) fn add_level_code(&mut self, module: &str) {
        if self.world.level_code.iter().any(|c| c.module == module) {
            self.message = Some(format!("The level already has {module}"));
            return;
        }
        self.world.level_code.push(Component::new(module));
        let step = format!("Give the level {module}");
        self.commit(&step);
        self.message = Some(step);
    }

    /// A `.cas` file dropped from the Library onto `id`: its module put on
    /// it, or the first one not on it yet when the file has several.
    pub(super) fn drop_code(&mut self, id: EntityId, path: &str) {
        let shown = path.to_string();
        let Some(checked) = self.checked_code() else {
            self.message = Some("The game's code is still being read: try again".to_string());
            return;
        };
        let has: Vec<String> = self
            .world
            .get(id)
            .map(|e| e.code.iter().map(|c| c.module.clone()).collect())
            .unwrap_or_default();
        let in_file: Vec<String> = checked
            .modules
            .iter()
            .filter(|m| m.file == shown)
            .map(|m| m.name.clone())
            .collect();
        match in_file.iter().find(|m| !has.contains(m)) {
            Some(module) => {
                let module = module.clone();
                self.add_component(id, &module);
            }
            None if in_file.is_empty() => {
                self.message = Some(format!(
                    "{shown} has no module to put on an entity (a plain `module`, not a \
                     `single module`), or has mistakes: see Problems."
                ));
            }
            None => self.message = Some(format!("It already has every module in {shown}")),
        }
    }

    /// The cards of the components written in code on the entity `id`,
    /// picked alone, after its other cards.
    pub(super) fn code_cards(&mut self, ui: &mut egui::Ui, id: EntityId) {
        // While the game plays, its components show their values now.
        if self.game.is_some() {
            self.live_cards(ui, id);
            return;
        }
        let Some(entity) = self.world.get(id) else {
            return;
        };
        if entity.code.is_empty() {
            return;
        }
        let checked = self.code.last.clone();
        let mut asked = None;
        let kept = component_cards(
            ui,
            &mut self.world,
            &mut self.pending,
            id,
            checked.as_ref(),
            &mut asked,
        );
        if let Some(step) = kept {
            self.commit(&step);
            self.message = Some(step);
        }
        match asked {
            Some(Asked::Open(file)) => self.open_code_of(&file),
            Some(Asked::Show(file)) => self.show_in_library(&file),
            None => {}
        }
    }
}

impl Editor {
    /// The level's own code, with nothing picked: a card saying what it is,
    /// with + Code (the project's code, or a new file put on the level),
    /// then a card for each module, as an entity's are. While playing it's
    /// on the "Level code" entity instead, so this says so.
    pub(super) fn level_code_cards(&mut self, ui: &mut egui::Ui) {
        let checked = self.code.last.clone();
        let running = self.running();
        let offers = level_offers(checked.as_ref(), &self.world.level_code);
        let mut asked_code = super::component_menu::CodeAsk::Nothing;
        fields::card(ui, "Code in this level", |ui| {
            let words = if running {
                "While playing, it runs on the Level code entity: pick it in the Level list to see its values."
            } else {
                "Runs while this level is open, on no entity: a day and night, the level's rules."
            };
            widgets::label(ui, words, text::row(), colour::TEXT_META);
            if !running {
                ui.add_space(size::ROW_GAP);
                asked_code =
                    super::component_menu::code_button(ui, &offers, None, "+ Code for the level");
            }
        });
        match asked_code {
            super::component_menu::CodeAsk::Nothing | super::component_menu::CodeAsk::BuiltIn => {}
            super::component_menu::CodeAsk::Put(module) => self.add_level_code(&module),
            super::component_menu::CodeAsk::New => {
                self.ask_code_for(NewFile::Code, super::new_files::CodeFor::Level)
            }
            super::component_menu::CodeAsk::NewFlow => {
                self.ask_code_for(NewFile::Flow, super::new_files::CodeFor::Level)
            }
        }
        if running || self.world.level_code.is_empty() {
            return;
        }
        let mut code = self.world.level_code.clone();
        let mut asked = None;
        let kept = cards_of(
            ui,
            &mut code,
            "The level",
            &mut self.pending,
            checked.as_ref(),
            &mut asked,
        );
        if code != self.world.level_code {
            self.world.level_code = code;
        }
        if let Some(step) = kept {
            self.commit(&step);
            self.message = Some(step);
        }
        match asked {
            Some(Asked::Open(file)) => self.open_code_of(&file),
            Some(Asked::Show(file)) => self.show_in_library(&file),
            None => {}
        }
    }

    /// The code for the whole game, with nothing picked: every single
    /// module, a click opening its file, and + Code making a new one.
    pub(super) fn game_code_card(&mut self, ui: &mut egui::Ui) {
        // While the game plays, its values now, to watch and try.
        if self.game.is_some() {
            fields::card(ui, "Code for the whole game", |ui| {
                widgets::label(ui, "● Live", text::row(), colour::SUCCESS_TEXT);
            });
            if !self.live_single_cards(ui) {
                widgets::sentence(ui, "The game has no code for the whole game.");
            }
            return;
        }
        let singles = self
            .code
            .last
            .as_ref()
            .map(|c| c.singles.clone())
            .unwrap_or_default();
        let mut open = None;
        let mut new = false;
        fields::card(ui, "Code for the whole game", |ui| {
            widgets::label(
                ui,
                "Made once as the game starts and kept from level to level: the score, the player's health between levels.",
                text::row(),
                colour::TEXT_META,
            );
            ui.add_space(size::ROW_GAP);
            for single in &singles {
                let (_, row) = crate::ui::frame::list_row(
                    ui,
                    Some((Icon::CodeFile, colour::KIND_CODE)),
                    &single.name,
                    &single.file,
                    0,
                    false,
                );
                #[cfg(test)]
                crate::ui::test_window::note(&row, &single.name);
                if row.clicked() {
                    open = Some(single.file.clone());
                }
                row.on_hover_text("Open its code");
            }
            ui.add_space(size::ROW_GAP);
            let button = widgets::plain(ui, "+ Code for the whole game");
            #[cfg(test)]
            crate::ui::test_window::note(&button, "+ Code for the whole game");
            new = button.clicked();
        });
        if let Some(file) = open {
            self.open_code_of(&file);
        }
        if new {
            self.ask_code_for(NewFile::Code, super::new_files::CodeFor::Game);
        }
    }
}

/// Every module of the project's code, for + Code on the level, marking
/// those the level has already.
pub(super) fn level_offers(checked: Option<&Checked>, level: &[Component]) -> Vec<CodeOffer> {
    checked
        .map(|c| {
            c.modules
                .iter()
                .map(|m| CodeOffer {
                    module: m.name.clone(),
                    file: m.file.clone(),
                    on: level.iter().any(|l| l.module == m.name),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// What a card's menu asked for that the cards can't do themselves.
enum Asked {
    /// Open code: the file, on the code page.
    Open(String),
    /// Show the file in the Library.
    Show(String),
}

/// The components' cards of `id`, each changed in place; once a field lets
/// go, the name of the step its change makes, for the caller to keep.
fn component_cards(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    checked: Option<&Checked>,
    asked: &mut Option<Asked>,
) -> Option<String> {
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let mut code = entity.code.clone();
    let kept = cards_of(ui, &mut code, &name, pending, checked, asked);
    if world.get(id)?.code != code {
        world.get_mut(id)?.code = code;
    }
    kept
}

/// The cards of the components `code` (an entity's, called `name`, or the
/// level's own), each changed in place; once a field lets go, the name of
/// the step its change makes, for the caller to keep.
fn cards_of(
    ui: &mut egui::Ui,
    code: &mut Vec<Component>,
    name: &str,
    pending: &mut Pending,
    checked: Option<&Checked>,
    asked: &mut Option<Asked>,
) -> Option<String> {
    let mut holding = false;
    let mut removed = None;
    // A card dragged by its title to another place among them.
    let held_id = ui.id().with("component card dragged");
    let held: Option<usize> = ui.data(|d| d.get_temp(held_id));
    let mut rects = Vec::with_capacity(code.len());
    let mut dropped = None;
    for (at, component) in code.iter_mut().enumerate() {
        let module = checked.and_then(|c| c.module(&component.module));
        let outcome = ui
            .push_id(("component", at), |ui| {
                card(ui, name, component, module, checked.is_none(), pending)
            })
            .inner;
        rects.push(outcome.rect);
        if outcome.title.drag_started_by(egui::PointerButton::Primary) {
            ui.data_mut(|d| d.insert_temp(held_id, at));
        }
        if outcome.title.drag_stopped() {
            dropped = outcome.title.interact_pointer_pos().map(|p| p.y);
        }
        holding |= outcome.holding;
        match outcome.asked {
            Some(CardAsk::Remove) => removed = Some(at),
            Some(CardAsk::Open(file)) => *asked = Some(Asked::Open(file)),
            Some(CardAsk::Show(file)) => *asked = Some(Asked::Show(file)),
            Some(CardAsk::Reset) | None => {}
        }
    }
    let place_at = |y: f32| {
        rects
            .iter()
            .position(|r| y < r.center().y)
            .unwrap_or(rects.len())
    };
    if held.is_some()
        && let Some(y) = ui.input(|i| i.pointer.latest_pos()).map(|p| p.y)
    {
        let place = place_at(y);
        let line_y = rects.get(place).map_or_else(
            || rects.last().map_or(y, |r| r.bottom() + size::GAP / 2.0),
            |r| r.top() - size::GAP / 2.0,
        );
        let across = ui.max_rect().x_range();
        ui.painter()
            .hline(across, line_y, egui::Stroke::new(2.0, colour::ACCENT));
    }
    if let (Some(from), Some(y)) = (held, dropped) {
        ui.data_mut(|d| d.remove::<usize>(held_id));
        if move_component(code, from, place_at(y)) {
            pending.step = Some(format!("Reorder {name}'s components"));
        }
    }
    if let Some(at) = removed {
        let gone = code.remove(at);
        pending.step = Some(format!("Remove {} from {name}", gone.module));
    }
    if holding {
        return None;
    }
    pending.take()
}

/// Moves component `from` to before the one at `to` (as they were
/// counted); whether it moved.
fn move_component(code: &mut Vec<Component>, from: usize, to: usize) -> bool {
    let to = if to > from { to - 1 } else { to };
    if from >= code.len() || to == from {
        return false;
    }
    let component = code.remove(from);
    code.insert(to.min(code.len()), component);
    true
}

/// What a card's ⋯ menu asked for.
enum CardAsk {
    Reset,
    Remove,
    Open(String),
    Show(String),
}

/// What drawing a card came to.
struct CardOutcome {
    /// Whether a field still holds on (being dragged or typed in).
    holding: bool,
    asked: Option<CardAsk>,
    /// Its title row, to drag it by.
    title: egui::Response,
    /// The whole card.
    rect: egui::Rect,
}

/// One component's card: its module's fields, or why it has none to show.
fn card(
    ui: &mut egui::Ui,
    entity: &str,
    component: &mut Component,
    module: Option<&Module>,
    reading: bool,
    pending: &mut Pending,
) -> CardOutcome {
    let asked = std::cell::Cell::new(None);
    let file = module.map(|m| m.file.clone());
    let title = component.module.clone();
    let mut holding = false;
    let (_, title_row, rect) = fields::card_folding(
        ui,
        &title,
        |ui| {
            if module.is_some() && widgets::menu_row(ui, "Reset to starting values", "").clicked() {
                asked.set(Some(CardAsk::Reset));
                ui.close();
            }
            if let Some(file) = &file {
                if widgets::menu_item(ui, Icon::External, open_words(file), false).clicked() {
                    asked.set(Some(CardAsk::Open(file.clone())));
                    ui.close();
                }
                let show = format!("Show {file} in the Library");
                if widgets::menu_item(ui, Icon::Library, &show, false).clicked() {
                    asked.set(Some(CardAsk::Show(file.clone())));
                    ui.close();
                }
            }
            let remove = format!("Remove {title}");
            if widgets::menu_item(ui, Icon::Trash, &remove, false).clicked() {
                asked.set(Some(CardAsk::Remove));
                ui.close();
            }
        },
        |ui| {
            let Some(module) = module else {
                widgets::sentence(
                    ui,
                    &if reading {
                        "The game's code is being read…".to_string()
                    } else {
                        format!(
                            "No file of the game's code has a module called {title} now, so \
                             it isn't put on {entity} while playing. Its values are kept."
                        )
                    },
                );
                return;
            };
            ui.horizontal(|ui| {
                widgets::label(ui, &module.file, text::mono(), colour::TEXT_META);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::plain(ui, open_words(&module.file)).clicked() {
                        asked.set(Some(CardAsk::Open(module.file.clone())));
                    }
                });
            });
            let mut group: Option<&str> = None;
            for field in &module.fields {
                if field.group.as_deref() != group {
                    group = field.group.as_deref();
                    if let Some(heading) = group {
                        fields::group_heading(ui, heading);
                    }
                }
                ui.push_id(&field.name, |ui| {
                    holding |= field_row(ui, entity, &title, field, component, pending);
                });
            }
            for trouble in game::code::troubles(component, std::slice::from_ref(module)) {
                let (Trouble::NoField(name) | Trouble::Misfit(name)) = &trouble else {
                    continue;
                };
                ui.push_id(("kept", name.as_str()), |ui| {
                    if kept_value(ui, name, &trouble, component.values.get(name)) {
                        component.values.remove(name);
                        pending.step = Some(format!("Forget {entity}'s old {title} {name}"));
                    }
                });
            }
        },
    );
    let mut asked = asked.into_inner();
    if let Some(CardAsk::Reset) = asked {
        component.values.clear();
        pending.step = Some(format!("Reset {entity}'s {title}"));
        asked = None;
    }
    CardOutcome {
        holding,
        asked,
        title: title_row,
        rect,
    }
}

/// A field's row: its setting, as its type shows it, and its tip and
/// range under it. A change goes into `component`'s values. Whether the
/// field still holds on.
fn field_row(
    ui: &mut egui::Ui,
    entity: &str,
    module: &str,
    field: &Field,
    component: &mut Component,
    pending: &mut Pending,
) -> bool {
    let saved = component
        .values
        .get(&field.name)
        .filter(|v| field.ty.fits(v))
        .cloned();
    let set_here = saved.is_some();
    let Some(mut value) = saved
        .or_else(|| field.start.clone())
        .or_else(|| field.ty.plain_start())
    else {
        // A type the editor doesn't set: shown, set in code.
        fields::code_row(ui, &field.name, |ui| {
            let Type::Other(ty) = &field.ty else {
                return;
            };
            widgets::shortened(
                ui,
                &format!("{ty}, set in code"),
                text::row(),
                colour::TEXT_META,
            );
        });
        return false;
    };
    let was = value.clone();
    let step = || format!("Change {entity}'s {module} {}", field.name);
    let mut holding = false;
    fields::code_row(ui, &field.name, |ui| match (&field.ty, &mut value) {
        (Type::Int | Type::Float, number) => {
            let whole = field.ty == Type::Int;
            let mut x = match number {
                Saved::Int(n) => *n as f64,
                Saved::Float(x) => *x,
                _ => 0.0,
            };
            let mut shape = if whole {
                Number::whole(i64::MIN as f64, i64::MAX as f64)
            } else {
                Number {
                    decimals: 2,
                    ..Number::default()
                }
            };
            let box_w = match field.range {
                Some((low, high)) => {
                    let room = ui.available_width();
                    let box_w = size::SLIDER_NUMBER_W.min(room / 2.0);
                    ui.allocate_ui(egui::vec2(room - box_w - size::GAP, size::FIELD_H), |ui| {
                        let r = fields::slider(ui, &field.name, &mut x, low, high);
                        holding |= pending.note(&r, step);
                    });
                    shape.range = low..=high;
                    box_w
                }
                None => f32::INFINITY,
            };
            let r = fields::number_box(ui, &field.name, &mut x, &shape, box_w);
            holding |= pending.note(&r, step);
            *number = if whole {
                Saved::Int(x.round() as i64)
            } else {
                Saved::Float(x)
            };
        }
        (Type::Bool, Saved::Bool(on)) => {
            let r = fields::checkbox(ui, &field.name, on);
            pending.note(&r, step);
        }
        (Type::Text, Saved::Text(words)) => {
            let r = fields::text_box(ui, &field.name, words, "", f32::INFINITY);
            holding |= pending.note(&r, step);
        }
        (Type::Vector2, Saved::Numbers(xy)) if xy.len() == 2 => {
            let width = fields::share_of(ui, 2);
            for (n, axis) in [(0, Axis::X), (1, Axis::Y)] {
                let r = fields::number_box(
                    ui,
                    &format!("{} {}", field.name, axis.letter()),
                    &mut xy[n],
                    &Number::default().on(axis),
                    width,
                );
                holding |= pending.note(&r, step);
            }
        }
        (Type::Colour, Saved::Numbers(rgba)) if rgba.len() == 4 => {
            let mut shown = [0.0f32; 4];
            for (n, v) in rgba.iter().enumerate() {
                shown[n] = *v as f32;
            }
            let (changed, held) = fields::colour_box(ui, &field.name, &mut shown, false);
            if changed {
                pending.step = Some(step());
                for (n, v) in shown.iter().enumerate() {
                    rgba[n] = f64::from(*v);
                }
            }
            holding |= held;
        }
        (Type::Option { options, .. }, Saved::Text(path)) => {
            let choices: Vec<&str> = options.iter().map(String::as_str).collect();
            let mut chosen = choices
                .iter()
                .position(|c| *c == path.as_str())
                .unwrap_or(0);
            if fields::dropdown(ui, &field.name, &mut chosen, &choices, f32::INFINITY)
                && let Some(option) = options.get(chosen)
            {
                path.clone_from(option);
                pending.step = Some(step());
            }
        }
        _ => {}
    });
    if value != was {
        component.values.insert(field.name.clone(), value);
    }
    let range = field.range.map(|(low, high)| {
        let shown = |x: f64| {
            if field.ty == Type::Int {
                format!("{}", x as i64)
            } else {
                format!("{x}")
            }
        };
        format!("{} to {}", shown(low), shown(high))
    });
    let mut under: Vec<String> = field.tip.iter().cloned().chain(range).collect();
    if !set_here && field.start.is_none() && field.ty.is_shown() {
        under.push("starts as its code works it out, until set here".to_string());
    }
    if !under.is_empty() {
        fields::tip_line(ui, &under.join(" · "));
    }
    holding
}

/// A value kept for a field the module no longer has, or can no longer
/// hold, with Forget it: whether it was clicked.
fn kept_value(ui: &mut egui::Ui, name: &str, trouble: &Trouble, value: Option<&Saved>) -> bool {
    let shown = match value {
        Some(Saved::Int(n)) => n.to_string(),
        Some(Saved::Float(x)) => x.to_string(),
        Some(Saved::Bool(b)) => b.to_string(),
        Some(Saved::Text(t)) => format!("\"{t}\""),
        Some(Saved::Numbers(list)) => format!(
            "[{}]",
            list.iter()
                .map(f64::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        None => String::new(),
    };
    let why = match trouble {
        Trouble::Misfit(_) => {
            format!("Kept from before: {name} = {shown}, which {name} can't hold now.")
        }
        _ => format!("Kept from before: {name} = {shown}, no field by that name now."),
    };
    let mut forget = false;
    egui::Frame::new()
        .stroke(egui::Stroke::new(
            size::LINE,
            crate::ui::theme::mix(colour::WARNING, colour::CARD, 0.4),
        ))
        .corner_radius(egui::CornerRadius::same(size::radius::CARD))
        .inner_margin(egui::Margin::same(size::GAP as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(
                egui::Label::new(
                    egui::RichText::new(why)
                        .font(text::small())
                        .color(colour::WARNING),
                )
                .wrap(),
            );
            let button = widgets::plain(ui, "Forget it");
            #[cfg(test)]
            crate::ui::test_window::note(&button, &format!("Forget {name}"));
            forget = button.clicked();
        });
    forget
}

/// A module + Code's menu shows: its name, its file, and whether the
/// entity has it already (shown greyed).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct CodeOffer {
    pub(super) module: String,
    pub(super) file: String,
    pub(super) on: bool,
}

/// Every module in the game's code, for + Code's menu on the entity `id`,
/// in the order written.
pub(super) fn code_offers(
    checked: Option<&Checked>,
    world: &World,
    id: EntityId,
) -> Vec<CodeOffer> {
    let has: Vec<&str> = world
        .get(id)
        .map(|e| e.code.iter().map(|c| c.module.as_str()).collect())
        .unwrap_or_default();
    checked
        .map(|c| {
            c.modules
                .iter()
                .map(|m| CodeOffer {
                    module: m.name.clone(),
                    file: m.file.clone(),
                    on: has.contains(&m.name.as_str()),
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "code_cards_tests.rs"]
mod tests;
