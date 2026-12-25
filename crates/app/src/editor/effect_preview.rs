//! An effect's preview on its page: the effect playing, the effects its
//! particles start, and a pretend ground for them to land on, which drags up
//! and down. None of it is saved.

use super::effects_tab::{STEP_SECONDS, fresh_seed};
use crate::library::{AssetId, Library};
use crate::ui::theme::{colour, size, text};
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Ui, pos2, vec2};
use game::effects::{self, Blend, Effect, Emitter, Met, Playing, Shape, When, Where};

/// A picture ready to draw, with its size.
pub(super) type Shown = Option<(egui::TextureId, [u32; 2])>;
/// How far under the middle the pretend ground is at first, in game pixels.
const GROUND: f32 = -36.0;
/// How near its line the pointer takes hold of it, in screen pixels.
const HOLD: f32 = 5.0;
/// The most effects started by particles at once here.
const MOST_OTHERS: usize = 128;

/// An effect playing in its preview.
#[derive(Debug)]
pub(super) struct Preview {
    /// The effect itself.
    pub(super) playing: Playing,
    /// Where it plays from, from the middle, in game pixels.
    pub(super) start: [f32; 2],
    /// How high the pretend ground is, from the middle.
    ground: f32,
    /// The effect its particles start: its file, the Library's revision it
    /// was read at, and itself if it can be started.
    another: Option<(String, u64, Option<Effect>)>,
    /// Those started: where, from the middle, and how far on.
    others: Vec<([f32; 2], Playing)>,
    /// How many were started this round, for each its own random numbers.
    count: u64,
}

/// Where the preview's drawn on the screen.
pub(super) struct Stage {
    /// Where the effect plays from.
    pub(super) origin: Pos2,
    /// The middle.
    pub(super) middle: Pos2,
    /// The game's view, in game pixels.
    pub(super) view: [f32; 2],
    /// Screen pixels a game pixel.
    pub(super) zoom: f32,
}

/// Flat ground at height `ground` from the middle, for an effect playing at
/// `start` with the game's view `view` big.
fn flat(
    ground: f32,
    start: [f32; 2],
    view: [f32; 2],
) -> impl FnMut(&Emitter, [f32; 2], [f32; 2]) -> Option<Met> {
    move |emitter, from, to| {
        let high = match emitter.place {
            Where::View => effects::over_view(from, [0.0, 0.0], view)[1],
            _ => from[1] + start[1],
        };
        let falls = to[1] - from[1];
        if high < ground || high + falls > ground || falls >= 0.0 {
            return None;
        }
        let share = (ground - high) / falls;
        Some(Met {
            at: [0, 1].map(|n| from[n] + (to[n] - from[n]) * share),
            faces: [0.0, 1.0],
        })
    }
}

impl Preview {
    /// `effect` from its start.
    pub(super) fn new(effect: &Effect) -> Self {
        Self {
            playing: Playing::new(effect.seed_or(fresh_seed())),
            start: [0.0, 0.0],
            ground: GROUND,
            another: None,
            others: Vec::new(),
            count: 0,
        }
    }

    /// Reads the effect `effect`'s particles start from its file, again only
    /// when another's chosen or the Library changed.
    pub(super) fn find_another(&mut self, effect: &Effect, library: &Library) {
        let another = &effect.emitters[0].another;
        if another.when == When::Never || another.effect.is_empty() {
            self.another = None;
            return;
        }
        let known = self.another.as_ref();
        if known.is_some_and(|(k, at, _)| *k == another.effect && *at == library.revision()) {
            return;
        }
        let read = read_effect(library, &another.effect);
        self.another = Some((another.effect.clone(), library.revision(), read));
    }

    /// The effect its particles start, as its file has it.
    pub(super) fn another(&self) -> Option<&Effect> {
        self.another.as_ref()?.2.as_ref()
    }

    /// Plays again from the start, with new random numbers unless it's baked.
    pub(super) fn again(&mut self, effect: &Effect) {
        self.playing.again(effect.seed_or(fresh_seed()));
        self.others.clear();
        self.count = 0;
    }

    /// Plays again from the start, just as it was.
    pub(super) fn restart(&mut self) {
        self.playing.restart();
        self.others.clear();
        self.count = 0;
    }

    /// Plays on by `step` seconds.
    pub(super) fn play_on(&mut self, effect: &Effect, step: f32) {
        let view = self.playing.view;
        let mut ground = flat(self.ground, self.start, view);
        self.playing
            .step_with(effect, step, true, Some(&mut ground));
        let started = self.playing.take_started(effect);
        let another = self.another.as_ref().and_then(|a| a.2.as_ref());
        let Some(another) = another.filter(|a| !a.repeats()) else {
            self.others.clear();
            return;
        };
        let high = self.ground;
        self.others.retain_mut(|(at, playing)| {
            playing.step_with(another, step, true, Some(&mut flat(high, *at, view)));
            // One started this way starts none itself.
            playing.take_started(another);
            !playing.finished(another)
        });
        for (emitter, at) in started {
            if self.others.len() >= MOST_OTHERS {
                break;
            }
            let at = match emitter.place {
                Where::View => effects::over_view(at, [0.0, 0.0], view),
                _ => [at[0] + self.start[0], at[1] + self.start[1]],
            };
            self.count += 1;
            let seed = self.playing.seed().wrapping_add(self.count);
            let mut playing = Playing::new(another.seed_or(seed));
            playing.view = view;
            self.others.push((at, playing));
        }
    }

    /// Whether it and all it started have finished.
    pub(super) fn finished(&self, effect: &Effect) -> bool {
        self.playing.finished(effect) && self.others.is_empty()
    }

    /// How many particles are alive, with those of what it started.
    pub(super) fn alive(&self) -> usize {
        self.playing.alive() + self.others.iter().map(|(_, p)| p.alive()).sum::<usize>()
    }

    /// Plays again from its start, with the same random numbers, to `time`
    /// seconds in, a frame at a time, so it's just as it was then.
    pub(super) fn scrub_to(&mut self, effect: &Effect, time: f32) {
        self.restart();
        let mut left = time.max(0.0);
        while left > 0.0 {
            let step = left.min(STEP_SECONDS);
            self.play_on(effect, step);
            left -= step;
        }
    }

    /// The pretend ground, for an effect that lands: a line that drags up
    /// and down. Whether it's being dragged.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn ground_line(
        &mut self,
        ui: &Ui,
        painter: &egui::Painter,
        stage: Rect,
        click: &egui::Response,
        middle: Pos2,
        zoom: f32,
        effect: &Effect,
    ) -> bool {
        let lands = |e: &Effect| e.emitters.iter().any(|e| e.hits.on);
        if !lands(effect) && !self.another().is_some_and(lands) {
            return false;
        }
        let y = middle.y - self.ground * zoom;
        let near = |at: Pos2| (at.y - y).abs() <= HOLD;
        let id = ui.id().with("dragging ground");
        if click.drag_started() && ui.input(|i| i.pointer.press_origin()).is_some_and(near) {
            ui.memory_mut(|m| m.data.insert_temp(id, true));
        }
        let held = ui.memory(|m| m.data.get_temp::<bool>(id)) == Some(true);
        if held {
            self.ground -= click.drag_delta().y / zoom;
            if click.drag_stopped() {
                ui.memory_mut(|m| m.data.remove::<bool>(id));
            }
        }
        let lit = held || click.hover_pos().is_some_and(near);
        if lit {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        }
        let ink = if lit {
            colour::ACCENT
        } else {
            colour::TEXT_META
        };
        painter.rect_filled(
            Rect::from_min_max(pos2(stage.left(), y), stage.max),
            0.0,
            colour::TEXT_META.gamma_multiply(0.12),
        );
        painter.hline(
            stage.x_range(),
            y,
            egui::Stroke::new(if lit { 2.0 } else { size::LINE }, ink),
        );
        painter.text(
            pos2(stage.left() + size::CARD_GAP, y + size::GAP / 2.0),
            Align2::LEFT_TOP,
            "Pretend ground: drag it",
            text::small(),
            ink,
        );
        held
    }

    /// Draws it all, with the pictures `effect` and what it starts are drawn
    /// with.
    pub(super) fn draw(
        &self,
        painter: &egui::Painter,
        effect: &Effect,
        stage: &Stage,
        [picture, others]: [Shown; 2],
    ) {
        draw_one(painter, effect, &self.playing, stage, picture);
        if let Some(another) = self.another() {
            for (at, playing) in &self.others {
                let stage = Stage {
                    origin: stage.middle + vec2(at[0], -at[1]) * stage.zoom,
                    ..*stage
                };
                draw_one(painter, another, playing, &stage, others);
            }
        }
    }
}

/// The effect whose file is `key`, if it's there and can be read.
pub(super) fn read_effect(library: &Library, key: &str) -> Option<Effect> {
    let entry = library.get(&AssetId::parse(key)?)?;
    let words = crate::files::read_text(&library.full_path(entry), effects::MAX_BYTES).ok()?;
    effects::read(&words).ok()
}

/// A particle's colour as the preview paints it.
fn painted([r, g, b, a]: [f32; 4], blend: Blend) -> Color32 {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    match blend {
        Blend::Normal => Color32::from_rgba_unmultiplied(byte(r), byte(g), byte(b), byte(a)),
        // Light added: its colour with nothing taken from behind.
        Blend::Add => Color32::from_rgba_premultiplied(byte(r * a), byte(g * a), byte(b * a), 0),
    }
}

/// Draws one effect's particles, their trails behind them.
fn draw_one(
    painter: &egui::Painter,
    effect: &Effect,
    playing: &Playing,
    stage: &Stage,
    picture: Shown,
) {
    let Stage {
        origin,
        middle,
        view,
        zoom,
    } = *stage;
    for (n, (emitter, particles)) in effect.emitters.iter().zip(&playing.particles).enumerate() {
        for (which, p) in particles.iter().enumerate() {
            let ink = painted(emitter.colour.at(p.share()), emitter.look.blend);
            let at = p.seen(emitter);
            let spot = match emitter.place {
                Where::View => {
                    let [x, y] = effects::over_view(at, [0.0, 0.0], view);
                    // Past the view's edges, they're out of sight.
                    if x.abs() > view[0] / 2.0 || y.abs() > view[1] / 2.0 {
                        continue;
                    }
                    middle + vec2(x, -y) * zoom
                }
                _ => origin + vec2(at[0], -at[1]) * zoom,
            };
            let side = (p.size_now(emitter) * zoom).max(1.0);
            for streak in playing.trail(emitter, n, which) {
                let end = |[x, y]: [f32; 2]| spot + vec2(x - at[0], at[1] - y) * zoom;
                let ink = match emitter.trail.colour {
                    Some([r, g, b, a]) => painted([r, g, b, a], emitter.look.blend),
                    None => ink,
                };
                painter.line_segment(
                    [end(streak.from), end(streak.to)],
                    egui::Stroke::new(side * streak.wide, ink.gamma_multiply(streak.solid)),
                );
            }
            // Long, it's drawn along the way it goes.
            let way = p.way().filter(|_| emitter.look.long > 1.0);
            if let Some([x, y]) = way {
                let half = vec2(x, -y) * side * emitter.look.long / 2.0;
                match (emitter.look.shape, picture) {
                    (Shape::Picture, Some((texture, [w, h]))) => {
                        let tall = side * h.max(1) as f32 / w.max(1) as f32 * emitter.look.long;
                        let mut mesh = egui::Mesh::with_texture(texture);
                        mesh.add_rect_with_uv(
                            Rect::from_center_size(spot, vec2(side, tall)),
                            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                            ink,
                        );
                        mesh.rotate(egui::emath::Rot2::from_angle(x.atan2(y)), spot);
                        painter.add(mesh);
                    }
                    _ => {
                        painter
                            .line_segment([spot - half, spot + half], egui::Stroke::new(side, ink));
                    }
                }
                continue;
            }
            match (emitter.look.shape, picture) {
                (Shape::Square, _) => {
                    // Square pixels land on the game's pixels.
                    let corner = pos2(
                        origin.x + ((spot.x - origin.x) / zoom).floor() * zoom,
                        origin.y + ((spot.y - origin.y) / zoom).floor() * zoom,
                    );
                    painter.rect_filled(Rect::from_min_size(corner, vec2(side, side)), 0.0, ink);
                }
                (Shape::Dot, _) => {
                    painter.circle_filled(spot, side, ink.gamma_multiply(0.25));
                    painter.circle_filled(spot, side * 0.55, ink);
                }
                (Shape::Picture, Some((texture, [w, h]))) => {
                    let tall = side * h.max(1) as f32 / w.max(1) as f32;
                    let rect = Rect::from_center_size(spot, vec2(side, tall));
                    painter.image(
                        texture,
                        rect,
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        ink,
                    );
                }
                (Shape::Picture, None) => {
                    painter.rect_stroke(
                        Rect::from_center_size(spot, vec2(side, side)),
                        0.0,
                        egui::Stroke::new(size::LINE, ink),
                        egui::StrokeKind::Inside,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game::effects::Then;

    #[test]
    fn moving_through_a_preview_lands_on_the_same_moment_each_time() {
        let effect = Effect::default();
        let mut show = Preview::new(&effect);
        show.scrub_to(&effect, 0.3);
        assert!((show.playing.time - 0.3).abs() < 1e-4);
        let there = show.playing.particles.clone();
        show.play_on(&effect, 0.2);
        show.scrub_to(&effect, 0.3);
        assert_eq!(
            show.playing.particles, there,
            "the same seed, the same moment"
        );
        show.scrub_to(&effect, 0.0);
        assert_eq!(show.alive(), 0, "back at the very start");
        // A step back lands one frame earlier, the same as going there.
        show.scrub_to(&effect, 0.3);
        let back = (show.playing.time - STEP_SECONDS).max(0.0);
        show.scrub_to(&effect, back);
        let stepped = show.playing.particles.clone();
        show.scrub_to(&effect, 0.3 - STEP_SECONDS);
        assert_eq!(show.playing.particles, stepped);
    }

    /// Ten drops falling, each starting another where it lands.
    fn drops() -> Effect {
        let mut effect = Effect::default();
        let emitter = &mut effect.emitters[0];
        emitter.burst.count = 10;
        emitter.particle.speed = [0.0, 0.0];
        emitter.particle.lifetime = [1.0, 1.0];
        emitter.gravity.pull = -400.0;
        emitter.hits.on = true;
        emitter.hits.then = Then::Goes;
        emitter.another.when = When::Hits;
        emitter.another.effect = "splash".into();
        effect
    }

    #[test]
    fn drops_land_on_the_pretend_ground_and_start_a_splash_each() {
        let effect = drops();
        let mut splash = Effect::default();
        splash.emitters[0].burst.count = 3;
        // A splash that would start another starts none.
        splash.emitters[0].another = effect.emitters[0].another.clone();
        splash.emitters[0].another.when = When::Starts;
        let mut show = Preview::new(&effect);
        show.start = [0.0, 20.0];
        show.another = Some(("splash".into(), 0, Some(splash.clone())));
        show.scrub_to(&effect, 0.4);
        assert_eq!(show.others.len(), 0, "still falling");
        let mut most = 0;
        for _ in 0..20 {
            show.play_on(&effect, STEP_SECONDS);
            most = most.max(show.others.len());
        }
        assert_eq!(most, 10);
        assert!(
            show.others
                .iter()
                .all(|(at, _)| (at[1] - GROUND).abs() < 0.1)
        );
        assert!(!show.finished(&effect));
        // One that goes on for ever is never started.
        splash.emitters[0].burst.every = Some(0.5);
        show.another = Some(("splash".into(), 0, Some(splash)));
        show.scrub_to(&effect, 1.0);
        assert!(show.others.is_empty() && show.finished(&effect));
    }
}
