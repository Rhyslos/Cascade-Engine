//! The editor's window: a copy of the program started by the launcher (or
//! by hand) with what to open. It opens the editor straight on it, asks
//! about changes not saved before closing, and keeps the editor's slot
//! sizes. Closing it quits; starting the program again shows the launcher.

use crate::editor::{Editor, Leaving};
use crate::ui::frame::Sizes;
use crate::ui::theme;
use crate::ui::widgets;
use eframe::egui::{self, Ui};
use std::ffi::OsString;
use std::path::PathBuf;

/// Where the editor's slot sizes are kept between runs.
const SIZES_KEY: &str = "frame_sizes";

/// What to open in the editor.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Opening {
    /// The test scene.
    TestScene,
    /// A level's or entity's file, as the only tab.
    Level(PathBuf),
    /// A project, by its folder or its project file.
    Project(PathBuf),
}

/// What the program was started with.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Started {
    /// What to open: nothing means the launcher.
    pub(crate) opening: Option<Opening>,
    /// A downloaded build the launcher handed on, installed once the
    /// editor closes.
    pub(crate) update: Option<PathBuf>,
}

/// Flags the launcher passes to the editor's copy.
const TEST_SCENE: &str = "--test-scene";
const UPDATE: &str = "--update";

/// Whether `word` is one of the flags the launcher passes.
pub(crate) fn is_flag(word: &str) -> bool {
    word == TEST_SCENE || word == UPDATE
}

/// Reads the program's arguments (after its own name): a level's file, a
/// project's file or folder, or `--test-scene` opens the editor; anything
/// else, or nothing, the launcher.
pub(crate) fn started(args: impl IntoIterator<Item = OsString>) -> Started {
    let mut started = Started::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == TEST_SCENE {
            started.opening = Some(Opening::TestScene);
        } else if arg == UPDATE {
            started.update = args.next().map(PathBuf::from);
        } else {
            let path = PathBuf::from(arg);
            let level = path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(crate::level_file::EXTENSION));
            if level {
                started.opening = Some(Opening::Level(path));
            } else if path.is_dir() || crate::project::is_project_file(&path) {
                started.opening = Some(Opening::Project(path));
            }
        }
    }
    started
}

/// The arguments that start the editor's copy on `opening`.
pub(crate) fn arguments(opening: &Opening, update: Option<&PathBuf>) -> Vec<OsString> {
    let mut args = Vec::new();
    if let Some(installer) = update {
        args.push(UPDATE.into());
        args.push(installer.into());
    }
    match opening {
        Opening::TestScene => args.push(TEST_SCENE.into()),
        Opening::Level(path) | Opening::Project(path) => args.push(path.into()),
    }
    args
}

/// Starts a copy of this program with the editor on `opening`.
pub(crate) fn start(opening: &Opening, update: Option<&PathBuf>) -> Result<(), String> {
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    std::process::Command::new(program)
        .args(arguments(opening, update))
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// The editor's window.
pub(crate) struct EditorWindow {
    editor: Option<Editor>,
    /// Why the editor couldn't open, if it couldn't.
    problem: Option<String>,
    /// What to open on the first frame.
    to_open: Option<Opening>,
    /// The slot sizes as last kept, to keep them again when they change.
    saved_sizes: Option<Sizes>,
}

impl EditorWindow {
    pub(crate) fn new(cc: &eframe::CreationContext<'_>, opening: Opening) -> Self {
        theme::apply(&cc.egui_ctx);
        Self {
            editor: None,
            problem: None,
            to_open: Some(opening),
            saved_sizes: None,
        }
    }

    /// Makes the editor on the window's GPU and opens `opening` in it.
    fn open(&mut self, opening: Opening, frame: &eframe::Frame) {
        let made = match frame.wgpu_render_state() {
            Some(gpu) => Editor::new(gpu),
            None => Err("the window has no GPU to draw with".to_string()),
        };
        let mut editor = match made {
            Ok(editor) => editor,
            Err(why) => {
                self.problem = Some(format!("The editor couldn't open: {why}."));
                return;
            }
        };
        if let Some(sizes) = frame
            .storage()
            .and_then(|s| eframe::get_value::<Sizes>(s, SIZES_KEY))
        {
            editor.set_sizes(sizes);
        }
        self.saved_sizes = Some(editor.sizes());
        match opening {
            Opening::TestScene => {}
            Opening::Level(level) => editor.open_alone(level),
            Opening::Project(path) => {
                if let Err(why) = editor.open_project(&path) {
                    editor.say(format!("That project can't be opened: {why}"));
                }
            }
        }
        self.editor = Some(editor);
    }
}

impl eframe::App for EditorWindow {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        if let Some(opening) = self.to_open.take() {
            self.open(opening, frame);
        }
        let Some(editor) = &mut self.editor else {
            egui::CentralPanel::default().show(ui, |ui| {
                widgets::sentence(ui, self.problem.as_deref().unwrap_or_default());
            });
            return;
        };
        if ui.ctx().input(|i| i.viewport().close_requested()) {
            editor.keep_project();
        }
        // Closing the window with changes not saved asks first.
        if ui.ctx().input(|i| i.viewport().close_requested())
            && editor.any_unsaved()
            && !editor.quit_agreed()
        {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::CancelClose);
            editor.leave(Leaving::Quit);
        }
        // The slots' sizes are kept once a drag of an edge has let go.
        if Some(editor.sizes()) != self.saved_sizes
            && !ui.ctx().input(|i| i.pointer.any_down())
            && let Some(storage) = frame.storage_mut()
        {
            eframe::set_value(storage, SIZES_KEY, &editor.sizes());
            storage.flush();
            self.saved_sizes = Some(editor.sizes());
        }
        if let Some(gpu) = frame.wgpu_render_state() {
            editor.ui(ui, gpu);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(args: &[&str]) -> Started {
        started(args.iter().map(OsString::from))
    }

    #[test]
    fn nothing_named_starts_the_launcher() {
        assert_eq!(read(&[]), Started::default());
        assert_eq!(read(&["no such thing.txt"]).opening, None);
    }

    #[test]
    fn the_launchers_arguments_read_back() {
        let level = Opening::Level(PathBuf::from("meadow.clevel"));
        let installer = PathBuf::from("setup.exe");
        for (opening, update) in [
            (Opening::TestScene, None),
            (level.clone(), Some(&installer)),
            (level, None),
        ] {
            let back = started(arguments(&opening, update));
            assert_eq!(back.opening, Some(opening));
            assert_eq!(back.update.as_ref(), update);
        }
    }

    #[test]
    fn a_project_folder_opens_the_editor() {
        let folder = std::env::temp_dir();
        let back = started([folder.clone().into_os_string()]);
        assert_eq!(back.opening, Some(Opening::Project(folder)));
    }
}
