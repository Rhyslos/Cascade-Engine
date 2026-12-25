//! Trying a finished game once it's made: started by itself in each way of
//! drawing it may use, played for a moment, and what came of it.

use crate::graphics::Mode;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// How many frames it's played for.
const FRAMES: u32 = 90;
/// The longest one way may take: a game that isn't done by then is stuck.
const LONGEST: Duration = Duration::from_secs(60);

/// What the game says before its code's mistake.
const STOPPED: &str = "Game code stopped: ";

/// What came of trying a game in a way of drawing.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Tried {
    /// It drew its first level, each frame taking so many milliseconds, and
    /// what it said was wrong meanwhile.
    Drew { each: f64, wrong: Vec<String> },
    /// This computer has nothing to draw that way with.
    NotHere,
    /// It didn't: why.
    Failed(String),
}

/// Tries the game `program` in `mode`, its saves in the folder `saves`, until
/// `stop`.
pub(crate) fn try_out(program: &Path, mode: Mode, saves: &Path, stop: &AtomicBool) -> Tried {
    // It's started in its own folder, so nothing can be from this one's.
    let whole = |path: &Path| std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let (program, saves) = (&whole(program), &whole(saves));
    let _ = std::fs::remove_dir_all(saves);
    let mut command = Command::new(program);
    command
        .args(["--try", &FRAMES.to_string(), "--graphics", mode.word()])
        .arg("--saves")
        .arg(saves)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(folder) = program.parent() {
        command.current_dir(folder);
    }
    let mut game = match command.spawn() {
        Ok(game) => game,
        Err(e) => return Tried::Failed(format!("it couldn't be started ({e})")),
    };
    // Both read as it goes, so it never waits for room to say something.
    let read = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut words = Vec::new();
            if let Some(pipe) = pipe {
                let _ = pipe.take(1 << 20).read_to_end(&mut words);
            }
            String::from_utf8_lossy(&words).into_owned()
        })
    };
    let out = read(game.stdout.take().map(|p| Box::new(p) as _));
    let wrong = read(game.stderr.take().map(|p| Box::new(p) as _));
    let since = Instant::now();
    let code = loop {
        match game.try_wait() {
            Ok(Some(status)) => break status.code(),
            Ok(None) if since.elapsed() < LONGEST && !stop.load(Ordering::Relaxed) => {
                std::thread::sleep(Duration::from_millis(30));
            }
            _ => {
                let _ = game.kill();
                let _ = game.wait();
                let _ = std::fs::remove_dir_all(saves);
                return Tried::Failed("it never got to its first level".to_string());
            }
        }
    };
    let (out, wrong) = (out.join(), wrong.join());
    let _ = std::fs::remove_dir_all(saves);
    let (out, wrong) = (out.unwrap_or_default(), wrong.unwrap_or_default());
    what_came(code, &out, &wrong)
}

/// What came of it, by how the game ended and what it said.
fn what_came(code: Option<i32>, out: &str, wrong: &str) -> Tried {
    let tried = out
        .lines()
        .find_map(|line| line.strip_prefix(crate::player_window::TRIED));
    match (code, tried) {
        (Some(0), Some(tried)) => Tried::Drew {
            each: tried
                .split_whitespace()
                .next()
                .and_then(|n| n.parse().ok())
                .unwrap_or(0.0),
            wrong: out
                .lines()
                .chain(wrong.lines())
                .filter_map(|line| {
                    let said = ["ERROR  ", "WARN  ", STOPPED];
                    said.iter().find_map(|kind| line.strip_prefix(kind))
                })
                .map(str::to_string)
                .collect(),
        },
        (Some(0), None) => Tried::Failed("it closed by itself".to_string()),
        _ if wrong.contains("no card for it") => Tried::NotHere,
        _ => {
            // Its code's mistake says most, then its own reason: drivers say
            // things of theirs in between.
            let after = |words: &str| {
                wrong
                    .lines()
                    .find_map(|line| Some(line.split_once(words)?.1))
            };
            let why = after(STOPPED).or_else(|| after("can't be played: "));
            let last = || wrong.lines().map(str::trim).rfind(|line| !line.is_empty());
            Tried::Failed(why.or_else(last).unwrap_or("it crashed").to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_came_of_it_is_read_from_how_it_ended() {
        let out = "Farm 1.0, made with\nDrawing with Vulkan\nWARN  the project has no sound Tune\nTried: 4.2 ms a frame\nThe game closed\n";
        assert_eq!(
            what_came(Some(0), out, ""),
            Tried::Drew {
                each: 4.2,
                wrong: vec!["the project has no sound Tune".to_string()],
            }
        );
        let none = "Farm can't be played: no graphics on this computer could draw it (DirectX 12: no card for it).\n";
        assert_eq!(what_came(Some(2), "", none), Tried::NotHere);
        let broken = "a driver's words\nFarm can't be played: its files are damaged.\n";
        let Tried::Failed(why) = what_came(Some(2), "", broken) else {
            panic!("it failed");
        };
        assert_eq!(why, "its files are damaged.");
        let stopped = "Game code stopped: slime.cas:16: no key\nFarm can't be played: something\n";
        let Tried::Failed(why) = what_came(Some(2), "", stopped) else {
            panic!("it failed");
        };
        assert_eq!(why, "slime.cas:16: no key");
        let Tried::Drew { wrong, .. } = what_came(Some(0), "Tried: 4.2 ms a frame", stopped) else {
            panic!("it drew");
        };
        assert_eq!(wrong, ["slime.cas:16: no key"]);
        assert_eq!(what_came(None, "", ""), Tried::Failed("it crashed".into()));
        assert!(matches!(what_came(Some(0), "bye", ""), Tried::Failed(_)));
    }
}
