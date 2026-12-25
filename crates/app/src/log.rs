//! What a game writes down as it's played, for its player to send its maker:
//! a log of the latest few times, and a report when it crashes. Kept in the
//! game's own folder, and never sent anywhere.

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs::File;
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

/// The folder it's all in, inside the game's.
const FOLDER: &str = "logs";
/// The most a log takes: a game that prints every tick stops being written.
const MOST: usize = 4 << 20;
/// How many of the last lines a crash report has.
const LAST: usize = 200;
/// The last line of a log whose game closed as it should.
const CLOSED: &str = "The game closed";
/// The last line of a log whose crash has its report.
const CRASHED: &str = "The game crashed: its report is beside this log";
/// The most times kept that a project can ask for.
pub(crate) const MOST_KEPT: u32 = 100;

/// What a project says of its game's logs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    /// Whether a log is written.
    pub(crate) write: bool,
    /// How many are kept: the latest.
    pub(crate) kept: u32,
    /// Whether a crash is said kindly, and a report of it saved.
    pub(crate) crashes: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            write: true,
            kept: 5,
            crashes: true,
        }
    }
}

impl Settings {
    /// Whether everything is as a new project has it.
    pub(crate) fn is_new(&self) -> bool {
        *self == Self::default()
    }

    /// Its numbers within reason, whatever its file says.
    pub(crate) fn tidy(&mut self) {
        self.kept = self.kept.clamp(1, MOST_KEPT);
    }
}

/// Where the logs of the game whose own folder is `folder` are.
pub(crate) fn folder(folder: &Path) -> PathBuf {
    folder.join(FOLDER)
}

/// The log being written.
#[derive(Debug)]
struct Log {
    folder: PathBuf,
    settings: Settings,
    /// What it's a log of, for the top of it and of a report.
    about: String,
    /// Locked for as long as the game runs, so another copy doesn't take it
    /// for one that crashed. None when it isn't written, or can't be.
    file: Option<File>,
    written: usize,
    last: VecDeque<String>,
}

impl Log {
    /// Begins one in `folder`, letting the oldest go. One whose game stopped
    /// without closing gets its report now.
    fn begin(folder: &Path, settings: Settings, about: &str) -> Self {
        let mut log = Self {
            folder: self::folder(folder),
            settings,
            about: about.to_string(),
            file: None,
            written: 0,
            last: VecDeque::new(),
        };
        if settings.write || settings.crashes {
            let _ = std::fs::create_dir_all(&log.folder);
        }
        if settings.crashes {
            log.report_the_last();
        }
        if settings.write {
            let kept = settings.kept.saturating_sub(1) as usize;
            let_go(&log.folder, "log", kept);
            let made = new_file(&log.folder, "log");
            log.file = made.filter(|file| file.try_lock().is_ok());
        }
        log.say("", about);
        log
    }

    /// Writes `words` down as `kind`.
    fn say(&mut self, kind: &str, words: &str) {
        let when = jiff::ZonedDateTime::now().strftime("%H:%M:%S");
        let gap = if kind.is_empty() { "" } else { "  " };
        let line = format!("{when}  {kind}{gap}{}\n", words.trim_end());
        if self.last.len() >= LAST {
            self.last.pop_front();
        }
        if let Some(file) = &mut self.file {
            let is_closing = words == CLOSED || words == CRASHED;
            if is_closing || self.written + line.len() <= MOST {
                self.written += line.len();
                let _ = file.write_all(line.as_bytes());
            } else if self.written <= MOST {
                self.written = MOST + 1;
                let _ = file.write_all(b"It said more than fits here: the rest is left out\n");
            }
        }
        self.last.push_back(line);
    }

    /// Saves a report of a crash: `what` happened, and what came before. Its
    /// file.
    fn report(&mut self, what: &str) -> Option<PathBuf> {
        if !self.settings.crashes {
            return None;
        }
        let mut words = format!("{}\n\n{what}\n\nWhat came before:\n", self.about);
        words.extend(self.last.iter().map(String::as_str));
        self.save_report(&words)
    }

    fn save_report(&self, words: &str) -> Option<PathBuf> {
        let kept = self.settings.kept.saturating_sub(1) as usize;
        let_go(&self.folder, "txt", kept);
        let path = free_path(&self.folder, "txt")?;
        crate::files::write_whole(&path, words).ok()?;
        Some(path)
    }

    /// Saves a report of the last time, if the game stopped then without
    /// saying so, as when the computer or a driver stops it.
    fn report_the_last(&self) {
        let Some(path) = files(&self.folder, "log").pop() else {
            return;
        };
        // Another copy that's running has its log locked.
        let is_done = File::open(&path).is_ok_and(|file| file.try_lock().is_ok());
        let Ok(words) = crate::files::read_text(&path, MOST * 2) else {
            return;
        };
        let said = |line: &str| line.ends_with(CLOSED) || line.ends_with(CRASHED);
        if !is_done || words.lines().last().is_none_or(said) {
            return;
        }
        let from = words.lines().count().saturating_sub(LAST);
        let last: Vec<&str> = words.lines().skip(from).collect();
        let told = format!(
            "{}\n\nIt stopped without closing the last time, as when the computer or its graphics stop a game.\n\nWhat came before:\n{}\n",
            words.lines().next().unwrap_or_default(),
            last.join("\n")
        );
        if self.save_report(&told).is_some() {
            // Told once.
            if let Ok(mut file) = File::options().append(true).open(&path)
                && file.seek(SeekFrom::End(0)).is_ok()
            {
                let _ = writeln!(file, "{CRASHED}");
            }
        }
    }
}

/// The files of `folder` ending in `.kind`, oldest first: their names are
/// when they were made.
fn files(folder: &Path, kind: &str) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == kind))
        .collect();
    // By their names without the ending: a second one the same second has a
    // longer name, and comes after.
    all.sort_by(|a, b| a.file_stem().cmp(&b.file_stem()));
    all
}

/// Removes the oldest of them until there are `kept`.
fn let_go(folder: &Path, kind: &str, kept: usize) {
    let all = files(folder, kind);
    for old in &all[..all.len().saturating_sub(kept)] {
        // One another copy is writing stays.
        if File::open(old).is_ok_and(|file| file.try_lock().is_ok()) {
            let _ = std::fs::remove_file(old);
        }
    }
}

/// A path named after now, after any other made this second.
fn free_path(folder: &Path, kind: &str) -> Option<PathBuf> {
    let now = jiff::ZonedDateTime::now()
        .strftime("%Y-%m-%d %H.%M.%S")
        .to_string();
    let last = files(folder, kind)
        .iter()
        .filter_map(|path| {
            let rest = path.file_stem()?.to_str()?.strip_prefix(&now)?;
            Some(rest.trim().parse().unwrap_or(1))
        })
        .max()
        .unwrap_or(0u32);
    let name = match last {
        0 => now,
        1..99 => format!("{now} {:02}", last + 1),
        _ => return None,
    };
    Some(folder.join(format!("{name}.{kind}")))
}

fn new_file(folder: &Path, kind: &str) -> Option<File> {
    File::create_new(free_path(folder, kind)?).ok()
}

/// The log of this program, if it writes one.
static LOG: Mutex<Option<Log>> = Mutex::new(None);
/// What went wrong last, as it did: kept until it's known whether the game
/// went on.
static TROUBLE: Mutex<Option<String>> = Mutex::new(None);

/// Begins this program's log in the game's own `folder`, `about` at its top,
/// and has what stops it kept for a report.
pub(crate) fn begin(folder: &Path, settings: Settings, about: &str) {
    let log = Log::begin(folder, settings, about);
    *LOG.lock().unwrap_or_else(PoisonError::into_inner) = Some(log);
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let place = std::backtrace::Backtrace::force_capture();
        let words = format!("It stopped with: {info}\n\nWhere it was:\n{place}");
        say("ERROR", &info.to_string());
        if let Ok(mut trouble) = TROUBLE.try_lock() {
            *trouble = Some(words);
        }
        before(info);
    }));
}

/// Writes `words` down, and says them where the game was started from.
pub(crate) fn say(kind: &str, words: &str) {
    if kind == "ERROR" {
        eprintln!("{words}");
    } else if kind.is_empty() {
        println!("{words}");
    } else {
        println!("{kind}  {words}");
    }
    // A log that's being written as something goes wrong isn't waited for.
    if let Ok(mut log) = LOG.try_lock()
        && let Some(log) = log.as_mut()
    {
        log.say(kind, words);
    }
}

/// The game closed as it should.
pub(crate) fn closed() {
    say("", CLOSED);
}

/// The game crashed: its report, if one was saved.
pub(crate) fn crashed() -> Option<PathBuf> {
    let what = TROUBLE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
        .unwrap_or_else(|| "It stopped, and didn't say why.".to_string());
    let mut log = LOG.lock().unwrap_or_else(PoisonError::into_inner);
    let log = log.as_mut()?;
    let report = log.report(&what)?;
    log.say("", CRASHED);
    Some(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("cas-log-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn the_latest_few_are_kept() {
        let folder = folder("kept");
        let settings = Settings {
            kept: 3,
            ..Settings::default()
        };
        for n in 0..6 {
            let mut log = Log::begin(&folder, settings, "Farm 1.0");
            log.say("INFO", &format!("time {n}"));
            log.say("", CLOSED);
        }
        let logs = files(&folder.join(FOLDER), "log");
        assert_eq!(logs.len(), 3);
        let last = read(&logs[2]);
        assert!(last.contains("Farm 1.0"), "{last}");
        assert!(last.contains("INFO  time 5"), "{last}");
        assert!(
            files(&folder.join(FOLDER), "txt").is_empty(),
            "none crashed"
        );
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_crash_has_a_report_with_what_came_before() {
        let folder = folder("crash");
        let mut log = Log::begin(&folder, Settings::default(), "Farm 1.0");
        for n in 0..500 {
            log.say("INFO", &format!("line {n}."));
        }
        let report = read(&log.report("It stopped with: a bug").unwrap());
        assert!(
            report.starts_with("Farm 1.0\n\nIt stopped with: a bug"),
            "{report}"
        );
        assert!(report.contains("line 499.") && !report.contains("line 299."));
        let off = Settings {
            crashes: false,
            write: false,
            ..Settings::default()
        };
        let folder = folder.join("off");
        assert_eq!(Log::begin(&folder, off, "Farm").report("a bug"), None);
        assert!(!folder.exists(), "nothing is written");
        let _ = std::fs::remove_dir_all(folder.parent().unwrap());
    }

    #[test]
    fn one_that_never_closed_is_reported_the_next_time_and_once() {
        let folder = folder("never-closed");
        let inside = folder.join(FOLDER);
        let mut running = Log::begin(&folder, Settings::default(), "Farm 1.0");
        running.say("INFO", "just before");
        // Another copy, while the first still runs.
        drop(Log::begin(&folder, Settings::default(), "Farm 1.0"));
        let of_running = |words: &str| words.contains("just before");
        let reports = || files(&inside, "txt");
        assert!(
            !reports().iter().any(|r| of_running(&read(r))),
            "it's running"
        );
        for old in reports().iter().chain(&files(&inside, "log")[1..]) {
            std::fs::remove_file(old).unwrap();
        }
        drop(running);
        for _ in 0..2 {
            Log::begin(&folder, Settings::default(), "Farm 1.0").say("", CLOSED);
            assert_eq!(reports().len(), 1);
            assert!(of_running(&read(&reports()[0])));
        }
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_game_that_never_stops_talking_doesn_t_fill_the_disk() {
        let folder = folder("much");
        let mut log = Log::begin(&folder, Settings::default(), "Farm");
        let long = "x".repeat(100_000);
        for _ in 0..60 {
            log.say("INFO", &long);
        }
        log.say("", CLOSED);
        // Windows lets nobody read it while it's being written.
        drop(log);
        let words = read(&files(&folder.join(FOLDER), "log")[0]);
        assert!(words.len() <= MOST + 200, "{}", words.len());
        assert!(words.contains("the rest is left out"));
        assert!(words.trim_end().ends_with(CLOSED));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn its_settings_read_back_and_nonsense_comes_within_reason() {
        let mut read: Settings = toml::from_str("kept = 0").unwrap();
        read.tidy();
        assert_eq!(read.kept, 1);
        assert!(toml::from_str::<Settings>("").unwrap().is_new());
    }
}
