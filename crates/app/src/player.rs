//! The player: what `cascade-player` was asked to play, and playing it in
//! its window (`player_window.rs`).

use crate::about::About;
use crate::one_copy::{self, Started};
use crate::project::ProjectFile;
use crate::shipped::Shipped;
use crate::{branding, graphics, log, player_window};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// What the player was started with.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Asked {
    /// The project's folder or file.
    pub(crate) project: PathBuf,
    /// Whether that's the finished game beside this program, or in it.
    pub(crate) is_beside: bool,
    /// The level to start in, by its place in the project: none is the
    /// project's first.
    pub(crate) level: Option<String>,
    /// The graphics to draw with, and no other: none finds what works.
    pub(crate) graphics: Option<graphics::Mode>,
    /// The folder its saves are in, instead of its own.
    pub(crate) saves: Option<PathBuf>,
    /// Plays this many frames, says how that went, and closes: for trying a
    /// finished game.
    pub(crate) try_out: Option<u32>,
    /// Whether it only says the licences of what the game is made with.
    pub(crate) licences: bool,
    /// Whether it opens no window of the computer's to say what's wrong, only
    /// saying it where it was started: for trying a game by itself.
    pub(crate) quietly: bool,
    /// Whether it plays beside a copy already running, whatever the project
    /// says: the editor's own tries.
    pub(crate) beside: bool,
    /// The frame to lose the graphics card at, to see the game take up
    /// another: only for trying that out.
    pub(crate) lose_card_at: Option<u32>,
    /// The frame to crash at, to see what's said and written of it: only for
    /// trying that out.
    pub(crate) crash_at: Option<u32>,
}

/// The game to play, open: a project, or a finished game.
pub(crate) struct Opened {
    pub(crate) file: ProjectFile,
    /// Where its saves are, and what its player chose.
    pub(crate) saves: PathBuf,
    /// It finished: none for a project.
    pub(crate) shipped: Option<Shipped>,
}

impl Opened {
    fn of(asked: &Asked) -> Result<Self, String> {
        let is_program = asked.project.extension().is_some_and(|e| e == "exe");
        let is_pack = asked
            .project
            .extension()
            .is_some_and(|e| e == pack::EXTENSION);
        if is_pack || (asked.project.is_file() && (is_program || asked.is_beside)) {
            let shipped = Shipped::open(&asked.project)?;
            return Ok(Self {
                file: shipped.file.clone(),
                saves: asked.saves.clone().unwrap_or_else(|| shipped.saves()),
                shipped: Some(shipped),
            });
        }
        let project = crate::project::open(&asked.project)?;
        Ok(Self {
            saves: asked
                .saves
                .clone()
                .unwrap_or_else(|| project.root.join(crate::editor::SAVES)),
            file: project.file,
            shipped: None,
        })
    }
}

/// Reads the player's arguments (after its own name): with no game among
/// them, it plays the finished one `beside` it, if there is one.
pub(crate) fn read(
    args: impl IntoIterator<Item = OsString>,
    beside: Option<PathBuf>,
) -> Result<Asked, String> {
    let mut asked = Asked::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--level") => match args.next().and_then(|a| a.into_string().ok()) {
                Some(level) => asked.level = Some(level.replace('\\', "/")),
                None => return Err("--level needs a level after it".to_string()),
            },
            Some("--graphics") => {
                let word = args.next().unwrap_or_default();
                let mode = word.to_str().and_then(graphics::Mode::named);
                asked.graphics = Some(mode.ok_or_else(|| {
                    let all = graphics::Mode::ALL.map(graphics::Mode::word).join(", ");
                    format!("--graphics needs one of these after it: {all}")
                })?);
            }
            Some("--beside") => asked.beside = true,
            Some("--quietly") => asked.quietly = true,
            Some("--licences") => asked.licences = true,
            Some("--saves") => {
                let folder = args.next().ok_or("--saves needs a folder after it")?;
                asked.saves = Some(PathBuf::from(folder));
            }
            Some("--try") => {
                let frames = args.next().and_then(|a| a.to_str()?.parse().ok());
                asked.try_out = Some(frames.ok_or("--try needs a number of frames")?);
                asked.quietly = true;
                asked.beside = true;
            }
            Some("--crash-at") => {
                let frame = args.next().and_then(|a| a.to_str()?.parse().ok());
                asked.crash_at = Some(frame.ok_or("--crash-at needs a frame's number")?);
            }
            Some("--lose-card-at") => {
                let frame = args.next().and_then(|a| a.to_str()?.parse().ok());
                asked.lose_card_at = Some(frame.ok_or("--lose-card-at needs a frame's number")?);
            }
            Some(other) if other.starts_with("--") => {
                return Err(format!("{other} isn't something the player knows"));
            }
            _ if asked.project.as_os_str().is_empty() => asked.project = PathBuf::from(arg),
            _ => return Err("it plays one project at a time".to_string()),
        }
    }
    if asked.project.as_os_str().is_empty()
        && let Some(game) = beside
    {
        asked.project = game;
        asked.is_beside = true;
    }
    if asked.project.as_os_str().is_empty() {
        return Err(format!(
            "it needs a game to play: {} <project folder or file> [--level <level file>] [--graphics <mode>]",
            branding::PLAYER_ID
        ));
    }
    Ok(asked)
}

/// The arguments that start the player as `asked`.
pub(crate) fn arguments(asked: &Asked) -> Vec<OsString> {
    let mut args = vec![asked.project.clone().into_os_string()];
    if let Some(level) = &asked.level {
        args.push("--level".into());
        args.push(level.into());
    }
    if let Some(mode) = asked.graphics {
        args.push("--graphics".into());
        args.push(mode.word().into());
    }
    if asked.beside {
        args.push("--beside".into());
    }
    if asked.quietly {
        args.push("--quietly".into());
    }
    if let Some(folder) = &asked.saves {
        args.push("--saves".into());
        args.push(folder.into());
    }
    args
}

/// The player's program, beside this one.
pub(crate) fn program() -> Result<PathBuf, String> {
    let here = std::env::current_exe().map_err(|e| e.to_string())?;
    let name = format!("{}{}", branding::PLAYER_ID, std::env::consts::EXE_SUFFIX);
    let program = here.with_file_name(&name);
    if program.is_file() {
        Ok(program)
    } else {
        Err(format!(
            "{name} isn't beside the engine: install {} again",
            branding::NAME
        ))
    }
}

/// Plays the game `args` name, until it closes.
pub(crate) fn start(args: impl IntoIterator<Item = OsString>) -> ExitCode {
    let asked = match read(args, crate::shipped::beside_this_program()) {
        Ok(asked) => asked,
        Err(why) => return cant_play("The game", &why, false),
    };
    let quietly = asked.quietly;
    let opened = match Opened::of(&asked) {
        Ok(opened) => opened,
        Err(why) => return cant_play("The game", &why, quietly),
    };
    if asked.licences {
        return say_licences(&opened);
    }
    let saves = opened.saves.clone();
    let copy = if opened.file.window.one_copy && !asked.beside {
        match one_copy::start(&saves) {
            Started::Another => {
                println!("it's running already: brought to the front");
                return ExitCode::SUCCESS;
            }
            Started::Only(copy) => copy,
        }
    } else {
        None
    };
    let file = &opened.file;
    let game = file.name.clone();
    let about = format!(
        "{game} {}, made with {} {}, on {} ({})",
        file.version,
        branding::NAME,
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
    );
    log::begin(&saves, file.logs, &about);
    // A mode asked for by name is tried whatever failed before.
    let remembers = asked.graphics.is_none() && file.graphics.remember;
    let memory = graphics::Memory::open(remembers.then_some(saves.as_path()));
    let sorry = file
        .logs
        .crashes
        .then(|| (game.clone(), file.about.clone()));
    let played = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        player_window::play(asked, opened, memory, copy)
    }));
    match played {
        Ok(Ok(())) => {
            log::closed();
            ExitCode::SUCCESS
        }
        Ok(Err(why)) => {
            log::say("ERROR", &why);
            log::closed();
            cant_play(&game, &why, quietly)
        }
        Err(_) => {
            let report = log::crashed();
            if let Some((game, about)) = sorry.filter(|_| !quietly) {
                say_sorry(&game, &about, report.as_deref());
            }
            ExitCode::from(3)
        }
    }
}

/// Writes the licences of what the game is made with beside it, and says
/// where; or says them, where it can't write.
fn say_licences(game: &Opened) -> ExitCode {
    let Some(Ok(words)) = game.shipped.as_ref().map(Shipped::licences) else {
        eprintln!("They're with the engine.");
        return ExitCode::from(2);
    };
    let beside = std::env::current_exe()
        .ok()
        .map(|p| p.with_file_name("licences.txt"));
    match beside.filter(|path| std::fs::write(path, &words).is_ok()) {
        Some(path) => println!("They're in {}", path.display()),
        None => print!("{words}"),
    }
    ExitCode::SUCCESS
}

/// Says `game` can't be played, and why.
fn cant_play(game: &str, why: &str, quietly: bool) -> ExitCode {
    let words = format!("{game} can't be played: {why}.");
    eprintln!("{words}");
    if !quietly {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title(game)
            .set_description(words)
            .show();
    }
    ExitCode::from(2)
}

/// Says kindly that `game` crashed, and offers the folder its `report` is in.
fn say_sorry(game: &str, about: &About, report: Option<&Path>) {
    let window = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title(game);
    let Some(report) = report else {
        window
            .set_description(sorry_words(game, about, false))
            .show();
        return;
    };
    let open = window
        .set_description(sorry_words(game, about, true))
        .set_buttons(rfd::MessageButtons::YesNo)
        .show();
    if open == rfd::MessageDialogResult::Yes
        && let Some(folder) = report.parent()
        && let Err(why) = crate::code::open_outside(folder)
    {
        eprintln!("{why}");
    }
}

fn sorry_words(game: &str, about: &About, has_report: bool) -> String {
    let mut words = format!("{game} has stopped, and can't go on. Sorry about that.");
    if has_report {
        let studio = Some(&about.studio).filter(|s| !s.is_empty());
        let who = studio.map_or("whoever made it", String::as_str);
        let site = Some(&about.website).filter(|s| !s.is_empty());
        let site = site.map(|s| format!(" ({s})")).unwrap_or_default();
        words.push_str(&format!(
            "\n\nWhat happened is written in a report, which helps {who}{site} put it right if you send it. Nothing is sent by itself.\n\nOpen the folder it's in?"
        ));
    }
    words
}

#[cfg(test)]
#[path = "player_tests.rs"]
mod tests;
