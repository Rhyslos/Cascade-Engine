//! How a whole screen looks: its words, boxes and shapes drawn plain, with a
//! line or a light round them, or on the pixels of the screen's own size.

use super::screen_draw::{draw_shape, ink};
use eframe::egui::{self, Color32, Mesh, Rect, Vec2, pos2, vec2};
use game::screens::{Drawing, Style};
use game::shapes::bounds;
use game::zones::inside_outline;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

/// Draws one part's words, boxes and shapes in its screen's style.
pub(super) struct Brush<'a> {
    pub(super) ctx: &'a egui::Context,
    pub(super) painter: &'a egui::Painter,
    pub(super) style: Style,
    /// How many points one of the screen's pixels takes.
    pub(super) scale: f32,
    /// The screen's top left corner, which its pixels are counted from.
    pub(super) origin: egui::Pos2,
    /// How solid the part is, from 0 to 1.
    pub(super) fade: f32,
}

/// The ways a light or a line goes round a letter.
const WAYS: usize = 12;
/// How many times a light is laid round a thing, each further out.
const RINGS: usize = 4;
/// How much of a letter a pixel must have to be drawn, of 255.
const ENOUGH: u8 = 135;
/// The most pixels a side of something kept on the screen's pixels.
const MOST_SIDE: usize = 2048;

/// How much smaller words are laid out than they're drawn: on the screen's
/// own pixels they're made at their own size, then drawn bigger.
pub(super) fn words_shrunk(style: &Style, scale: f32, per_point: f32) -> f32 {
    match style.drawing {
        Drawing::Pixel => (scale * per_point).max(f32::EPSILON),
        _ => 1.0,
    }
}

/// Whether two colours are too near each other to tell apart.
fn alike(one: Color32, other: Color32) -> bool {
    let [one, other] = [one, other].map(|c| c.to_srgba_unmultiplied());
    let apart = |n: usize| one[n].abs_diff(other[n]);
    (0..3).all(|n| apart(n) < 60)
}

/// The furthest round a circle curved words go, each way from their middle:
/// not so far that they meet.
const FURTHEST_ROUND: f32 = 2.9;

/// `words` laid out along a circle: turning `degrees` for each 100 of the
/// screen's pixels, `scale` of the words' own points each. Their middle is
/// where it was, across, and their top is the top of all of them.
pub(super) fn curved(words: Arc<egui::Galley>, degrees: f32, scale: f32) -> Arc<egui::Galley> {
    let half = words.rect.width() / 2.0;
    if degrees == 0.0 || half <= 0.0 {
        return words;
    }
    let Some(first) = words
        .rows
        .first()
        .and_then(|r| Some((r, r.row.glyphs.first()?)))
    else {
        return words;
    };
    let base = first.0.pos.y + first.1.pos.y;
    let round = 100.0 * scale / degrees.abs().to_radians();
    let round = round.max(half / FURTHEST_ROUND).copysign(degrees);
    let middle = words.rect.center().x;
    let tall = round.abs() * (1.0 - (half / round).cos());
    // Down in the middle, the ends go up: all of it down by that.
    let lower = if round < 0.0 { tall } else { 0.0 };
    let place = |at: egui::Pos2| {
        let turn = egui::emath::Rot2::from_angle((at.x - middle) / round);
        let out = vec2(0.0, at.y - base - round);
        (pos2(middle, base + round + lower) + turn * out, turn)
    };
    let mut words = (*words).clone();
    let mut bounds = Rect::NOTHING;
    for row in &mut words.rows {
        let from = row.pos.to_vec2();
        let own = Arc::make_mut(&mut row.row);
        let mut held = Rect::NOTHING;
        for glyph in &mut own.glyphs {
            let across = glyph.advance_width / 2.0;
            let foot = glyph.pos + vec2(across, 0.0);
            let (to, turn) = place(foot + from);
            let to = to - from;
            let corners = glyph.first_vertex as usize..glyph.first_vertex as usize + 4;
            if !glyph.uv_rect.is_nothing()
                && let Some(corners) = own.visuals.mesh.vertices.get_mut(corners)
            {
                for corner in corners {
                    corner.pos = to + turn * (corner.pos - foot);
                    held.extend_with(corner.pos);
                }
            }
            glyph.pos = to - vec2(across, 0.0);
        }
        own.visuals.mesh_bounds = held;
        bounds |= held.translate(from);
    }
    words.mesh_bounds = bounds;
    words.rect.max.y += tall;
    Arc::new(words)
}

impl Brush<'_> {
    fn ink(&self, colour: [f32; 4]) -> Color32 {
        let [r, g, b, a] = colour;
        ink([r, g, b, a * self.fade])
    }

    /// The colour laid round things, at `share` of its strength.
    fn round(&self, share: f32) -> Color32 {
        let [r, g, b, a] = self.style.colour;
        ink([r, g, b, a * share * self.fade])
    }

    /// Draws `words`, laid out, at `at`: `shrunk` times bigger than they're
    /// laid out ([`words_shrunk`]). `shade` is their colour.
    pub(super) fn words(
        &self,
        words: &Arc<egui::Galley>,
        at: egui::Pos2,
        shrunk: f32,
        shade: Color32,
    ) {
        let reach = self.style.reach * self.scale;
        match self.style.drawing {
            Drawing::Plain => {}
            // Dark words in a dark line couldn't be read.
            Drawing::Outline if alike(shade, self.round(1.0)) => {}
            Drawing::Outline => {
                // Two rings of a wide one, so no gap shows inside it.
                let rings = if reach > 3.0 { 2 } else { 1 };
                let ink = self.round(1.0);
                let copies = around(reach, rings).map(|by| (by, ink));
                self.copies(words, at, copies);
            }
            Drawing::Glow => {
                self.lit_words(words, at);
            }
            Drawing::Pixel => {
                self.pixel_words(words, at, shrunk);
                return;
            }
        }
        self.painter.galley(at, words.clone(), shade);
    }

    /// Draws `words` at `at` once for each of `copies`: moved by so much,
    /// all in one colour. Letters unseen stay so.
    fn copies(
        &self,
        words: &egui::Galley,
        at: egui::Pos2,
        copies: impl Iterator<Item = (Vec2, Color32)>,
    ) {
        let [wide, high] = self.ctx.fonts(|f| f.font_image_size()).map(|v| v as f32);
        let mut mesh = Mesh::default();
        for (by, ink) in copies {
            for row in &words.rows {
                let from = &row.row.visuals.mesh;
                let first = mesh.vertices.len() as u32;
                mesh.vertices.extend(from.vertices.iter().map(|v| {
                    let seen = v.color.a() > 0;
                    egui::epaint::Vertex {
                        pos: v.pos + at.to_vec2() + row.pos.to_vec2() + by,
                        uv: pos2(v.uv.x / wide, v.uv.y / high),
                        color: if seen { ink } else { Color32::TRANSPARENT },
                    }
                }));
                mesh.indices.extend(from.indices.iter().map(|n| n + first));
            }
        }
        if !mesh.is_empty() {
            self.painter.add(egui::Shape::mesh(mesh));
        }
    }

    /// Draws a box: its fill, round corners and an edge inside it.
    pub(super) fn boxed(
        &self,
        rect: Rect,
        corners: f32,
        fill: [f32; 4],
        (edge, width): ([f32; 4], f32),
    ) {
        let seen = fill[3] > 0.0 || (edge[3] > 0.0 && width > 0.0);
        let corners = corners * self.scale;
        let reach = self.style.reach * self.scale;
        match self.style.drawing {
            Drawing::Outline if seen => {
                let round = if corners > 0.0 { corners + reach } else { 0.0 };
                // Outside it alone, so a see-through one stays so.
                let line = egui::Stroke::new(reach, self.round(1.0));
                let outside = egui::StrokeKind::Outside;
                self.painter.rect_stroke(rect, round, line, outside);
            }
            Drawing::Glow if seen && fill[3] * self.fade < 1.0 => {
                // A light behind it would show through it.
                for ring in 1..=RINGS {
                    let far = ring as f32 / RINGS as f32;
                    let ink = self.round(self.style.strength * 0.3 * (1.25 - far));
                    let line = egui::Stroke::new(reach * far, ink);
                    let outside = egui::StrokeKind::Outside;
                    self.painter.rect_stroke(rect, corners, line, outside);
                }
            }
            Drawing::Glow if seen => {
                let ink = self.round(self.style.strength * 0.8);
                let light = egui::epaint::RectShape::filled(
                    rect.expand(reach / 2.0),
                    corners + reach / 2.0,
                    ink,
                );
                self.painter.add(light.with_blur_width(reach * 2.0));
            }
            Drawing::Pixel if corners > 0.0 && seen => {
                // Its edge is inside it: a line down the edge's middle.
                let wide = width * self.scale;
                let line = rounded(rect.shrink(wide / 2.0), corners - wide / 2.0);
                self.pixel_shape(&line, true, fill, (edge, width));
                return;
            }
            _ => {}
        }
        self.painter.rect(
            rect,
            corners,
            self.ink(fill),
            egui::Stroke::new(width * self.scale, self.ink(edge)),
            egui::StrokeKind::Inside,
        );
    }

    /// Draws a shape by its `line`, filled if it's `closed`, with an edge.
    pub(super) fn shape(
        &self,
        line: &[[f32; 2]],
        closed: bool,
        fill: [f32; 4],
        (edge, width): ([f32; 4], f32),
    ) {
        let reach = self.style.reach * self.scale;
        let wide = width * self.scale;
        // The shape itself laid all round, so its corners come out round.
        let laid = |by: Vec2, ink: Color32| {
            let moved: Vec<[f32; 2]> = line.iter().map(|[x, y]| [x + by.x, y + by.y]).collect();
            let edge = egui::Stroke::new(wide, ink);
            draw_shape(self.painter, &moved, closed.then_some(ink), edge);
        };
        match self.style.drawing {
            Drawing::Plain => {}
            Drawing::Outline => {
                let ink = self.round(1.0);
                around(reach, 1).for_each(|by| laid(by, ink));
            }
            Drawing::Glow => self.lit_shape(line, closed, wide),
            Drawing::Pixel => {
                self.pixel_shape(line, closed, fill, (edge, width));
                return;
            }
        }
        let edge = egui::Stroke::new(wide, self.ink(edge));
        draw_shape(self.painter, line, closed.then(|| self.ink(fill)), edge);
    }

    /// Draws the light round `words`, laid out, at `at`.
    fn lit_words(&self, words: &egui::Galley, at: egui::Pos2) {
        let per_point = self.ctx.pixels_per_point();
        let whole = words.mesh_bounds;
        if words.is_empty() || !whole.is_positive() {
            return;
        }
        let bounds = [whole.min.x, whole.min.y, whole.max.x, whole.max.y];
        let key = (&words.job, bounds.map(f32::to_bits), per_point.to_bits());
        self.lit(whole, at.to_vec2(), key, |light| {
            let letters = letters(self.painter, words, per_point);
            let atlas = self.ctx.fonts(|f| f.image());
            for letter in &letters {
                let [w, h] = letter.size;
                for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))) {
                    let from = [letter.from[0] + x, letter.from[1] + y];
                    if from[0] < atlas.size[0] && from[1] < atlas.size[1] {
                        let seen = f32::from(atlas[(from[0], from[1])].a()) / 255.0;
                        let pixel = letter.at + vec2(x as f32 + 0.5, y as f32 + 0.5);
                        light.add((pixel / per_point).to_pos2(), seen / per_point.powi(2));
                    }
                }
            }
        });
    }

    /// Draws the light round a shape by its `line`, its edge `wide`.
    fn lit_shape(&self, line: &[[f32; 2]], closed: bool, wide: f32) {
        let [x, y, w, h] = bounds(line);
        // From its corner: a shape carried along keeps its light.
        let own: Vec<[f32; 2]> = line.iter().map(|p| [p[0] - x, p[1] - y]).collect();
        let whole = Rect::from_min_size(egui::Pos2::ZERO, vec2(w, h)).expand(wide / 2.0);
        let hundredths = |v: f32| (v * 100.0).round() as i64;
        let points: Vec<[i64; 2]> = own.iter().map(|p| p.map(hundredths)).collect();
        self.lit(
            whole,
            vec2(x, y),
            (points, closed, hundredths(wide)),
            |light| {
                let side = light.cell;
                for n in 0..light.held.len() {
                    let at = light.middle(n);
                    let near =
                        game::shapes::is_near(&own, closed, at.into(), (wide / 2.0).max(side));
                    if near || (closed && inside_outline(&own, at.into())) {
                        light.held[n] = 1.0;
                    }
                }
            },
        );
    }

    /// Draws a light round what `fill` puts in `whole`, moved `by`: kept by
    /// `key` until that or how far it reaches changes.
    fn lit(&self, whole: Rect, by: Vec2, key: impl Hash, fill: impl FnOnce(&mut Light)) {
        let reach = self.style.reach * self.scale;
        if reach <= 0.0 {
            return;
        }
        let light = Light::new(whole, reach);
        let size = light.size;
        if size.iter().any(|v| *v > MOST_SIDE) {
            return;
        }
        let to = Rect::from_min_size(
            light.low + by,
            vec2(size[0] as f32, size[1] as f32) * light.cell,
        );
        let mut hasher = std::hash::DefaultHasher::new();
        (key, reach.to_bits()).hash(&mut hasher);
        let texture = self.kept(hasher.finish(), egui::TextureOptions::LINEAR, || {
            let mut light = light;
            fill(&mut light);
            light.soften();
            light.picture()
        });
        let part = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let ink = self.round(self.style.strength);
        self.painter.image(texture.id(), to, part, ink);
    }

    /// Draws `words` made on the screen's pixels: each letter's pixels whole
    /// or not at all.
    fn pixel_words(&self, words: &egui::Galley, at: egui::Pos2, shrunk: f32) {
        let per_point = self.ctx.pixels_per_point();
        // Room for letters that reach out of their lines.
        let whole = words.mesh_bounds.expand(2.0 / per_point);
        let low = (whole.min.to_vec2() * per_point).floor();
        let size = (whole.size() * per_point).ceil();
        let size = [size.x, size.y].map(|v| v.max(0.0) as usize + 1);
        if words.is_empty() || size.iter().any(|v| *v > MOST_SIDE) {
            return;
        }
        let mut key = std::hash::DefaultHasher::new();
        let bounds = [whole.min.x, whole.min.y, whole.max.x, whole.max.y];
        (per_point.to_bits(), &words.job, bounds.map(f32::to_bits)).hash(&mut key);
        let texture = self.kept(key.finish(), egui::TextureOptions::NEAREST, || {
            let letters = letters(self.painter, words, per_point);
            let atlas = self.ctx.fonts(|f| f.image());
            let mut image = egui::ColorImage::filled(size, Color32::TRANSPARENT);
            for letter in &letters {
                let to = letter.at - low;
                let [w, h] = letter.size;
                for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))) {
                    let from = [letter.from[0] + x, letter.from[1] + y];
                    let into = [to.x + x as f32, to.y + y as f32].map(|v| v.max(0.0) as usize);
                    let held = from[0] < atlas.size[0]
                        && from[1] < atlas.size[1]
                        && into[0] < size[0]
                        && into[1] < size[1];
                    if held && atlas[(from[0], from[1])].a() >= ENOUGH {
                        image[(into[0], into[1])] = letter.ink;
                    }
                }
            }
            image
        });
        let to = Rect::from_min_size(
            at + low / per_point * shrunk,
            vec2(size[0] as f32, size[1] as f32) / per_point * shrunk,
        );
        self.image(&texture, to);
    }

    /// Draws a shape on the screen's pixels: each whole or not at all.
    fn pixel_shape(
        &self,
        line: &[[f32; 2]],
        closed: bool,
        fill: [f32; 4],
        (edge, width): ([f32; 4], f32),
    ) {
        // Its points in the screen's own pixels.
        let own: Vec<[f32; 2]> = line
            .iter()
            .map(|p| ((egui::Pos2::from(*p) - self.origin) / self.scale).into())
            .collect();
        let [x, y, w, h] = bounds(&own);
        let half = width / 2.0;
        let low = [x - half, y - half].map(f32::floor);
        let size = [x + w + half - low[0], y + h + half - low[1]].map(|v| v.ceil() as usize);
        if size.iter().any(|v| *v == 0 || *v > MOST_SIDE) {
            return;
        }
        let mut key = std::hash::DefaultHasher::new();
        for point in &own {
            // To a hundredth: a shape carried a whole pixel is the same one.
            ((point[0] - low[0]) * 100.0)
                .round()
                .to_bits()
                .hash(&mut key);
            ((point[1] - low[1]) * 100.0)
                .round()
                .to_bits()
                .hash(&mut key);
        }
        (closed, size, ink(fill), ink(edge), width.to_bits()).hash(&mut key);
        let texture = self.kept(key.finish(), egui::TextureOptions::NEAREST, || {
            let mut image = egui::ColorImage::filled(size, Color32::TRANSPARENT);
            for (x, y) in (0..size[1]).flat_map(|y| (0..size[0]).map(move |x| (x, y))) {
                let at = [low[0] + x as f32 + 0.5, low[1] + y as f32 + 0.5];
                let edged = width > 0.0 && game::shapes::is_near(&own, closed, at, half.max(0.5));
                image[(x, y)] = if edged {
                    ink(edge)
                } else if closed && inside_outline(&own, at) {
                    ink(fill)
                } else {
                    Color32::TRANSPARENT
                };
            }
            image
        });
        let corner = self.origin + vec2(low[0], low[1]) * self.scale;
        let to = vec2(size[0] as f32, size[1] as f32) * self.scale;
        self.image(&texture, Rect::from_min_size(corner, to));
    }

    fn image(&self, texture: &egui::TextureHandle, to: Rect) {
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let fade = Color32::WHITE.gamma_multiply(self.fade);
        self.painter.image(texture.id(), to, whole, fade);
    }

    /// The picture kept by `key`, made by `make` the first time. One not
    /// drawn for a while is let go.
    fn kept(
        &self,
        key: u64,
        options: egui::TextureOptions,
        make: impl FnOnce() -> egui::ColorImage,
    ) -> egui::TextureHandle {
        const LONG: u64 = 240;
        const MANY: usize = 64;
        let kept: Kept = self
            .ctx
            .data_mut(|d| d.get_temp_mut_or_default::<Kept>(egui::Id::NULL).clone());
        let now = self.ctx.cumulative_pass_nr();
        let mut kept = kept
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if kept.len() > MANY {
            kept.retain(|_, (_, last)| now.saturating_sub(*last) < LONG);
        }
        let (texture, last) = kept
            .entry(key)
            .or_insert_with(|| (self.ctx.load_texture("screen pixels", make(), options), now));
        *last = now;
        texture.clone()
    }
}

/// Words and shapes made on screens' pixels, and lights round them, and when each was last drawn.
type Kept = Arc<Mutex<HashMap<u64, (egui::TextureHandle, u64)>>>;

/// A light being made round something: how bright each cell of a coarse
/// grid over it is.
struct Light {
    /// The grid's top left, and how wide a cell is, in points.
    low: egui::Pos2,
    cell: f32,
    size: [usize; 2],
    held: Vec<f32>,
    /// How many cells one softening spreads over, each way.
    spread: usize,
}

impl Light {
    /// Cells across how far a light reaches: enough for one so soft.
    const FINE: f32 = 7.0;
    /// How many softenings make it round.
    const TIMES: usize = 3;

    /// Room for `whole` and a light `reach` round it, dark.
    fn new(whole: Rect, reach: f32) -> Self {
        let cell = reach / Self::FINE;
        let spread = (Self::FINE / Self::TIMES as f32).round() as usize;
        let around = (spread * Self::TIMES + 1) as f32 * cell;
        let room = whole.expand(around);
        let size = [room.width(), room.height()].map(|v| (v / cell).ceil().max(1.0) as usize);
        Self {
            low: room.min,
            cell,
            size,
            held: vec![0.0; size[0].min(MOST_SIDE) * size[1].min(MOST_SIDE)],
            spread,
        }
    }

    /// The middle of cell `n`.
    fn middle(&self, n: usize) -> egui::Pos2 {
        let at = vec2((n % self.size[0]) as f32, (n / self.size[0]) as f32);
        self.low + (at + vec2(0.5, 0.5)) * self.cell
    }

    /// Adds `much` lit, in square points, at `at`, shared by the four cells
    /// nearest.
    fn add(&mut self, at: egui::Pos2, much: f32) {
        let at = (at - self.low) / self.cell - vec2(0.5, 0.5);
        let low = at.floor();
        let past = at - low;
        for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let [across, down] = [low.x as i64 + x, low.y as i64 + y];
            let inside = |v: i64, n: usize| (0..self.size[n] as i64).contains(&v);
            if inside(across, 0) && inside(down, 1) {
                let share = |v: i64, past: f32| if v == 0 { 1.0 - past } else { past };
                let n = down as usize * self.size[0] + across as usize;
                self.held[n] += much / self.cell.powi(2) * share(x, past.x) * share(y, past.y);
            }
        }
    }

    /// Spreads it softly, across and down.
    fn soften(&mut self) {
        let [wide, high] = self.size;
        let mut line = Vec::new();
        for _ in 0..Self::TIMES {
            for y in 0..high {
                average(&mut self.held, (y * wide, 1, wide), self.spread, &mut line);
            }
            for x in 0..wide {
                average(&mut self.held, (x, wide, high), self.spread, &mut line);
            }
        }
    }

    /// White, as see-through as it's dark.
    fn picture(&self) -> egui::ColorImage {
        let mut image = egui::ColorImage::filled(self.size, Color32::TRANSPARENT);
        for (pixel, held) in image.pixels.iter_mut().zip(&self.held) {
            // Thin letters are as bright as thick shapes, near them.
            let lit = 1.0 - (-3.0 * held).exp();
            *pixel = Color32::from_white_alpha((lit * 255.0).round() as u8);
        }
        image
    }
}

/// Makes each of a row of `held` (its first, the step between them and how
/// many) the average of those within `spread` of it. `line` is only room to
/// work in.
fn average(
    held: &mut [f32],
    (first, step, many): (usize, usize, usize),
    spread: usize,
    line: &mut Vec<f32>,
) {
    line.clear();
    line.extend((0..many).map(|n| held[first + n * step]));
    let over = (2 * spread + 1) as f32;
    let mut sum: f32 = line.iter().take(spread).sum();
    for n in 0..many {
        sum += line.get(n + spread).copied().unwrap_or(0.0);
        if n > spread {
            sum -= line[n - spread - 1];
        }
        held[first + n * step] = (sum / over).max(0.0);
    }
}

/// `rings` rings of places round a thing, the furthest `reach` from it.
fn around(reach: f32, rings: usize) -> impl Iterator<Item = Vec2> {
    (1..=rings).flat_map(move |ring| {
        let far = reach * ring as f32 / rings as f32;
        (0..WAYS).map(move |n| Vec2::angled(n as f32 / WAYS as f32 * std::f32::consts::TAU) * far)
    })
}

/// `rect` with its corners cut round, as an outline.
fn rounded(rect: Rect, corner: f32) -> Vec<[f32; 2]> {
    const STEPS: usize = 8;
    let corner = corner.clamp(0.0, rect.width().min(rect.height()).max(0.0) / 2.0);
    let inner = rect.shrink(corner);
    let quarter = std::f32::consts::FRAC_PI_2;
    [
        inner.left_top(),
        inner.right_top(),
        inner.right_bottom(),
        inner.left_bottom(),
    ]
    .into_iter()
    .enumerate()
    .flat_map(|(n, middle)| {
        (0..=STEPS).map(move |step| {
            let turn = (2.0 + n as f32 + step as f32 / STEPS as f32) * quarter;
            (middle + Vec2::angled(turn) * corner).into()
        })
    })
    .collect()
}

/// A letter as it's laid out, in the display's pixels.
struct Letter {
    /// Its picture's top left.
    at: Vec2,
    /// Where its picture is among the fonts' letters, and how big.
    from: [usize; 2],
    size: [usize; 2],
    ink: Color32,
}

/// The letters of `words` that are seen, each starting on a whole pixel, so
/// the same letter always looks the same.
fn letters(painter: &egui::Painter, words: &egui::Galley, per_point: f32) -> Vec<Letter> {
    let job = &words.job;
    let mut found = Vec::new();
    // Which of the text's letters each is, for its font: one a line break
    // left out is passed over, and an end's "…" isn't among them.
    let mut next = job.text.char_indices();
    let mut place = 0;
    for row in &words.rows {
        for glyph in &row.row.glyphs {
            let mut rest = next.clone();
            if let Some((at, _)) = rest.find(|(_, c)| *c == glyph.chr) {
                (next, place) = (rest, at);
            }
            let corner = row
                .row
                .visuals
                .mesh
                .vertices
                .get(glyph.first_vertex as usize);
            let ink = corner.map_or(Color32::TRANSPARENT, |v| v.color);
            let section = |s: &&egui::text::LayoutSection| {
                s.byte_range.start.0 <= place && place < s.byte_range.end.0
            };
            let Some(section) = job.sections.iter().find(section) else {
                continue;
            };
            if ink.a() == 0 || glyph.uv_rect.is_nothing() {
                continue;
            }
            // Laid out alone, it isn't made between two pixels.
            let font = section.format.font_id.clone();
            let alone = painter.layout_no_wrap(glyph.chr.to_string(), font, Color32::WHITE);
            let Some(own) = alone.rows.first().and_then(|r| r.row.glyphs.first()) else {
                continue;
            };
            let picture = own.uv_rect;
            if picture.is_nothing() {
                continue;
            }
            let at = row.pos.to_vec2() + glyph.pos.to_vec2();
            let [low, high] = [picture.min, picture.max].map(|p| p.map(usize::from));
            found.push(Letter {
                at: (at * per_point).round() + (picture.offset * per_point).round(),
                from: low,
                size: [high[0] - low[0], high[1] - low[1]],
                ink,
            });
        }
    }
    found
}

#[cfg(test)]
#[path = "screen_looks_tests.rs"]
mod tests;
