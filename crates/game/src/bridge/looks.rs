//! Looks and the clips they play: a look's tint and piece, and the clip
//! its look plays, the clips' look it's shown in and the way it faces,
//! read and set, and the frame events heard this tick (sent to game code
//! as `entity.Frame`). In game code, `entity.animation`, `look` and `facing`,
//! `tint`, `flash`, `piece`, `palette` and `visible`, the event `Frame`, and the
//! game's clips', looks' and frame events' names as the states `Animation`,
//! `Look` and `FrameEvent`, with the ways to face as `Facing` and the
//! pieces of the game's pictures as `Piece`.

use super::context::{
    Carried, Context, Told, change_entity, context, from_number, on_entity, real, wide,
};
use super::library::options;
use super::sounds::SoundAsk;
use crate::clips::{Clips, Facing, Ways};
use crate::moves3::Came3;
use crate::world::EntityId;
use cas::mlua::{self, Lua};
use std::collections::BTreeSet;

/// The game's own names from its clips files, each sorted and named once:
/// its clips', looks' and frame events'.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ClipNames {
    /// Every clip's name.
    pub clips: Vec<String>,
    /// Every clips file's looks' names.
    pub looks: Vec<String>,
    /// Every frame event's name.
    pub events: Vec<String>,
    /// Every hitbox's name.
    pub hitboxes: Vec<String>,
}

impl ClipNames {
    /// These and those of a 3D game's models, each once.
    pub fn with(mut self, models: &Self) -> Self {
        let all = [
            (&mut self.clips, &models.clips),
            (&mut self.looks, &models.looks),
            (&mut self.events, &models.events),
            (&mut self.hitboxes, &models.hitboxes),
        ];
        for (own, more) in all {
            own.extend(more.iter().cloned());
            own.sort();
            own.dedup();
        }
        self
    }

    /// The names in `files`.
    pub fn of<'a>(files: impl IntoIterator<Item = &'a Clips>) -> Self {
        let mut clips = BTreeSet::new();
        let mut looks = BTreeSet::new();
        let mut events = BTreeSet::new();
        let mut hitboxes = BTreeSet::new();
        for file in files {
            for clip in &file.clips {
                clips.insert(clip.name.clone());
                events.extend(clip.events.iter().map(|e| e.name.clone()));
                hitboxes.extend(clip.hitboxes.iter().map(|h| h.name.clone()));
            }
            looks.extend(file.looks.iter().map(|l| l.name.clone()));
        }
        Self {
            clips: clips.into_iter().collect(),
            looks: looks.into_iter().collect(),
            events: events.into_iter().collect(),
            hitboxes: hitboxes.into_iter().collect(),
        }
    }
}

/// The facings, as `Facing`'s options name them.
fn facing_word(facing: Facing) -> String {
    format!("{facing:?}")
}

/// The facing `word` names, if it's one.
fn facing_named(word: &str) -> Option<Facing> {
    Facing::of(Ways::Eight)
        .iter()
        .copied()
        .find(|f| facing_word(*f) == word)
}

/// The clips entity `e`'s look plays, if any.
fn playing(e: &crate::world::Entity) -> Option<&crate::clips::Playing> {
    e.look.as_ref()?.clips.as_ref()
}

/// The clips entity `e`'s look plays, to change, if any.
fn playing_mut(e: &mut crate::world::Entity) -> Option<&mut crate::clips::Playing> {
    e.look.as_mut()?.clips.as_mut()
}

/// Options standing in for the game's clips, looks and frame events when
/// it has none Cas can use.
const NO_CLIPS: &str = "NoAnimationsYet";
const NO_LOOKS: &str = "NoLooksYet";
const NO_EVENTS: &str = "NoFrameEventsYet";
const NO_HITBOXES: &str = "NoHitboxesYet";
const NO_PIECES: &str = "NoPiecesYet";
const NO_PALETTES: &str = "NoPalettesYet";
const NO_CLIPS_FILES: &str = "NoAnimationsFilesYet";

/// Its states of the pieces the game's pictures are cut into, by name, each
/// once whatever picture it's in, of the game's clips files, by name, and
/// of its palettes.
pub(super) fn pieces_library(
    pieces: &[String],
    clips_files: &[(String, String)],
    palettes: &[String],
) -> String {
    let files: Vec<String> = clips_files.iter().map(|(name, _)| name.clone()).collect();
    format!(
        "-- The pieces the game's pictures are cut into, by name.
export state Piece = [{}];
-- The game's animations files, by name.
export state AnimationsFile = [{}];
-- The game's palettes, as named in Project settings › Palettes.
export state Palette = [{}];
",
        options(pieces, NO_PIECES),
        options(&files, NO_CLIPS_FILES),
        options(palettes, NO_PALETTES)
    )
}

/// The state of the game's clips, as game code's library has it.
pub(super) fn clip_state(clips: &ClipNames) -> String {
    format!("state Animation = [{}];\n", options(&clips.clips, NO_CLIPS))
}

/// Its states in game code's library: the game's clips, their looks (and
/// the `sheets`') and their frame events, as named in its clips files, and the ways a clip
/// can face.
pub(super) fn library(clips: &ClipNames, sheets: &[String]) -> String {
    let looks: BTreeSet<&String> = clips.looks.iter().chain(sheets).collect();
    let looks: Vec<String> = looks.into_iter().cloned().collect();
    let facings: Vec<String> = Facing::of(Ways::Eight)
        .iter()
        .map(|f| facing_word(*f))
        .collect();
    format!(
        "-- The game's animations, as named in its animations files.
export {}-- The looks the game's animations and sprite sheets have.
export state Look = [{}];
-- What the game's animations' frame events are called.
export state FrameEvent = [{}];
-- What the game's animations' hitboxes are called.
export state Hitbox = [{}];
-- The ways an animation can face.
export state Facing = [{}];
",
        clip_state(clips),
        options(&looks, NO_LOOKS),
        options(&clips.events, NO_EVENTS),
        options(&clips.hitboxes, NO_HITBOXES),
        facings.join(", "),
    )
}

/// Its fields in game code's `Entity`.
pub(super) const ENTITY_FIELDS: &str = "        -- The animation its look plays. Setting the one playing carries on, so it can be set every tick.
        Animation animation: nothing;
        -- The animations file its look plays: setting another swaps every animation at once.
        AnimationsFile animations: nothing;
        -- The animations' look it's shown in, or nothing for their own picture.
        Look look: nothing;
        -- The way it faces, for animations made to face several ways.
        Facing facing: Facing.Right;
        -- A colour its picture is multiplied by: it colours or darkens.
        Colour tint: [1, 1, 1];
        -- A colour laid over its picture, by its see-through: [1, 1, 1, 0.8] is a hit's white flash.
        Colour flash: [1, 1, 1, 0];
        -- How far its picture is stretched, across and up, from the middle of its feet.
        Vector2 stretch: [1, 1];
        -- The piece of its picture it shows, or nothing for the whole picture.
        Piece piece: nothing;
        -- The palette its picture is shown in, or nothing for its own colours.
        Palette palette: nothing;
        -- Whether it and its children are drawn. Hidden, they still move and block.
        bool visible: true;
";

/// Its events in game code's `Entity`, sent by the engine: `Frame`, as a
/// frame with a frame event comes to show, and `AnimationEnded`, as a clip
/// played once comes to its end.
pub(super) const ENTITY_EVENTS: &str = "    -- Sent as a frame with a frame event comes to show.
    event Frame(FrameEvent frameEvent);
    -- Sent as an animation played once comes to its end.
    event AnimationEnded(Animation animation);
    -- Sent as one of its hitboxes strikes something.
    event Struck(Entity what, Hitbox with);
    -- Sent as another entity's hitbox strikes it.
    event StruckBy(Entity attacker, Hitbox with);
";

/// Its side of game code's library in Luau: the clip, look and facing as
/// the library's states' options. Its `Frame` events are sent by the core
/// (`host.rs`, `tell`).
pub(super) const LUAU: &str = r#"
local V, E = ...
local option = E.option

return {
	get = {
		animation = function(id)
			return option("Animation", engine.clip(id))
		end,
		look = function(id)
			return option("Look", engine.clip_look(id))
		end,
		animations = function(id)
			return option("AnimationsFile", engine.clips_file(id))
		end,
		facing = function(id)
			return option("Facing", engine.facing(id))
		end,
		tint = function(id)
			local r, g, b, a = engine.tint(id)
			return if r == nil then nil else V.colour(r, g, b, a)
		end,
		flash = function(id)
			local r, g, b, a = engine.flash(id)
			return if r == nil then nil else V.colour(r, g, b, a)
		end,
		piece = function(id)
			return option("Piece", engine.piece(id))
		end,
		palette = function(id)
			return option("Palette", engine.palette(id))
		end,
		stretch = function(id)
			local x, y = engine.stretch(id)
			return if x == nil then nil else E.v2(x, y)
		end,
		visible = function(id)
			local hidden = engine.hidden(id)
			return if hidden == nil then nil else not hidden
		end,
	},
	set = {
		animation = function(id, value)
			-- `nothing` changes nothing: the clip playing carries on.
			if value ~= nil then
				engine.set_clip(id, V.option_path(value))
			end
		end,
		animations = function(id, value)
			if value == nil then
				V.stop("entity.animations was given nothing: give it one of the game's animations files, like `AnimationsFile.Medic`.")
			end
			local problem = engine.set_clips_file(id, V.option_path(value))
			if problem ~= nil then
				V.stop(problem)
			end
		end,
		look = function(id, value)
			-- `nothing` is the clips' own picture.
			engine.set_clip_look(id, if value == nil then nil else V.option_path(value))
		end,
		facing = function(id, value)
			if value ~= nil then
				engine.set_facing(id, V.option_path(value))
			end
		end,
		-- `nothing` is untinted, and no flash.
		tint = function(id, value)
			if value == nil then
				engine.set_tint(id, 1, 1, 1, 1)
			else
				engine.set_tint(id, value.r, value.g, value.b, value.a)
			end
		end,
		flash = function(id, value)
			if value == nil then
				engine.set_flash(id, 0, 0, 0, 0)
			else
				engine.set_flash(id, value.r, value.g, value.b, value.a)
			end
		end,
		-- `nothing` is as made, unstretched.
		stretch = function(id, value)
			local problem = if value == nil
				then engine.set_stretch(id, 1, 1)
				else engine.set_stretch(id, value.x, value.y)
			if problem ~= nil then
				V.stop(problem)
			end
		end,
		-- `nothing` is the whole picture.
		piece = function(id, value)
			engine.set_piece(id, if value == nil then nil else V.option_path(value))
		end,
		-- `nothing` is the picture's own colours.
		palette = function(id, value)
			engine.set_palette(id, if value == nil then nil else V.option_path(value))
		end,
		visible = function(id, value)
			engine.set_hidden(id, value == false)
		end,
	},
}
"#;

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    // Looks.
    call!(lua, engine, "tint", |lua, id: f64| {
        let tint = on_entity(lua, id, |e| e.look.as_ref().map(|l| l.tint))?.flatten();
        Ok(match tint {
            Some([r, g, b, a]) => (Some(wide(r)), Some(wide(g)), Some(wide(b)), Some(wide(a))),
            None => (None, None, None, None),
        })
    });
    call!(lua, engine, "set_tint", |lua,
                                    (id, r, g, b, a): (
        f64,
        f64,
        f64,
        f64,
        Option<f64>
    )| {
        let [r, g, b, a] = real("set_tint", [r, g, b, a.unwrap_or(1.0)])?;
        change_entity(lua, id, |e| {
            if let Some(look) = &mut e.look {
                look.tint = [r, g, b, a].map(|n| (n as f32).clamp(0.0, 1.0));
            }
        })
    });
    call!(lua, engine, "stretch", |lua, id: f64| {
        let stretch = on_entity(lua, id, |e| e.look.as_ref().map(|l| l.stretch))?.flatten();
        Ok(match stretch {
            Some([x, y]) => (Some(wide(x)), Some(wide(y))),
            None => (None, None),
        })
    });
    call!(
        lua,
        engine,
        "set_stretch",
        |lua, (id, x, y): (f64, f64, f64)| {
            let most = f64::from(crate::world::MOST_STRETCH);
            if ![x, y]
                .iter()
                .all(|v| v.is_finite() && (0.0..=most).contains(v))
            {
                return Ok(Some(format!(
                    "entity.stretch takes how far it's stretched across and up, 0 to {most}, and was given [{x}, {y}]."
                )));
            }
            change_entity(lua, id, |e| {
                if let Some(look) = &mut e.look {
                    look.stretch = [x as f32, y as f32];
                }
            })?;
            Ok(None)
        }
    );
    call!(lua, engine, "flash", |lua, id: f64| {
        let flash = on_entity(lua, id, |e| e.look.as_ref().map(|l| l.flash))?.flatten();
        Ok(match flash {
            Some([r, g, b, a]) => (Some(wide(r)), Some(wide(g)), Some(wide(b)), Some(wide(a))),
            None => (None, None, None, None),
        })
    });
    call!(lua, engine, "set_flash", |lua,
                                     (id, r, g, b, a): (
        f64,
        f64,
        f64,
        f64,
        f64
    )| {
        let [r, g, b, a] = real("set_flash", [r, g, b, a])?;
        change_entity(lua, id, |e| {
            if let Some(look) = &mut e.look {
                look.flash = [r, g, b, a].map(|n| (n as f32).clamp(0.0, 1.0));
            }
        })
    });
    call!(lua, engine, "hidden", |lua, id: f64| {
        on_entity(lua, id, |e| e.hidden)
    });
    call!(
        lua,
        engine,
        "set_hidden",
        |lua, (id, hidden): (f64, bool)| { change_entity(lua, id, |e| e.hidden = hidden) }
    );
    call!(lua, engine, "piece", |lua, id: f64| {
        Ok(on_entity(lua, id, |e| e.look.as_ref().and_then(|l| l.piece.clone()))?.flatten())
    });
    call!(lua, engine, "set_piece", |lua,
                                     (id, piece): (
        f64,
        Option<String>
    )| {
        change_entity(lua, id, |e| {
            if let Some(look) = &mut e.look {
                // A piece chosen in code takes the place of a cut made in
                // the editor's Atlas, as choosing one there does.
                look.piece = piece;
                look.cut = None;
            }
        })
    });
    call!(lua, engine, "palette", |lua, id: f64| {
        let palette =
            |e: &crate::world::Entity| Some(e.look.as_ref()?.palette.as_deref()?.to_string());
        Ok(on_entity(lua, id, palette)?.flatten())
    });
    call!(lua, engine, "set_palette", |lua,
                                       (id, palette): (
        f64,
        Option<String>
    )| {
        change_entity(lua, id, |e| {
            if let Some(look) = &mut e.look {
                look.palette = palette.map(String::into_boxed_str);
            }
        })
    });

    // Clips a look plays. A clip, look or facing that isn't a name of
    // the look's clips file shows the placeholder, as a missing one does.
    call!(lua, engine, "clip", |lua, id: f64| {
        Ok(on_entity(lua, id, |e| playing(e).map(|p| p.clip.clone()))?.flatten())
    });
    call!(lua, engine, "set_clip", |lua, (id, clip): (f64, String)| {
        let now = context(lua, |c| c.time())?;
        change_entity(lua, id, |e| {
            // The clip playing carries on; another starts from its first frame.
            if let Some(p) = playing_mut(e)
                && p.clip != clip
            {
                p.clip = clip;
                p.started = now;
            }
        })
    });
    // A look's clips file, by the name game code's `AnimationsFile` has.
    call!(lua, engine, "clips_file", |lua, id: f64| {
        context(lua, |c| {
            let key = playing(c.world.get(from_number(&c.world, id)?)?)?
                .file
                .clone();
            c.clips_files
                .iter()
                .find(|(_, k)| **k == key)
                .map(|(name, _)| name.clone())
        })
    });
    // Another clips file for a look playing clips: its clip, look and way
    // carry on, as the new file has them. Why it can't, in plain words.
    call!(lua, engine, "set_clips_file", |lua,
                                          (id, name): (
        f64,
        String
    )| {
        context(lua, |c| {
            let id = from_number(&c.world, id)?;
            let key = c.clips_files.get(&name)?.clone();
            let entity = c.world.get_mut(id)?;
            let who = entity.name.clone();
            let Some(playing) = playing_mut(entity) else {
                return Some(format!(
                    "entity.animations is for an entity whose look plays animations, and {who}'s doesn't: choose its animations in Properties, under Look, and code can change them from there."
                ));
            };
            if playing.file != key {
                playing.file = key;
                c.changed.insert(id);
            }
            None
        })
    });
    call!(lua, engine, "clip_look", |lua, id: f64| {
        Ok(on_entity(lua, id, |e| playing(e).and_then(|p| p.look.clone()))?.flatten())
    });
    call!(lua, engine, "set_clip_look", |lua,
                                         (id, look): (
        f64,
        Option<String>
    )| {
        change_entity(lua, id, |e| {
            if let Some(p) = playing_mut(e) {
                p.look = look;
            }
        })
    });
    call!(lua, engine, "facing", |lua, id: f64| {
        Ok(on_entity(lua, id, |e| playing(e).map(|p| facing_word(p.facing)))?.flatten())
    });
    call!(
        lua,
        engine,
        "set_facing",
        |lua, (id, facing): (f64, String)| {
            let Some(facing) = facing_named(&facing) else {
                return Err(mlua::Error::runtime(format!(
                    "set_facing was given {facing}, which isn't a way to face"
                )));
            };
            change_entity(lua, id, |e| {
                if let Some(p) = playing_mut(e) {
                    p.facing = facing;
                }
            })
        }
    );
    Ok(())
}

/// A hitbox's swing: the entity, the hitbox's name, the clip, when it
/// started (as bits) and which time round a looping clip is on.
pub(super) type Swing = (crate::world::EntityId, String, String, u64, u64);

impl Context {
    /// Finds the engine's events from clips this tick: for each look
    /// playing a clip, the frame events of the frames it came to show after
    /// the last tick, up to this one (its first frame's too, if it started
    /// at or after the last tick), each a `Frame`, then `AnimationEnded` if a
    /// clip played once came to its end.
    pub(super) fn hear(&mut self) {
        self.told.clear();
        let mut felt = Vec::new();
        // Both worked out the same way, so a frame is never heard twice.
        let now = self.time();
        let before = self.tick.saturating_sub(1) as f64 * self.delta();
        for id in self.world.having(crate::kinds::Kind::Clips) {
            let Some(entity) = self.world.get(id) else {
                continue;
            };
            let Some(playing) = entity.look.as_ref().and_then(|l| l.clips.as_ref()) else {
                continue;
            };
            let Some(clip) = self
                .clips
                .get(&playing.file)
                .and_then(|c| c.clip(&playing.clip))
            else {
                continue;
            };
            let quiet = clip.events.is_empty() && clip.sounds.is_empty() && clip.moments.is_empty();
            if quiet && clip.looping {
                continue; // nothing to hear, ever
            }
            let count = clip.frames(playing.facing).len();
            let after = (playing.started < before).then_some(before - playing.started);
            let upto = now - playing.started;
            let frames = if quiet {
                Vec::new()
            } else {
                clip.frames_between(after, upto, count)
            };
            if !frames.is_empty() && !clip.sounds.is_empty() {
                let at = self.world.world_transform(id).map(|t| t.position);
                for sound in clip
                    .sounds
                    .iter()
                    .filter(|s| frames.iter().any(|f| f + 1 == s.frame as usize))
                {
                    self.sounds.push(SoundAsk::Play {
                        sound: sound.sound.clone(),
                        volume: sound.volume,
                        at,
                    });
                }
            }
            felt.extend(
                clip.moments
                    .iter()
                    .filter(|m| frames.iter().any(|f| f + 1 == m.frame as usize))
                    .map(|m| (id, m.moment.clone(), m.strength)),
            );
            let mut told: Vec<Told> = if clip.events.is_empty() {
                Vec::new()
            } else {
                frames
                    .iter()
                    .flat_map(|frame| {
                        clip.events
                            .iter()
                            .filter(move |e| e.frame as usize == frame + 1)
                            .map(|e| Told {
                                event: "Frame",
                                carries: Carried::Option {
                                    state: "FrameEvent",
                                    name: e.name.clone(),
                                },
                            })
                    })
                    .collect()
            };
            if clip.ends_between(after, upto, count) {
                told.push(Told {
                    event: "AnimationEnded",
                    carries: Carried::Option {
                        state: "Animation",
                        name: clip.name.clone(),
                    },
                });
            }
            self.told.extend(told.into_iter().map(|t| (id, t)));
        }
        for (id, came) in self.world.step_moves3(self.delta() as f32) {
            let (event, state, name) = match came {
                Came3::Ended(name) => ("AnimationEnded", "Animation", name),
                Came3::Heard(name) => ("Frame", "FrameEvent", name),
                Came3::Struck(what, with) => {
                    self.tell_struck(id, what, &with);
                    continue;
                }
                Came3::Moment(moment, strong, at) => {
                    let play = super::moments::Play {
                        at: self.world.heard_at3(at),
                        on: Some(id),
                        from: None,
                        away: None,
                        strong,
                    };
                    self.play_moment(&moment, play);
                    continue;
                }
            };
            let carries = Carried::Option { state, name };
            self.told.push((id, Told { event, carries }));
        }
        for (id, moment, strong) in felt {
            if let Some(placed) = self.world.world_transform(id) {
                let play = super::moments::Play {
                    at: placed.position,
                    on: Some(id),
                    from: None,
                    away: None,
                    strong,
                };
                self.play_moment(&moment, play);
            }
        }
    }
}

impl Context {
    /// The swing `id`'s hitbox `name` is in at `now`: one play of its
    /// clip, so a clip played again, another clip, or a looping clip come
    /// round again is a new swing that strikes afresh.
    fn swing(&self, id: crate::world::EntityId, name: String, now: f64) -> Swing {
        let playing = self
            .world
            .get(id)
            .and_then(|e| e.look.as_ref())
            .and_then(|l| l.clips.as_ref());
        let Some(playing) = playing else {
            return (id, name, String::new(), 0, 0);
        };
        let round = self
            .clips
            .get(&playing.file)
            .and_then(|c| c.clip(&playing.clip))
            .filter(|clip| clip.looping && clip.fps > 0.0)
            .map_or(0, |clip| {
                let count = clip.frames(playing.facing).len();
                let steps = clip.steps(count).max(1) as f64;
                let rounds = (now - playing.started) * f64::from(clip.fps) / steps;
                if rounds.is_finite() && rounds > 0.0 {
                    rounds.floor().min(u64::MAX as f64) as u64
                } else {
                    0
                }
            });
        (
            id,
            name,
            playing.clip.clone(),
            playing.started.to_bits(),
            round,
        )
    }

    /// Finds what each hitbox on this tick strikes, telling game code each
    /// once a swing: `Struck` by the one whose hitbox it is, then
    /// `StruckBy` by what it struck, each carrying the other and the
    /// hitbox. A hitbox gone off starts a new swing when it comes on again.
    pub(super) fn strike(&mut self) {
        let now = self.time();
        let on = self.world.hitboxes_on(&self.clips, now);
        if on.is_empty() && self.swings.is_empty() {
            return;
        }
        let strikes = self.world.strikes(&on, self.per_unit);
        let on: BTreeSet<Swing> = on
            .into_iter()
            .map(|(id, hitbox, _)| self.swing(id, hitbox.name, now))
            .collect();
        self.swings.retain(|key, _| on.contains(key));
        for strike in strikes {
            let key = self.swing(strike.by, strike.hitbox.clone(), now);
            let swing = self.swings.entry(key).or_default();
            if !swing.insert(strike.what) {
                continue;
            }
            self.tell_struck(strike.by, strike.what, &strike.hitbox);
        }
    }

    /// Tells `by` and `what` that one struck the other with its hitbox `with`.
    fn tell_struck(&mut self, by: EntityId, what: EntityId, with: &str) {
        for (event, whose, entity) in [("Struck", by, what), ("StruckBy", what, by)] {
            let carries = Carried::EntityAnd {
                entity,
                state: "Hitbox",
                name: with.to_string(),
            };
            self.told.push((whose, Told { event, carries }));
        }
    }
}
