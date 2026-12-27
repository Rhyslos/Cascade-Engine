//! Moments in game code: the state `Moment` (the project's moments, by
//! name) and the single module `Moments`, whose `play` plays one at a place
//! and `playOn` one on an entity, which it flashes, squashes and pushes. A
//! moment's freeze and slow motion are the game's own ([`super::camera`]);
//! what's seen is worked out each tick while one plays, and nothing is
//! while none does.

use super::camera::Slow;
use super::context::{Context, context, from_number, real};
use super::library::options;
use super::particles::EffectAsk;
use super::sounds::SoundAsk;
use crate::in3d::{Place3, V3, along};
use crate::moments::{Does, Moment, STRONGEST};
use crate::world::EntityId;
use cas::mlua::{self, Lua};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The option standing in when the game has no moments.
const NO_MOMENTS: &str = "NoMomentsYet";
/// The most moments playing at once: past it, the oldest ends.
const MOST_AT_ONCE: usize = 64;

/// The project's moments, and those playing.
#[derive(Debug, Clone, Default)]
pub(super) struct Moments {
    /// Each by its file's key.
    files: BTreeMap<String, Arc<Moment>>,
    /// Their keys, by name.
    named: BTreeMap<String, String>,
    playing: Vec<Playing>,
}

/// A moment playing.
#[derive(Debug, Clone)]
struct Playing {
    moment: Arc<Moment>,
    /// How far into it, in the player's seconds.
    gone: f32,
    at: [f32; 2],
    on: Option<EntityId>,
    /// The way what it's on is pushed, one unit long.
    way: Option<[f32; 2]>,
    /// The same in a 3D level.
    away: Option<V3>,
    strong: f32,
    /// How fast its own slow motion has the game run, and until when.
    slowed: Option<(f32, f32)>,
}

/// How a moment is played.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Play {
    pub(super) at: [f32; 2],
    pub(super) on: Option<EntityId>,
    /// Where what makes it came from: what it's on is pushed away from there.
    pub(super) from: Option<[f32; 2]>,
    /// The way it's pushed in a 3D level, one metre long.
    pub(super) away: Option<V3>,
    pub(super) strong: f32,
}

impl Moments {
    /// The game's moments, each by its name and its file's key.
    pub(super) fn set(&mut self, moments: Vec<(String, String, Moment)>) {
        self.files.clear();
        self.named.clear();
        for (name, key, moment) in moments {
            self.named.entry(name).or_insert_with(|| key.clone());
            self.files.insert(key, Arc::new(moment));
        }
    }

    /// A moment changed while the game runs: its next play is the new one.
    pub(super) fn change(&mut self, key: &str, moment: Moment) {
        if let Some(there) = self.files.get_mut(key) {
            *there = Arc::new(moment);
        }
    }

    /// Those playing end, as the game goes to another level.
    pub(super) fn leave(&mut self) {
        self.playing.clear();
    }
}

impl Context {
    /// Plays the moment `name` (its name, or its file's key).
    pub(super) fn play_moment(&mut self, name: &str, play: Play) {
        let moments = &self.moments_made;
        let key = moments.named.get(name).map_or(name, String::as_str);
        let Some(moment) = moments.files.get(key).cloned() else {
            return;
        };
        let ear = self.world.ear3().or_else(|| self.world.panned());
        let near = ear.map_or(1.0, |[x, y]| {
            moment.near((x - play.at[0]).hypot(y - play.at[1]))
        });
        let strong = (moment.strength * play.strong * near).clamp(0.0, STRONGEST);
        let way = play.from.and_then(|[x, y]| {
            let (x, y) = (play.at[0] - x, play.at[1] - y);
            let far = x.hypot(y);
            (far > f32::EPSILON).then(|| [x / far, y / far])
        });
        if self.moments_made.playing.len() >= MOST_AT_ONCE {
            self.moments_made.playing.remove(0);
        }
        self.moments_made.playing.push(Playing {
            moment,
            gone: 0.0,
            at: play.at,
            on: play.on,
            way,
            away: play.away,
            strong,
            slowed: None,
        });
    }

    /// Plays every moment going on by a tick: before game code's tick, so
    /// one it asks for is felt from the next.
    pub(super) fn feel_moments(&mut self) {
        self.world.forget_felt();
        self.rumbles.of_moments = 0.0;
        if self.moments_made.playing.is_empty() {
            self.laid.of_moments = [None; 2];
            return;
        }
        let delta = self.delta() as f32;
        let mut playing = std::mem::take(&mut self.moments_made.playing);
        let mut over = [None; 2];
        playing.retain_mut(|one| {
            let from = one.gone;
            // A tick takes longer of the player's time in slow motion, as
            // far as that lasts.
            one.gone += match one.slowed {
                Some((speed, until)) if from < until => {
                    let speed = speed.max(0.01);
                    let slow = (delta / speed).min(until - from);
                    slow + (delta - slow * speed).max(0.0)
                }
                _ => delta,
            };
            let mut started: Vec<_> = one
                .moment
                .clone()
                .starting(from, one.gone)
                .into_iter()
                .cloned()
                .collect();
            let mut next = 0;
            while next < started.len() {
                let part = started[next].clone();
                next += 1;
                match part.does {
                    // No tick runs in a freeze: its time is passed over, and
                    // what starts in it starts as it ends.
                    Does::Freeze => {
                        // Stronger, it holds longer, and the rest waits for
                        // it to end.
                        let lasts = part.lasts * one.strong;
                        if lasts > 0.0 {
                            self.laid.freeze(f64::from(lasts));
                            let was = one.gone;
                            one.gone += lasts.min(part.lasts);
                            started.extend(one.moment.starting(was, one.gone).into_iter().cloned());
                        }
                    }
                    // Out of reach, it isn't felt; at its edge, less.
                    Does::Slow { .. } if one.strong <= 0.0 => {}
                    Does::Slow { speed } => {
                        let speed = 1.0 + (speed - 1.0) * one.strong.min(1.0);
                        self.laid.slow = Some(Slow::new(speed, part.lasts));
                        one.slowed = Some((speed, part.at + part.lasts));
                    }
                    // Effects are flat.
                    Does::Effect { .. } if self.world.ear3().is_some() => {}
                    Does::Effect { effect } => self.effects.push(EffectAsk { effect, at: one.at }),
                    Does::Sound { sound, volume } => self.sounds.push(SoundAsk::Play {
                        sound,
                        volume,
                        at: Some(one.at),
                    }),
                    _ => {}
                }
            }
            // On its first tick nothing was pushed yet, however short.
            let before = if from > 0.0 {
                one.moment.feel(from, one.strong).pushed
            } else {
                0.0
            };
            let mut feel = one.moment.feel(one.gone, one.strong);
            if !self.settings.shaking {
                feel.shake = 0.0;
            }
            if !self.settings.flashes {
                feel.flash = None;
            }
            self.rumbles.of_moments += feel.rumble;
            self.world.feel(one.at, one.on, &feel);
            over[0] = feel.flash.or(over[0]);
            over[1] = feel.fade.or(over[1]);
            let by = feel.pushed - before;
            if let (Some(id), Some(away)) = (one.on, one.away)
                && by > 0.0
                && let Some(place) = self.world.place3(id)
            {
                let at = along(place.at, away, by);
                self.world.put3(id, &Place3 { at, ..place });
                self.changed.insert(id);
            }
            if let (Some(id), Some([x, y])) = (one.on, one.way)
                && by > 0.0
            {
                self.world.move_by(id, [x * by, y * by], self.per_unit);
                self.changed.insert(id);
            }
            one.gone < one.moment.length()
        });
        self.laid.of_moments = over;
        self.moments_made.playing = playing;
    }
}

/// Its state and module in game code's library: `moments` are the
/// project's moments' names.
pub(super) fn library(moments: &[String]) -> String {
    format!(
        "-- The game's moments, as named in the Library.
export state Moment = [{}];

-- Moments: a shake, a flash, a freeze, sparks and a sound, made together on their page.
export single module Moments {{
    -- Plays a moment at a place in the world. Strength 2 is twice as strong.
    method play(Moment moment, Vector2 at, float strength: 1) {{ }}
    -- Plays a moment on an entity: it's what flashes and is squashed, and it's pushed
    -- away from the place the hit came from, if there's one.
    method playOn(Moment moment, Entity who, Vector2 from: nothing, float strength: 1) {{ }}
}}
",
        options(moments, NO_MOMENTS)
    )
}

/// Its side of game code's library in Luau.
pub(super) const LUAU: &str = r#"
local V, E = ...
local named = E.named
local MOMENTS = "moments, like `Moment.SwordHit`"

return {
	hosted = {
		Moments = {
			play = function(_, moment, at, strength)
				local tool = "Moments.play( … )"
				if at == nil then
					V.stop(tool .. " was given nothing for where: give it a place, like `entity.position`.")
				end
				engine.play_moment(named(moment, tool, MOMENTS), at.x, at.y, strength or 1)
			end,
			playOn = function(_, moment, who, from, strength)
				local tool = "Moments.playOn( … )"
				if who == nil then
					V.stop(tool .. " was given nothing for who: give it an entity, like `Moments.playOn(Moment.SwordHit, entity)`.")
				end
				local x, y = nil, nil
				if from ~= nil then
					x, y = from.x, from.y
				end
				engine.play_moment_on(named(moment, tool, MOMENTS), E.ids[who], x, y, strength or 1)
			end,
		},
	},
}
"#;

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(lua, engine, "play_moment", |lua,
                                       (moment, x, y, strong): (
        String,
        f64,
        f64,
        f64
    )| {
        let [x, y, strong] = real("Moments.play", [x, y, strong])?.map(|v| v as f32);
        let play = Play {
            at: [x, y],
            strong,
            ..Play::default()
        };
        context(lua, |c| c.play_moment(&moment, play))
    });
    call!(lua, engine, "play_moment_on", |lua,
                                          (
        moment,
        who,
        x,
        y,
        strong,
    ): (
        String,
        f64,
        Option<f64>,
        Option<f64>,
        f64
    )| {
        let from = match x.zip(y) {
            Some((x, y)) => Some(real("Moments.playOn", [x, y])?.map(|v| v as f32)),
            None => None,
        };
        let [strong] = real("Moments.playOn", [strong])?.map(|v| v as f32);
        context(lua, |c| {
            let Some(id) = from_number(&c.world, who) else {
                return;
            };
            let Some(placed) = c.world.world_transform(id) else {
                return;
            };
            let play = Play {
                at: placed.position,
                on: Some(id),
                from,
                away: None,
                strong,
            };
            c.play_moment(&moment, play);
        })
    });
    Ok(())
}
