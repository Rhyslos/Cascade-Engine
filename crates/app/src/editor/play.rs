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
use super::doc_tabs::Front;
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
    /// The levels left by `World.visit`, by name, to come back to.
    kept: std::collections::BTreeMap<String, Left>,
}

/// A level left to be come back to, and the game's time when its `away` was
/// right.
#[derive(Debug)]
struct Left {
    level: game::saves::KeptLevel,
    since: f64,
}

impl Left {
    /// The level, with how long it's been left at `now`.
    fn at(&self, now: f64) -> game::saves::KeptLevel {
        let mut level = self.level.clone();
        level.away += (now - self.since).max(0.0);
        level
    }
}

impl PlayState {
    /// Those of the project's screens that are `shown`, by name, as read when
    /// Play was pressed, and of the dialogue box (the project's own, if it
    /// made one).
    pub(super) fn shown_screens(
        &self,
        shown: impl Fn(&str) -> bool,
    ) -> Vec<(String, game::screens::Screen)> {
        let own = self.checked.as_ref().map_or(&[][..], |c| &c.screens);
        let mut found: Vec<_> = own.iter().filter(|(n, _)| shown(n)).cloned().collect();
        let own_box = game::dialogue_box::SCREEN;
        if shown(own_box) && !own.iter().any(|(name, _)| name == own_box) {
            found.push((own_box.to_string(), game::dialogue_box::ready_made()));
        }
        found
    }
}

impl PlayState {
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
        self.kept.clear();
        self.before.take()
    }

    /// Forgets the levels kept to come back to.
    pub(super) fn forget_kept(&mut self) {
        self.kept.clear();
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
        self.start_watching();
        self.stops.ran = 0;
        // What Listen plays counts its time from the editor's start.
        self.placed_sounds.leave(&mut self.sounds);
        self.give_models_now();
        self.world.ready_solids3();
        self.play.start(&self.world);
        let rules = self.level_rules();
        // Nobody looks back at a game on its own, nor changes its level by hand.
        if !self.is_alone() {
            self.keep_seconds();
        }
        self.world.start_level(&rules, 0.0);
        if !self.is_alone() {
            self.review.start(&self.world);
        }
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
        self.clock = self.game_clock();
        self.read_game_sounds();
        let effects = self
            .library
            .as_ref()
            .map(super::particles::project_effects)
            .unwrap_or_default();
        self.particles.start(effects);
        self.show_particles_the_view();
        self.message = Some(
            "Playing: changes you make now wait in Changes, to keep or throw away".to_string(),
        );
        // The game's code as last checked on the checker's thread, where
        // nothing has changed since; otherwise read and checked now.
        let input = self.code_input();
        let checked = match self.alone.as_ref().and_then(|a| a.code.clone()) {
            Some(code) => crate::code::shipped(&input, code),
            None => {
                let revision = self.library.as_ref().map_or(0, |l| l.revision());
                let last = self.code.as_it_is(&input, revision);
                last.unwrap_or_else(|| crate::code::check(&input))
            }
        };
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
        let mut checked = checked;
        checked.names.stops = self.stops.wanted();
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
                bridge.set_resolution(self.pixels.resolution);
                bridge.set_skeletons(checked.skeletons.clone());
                bridge.set_screens(&game::dialogue_box::with_box(&checked.screens));
                bridge.set_portraits(self.portraits());
                bridge.set_moments(self.moments());
                bridge.set_translations(checked.translations.clone());
                bridge.set_conversations(checked.conversations.clone());
                bridge.show_screens(&self.world.screens);
                bridge.start_music(self.world.music.as_ref(), self.game_sound().fade);
                // From the first tick, so what runs as it begins is seen.
                bridge.watch_flows(self.flows_watched());
                self.game = Some(bridge);
                self.give_stops();
            }
            Err(error) => self.game_code_failed(&error),
        }
    }

    /// The game's clock, as the project's settings say.
    fn game_clock(&self) -> game::Clock {
        let most = self
            .project
            .as_ref()
            .map_or(0, |p| p.file.game.most_caught_up);
        game::Clock::new(self.ticks_per_second).catching_up(most)
    }

    /// The project's settings its levels are played with.
    fn level_rules(&self) -> game::starting::Rules {
        game::starting::Rules {
            steepest_slope: self.rules.steepest_slope,
            gravity: self.rules.gravity,
            full_movement: self.rules.full_movement,
            materials: self.materials_now(),
            drawing: self.project_drawing(),
            looks: self.looks_now(),
        }
    }

    /// Game code asked to go to the level `name`: its file is read (copies
    /// and tile maps filled in), every module on the level left is
    /// destroyed (code for the whole game stays), and the new level's
    /// entities get their components and links at the next tick. Changes
    /// made there, by the game or by hand, aren't kept; Stop comes back to
    /// the level Play was pressed in, as it was.
    fn go_to_level(&mut self, name: &str) {
        let Some(mut world) = self.read_level(name) else {
            return;
        };
        let rules = self.level_rules();
        let (Some(bridge), Some(checked)) = (&mut self.game, &self.play.checked) else {
            return;
        };
        self.sounds.leave_level();
        if let Err(error) = bridge.leave_level(&self.world) {
            self.game_code_failed(&error);
            return;
        }
        world.start_level(&rules, self.clock.time());
        crate::code::put_components(bridge, checked, &world, &Default::default());
        self.play.forget_kept();
        self.start_in(world, name);
    }

    /// The game goes on in `world`, the level `name`: its screens and music
    /// start, and what was seen and picked in the last one goes.
    fn start_in(&mut self, world: World, name: &str) {
        let fade = self.game_sound().fade;
        if let Some(bridge) = &mut self.game {
            bridge.screens_for_new_level(&world.screens);
            bridge.start_music(world.music.as_ref(), fade);
        }
        self.placed_sounds.leave(&mut self.sounds);
        self.world = world;
        self.give_models_now();
        self.world.ready_solids3();
        self.forget_models_elsewhere();
        self.particles.left_level();
        self.trails.clear();
        self.soft.clear();
        self.between.clear();
        self.selection.keep_in(&self.world);
        self.play.elsewhere = Some(name.to_string());
        self.message = Some(format!(
            "Playing {name}: changes made here aren't kept; Stop comes back to the level you played from"
        ));
    }

    /// The project's level `name`, read from its file with its copies and
    /// tile maps filled in; or none, said in the Console with why.
    fn read_level(&mut self, name: &str) -> Option<World> {
        let library = self.library.as_ref()?;
        let Some((_, path)) = super::code_cards::level_files(library)
            .into_iter()
            .find(|(n, _)| n == name)
        else {
            self.console.add(
                super::console::Level::Warning,
                &format!("LevelFile.{name} isn't in the project: the game stays where it is."),
            );
            return None;
        };
        let full = library.root().join(&path);
        let mut world = match crate::level_file::read(&full) {
            Ok(world) => world,
            Err(why) => {
                self.console.add(
                    super::console::Level::Warning,
                    &format!("LevelFile.{name} can't be read ({why}): the game stays where it is."),
                );
                return None;
            }
        };
        super::tile_files::fill(&mut world, library);
        for why in super::copies::expand(&mut world, library, &mut Vec::new()) {
            self.console.add(super::console::Level::Warning, &why);
        }
        Some(world)
    }

    /// A level as a saved game keeps it, its tile maps and copies filled in
    /// from the project, with its entities by their numbers.
    fn read_kept(&mut self, text: &str) -> Result<(World, Vec<EntityId>), String> {
        let (mut world, ids) = game::level::read_numbered(text).map_err(|e| e.to_string())?;
        if let Some(library) = &self.library {
            super::tile_files::fill(&mut world, library);
            for why in super::copies::expand(&mut world, library, &mut Vec::new()) {
                self.console.add(super::console::Level::Warning, &why);
            }
        }
        Ok((world, ids))
    }

    /// The level the game is in, as `LevelFile` names it (the file's own
    /// name, for one game code can't name).
    pub(super) fn level_now(&self) -> String {
        if let Some(name) = self.play.elsewhere() {
            return name.to_string();
        }
        let path = self.path.as_deref();
        let named = self.library.as_ref().and_then(|library| {
            super::code_cards::level_files(library)
                .into_iter()
                .find(|(_, at)| Some(library.root().join(at).as_path()) == path)
        });
        let stem = || path.and_then(|p| Some(p.file_stem()?.to_string_lossy().into_owned()));
        named
            .map(|(name, _)| name)
            .or_else(stem)
            .unwrap_or_default()
    }

    /// How long game code has run, in seconds.
    fn played(&self) -> f64 {
        let ticks = self
            .game
            .as_ref()
            .map_or(0, game::bridge::Bridge::last_tick);
        ticks as f64 / f64::from(self.ticks_per_second.max(1))
    }

    /// Game code asked to take an entity to another level: the level it's
    /// in is kept as it is, and the other is come back to as it was left,
    /// or started afresh the first time.
    pub(super) fn visit_level(&mut self, visit: &game::bridge::Visit) {
        let who = visit.who;
        let Some(name) = self.world.get(who).map(|e| e.name.clone()) else {
            return;
        };
        let stays = |editor: &mut Self, why: &str| {
            let said = format!("World.visit couldn't go to {}: {why}", visit.level);
            editor.console.add(super::console::Level::Warning, &said);
        };
        let (now, played) = (self.clock.time(), self.played());
        let (world, order) = match game::level::write_played(&self.world, now) {
            Ok(written) => written,
            Err(why) => return stays(self, &why.0),
        };
        let modules = match &self.game {
            Some(bridge) => bridge.saved_modules(&mut self.world, &order),
            None => return,
        };
        let modules = match modules {
            Ok(modules) => modules,
            Err(error) => return self.game_code_failed(&error),
        };
        let level = self.level_now();
        let left = game::saves::KeptLevel {
            level: level.clone(),
            world,
            away: 0.0,
            camera_start: self.world.camera_start(),
            modules: Vec::new(),
        };
        // The level gone to, as it was left or from its file.
        let known = if visit.fresh {
            None
        } else if level == visit.level {
            Some(left.clone())
        } else {
            self.play.kept.get(&visit.level).map(|left| left.at(played))
        };
        let rules = self.level_rules();
        let (mut world, ids) = match &known {
            Some(kept) => match self.read_kept(&kept.world) {
                Ok((mut world, ids)) => {
                    world.start_saved(&rules, now, kept.camera_start);
                    (world, ids)
                }
                Err(why) => return stays(self, &why),
            },
            None => {
                let Some(mut world) = self.read_level(&visit.level) else {
                    return;
                };
                world.start_level(&rules, now);
                (world, Vec::new())
            }
        };
        let place = visit.at.as_ref().map(|tag| {
            let found = world.tagged(tag).into_iter().next();
            found
                .and_then(|id| world.world_transform(id))
                .map(|t| t.position)
                .ok_or(tag)
        });
        let made = world.arrive(&self.world, who);
        let Some(&here) = made.get(&who) else {
            return;
        };
        match place {
            Some(Ok(at)) => {
                if let Some(place) = world.place_mut(here) {
                    place.position = at;
                }
            }
            Some(Err(tag)) => {
                let said = format!(
                    "World.visit found nothing tagged {tag} in {}, so {name} stands where it would without: tag what it should stand on there.",
                    visit.level
                );
                self.console.add(super::console::Level::Warning, &said);
            }
            None => {}
        }
        // Whoever goes takes their modules along; the rest stay.
        let (theirs, rest): (Vec<_>, Vec<_>) = modules
            .into_iter()
            .partition(|on| order.get(on.entity).is_some_and(|id| made.contains_key(id)));
        let going: Vec<Option<EntityId>> = order.iter().map(|id| made.get(id).copied()).collect();
        let there: Vec<Option<EntityId>> = ids.into_iter().map(Some).collect();
        let known_modules = match &known {
            Some(_) if level == visit.level => rest.as_slice(),
            Some(kept) => kept.modules.as_slice(),
            None => &[],
        };
        let groups = [
            (there.as_slice(), known_modules),
            (going.as_slice(), theirs.as_slice()),
        ];
        let arrived: std::collections::BTreeSet<EntityId> = made.values().copied().collect();
        let (Some(bridge), Some(checked)) = (&mut self.game, &self.play.checked) else {
            return;
        };
        let kept = known.is_some();
        // Started over, this one ends for all but those who go.
        let goers = made.keys().copied().collect();
        let over = (level == visit.level && !kept).then_some(&goers);
        let away = known.as_ref().map(|kept| kept.away);
        self.sounds.leave_level();
        if let Err(error) = bridge.visit(&self.world, &mut world, &groups, &arrived, kept, over) {
            return self.game_code_failed(&error);
        }
        if !kept {
            crate::code::put_components(bridge, checked, &world, &arrived);
        }
        if let Some(away) = away.filter(|_| level != visit.level) {
            bridge.came_back(&visit.level, away);
        }
        self.play.kept.remove(&visit.level);
        if level != visit.level {
            let left = game::saves::KeptLevel {
                modules: rest,
                ..left
            };
            let left = Left {
                level: left,
                since: played,
            };
            self.play.kept.insert(level, left);
        }
        self.start_in(world, &visit.level);
    }

    /// The project's moments, each by its name in game code, its file's ID
    /// and itself. Ones that can't be read are left out (Problems says why).
    fn moments(&self) -> Vec<(String, String, game::moments::Moment)> {
        let Some(library) = &self.library else {
            return Vec::new();
        };
        super::code_cards::moment_files(library)
            .into_iter()
            .filter_map(|(name, key)| {
                let entry = library.get(&crate::library::AssetId::parse(&key)?)?;
                let full = library.full_path(entry);
                let text = crate::files::read_text(&full, game::moments::MAX_BYTES).ok()?;
                Some((name, key, game::moments::read(&text).ok()?))
            })
            .collect()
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
        Some(game::saves::file(&self.saves_folder()?, name))
    }

    /// The folder the game's saves are kept in, if there's a project.
    pub(super) fn saves_folder(&self) -> Option<std::path::PathBuf> {
        if let Some(folder) = self.alone.as_ref().and_then(|a| a.saves.clone()) {
            return Some(folder);
        }
        let library = self.library.as_ref()?;
        Some(library.root().join(super::code_cards::SAVES))
    }

    /// The single modules a saved game keeps.
    fn saved_singles(&self) -> Vec<game::code::Single> {
        let left_out = self.project.as_ref().map(|p| &p.file.saving.left_out);
        let singles = self.play.checked.iter().flat_map(|c| &c.singles);
        singles
            .filter(|s| !left_out.is_some_and(|out| out.contains(&s.name)))
            .cloned()
            .collect()
    }

    /// Game code asked to save the game as `name`: the level as it is now,
    /// every module on its entities and the code for the whole game, written
    /// in the project's saves folder, `about` saying what's in it. Said in
    /// the Console.
    pub(super) fn save_game(&mut self, name: &str, about: &str) {
        let Some(file) = self.save_file(name) else {
            return;
        };
        let couldnt = |why: &str| format!("Couldn't save the game as {name}: {why}");
        let Some(bridge) = &self.game else {
            return;
        };
        let (world, order) = match game::level::write_played(&self.world, self.clock.time()) {
            Ok(written) => written,
            Err(why) => {
                self.console
                    .add(super::console::Level::Error, &couldnt(&why.0));
                return;
            }
        };
        let modules = match bridge.saved_modules(&mut self.world, &order) {
            Ok(modules) => modules,
            Err(error) => {
                self.game_code_failed(&error);
                return;
            }
        };
        let singles = self.saved_singles();
        let singles = bridge.saved_singles(&singles, &mut self.world, &order);
        let level = self.level_now();
        let played = self.played();
        let save = game::saves::GameSave {
            format: game::saves::FORMAT,
            about: about.to_string(),
            level,
            world,
            camera_start: self.world.camera_start(),
            light: bridge.light(),
            look: bridge.look(),
            modules,
            singles,
            kept: self
                .play
                .kept
                .values()
                .map(|left| left.at(played))
                .collect(),
        };
        let kept = game::saves::write(&save)
            .map_err(|why| why.0)
            .and_then(|text| crate::files::write_whole(&file, text).map_err(|why| why.to_string()));
        let (level, said) = match kept {
            Ok(()) => {
                self.save_pictures.want(&file, name);
                (
                    super::console::Level::Info,
                    format!("Saved the game as {name}"),
                )
            }
            Err(why) => (super::console::Level::Error, couldnt(&why)),
        };
        self.console.add(level, &said);
    }

    /// Game code asked to load the saved game `name`: its level, as it was
    /// saved, takes the place of the one playing, every module on it put
    /// back with its values, and the code for the whole game with its own,
    /// but for any left out of saved games. Nothing done there is kept, as
    /// with going to another level.
    pub(super) fn load_game(&mut self, name: &str) {
        let Some(file) = self.save_file(name) else {
            return;
        };
        let read = crate::files::read_text(&file, game::saves::MAX_BYTES)
            .and_then(|text| game::saves::read(&text).map_err(|e| e.0))
            .and_then(|save| {
                let (world, ids) = self.read_kept(&save.world)?;
                Ok((save, world, ids))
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
        let rules = self.level_rules();
        let wanted = self.saved_singles();
        let mut singles = save.singles;
        singles.retain_mut(|saved| {
            let now = wanted.iter().find(|s| s.name == saved.module);
            let fixed = now.map_or(&[][..], |s| &s.fixed);
            saved.fields.retain(|(name, _)| !fixed.contains(name));
            now.is_some()
        });
        let Some(bridge) = &mut self.game else {
            return;
        };
        self.sounds.leave_level();
        bridge.load_singles(&mut world, &ids, &singles);
        if let Err(error) = bridge.load_game(
            &self.world,
            &mut world,
            &ids,
            &save.modules,
            save.light,
            save.look,
        ) {
            self.game_code_failed(&error);
            return;
        }
        world.start_saved(&rules, self.clock.time(), save.camera_start);
        self.start_in(world, &save.level);
        let since = self.played();
        let left = |level: game::saves::KeptLevel| (level.level.clone(), Left { level, since });
        let kept = save.kept.into_iter().map(left);
        self.play.kept = kept.collect();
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
                Ok((mut world, top)) => {
                    world.put_tile_map_code();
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

    /// Holds the running game, or lets it go on, from a stop too.
    pub(super) fn pause(&mut self) {
        if self.stops.now.is_some() {
            self.go_on(game::bridge::Go::Continue);
        } else if self.running() {
            self.back_to_now();
            self.clock.paused = !self.clock.paused;
            self.pause_game_sounds(self.clock.paused);
        }
    }

    /// Notes whether the window is `away`, not in front, and whether the
    /// game waits because of it.
    pub(super) fn keep_away(&mut self, away: bool) -> bool {
        let pauses = self.when_away() == crate::window_settings::Away::Pauses;
        if away != self.is_away && self.running() {
            self.is_away = away;
            if pauses {
                self.pause_game_sounds(away || self.clock.paused);
            }
        }
        away && pauses
    }

    /// Runs one tick of the held game, or one line where its code has
    /// stopped.
    pub(super) fn step_once(&mut self) {
        if self.stops.now.is_some() {
            self.go_on(game::bridge::Go::StepOver);
        } else if self.running() && self.clock.paused {
            self.back_to_now();
            let ticks = self.clock.step();
            self.run_ticks(ticks);
        }
    }

    /// Stops the game, putting the level back as it was when Play was
    /// pressed.
    pub(super) fn stop(&mut self) {
        self.back_to_now();
        let Some(before) = self.play.stop() else {
            return;
        };
        self.forget_the_stop();
        self.save_pictures.forget_wanted();
        self.keep_played_screens();
        self.world = before;
        self.game = None;
        self.stop_game_sounds();
        self.particles.stop();
        self.trails.clear();
        self.soft.clear();
        self.between.clear();
        self.traces.clear();
        self.game_tab = false;
        self.put_behind(Front::Game);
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
        if self.stops.now.is_some() {
            return;
        }
        let last = self.clock.ticks();
        self.run_from(last + 1 - u64::from(ticks), last);
    }

    /// Runs the ticks from number `first` to `last`, if any, and then what
    /// follows them.
    pub(super) fn run_from(&mut self, first: u64, last: u64) {
        for tick in first..=last {
            if tick == last && self.graphics().between_ticks {
                let before = self.world.looking_at(tick.saturating_sub(1));
                let camera = before.unwrap_or(self.game_camera.centre);
                self.between.note(&self.world, &self.found_last, camera);
            }
            if !self.run_tick_due(tick, last) {
                return;
            }
            self.stops.ran += 1;
        }
        let ran = std::mem::take(&mut self.stops.ran);
        self.after_ticks(ran);
    }

    /// What follows `ticks` ticks run: what they printed, played and asked
    /// for, and the view following the game's camera.
    fn after_ticks(&mut self, ticks: u32) {
        self.take_printed();
        self.keep_watching();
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
            for name in self
                .particles
                .step(&mut self.world, self.pixels.per_unit, asked, seconds)
            {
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
        self.run_tick_due(tick, tick)
    }

    /// As [`Editor::run_tick`], `last` being the last tick due now; it
    /// doesn't go on either when its code stops half way.
    fn run_tick_due(&mut self, tick: u64, last: u64) -> bool {
        self.devices.set_dead_zone(self.stick_dead_zone());
        let frame = self.devices.sample(&self.actions);
        let Some(bridge) = &mut self.game else {
            return true;
        };
        if bridge.can_stop() {
            return match self.run_stoppable(tick, last, &frame) {
                Some(end) => self.tick_ended(end),
                None => false,
            };
        }
        let ran = bridge.tick(&mut self.world, &frame, tick);
        self.tick_ran(ran)
    }

    /// Takes a tick that could stop back, at its end; whether the game goes
    /// on.
    pub(super) fn tick_ended(&mut self, end: game::bridge::Finished) -> bool {
        self.world = end.world;
        self.game = Some(*end.bridge);
        if self.stops.waiting_to_tell() {
            self.give_stops();
        }
        self.tick_ran(end.ran)
    }

    /// Does what a tick of game code, which came to `ran`, asked for;
    /// whether the game goes on.
    fn tick_ran(&mut self, ran: Result<Vec<EntityId>, ScriptError>) -> bool {
        let tick = self
            .game
            .as_ref()
            .map_or(0, game::bridge::Bridge::last_tick);
        match ran {
            Ok(mut changed) => {
                self.give_models_now();
                // Cameras follow what they follow, after game code.
                let seconds = 1.0 / self.ticks_per_second.max(1) as f32;
                let per_unit = self.pixels.per_unit.max(1.0);
                let [w, h] = self.pixels.resolution;
                let view = [w as f32 / per_unit, h as f32 / per_unit];
                changed.extend(self.world.follow_cameras(seconds, view, per_unit));
                changed.extend(self.world.follow_round3(seconds));
                if !self.is_alone() {
                    self.note_second(tick);
                }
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
                if let Some(visit) = self.game.as_mut().and_then(|b| b.take_visit_wanted()) {
                    self.visit_level(&visit);
                }
                if let Some(save) = self.game.as_mut().and_then(|b| b.take_save_wanted()) {
                    self.save_game(&save.name, &save.about);
                }
                if let Some(name) = self.game.as_mut().and_then(|b| b.take_load_wanted()) {
                    self.load_game(&name);
                }
            }
            Err(error) => {
                self.take_printed();
                if error.is_quit() {
                    self.game_quit();
                } else {
                    self.game_code_failed(&error);
                }
                return false;
            }
        }
        true
    }

    /// How far the game's camera has moved since Play was pressed, shakes
    /// and all, for parallax layers: nothing while stopped, or with no
    /// active camera.
    pub(super) fn camera_moved(&self) -> [f32; 2] {
        self.world.camera_moved(self.clock.ticks())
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

    /// What the project says of its graphics, or as a new one has them.
    pub(super) fn graphics(&self) -> crate::graphics::Settings {
        self.project
            .as_ref()
            .map(|p| p.file.graphics.clone())
            .unwrap_or_default()
    }

    pub(super) fn look_through_game_camera(&mut self) {
        if !self.running() {
            return;
        }
        if let Some(at) = self.world.looking_at(self.clock.ticks()) {
            self.game_camera.centre = at;
        }
        self.show_particles_the_view();
    }

    /// Tells the particles what the game's camera sees, for effects over
    /// the whole view.
    fn show_particles_the_view(&mut self) {
        let zoom = self.game_camera.zoom.max(f32::EPSILON);
        let size = self
            .pixels
            .resolution
            .map(|v| v as f32 / zoom / self.world.zoom());
        self.particles.seen_by_camera(self.game_camera.centre, size);
    }

    /// Brings the Game tab forward, with the mouse and keys.
    pub(super) fn show_game(&mut self) {
        self.in_front = Front::Game;
    }

    /// Lets go of the mouse and keys (Shift + Esc): the game runs on, and
    /// the level comes forward to edit while it does.
    pub(super) fn let_go_of_game(&mut self) {
        self.put_behind(Front::Game);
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
            let line = match said {
                game::bridge::Said::Printed => line,
                _ => self.flow_words(&line),
            };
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
        self.keep_played_screens();
        self.game = None;
        self.clock.paused = true;
        self.pause_game_sounds(true);
        let words = self.flow_words(&format!("Game code stopped: {error}"));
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
