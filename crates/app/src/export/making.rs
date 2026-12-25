//! Making the finished game: whole in a folder of its own, tried there, and
//! only then put in place of the last one.

use super::program::{Says, dressed, sign};
use super::settings::MadeAs;
use super::trying::{Tried, try_out};
use super::{Ready, Settings, Written, contents, write_pack};
use crate::graphics::Mode;
use crate::library::Kind;
use crate::project::Project;
use pack::Pack;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// The folder in a project its finished games are in, unless it says.
const EXPORTS: &str = "exports";
/// The licences' file beside the game.
const LICENCES: &str = "licences.txt";
/// How many of its biggest files a finished game's report has.
const BIGGEST: usize = 8;

/// Something in a game, and how many bytes it takes there.
pub(crate) type Room<T> = (T, u64);

/// A finished game, made.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Done {
    /// The folder it's in.
    pub(crate) folder: PathBuf,
    /// What starts it: none for a zip.
    pub(crate) program: Option<PathBuf>,
    /// The files made, by their names.
    pub(crate) files: Vec<String>,
    /// How many files of code went in, and how many levels.
    pub(crate) code: usize,
    pub(crate) levels: usize,
    pub(crate) sounds: usize,
    pub(crate) written: Written,
    /// What came of trying it, by the way it was drawn.
    pub(crate) tried: Vec<(Mode, Tried)>,
    /// What's other than in the last one: none for the first.
    pub(crate) changed: Option<Changed>,
    /// What takes room in it, in bytes, the most first.
    pub(crate) room: Vec<Room<&'static str>>,
    /// The files that take most.
    pub(crate) biggest: Vec<Room<String>>,
    /// Whether the program says what it is, and is signed.
    pub(crate) is_dressed: bool,
    pub(crate) is_signed: bool,
}

/// How many of the project's files changed since the last game.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Changed {
    pub(crate) levels: usize,
    pub(crate) pictures: usize,
    pub(crate) sounds: usize,
    pub(crate) others: usize,
    pub(crate) code: bool,
}

/// How making a game is getting on: told as it goes, and stopped by.
pub(crate) struct Watch<'a> {
    /// What's being done now, and how much of it is done, from 0 to 1.
    pub(crate) doing: &'a dyn Fn(&str, f32),
    pub(crate) stop: &'a AtomicBool,
}

impl Watch<'_> {
    /// Says what's done next: or that it was stopped.
    fn next(&self, words: &str) -> Result<(), String> {
        if self.stop.load(Ordering::Relaxed) {
            return Err("it was stopped".to_string());
        }
        (self.doing)(words, 0.0);
        Ok(())
    }
}

/// What making a game needs beside its settings.
pub(crate) struct With<'a> {
    /// The player's program.
    pub(crate) player: &'a Path,
    /// What opens the certificate it's signed with.
    pub(crate) password: &'a str,
}

/// Where a folder being made is, beside the folder `to`.
fn beside(to: &Path) -> PathBuf {
    let name = to.file_name().unwrap_or_default().to_string_lossy();
    to.with_file_name(format!(".{name}-being-made"))
}

/// Where the names of the files made in the folder `to` are kept, so the next
/// game takes the place of them all.
fn list_of(to: &Path) -> PathBuf {
    let name = to.file_name().unwrap_or_default().to_string_lossy();
    to.with_file_name(format!(".{name}-files"))
}

/// The folder being made: gone however making it ends.
struct Making(PathBuf);

impl Drop for Making {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Settings {
    /// The folder `project`'s game goes in.
    pub(crate) fn folder(&self, project: &Project) -> PathBuf {
        project.root.join(self.place())
    }

    /// The same, from the project's folder.
    pub(crate) fn place(&self) -> String {
        if self.into.trim().is_empty() {
            format!("{EXPORTS}/{}", self.name)
        } else {
            self.into.trim().replace('\\', "/")
        }
    }

    /// The game's program's and pack's name, without an ending.
    pub(crate) fn stem(&self, project: &Project) -> String {
        let own = self.file_name.trim();
        let own = own.strip_suffix(".exe").unwrap_or(own);
        if own.is_empty() {
            project.file.name.trim().to_string()
        } else {
            own.to_string()
        }
    }

    /// What the program says of itself.
    fn says(&self, project: &Project, file: &str) -> Says {
        let (about, own) = (&project.file.about, self.own_about.as_ref());
        let said = |theirs: Option<&String>, ours: &String| {
            theirs
                .filter(|words| !words.is_empty())
                .unwrap_or(ours)
                .clone()
        };
        Says {
            name: said(own.map(|o| &o.name), &project.file.name),
            version: said(own.map(|o| &o.version), &project.file.version),
            studio: said(own.map(|o| &o.studio), &about.studio),
            copyright: said(own.map(|o| &o.copyright), &about.copyright),
            description: said(own.map(|o| &o.description), &about.description),
            file: file.to_string(),
        }
    }
}

/// Makes the finished game `settings` say, with what's in `with`. The last one
/// is there until this one is whole.
pub(crate) fn make(
    ready: &Ready,
    settings: &Settings,
    with: &With<'_>,
    watch: &Watch<'_>,
) -> Result<Done, String> {
    let project = &ready.project;
    let to = settings.folder(project);
    let stem = settings.stem(project);
    if !crate::library::valid_name(&stem) {
        return Err(format!("\"{stem}\" can't be a file's name"));
    }
    if to == project.root {
        return Err("it can't go in the project's own folder".to_string());
    }
    let cant = |e: std::io::Error| format!("its folder can't be written ({e})");
    let making = Making(beside(&to));
    let _ = std::fs::remove_dir_all(&making.0);
    std::fs::create_dir_all(&making.0).map_err(cant)?;
    hide_from_library(&project.root, &to);

    // What's in the folder once it's done; for a zip, in the folder in it.
    let game = making.0.join("game");
    std::fs::create_dir_all(&game).map_err(cant)?;
    let pack_name = format!("{stem}.{}", pack::EXTENSION);
    let program_name = format!("{stem}{}", std::env::consts::EXE_SUFFIX);
    let is_one_file = settings.made_as == MadeAs::OneFile;
    let last = to.join(if is_one_file {
        &program_name
    } else {
        &pack_name
    });
    let before = Pack::open(&last).ok();

    let packing = "Packing the game's files";
    watch.next(packing)?;
    let mut how = settings.clone();
    if is_one_file {
        how.split = 0;
    }
    let pack_path = game.join(&pack_name);
    let written = write_pack(ready, &how, &pack_path, before.as_ref(), &|done, of| {
        (watch.doing)(packing, done as f32 / of.max(1) as f32);
        !watch.stop.load(Ordering::Relaxed)
    })?;
    let made = Pack::open(&pack_path)?;
    let changed = before.as_ref().map(|before| changes(before, &made));
    let (mut room, biggest) = room_in(&made);
    drop((made, before));

    watch.next("Making its program")?;
    let program = game.join(&program_name);
    let bytes = std::fs::read(with.player)
        .map_err(|e| format!("the player's program can't be read ({e})"))?;
    let icon = icon_of(ready, settings)?;
    let says = settings.says(project, &program_name);
    let dressed = dressed(&bytes, icon.as_ref(), &says)?;
    let is_dressed = dressed.is_some();
    match dressed {
        Some(bytes) => std::fs::write(&program, bytes).map_err(cant)?,
        None => {
            std::fs::copy(with.player, &program).map_err(cant)?;
        }
    }
    let engine = std::fs::metadata(&program).map_err(cant)?.len();
    room.push(("The engine itself", engine));
    room.sort_by_key(|(_, bytes)| std::cmp::Reverse(*bytes));
    if is_one_file {
        let bare = making.0.join("program");
        std::fs::rename(&program, &bare).map_err(cant)?;
        pack::append_to_program(&bare, &pack_path, &program).map_err(cant)?;
        let mode = std::fs::metadata(&bare).map_err(cant)?.permissions();
        std::fs::set_permissions(&program, mode).map_err(cant)?;
        std::fs::remove_file(&pack_path).map_err(cant)?;
    } else {
        std::fs::write(game.join(LICENCES), contents::licences()).map_err(cant)?;
    }
    let certificate = settings.certificate.trim();
    if !certificate.is_empty() {
        watch.next("Signing it")?;
        let certificate = project.root.join(certificate);
        sign(&program, &certificate, with.password)?;
    }

    let mut tried = Vec::new();
    if settings.try_it {
        let graphics = settings.graphics.as_ref().unwrap_or(&project.file.graphics);
        for mode in graphics.modes() {
            watch.next(&format!("Trying it with {}", mode.name()))?;
            let saves = making.0.join("saves");
            tried.push((mode, try_out(&program, mode, &saves, watch.stop)));
        }
    }

    let place = if settings.made_as == MadeAs::Zip {
        watch.next("Putting it in a zip")?;
        let zipped = making.0.join("zip");
        std::fs::create_dir_all(&zipped).map_err(cant)?;
        zip(&game, &stem, &zipped.join(format!("{stem}.zip"))).map_err(cant)?;
        zipped
    } else {
        game
    };
    watch.next("Putting it in its folder")?;
    let files = put_in_place(&place, &to, &making.0.join("last"))?;
    let count = |kind: Kind| written.kinds.iter().filter(|k| **k == kind).count();
    Ok(Done {
        program: files
            .contains(&program_name)
            .then(|| to.join(&program_name)),
        folder: to,
        files,
        code: ready.checked.others.len(),
        levels: count(Kind::Level),
        sounds: count(Kind::Sound),
        written,
        tried,
        changed,
        room,
        biggest,
        is_dressed,
        is_signed: !certificate.is_empty(),
    })
}

/// The picture the game's icon is made from: the export's own, or the game's.
fn icon_of(ready: &Ready, settings: &Settings) -> Result<Option<image::RgbaImage>, String> {
    let ours = &ready.project.file.window.icon;
    let id = Some(&settings.icon)
        .filter(|id| !id.is_empty())
        .unwrap_or(ours);
    if id.is_empty() {
        return Ok(None);
    }
    let entry = crate::library::AssetId::parse(id).and_then(|id| ready.library.get(&id));
    let entry = entry.ok_or("its icon's picture is gone from the project")?;
    let picture = crate::editor::read_picture(&ready.library.pixels_path(entry));
    picture
        .map(Some)
        .map_err(|why| format!("its icon can't be made of {}: {why}", entry.path))
}

/// Puts the files in `from` in the folder `to`, in place of those the last
/// game had there, which are put in `last`: all of them, or none, the last
/// game being as it was. Their names.
fn put_in_place(from: &Path, to: &Path, last: &Path) -> Result<Vec<String>, String> {
    let cant = |e: std::io::Error| format!("its folder can't be written ({e})");
    std::fs::create_dir_all(to).map_err(cant)?;
    std::fs::create_dir_all(last).map_err(cant)?;
    let mut files: Vec<String> = std::fs::read_dir(from)
        .map_err(cant)?
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    files.sort();
    let list = list_of(to);
    let made_last = crate::files::read_text(&list, 1 << 20).unwrap_or_default();
    // Only ever files made here: the last game's, and those this one's take
    // the place of.
    let theirs = made_last
        .lines()
        .filter(|name| crate::library::valid_name(name))
        .map(str::to_string);
    let mut old: Vec<String> = theirs.chain(files.iter().cloned()).collect();
    old.sort();
    old.dedup();
    // Aside first: Windows lets a game that's running be moved, though not
    // written over.
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    let aside = old.iter().map(|name| (to.join(name), last.join(name)));
    let new = files.iter().map(|name| (from.join(name), to.join(name)));
    for (at, place) in aside.filter(|(at, _)| at.is_file()).chain(new) {
        if let Err(e) = std::fs::rename(&at, &place) {
            for (was, is) in moved.iter().rev() {
                let _ = std::fs::rename(is, was);
            }
            return Err(format!(
                "{} can't be replaced ({e}): close what's using it, and export again",
                to.display()
            ));
        }
        moved.push((at, place));
    }
    let _ = crate::files::write_whole(&list, files.join("\n"));
    Ok(files)
}

/// Has the Library leave out the folder `to`'s games are in, inside the
/// project at `root`.
fn hide_from_library(root: &Path, to: &Path) {
    if let Some(games) = to.parent()
        && games.starts_with(root)
        && games != root
    {
        let _ = std::fs::write(games.join(crate::library::LEFT_OUT), "");
    }
}

/// The files in `folder` in the zip `to`, inside a folder called `name`.
fn zip(folder: &Path, name: &str, to: &Path) -> std::io::Result<()> {
    use zip::write::SimpleFileOptions;
    let mut out = zip::ZipWriter::new(std::io::BufWriter::new(std::fs::File::create(to)?));
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)?
        .flatten()
        .map(|entry| entry.path())
        .collect();
    files.sort();
    for path in files {
        let is_pack = path.extension().is_some_and(|e| e == pack::EXTENSION);
        let method = if is_pack {
            // Squeezed already.
            zip::CompressionMethod::Stored
        } else {
            zip::CompressionMethod::Deflated
        };
        let how = SimpleFileOptions::default()
            .compression_method(method)
            .large_file(std::fs::metadata(&path)?.len() >= 4 << 30)
            .unix_permissions(0o755);
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        out.start_file(format!("{name}/{file}"), how)?;
        std::io::copy(&mut std::fs::File::open(&path)?, &mut out)?;
    }
    out.finish()?.flush()
}

/// What's other in the pack `now` than in the pack `before`.
fn changes(before: &Pack, now: &Pack) -> Changed {
    let mut changed = Changed::default();
    let (before_paths, now_paths) = (before.paths(), now.paths());
    let gone = before_paths.into_iter().filter(|path| !now.has(path));
    let other = now_paths
        .into_iter()
        .filter(|path| !now.is_same_in(before, path));
    for path in gone.chain(other) {
        if path == crate::shipped::CODE {
            changed.code = true;
        } else if !path.starts_with([':', '.']) {
            match Kind::of(Path::new(path)) {
                Kind::Level => changed.levels += 1,
                Kind::Picture => changed.pictures += 1,
                Kind::Sound | Kind::MadeSound => changed.sounds += 1,
                _ => changed.others += 1,
            }
        }
    }
    changed
}

/// What takes room in `pack`, and its biggest files, the most first.
fn room_in(pack: &Pack) -> (Vec<Room<&'static str>>, Vec<Room<String>>) {
    let (mut pictures, mut sounds, mut rest) = (0, 0, 0);
    let mut files = Vec::new();
    for path in pack.paths() {
        let room = pack.room_of(path).unwrap_or_default();
        let is_sheet = path.starts_with(".sheets/");
        match Kind::of(Path::new(path)) {
            _ if is_sheet => pictures += room,
            Kind::Picture => pictures += room,
            Kind::Sound | Kind::MadeSound => sounds += room,
            _ => rest += room,
        }
        let name = match path.strip_prefix(".sheets/") {
            Some(n) => format!("Sheet of pictures {}", n.parse::<u32>().unwrap_or(0) + 1),
            None if path.starts_with(':') => continue,
            None => path.to_string(),
        };
        files.push((name, room));
    }
    files.sort_by_key(|(name, room)| (std::cmp::Reverse(*room), name.clone()));
    // Those on a sheet are only its number.
    files.retain(|(_, room)| *room > 16);
    files.truncate(BIGGEST);
    let room = vec![
        ("Pictures", pictures),
        ("Sounds and music", sounds),
        ("Levels, code, the rest", rest),
    ];
    (room, files)
}
