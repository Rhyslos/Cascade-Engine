//! What goes in a finished game: the project's files as the player reads
//! them, its code compiled, and what it knows of itself. Nothing of how it was
//! made: no code, no tables, and no code in its screens and conversations.

use super::Settings;
use crate::code::Checked;
use crate::library::{Entry, Kind, Library};
use crate::project::Project;
use crate::shipped;
use pack::Stored;

/// How a project's file goes in.
enum Goes {
    /// As it is.
    Whole,
    /// As the export keeps sounds, and read as it plays.
    Sound,
    /// Its text, with the code in it left out.
    Text(fn(&str) -> Result<String, String>),
    /// Not at all.
    Stays,
}

fn goes(kind: Kind) -> Goes {
    match kind {
        Kind::Picture
        | Kind::Sheet
        | Kind::Level
        | Kind::Clips
        | Kind::TileMap
        | Kind::Skeleton
        | Kind::Effect
        | Kind::Moment
        | Kind::Material
        | Kind::Look
        | Kind::States
        | Kind::MadeSound
        | Kind::Font
        | Kind::Model
        | Kind::ModelPart
        | Kind::Lines => Goes::Whole,
        Kind::Sound => Goes::Sound,
        Kind::Entity | Kind::Sprite => Goes::Text(without_built_in),
        Kind::Screen => Goes::Text(screen_without_code),
        Kind::Conversation => Goes::Text(conversation_without_code),
        // Code and flows are compiled, and tables with them.
        Kind::Code | Kind::Flow | Kind::Table => Goes::Stays,
        Kind::Folder | Kind::Project | Kind::Other => Goes::Stays,
    }
}

/// Whether a project's file of this kind is in its finished game.
pub(crate) fn is_shipped(kind: Kind) -> bool {
    !matches!(goes(kind), Goes::Stays)
}

fn without_built_in(text: &str) -> Result<String, String> {
    let mut file: toml::Table = toml::from_str(text).map_err(|e| e.message().to_string())?;
    if file.remove("built_in").is_none() {
        return Ok(text.to_string());
    }
    toml::to_string(&file).map_err(|e| e.to_string())
}

fn screen_without_code(text: &str) -> Result<String, String> {
    let mut screen = game::screens::read(text).map_err(|e| e.0)?;
    game::screens::leave_code_out(&mut screen);
    Ok(game::screens::write(&screen))
}

fn conversation_without_code(text: &str) -> Result<String, String> {
    let mut conversation = game::conversations::read(text).map_err(|e| e.0)?;
    game::conversations::leave_code_out(&mut conversation);
    Ok(game::conversations::write(&conversation))
}

/// The project's file `entry` as it goes in the pack.
pub(crate) fn file(
    library: &Library,
    entry: &Entry,
    settings: &Settings,
) -> Result<Stored, String> {
    let said = |why: String| format!("{} can't go in: {why}", entry.path);
    let bytes = crate::files::read_bytes(&library.full_path(entry), MOST).map_err(said)?;
    let squeeze = Some(settings.squeeze);
    Ok(match goes(entry.kind) {
        Goes::Text(leave_out) => {
            let text = String::from_utf8(bytes).map_err(|_| said("it isn't text".into()))?;
            let text = leave_out(&text).map_err(said)?;
            Stored::new(&entry.path, text.into_bytes(), squeeze)
        }
        Goes::Sound => {
            let path = library.full_path(entry);
            let bytes = sound(&path, bytes, &settings.sound).map_err(said)?;
            Stored::new(&entry.path, bytes, None)
        }
        Goes::Whole | Goes::Stays => Stored::new(&entry.path, bytes, squeeze),
    })
}

/// The licences of what a finished game is made with: they come with every
/// copy of it. As they're kept beside the engine.
pub(crate) fn licences() -> String {
    let mut all = format!(
        "This game is made with {}, and with what others made:\n",
        crate::branding::NAME
    );
    let beside = std::env::current_exe()
        .ok()
        .and_then(|program| Some(program.parent()?.to_path_buf()));
    let mut files = Vec::new();
    if let Some(folder) = beside {
        files.extend(["LICENSE", NOTICES].map(|name| folder.join(name)));
        let more = std::fs::read_dir(folder.join("licenses"));
        let mut more: Vec<_> = more
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .collect();
        more.retain(|path| path.extension().is_some_and(|e| e == "txt"));
        more.sort();
        files.extend(more);
    }
    for file in files {
        if let Ok(text) = crate::files::read_text(&file, 16 << 20) {
            let name = file.file_stem().unwrap_or_default().to_string_lossy();
            all.push_str(&format!("\n\n{}\n{name}\n\n{text}", "=".repeat(70)));
        }
    }
    all
}

/// The licences of the libraries, as the engine's installer brings them.
const NOTICES: &str = "THIRD-PARTY-NOTICES.txt";

/// Whether the libraries' licences are there to go with a game: they aren't
/// in an engine built from its code.
pub(crate) fn has_notices() -> bool {
    std::env::current_exe().is_ok_and(|program| program.with_file_name(NOTICES).is_file())
}

/// How long a sound file is, in seconds, to count as music where nothing says.
const MUSIC: f64 = 20.0;

/// The sound file at `path`, whose `bytes` these are, as `settings` keep it:
/// as it is when it's short, or as small already.
fn sound(
    path: &std::path::Path,
    bytes: Vec<u8>,
    settings: &super::settings::Sound,
) -> Result<Vec<u8>, String> {
    let (seconds, takes) = sound::takes(path).map_err(|e| e.to_string())?;
    let (music, sounds) = settings.kbps();
    let kbps = if seconds > MUSIC { music } else { sounds };
    // Squeezed again it would only sound worse.
    let is_small = bytes.starts_with(b"OggS") && takes < f64::from(kbps) * 1.25;
    if seconds < f64::from(settings.whole_under) || is_small {
        return Ok(bytes);
    }
    // One that can't be made smaller goes in as it is.
    Ok(match sound::to_vorbis(path, kbps) {
        Ok(smaller) if smaller.len() < bytes.len() => smaller,
        _ => bytes,
    })
}

/// About how many bytes the sound file at `path` takes in a pack.
pub(crate) fn sound_room(path: &std::path::Path, settings: &super::settings::Sound) -> u64 {
    let own = std::fs::metadata(path).map_or(0, |about| about.len());
    let Ok((seconds, _)) = sound::takes(path) else {
        return own;
    };
    if seconds < f64::from(settings.whole_under) {
        return own;
    }
    let (music, sounds) = settings.kbps();
    let kbps = if seconds > MUSIC { music } else { sounds };
    own.min((seconds * f64::from(kbps) * 125.0) as u64)
}

/// The largest file read to go in.
const MOST: usize = 1 << 30;

/// What the finished game knows of itself, for the pack.
pub(crate) fn beside(
    project: &Project,
    library: &Library,
    shipped: &[&Entry],
    checked: &Checked,
    source: &game::bridge::Source<'_>,
    settings: &Settings,
) -> Result<Vec<Stored>, String> {
    let about = shipped::Game {
        made_with: env!("CARGO_PKG_VERSION").to_string(),
        save_folder: project.file.about.saves_under(&project.file.name),
        test: settings.test,
        machine_code: settings.machine_code,
        mistakes: settings.mistakes,
        features: settings.features.clone(),
        check_whole: settings.check_whole,
        singles: checked.singles.clone(),
        players_add_files: settings.players_add_files,
    };
    let mut file = project.file.clone();
    // Only for making the game.
    file.debug = Default::default();
    file.grid = Default::default();
    file.exports = Vec::new();
    let main = file.languages().first().cloned();
    file.languages
        .retain(|code| settings.has_language(code, main.as_deref()));
    if let Some(graphics) = &settings.graphics {
        file.graphics = graphics.clone();
    }
    if let Some(own) = &settings.own_about {
        file.version.clone_from(&own.version);
    }
    let json = |e: serde_json::Error| e.to_string();
    let program = source.compile(settings.lines).map_err(|e| e.0)?;
    let texts = [
        (shipped::GAME, serde_json::to_vec(&about).map_err(json)?),
        (shipped::PROJECT, crate::project::write(&file).into_bytes()),
        (shipped::LIBRARY, library.to_ship(shipped)),
        (shipped::CODE, program),
        (shipped::LICENCES, licences().into_bytes()),
        (
            shipped::MODULES,
            serde_json::to_vec(&checked.modules).map_err(json)?,
        ),
    ];
    Ok(texts
        .into_iter()
        .map(|(name, bytes)| Stored::new(name, bytes, Some(settings.squeeze)))
        .collect())
}
