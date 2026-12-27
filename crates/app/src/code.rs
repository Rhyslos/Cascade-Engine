//! Game code in the editor: reading the game's code,
//! checking it, and what it offers as components.
//!
//! The game's code is the test scene's built-in `scene.cas` while the test
//! scene is open, or every `.cas` file in a project's folder, loaded through
//! a hidden first file that imports each ([`game::code::root`]). [`check`]
//! reads the files, translates them as the game will run them (so their
//! mistakes are known before Play) and asks Cas what each module offers
//! ([`game::code::modules`]). It's slow enough to run on a thread of its own
//! ([`Checker`]), started again whenever the files or the game's names
//! change.

use game::bridge::ClipNames;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

/// The test scene's game code, built in, written in Cas: its modules are
/// the test scene's entities' components ([`crate::scene::test_level`]).
/// It's never offered to game makers.
pub(crate) const SCENE: &str = include_str!("scene.cas");

/// The test scene's code file, as shown.
pub(crate) const SCENE_FILE: &str = "scene.cas";

/// The most bytes a `.cas` file may have.
pub(crate) const MAX_BYTES: usize = 1024 * 1024;

/// Whose code it is.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Whose {
    /// The test scene's own, built in.
    Scene,
    /// A project's: its `.cas` files, each by its path in the project and its
    /// full path on the disk.
    Project(Vec<(String, PathBuf)>),
}

/// What checking needs: whose code, and the game's names game code's
/// library holds (its actions, clips, tiles and tables).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Input {
    pub(crate) whose: Whose,
    /// Whether flows say which of their lines run, for a page to light up.
    pub(crate) watch: bool,
    /// The project's folder, where the library is left for an editor outside
    /// ([`crate::outside`]).
    pub(crate) folder: Option<PathBuf>,
    pub(crate) actions: Vec<String>,
    pub(crate) clips: ClipNames,
    pub(crate) tiles: Vec<String>,
    /// The project's tags and saved entities, by name.
    pub(crate) names: game::bridge::Names,
    /// The screens, each by its name and full path, read when checked.
    pub(crate) screen_files: Vec<(String, PathBuf)>,
    /// The conversations, each by its name and full path, read when
    /// checked.
    pub(crate) conversation_files: Vec<(String, PathBuf)>,
    /// The skeletons, each by its name, its file's ID and full path, read
    /// when checked: their bones are game code's `Bone`.
    pub(crate) skeleton_files: Vec<(String, String, PathBuf)>,
    /// The data tables, each by its file's name and full path, read when
    /// checked; the test scene's own comes first.
    pub(crate) tables: Vec<(String, PathBuf)>,
    /// The game's languages, each by its code and its lines file's full
    /// path (which may not be there yet), the main one first.
    pub(crate) lines_files: Vec<(String, PathBuf)>,
}

/// A mistake in the game's code, found before it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Mistake {
    /// Its file's path in the project (`player.cas`), or empty for the
    /// hidden first file.
    pub(crate) file: String,
    pub(crate) line: usize,
    pub(crate) words: String,
}

/// The game's code, read and checked.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Checked {
    /// The first file's text and name as shown: `scene.cas`, or the hidden
    /// file importing a project's files.
    pub(crate) main: (String, String),
    /// A project's files, each named as Cas imports it, with its text.
    pub(crate) others: Vec<(String, String)>,
    /// The library it was checked with.
    pub(crate) library: String,
    /// The data tables, read, each with its file's name.
    pub(crate) tables: Vec<(String, game::tables::Table)>,
    /// The project's tags and saved entities it was checked with.
    pub(crate) names: game::bridge::Names,
    /// The screens read, each with its name.
    pub(crate) screens: Vec<(String, game::screens::Screen)>,
    /// The conversations read, each with its name.
    pub(crate) conversations: Vec<(String, game::conversations::Conversation)>,
    /// The game's lines in each language, the main one first.
    pub(crate) translations: game::lines::Translations,
    /// The skeletons read, by their files' IDs, each with its name.
    pub(crate) skeletons: std::collections::BTreeMap<String, (String, game::skeletons::Skeleton)>,
    /// What each module offers as a component.
    pub(crate) modules: Vec<game::code::Module>,
    /// The code for the whole game: its single modules.
    pub(crate) singles: Vec<game::code::Single>,
    /// The game's own lists, for a screen's lists to show.
    pub(crate) lists: game::code::Lists,
    /// The events every entity sends itself (`Entered`, `Landed`).
    pub(crate) entity_events: Vec<game::code::Signature>,
    /// The links written in the game's files.
    pub(crate) links: Vec<game::code::CodeLink>,
    /// Its mistakes: none means it runs.
    pub(crate) mistakes: Vec<Mistake>,
    /// Files and tables left out, in words.
    pub(crate) notes: Vec<String>,
    /// The project's flows, each as it's read into the game.
    pub(crate) flows: Vec<CheckedFlow>,
    /// What flows know of the game: its names, its code and each other.
    pub(crate) known: std::sync::Arc<game::flow::shape::Known>,
    /// A finished game's code, compiled: nothing else of it is here.
    pub(crate) compiled: Option<std::sync::Arc<crate::shipped::Code>>,
}

/// A flow as it was read and turned into Cas.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct CheckedFlow {
    /// Its file's path in the project (`code/Slime.cflow`).
    pub(crate) path: String,
    /// The flow.
    pub(crate) flow: game::flow::Flow,
    /// Its Cas, the node each line is from, and what's wrong with it. The
    /// Cas is empty when it's left out of the game.
    pub(crate) made: game::flow::project::MadeFlow,
    /// What's wrong with it.
    pub(crate) mistakes: Vec<game::flow::to_cas::FlowMistake>,
}

impl CheckedFlow {
    /// Where a mistake is, in words: `Slime, at Play sound`.
    pub(crate) fn place(&self, mistake: &game::flow::to_cas::FlowMistake) -> String {
        let name = game::flow::project::module_name(&self.made.file);
        let page = self.flow.page_in(mistake.inside.as_deref());
        let known = game::flow::shape::Known::default();
        let view = game::flow::shape::View::inside(&self.flow, mistake.inside.as_deref(), &known);
        match page.node(&mistake.node) {
            Some(node) => format!("{name}, at {}", view.title(node)),
            None => name.to_string(),
        }
    }
}

impl Checked {
    /// The module called `name`, if the game's code has one.
    pub(crate) fn module(&self, name: &str) -> Option<&game::code::Module> {
        self.modules.iter().find(|m| m.name == name)
    }
}

/// A finished game's data, as [`check`] reads a project's, its code being
/// `code`: there's nothing to check.
pub(crate) fn shipped(input: &Input, code: std::sync::Arc<crate::shipped::Code>) -> Checked {
    let data = read_data(input);
    Checked {
        names: data.names,
        screens: data.screens,
        conversations: data.conversations,
        translations: data.translations,
        skeletons: data.skeletons,
        modules: code.modules.clone(),
        singles: code.singles.clone(),
        notes: data.notes,
        compiled: Some(code),
        ..Checked::default()
    }
}

/// What a game's code can name, read from its files.
#[derive(Default)]
struct Data {
    tables: Vec<(String, game::tables::Table)>,
    screens: Vec<(String, game::screens::Screen)>,
    conversations: Vec<(String, game::conversations::Conversation)>,
    translations: game::lines::Translations,
    skeletons: std::collections::BTreeMap<String, (String, game::skeletons::Skeleton)>,
    names: game::bridge::Names,
    notes: Vec<String>,
}

fn read_data(input: &Input) -> Data {
    let mut notes = Vec::new();
    let mut tables = Vec::new();
    for (name, path) in &input.tables {
        if name == crate::scene::WALKERS_FILE && path.as_os_str().is_empty() {
            if let Ok(table) = game::tables::read(crate::scene::WALKERS) {
                tables.push((name.clone(), table));
            }
            continue;
        }
        match crate::files::read_text(path, game::tables::MAX_BYTES)
            .and_then(|text| game::tables::read(&text).map_err(|e| e.0))
        {
            Ok(table) => tables.push((name.clone(), table)),
            Err(why) => notes.push(format!(
                "The table {name} is left out of game code: it can't be read ({why})."
            )),
        }
    }
    let mut screens = Vec::new();
    for (name, path) in &input.screen_files {
        match crate::files::read_text(path, game::screens::MAX_BYTES)
            .and_then(|text| game::screens::read(&text).map_err(|e| e.0))
        {
            Ok(screen) => screens.push((name.clone(), screen)),
            Err(why) => notes.push(format!(
                "The screen {name} is left out of the game: it can't be read ({why})."
            )),
        }
    }
    let mut conversations = Vec::new();
    for (name, path) in &input.conversation_files {
        match crate::files::read_text(path, game::conversations::MAX_BYTES)
            .and_then(|text| game::conversations::read(&text).map_err(|e| e.0))
        {
            Ok(conversation) => conversations.push((name.clone(), conversation)),
            Err(why) => notes.push(format!(
                "The conversation {name} is left out of the game: it can't be read ({why})."
            )),
        }
    }
    let mut translations = game::lines::Translations::default();
    for (code, path) in &input.lines_files {
        let lines = if crate::files::is_file(path) {
            match crate::files::read_text(path, game::lines::MAX_BYTES)
                .and_then(|text| game::lines::read(&text).map_err(|e| e.0))
            {
                Ok(lines) => lines,
                Err(why) => {
                    notes.push(format!(
                        "The lines for {code} are left out of the game: they can't be read ({why})."
                    ));
                    game::lines::Lines::default()
                }
            }
        } else {
            game::lines::Lines::default()
        };
        translations.languages.push((code.clone(), lines));
    }
    let mut skeletons = std::collections::BTreeMap::new();
    for (name, key, path) in &input.skeleton_files {
        match crate::files::read_text(path, game::skeletons::MAX_BYTES)
            .and_then(|text| game::skeletons::read(&text).map_err(|e| e.0))
        {
            Ok(skeleton) => {
                skeletons.insert(key.clone(), (name.clone(), skeleton));
            }
            Err(why) => notes.push(format!(
                "The skeleton {name} is left out of game code: it can't be read ({why})."
            )),
        }
    }
    let mut names = input.names.clone();
    names.text_keys = translations
        .languages
        .first()
        .map(|(_, lines)| lines.0.keys().cloned().collect())
        .unwrap_or_default();
    names.languages = translations
        .languages
        .iter()
        .map(|(code, _)| code.clone())
        .collect();
    // A 3D game's are its models', and there already.
    names
        .bones
        .extend(skeletons.values().map(|(name, skeleton)| {
            (
                name.clone(),
                skeleton.bones.iter().map(|b| b.name.clone()).collect(),
            )
        }));
    names.bone_clips = skeletons
        .values()
        .map(|(name, skeleton)| {
            (
                name.clone(),
                skeleton.clips.iter().map(|c| c.name.clone()).collect(),
            )
        })
        .collect();
    names.conversations = conversations.iter().map(|(name, _)| name.clone()).collect();
    names.screens = screens
        .iter()
        .map(|(name, screen)| {
            (
                name.clone(),
                screen.elements.iter().map(|e| e.name.clone()).collect(),
            )
        })
        .collect();
    let elements = screens.iter().flat_map(|(_, screen)| &screen.elements);
    for element in elements {
        let kept = matches!(element.shows, game::screens::Shows::TextBox { .. });
        let events = match kept {
            true => &mut names.kept_events,
            false => &mut names.screen_events,
        };
        let heard = element.heard().filter(|heard| !heard.is_empty());
        events.extend(heard.map(str::to_string));
    }
    Data {
        tables,
        screens,
        conversations,
        translations,
        skeletons,
        names,
        notes,
    }
}

/// Reads and checks the game's code as `input` says. It reads files, so
/// it's run on [`Checker`]'s thread, or once as Play starts.
pub(crate) fn check(input: &Input) -> Checked {
    let Data {
        tables,
        screens,
        conversations,
        translations,
        skeletons,
        names,
        mut notes,
    } = read_data(input);
    // The screens' values are read by code in the hidden first file,
    // which sees every file's names: which element each line is for.
    let mut screen_lines = Vec::new();
    // And the conversations' conditions and effects: which each line is.
    let mut talk_lines: Vec<(usize, String, String)> = Vec::new();
    let (library, table_notes) = game::bridge::library_with_tables(
        &input.actions,
        &input.clips,
        &input.tiles,
        &names,
        &tables,
    );
    notes.extend(table_notes);
    let mut flows = Vec::new();
    let mut known = game::flow::shape::Known::default();
    let (mut main, mut others) = match &input.whose {
        Whose::Scene => ((SCENE.to_string(), SCENE_FILE.to_string()), Vec::new()),
        Whose::Project(files) => {
            let mut others = Vec::new();
            for (path, full) in files.iter().take(game::code::MAX_FILES) {
                // A saved entity's built-in code is one of the game's files.
                if crate::level_file::is_entity_file(std::path::Path::new(path)) {
                    let read = crate::files::read_text(full, game::level::MAX_BYTES)
                        .and_then(|text| game::level::built_in(&text).map_err(|e| e.0));
                    match (read, game::code::built_in_name(path)) {
                        (Ok(None), _) => {}
                        (Ok(Some(text)), Some(name)) => others.push((name, text)),
                        (Ok(Some(_)), None) => notes.push(format!(
                            "{path}'s built-in code is left out of game code: Cas can't import \
                             a file with that name. Use letters, digits, `_`, `-`, spaces and \
                             `.` in its name and its folders' names."
                        )),
                        (Err(why), _) => notes.push(format!(
                            "{path}'s built-in code is left out of game code: {why}."
                        )),
                    }
                    continue;
                }
                if let Some(read) = read_flow(path, full) {
                    match read {
                        Ok(flow) => flows.push(flow),
                        Err(why) => notes.push(why),
                    }
                    continue;
                }
                let Some(name) = game::code::cas_name(path) else {
                    notes.push(format!(
                        "{path} is left out of game code: Cas can't import a file with that \
                         name. Use letters, digits, `_`, `-`, spaces and `.` in its name and \
                         its folders' names."
                    ));
                    continue;
                };
                match crate::files::read_text(full, MAX_BYTES) {
                    Ok(text) => others.push((name, text)),
                    Err(why) => {
                        notes.push(format!("{path} is left out of game code: {why}."));
                    }
                }
            }
            known = make_flows(
                &mut flows,
                &mut others,
                &library,
                &names,
                &tables,
                input.watch,
            );
            let files: Vec<String> = others.iter().map(|(n, _)| n.clone()).collect();
            let mut root = game::code::root(&files);
            if !screens.is_empty() {
                let before = root.trim_end().trim_end_matches("end").to_string();
                let skip = before.lines().count();
                let (code, lines) = game::screens::code(&screens);
                screen_lines = lines
                    .into_iter()
                    .map(|(line, screen, element)| (line + skip, screen, element))
                    .collect();
                root = format!("{before}{code}end\n");
            }
            if conversations
                .iter()
                .any(|(_, c)| !game::conversations::code(c).is_empty())
            {
                let before = root.trim_end().trim_end_matches("end").to_string();
                let skip = before.lines().count();
                let (code, lines) = game::conversations::cas_code(&conversations);
                talk_lines = lines
                    .into_iter()
                    .map(|(line, conversation, key)| (line + skip, conversation, key))
                    .collect();
                root = format!("{before}{code}end\n");
            }
            ((root, game::code::ROOT.to_string()), others)
        }
    };
    // The screens' and conversations' code uses the engine's library by
    // name, as any game code does (`Language.text(…)`, `Settings.volume`):
    // what it uses and doesn't import yet is brought in at the top of the
    // hidden file, the lines said as the screens' and conversations' moved
    // down one.
    if main.1 == game::code::ROOT
        && let Some(line) = library_import(&main.0, &library)
    {
        main.0 = format!("{line}\n{}", main.0);
        for (at, _, _) in screen_lines.iter_mut().chain(talk_lines.iter_mut()) {
            *at += 1;
        }
    }
    let mut found = game::code::check(&main.0, &main.1, &others, &library);
    // A flow whose Cas has a mistake is left out, its node named, and the
    // rest checked again, so one broken flow never stops the game.
    while flow_mistakes(&mut flows, &found.mistakes) {
        for flow in flows.iter().filter(|f| f.made.text.is_empty()) {
            others.retain(|(name, _)| *name != flow.made.file);
            let import = format!("import all from \"{}\";\n", flow.made.file);
            if main.0.contains(&import) {
                main.0 = main.0.replacen(&import, "\n", 1);
            }
        }
        found = game::code::check(&main.0, &main.1, &others, &library);
    }
    let game::code::Found {
        mistakes: found,
        mut modules,
        singles,
        entity_events,
        mut links,
        lists,
        ..
    } = found;
    // A flow's module is in the flow, not in a file of Cas.
    let files = modules
        .iter_mut()
        .map(|m| &mut m.file)
        .chain(links.iter_mut().map(|l| &mut l.file));
    for file in files {
        if let Some(flow) = flows
            .iter()
            .find(|f| file.strip_suffix(".cas") == Some(&f.made.file))
        {
            file.clone_from(&flow.path);
        }
    }
    let mut mistakes: Vec<Mistake> = found
        .into_iter()
        .map(|m| {
            let element = screen_lines.iter().find(|(line, _, _)| *line == m.line);
            let talk = talk_lines.iter().find(|(line, _, _)| *line == m.line);
            if m.file == game::code::ROOT
                && let Some((_, conversation, key)) = talk
            {
                Mistake {
                    file: format!("{conversation}.{}", game::conversations::EXTENSION),
                    line: 0,
                    words: format!("{key}: {}", library_words(&m.words)),
                }
            } else if m.file == game::code::ROOT
                && let Some((_, screen, element)) = element
            {
                Mistake {
                    file: format!("{screen}.{}", game::screens::EXTENSION),
                    line: 0,
                    words: format!("{element}: {}", words_on_a_screen(&library_words(&m.words))),
                }
            } else if m.file == game::code::ROOT {
                Mistake {
                    file: String::new(),
                    line: 0,
                    words: root_mistake(&m.words),
                }
            } else {
                Mistake {
                    file: m.file,
                    line: m.line,
                    words: library_words(&m.words),
                }
            }
        })
        .collect();
    // A mistake in a list's items is found again in each of its parts.
    let mut said: Vec<(String, String)> = Vec::new();
    mistakes.retain(|m| {
        let on_a_screen = m.file.ends_with(game::screens::EXTENSION);
        let words = m.words.split_once(": ").map_or("", |(_, words)| words);
        let known = (m.file.clone(), words.to_string());
        let again = on_a_screen && said.contains(&known);
        said.push(known);
        !again
    });
    mistakes.extend(lists_unsaid(&screens));
    mistakes.extend(boxes_amiss(&screens, &names.screen_events));
    Checked {
        main,
        others,
        library,
        tables,
        names,
        screens,
        conversations,
        translations,
        skeletons,
        modules,
        singles,
        lists,
        entity_events,
        links,
        mistakes,
        notes,
        flows,
        known: std::sync::Arc::new(known),
        compiled: None,
    }
}

/// The file at `path` as a flow, if it's one; why it can't be read, when it
/// can't.
fn read_flow(path: &str, full: &std::path::Path) -> Option<Result<CheckedFlow, String>> {
    if crate::library::Kind::of(std::path::Path::new(path)) != crate::library::Kind::Flow {
        return None;
    }
    let Some(file) = game::flow::project::cas_name(path) else {
        return Some(Err(format!(
            "The flow {path} is left out of the game: game code can't use its name or its \
             folders'. Use letters and digits."
        )));
    };
    Some(
        crate::files::read_text(full, game::flow::MAX_BYTES)
            .and_then(|text| game::flow::read(&text).map_err(|e| e.0))
            .map(|flow| CheckedFlow {
                path: path.to_string(),
                flow,
                made: game::flow::project::MadeFlow {
                    file,
                    ..Default::default()
                },
                mistakes: Vec::new(),
            })
            .map_err(|why| {
                format!("The flow {path} is left out of the game: it can't be read ({why}).")
            }),
    )
}

/// Turns the project's `flows` into Cas beside its code files (`others`),
/// each knowing them and each other: what they know.
fn make_flows(
    flows: &mut [CheckedFlow],
    others: &mut Vec<(String, String)>,
    library: &str,
    names: &game::bridge::Names,
    tables: &[(String, game::tables::Table)],
    watch: bool,
) -> game::flow::shape::Known {
    use game::flow::project;
    if flows.is_empty() {
        return game::flow::shape::Known::from_library(library);
    }
    let files: Vec<String> = others.iter().map(|(n, _)| n.clone()).collect();
    let code = game::code::check(&game::code::root(&files), game::code::ROOT, others, library);
    let game: Vec<project::GameFlow> = flows
        .iter()
        .map(|f| project::GameFlow {
            file: f.made.file.clone(),
            flow: f.flow.clone(),
        })
        .collect();
    let known = project::known(library, names, tables, &code, &game);
    for (flow, mut made) in flows.iter_mut().zip(project::make(&game, &known, watch)) {
        flow.mistakes = std::mem::take(&mut made.mistakes);
        if !made.text.is_empty() {
            others.push((made.file.clone(), made.text.clone()));
        }
        flow.made = made;
    }
    known
}

/// Gives each flow the mistakes Cas `found` in it, on the nodes they're
/// from, and leaves such a flow out; whether there were any.
fn flow_mistakes(flows: &mut [CheckedFlow], found: &[game::code::CodeMistake]) -> bool {
    let mut any = false;
    for flow in flows {
        let shown = format!("{}.cas", flow.made.file);
        for mistake in found.iter().filter(|m| m.file == shown) {
            if flow.made.text.is_empty() {
                break;
            }
            let (inside, node) = flow
                .made
                .lines
                .get(mistake.line.saturating_sub(1))
                .cloned()
                .flatten()
                .unwrap_or_default();
            flow.mistakes.push(game::flow::to_cas::FlowMistake {
                inside,
                node,
                words: library_words(&mistake.words),
                warning: false,
            });
            any = true;
        }
        if found.iter().any(|m| m.file == shown) {
            flow.made.text.clear();
        }
    }
    any
}

/// [`check`], leaving the library in the project's folder for an editor
/// outside.
fn check_and_leave(input: &Input) -> Checked {
    let mut checked = check(input);
    if let Some(folder) = &input.folder
        && let Err(why) = crate::outside::leave_library(folder, &checked)
    {
        checked.notes.push(format!(
            "An editor outside, such as Ledger, can't know the engine's names in this game: its \
             library couldn't be written to the hidden folder `{}` ({why}).",
            cas::project::HOST_FOLDER
        ));
    }
    checked
}

/// How each of the library's states that names the game's own things is
/// added to: a fix said after a mistake naming an option it hasn't.
pub(crate) const LIBRARY_FIXES: &[(&str, &str)] = &[
    ("Action", "Add it in File › Project settings › Actions."),
    (
        "Tag",
        "Add it in File › Project settings › Tags, or with + Tag on an entity's card.",
    ),
    (
        "Palette",
        "Add it in File › Project settings › Palettes, or with New… on the Look card.",
    ),
    (
        "DrawLayer",
        "Add it in File › Project settings › Draw layers.",
    ),
    (
        "Feature",
        "Add it in File › Export…, to the words an export has.",
    ),
    ("Lang", "Add it in File › Project settings › Languages."),
    (
        "ScreenFile",
        "Make it with File › New screen…, named as the code names it.",
    ),
    (
        "EntityFile",
        "Make it with File › New entity…, named as the code names it.",
    ),
    (
        "LevelFile",
        "Make it with File › New level…, named as the code names it.",
    ),
    (
        "Conversation",
        "Make it with File › New conversation…, named as the code names it.",
    ),
    (
        "EffectFile",
        "Make it with File › New effect…, named as the code names it.",
    ),
    (
        "Moment",
        "Make it with File › New moment…, named as the code names it.",
    ),
    (
        "SoundFile",
        "Bring the sound in with File › Import…, named as the code names it.",
    ),
];

/// The library's names that were changed, each with what it's called now.
const RENAMED: &[(&str, &str)] = &[
    ("Clip", "Animation"),
    ("ClipsFile", "AnimationsFile"),
    ("ClipEnded", "AnimationEnded"),
    ("BoneClip", "BoneAnimation"),
    ("clip", "animation"),
    ("clips", "animations"),
    ("boneClip", "boneAnimation"),
];

/// A mistake about a name of the library's that was changed, saying what
/// it's called now.
fn renamed_words(words: &str) -> Option<String> {
    let (before, rest) = [
        "game.cas has nothing called `",
        "`Entity` has no",
        "know the type `",
    ]
    .into_iter()
    .find_map(|start| words.split_once(start))?;
    let rest = match before {
        "An " => rest.split_once(" called `")?.1,
        _ => rest,
    };
    let (was, _) = rest.split_once('`')?;
    let (_, now) = RENAMED.iter().find(|(old, _)| *old == was)?;
    Some(format!(
        "`{was}` is called `{now}` now. Write `{now}` here instead."
    ))
}

/// Cas's words for a mistake, said for Cascade: the library imported from
/// `"game"` is no file of the project (`game.cas` isn't there to add to),
/// and an option missing from one of the library's states of the game's
/// own things says where to add it, never listing the stand-in a state
/// has while there are none (`NoScreenFilesYet`).
pub(crate) fn library_words(words: &str) -> String {
    if let Some(renamed) = renamed_words(words) {
        return renamed;
    }
    if let Some(rest) = words.strip_prefix("game.cas has nothing called `")
        && let Some((name, _)) = rest.split_once('`')
    {
        return format!(
            "Cascade's library (`\"game\"`) has nothing called `{name}`. Check its spelling against the guide's list of what game code can use."
        );
    }
    let Some(rest) = words.strip_prefix('`') else {
        return words.to_string();
    };
    let Some((state, rest)) = rest.split_once("` has no option called `") else {
        return words.to_string();
    };
    let Some(fix) = LIBRARY_FIXES
        .iter()
        .find(|(name, _)| *name == state)
        .map(|(_, fix)| *fix)
    else {
        return words.to_string();
    };
    let Some((option, after)) = rest.split_once("`.") else {
        return words.to_string();
    };
    let none_yet = after
        .trim()
        .strip_prefix("Its options are `")
        .and_then(|o| o.strip_suffix("`."))
        .is_some_and(|o| o.starts_with("No") && o.ends_with("Yet") && !o.contains('`'));
    let listed = if none_yet {
        " The game has none yet.".to_string()
    } else {
        after.to_string()
    };
    format!("`{state}` has no option called `{option}`.{listed} {fix}")
}

/// The `import` line bringing in the names of game code's `library` that
/// `root` uses but doesn't import yet, if there are any: words in its code
/// and its texts' braces that the library exports.
pub(crate) fn library_import(root: &str, library: &str) -> Option<String> {
    let words = |text: &str| -> Vec<String> {
        text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .filter(|w| w.chars().next().is_some_and(|c| c.is_ascii_alphabetic()))
            .map(str::to_string)
            .collect()
    };
    let exported: std::collections::BTreeSet<String> = library
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("export "))
        .filter_map(|rest| {
            words(rest).into_iter().find(|w| {
                !matches!(
                    w.as_str(),
                    "single" | "module" | "state" | "data" | "event" | "method" | "all"
                )
            })
        })
        .collect();
    let mut imported = std::collections::BTreeSet::new();
    let mut used = std::collections::BTreeSet::new();
    for line in root.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("--") {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("import ") {
            imported.extend(words(rest));
            continue;
        }
        used.extend(words(line).into_iter().filter(|w| exported.contains(w)));
    }
    let wanted: Vec<String> = used.difference(&imported).cloned().collect();
    (!wanted.is_empty()).then(|| {
        format!(
            "import {} from \"{}\";",
            wanted.join(", "),
            game::bridge::LIBRARY
        )
    })
}

/// A mistake in the hidden first file in words: two of the game's files
/// export the same name, which it imports from both.
fn root_mistake(message: &str) -> String {
    let named = message
        .split('`')
        .nth(1)
        .map_or_else(|| "a name".to_string(), |n| format!("`{n}`"));
    format!(
        "Two of the game's files export {named}, so the game's code can't load them together. \
         Rename one, or take `export` off one (a module needn't be exported to be a \
         component)."
    )
}

/// The lists of `screens` whose items don't say what each is.
fn lists_unsaid(screens: &[(String, game::screens::Screen)]) -> Vec<Mistake> {
    let mut found = Vec::new();
    for (screen, shown) in screens {
        for element in &shown.elements {
            if let game::screens::Shows::List { from, each, .. } = &element.shows
                && !from.trim().is_empty()
                && each.trim().is_empty()
            {
                found.push(Mistake {
                    file: format!("{screen}.{}", game::screens::EXTENSION),
                    line: 0,
                    words: format!(
                        "{}: choose what each of its items is, under Each is a.",
                        element.name
                    ),
                });
            }
        }
    }
    found
}

/// A mistake for each text box that can't work: one in a list, whose items
/// would all have the same words, and one heard as something pressed is
/// (`pressed`), which carries other values.
fn boxes_amiss(screens: &[(String, game::screens::Screen)], pressed: &[String]) -> Vec<Mistake> {
    let mut found = Vec::new();
    for (screen, shown) in screens {
        for element in &shown.elements {
            let game::screens::Shows::TextBox { heard, .. } = &element.shows else {
                continue;
            };
            let name = &element.name;
            let mut say = |words: String| {
                found.push(Mistake {
                    file: format!("{screen}.{}", game::screens::EXTENSION),
                    line: 0,
                    words,
                });
            };
            if let Some(list) = shown.list_of(element) {
                say(format!(
                    "{name}: a text box can't be in a list, as every item would have the same words. Drag it out of {}, onto the panel round it.",
                    list.name
                ));
            }
            if pressed.contains(heard) {
                say(format!(
                    "{name}: a button sends {heard} too, with other values. Give the text box a name of its own under When kept, like {heard}Typed."
                ));
            }
        }
    }
    found
}

/// A mistake's `words` as they help where the code is on a screen: there's no
/// file to bring a name into, and `item` is a list's.
fn words_on_a_screen(words: &str) -> String {
    let unknown = ["item", "number"]
        .into_iter()
        .find(|name| words.starts_with(&format!("Cas doesn't know `{name}`")));
    if let Some(name) = unknown {
        let what = match name {
            "item" => "is one of the items of the list a part is in",
            _ => "is an item's place in the list a part is in, from 0",
        };
        return format!(
            "`{name}` {what}. Put this part in a list, and write what the list shows in the list's own Items, like `Bag.slots`."
        );
    }
    let exported = words.split_once(", then bring it in at the top of this file");
    exported.map_or_else(|| words.to_string(), |(there, _)| format!("{there}."))
}

/// Checks the game's code on a thread of its own, keeping the last result.
#[derive(Debug, Default)]
pub(crate) struct Checker {
    /// What was last asked for, and the Library's revision then.
    asked: Option<(Input, u64)>,
    /// Asked for again while a check was under way: started once it ends.
    again: bool,
    waiting: Option<Receiver<(Checked, Changed)>>,
    /// What the check under way is of.
    checking: Option<(Input, u64)>,
    /// The last result, once there is one.
    pub(crate) last: Option<Checked>,
    /// What that was the check of, the Library's revision then, and when each
    /// of its files was last changed.
    of: Option<(Input, u64, Changed)>,
}

/// When each file a check reads was last changed, in their order.
type Changed = Vec<Option<std::time::SystemTime>>;

impl Input {
    /// When each file it has read was last changed.
    fn changed(&self) -> Changed {
        let code = match &self.whose {
            Whose::Scene => &[][..],
            Whose::Project(files) => files,
        };
        let skeletons = self.skeleton_files.iter().map(|(_, _, path)| path);
        [
            code,
            &self.screen_files,
            &self.conversation_files,
            &self.tables,
            &self.lines_files,
        ]
        .into_iter()
        .flatten()
        .map(|(_, path)| path)
        .chain(skeletons)
        .map(|path| std::fs::metadata(path).and_then(|m| m.modified()).ok())
        .collect()
    }
}

impl Checker {
    /// Asks for the code to be checked as `input` says, unless it was
    /// asked for the same at the same `revision` of the Library (which
    /// changes whenever the Library sees a file change).
    pub(crate) fn want(&mut self, input: Input, revision: u64) {
        let asked = Some((input, revision));
        if self.asked == asked {
            return;
        }
        self.asked = asked;
        if self.waiting.is_some() {
            self.again = true;
        } else {
            self.start();
        }
    }

    fn start(&mut self) {
        let Some((input, revision)) = self.asked.clone() else {
            return;
        };
        self.checking = Some((input.clone(), revision));
        let (send, receive) = channel();
        let started = std::thread::Builder::new()
            .name("checking game code".to_string())
            .spawn(move || {
                // Looked at first: one changed as it's read is read again.
                let changed = input.changed();
                let _ = send.send((check_and_leave(&input), changed));
            });
        if started.is_ok() {
            self.waiting = Some(receive);
        }
    }

    /// Checks the code as `input` says now, on this thread, and keeps the
    /// result as if `want` had asked for it: for the command line, which
    /// can't wait on a thread.
    pub(crate) fn check_now(&mut self, input: Input, revision: u64) {
        let changed = input.changed();
        self.last = Some(check_and_leave(&input));
        self.of = Some((input.clone(), revision, changed));
        self.asked = Some((input, revision));
    }

    /// The last check, if it's of `input` at `revision` and none of its files
    /// has changed since.
    pub(crate) fn as_it_is(&self, input: &Input, revision: u64) -> Option<Checked> {
        let (of, at, changed) = self.of.as_ref()?;
        let same = of == input && *at == revision && *changed == input.changed();
        same.then(|| self.last.clone())?
    }

    /// Takes in a finished check, if there is one; gives whether the last
    /// result changed.
    pub(crate) fn take(&mut self) -> bool {
        let Some(waiting) = &self.waiting else {
            return false;
        };
        let checked = match waiting.try_recv() {
            Ok(checked) => Some(checked),
            Err(std::sync::mpsc::TryRecvError::Empty) => return false,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => None,
        };
        self.waiting = None;
        let of = self.checking.take();
        if std::mem::take(&mut self.again) {
            self.start();
        }
        let Some((checked, times)) = checked else {
            return false;
        };
        self.of = of.map(|(input, rev)| (input, rev, times));
        let changed = self.last.as_ref() != Some(&checked);
        self.last = Some(checked);
        changed
    }
}

/// The game's checked code, ready to run on `world`: each entity's
/// components put on it, in the world's order and each entity's, with the
/// values chosen for their fields; one whose module isn't in the code is
/// passed over (Problems says so). Then the links made in the editor, each
/// made as the game starts (one that can't be is said in the Console).
/// `things` are the saved entities game code can make.
pub(crate) fn ready(
    checked: &Checked,
    seed: u64,
    world: &game::world::World,
    actions: &[String],
    clips: std::collections::BTreeMap<String, game::clips::Clips>,
    tiles: &[String],
    things: game::bridge::Things,
) -> Result<game::bridge::Bridge, game::bridge::ScriptError> {
    let (text, shown) = &checked.main;
    let mut bridge = match &checked.compiled {
        Some(code) => game::bridge::Bridge::ready_made(
            &code.program,
            seed,
            clips,
            &checked.names,
            code.machine_code,
        )?,
        None => game::bridge::Bridge::cas_with_tables(
            text,
            shown,
            seed,
            actions,
            clips,
            tiles,
            &checked.names,
            &checked.tables,
            &checked.others,
        )?,
    };
    bridge.set_things(things);
    put_components(&mut bridge, checked, world, &Default::default());
    Ok(bridge)
}

/// A new `.cas` file's text: one module named `module`, empty, or with an
/// example field and `update` to start from (`example`).
pub(crate) fn starter(module: &str, example: bool) -> String {
    if example {
        format!(
            "-- {module}: a component written in code. Put it on an entity with + Code in\n\
             -- Properties; its fields are its settings there.\n\
             import Input, Action from \"game\";\n\
             \n\
             module {module} {{\n    \
                 group \"Moving\";\n        \
                 float speed: 5 (0..20, \"How fast it moves, in units a second\");\n    \
\n\
             \n    \
                 update {{\n        \
                     Vector2 move: Input.axis(Action.Move);\n        \
                     entity.position +: move * speed * delta;\n    \
                 }}\n\
             }}\n\
             end\n"
        )
    } else {
        format!(
            "-- {module}: a component written in code. Put it on an entity with + Code in\n\
             -- Properties; its fields are its settings there.\n\
             \n\
             module {module} {{\n    \
                 init {{\n    \
                 }}\n\
             }}\n\
             end\n"
        )
    }
}

/// Where a mistake is, for its message: its file and line
/// (`player.cas, line 4`), or its file alone when it has no line (a
/// screen's or a conversation's, said by its element or place), or
/// nothing for one in no file.
pub(crate) fn mistake_place(mistake: &Mistake) -> String {
    match (mistake.file.is_empty(), mistake.line) {
        (true, _) => String::new(),
        (false, 0) => mistake.file.clone(),
        (false, line) => format!("{}, line {line}", mistake.file),
    }
}

/// A new `.cas` file's text for code for the whole game: one `single
/// module` named `module`, made once as the game starts, exported so
/// other files, screens and conversations can use it. `file` is the file as
/// Cas names it (`score`, `rules/score`), for the comment's `import` line.
pub(crate) fn single_starter(module: &str, file: &str) -> String {
    format!(
        "-- {module}: code for the whole game. It's on no entity: it's made once as the game\n\
         -- starts and kept from level to level. Screens and conversations use it by its\n\
         -- name ({module}.something); another code file first brings it in with:\n\
         --     import {module} from \"{file}\";\n\
         \n\
         export single module {module} {{\n    \
             init {{\n    \
             }}\n\
         }}\n\
         end\n"
    )
}

/// The module name a new file called `stem` gets: its letters and digits,
/// starting with a capital (`my walker` gives `MyWalker`), or `Code`.
pub(crate) fn module_name(stem: &str) -> String {
    let mut name = String::new();
    for word in stem.split(|c: char| !c.is_ascii_alphanumeric()) {
        let mut letters = word.chars();
        if let Some(first) = letters.next() {
            name.push(first.to_ascii_uppercase());
            name.extend(letters);
        }
    }
    if name.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
        name
    } else {
        "Code".to_string()
    }
}

/// Opens `path` in the program the computer uses for its kind of file (a
/// `.cas` file's code editor); says why not, if it can't.
pub(crate) fn open_outside(path: &std::path::Path) -> Result<(), String> {
    // Tests never start the computer's programs.
    if cfg!(test) {
        return Ok(());
    }
    let mut command = if cfg!(windows) {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", ""]).arg(path);
        c
    } else if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("open");
        c.arg(path);
        c
    } else {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(path);
        c
    };
    command
        .spawn()
        .map(drop)
        .map_err(|e| format!("the computer couldn't open it ({e})"))
}

#[cfg(test)]
#[path = "code_tests.rs"]
mod tests;

/// Gives every entity of `world` its components, with the values chosen
/// for their fields (one whose module isn't in `checked` is passed over;
/// those of `has` have theirs already),
/// then the links made in the editor: all made at the next tick.
pub(crate) fn put_components(
    bridge: &mut game::bridge::Bridge,
    checked: &Checked,
    world: &game::world::World,
    has: &std::collections::BTreeSet<game::world::EntityId>,
) {
    for (id, entity) in world.iter().filter(|(id, _)| !has.contains(id)) {
        for component in &entity.code {
            let Some(module) = checked.module(&component.module) else {
                continue;
            };
            let values = game::code::values_for(component, module)
                .into_iter()
                .map(|(field, saved)| (field.name.clone(), field.ty.clone(), saved))
                .collect();
            bridge.put_on_with(id, &component.module, values);
        }
    }
    for (id, entity) in world.iter() {
        for link in &entity.links {
            bridge.link_from(id, link.clone());
        }
    }
}

/// A saved entity file's world ready to be made by game code: its top,
/// and each of its entities' components with the values chosen for their
/// fields, typed by `checked`'s modules (a module it doesn't have is
/// passed over).
pub(crate) fn thing(
    checked: &Checked,
    world: game::world::World,
    top: game::world::EntityId,
) -> game::bridge::Thing {
    let mut parts = Vec::new();
    for (id, entity) in world.iter() {
        for component in &entity.code {
            let Some(module) = checked.module(&component.module) else {
                continue;
            };
            let values = game::code::values_for(component, module)
                .into_iter()
                .map(|(field, saved)| (field.name.clone(), field.ty.clone(), saved))
                .collect();
            parts.push((id, component.module.clone(), values));
        }
    }
    game::bridge::Thing {
        world,
        top: Some(top),
        parts,
    }
}
