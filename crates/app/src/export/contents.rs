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
        | Kind::MadeSound
        | Kind::Font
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
    let smaller = sound::to_vorbis(path, kbps).map_err(|e| e.to_string())?;
    Ok(if smaller.len() < bytes.len() {
        smaller
    } else {
        bytes
    })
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
        players_add_files: settings.players_add_files,
    };
    let mut file = project.file.clone();
    // Only for making the game.
    file.debug = Default::default();
    file.grid = Default::default();
    let json = |e: serde_json::Error| e.to_string();
    let program = source.compile(settings.lines).map_err(|e| e.0)?;
    let texts = [
        (shipped::GAME, serde_json::to_vec(&about).map_err(json)?),
        (shipped::PROJECT, crate::project::write(&file).into_bytes()),
        (shipped::LIBRARY, library.to_ship(shipped)),
        (shipped::CODE, program),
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
