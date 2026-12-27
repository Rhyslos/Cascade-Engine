//! The level's own sounds as they play: those heard from the middle of the
//! game's view, followed as it moves, and, with Listen, from the middle of
//! the editor's while the level is edited. Only those near enough cost
//! anything but the looking.

use super::Editor;
use super::sounds::Sounds;
use crate::library::Library;
use game::placed_sounds::{Heard, Plays};
use game::world::{EntityId, World};
use sound::game::Started;
use std::collections::HashMap;

/// The most sounds always playing in a level at once: the nearest.
const MOST_ALWAYS: usize = 16;
/// The most things heard sliding at once: the loudest.
const MOST_SLIDING: usize = 6;
/// How long one fades out as it's left behind, in seconds.
const LEFT_BEHIND: f32 = 0.2;
/// How often Listen follows the view, in seconds.
const LISTEN_EVERY: f32 = 0.05;

/// A placed sound that's near enough to be heard.
#[derive(Debug)]
struct Near {
    /// The sound it plays, by its file's key.
    key: String,
    /// What's playing, for one that always does.
    playing: Option<Started>,
    /// How loud that is by itself.
    own: f32,
    /// When it plays next, for one that does now and then.
    next: Option<f64>,
    /// Whether it was heard at the last look.
    heard: bool,
}

/// The level's sounds that are near.
#[derive(Debug, Default)]
pub(super) struct PlacedSounds {
    near: HashMap<EntityId, Near>,
    /// Those of what slides along something.
    sliding: HashMap<EntityId, Near>,
    chance: u32,
}

impl PlacedSounds {
    /// Fades every one out: the level is left, the game stops, or Listen is
    /// turned off.
    pub(super) fn leave(&mut self, sounds: &mut Sounds) {
        for (_, near) in self.near.drain().chain(self.sliding.drain()) {
            if let (Some(id), Some(device)) = (near.playing, sounds.device.as_mut()) {
                device.stop_sound(id, LEFT_BEHIND);
            }
        }
    }

    /// The next chance, 0 up to 1.
    fn chance(&mut self) -> f32 {
        self.chance = self
            .chance
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.chance >> 8) as f32 / (1 << 24) as f32
    }

    /// Plays what's heard of `world`'s sounds from `listener` at `now`, in
    /// seconds of the game: starts, follows and lets go of those always
    /// playing, and plays the others when their time comes.
    pub(super) fn follow(
        &mut self,
        world: &World,
        listener: [f32; 2],
        now: f64,
        sounds: &mut Sounds,
        library: &Library,
    ) {
        let mut heard = world.sounds_heard(listener);
        if heard.is_empty() && self.near.is_empty() {
            return;
        }
        for near in self.near.values_mut() {
            near.heard = false;
        }
        // Loudest first, so past the most it's the faintest that wait.
        heard.sort_by(|a, b| b.volume.total_cmp(&a.volume));
        let mut always = 0;
        for one in heard {
            let Some(sound) = world.get(one.id).and_then(|e| e.sound.as_deref()) else {
                continue;
            };
            let near = self.near.entry(one.id).or_insert_with(|| Near {
                key: sound.sound.clone(),
                playing: None,
                own: 1.0,
                next: None,
                heard: false,
            });
            if near.key != sound.sound {
                if let (Some(id), Some(device)) = (near.playing.take(), sounds.device.as_mut()) {
                    device.stop_sound(id, LEFT_BEHIND);
                }
                near.key.clone_from(&sound.sound);
            }
            match sound.plays {
                Plays::Always => {
                    near.next = None;
                    always += 1;
                    near.heard = always <= MOST_ALWAYS;
                    if near.heard {
                        always_playing(near, &one, now, sounds, library);
                    }
                }
                Plays::NowAndThen([least, most]) => {
                    near.heard = true;
                    let least = least.min(most);
                    let wait = |chance: f32| f64::from(least + (most - least).abs() * chance);
                    match near.next {
                        // Not all at once as the level begins.
                        None => {
                            let chance = self.chance();
                            if let Some(near) = self.near.get_mut(&one.id) {
                                near.next = Some(now + wait(chance) * f64::from(chance));
                            }
                        }
                        Some(next) if now >= next => {
                            let [across, up, after] = std::array::from_fn(|_| self.chance());
                            if let Some(near) = self.near.get_mut(&one.id) {
                                near.next = Some(now + wait(after).max(0.05));
                            }
                            self.play_once(world, &one, [across, up], listener, sounds, library);
                        }
                        Some(_) => {}
                    }
                }
            }
        }
        let device = &mut sounds.device;
        self.near.retain(|_, near| {
            if !near.heard
                && let (Some(id), Some(device)) = (near.playing, device.as_mut())
            {
                device.stop_sound(id, LEFT_BEHIND);
            }
            near.heard
        });
    }

    /// Plays what's heard sliding in `world` from `listener`, as loud as it
    /// goes fast.
    pub(super) fn follow_sliding(
        &mut self,
        world: &World,
        listener: [f32; 2],
        now: f64,
        sounds: &mut Sounds,
        library: &Library,
    ) {
        let mut heard = world.sliding_heard(listener);
        if heard.is_empty() && self.sliding.is_empty() {
            return;
        }
        for near in self.sliding.values_mut() {
            near.heard = false;
        }
        heard.sort_by(|(_, a), (_, b)| b.volume.total_cmp(&a.volume));
        for (key, one) in heard.into_iter().take(MOST_SLIDING) {
            let near = self.sliding.entry(one.id).or_insert_with(|| Near {
                key: key.clone(),
                playing: None,
                own: 1.0,
                next: None,
                heard: true,
            });
            if near.key != key {
                if let (Some(id), Some(device)) = (near.playing.take(), sounds.device.as_mut()) {
                    device.stop_sound(id, LEFT_BEHIND);
                }
                near.key = key;
            }
            near.heard = true;
            always_playing(near, &one, now, sounds, library);
        }
        let device = &mut sounds.device;
        self.sliding.retain(|_, near| {
            if !near.heard
                && let (Some(id), Some(device)) = (near.playing, device.as_mut())
            {
                device.stop_sound(id, LEFT_BEHIND);
            }
            near.heard
        });
    }

    /// Plays a sound that comes now and then, once: somewhere in its zone,
    /// if it has one.
    fn play_once(
        &self,
        world: &World,
        one: &Heard,
        chance: [f32; 2],
        listener: [f32; 2],
        sounds: &mut Sounds,
        library: &Library,
    ) {
        let Some(sound) = world.get(one.id).and_then(|e| e.sound.as_deref()) else {
            return;
        };
        let reach = sound.reach.max(sound.full).max(f32::EPSILON);
        let pan = world.somewhere_in(one.id, chance).map_or(one.pan, |at| {
            ((at[0] - listener[0]) / (reach / 2.0)).clamp(-1.0, 1.0)
        });
        sounds.play_placed(&sound.sound, one.volume, pan, None, library);
    }
}

/// Keeps a sound that's always playing as loud as it's heard, starting it if
/// it isn't: as far through as if it had played since the game began, so
/// coming back to a river never starts it afresh.
fn always_playing(near: &mut Near, one: &Heard, now: f64, sounds: &mut Sounds, library: &Library) {
    if let (Some(id), Some(device)) = (near.playing, sounds.device.as_mut())
        && device.change_sound(id, one.volume * near.own, one.pan)
    {
        return;
    }
    let started = sounds.play_placed(&near.key, one.volume, one.pan, Some(now), library);
    near.playing = started.map(|(id, _)| id);
    near.own = started.map_or(1.0, |(_, own)| own);
}

impl Editor {
    /// Whether the level has a sound placed in it.
    pub(super) fn has_sounds(&self) -> bool {
        !self.world.having(game::kinds::Kind::Sound).is_empty()
    }

    /// Plays the level's sounds as they're heard in the game now.
    pub(super) fn follow_placed_sounds(&mut self) {
        let Some(library) = &self.library else {
            return;
        };
        let listener = self.world.ear().unwrap_or(self.game_camera.centre);
        self.placed_sounds.follow(
            &self.world,
            listener,
            self.clock.time(),
            &mut self.sounds,
            library,
        );
        self.placed_sounds.follow_sliding(
            &self.world,
            listener,
            self.clock.time(),
            &mut self.sounds,
            library,
        );
    }

    /// Plays the level's sounds from the middle of the view while Listen is
    /// on and the game isn't running.
    pub(super) fn listen(&mut self, ui: &eframe::egui::Ui) {
        if self.running() {
            self.listening = false;
            return;
        }
        let level = self.front() == super::doc_tabs::Front::Level;
        let Some(library) = self.library.as_ref().filter(|_| self.listening && level) else {
            if !self.placed_sounds.near.is_empty() {
                self.placed_sounds.leave(&mut self.sounds);
            }
            return;
        };
        self.sounds.follow(library);
        let now = ui.input(|i| i.time);
        // In 3D it's heard from the game's camera.
        let listener = self.world.ear3().unwrap_or(self.camera.centre);
        self.placed_sounds
            .follow(&self.world, listener, now, &mut self.sounds, library);
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs_f32(LISTEN_EVERY));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::sounds::tests::{sounding, until, wav};
    use game::placed_sounds::PlacedSound;
    use game::world::Transform;

    /// An editor whose level has a sound at the middle, as `make` says.
    fn level(
        name: &str,
        make: impl Fn(&mut PlacedSound),
    ) -> (Editor, EntityId, std::path::PathBuf) {
        let (mut editor, inside) = sounding(name, &[("Fire.wav", wav(0.5))]);
        let key = editor.sound_choices()[0].0.clone();
        let id = editor.world.spawn("Fire", Transform::default());
        let mut sound = PlacedSound::new(key);
        make(&mut sound);
        editor.world.get_mut(id).unwrap().sound = Some(Box::new(sound));
        editor.read_game_sounds();
        until(&mut editor, |e| !e.sounds.busy());
        (editor, id, inside)
    }

    fn look(editor: &mut Editor, from: [f32; 2], now: f64) -> usize {
        editor.placed_sounds.follow(
            &editor.world,
            from,
            now,
            &mut editor.sounds,
            editor.library.as_ref().unwrap(),
        );
        editor.sounds.device.as_mut().unwrap().game_sounds_playing()
    }

    #[test]
    fn a_fire_starts_as_its_neared_and_fades_as_its_left_behind() {
        let (mut editor, id, inside) = level("near", |_| {});
        assert_eq!(look(&mut editor, [50.0, 0.0], 0.0), 0);
        assert_eq!(look(&mut editor, [3.0, 0.0], 1.0), 1);
        assert_eq!(
            look(&mut editor, [1.0, 0.0], 2.0),
            1,
            "the same one goes on"
        );
        assert_eq!(look(&mut editor, [50.0, 0.0], 3.0), 0);
        look(&mut editor, [0.0, 0.0], 4.0);
        editor.world.get_mut(id).unwrap().sound.as_mut().unwrap().on = false;
        assert_eq!(look(&mut editor, [0.0, 0.0], 5.0), 0, "turned off");
        let _ = std::fs::remove_dir_all(inside);
    }

    #[test]
    fn one_always_playing_never_makes_the_same_sound_elsewhere_too_soon() {
        let (mut editor, _, inside) = level("apart", |_| {});
        let key = editor.sound_choices()[0].0.clone();
        editor.sounds.hear(
            "Fire.wav",
            Some(&sound::recipe::Recipe {
                recordings: vec![sound::recipe::Recording::new(key.clone())],
                gap: 5.0,
                ..Default::default()
            }),
            editor.library.as_ref().unwrap(),
        );
        assert_eq!(look(&mut editor, [0.0, 0.0], 1.0), 1);
        let library = editor.library.as_ref().unwrap();
        let mut play = || editor.sounds.play_placed(&key, 1.0, 0.0, None, library);
        assert!(play().is_some(), "the fire's start isn't a play of it");
        assert!(play().is_none(), "the play just before is");
        let _ = std::fs::remove_dir_all(inside);
    }

    #[test]
    fn play_starts_afresh_after_listening() {
        let (mut editor, id, inside) = level("listened", |s| s.plays = Plays::NowAndThen([1.0; 2]));
        look(&mut editor, [0.0, 0.0], 5_000.0);
        editor.play();
        assert!(!editor.placed_sounds.near.contains_key(&id));
        editor.stop();
        let _ = std::fs::remove_dir_all(inside);
    }

    #[test]
    fn a_bird_sings_now_and_then_and_never_while_its_far_off() {
        let (mut editor, _, inside) = level("then", |s| s.plays = Plays::NowAndThen([1.0, 2.0]));
        let mut sung = 0;
        for tenth in 0..200 {
            let before = look(&mut editor, [500.0, 0.0], f64::from(tenth) / 10.0);
            assert_eq!(before, 0);
        }
        for tenth in 200..400 {
            sung += look(&mut editor, [0.0, 0.0], f64::from(tenth) / 10.0);
            editor.sounds.device.as_mut().unwrap().stop_game_sounds();
        }
        assert!((8..=21).contains(&sung), "{sung} in 20 seconds");
        let _ = std::fs::remove_dir_all(inside);
    }

    /// 1,000 sounds placed over a wide level, a dozen of them near, and 1,000
    /// walkers taking two steps a second: what sound costs a tick.
    #[test]
    #[ignore = "the scale check, run at a stage's end"]
    fn scale_1000_placed_sounds_and_1000_walkers_a_tick() {
        use crate::scale_tests::{time, within};
        let (mut editor, _, inside) = level("scale", |_| {});
        let key = editor.sound_choices()[0].0.clone();
        for n in 0..1_000 {
            let at = [(n % 50) as f32 * 6.0, (n / 50) as f32 * 6.0];
            let id = editor.world.spawn(&format!("Fire{n}"), Transform::at(at));
            let mut sound = PlacedSound::new(key.clone());
            if n % 2 == 0 {
                sound.plays = Plays::NowAndThen([1.0, 4.0]);
            }
            editor.world.get_mut(id).unwrap().sound = Some(Box::new(sound));
        }
        editor.game_camera.centre = [150.0, 60.0];
        let step = |n: usize| game::bridge::SoundAsk::Play {
            sound: key.clone(),
            volume: 1.0,
            at: Some([(n * 9) as f32, 60.0]),
        };
        let ms = time(301, || {
            let steps = (0..34).map(step).collect();
            editor.sounds.ask(steps, std::time::Instant::now());
            editor.play_game_sounds();
            editor.placed_sounds.near.len()
        });
        within(
            "1,000 placed sounds and 1,000 walkers' steps, a tick",
            ms,
            0.2,
        );
        let _ = std::fs::remove_dir_all(inside);
    }
}
