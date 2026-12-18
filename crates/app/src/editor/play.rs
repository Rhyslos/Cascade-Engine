//! Play and stop in the editor. Play keeps a copy of the level, starts
//! the game's clock from nothing and reads the game code; the game then
//! runs in the view, game code changing the level through the bridge each
//! tick (in the test scene, the player walks and jumps). A mistake in game
//! code holds the game and says where it is. Pause holds it, Step runs one
//! tick while it's held, and Stop puts the copy back, so nothing the game
//! did is kept, and the clock goes back to nothing. The level can be
//! changed while the game runs: each change is kept in the review list
//! (`review.rs`), to keep or throw away once stopped. Game code may go to
//! another level (`World.changeLevel`): the game goes on there, code for
//! the whole game kept, and nothing done there is kept.

use super::Editor;
use game::bridge::ScriptError;
use game::world::{EntityId, World};
use render::Camera;

/// The level as it was when Play was pressed, while the game runs.
#[derive(Debug, Default)]
pub(super) struct PlayState {
    before: Option<World>,
    /// The game's code as it was checked when Play was pressed, for the
    /// next level's components.
    checked: Option<crate::code::Checked>,
    /// The level the game has gone to, by name, when game code changed
    /// level: changes made there aren't kept.
    elsewhere: Option<String>,
}

impl PlayState {
    /// The project's screens, as read when Play was pressed, by name, and
    /// the dialogue box (the project's own, if it made one).
    pub(super) fn screens(&self) -> Vec<(String, game::screens::Screen)> {
        game::dialogue_box::with_box(self.checked.as_ref().map_or(&[], |c| c.screens.as_slice()))
    }
}

impl PlayState {
    /// The level as it was when Play was pressed, while the game runs.
    pub(super) fn level_before(&self) -> Option<&World> {
        self.before.as_ref()
    }

    /// Whether the game is running (playing or paused).
    pub(super) fn running(&self) -> bool {
        self.before.is_some()
    }

    /// Starts running: keeps a copy of `world` as it is.
    pub(super) fn start(&mut self, world: &World) {
        self.before = Some(world.clone());
    }

    /// Stops running: the level as it was when it started, if it was
    /// running.
    pub(super) fn stop(&mut self) -> Option<World> {
        self.checked = None;
        self.elsewhere = None;
        self.before.take()
    }

    /// The level the game has gone to, if game code changed level.
    pub(super) fn elsewhere(&self) -> Option<&str> {
        self.elsewhere.as_deref()
    }
}

/// What's said of a change made while the game plays in `level`, another
/// level than the one open: it isn't kept, and where to make it instead.
pub(super) fn not_kept_in(level: &str) -> String {
    format!("Playing in {level}: changes made here aren't kept. Open {level} to change it.")
}

/// What saving says while the game runs.
pub(super) const STOP_FIRST: &str =
    "Stop the game to save: changes made while playing wait in Changes";

/// How many ticks a line trace stays drawn (Show › Line traces).
pub(super) const TRACES_KEPT: u64 = 15;

impl Editor {
    /// Whether the game is running: changes go to the review list.
    pub(super) fn running(&self) -> bool {
        self.play.running()
    }

    /// Starts the game from the level as it is.
    pub(super) fn play(&mut self) {
        if self.running() {
            return;
        }
        // The game plays what the pages show: their changes are saved
        // first, said in the Console.
        let saved = self.save_pages_for_play();
        if !saved.is_empty() {
            self.console.add(
                super::console::Level::Info,
                &format!("Saved {} before playing", saved.join(", ")),
            );
        }
        // The game is seen on its own tab, which comes forward.
        self.front_table = None;
        self.front_code = false;
        self.front_effect = false;
        self.front_clips = false;
        self.front_game = false;
        self.front_skeleton = false;
        self.front_settings = false;
        self.play.start(&self.world);
        // The level's own code runs on an entity of its own while playing;
        // Stop brings the level back as it was, with its code its own.
        self.world.hold_level_code();
        // A tile map's code goes on every entity showing it, as Stop's copy
        // of the level is already kept.
        put_on_tile_map_code(&mut self.world);
        self.review.start(&self.world);
        // The game is seen on its own tab, through its own camera.
        self.game_camera = Camera {
            centre: self.world.looking_at(0).unwrap_or(self.camera.centre),
            zoom: 1.0,
            ..self.camera
        };
        self.game_tab = true;
        self.show_game();
        self.looked_before_play = Some(self.camera.centre);
        self.dragging = None;
        self.painting.tool = None;
        self.clock = game::Clock::new(self.ticks_per_second);
        self.read_game_sounds();
        let effects = self
            .library
            .as_ref()
            .map(super::particles::project_effects)
            .unwrap_or_default();
        self.particles.start(effects);
        self.message = Some(
            "Playing: changes you make now wait in Changes, to keep or throw away".to_string(),
        );
        // The game's code, read and checked again now, as its files may
        // have changed since the last look on the checker's thread.
        let input = self.code_input();
        let checked = crate::code::check(&input);
        for note in &checked.notes {
            self.console.add(super::console::Level::Warning, note);
        }
        if let Some(first) = checked.mistakes.first() {
            let more = match checked.mistakes.len() {
                1 => String::new(),
                n => format!(" (and {} more in Problems)", n - 1),
            };
            let at = if first.file.is_empty() {
                String::new()
            } else {
                format!("{}: ", crate::code::mistake_place(first))
            };
            let error = ScriptError(format!("{at}{}{more}", first.words));
            self.game_code_failed(&error);
            return;
        }
        let clips = self.project_clips();
        let things = self.things(&checked);
        self.play.checked = Some(checked.clone());
        let seed = if self.rules.new_seed_each_play {
            let seed = new_seed();
            self.console.add(
                super::console::Level::Info,
                &format!(
                    "Playing with the random seed {seed}: to play this way again, tick The \
                     same each Play in File › Project settings › Time and give it {seed}"
                ),
            );
            seed
        } else {
            self.rules.seed
        };
        self.world.set_steepest_slope(self.rules.steepest_slope);
        self.keep_drawing();
        match crate::code::ready(
            &checked,
            seed,
            &self.world,
            &input.actions,
            clips,
            &input.tiles,
            things,
        ) {
            Ok(mut bridge) => {
                bridge.set_ticks_per_second(self.ticks_per_second);
                bridge.set_pixels_per_unit(self.pixels.per_unit);
                bridge.set_skeletons(checked.skeletons.clone());
                bridge.set_screens(&game::dialogue_box::with_box(&checked.screens));
                bridge.set_portraits(self.portraits());
                bridge.set_translations(checked.translations.clone());
                bridge.set_conversations(checked.conversations.clone());
                bridge.show_screens(&self.world.screens);
                bridge.start_music(self.world.music.as_ref());
                self.game = Some(bridge);
            }
            Err(error) => self.game_code_failed(&error),
        }
    }

    /// Game code asked to go to the level `name`: its file is read (copies
    /// and tile maps filled in), every module on the level left is
    /// destroyed (code for the whole game stays), and the new level's
    /// entities get their components and links at the next tick. Changes
    /// made there, by the game or by hand, aren't kept; Stop comes back to
    /// the level Play was pressed in, as it was.
    fn go_to_level(&mut self, name: &str) {
        let Some(library) = &self.library else {
            return;
        };
        let Some((_, path)) = super::code_cards::level_files(library)
            .into_iter()
            .find(|(n, _)| n == name)
        else {
            self.console.add(
                super::console::Level::Warning,
                &format!("LevelFile.{name} isn't in the project: the game stays where it is."),
            );
            return;
        };
        let full = library.root().join(&path);
        let mut world = match crate::level_file::read(&full) {
            Ok(world) => world,
            Err(why) => {
                self.console.add(
                    super::console::Level::Warning,
                    &format!("LevelFile.{name} can't be read ({why}): the game stays where it is."),
                );
                return;
            }
        };
        super::tile_files::fill(&mut world, library);
        for why in super::copies::expand(&mut world, library, &mut Vec::new()) {
            self.console.add(super::console::Level::Warning, &why);
        }
        let (Some(bridge), Some(checked)) = (&mut self.game, &self.play.checked) else {
            return;
        };
        if let Err(error) = bridge.leave_level(&self.world) {
            self.game_code_failed(&error);
            return;
        }
        world.hold_level_code();
        crate::code::put_components(bridge, checked, &world);
        bridge.screens_for_new_level(&world.screens);
        bridge.start_music(world.music.as_ref());
        // Its clips start now, not at the game's start.
        let ids: Vec<_> = world.iter().map(|(id, _)| id).collect();
        game::clips::start_clips_now(&mut world, ids, self.clock.time());
        self.world = world;
        self.particles.left_level();
        self.selection.keep_in(&self.world);
        self.play.elsewhere = Some(name.to_string());
        self.message = Some(format!(
            "Playing {name}: changes made here aren't kept; Stop comes back to the level you played from"
        ));
    }

    /// Each speaker's portrait, by name, for the dialogue box.
    fn portraits(&self) -> std::collections::BTreeMap<String, String> {
        self.project
            .iter()
            .flat_map(|p| p.file.speakers.iter())
            .filter(|s| !s.portrait.is_empty())
            .map(|s| (s.name.clone(), s.portrait.clone()))
            .collect()
    }

    /// The file a saved game called `name` is kept in, if there's a project.
    fn save_file(&self, name: &str) -> Option<std::path::PathBuf> {
        let library = self.library.as_ref()?;
        Some(
            library
                .root()
                .join(super::code_cards::SAVES)
                .join(format!("{name}.{}", game::saves::EXTENSION)),
        )
    }

    /// Game code asked to save the game as `name`: the level as it is now
    /// and every module on its entities, written in the project's saves
    /// folder. Said in the Console.
    fn save_game(&mut self, name: &str) {
        let Some(file) = self.save_file(name) else {
            return;
        };
        let Some(bridge) = &self.game else {
            return;
        };
        let (world, order) = game::level::write_numbered(&self.world);
        let modules = match bridge.modules_on(&self.world) {
            Ok(modules) => modules,
            Err(error) => {
                self.game_code_failed(&error);
                return;
            }
        };
        let level = self
            .play
            .elsewhere()
            .map(str::to_string)
            .unwrap_or_else(|| {
                self.path
                    .as_ref()
                    .and_then(|p| p.file_stem())
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default()
            });
        let save = game::saves::GameSave {
            format: game::saves::FORMAT,
            level,
            world,
            modules: modules
                .iter()
                .filter_map(|(id, on)| {
                    Some(game::saves::SavedEntity {
                        entity: order.iter().position(|o| o == id)?,
                        modules: on.iter().map(game::saves::SavedModule::of).collect(),
                    })
                })
                .collect(),
        };
        let written = file
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&file, game::saves::write(&save)));
        let said = match written {
            Ok(()) => format!("Saved the game as {name}"),
            Err(why) => format!("Couldn't save the game as {name}: {why}"),
        };
        self.console.add(super::console::Level::Info, &said);
    }

    /// Game code asked to load the saved game `name`: its level, as it was
    /// saved, takes the place of the one playing, every module on it put
    /// back with its values; code for the whole game stays as it is (it
    /// loads its own with Cas's `Save`). Nothing done there is kept, as
    /// with going to another level.
    fn load_game(&mut self, name: &str) {
        let Some(file) = self.save_file(name) else {
            return;
        };
        let read = crate::files::read_text(&file, game::saves::MAX_BYTES)
            .and_then(|text| game::saves::read(&text).map_err(|e| e.0))
            .and_then(|save| {
                game::level::read_numbered(&save.world)
                    .map(|(world, ids)| (save, world, ids))
                    .map_err(|e| e.to_string())
            });
        let (save, mut world, ids) = match read {
            Ok(read) => read,
            Err(why) => {
                self.console.add(
                    super::console::Level::Warning,
                    &format!("The saved game {name} can't be loaded ({why}): the game goes on."),
                );
                return;
            }
        };
        if let Some(library) = &self.library {
            super::tile_files::fill(&mut world, library);
            for why in super::copies::expand(&mut world, library, &mut Vec::new()) {
                self.console.add(super::console::Level::Warning, &why);
            }
        }
        let modules: Vec<(game::world::EntityId, Vec<game::saves::Snapshot>)> = save
            .modules
            .iter()
            .filter_map(|saved| {
                Some((
                    *ids.get(saved.entity)?,
                    saved
                        .modules
                        .iter()
                        .map(game::saves::SavedModule::snapshot)
                        .collect(),
                ))
            })
            .collect();
        let Some(bridge) = &mut self.game else {
            return;
        };
        if let Err(error) = bridge.load_game(&self.world, &modules) {
            self.game_code_failed(&error);
            return;
        }
        bridge.show_screens(&world.screens);
        bridge.start_music(world.music.as_ref());
        let ids: Vec<_> = world.iter().map(|(id, _)| id).collect();
        game::clips::start_clips_now(&mut world, ids, self.clock.time());
        self.world = world;
        self.particles.left_level();
        self.selection.keep_in(&self.world);
        self.play.elsewhere = Some(save.level.clone());
        self.console.add(
            super::console::Level::Info,
            &format!("Loaded the saved game {name}"),
        );
        self.message = Some(format!(
            "Playing the saved game {name}: changes made here aren't kept; Stop comes back to the level you played from"
        ));
    }

    /// The project's saved entities game code can make, read from their
    /// files: one that can't be read is left out, said in the Console.
    fn things(&mut self, checked: &crate::code::Checked) -> game::bridge::Things {
        let mut things = game::bridge::Things::new();
        let Some(library) = &self.library else {
            return things;
        };
        for (name, id) in super::code_cards::thing_files(library) {
            match super::copies::file_world(library, &id, &mut Vec::new()) {
                Ok((world, top)) => {
                    things.insert(name, crate::code::thing(checked, world, top));
                }
                Err(why) => self.console.add(
                    super::console::Level::Warning,
                    &format!("EntityFile.{name} can't be made while playing: {why}."),
                ),
            }
        }
        things
    }

    /// Holds the running game, or lets it go on.
    pub(super) fn pause(&mut self) {
        if self.running() {
            self.clock.paused = !self.clock.paused;
            self.pause_game_sounds(self.clock.paused);
        }
    }

    /// Runs one tick of the held game.
    pub(super) fn step_once(&mut self) {
        if self.running() && self.clock.paused {
            let ticks = self.clock.step();
            self.run_ticks(ticks);
        }
    }

    /// Stops the game, putting the level back as it was when Play was
    /// pressed.
    pub(super) fn stop(&mut self) {
        let Some(before) = self.play.stop() else {
            return;
        };
        self.world = before;
        self.game = None;
        self.stop_game_sounds();
        self.particles.stop();
        self.traces.clear();
        self.game_tab = false;
        self.front_game = false;
        if let Some(centre) = self.looked_before_play.take() {
            self.camera.centre = centre;
        }
        self.review.stop();
        self.clock = stopped_clock();
        self.devices.release_all();
        self.selection.keep_in(&self.world);
        let waiting = self.review.changes.len();
        self.message = Some(match waiting {
            0 => "Stopped: the level is back as it was".to_string(),
            1 => "Stopped: 1 change made while playing waits in Changes".to_string(),
            n => format!("Stopped: {n} changes made while playing wait in Changes"),
        });
        if waiting > 0 {
            self.bottom_tab = super::BottomTab::Changes;
            if let Some(n) = self.review.picked {
                self.pick_change(n);
            }
        }
    }

    /// Runs `ticks` ticks of the game, the last of them the clock's
    /// latest: game code runs once each, on that tick's input, then the
    /// cameras follow what they follow. What it
    /// changes isn't an undo step, nor a change to review.
    pub(super) fn run_ticks(&mut self, ticks: u32) {
        let last = self.clock.ticks();
        for n in 0..u64::from(ticks) {
            if !self.run_tick(last + 1 + n - u64::from(ticks)) {
                return;
            }
        }
        self.take_printed();
        self.play_game_sounds();
        let noting = self.traces_shown();
        if let Some(bridge) = self.game.as_mut() {
            bridge.note_traces(noting);
            if ticks > 0 {
                // Each trace stays a moment, fading, so one made on a
                // single tick is still seen.
                let now = self.clock.ticks();
                self.traces
                    .retain(|(made, _)| now.saturating_sub(*made) < TRACES_KEPT);
                self.traces
                    .extend(bridge.take_traces().into_iter().map(|t| (now, t)));
            }
        }
        if ticks > 0 {
            let asked = self
                .game
                .as_mut()
                .map(|b| b.take_effects())
                .unwrap_or_default();
            let seconds = ticks as f32 / self.ticks_per_second.max(1) as f32;
            for name in self.particles.step(&self.world, asked, seconds) {
                self.console.add(
                    super::console::Level::Warning,
                    &format!("Effects.play asked for {name}, and the project has no effect by that name: it may have been renamed or removed."),
                );
            }
        }
        // The view follows the game's camera only as the game moves on:
        // paused, or held by a mistake, it's free to pan and zoom, and
        // follows again on the next tick.
        if ticks > 0 && self.game.is_some() {
            self.look_through_game_camera();
        }
    }

    /// Runs tick number `tick` of the game on the input as it is now;
    /// whether the game goes on (game code made no mistake).
    pub(super) fn run_tick(&mut self, tick: u64) -> bool {
        self.devices.set_dead_zone(self.stick_dead_zone());
        let frame = self.devices.sample(&self.actions);
        {
            let Some(bridge) = &mut self.game else {
                return true;
            };
            match bridge.tick(&mut self.world, &frame, tick) {
                Ok(mut changed) => {
                    // Cameras follow what they follow, after game code.
                    let seconds = 1.0 / self.ticks_per_second.max(1) as f32;
                    let per_unit = self.pixels.per_unit.max(1.0);
                    let [w, h] = self.pixels.resolution;
                    let view = [w as f32 / per_unit, h as f32 / per_unit];
                    changed.extend(self.world.follow_cameras(seconds, view, per_unit));
                    // In another level, nothing is kept: there's no
                    // level of the editor's to keep it in.
                    if self.play.elsewhere.is_none() {
                        for id in changed {
                            self.review.game_changed(id, &self.world);
                        }
                        self.review.game_removed(&self.world);
                    }
                    if let Some(level) = self.game.as_mut().and_then(|b| b.take_level_wanted()) {
                        self.go_to_level(&level);
                    }
                    if let Some(name) = self.game.as_mut().and_then(|b| b.take_save_wanted()) {
                        self.save_game(&name);
                    }
                    if let Some(name) = self.game.as_mut().and_then(|b| b.take_load_wanted()) {
                        self.load_game(&name);
                    }
                }
                Err(error) => {
                    self.take_printed();
                    self.game_code_failed(&error);
                    return false;
                }
            }
        }
        true
    }

    /// How far the game's camera has moved since Play was pressed, shakes
    /// and all, for parallax layers: nothing while stopped, or with no
    /// active camera.
    pub(super) fn camera_moved(&self) -> [f32; 2] {
        let Some(before) = self.play.level_before() else {
            return [0.0, 0.0];
        };
        let start = before
            .active_camera()
            .and_then(|c| before.world_transform(c))
            .map(|t| t.position);
        match (start, self.world.looking_at(self.clock.ticks())) {
            (Some(start), Some(now)) => [now[0] - start[0], now[1] - start[1]],
            _ => [0.0, 0.0],
        }
    }

    /// While playing, the view looks where the game does: through the
    /// level's active camera, shakes and all; with none, it's left alone.
    /// Shakes camera `camera` while the game plays, `strength` units for
    /// `seconds`, from the next tick, as game code's `Camera.shake` does.
    pub(super) fn try_shake(&mut self, camera: EntityId, strength: f32, seconds: f32) {
        let Some(game) = &self.game else {
            return;
        };
        let ticks = (seconds.max(0.0) * self.ticks_per_second as f32).round() as u64;
        let from = game.last_tick() + 1;
        let name = self
            .world
            .get(camera)
            .map(|e| e.name.clone())
            .unwrap_or_default();
        self.message = Some(if self.world.shake(Some(camera), strength, ticks, from) {
            format!("Shaking {name}")
        } else {
            format!("{name} can't shake: it isn't a camera")
        });
    }

    pub(super) fn look_through_game_camera(&mut self) {
        if !self.running() {
            return;
        }
        if let Some(at) = self.world.looking_at(self.clock.ticks()) {
            self.game_camera.centre = at;
        }
    }

    /// Brings the Game tab forward, with the mouse and keys.
    pub(super) fn show_game(&mut self) {
        self.front_table = None;
        self.front_code = false;
        self.front_effect = false;
        self.front_clips = false;
        self.front_screen = false;
        self.front_skeleton = false;
        self.front_settings = false;
        self.front_game = true;
    }

    /// Lets go of the mouse and keys (Shift + Esc): the game runs on, and
    /// the level comes forward to edit while it does.
    pub(super) fn let_go_of_game(&mut self) {
        self.front_game = false;
        self.devices.release_all();
        self.message = Some(
            "The game runs on: edit the level while it does, or click the Game tab to play"
                .to_string(),
        );
    }

    /// What game code printed, into the Console.
    ///
    /// Its problems (a module's code stopped by a mistake while running,
    /// the game going on) are errors, said in the status bar too, so a
    /// player that stops moving says why.
    pub(super) fn take_printed(&mut self) {
        let pause_on_mistake = self.debugging().pause_on_mistake;
        let Some(bridge) = &mut self.game else {
            return;
        };
        let mut mistake = false;
        for (said, line) in bridge.take_said() {
            match said {
                game::bridge::Said::Problem => {
                    let words = if pause_on_mistake {
                        format!("Paused on a mistake: {line}")
                    } else {
                        format!("Game code stopped: {line}")
                    };
                    self.console.add(super::console::Level::Error, &words);
                    self.console.last_said = Some(words.clone());
                    self.message = Some(words);
                    mistake = true;
                }
                game::bridge::Said::Warning => {
                    let words = format!("Game code warning: {line}");
                    self.console.add(super::console::Level::Warning, &words);
                }
                game::bridge::Said::Printed => {
                    self.console.add(super::console::Level::Info, &line);
                }
            }
        }
        if mistake && pause_on_mistake && self.running() && !self.clock.paused {
            self.pause();
        }
    }

    /// Game code made a mistake: it stops, the game is held, and the
    /// status bar says what and where.
    fn game_code_failed(&mut self, error: &ScriptError) {
        self.game = None;
        self.clock.paused = true;
        self.pause_game_sounds(true);
        let words = format!("Game code stopped: {error}");
        self.console.add(super::console::Level::Error, &words);
        self.console.last_said = Some(words.clone());
        self.message = Some(words);
    }
}

/// The clock while the game is stopped: held at its start.
pub(super) fn stopped_clock() -> game::Clock {
    let mut clock = game::Clock::default();
    clock.paused = true;
    clock
}

/// Puts each module a tile map's file names on every entity showing it
/// that doesn't have it already, its fields as its code starts them.
pub(super) fn put_on_tile_map_code(world: &mut game::World) {
    let ids: Vec<game::world::EntityId> = world.iter().map(|(id, _)| id).collect();
    for id in ids {
        let Some(entity) = world.get_mut(id) else {
            continue;
        };
        let Some(code) = entity.tiles.as_deref().map(|m| m.code.clone()) else {
            continue;
        };
        for module in code {
            if !entity.code.iter().any(|c| c.module == module) {
                entity.code.push(game::code::Component::new(&module));
            }
        }
    }
}

#[cfg(test)]
#[path = "play_tests.rs"]
mod tests;

/// A seed for a Play that takes a new one each time: from the clock, as
/// small as a person can type back into Random seed to play it again.
fn new_seed() -> u64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    (now % 1_000_000) as u64 + 1
}
