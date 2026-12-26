//! The editor with no window, for the command line: a project checked
//! as Problems would check it, the game's code checked at once rather
//! than on a thread of its own; and a level played as Play would play it,
//! tick by tick, on a script of input, saying what the Console says.

use super::Editor;
use super::console::Level;
use super::problems::Weight;
use super::screen_draw::{Drawn, Frame, Pictures, Values, draw, on_screen};
use eframe::egui::{self, Rect};
use game::input::OnScreen;
use game::input_script::{PartPlace, Script};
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
    /// Every entity's place after every tick, as one number, for tests to
    /// see whether anything moved differently.
    #[cfg(test)]
    pub(crate) moved: u64,
}

#[cfg(test)]
impl Played {
    /// Adds where everything is in `world` to `moved`.
    fn note_places(&mut self, world: &game::World) {
        for (_, place, _) in world.iter_placed() {
            let [x, y] = place.position;
            for bits in [x, y, place.rotation, place.scale].map(f32::to_bits) {
                self.moved = (self.moved ^ u64::from(bits)).wrapping_mul(0x0100_0000_01b3);
            }
        }
    }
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
    /// The project at `path` and its code, read with no window: for an
    /// export.
    pub(crate) fn project_and_code(
        path: &Path,
    ) -> Result<(crate::project::Project, crate::code::Input), String> {
        let mut editor = Self::headless();
        editor.open_project(path)?;
        let input = editor.code_input();
        let project = editor.project.take().ok_or("it has no project")?;
        Ok((project, input))
    }

    /// Plays the project at `path`, or a finished game, with no window, as
    /// Play would: the
    /// level asked for (or its first), `playing`'s script put in before
    /// each tick. Each line the Console says goes to `say` with its tick
    /// (tick 0 is as the game starts), and a last line says how it went.
    pub(crate) fn play_project(
        path: &Path,
        playing: &Playing,
        say: &mut dyn FnMut(String),
    ) -> Result<Played, String> {
        let mut editor = Self::headless();
        if is_finished(path) {
            // Kept apart from its player's own saves.
            let saves = std::env::temp_dir().join(format!("cascade-play-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&saves);
            let game = crate::shipped::Shipped::open(path)?;
            editor.open_shipped(&game, playing.level.as_deref(), saves)?;
        } else {
            editor.open_project(path)?;
        }
        if let Some(level) = playing.level.as_ref().filter(|_| !editor.is_alone()) {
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
                    Level::Info | Level::Sound => {}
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
        let script = &playing.script;
        let glass = script.points_at_parts().then(|| Glass::new(&mut editor));
        for tick in 1..=ticks {
            if played.stopped {
                break;
            }
            let part = script.part_at(tick);
            let pointed = glass
                .as_ref()
                .zip(part)
                .map(|(g, p)| g.at(&editor, tick, p));
            if let (Some(Err(why)), Some(part)) = (&pointed, part)
                && script.presses(tick, "Mouse Left")
            {
                let words = format!("The script's click on {part} lands on nothing: {why}.");
                editor.console.add(Level::Warning, &words);
            }
            script.play(tick, &mut editor.devices);
            editor.devices.set_on_screen(pointed.and_then(Result::ok));
            let goes_on = editor.run_tick(tick);
            editor.take_printed();
            pass_on(&mut editor, tick, &mut played);
            #[cfg(test)]
            played.note_places(&editor.world);
            played.ticks = tick;
            // Code that quits ends the game, and isn't a mistake.
            if !goes_on && !editor.running() {
                break;
            }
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

/// The screens laid out with no window to draw them in, for a script to point
/// at their parts.
struct Glass {
    ctx: egui::Context,
}

/// The window they're laid out as if in, across and down.
const GLASS: [f32; 2] = [1920.0, 1080.0];

impl Glass {
    fn new(editor: &mut Editor) -> Self {
        let ctx = egui::Context::default();
        crate::ui::theme::apply(&ctx);
        editor.keep_screen_fonts(&ctx);
        let glass = Self { ctx };
        // The fonts are taken in on the first frame.
        glass.frame(0, |_| {});
        glass
    }

    fn frame(&self, tick: u64, mut draw: impl FnMut(&mut egui::Ui)) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, GLASS.into())),
            time: Some(tick as f64 / 60.0),
            ..egui::RawInput::default()
        };
        let mut output = self.ctx.run_ui(input, |ui| draw(ui));
        output.textures_delta.clear();
    }

    /// What a click in the middle of `part` lands on as the game is now, if
    /// that's the part; why not, otherwise.
    fn at(&self, editor: &Editor, tick: u64, part: &PartPlace) -> Result<OnScreen, String> {
        let PartPlace { screen, part, item } = part;
        let all = editor.play.shown_screens(|_| true);
        let Some((_, made)) = all.iter().find(|(name, _)| name == screen) else {
            return Err(format!("there's no screen called {screen}"));
        };
        let Some(element) = made.elements.iter().find(|e| e.name == *part) else {
            return Err(format!("{screen} has no part called {part}"));
        };
        if !element.is_box() && element.heard().is_none() {
            return Err(format!("{part} doesn't take clicks, as it sends nothing"));
        }
        let Some(bridge) = &editor.game else {
            return Err("the game isn't running".to_string());
        };
        let state = bridge.screen_state();
        let shown = editor.screens_shown(&state);
        if !shown.iter().any(|(name, _)| name == screen) {
            return Err(format!("{screen} isn't shown"));
        }
        let resolution = editor.pixels.resolution;
        let [w, h] = resolution.map(|v| v.max(1) as f32);
        let scale = (GLASS[0] / w).min(GLASS[1] / h);
        let frame = Frame {
            rect: Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h) * scale),
            resolution,
            seen: resolution,
            dots: 1.0,
            sizes: bridge.sizes(),
        };
        let values = Values::of(&state, &editor.screen_fonts);
        let mut laid: Vec<Vec<Drawn>> = Vec::new();
        self.frame(tick, |ui| {
            laid = shown
                .iter()
                .map(|(name, made)| draw(ui, &frame, name, made, &Pictures::new(), &values))
                .collect();
        });
        let screens = || shown.iter().zip(&laid);
        let is_it = |made: &game::screens::Screen, d: &&Drawn| {
            made.elements[d.element].name == *part && (item.is_none() || d.item == *item)
        };
        let spot = screens()
            .find(|((name, _), _)| name == screen)
            .and_then(|((_, made), drawn)| drawn.iter().find(|d| is_it(made, d)));
        let Some(spot) = spot else {
            return Err(match item {
                Some(item) => format!("it's hidden, or its list has no item {item}"),
                None => "it's hidden".to_string(),
            });
        };
        let middle = spot.rect.center();
        // A later screen is drawn over an earlier one.
        let found = screens()
            .rev()
            .find_map(|((name, made), drawn)| on_screen(name, made, drawn, middle));
        match found {
            Some(on) if on.part == format!("{screen}.{part}") && on.item == spot.item => Ok(on),
            Some(on) => Err(format!("{} is over it", on.part)),
            None => Err("it's faded out".to_string()),
        }
    }
}

/// Whether `path` is a finished game: its pack, or its program.
fn is_finished(path: &Path) -> bool {
    path.is_file()
        && (path.extension().is_some_and(|e| e == pack::EXTENSION)
            || pack::in_program(path).is_some())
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

    /// A project with a menu shown by code: a button, one under a cover, and a
    /// list of two.
    fn with_a_menu() -> std::path::PathBuf {
        let root = project(
            "",
            r#"import Screens, ScreenFile, ScreenPart, StartPressed, PickPressed from "game";

export single module Menu {
    link StartPressed: start;
    link PickPressed: pick;
    init {
        after 0.05 {
            Screens.show(ScreenFile.Title);
            Screens.setItems(ScreenPart.Title.Slots, ["Ada", "Bo"]);
        }
    }
    method start(int item, string words) {
        print("start {words}");
    }
    method pick(int item, string words) {
        print("pick {item} {words}");
    }
}
end
"#,
        );
        use game::screens::{Element, Screen, Shows};
        let at = |offset: [f32; 2], size: [f32; 2], element: Element| Element {
            offset,
            size,
            ..element
        };
        let button = |name: &str, says: &str, sends: &str| {
            let mut made = Element::button(name);
            if let Shows::Button { words, heard, .. } = &mut made.shows {
                *words = says.to_string();
                *heard = sends.to_string();
            }
            made
        };
        let slot = Element {
            parent: Some("Slots".to_string()),
            ..button("Slot", "{item}", "PickPressed")
        };
        let screen = game::screens::write(&Screen {
            elements: vec![
                at(
                    [10.0, 10.0],
                    [60.0, 16.0],
                    button("Start", "New farm", "StartPressed"),
                ),
                at(
                    [10.0, 40.0],
                    [60.0, 16.0],
                    button("Under", "Covered", "StartPressed"),
                ),
                at([0.0, 36.0], [100.0, 30.0], Element::panel("Cover")),
                at([120.0, 10.0], [60.0, 80.0], Element::list("Slots")),
                at([0.0, 0.0], [60.0, 16.0], slot),
            ],
            ..Screen::default()
        });
        std::fs::write(root.join("Title.cscreen"), screen).expect("a screen");
        root
    }

    #[test]
    fn a_script_clicks_the_buttons_of_a_screen() {
        let root = with_a_menu();
        let click = |at: u64, part: &str| {
            format!(
                "{at} point {part}\n{at} press Mouse Left\n{} release Mouse Left\n",
                at + 2
            )
        };
        let script = [
            click(1, "Title.Start"),
            click(10, "Title.Start"),
            click(20, "Title.Slot 1"),
            click(30, "Title.Under"),
            click(40, "Title.Slot 7"),
            click(50, "Title.Gone"),
        ]
        .concat();
        let playing = Playing {
            script: Script::read(&script).expect("a script"),
            ..Playing::default()
        };
        let (played, said) = play(&root, &playing);
        let lines: Vec<&str> = said
            .iter()
            .filter(|l| l.contains("start ") || l.contains("pick ") || l.contains("The script"))
            .map(|l| l.split_once("  ").map_or(l.as_str(), |(_, rest)| rest))
            .collect();
        assert_eq!(
            lines,
            [
                "WARN  The script's click on Title.Start lands on nothing: Title isn't shown.",
                "INFO  start New farm",
                "INFO  pick 1 Bo",
                "WARN  The script's click on Title.Under lands on nothing: Title.Cover is over it.",
                "WARN  The script's click on Title.Slot 7 lands on nothing: it's hidden, or its list has no item 7.",
                "WARN  The script's click on Title.Gone lands on nothing: Title has no part called Gone.",
            ],
            "{said:?}"
        );
        assert_eq!(played.warnings, 4);
    }

    /// Money, a clock and a menu, all code for the whole game, kept by one
    /// save: the menu's left out.
    #[test]
    fn one_save_keeps_the_code_for_the_whole_game_but_what_s_left_out() {
        let root = project(
            "",
            r#"import World from "game";

data Slot { string name; int count; }

export single module Clock {
    int day: 1;
}
export single module Bag {
    lock int most: 20;
    lock int lucky: Random.int(1, 9);
    int gold: 10;
    Array(Slot) slots: [];
    Clock clock: Clock;
}
export single module Menu {
    bool open: false;
}
single module Player {
    int ticks: 0;
    update {
        ticks +: 1;
        is ticks == 2? then {
            Bag.gold: 55;
            Bag.slots.add({ name: "Turnip", count: 3 });
            Clock.day: 4;
            Menu.open: true;
            World.saveGame("Day 4");
        }
        is ticks == 4? then {
            Bag.gold: 0;
            Bag.slots.clear();
            Clock.day: 9;
            Menu.open: false;
            World.loadGame("Day 4");
        }
        is ticks == 6? then {
            print("{Bag.gold} gold, {Bag.slots[0].count} {Bag.slots[0].name}, day {Clock.day}, {Bag.clock.day}, menu {Menu.open}");
        }
    }
}
end
"#,
        );
        let file = root.join("Farm.cge");
        let text = std::fs::read_to_string(&file).expect("the project");
        let left_out = "\n[saving]\nleft_out = [\"Menu\", \"Player\"]\n";
        std::fs::write(&file, text + left_out).expect("the project");
        let playing = Playing {
            ticks: Some(8),
            ..Playing::default()
        };
        let (played, said) = play(&root, &playing);
        assert_eq!((played.errors, played.warnings), (0, 0), "{said:?}");
        assert!(
            said.iter()
                .any(|l| l.ends_with("55 gold, 3 Turnip, day 4, 4, menu false")),
            "{said:?}"
        );
        let folder = root.join(crate::editor::code_cards::SAVES);
        let text = std::fs::read_to_string(game::saves::file(&folder, "Day 4")).expect("the save");
        let save = game::saves::read(&text).expect("it reads");
        let kept: Vec<&str> = save.singles.iter().map(|s| s.module.as_str()).collect();
        assert_eq!(kept, ["Bag", "Clock"]);
        assert!(
            !text.contains("\"clock\""),
            "a module it holds is left as it is"
        );
        assert!(
            !text.contains("\"most\""),
            "what's written out is the code's"
        );
        assert!(text.contains("\"lucky\""));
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
    fn sample_platformer() -> Copied {
        sample("platformer")
    }

    /// A copied folder, gone when it's let go: the farm's saves take a lot
    /// of room.
    struct Copied(std::path::PathBuf);

    impl std::ops::Deref for Copied {
        type Target = std::path::PathBuf;
        fn deref(&self) -> &Self::Target {
            &self.0
        }
    }

    impl Drop for Copied {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A copy of the sample `name` (samples/<name>), to play without
    /// writing into the repository.
    fn sample(name: &str) -> Copied {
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
        Copied(to)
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
    fn the_sample_yard_is_crossed_from_start_to_end() {
        let root = sample("yard");
        let report = Editor::check_project(&root).expect("it opens");
        assert_eq!(report.errors(), 0, "{}", report.text());
        let text = std::fs::read_to_string(root.join("playthrough.txt")).expect("its script");
        let playing = Playing {
            script: Script::read(&text).expect("a script"),
            ticks: Some(2_100),
            ..Playing::default()
        };
        let (played, said) = play(&root, &playing);
        assert_eq!((played.errors, played.warnings), (0, 0), "{said:?}");
        let words = [
            "a bomb went off",
            "the axe caught the hero",
            "across the yard",
        ];
        for words in words {
            assert!(said.iter().any(|l| l.ends_with(words)), "{words}: {said:?}");
        }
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

    /// Today's movement is kept as it is while bodies are built beside it:
    /// every sample moves as it did when these numbers were noted, to the
    /// last bit. A change here is a change to how made games play.
    #[test]
    fn the_samples_move_as_they_always_have() {
        let noted = [
            ("first-level", "playthrough.txt", 5_645_954_924_205_668_216),
            ("platformer", "playthrough.txt", 16_543_738_177_511_266_905),
            ("flow-level", "playthrough.txt", 5_645_954_924_205_668_216),
            ("town", "playthrough.txt", 999_405_896_311_469_902),
            ("farm", "mine.txt", 2_865_598_389_666_753_993),
        ];
        let now = noted.map(|(name, script, _)| {
            let root = sample(name);
            let text = std::fs::read_to_string(root.join(script)).expect("its script");
            let playing = Playing {
                script: Script::read(&text).expect("a script"),
                ..Playing::default()
            };
            let (played, said) = play(&root, &playing);
            assert_eq!(played.errors, 0, "{name}: {said:?}");
            (name, script, played.moved)
        });
        assert_eq!(now, noted);
    }

    /// The samples play through on full movement as they do on legacy.
    #[test]
    fn the_samples_play_through_on_full_movement() {
        for (name, script) in [
            ("first-level", "playthrough.txt"),
            ("platformer", "playthrough.txt"),
            ("town", "playthrough.txt"),
            ("farm", "mine.txt"),
        ] {
            let root = sample(name);
            let text = std::fs::read_to_string(root.join(script)).expect("its script");
            let said = ["legacy", "full"].map(|movement| {
                let mut project = crate::project::open(&root).expect("a project");
                let mut rules = project.file.game.rules();
                rules.full_movement = movement == "full";
                rules.new_seed_each_play = false;
                project.file.game = project.file.game.with_rules(rules);
                project.save().expect("it's saved");
                let playing = Playing {
                    script: Script::read(&text).expect("a script"),
                    ..Playing::default()
                };
                let (played, said) = play(&root, &playing);
                assert_eq!(played.errors, 0, "{name}, {movement}: {said:?}");
                said
            });
            if name == "farm" {
                // The mine's slimes and those sent places go round each other
                // a little differently, so its fights do too.
                let bottom = |said: &[String]| said.iter().any(|l| l.contains("the bottom"));
                assert!(said.iter().all(|said| bottom(said)), "{said:?}");
                continue;
            }
            assert_eq!(said[1], said[0], "{name}: full, then legacy");
        }
    }

    /// Every sample exported and played from its pack: it says what the
    /// project says, tick for tick.
    #[test]
    fn the_samples_play_the_same_once_exported() {
        for name in ["platformer", "town", "farm", "yard"] {
            let root = sample(name);
            let text = std::fs::read_to_string(root.join("playthrough.txt")).expect("its script");
            let playing = Playing {
                script: Script::read(&text).expect("a script"),
                ..Playing::default()
            };
            let ready = crate::export::Ready::open(&root).expect("it can be exported");
            let folder = root.join("out");
            std::fs::create_dir_all(&folder).expect("a folder");
            let settings = crate::export::Settings::default();
            let locked = crate::export::Settings {
                locked: true,
                machine_code: false,
                ..settings.clone()
            };
            let packs = [("plain", settings), ("locked", locked)].map(|(name, settings)| {
                let to = folder.join(format!("{name}.cpack"));
                crate::export::write_pack(&ready, &settings, &to, None, &|_, _| true)
                    .expect("it's written");
                to
            });
            // Nothing of how it was made is in it.
            let bytes = std::fs::read(&packs[0]).expect("the pack");
            for source in ["export single module", "Input.axis(Action"] {
                let is_there = bytes.windows(source.len()).any(|w| w == source.as_bytes());
                assert!(!is_there, "{name} has its code in it: {source}");
            }
            let (played, plain) = play(&root, &playing);
            assert_eq!(
                (played.errors, played.warnings),
                (0, 0),
                "{name}: {plain:?}"
            );
            for pack in packs {
                let (from_pack, said) = play(&pack, &playing);
                assert_eq!(said, plain, "{name}");
                assert_eq!(from_pack, played);
            }
        }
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

    #[test]
    fn the_sample_farm_checks_out_and_plays_through_a_week() {
        let root = sample("farm");
        let report = Editor::check_project(&root).expect("it opens");
        assert_eq!(report.problems, [], "{}", report.text());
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
        let place = |words: &str| said.iter().rposition(|l| l.ends_with(words));
        let first = |words: &str| said.iter().position(|l| l.ends_with(words));
        // The week, in order.
        let order = [
            "day 2 begins, a Tuesday",
            "Mira is at Flowers",
            "day 4 begins, a Thursday",
            "harvested a turnip: 3 now",
            "Mira's hearts: 1",
            "The shop opens at 9 and closes at 17.",
            "sold 2 for 40",
            "bought 3 seeds: 25 gold left",
            "day 7 begins, a Sunday",
            "The shop is closed on Sundays.",
            "day 8 begins, a Monday",
        ];
        let places: Vec<_> = order.iter().map(|words| first(words)).collect();
        assert!(places.iter().all(Option::is_some), "{places:?} {said:?}");
        assert!(places.is_sorted(), "{places:?} {said:?}");
        // The last morning loaded, its turnips are there to pick again.
        let picked = place("harvested a turnip: 3 now");
        assert!(place("loaded Day 8") < picked, "{said:?}");
        let folder = root.join(crate::editor::code_cards::SAVES);
        let kept = game::saves::saved_in(&folder);
        assert_eq!(
            (kept.len(), kept[0].as_str()),
            (7, "Day 8"),
            "the latest first"
        );
    }

    #[test]
    fn the_sample_farm_is_heard() {
        let root = sample("farm");
        let mut editor = Editor::headless();
        editor.open_project(&root).expect("it opens");
        editor.sounds.device = Some(sound::SoundDevice::for_tests());
        editor.console.shown[3] = true;
        editor.play();
        while editor.sounds.busy() {
            editor.keep_sounds();
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let held = editor.sounds.held();
        assert!(held < 8 << 20, "the whole farm's sounds take {held} bytes");
        editor.console.echo();
        let text = std::fs::read_to_string(root.join("playthrough.txt")).expect("its script");
        let script = Script::read(&text).expect("a script");
        let mut heard = std::collections::BTreeSet::new();
        for tick in 1..=2_400 {
            script.play(tick, &mut editor.devices);
            assert!(editor.run_tick(tick));
            editor.play_game_sounds();
            for (level, words) in editor.console.take_heard() {
                assert!(level != Level::Warning && level != Level::Error, "{words}");
                if let Some(name) = words.strip_prefix("played    ") {
                    let name = name.split(':').next().unwrap_or(name);
                    heard.insert(name.to_string());
                }
            }
        }
        for name in ["FarmTune", "TownTune", "Step", "Dig", "Water"] {
            assert!(heard.contains(name), "{name} isn't among {heard:?}");
        }
        assert_eq!(
            editor.sounds.device.as_ref().and_then(|d| d.music()),
            Some("sounds/TownTune.ogg"),
            "the town's took over as the farmer walked in"
        );
    }

    #[test]
    fn the_sample_farm_plays_through_a_year() {
        let root = sample("farm");
        let text = std::fs::read_to_string(root.join("year.txt")).expect("its script");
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
        let order = [
            "Mira's hearts: 1",
            "Summer comes, year 1",
            "Autumn comes, year 1",
            "Mira's hearts: 5",
            "bought 3 seeds: 125 gold left",
            "Winter comes, year 1",
            "found a gem: 1 now",
            "sold 1 gem for 30",
            "Springtime comes, year 2",
        ];
        let first = |words: &&str| said.iter().position(|l| l.ends_with(*words));
        let places: Vec<_> = order.iter().map(first).collect();
        assert!(places.iter().all(Option::is_some), "{places:?} {said:?}");
        assert!(places.is_sorted(), "{places:?} {said:?}");
        // Five crops picked before the winter, none in it, and one after.
        let picked = |l: &&String| l.ends_with("harvested a turnip: 3 now");
        let [winter, spring] = [places[5], places[8]].map(Option::unwrap_or_default);
        assert_eq!(said[..winter].iter().filter(picked).count(), 5);
        assert_eq!(said[winter..spring].iter().filter(picked).count(), 0);
        assert_eq!(said[spring..].iter().filter(picked).count(), 1);
    }

    #[test]
    fn the_sample_farms_mine_plays_through_ten_floors() {
        let root = sample("farm");
        let text = std::fs::read_to_string(root.join("mine.txt")).expect("its script");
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
        // Down through the floors, home asleep, and back by the rope.
        let mut order = vec!["into the mine, to floor 1".to_string()];
        order.push("a slime is gone".to_string());
        order.extend((2..=10).map(|floor| format!("down to floor {floor}")));
        order.extend(
            [
                "the bottom of the mine",
                "found a gem: 4 now",
                "day 2 begins, a Tuesday",
                "sold 4 gems for 120",
                "into the mine, to floor 10",
            ]
            .map(String::from),
        );
        let first = |words: &String| said.iter().position(|l| l.ends_with(words.as_str()));
        let places: Vec<_> = order.iter().map(first).collect();
        assert!(places.iter().all(Option::is_some), "{places:?} {said:?}");
        assert!(places.is_sorted(), "{places:?} {said:?}");
    }

    /// The first level, with code that says where its player is and how
    /// many coins it has, every tenth tick, played on `script`.
    fn first_level(script: &str) -> (Played, Vec<String>) {
        watched("first-level", script)
    }

    /// [`first_level`] for the sample `name`, made as that level is.
    fn watched(name: &str, script: &str) -> (Played, Vec<String>) {
        let root = sample(name);
        std::fs::write(
            root.join("Watch.cas"),
            "import World, Tag, Entity from \"game\";\nimport CoinCount from \"Coin.centity\";\n\
             single module Watch {\n    int ticks: 0;\n    update {\n        ticks +: 1;\n\
             Entity player: World.nearest([0, 0], Tag.Player);\n\
             is ticks % 10 == 0 && player != nothing? then {\n\
             print(\"at {player.position.x:0} exactly {player.position} {player.mirrored} with {CoinCount.total} coins\");\n        }\n    }\n}\nend\n",
        )
        .expect("code");
        let playing = Playing {
            ticks: Some(320),
            script: Script::read(script).expect("a script"),
            ..Playing::default()
        };
        play(&root, &playing)
    }

    #[test]
    fn the_manual_s_first_level_checks_out_and_plays_from_start_to_end() {
        let root = sample("first-level");
        let report = Editor::check_project(&root).expect("it opens");
        assert_eq!(report.problems, [], "{}", report.text());
        let script = std::fs::read_to_string(root.join("playthrough.txt")).expect("its script");
        let (played, said) = first_level(&script);
        assert_eq!((played.errors, played.warnings), (0, 0), "{said:?}");
        // Three in the first level, and one in the cave.
        assert!(said.iter().any(|l| l.ends_with("with 4 coins")), "{said:?}");
    }

    #[test]
    fn the_first_level_made_with_flows_plays_the_same_as_with_code() {
        let root = sample("flow-level");
        let report = Editor::check_project(&root).expect("it opens");
        assert_eq!(report.problems, [], "{}", report.text());
        let through = std::fs::read_to_string(root.join("playthrough.txt")).expect("its script");
        // All the way through; into the slime again and again, until every
        // heart is gone; and walking back and forth.
        let scripts = [
            through.as_str(),
            "1 press D\n",
            "1 press D\n60 release D\n61 press A\n90 release A\n",
        ];
        for script in scripts {
            let places = |(played, said): (Played, Vec<String>)| -> Vec<String> {
                assert_eq!((played.errors, played.warnings), (0, 0), "{said:?}");
                said.into_iter().filter(|l| l.contains("  at ")).collect()
            };
            let code = places(watched("first-level", script));
            let flows = places(watched("flow-level", script));
            assert!(code.len() > 20, "{code:?}");
            assert_eq!(flows, code, "played with {script}");
        }
    }

    #[test]
    fn in_the_manual_s_first_level_the_slime_hurts() {
        // Running straight into it knocks the player back.
        let (played, said) = first_level("1 press D\n140 release D\n");
        assert_eq!(played.errors, 0, "{said:?}");
        let at = |line: &String| -> Option<f32> {
            let words = line.split("at ").nth(1)?;
            words.split(' ').next()?.parse().ok()
        };
        let places: Vec<f32> = said.iter().filter_map(at).collect();
        assert!(
            places.windows(2).any(|two| two[1] < two[0] - 0.5),
            "nothing knocked it back: {places:?}"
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
        editor.save_game("Slot 1", "In the cave");
        let saves = editor.saves_folder().expect("a project's");
        let about = game::saves::saved_about(&saves, "Slot 1");
        assert_eq!(about.as_deref(), Some("In the cave"));
        editor.load_game("Slot 1");
        assert_eq!(editor.camera_moved(), [30.0, 0.0]);
        assert_eq!(editor.world.steepest_slope(), 20.0);
    }

    #[test]
    fn a_room_is_visited_and_what_s_outside_is_kept_as_it_was() {
        use game::world::Transform;
        let code = r#"import World, LevelFile, Entity, Tag, CameBack from "game";

export single module Hears {
    link CameBack: back;
    method back(LevelFile level, float seconds) {
        print("back in {level} after {seconds * 60:0} ticks");
    }
}

module Hero {
    int coins: 0;
    int ticks: 0;
    update {
        ticks +: 1;
        is ticks == 1? then { coins: 7; }
        print("hero {coins} at {entity.position.x:0} on {ticks}");
    }
}

module Door {
    LevelFile leads: LevelFile.Cave;
    link entity.Entered: through;
    method through(Entity who) {
        print("a door to {leads}");
        World.visit(leads, who);
    }
}

module Clock {
    int n: 0;
    update {
        n +: 1;
        entity.position: [100 + n, 0];
        print("clock {n}");
    }
}
end
"#;
        let named = |module: &str| game::code::Component::new(module);
        let level = |hero: f32, door: f32, clock: bool| {
            let mut world = with_camera(0.0);
            let id = world.spawn("Hero", Transform::at([hero, 0.0]));
            let made = world.get_mut(id).expect("made");
            made.collider = Some(game::colliders::Collider::solid(
                game::colliders::Shape::Box {
                    size: [1.0, 1.0],
                    offset: [0.0, 0.5],
                },
            ));
            made.code.push(named("Hero"));
            let id = world.spawn("Door", Transform::at([door, 0.0]));
            let made = world.get_mut(id).expect("made");
            made.zone = Some(game::zones::Zone::default());
            made.code.push(named("Door"));
            if clock {
                let id = world.spawn("Clock", Transform::default());
                world.get_mut(id).expect("made").code.push(named("Clock"));
            }
            world
        };
        let root = project(&game::level::write(&level(0.0, 20.0, true)), code);
        let mut cave = level(50.0, 70.0, false);
        let door = cave.iter().find(|(_, e)| e.name == "Door").expect("made").0;
        let back = game::code::Saved::Text("Main".into());
        cave.get_mut(door).expect("there").code[0]
            .values
            .insert("leads".into(), back);
        std::fs::write(root.join("Cave.clevel"), game::level::write(&cave)).expect("a level");
        let mut editor = Editor::headless();
        editor.open_project(&root).expect("it opens");
        let first = editor.level_now();
        assert_eq!(first, "Main", "the test's names");
        editor.play();
        assert!(editor.game.is_some(), "{:?}", editor.message);
        let stand = |editor: &mut Editor, x: f32| {
            let hero = editor.world.iter().find(|(_, e)| e.name == "Hero");
            let hero = hero.expect("there").0;
            editor.world.place_mut(hero).expect("there").position = [x, 0.0];
        };
        let clock = |editor: &Editor| {
            let mut all = editor.world.iter();
            let id = all.find(|(_, e)| e.name == "Clock").map(|(id, _)| id);
            id.and_then(|id| editor.world.local(id))
                .map(|t| t.position[0])
        };
        play_ticks(&mut editor, 1..=3);
        stand(&mut editor, 20.0);
        play_ticks(&mut editor, 4..=4);
        assert_eq!(editor.play.elsewhere(), Some("Cave"));
        assert_eq!(clock(&editor), None);
        let places = |editor: &Editor| {
            let heroes = editor.world.iter().filter(|(_, e)| e.name == "Hero");
            heroes
                .filter_map(|(id, _)| Some(editor.world.local(id)?.position[0]))
                .collect::<Vec<_>>()
        };
        assert_eq!(places(&editor), [50.0], "one hero, where the room's stood");
        play_ticks(&mut editor, 5..=8);
        // Saved in the room, and loaded: what's outside is still kept.
        editor.save_game("Inside", "");
        editor.play.forget_kept();
        editor.load_game("Inside");
        stand(&mut editor, 70.0);
        play_ticks(&mut editor, 9..=9);
        assert_eq!(editor.play.elsewhere(), Some("Main"));
        assert_eq!(places(&editor), [20.0], "outside the door it went in by");
        // Four ticks before the visit, and it goes on from there.
        assert_eq!(clock(&editor), Some(104.0));
        play_ticks(&mut editor, 10..=11);
        assert_eq!(clock(&editor), Some(106.0));
        assert_eq!(
            editor.play.elsewhere(),
            Some("Main"),
            "standing in the doorway doesn't go through it again"
        );
        editor.take_printed();
        let said = editor.console.copied_all();
        assert!(said.contains("hero 7 at 20 on 11"), "{said}");
        // Told as it comes back, before the clock goes on: gone for the
        // ticks since the fourth, those before the save too.
        assert_eq!(said.matches("back in").count(), 1, "{said}");
        let back = said.find("back in Main after 5 ticks").expect(&said);
        assert!(back < said.find("clock 5").expect("it goes on"), "{said}");
        // Fresh, the cave starts over, nothing of it kept.
        let hero = editor.world.iter().find(|(_, e)| e.name == "Hero");
        let hero = hero.expect("there").0;
        for _ in 0..2 {
            editor.visit_level(&game::bridge::Visit {
                level: "Cave".into(),
                who: hero,
                at: None,
                fresh: true,
            });
            assert_eq!(places(&editor), [50.0], "where it stands in the file");
        }
    }

    #[test]
    fn a_look_a_sheet_has_stands_in_for_its_picture_edited_or_played() {
        let root = sample("farm");
        let mut editor = Editor::headless();
        editor.open_project(&root).expect("it opens");
        assert_eq!(editor.stand_ins(), [], "its own");
        let id = |editor: &Editor, path: &str| {
            let library = editor.library.as_ref().expect("a library");
            let entry = library.at(path).expect(path);
            entry.id.expect("an ID").as_str().to_string()
        };
        let sheet = id(&editor, "art/Farm.csheet");
        let own = id(&editor, "art/farm.png");
        let winter = id(&editor, "art/farm-winter.png");
        assert!(editor.look_names().contains("Winter"));
        editor.look_shown = Some("Winter".to_string());
        assert_eq!(
            editor.stand_ins(),
            [(sheet, winter.clone()), (own, winter)],
            "by the sheet and by its picture"
        );
        // Played, it's the game's to say: the spring has no look.
        editor.play();
        assert_eq!(editor.stand_ins(), []);
    }

    #[test]
    fn the_light_of_the_day_stays_from_level_to_level_and_is_saved() {
        let code = r#"single module Day {
    int n: 0;
    update {
        n +: 1;
        is n == 1? then { World.setLight([0.5, 0.25, 1]); }
        is n == 5? then { World.setLight([1, 1, 1]); }
    }
}
"#;
        let mut editor = two_levels(&with_camera(0.0), &with_camera(5.0), code);
        editor.play();
        assert!(editor.game.is_some(), "{:?}", editor.message);
        let light = |editor: &Editor| editor.game.as_ref().expect("playing").light();
        assert_eq!(light(&editor), [1.0; 3]);
        play_ticks(&mut editor, 1..=4);
        assert_eq!(editor.play.elsewhere(), Some("Cave"));
        assert_eq!(light(&editor), [0.5, 0.25, 1.0]);
        editor.save_game("Dusk", "");
        play_ticks(&mut editor, 5..=6);
        assert_eq!(light(&editor), [1.0; 3]);
        editor.load_game("Dusk");
        assert_eq!(light(&editor), [0.5, 0.25, 1.0]);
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

    fn named(editor: &Editor, name: &str) -> game::world::EntityId {
        let found = editor.world.iter().find(|(_, e)| e.name == name);
        found.map(|(id, _)| id).expect(name)
    }

    /// What was said since it was last asked, in order.
    fn heard(editor: &mut Editor) -> Vec<String> {
        editor.take_printed();
        let heard = editor.console.take_heard();
        heard.into_iter().map(|(_, words)| words).collect()
    }

    #[test]
    fn a_loaded_game_goes_on_as_it_was_saved() {
        use game::code::Component;
        use game::world::Transform;
        let mut level = game::World::default();
        let enemy = level.spawn("Enemy", Transform::at([5.0, 0.0]));
        let arm = level.spawn_child(enemy, "Arm", Transform::at([1.0, 0.0]));
        let bell = level.spawn("Bell", Transform::default());
        let door = level.spawn("Door", Transform::at([0.0, 5.0]));
        for (id, module) in [
            (enemy, "Enemy"),
            (arm, "Arm"),
            (bell, "Bell"),
            (door, "Door"),
        ] {
            level.get_mut(id).expect("made").code = vec![Component::new(module)];
        }
        level.get_mut(enemy).expect("made").look = Some(game::world::Look::new("x"));
        level.get_mut(bell).expect("made").links = vec![game::links::Link {
            from: "Bell".into(),
            event: "Rang".into(),
            to: door,
            module: "Door".into(),
            method: "open".into(),
        }];
        let code = r#"import World, Entity from "game";
module Enemy {
    int hp: 10;
    Entity held: nothing;
    init { entity.position: [9, 9]; }
    update {
        hp -: 1;
        is hp == 7? then {
            entity.position: [20, 0];
            entity.tint: [1, 0, 0];
            held: entity.children()[0];
        }
        is hp == 4? then { print("holds {held == entity.children()[0]}"); }
    }
}
module Arm {
    int n: 0;
    update {
        n +: 1;
        is n == 3? then { entity.position: [50, 50]; }
        is n == 6? then { print("arm {n}"); }
    }
}
module Bell {
    event Rang();
    int n: 0;
    update { n +: 1; is n == 6? then { send Rang(); } }
}
module Door { method open() { print("opened"); } }
end
"#;
        let root = project(&game::level::write(&level), code);
        let mut editor = Editor::headless();
        editor.open_project(&root).expect("it opens");
        editor.console.echo();
        // The enemy and its arm are a copy of a saved entity.
        let enemy = named(&editor, "Enemy");
        editor.save_as_entity_file(enemy);
        editor.play();
        play_ticks(&mut editor, 1..=4);
        editor.save_game("One", "");
        heard(&mut editor);
        editor.load_game("One");
        assert_eq!(heard(&mut editor), ["Loaded the saved game One"]);
        let place = |editor: &Editor, name: &str| {
            let place = editor.world.world_transform(named(editor, name));
            place.expect("there").position
        };
        assert_eq!(
            place(&editor, "Enemy"),
            [20.0, 0.0],
            "not where init puts it"
        );
        assert_eq!(place(&editor, "Arm"), [70.0, 50.0]);
        let enemy = editor.world.get(named(&editor, "Enemy")).expect("there");
        assert_eq!(
            enemy.look.as_ref().expect("a look").tint,
            [1.0, 0.0, 0.0, 1.0]
        );
        play_ticks(&mut editor, 5..=7);
        let mut said = heard(&mut editor);
        said.sort();
        assert_eq!(said, ["arm 6", "holds true", "opened"]);

        // One that couldn't be loaded again isn't said to be saved.
        let door = named(&editor, "Door");
        editor.world.place_mut(door).expect("there").position = [f32::INFINITY, 0.0];
        editor.save_game("One", "");
        assert_eq!(
            heard(&mut editor),
            ["Couldn't save the game as One: Door's position isn't a number that fits"]
        );
        editor.load_game("One");
        assert_eq!(heard(&mut editor), ["Loaded the saved game One"]);
    }

    #[test]
    fn loading_lets_go_of_what_was_going_on() {
        let root = project(
            &game::level::write(&with_camera(0.0)),
            r#"import World, Screens, ScreenFile, Dialogue, Conversation from "game";
single module Menu {
    int n: 0;
    update {
        n +: 1;
        is n == 2? then {
            Screens.show(ScreenFile.Menu);
            Dialogue.start(Conversation.Chat);
            World.hold("Menu");
        }
    }
}
end
"#,
        );
        let mut screen = game::screens::Screen::default();
        screen.elements.push(game::screens::Element::panel("Box"));
        std::fs::write(root.join("Menu.cscreen"), game::screens::write(&screen)).expect("a screen");
        std::fs::write(
            root.join("Chat.cconv"),
            "format = 1\nstart = \"a\"\n[[node]]\nid = \"a\"\nkind = \"line\"\ntext = \"Hi\"\n",
        )
        .expect("a conversation");
        let mut editor = Editor::headless();
        editor.open_project(&root).expect("it opens");
        editor.console.echo();
        editor.play();
        editor.save_game("One", "");
        play_ticks(&mut editor, 1..=3);
        assert!(editor.game.as_ref().expect("playing").is_held());
        editor.load_game("One");
        // The menu's count is back to 0 too, so it opens itself again a tick
        // later.
        play_ticks(&mut editor, 4..=4);
        let game = editor.game.as_ref().expect("playing");
        assert_eq!(game.screen_state().shown.iter().count(), 0);
        assert!(!game.is_held() && game.dialogue().is_none());
    }

    #[test]
    fn a_link_inside_a_saved_entity_works_in_one_game_code_makes() {
        use game::code::Component;
        use game::world::Transform;
        let mut level = game::World::default();
        let chest = level.spawn("Chest", Transform::default());
        let lid = level.spawn_child(chest, "Lid", Transform::default());
        level.get_mut(chest).expect("made").code = vec![Component::new("Chest")];
        level.get_mut(lid).expect("made").code = vec![Component::new("Lid")];
        level.get_mut(chest).expect("made").links = vec![game::links::Link {
            from: "Chest".into(),
            event: "Opened".into(),
            to: lid,
            module: "Lid".into(),
            method: "lift".into(),
        }];
        let root = project(
            &game::level::write(&level),
            r#"import World, EntityFile from "game";
module Chest {
    event Opened();
    int n: 0;
    update { n +: 1; is n == 3? then { send Opened(); } }
}
module Lid { method lift() { print("lifted"); } }
single module Maker {
    int n: 0;
    update { n +: 1; is n == 2? then { World.make(EntityFile.Chest, [3, 3]); } }
}
end
"#,
        );
        let mut editor = Editor::headless();
        editor.open_project(&root).expect("it opens");
        editor.console.echo();
        let chest = named(&editor, "Chest");
        editor.save_as_entity_file(chest);
        editor.play();
        heard(&mut editor);
        play_ticks(&mut editor, 1..=8);
        // The level's own, and the one made.
        assert_eq!(heard(&mut editor), ["lifted", "lifted"]);
    }

    /// How long each of `ticks` took, in milliseconds.
    fn timed(editor: &mut Editor, ticks: std::ops::RangeInclusive<u64>) -> Vec<f64> {
        ticks
            .map(|tick| {
                let start = std::time::Instant::now();
                assert!(editor.run_tick(tick), "{:?}", editor.message);
                start.elapsed().as_secs_f64() * 1000.0
            })
            .collect()
    }

    fn say_ticks(case: &str, mut ms: Vec<f64>) {
        ms.sort_by(f64::total_cmp);
        println!(
            "scale | {case}: {:.2} ms a tick, the longest {:.2} ms",
            ms[ms.len() / 2],
            ms[ms.len() - 1]
        );
    }

    /// The sample farm grown to a farm game's size: 80 by 65 cells, every
    /// one tilled, watered and planted.
    #[test]
    #[ignore = "the scale check, run at a stage's end"]
    fn scale_a_big_farm_after_a_year() {
        use game::tiles::CellValue;
        let root = sample("farm");
        let day = root.join("code/day.cas");
        let text = std::fs::read_to_string(&day).expect("its code");
        std::fs::write(&day, text.replace("float hour: 6;", "float hour: 23.95;")).expect("code");
        let mut editor = Editor::headless();
        editor.open_project(&root).expect("it opens");
        editor.play();
        let named = |editor: &Editor, name: &str| {
            let found = editor.world.iter().find(|(_, e)| e.name == name);
            found.expect(name).0
        };
        for (name, tile) in [("Ground", "WetSoil"), ("Crops", "TurnipLeaves")] {
            let id = named(&editor, name);
            let map = editor.world.get_mut(id).expect("there").tiles.as_mut();
            let map = map.expect("a tile map");
            for cell in (0..80).flat_map(|x| (0..65).map(move |y| (x - 6, y - 8))) {
                map.set(cell, Some(tile));
                if name == "Ground" {
                    map.set_value(cell, "Tilled", Some(CellValue::Yes(true)));
                    map.set_value(cell, "Watered", Some(CellValue::Yes(true)));
                    map.set_value(cell, "Days", Some(CellValue::Number(1.0)));
                    map.set_value(cell, "Crop", Some(CellValue::Words("Turnip".into())));
                }
            }
        }
        say_ticks("the farm by day", timed(&mut editor, 1..=15));
        say_ticks("the farm over a night, saved", timed(&mut editor, 16..=100));
        let time = |what: &str, work: &mut dyn FnMut()| {
            let start = std::time::Instant::now();
            work();
            let ms = start.elapsed().as_secs_f64() * 1000.0;
            println!("scale | {what}: {ms:.2} ms");
        };
        let go = |editor: &mut Editor, level: &str| {
            let who = named(editor, "Farmer");
            editor.visit_level(&game::bridge::Visit {
                level: level.into(),
                who,
                at: None,
                fresh: false,
            });
        };
        time("leaving the farm for the town", &mut || {
            go(&mut editor, "Town")
        });
        time("coming back to it", &mut || go(&mut editor, "Farm"));
        time("saving the year", &mut || editor.save_game("Year", ""));
        let folder = root.join(crate::editor::code_cards::SAVES);
        let file = game::saves::file(&folder, "Year");
        let size = std::fs::metadata(&file).expect("saved").len();
        println!("scale | its size: {} KB", size / 1024);
        time("loading it", &mut || editor.load_game("Year"));
        for n in 0..365 {
            std::fs::copy(&file, game::saves::file(&folder, &format!("Day {n}"))).expect("one");
        }
        time("listing 366 of them", &mut || {
            assert_eq!(game::saves::saved_in(&folder).len(), 366);
        });
    }

    /// A town of 100 by 80 cells with a wall across it, and 40 villagers
    /// all setting off for its far side in one tick.
    #[test]
    #[ignore = "the scale check, run at a stage's end"]
    fn scale_a_town_of_villagers_walking() {
        let mut world = with_camera(0.0);
        let ground = world.spawn("Ground", game::world::Transform::default());
        let mut map = game::tiles::TileMap::new("t", [16, 16]);
        let walls = world.spawn("Walls", game::world::Transform::default());
        let mut built = game::tiles::TileMap::new("t", [16, 16]);
        for (x, y) in (0..100).flat_map(|x| (0..80).map(move |y| (x, y))) {
            map.set((x, y), Some("Grass"));
            // Three walls, each with one gap at its end.
            if x % 25 == 24 && (if x % 50 == 24 { y > 1 } else { y < 78 })
                || (x * 7 + y * 3) % 31 == 0
            {
                built.set((x, y), Some("Rock"));
            }
        }
        world.get_mut(ground).expect("made").tiles = Some(Box::new(map));
        let on = world.get_mut(walls).expect("made");
        on.tiles = Some(Box::new(built));
        let solid = |shape, layers| {
            Some(game::colliders::Collider {
                layers,
                ..game::colliders::Collider::solid(shape)
            })
        };
        on.collider = solid(game::colliders::Shape::Tiles, 3);
        for n in 0..40 {
            let at = [1.5 + (n % 8) as f32 * 2.0, 10.5 + (n / 8) as f32 * 8.0];
            let id = world.spawn("Villager", game::world::Transform::at(at));
            let shape = game::colliders::Shape::Box {
                size: [0.6, 0.4],
                offset: [0.0, 0.2],
            };
            // They pass each other.
            let one = world.get_mut(id).expect("made");
            one.collider = solid(shape, 2);
            one.character = Some(Box::new(game::character::Character {
                top_down: true,
                ..Default::default()
            }));
        }
        let code = "module Villager {\n    int n: 0;\n    update {\n        n +: 1;\n\
             is n == 5? then { entity.walkTo([97.5, 40.5]); }\n    }\n}\nend\n";
        let root = project(&game::level::write(&world), code);
        let mut editor = Editor::headless();
        editor.open_project(&root).expect("it opens");
        editor.console.echo();
        editor.play();
        let ids: Vec<_> = editor
            .world
            .iter()
            .filter(|(_, e)| e.name == "Villager")
            .map(|(id, _)| id)
            .collect();
        for id in &ids {
            editor
                .game
                .as_mut()
                .expect("playing")
                .put_on(*id, "Villager");
        }
        say_ticks(
            "40 villagers setting off across the town",
            timed(&mut editor, 1..=10),
        );
        let walking = |editor: &Editor| {
            let walks = |id: &&game::world::EntityId| {
                editor.world.get(**id).is_some_and(|e| e.walk.is_some())
            };
            ids.iter().filter(walks).count()
        };
        println!("scale | walking: {}", walking(&editor));
        say_ticks("40 villagers walking", timed(&mut editor, 11..=600));
    }
}
