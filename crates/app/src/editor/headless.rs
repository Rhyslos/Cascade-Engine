//! The editor with no window, for the command line: a project checked
//! as Problems would check it, the game's code checked at once rather
//! than on a thread of its own; and a level played as Play would play it,
//! tick by tick, on a script of input, saying what the Console says.

use super::Editor;
use super::console::Level;
use super::problems::Weight;
use game::input_script::Script;
use std::path::Path;

/// The most ticks a game is played for from the command line.
pub(crate) const MOST_TICKS: u64 = 1_000_000;

/// What to play.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Playing {
    /// The level, by its place in the project (`levels/cave.clevel`):
    /// none plays the project's first level.
    pub(crate) level: Option<String>,
    /// How many ticks: none plays the script to its end and a tick more,
    /// or ten seconds with no script.
    pub(crate) ticks: Option<u64>,
    /// The input to play with.
    pub(crate) script: Script,
}

/// How playing went.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Played {
    /// Ticks played.
    pub(crate) ticks: u64,
    /// The Console's errors, and warnings.
    pub(crate) errors: usize,
    pub(crate) warnings: usize,
    /// Whether game code stopped before the end.
    pub(crate) stopped: bool,
    /// The errors' and warnings' lines, with their ticks.
    pub(crate) troubles: Vec<String>,
}

/// What checking a project found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Report {
    /// The project's name.
    pub(crate) project: String,
    /// What opening it said, if anything (a first level that's missing).
    pub(crate) opened: Option<String>,
    /// Each problem: whether it's an error, its words and where.
    pub(crate) problems: Vec<(bool, String)>,
}

impl Report {
    /// How many errors there are.
    pub(crate) fn errors(&self) -> usize {
        self.problems.iter().filter(|(error, _)| *error).count()
    }

    /// The report as lines of text: each problem, then a last line saying
    /// whether the project checks out.
    pub(crate) fn text(&self) -> String {
        let mut text = format!("Checking {}\n", self.project);
        if let Some(said) = &self.opened {
            text.push_str(&format!("note     {said}\n"));
        }
        for (error, words) in &self.problems {
            let weight = if *error { "error  " } else { "warning" };
            text.push_str(&format!("{weight}  {words}\n"));
        }
        let (errors, warnings) = (self.errors(), self.problems.len() - self.errors());
        text.push_str(&match (errors, warnings) {
            (0, 0) => "The project checks out: no problems.\n".to_string(),
            (0, w) => format!(
                "The project checks out, with {} to look at.\n",
                count(w, "warning")
            ),
            (e, w) => format!(
                "The project doesn't check out: {} and {}.\n",
                count(e, "error"),
                count(w, "warning")
            ),
        });
        text
    }
}

/// `n` things, in words: "1 error", "3 errors".
fn count(n: usize, thing: &str) -> String {
    if n == 1 {
        format!("1 {thing}")
    } else {
        format!("{n} {thing}s")
    }
}

impl Editor {
    /// Opens the project at `path` with no window and finds its problems
    /// as Problems would: every level's, entity file's, clips file's and
    /// screen's, the game's code and its tags.
    pub(crate) fn check_project(path: &Path) -> Result<Report, String> {
        let mut editor = Self::headless();
        let project = editor.open_project(path)?;
        // Only a first level that's missing is worth saying.
        let missing = editor
            .project
            .as_ref()
            .is_some_and(|p| !p.main_level().is_file());
        let opened = editor.message.take().filter(|_| missing);
        let input = editor.code_input();
        let revision = editor.library.as_ref().map_or(0, |l| l.revision());
        editor.code.check_now(input, revision);
        editor.find_problems();
        let problems = editor
            .problems
            .iter()
            .map(|p| {
                let words = if p.place.is_empty() {
                    p.words.clone()
                } else {
                    format!("{}: {}", p.place, p.words)
                };
                (p.weight == Weight::Error, words)
            })
            .collect();
        Ok(Report {
            project,
            opened,
            problems,
        })
    }
}

impl Editor {
    /// Plays the project at `path` with no window, as Play would: the
    /// level asked for (or its first), `playing`'s script put in before
    /// each tick. Each line the Console says goes to `say` with its tick
    /// (tick 0 is as the game starts), and a last line says how it went.
    pub(crate) fn play_project(
        path: &Path,
        playing: &Playing,
        say: &mut dyn FnMut(String),
    ) -> Result<Played, String> {
        let mut editor = Self::headless();
        editor.open_project(path)?;
        if let Some(level) = &playing.level {
            let root = editor.project.as_ref().map(|p| p.root.clone());
            let file = root.unwrap_or_default().join(level);
            if !file.is_file() {
                return Err(format!("there's no level {level} in the project"));
            }
            editor.open(file, false);
        }
        let shown = editor
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .map_or_else(
                || "the level".to_string(),
                |n| n.to_string_lossy().into_owned(),
            );
        let per_second = u64::from(editor.ticks_per_second.max(1));
        let ticks = playing
            .ticks
            .or_else(|| playing.script.last_tick().map(|last| last + 1))
            .unwrap_or(per_second * 10)
            .clamp(1, MOST_TICKS);
        editor.console.echo();
        let mut played = Played::default();
        let mut pass_on = |editor: &mut Self, tick: u64, played: &mut Played| {
            for (level, words) in editor.console.take_heard() {
                let line = format!("tick {tick}  {}  {words}", level.word());
                match level {
                    Level::Error => played.errors += 1,
                    Level::Warning => played.warnings += 1,
                    Level::Info => {}
                }
                if level != Level::Info {
                    played.troubles.push(line.clone());
                }
                say(line);
            }
        };
        editor.play();
        pass_on(&mut editor, 0, &mut played);
        if editor.game.is_none() {
            played.stopped = true;
        }
        for tick in 1..=ticks {
            if played.stopped {
                break;
            }
            playing.script.play(tick, &mut editor.devices);
            let goes_on = editor.run_tick(tick);
            editor.take_printed();
            pass_on(&mut editor, tick, &mut played);
            played.ticks = tick;
            played.stopped = !goes_on;
        }
        let seconds = played.ticks as f64 / per_second as f64;
        say(format!(
            "Played {} of {shown} ({seconds:.1} seconds){}: {} and {}.",
            count(usize::try_from(played.ticks).unwrap_or(usize::MAX), "tick"),
            if played.stopped {
                ", where game code stopped"
            } else {
                ""
            },
            count(played.errors, "error"),
            count(played.warnings, "warning"),
        ));
        Ok(played)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(level: &str, code: &str) -> std::path::PathBuf {
        // Each test its own folder, as they run side by side.
        static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let made = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("cas-check-{}-{made}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a folder");
        let root = crate::project::create(&folder, "Farm")
            .expect("a project")
            .root;
        if !level.is_empty() {
            std::fs::write(root.join("main.clevel"), level).expect("a level");
        }
        if !code.is_empty() {
            std::fs::write(root.join("crops.cas"), code).expect("code");
        }
        root
    }

    #[test]
    fn a_new_project_checks_out() {
        let root = project("", "");
        let report = Editor::check_project(&root).expect("it opens");
        assert_eq!(report.project, "Farm");
        assert_eq!(report.errors(), 0, "{}", report.text());
        assert!(
            report
                .text()
                .ends_with("The project checks out: no problems.\n")
        );
    }

    #[test]
    fn a_mistake_in_code_fails_the_check() {
        let root = project("", "module Crops\n    nothing here is Cas\n");
        let report = Editor::check_project(&root).expect("it opens");
        assert!(report.errors() > 0, "{}", report.text());
        assert!(report.text().contains("crops.cas"), "{}", report.text());
        assert!(report.text().contains("doesn't check out"));
    }

    #[test]
    fn a_folder_with_no_project_says_why() {
        let empty = std::env::temp_dir().join(format!("cas-check-none-{}", std::process::id()));
        std::fs::create_dir_all(&empty).expect("a folder");
        assert!(Editor::check_project(&empty).is_err());
    }

    fn play(root: &Path, playing: &Playing) -> (Played, Vec<String>) {
        let mut said = Vec::new();
        let played =
            Editor::play_project(root, playing, &mut |line| said.push(line)).expect("it plays");
        (played, said)
    }

    #[test]
    fn a_level_plays_for_as_long_as_asked_printing_with_ticks() {
        let root = project(
            "",
            "export single module Crops {\n    int count: 0;\n    update {\n        count +: 1;\n        is count == 3? then { print(\"three\"); }\n    }\n}\nend\n",
        );
        let playing = Playing {
            ticks: Some(5),
            ..Playing::default()
        };
        let (played, said) = play(&root, &playing);
        assert_eq!(played.ticks, 5, "{said:?}");
        assert_eq!(played.errors, 0, "{said:?}");
        assert!(said.iter().any(|l| l == "tick 3  INFO  three"), "{said:?}");
        assert!(
            said.last()
                .is_some_and(|l| l.starts_with("Played 5 ticks of main.clevel"))
        );
    }

    #[test]
    fn a_mistake_in_code_stops_it_at_once() {
        let root = project("", "module Crops\n    nothing here is Cas\n");
        let (played, said) = play(&root, &Playing::default());
        assert!(played.stopped && played.errors > 0, "{said:?}");
        assert_eq!(played.ticks, 0);
    }

    #[test]
    fn a_module_stopped_by_a_mistake_while_running_is_an_error() {
        let root = project(
            "",
            "export single module Crops {\n    update {\n        print(Maths.sqrt(nothing));\n    }\n}\nend\n",
        );
        let playing = Playing {
            ticks: Some(3),
            ..Playing::default()
        };
        let (played, said) = play(&root, &playing);
        assert!(played.errors > 0, "{said:?}");
        assert!(
            said.iter()
                .any(|l| l.contains("ERROR") && l.contains("crops.cas")),
            "{said:?}"
        );
    }

    #[test]
    fn a_level_not_in_the_project_is_said() {
        let root = project("", "");
        let playing = Playing {
            level: Some("caves/deep.clevel".to_string()),
            ..Playing::default()
        };
        let why = Editor::play_project(&root, &playing, &mut |_| {}).unwrap_err();
        assert!(why.contains("caves/deep.clevel"));
    }

    #[test]
    fn a_script_plays_to_its_end_and_a_tick_more() {
        let root = project("", "");
        let playing = Playing {
            script: Script::read("4 press Space\n6 release Space").expect("a script"),
            ..Playing::default()
        };
        assert_eq!(play(&root, &playing).0.ticks, 7);
    }

    #[test]
    fn a_script_points_the_mouse_for_game_code() {
        let root = project(
            "",
            "import Input from \"game\";\n\nexport single module Aim {\n    update {\n        print(\"{Input.pointer()}\");\n    }\n}\nend\n",
        );
        let playing = Playing {
            ticks: Some(3),
            script: Script::read("2 point 12, 4.5").expect("a script"),
            ..Playing::default()
        };
        let (_, said) = play(&root, &playing);
        let aims: Vec<&String> = said.iter().filter(|l| l.contains('[')).collect();
        assert_eq!(aims.len(), 3, "{said:?}");
        assert!(aims[0].contains("[0.0, 0.0]"), "{said:?}");
        assert!(aims[1].contains("[12.0, 4.5]"), "{said:?}");
        assert!(aims[2].contains("[12.0, 4.5]"), "{said:?}");
    }

    #[test]
    fn the_last_line_counts_what_was_found() {
        let report = Report {
            project: "Farm".to_string(),
            opened: None,
            problems: vec![(true, "a".into()), (false, "b".into()), (false, "c".into())],
        };
        assert!(
            report
                .text()
                .ends_with("doesn't check out: 1 error and 2 warnings.\n")
        );
    }

    /// A copy of the sample platformer (samples/platformer), to play
    /// without writing into the repository.
    fn sample_platformer() -> std::path::PathBuf {
        sample("platformer")
    }

    /// A copy of the sample `name` (samples/<name>), to play without
    /// writing into the repository.
    fn sample(name: &str) -> std::path::PathBuf {
        fn copy(from: &Path, to: &Path) {
            std::fs::create_dir_all(to).expect("a folder");
            for entry in std::fs::read_dir(from).expect("the sample's folder") {
                let entry = entry.expect("a file");
                let name = entry.file_name();
                if name.to_string_lossy().starts_with('.') {
                    continue;
                }
                let path = entry.path();
                if path.is_dir() {
                    copy(&path, &to.join(&name));
                } else {
                    std::fs::copy(&path, to.join(&name)).expect("copied");
                }
            }
        }
        static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let made = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let to = std::env::temp_dir().join(format!("cas-sample-{}-{made}", std::process::id()));
        let _ = std::fs::remove_dir_all(&to);
        let from = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../samples")
            .join(name);
        copy(&from, &to);
        to
    }

    #[test]
    fn the_sample_platformer_checks_out() {
        let root = sample_platformer();
        let report = Editor::check_project(&root).expect("it opens");
        assert_eq!(report.errors(), 0, "{}", report.text());
    }

    #[test]
    fn the_sample_platformer_plays_from_start_to_end() {
        let root = sample_platformer();
        let text = std::fs::read_to_string(root.join("playthrough.txt")).expect("its script");
        let playing = Playing {
            script: Script::read(&text).expect("a script"),
            ..Playing::default()
        };
        let (played, said) = play(&root, &playing);
        assert_eq!(
            (played.errors, played.warnings, played.stopped),
            (0, 0, false),
            "{said:?}"
        );
        let has = |words: &str| said.iter().any(|l| l.ends_with(words));
        assert!(has("the slime is cut down"), "{said:?}");
        assert!(has("level complete with 3 coins"), "{said:?}");
    }

    #[test]
    fn in_the_sample_platformer_the_door_holds_without_its_key() {
        // Running straight past the lift, missing the key on its ledge.
        let root = sample_platformer();
        let script = "1 press D\n74 press Space\n94 release Space\n150 press J\n152 release J\n";
        let playing = Playing {
            ticks: Some(900),
            script: Script::read(script).expect("a script"),
            ..Playing::default()
        };
        let (played, said) = play(&root, &playing);
        assert_eq!(played.errors, 0, "{said:?}");
        assert!(
            !said.iter().any(|l| l.contains("level complete")),
            "{said:?}"
        );
    }

    #[test]
    fn the_sample_town_checks_out() {
        let root = sample("town");
        let report = Editor::check_project(&root).expect("it opens");
        assert_eq!(
            (report.errors(), report.problems.len()),
            (0, 0),
            "{}",
            report.text()
        );
    }

    #[test]
    fn the_sample_town_plays_from_start_to_end() {
        let root = sample("town");
        let text = std::fs::read_to_string(root.join("playthrough.txt")).expect("its script");
        let playing = Playing {
            script: Script::read(&text).expect("a script"),
            ..Playing::default()
        };
        let (played, said) = play(&root, &playing);
        assert_eq!(
            (played.errors, played.warnings, played.stopped),
            (0, 0, false),
            "{said:?}"
        );
        let has = |words: &str| said.iter().any(|l| l.ends_with(words));
        assert!(
            has("talked with Mira: Mira's hearts 1, seeds false, given false"),
            "{said:?}"
        );
        assert!(
            has("talked with Tom: Mira's hearts 1, seeds true, given false"),
            "{said:?}"
        );
        assert!(
            has("talked with Mira: Mira's hearts 3, seeds true, given true"),
            "{said:?}"
        );
    }

    /// A project whose code goes from its first level, holding `first`, to
    /// `Cave`, holding `second`, on its second tick, and `modules` with it.
    fn two_levels(first: &game::World, second: &game::World, modules: &str) -> Editor {
        let code = format!(
            "import World, LevelFile, Tile from \"game\";\n\
             export single module Going {{\n    int n: 0;\n    update {{\n        n +: 1;\n\
             is n == 2? then {{ World.changeLevel(LevelFile.Cave); }}\n    }}\n}}\n{modules}end\n"
        );
        let root = project(&game::level::write(first), &code);
        std::fs::write(root.join("Cave.clevel"), game::level::write(second)).expect("a level");
        let mut editor = Editor::headless();
        editor.open_project(&root).expect("it opens");
        editor.console.echo();
        editor
    }

    /// A level with a camera at `x`.
    fn with_camera(x: f32) -> game::World {
        let mut world = game::World::default();
        let camera = world.spawn("Camera", game::world::Transform::at([x, 0.0]));
        world.get_mut(camera).expect("made").camera = Some(Box::default());
        world
    }

    fn play_ticks(editor: &mut Editor, ticks: std::ops::RangeInclusive<u64>) {
        for tick in ticks {
            assert!(editor.run_tick(tick), "{:?}", editor.message);
        }
    }

    #[test]
    fn another_level_starts_as_the_first_does() {
        let mut editor = two_levels(&with_camera(0.0), &with_camera(100.0), "");
        editor.rules.steepest_slope = 20.0;
        editor.play();
        play_ticks(&mut editor, 1..=4);
        assert_eq!(editor.play.elsewhere(), Some("Cave"));
        assert_eq!(editor.world.steepest_slope(), 20.0);
        // Its parallax layers are where they were put: its own camera
        // hasn't moved.
        assert_eq!(editor.camera_moved(), [0.0, 0.0]);

        // Loaded after its camera moved, it's seen as it was saved.
        let camera = editor.world.active_camera().expect("a camera");
        editor.world.place_mut(camera).expect("there").position = [130.0, 0.0];
        editor.save_game("Slot 1");
        editor.load_game("Slot 1");
        assert_eq!(editor.camera_moved(), [30.0, 0.0]);
        assert_eq!(editor.world.steepest_slope(), 20.0);
    }

    #[test]
    fn code_knows_every_level_s_tiles_and_runs_a_tile_map_s_code_in_each() {
        let mut map = game::tiles::TileMap::new("", [16, 16]);
        map.tiles =
            vec![toml::from_str("name = \"Soil\"\npicture = \"\"\nat = [0, 0]").expect("a tile")]
                .into();
        map.code = vec!["Crops".to_string()];
        let mut editor = two_levels(
            &game::World::default(),
            &game::World::default(),
            "module Crops {\n    init { print(\"growing {Tile.Soil}\"); }\n}\n",
        );
        let library = editor.library.as_mut().expect("a project");
        let file = super::super::tile_files::new_file(library, "", &map, "Field").expect("made");
        let mut cave = game::World::default();
        let field = cave.spawn("Field", game::world::Transform::default());
        map.file = file;
        cave.get_mut(field).expect("made").tiles = Some(Box::new(map));
        let root = library.root().to_path_buf();
        std::fs::write(root.join("Cave.clevel"), game::level::write(&cave)).expect("a level");
        editor.play();
        assert!(editor.game.is_some(), "{:?}", editor.message);
        play_ticks(&mut editor, 1..=4);
        editor.take_printed();
        let heard = editor.console.take_heard();
        assert!(
            heard.iter().any(|(_, words)| words.contains("growing")),
            "{heard:?}"
        );
    }
}
