//! The animation picked on a model's page: its timeline, where it's trimmed and
//! where its feet, its moments and what code hears are, and its cards in
//! Properties. As the drawing the project lead approved
//! (`docs/design/animations/`).

use super::Editor;
use super::commands::KeysOn;
use super::materials::file_row_or;
use super::model_motion::{Asked as Wanted, BAR, Marked, Motion};
use super::stage3d::Sight;
use crate::library::AssetId;
use crate::ui::fields::{self, Axis, Number};
use crate::ui::theme::{colour, size};
use crate::ui::timeline::{self, Asked, Lane, Mark, Timeline};
use crate::ui::widgets;
use eframe::egui::{self, Rect, Sense, Stroke, Ui, pos2, vec2};
use game::animation_is::{
    AnimationIs, Down, HeardAt, MOST_GOES, MOST_MARKS, MomentAt, Own, PACES, feet_of, side_of,
};
use game::in3d::Known3;
use game::model_is::ModelIs;
use game::moments::{Does, STRONGEST};
use game::strikes3::{FURTHEST, StrikeAt, THINNEST, reach_of, reach_to};
use models::Rows;
use std::collections::BTreeMap;

/// The lanes of its timeline.
const FEET: usize = 0;
const MOMENTS: usize = 1;
const HEARD: usize = 2;
const STRIKES: usize = 3;
const LANES: usize = 5;
/// The most rows its feet are on.
const MOST_FEET: usize = 4;
/// How long a foot's put down for, in seconds.
const A_STEP: f32 = 0.15;
/// How near a foot coming down a new mark goes to it, in seconds.
const NEAR_STEP: f32 = 0.12;
/// The most times shown that its bones are moved to.
const MOST_KEYS: usize = 240;

/// What's said of the animation kept by `key`, to change.
fn said<'a>(is: &'a mut ModelIs, key: &str) -> &'a mut AnimationIs {
    is.animations.entry(key.to_string()).or_default()
}

/// The lanes of `own`, `named` telling a moment's name by its file's key, with
/// what's `marked` lit.
fn lanes_of(
    own: &Own<'_>,
    named: &dyn Fn(&str) -> String,
    marked: Option<Marked>,
) -> [Lane; LANES] {
    let by_hand = own.is.feet.is_some();
    // A row for each foot, as one's down before the other lifts.
    let mut each: Vec<&str> = own.feet().iter().map(|d| d.bone.as_str()).collect();
    each.sort_by_key(|bone| (side_of(bone) == Some("Right"), *bone));
    each.dedup();
    let rows = each.len().clamp(1, MOST_FEET);
    let feet = own.feet().iter().enumerate().map(|(n, down)| Mark {
        from: down.from,
        to: Some(down.to),
        words: match side_of(&down.bone).filter(|_| each.len() < 3) {
            Some(side) => side.to_string(),
            None => down.bone.clone(),
        },
        ink: colour::HOVER_OUTLINE,
        picked: marked == Some(Marked::Foot(n)),
        still: !by_hand,
        row: each.iter().position(|b| *b == down.bone).unwrap_or(0) % rows,
    });
    let at = |from: f32, words: String, ink, picked| Mark {
        from,
        to: None,
        words,
        ink,
        picked,
        still: false,
        row: 0,
    };
    let moments = own.is.moments.iter().enumerate().map(|(n, moment)| {
        let is_picked = marked == Some(Marked::Moment(n));
        let ink = colour::KIND_MOMENT;
        at(moment.at, named(&moment.moment), ink, is_picked)
    });
    let ink = colour::KIND_FLOW;
    let heard = own.is.hears.iter().enumerate().map(|(n, heard)| {
        let is_picked = marked == Some(Marked::Heard(n));
        at(heard.at, heard.name.clone(), ink, is_picked)
    });
    let with = with_moments(own.is).map(|n| {
        let moment = &own.is.moments[n];
        let is_picked = marked == Some(Marked::Moment(n));
        at(moment.at, moment.hears.clone(), ink, is_picked)
    });
    let strikes = own.is.strikes.iter().enumerate().map(|(n, strike)| Mark {
        to: Some(strike.to),
        ..at(
            strike.from,
            strike.name.clone(),
            colour::TOOL_TAKE,
            marked == Some(Marked::Strike(n)),
        )
    });
    let mut keys: Vec<f32> = own
        .animation
        .tracks
        .iter()
        .flat_map(|track| track.times.iter().copied())
        .collect();
    keys.sort_by(f32::total_cmp);
    keys.dedup_by(|a, b| (*a - *b).abs() < 1.0e-3);
    let one_in = keys.len().div_ceil(MOST_KEYS).max(1);
    let keys = keys.into_iter().step_by(one_in).map(|from| Mark {
        still: true,
        ..at(from, String::new(), colour::TEXT_FAINT, false)
    });
    [
        Lane {
            name: "Feet down",
            adds: by_hand.then_some("Put a foot down here"),
            marks: feet.collect(),
            empty: "No foot of its bones comes down in it.",
            rows,
        },
        Lane {
            name: "Moments",
            adds: Some("Play a moment here"),
            marks: moments.collect(),
            empty: "+ plays a sound, dust or a shake where the white line is.",
            rows: 1,
        },
        Lane {
            name: "Code hears",
            adds: Some("Have code hear this"),
            marks: heard.chain(with).collect(),
            empty: "+ tells game code when it comes to a time.",
            rows: 1,
        },
        Lane {
            name: "Strikes",
            adds: Some("Have something strike here"),
            marks: strikes.collect(),
            empty: "+ in a swing: from when to when the sword strikes, and what of it.",
            rows: 1,
        },
        Lane {
            name: "Bones",
            marks: keys.collect(),
            ..Lane::default()
        },
    ]
}

/// The moments of `is` that code hears too.
fn with_moments(is: &AnimationIs) -> impl Iterator<Item = usize> {
    let all = is.moments.iter().enumerate();
    all.filter(|(_, moment)| !moment.hears.is_empty())
        .map(|(n, _)| n)
}

/// What the mark `n` of the lane `lane` is, of what `is` has.
fn marked(is: &AnimationIs, lane: usize, n: usize) -> Option<Marked> {
    match lane {
        FEET => Some(Marked::Foot(n)),
        MOMENTS => Some(Marked::Moment(n)),
        HEARD if n < is.hears.len() => Some(Marked::Heard(n)),
        HEARD => with_moments(is).nth(n - is.hears.len()).map(Marked::Moment),
        STRIKES => Some(Marked::Strike(n)),
        _ => None,
    }
}

/// When a foot of `own` comes down near `at`, and which.
fn near_step<'a>(own: &Own<'a>, at: f32) -> Option<(f32, &'a str)> {
    let near = own.steps().filter(|(t, _)| (t - at).abs() <= NEAR_STEP);
    near.min_by(|(a, _), (b, _)| (a - at).abs().total_cmp(&(b - at).abs()))
}

/// Does what was `asked` of `own`'s timeline, in how every one of its model
/// `is`: `moment` is the one a new mark plays.
fn change(is: &mut ModelIs, motion: &mut Motion, own: &Own<'_>, asked: Asked, moment: &str) {
    let key = own.key;
    let which = |lane, n| marked(own.is, lane, n);
    match asked {
        Asked::Goes(at) => motion.stay_at(at),
        Asked::Uses([from, to]) => {
            let one = said(is, key);
            let [was, _] = own.part();
            motion.stay_at(if was == from { to } else { from });
            one.from = from;
            one.to = Some(to).filter(|to| *to < own.animation.long);
        }
        Asked::Adds(lane) => {
            let step = near_step(own, motion.time);
            let (at, bone) = step.map_or((motion.time, ""), |(at, bone)| (at, bone));
            let one = said(is, key);
            motion.marked = match lane {
                FEET => {
                    let feet = one.feet.get_or_insert_default();
                    let bone = feet.last().map(|down| down.bone.clone());
                    feet.push(Down {
                        bone: bone.or_else(|| first_foot(own)).unwrap_or_default(),
                        from: motion.time,
                        to: (motion.time + A_STEP).min(own.animation.long),
                    });
                    Some(Marked::Foot(feet.len() - 1))
                }
                MOMENTS => {
                    one.moments.push(MomentAt {
                        at,
                        moment: moment.to_string(),
                        bone: bone.to_string(),
                        ..MomentAt::default()
                    });
                    Some(Marked::Moment(one.moments.len() - 1))
                }
                STRIKES => {
                    let bone = hand_of(own.skeleton());
                    let is_free = |name: &str| one.strikes.iter().any(|s| s.name == name);
                    one.strikes.push(StrikeAt {
                        name: game::names::free("Swing", is_free),
                        from: motion.time,
                        to: (motion.time + A_STEP).min(own.animation.long),
                        bone: own.skeleton().bones[bone].name.clone(),
                        reach: reach_of(own.skeleton(), bone),
                        ..StrikeAt::default()
                    });
                    Some(Marked::Strike(one.strikes.len() - 1))
                }
                _ => {
                    let name = if bone.is_empty() { "Hit" } else { "Step" };
                    one.hears.push(HeardAt {
                        at,
                        name: name.to_string(),
                    });
                    Some(Marked::Heard(one.hears.len() - 1))
                }
            };
            motion.going = false;
        }
        Asked::Picks(lane, n) => motion.marked = which(lane, n),
        Asked::Moves(lane, n, to) => {
            let one = said(is, key);
            match which(lane, n) {
                Some(Marked::Foot(n)) => {
                    if let Some(down) = one.feet.iter_mut().flatten().nth(n) {
                        (down.from, down.to) = (to, to + down.to - down.from);
                    }
                }
                Some(Marked::Moment(n)) => one.moments[n].at = to,
                Some(Marked::Heard(n)) => one.hears[n].at = to,
                Some(Marked::Strike(n)) => {
                    let strike = &mut one.strikes[n];
                    (strike.from, strike.to) = (to, to + strike.to - strike.from);
                }
                None => {}
            }
            motion.stay_at(to);
        }
        Asked::Stretches(lane, n, [from, to]) => {
            let one = said(is, key);
            let spell = if lane == STRIKES {
                let strike = one.strikes.get_mut(n);
                strike.map(|strike| (&mut strike.from, &mut strike.to))
            } else {
                let down = one.feet.iter_mut().flatten().nth(n);
                down.map(|down| (&mut down.from, &mut down.to))
            };
            if let Some((was, end)) = spell {
                motion.stay_at(if *was == from { to } else { from });
                (*was, *end) = (from, to);
            }
        }
        Asked::Copies(lane, n) => {
            let one = said(is, key);
            motion.marked = match which(lane, n) {
                Some(Marked::Foot(n)) => {
                    let feet = one.feet.get_or_insert_default();
                    feet.extend(feet.get(n).cloned());
                    Some(Marked::Foot(feet.len() - 1))
                }
                Some(Marked::Moment(n)) => {
                    let mut copy = one.moments[n].clone();
                    copy.at = (copy.at + A_STEP).min(own.animation.long);
                    one.moments.push(copy);
                    Some(Marked::Moment(one.moments.len() - 1))
                }
                Some(Marked::Heard(n)) => {
                    let mut copy = one.hears[n].clone();
                    copy.at = (copy.at + A_STEP).min(own.animation.long);
                    one.hears.push(copy);
                    Some(Marked::Heard(one.hears.len() - 1))
                }
                Some(Marked::Strike(n)) => {
                    let mut copy = one.strikes[n].clone();
                    let taken = |name: &str| one.strikes.iter().any(|s| s.name == name);
                    copy.name = game::names::free(game::names::stem(&copy.name), taken);
                    one.strikes.push(copy);
                    Some(Marked::Strike(one.strikes.len() - 1))
                }
                None => None,
            };
        }
        Asked::Deletes(lane, n) => {
            if let Some(marked) = which(lane, n) {
                take_away(said(is, key), marked);
            }
            motion.marked = None;
        }
    }
    is.tidy();
}

/// Takes what's `marked` out of `is`.
fn take_away(is: &mut AnimationIs, marked: Marked) {
    match marked {
        Marked::Foot(n) => {
            if let Some(feet) = is.feet.as_mut().filter(|feet| n < feet.len()) {
                feet.remove(n);
            }
        }
        Marked::Moment(n) if n < is.moments.len() => {
            is.moments.remove(n);
        }
        Marked::Heard(n) if n < is.hears.len() => {
            is.hears.remove(n);
        }
        Marked::Strike(n) if n < is.strikes.len() => {
            is.strikes.remove(n);
        }
        _ => {}
    }
}

/// The bone a new strike's on: the hand that would hold a sword, if one's named
/// so.
fn hand_of(skeleton: &models::Skeleton) -> usize {
    let named = |words: [&str; 2]| {
        let mut bones = skeleton.bones.iter();
        bones.position(|bone| {
            let name = bone.name.to_ascii_lowercase();
            words.iter().all(|word| name.contains(word))
        })
    };
    let first = named(["right", "hand"]).or_else(|| named(["hand", ""]));
    first.unwrap_or(skeleton.bones.len().saturating_sub(1))
}

/// The first of the feet of `own`'s model.
fn first_foot(own: &Own<'_>) -> Option<String> {
    let skeleton = own.skeleton();
    let foot = feet_of(skeleton).first().copied()?;
    Some(skeleton.bones[foot].name.clone())
}

/// Why an animation of `known` can't be called `name`, if it can't: that's kept
/// by `key`.
fn name_trouble(known: &Known3, key: &str, name: &str) -> Option<String> {
    if !super::piece_names::usable(name) {
        return Some(format!(
            "Game code can't use {name}: use letters and digits, starting with a letter, like Run2"
        ));
    }
    let taken = known.owns().any(|own| own.key != key && own.name == name)
        || known.is.mixes.contains_key(name);
    taken.then(|| format!("Another of its animations is called {name} already"))
}

/// Does what was `wanted` of the animation of `known` kept by `key`: why it
/// can't be, if it can't.
fn change_whole(
    is: &mut ModelIs,
    motion: &mut Motion,
    known: &Known3,
    (key, wanted): (&str, Wanted),
) -> Result<(), String> {
    let own = known.owns().find(|own| own.key == key);
    let own = own.ok_or("It's gone")?;
    match wanted {
        Wanted::Called(name) => {
            if let Some(why) = name_trouble(known, key, &name) {
                return Err(why);
            }
            let name = if name == key { String::new() } else { name };
            said(is, key).name = name;
        }
        Wanted::Cut => {
            let taken = |name: &str| {
                let named = |own: Own<'_>| own.name == name || own.key == name;
                known.owns().any(named)
                    || is.animations.contains_key(name)
                    || is.mixes.contains_key(name)
            };
            let name = game::names::free(game::names::stem(own.name), taken);
            let cut = AnimationIs {
                name: String::new(),
                cut_from: own.animation.name.clone(),
                ..own.is.clone()
            };
            is.animations.insert(name.clone(), cut);
            motion.shown = Some(name);
            motion.stay_at(own.part()[0]);
        }
        Wanted::AsMade => {
            is.animations.remove(key);
            motion.marked = None;
        }
        Wanted::Deleted => {
            is.animations.remove(key);
            (motion.shown, motion.marked) = (None, None);
        }
    }
    is.tidy();
    Ok(())
}

impl Editor {
    /// Does what was `asked` of the animation of the model in front kept by
    /// `key`: one step.
    pub(super) fn change_animation(&mut self, known: &Known3, key: &str, asked: Wanted) {
        let page = &mut self.model_page;
        let Some(open) = page.files.front_mut() else {
            return;
        };
        let was = open.file.clone();
        let done = change_whole(&mut open.file, &mut page.motion, known, (key, asked));
        if open.file != was {
            open.steps.note(was);
            open.unsaved = true;
        }
        if let Err(why) = done {
            self.message = Some(why);
        }
        self.see_model();
    }

    /// The animation shown on the model's page, at `area`'s foot: its bar and its
    /// timeline. What of `area` is over them.
    pub(super) fn animation_foot(&mut self, ui: &mut Ui, area: Rect, known: &Known3) -> Rect {
        let moments = self.moment_choices();
        let named = |key: &str| {
            let named = moments.iter().find(|(k, _)| k == key);
            named.map_or("Choose a moment".to_string(), |(_, name)| name.clone())
        };
        let page = &mut self.model_page;
        let Some(open) = page.files.front_mut() else {
            return area;
        };
        let Some(own) = page.motion.own(known) else {
            return area;
        };
        let lanes = lanes_of(&own, &named, page.motion.marked);
        let high = (BAR + timeline::high(&lanes)).min(0.6 * area.height());
        let (above, area) = area.split_top_bottom_at_y(area.bottom() - high);
        let bar = Rect::from_min_max(area.min, pos2(area.right(), area.top() + BAR));
        page.motion.bar(ui, bar, &own);
        let shown = Timeline {
            long: own.animation.long,
            at: page.motion.time,
            part: Some(own.part()),
            lanes: &lanes,
        };
        let under = Rect::from_min_max(pos2(area.left(), bar.bottom()), area.max);
        let asked = timeline::timeline(ui, under, &shown);
        let before = open.file.clone();
        if let Some(asked) = asked {
            let first = moments.first().map_or("", |(key, _)| key.as_str());
            change(&mut open.file, &mut page.motion, &own, asked, first);
        }
        self.claim_keys(ui, area, KeysOn::Marks);
        if self.delete_key_on(ui, KeysOn::Marks)
            && let Some(marked) = self.model_page.motion.marked.take()
            && let Some(open) = self.model_page.files.front_mut()
        {
            take_away(said(&mut open.file, own.key), marked);
            open.file.tidy();
        }
        if self.model_page.files.watch(ui, before) {
            self.see_model();
        }
        above
    }

    /// The right column on a model's page while an animation of `known` is shown:
    /// `own`.
    pub(super) fn animation_properties(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        (own, known): (&Own<'_>, &Known3),
    ) {
        let moments = self.moment_choices();
        let layers = self.layer_names();
        let page = &mut self.model_page;
        let Some(open) = page.files.front_mut() else {
            return;
        };
        let before = open.file.clone();
        let file = open.path.rsplit('/').next().unwrap_or_default().to_string();
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(area.shrink(size::CARD_GAP)));
        let called = egui::ScrollArea::vertical()
            .id_salt("animation settings")
            .auto_shrink([false, false])
            .show(&mut side, |ui| {
                let (is, motion) = (&mut open.file, &mut page.motion);
                animation_cards(ui, is, motion, own, &file, (&moments, &layers))
            })
            .inner;
        if page.files.watch(ui, before) {
            self.see_model();
        }
        if let Some(name) = called {
            self.change_animation(known, own.key, Wanted::Called(name));
        }
    }

    /// Draws what strikes in the animation shown over the model, its bones being at
    /// `places`, while it's on or picked, and has the end of the picked one be
    /// dragged.
    pub(super) fn strikes_over(
        &mut self,
        ui: &Ui,
        (painter, sight): (&egui::Painter, &Sight),
        known: &Known3,
        places: &[Rows],
    ) {
        let page = &mut self.model_page;
        let (Some(open), Some(own)) = (page.files.front_mut(), page.motion.own(known)) else {
            return;
        };
        let before = open.file.clone();
        let time = page.motion.time;
        for (n, strike) in own.is.strikes.iter().enumerate() {
            let is_on = (strike.from..strike.to).contains(&time);
            let is_picked = page.motion.marked == Some(Marked::Strike(n));
            let Some([from, to]) = strike.ends(own.skeleton(), places) else {
                continue;
            };
            let Some((a, b)) = sight.spot(from).zip(sight.spot(to)) else {
                continue;
            };
            if !is_on && !is_picked {
                continue;
            }
            // As thick as it's seen from here.
            let wide = (0..3).filter_map(|axis| {
                let mut beside = from;
                beside[axis] += strike.thick;
                Some((sight.spot(beside)? - a).length())
            });
            let wide = wide.fold(1.5, f32::max);
            let ink = colour::TOOL_TAKE;
            let glow = ink.gamma_multiply(if is_on { 0.45 } else { 0.18 });
            painter.line_segment([a, b], Stroke::new(2.0 * wide, glow));
            painter.line_segment([a, b], Stroke::new(1.5, ink));
            if !is_picked {
                continue;
            }
            painter.circle_filled(b, 5.0, ink);
            let hold = Rect::from_center_size(b, vec2(18.0, 18.0));
            let response = ui
                .interact(hold, ui.id().with("strike's end"), Sense::drag())
                .on_hover_cursor(egui::CursorIcon::Move)
                .on_hover_text("Drag to how far it reaches");
            #[cfg(test)]
            crate::ui::test_window::note(&response, "Strike's end");
            if response.dragged()
                && let Some(at) = response.interact_pointer_pos()
            {
                let bones = &own.skeleton().bones;
                let bone = bones.iter().position(|b| b.name == strike.bone);
                let to = sight.dragged(to, at);
                let reach = bone.and_then(|bone| reach_to(places, bone, to));
                if let Some((there, reach)) =
                    said(&mut open.file, own.key).strikes.get_mut(n).zip(reach)
                {
                    there.reach = reach.map(|v| (v * 1_000.0).round() / 1_000.0);
                }
                page.motion.going = false;
            }
        }
        if self.model_page.files.watch(ui, before) {
            self.see_model();
        }
    }

    /// Plays the sounds of the moments of the animation shown that come between
    /// `went`'s times.
    pub(super) fn hear_moments(&mut self, known: &Known3, went: &[[f32; 2]]) {
        let Some(own) = self.model_page.motion.own(known) else {
            return;
        };
        let is_by = |at: f32| went.iter().any(|[a, b]| (*a..*b).contains(&at));
        let by = own.is.moments.iter().filter(|moment| is_by(moment.at));
        let parts = by.filter_map(|moment| {
            let library = self.library.as_ref()?;
            let entry = library.get(&AssetId::parse(&moment.moment)?)?;
            let full = library.full_path(entry);
            let text = crate::files::read_text(&full, game::moments::MAX_BYTES).ok()?;
            Some(game::moments::read(&text).ok()?.parts)
        });
        let sounds: Vec<(String, f32)> = parts
            .flatten()
            .filter_map(|part| match part.does {
                Does::Sound { sound, volume } => Some((sound, volume)),
                _ => None,
            })
            .collect();
        for (sound, volume) in sounds {
            self.try_sound(&sound, volume);
        }
    }

    /// Has every level's models that start in an animation or a mix of the model
    /// `id` renamed since it `was` so start in it still.
    pub(super) fn follow_animations(&mut self, id: AssetId, was: &ModelIs, is: &ModelIs) {
        let as_made = AnimationIs::default();
        let keys = was.animations.keys().chain(is.animations.keys());
        let mut renames: BTreeMap<String, String> = keys
            .filter_map(|key| {
                let called = |of: &ModelIs| {
                    let own = of.animations.get(key).unwrap_or(&as_made);
                    own.called(key).to_string()
                };
                let (was, is) = (called(was), called(is));
                (was != is).then_some((was, is))
            })
            .collect();
        let called = self.model_page.mixes_called.iter();
        let called = called.filter(|(of, ..)| *of == id);
        let called = called.map(|(_, was, now)| (was.as_str(), now.as_str()));
        renames.extend(super::model_mix::renamed(called, was, is));
        if !renames.is_empty() {
            let file = id.as_str().to_string();
            let change = |world: &mut game::world::World| world.rename_animations3(&file, &renames);
            self.change_every_level("Rename animations", &change);
            self.follow_in_pages(&file, &renames);
        }
    }
}

/// The cards of `own`, the animation shown: what's said of it goes in how every
/// one of its model `is`.
pub(super) fn animation_cards(
    ui: &mut Ui,
    is: &mut ModelIs,
    motion: &mut Motion,
    own: &Own<'_>,
    file: &str,
    (moments, layers): (&[(String, String)], &[String]),
) -> Option<String> {
    let mut called = None;
    let mut now = own.is.clone();
    fields::card(ui, "Animation", |ui| {
        called = kept_name_row(ui, own.key, own.name);
        fields::row(ui, "From", |ui| {
            let words = format!("{file}, {}", own.animation.name);
            widgets::shortened(ui, &words, crate::ui::theme::text::row(), colour::TEXT_META);
        });
        fields::row(ui, "Goes", |ui| {
            let mut round = own.round();
            if fields::checkbox_words(ui, "Round and round", "Round and round", &mut round)
                .changed()
            {
                now.round = Some(round).filter(|round| *round != own.facts.round);
            }
        });
        fields::row(ui, "Speed", |ui| {
            let number = Number {
                range: f64::from(PACES[0])..=f64::from(PACES[1]),
                speed: 0.01,
                ..Number::default()
            };
            fields::number_box(ui, "Speed", &mut now.speed, &number, f32::INFINITY);
        });
        let mut eases = now.eases.is_some();
        if fields::checkbox_row(ui, "Eases in its own way", &mut eases).changed() {
            now.eases = eases.then_some(game::moves3::EASES);
        }
        if let Some(eases) = &mut now.eases {
            seconds(ui, "Eases in over", eases, game::moves3::MOST_EASE);
        }
        code_line(ui, &format!("entity.animation: Animation.{};", own.name));
    });
    ui.add_space(size::CARD_GAP);
    if let Some(marked) = motion.marked {
        if mark_card(ui, &mut now, marked, own, (moments, layers)) {
            take_away(&mut now, marked);
            motion.marked = None;
        }
        ui.add_space(size::CARD_GAP);
    }
    fields::card(ui, "Moving along", |ui| {
        if own.facts.travels.is_some() {
            let ways = [(false, "On the spot"), (true, "Moves its body")];
            widgets::segmented(ui, "Moving along", &mut now.moves_body, &ways);
        }
        if now.moves_body {
            let tip = "A climb or a roll: its character goes where the animation goes, past nothing solid. Nothing else moves it meanwhile.";
            fields::tip_line(ui, tip);
            return;
        }
        let mut goes = own.goes();
        fields::row(ui, "Goes", |ui| {
            let number = Number {
                range: 0.0..=f64::from(MOST_GOES),
                speed: 0.02,
                ..Number::default()
            }
            .unit(" m/s");
            let field = fields::number_box(ui, "Goes", &mut goes, &number, f32::INFINITY);
            if field.changed() {
                now.goes = Some(goes);
            }
        });
        if now.goes.is_some() && widgets::plain(ui, "As its feet say").clicked() {
            now.goes = None;
        }
        let tip = if goes > 0.0 {
            "How fast it runs over the ground. It's played as fast as its character goes, so its feet don't slide. 0 for always the same."
        } else {
            "It stays where it is, and is played as fast however its character goes."
        };
        fields::tip_line(ui, tip);
    });
    ui.add_space(size::CARD_GAP);
    fields::card(ui, "Feet down", |ui| {
        let mut found = now.feet.is_none();
        if fields::checkbox_row(ui, "Found by itself", &mut found).changed() {
            now.feet = (!found).then(|| own.feet().to_vec());
            motion.marked = None;
        }
        let steps: Vec<(f32, &str)> = own.steps().collect();
        let bare: Vec<&(f32, &str)> = steps
            .iter()
            .filter(|(at, bone)| {
                let of = |m: &MomentAt| m.bone == *bone && (m.at - at).abs() <= NEAR_STEP;
                !now.moments.iter().any(of)
            })
            .collect();
        if let Some((moment, _)) = moments.first().filter(|_| !bare.is_empty())
            && now.moments.len() + bare.len() <= MOST_MARKS
            && widgets::plain(ui, "A moment on every step").clicked()
        {
            let like = match motion.marked {
                Some(Marked::Moment(n)) => now.moments.get(n).cloned(),
                _ => None,
            };
            let like = like.unwrap_or_else(|| MomentAt {
                moment: moment.clone(),
                ..MomentAt::default()
            });
            now.moments
                .extend(bare.into_iter().map(|(at, bone)| MomentAt {
                    at: *at,
                    bone: bone.to_string(),
                    ..like.clone()
                }));
        }
        let tip = "Where a foot stands still. A material with a footstep of its own is heard there by itself.";
        fields::tip_line(ui, tip);
    });
    if now != *own.is {
        *said(is, own.key) = now;
        // While something's typed or dragged, it's left as it is.
        if !ui.ctx().text_edit_focused() {
            is.tidy();
        }
    }
    called
}

/// A row of so many seconds, `most` at the most.
fn seconds(ui: &mut Ui, label: &str, value: &mut f32, most: f32) {
    fields::row(ui, label, |ui| {
        let number = Number {
            range: 0.0..=f64::from(most),
            speed: 0.005,
            decimals: 3,
            ..Number::default()
        }
        .unit(" s");
        fields::number_box(ui, label, value, &number, f32::INFINITY);
    });
}

/// A row for the name of what's kept by `key`, called `name`: another, once it's
/// typed and left.
pub(super) fn kept_name_row(ui: &mut Ui, key: &str, name: &str) -> Option<String> {
    fields::row(ui, "Name", |ui| {
        let id = ui.id().with(("a name", key));
        let kept = ui.data(|d| d.get_temp::<String>(id));
        let mut typed = kept.unwrap_or_else(|| name.to_string());
        let field = fields::text_box(ui, "Name", &mut typed, "", f32::INFINITY);
        if field.lost_focus() {
            ui.data_mut(|d| d.remove::<String>(id));
            let typed = typed.trim().to_string();
            return Some(typed).filter(|typed| !typed.is_empty() && typed != name);
        }
        if field.has_focus() {
            ui.data_mut(|d| d.insert_temp(id, typed));
        }
        None
    })
}

/// How game code says something: a click copies it.
pub(super) fn code_line(ui: &mut Ui, code: &str) {
    let hint = "How game code plays it: a click copies it";
    if widgets::clickable_words(ui, code, colour::TEXT_META)
        .on_hover_text(hint)
        .clicked()
    {
        ui.ctx().copy_text(code.to_string());
    }
}

/// The bones to choose from, as what's kept and what's seen.
fn bones_of(own: &Own<'_>) -> Vec<(String, String)> {
    let bones = own.skeleton().bones.iter();
    bones.map(|b| (b.name.clone(), b.name.clone())).collect()
}

/// The card of what's `marked` in `now`: whether it's to be taken away.
fn mark_card(
    ui: &mut Ui,
    now: &mut AnimationIs,
    marked: Marked,
    own: &Own<'_>,
    (moments, layers): (&[(String, String)], &[String]),
) -> bool {
    let long = own.animation.long;
    let title = match marked {
        Marked::Foot(_) => "A foot down",
        Marked::Moment(_) => "A moment",
        Marked::Heard(_) => "Code hears",
        Marked::Strike(_) => "A strike",
    };
    let mut gone = false;
    fields::card(ui, title, |ui| {
        match marked {
            Marked::Foot(n) => {
                let Some(down) = now.feet.iter_mut().flatten().nth(n) else {
                    return;
                };
                file_row_or(ui, "Foot", &mut down.bone, &bones_of(own), "None");
                seconds(ui, "Comes down", &mut down.from, long);
                seconds(ui, "Lifts", &mut down.to, long);
            }
            Marked::Moment(n) => {
                let Some(moment) = now.moments.get_mut(n) else {
                    return;
                };
                file_row_or(ui, "Plays", &mut moment.moment, moments, "Nothing");
                seconds(ui, "At", &mut moment.at, long);
                let none = "The model";
                file_row_or(ui, "Where", &mut moment.bone, &bones_of(own), none);
                fields::row(ui, "Strength", |ui| {
                    let number = Number {
                        range: 0.0..=f64::from(STRONGEST),
                        speed: 0.01,
                        ..Number::default()
                    };
                    let strength = &mut moment.strength;
                    fields::number_box(ui, "Strength", strength, &number, f32::INFINITY);
                });
                name_row(ui, &mut moment.hears, "Nothing");
                let bone = own.steps().any(|(_, bone)| bone == moment.bone);
                if bone {
                    let tip = "On a foot, what it treads on is heard in its place, if its material has a footstep of its own.";
                    fields::tip_line(ui, tip);
                }
            }
            Marked::Heard(n) => {
                let Some(heard) = now.hears.get_mut(n) else {
                    return;
                };
                name_row(ui, &mut heard.name, "Step");
                seconds(ui, "At", &mut heard.at, long);
                code_line(ui, "link entity.Frame: heard;");
            }
            Marked::Strike(n) => {
                let Some(strike) = now.strikes.get_mut(n) else {
                    return;
                };
                name_row(ui, &mut strike.name, "Swing");
                seconds(ui, "From", &mut strike.from, long);
                seconds(ui, "Until", &mut strike.to, long);
                let was = strike.bone.clone();
                file_row_or(ui, "On", &mut strike.bone, &bones_of(own), "Nothing");
                if strike.bone != was {
                    let bones = &own.skeleton().bones;
                    if let Some(bone) = bones.iter().position(|b| b.name == strike.bone) {
                        strike.reach = reach_of(own.skeleton(), bone);
                    }
                }
                fields::row(ui, "Reaches", |ui| {
                    let wide = fields::share_of(ui, 3);
                    for (value, axis) in strike.reach.iter_mut().zip([Axis::X, Axis::Y, Axis::Z]) {
                        let number = Number {
                            speed: 0.01,
                            ..Number::default()
                        }
                        .on(axis);
                        fields::number_box(ui, axis.letter(), value, &number, wide);
                    }
                });
                fields::row(ui, "Thick", |ui| {
                    let number = Number {
                        range: f64::from(THINNEST)..=f64::from(FURTHEST),
                        speed: 0.005,
                        decimals: 3,
                        ..Number::default()
                    }
                    .unit(" m");
                    let thick = &mut strike.thick;
                    fields::number_box(ui, "Thick", thick, &number, f32::INFINITY);
                });
                fields::tall_row(ui, "Strikes", |ui| {
                    fields::layers(ui, &mut strike.layers, layers);
                });
                let tip = "Drag its end over the model. Each thing's struck once a swing.";
                fields::tip_line(ui, tip);
                code_line(ui, "link entity.Struck: struck;");
            }
        }
        gone = widgets::plain(ui, "Take it away").clicked();
    });
    gone
}

/// The row of what code hears something as: letters and digits, a letter first.
fn name_row(ui: &mut Ui, name: &mut String, hint: &str) {
    fields::row(ui, "Code hears", |ui| {
        let field = fields::text_box(ui, "Code hears", name, hint, f32::INFINITY);
        if field.changed() {
            name.retain(|c| c.is_ascii_alphanumeric() || c == '_');
            let letters = name.trim_start_matches(|c: char| !c.is_ascii_alphabetic());
            *name = letters.to_string();
            if let Some(first) = name.get_mut(0..1) {
                first.make_ascii_uppercase();
            }
        }
    });
}

#[cfg(test)]
#[path = "model_animation_tests.rs"]
pub(super) mod tests;
