//! The player: what `cascade-player` was asked to play, and playing it in
//! its window (`player_window.rs`).

use crate::one_copy::{self, Started};
use crate::{branding, graphics, player_window};
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

/// What the player was started with.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Asked {
    /// The project's folder or file.
    pub(crate) project: PathBuf,
    /// The level to start in, by its place in the project: none is the
    /// project's first.
    pub(crate) level: Option<String>,
    /// The graphics to draw with, and no other: none finds what works.
    pub(crate) graphics: Option<graphics::Mode>,
    /// Whether it plays beside a copy already running, whatever the project
    /// says: the editor's own tries.
    pub(crate) beside: bool,
    /// The frame to lose the graphics card at, to see the game take up
    /// another: only for trying that out.
    pub(crate) lose_card_at: Option<u32>,
}

impl Asked {
    /// Where the game's saves are, and what its player chose.
    pub(crate) fn project_saves(&self) -> PathBuf {
        crate::project::folder_of(&self.project).join(crate::editor::SAVES)
    }
}

/// Reads the player's arguments (after its own name).
pub(crate) fn read(args: impl IntoIterator<Item = OsString>) -> Result<Asked, String> {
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
    let played = read(args).and_then(|asked| {
        let project = crate::project::open(&asked.project)?;
        let copy = if project.file.window.one_copy && !asked.beside {
            match one_copy::start(&asked.project_saves()) {
                Started::Another => {
                    println!("it's running already: brought to the front");
                    return Ok(());
                }
                Started::Only(copy) => copy,
            }
        } else {
            None
        };
        // A mode asked for by name is tried whatever failed before.
        let remembers = asked.graphics.is_none() && project.file.graphics.remember;
        let kept = remembers.then(|| project.root.join(crate::editor::SAVES));
        let memory = graphics::Memory::open(kept.as_deref());
        player_window::play(asked, project.file, memory, copy)
    });
    match played {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("The game can't be played: {why}.");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
#[path = "player_tests.rs"]
mod tests;
