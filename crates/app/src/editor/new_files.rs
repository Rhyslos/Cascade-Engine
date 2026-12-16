//! Making new files from the Library: the kinds its New menu offers
//! (`NewFile`), each with its kind's icon and colour, and the window that
//! asks for a new file's name before it's made (`ask_name`,
//! `naming_dialog`), so a code file's module, a screen's or a
//! conversation's name in game code, is right from the start.

use super::Editor;
use super::library_panel::{kind_colour, kind_icon};
use crate::library::Kind;
use crate::ui::widgets::{self, NameAnswer};

/// A kind of file the Library's New menu makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NewFile {
    Folder,
    Entity,
    Table,
    Screen,
    Conversation,
    Skeleton,
    Effect,
    Code,
}

impl NewFile {
    /// In the New menu's order.
    pub(super) const ALL: [Self; 8] = [
        Self::Folder,
        Self::Entity,
        Self::Table,
        Self::Screen,
        Self::Conversation,
        Self::Skeleton,
        Self::Effect,
        Self::Code,
    ];

    /// What it's called, in "New …".
    pub(super) fn word(self) -> &'static str {
        match self {
            Self::Folder => "folder",
            Self::Entity => "entity",
            Self::Table => "table",
            Self::Screen => "screen",
            Self::Conversation => "conversation",
            Self::Skeleton => "skeleton",
            Self::Effect => "effect",
            Self::Code => "code file",
        }
    }

    /// The kind of file it makes, for its icon and colour.
    pub(super) fn kind(self) -> Kind {
        match self {
            Self::Folder => Kind::Folder,
            Self::Entity => Kind::Entity,
            Self::Table => Kind::Table,
            Self::Screen => Kind::Screen,
            Self::Conversation => Kind::Conversation,
            Self::Skeleton => Kind::Skeleton,
            Self::Effect => Kind::Effect,
            Self::Code => Kind::Code,
        }
    }

    /// Its file's ending, with the dot; none for a folder.
    pub(super) fn ending(self) -> String {
        let ending = match self {
            Self::Folder => return String::new(),
            Self::Entity => crate::level_file::ENTITY_EXTENSION,
            Self::Table => game::tables::EXTENSION,
            Self::Screen => game::screens::EXTENSION,
            Self::Conversation => game::conversations::EXTENSION,
            Self::Skeleton => game::skeletons::EXTENSION,
            Self::Effect => game::effects::EXTENSION,
            Self::Code => "cas",
        };
        format!(".{ending}")
    }

    /// The name offered at first.
    fn first_name(self) -> &'static str {
        match self {
            Self::Folder => "Folder",
            Self::Entity => "Entity",
            Self::Table => "Table",
            Self::Screen => "Screen",
            Self::Conversation => "Talk",
            Self::Skeleton => "Skeleton",
            Self::Effect => "Effect",
            Self::Code => "Code",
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
    /// name (Code, Code 2…), before making it.
    pub(super) fn ask_name(&mut self, new: NewFile) {
        let mut typed = new.first_name().to_string();
        let mut n = 2;
        while self.name_taken(&format!("{typed}{}", new.ending())) {
            typed = format!("{} {n}", new.first_name());
            n += 1;
        }
        self.library_panel.naming = Some(Naming {
            new,
            typed,
            first: true,
            code_for: CodeFor::Library,
        });
    }

    /// Asks a new code file's name, for + Code: once it's made, its module
    /// goes where `code_for` says.
    pub(super) fn ask_code_for(&mut self, code_for: CodeFor) {
        self.ask_name(NewFile::Code);
        if let Some(naming) = &mut self.library_panel.naming {
            naming.code_for = code_for;
        }
    }

    /// Whether the Library's open folder holds a file called `file`.
    fn name_taken(&self, file: &str) -> bool {
        self.library.as_ref().is_some_and(|library| {
            library
                .root()
                .join(&self.library_panel.folder)
                .join(file)
                .exists()
        })
    }

    /// The window asking for a new file's name, while it's open; the file
    /// made once the name is given.
    pub(super) fn naming_dialog(&mut self, ctx: &eframe::egui::Context) {
        let Some(mut naming) = self.library_panel.naming.take() else {
            return;
        };
        let checked = check_name(naming.new, &naming.typed, &|file| self.name_taken(file));
        let (note, why) = match &checked {
            Ok(note) => (note.clone(), None),
            Err(why) => (String::new(), Some(why.as_str())),
        };
        let kind = naming.new.kind();
        let answer = widgets::name_dialog(
            ctx,
            "new file name",
            kind_icon(kind),
            kind_colour(kind),
            &format!("New {}", naming.new.word()),
            &mut naming.typed,
            naming.first,
            &note,
            why,
        );
        naming.first = false;
        match answer {
            NameAnswer::Typing => self.library_panel.naming = Some(naming),
            NameAnswer::Cancel => {}
            NameAnswer::Make => {
                if checked.is_ok() {
                    self.make_new(naming.new, naming.typed.trim(), naming.code_for);
                } else {
                    self.library_panel.naming = Some(naming);
                }
            }
        }
    }

    /// Makes a `new` file called `stem` in the Library's open folder, and
    /// opens it.
    fn make_new(&mut self, new: NewFile, stem: &str, code_for: CodeFor) {
        match new {
            NewFile::Folder => self.new_folder_named(stem),
            NewFile::Entity => self.new_entity_file(stem),
            NewFile::Table => self.new_table_file(stem),
            NewFile::Screen => self.new_screen_file(stem),
            NewFile::Conversation => self.new_conversation_file(stem),
            NewFile::Skeleton => self.new_skeleton_file(stem),
            NewFile::Effect => self.new_effect_file(stem),
            NewFile::Code => {
                let made = self.new_code_file(stem, code_for == CodeFor::Game);
                match (made, code_for) {
                    (Some(module), CodeFor::Entity(id)) => self.add_component(id, &module),
                    (Some(module), CodeFor::Level) => self.add_level_code(&module),
                    _ => {}
                }
            }
        }
    }

    /// Makes a folder called `stem` in the Library's open folder.
    fn new_folder_named(&mut self, stem: &str) {
        let Some(library) = &mut self.library else {
            return;
        };
        self.message = Some(match library.new_folder(&self.library_panel.folder, stem) {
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
