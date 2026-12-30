//! Ground of hills in a 3D level: its card, adding one, the brushes that shape,
//! paint and cut it in the view, and its pieces on the graphics card.

use super::Editor;
use super::cards3d::colour_field;
use super::properties::Picked;
use super::solid_cards3d::Rows;
use super::view3d::{View3, line3};
use crate::ui::fields;
use crate::ui::theme::colour;
use crate::ui::widgets;
use eframe::egui::{self, PointerButton};
use eframe::egui_wgpu;
use game::hills::{ACROSS, Brush, CELLS, Earth, Ground3, MOST_EARTHS, MOST_PIECES};
use game::in3d::{In3d, V3};
use game::kinds::Kind;
use game::solid3::Collider3;
use game::world::{EntityId, World};
use render::solid::{Corner, Mesh, MeshId, Solids};
use std::collections::BTreeMap;

/// What a brush is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Does {
    /// Up while it's held.
    Raise,
    /// Down.
    Lower,
    /// Evened out.
    Smooth,
    /// To the height it began at.
    Level,
    /// Made of the earth chosen.
    Paint,
    /// Cut away; filled again with Shift.
    Hole,
}

/// The brushes in the order they're offered, off first.
const BRUSHES: [(Option<Does>, &str); 7] = [
    (None, "Off"),
    (Some(Does::Raise), "Raise"),
    (Some(Does::Lower), "Lower"),
    (Some(Does::Smooth), "Smooth"),
    (Some(Does::Level), "Level"),
    (Some(Does::Paint), "Paint"),
    (Some(Does::Hole), "Hole"),
];
/// The most a brush measures from its middle to its edge, in units.
const WIDEST: f32 = 60.0;
/// What's no farther than this from ground, up or down, stands on it, in metres.
const STANDS_ON: f32 = 0.25;
/// How many straight pieces the brush's ring is drawn with.
const RING: usize = 48;

/// The brush in hand, and how hills are made.
#[derive(Debug, Clone)]
pub(super) struct GroundBrush {
    does: Option<Does>,
    wide: f32,
    /// How fast it raises, in units a second; the others go by it too.
    strong: f32,
    earth: u8,
    /// While it's held: whose ground, how high it began, whether anything's
    /// changed.
    stroke: Option<(EntityId, f32, bool)>,
    /// How high made hills are, and how far apart.
    hills: [f32; 2],
    seed: u32,
}

impl Default for GroundBrush {
    fn default() -> Self {
        Self {
            does: None,
            wide: 4.0,
            strong: 3.0,
            earth: 0,
            stroke: None,
            hills: [6.0, 24.0],
            seed: 1,
        }
    }
}

fn ground_rows(
    ui: &mut egui::Ui,
    rows: &mut Rows<'_>,
    ground: &mut Ground3,
    brush: &mut GroundBrush,
    materials: &[(String, String)],
) {
    fields::row(ui, "Brush", |ui| {
        let mut at = BRUSHES.iter().position(|b| b.0 == brush.does).unwrap_or(0);
        let names = BRUSHES.map(|(_, name)| name);
        if fields::dropdown(ui, "Brush", &mut at, &names, f32::INFINITY) {
            brush.does = BRUSHES[at].0;
        }
    });
    if let Some(does) = brush.does {
        let own = |ui: &mut egui::Ui, (label, unit): (&str, &'static str), value, range| {
            fields::row(ui, label, |ui| {
                let number = fields::Number {
                    range,
                    speed: 0.05,
                    ..fields::Number::default()
                }
                .unit(unit);
                fields::number_box(ui, label, value, &number, f32::INFINITY);
            });
        };
        let wide = 0.2..=f64::from(WIDEST);
        own(ui, ("Reaches", " m"), &mut brush.wide, wide);
        if !matches!(does, Does::Paint | Does::Hole) {
            own(ui, ("Strength", " m/s"), &mut brush.strong, 0.05..=50.0);
        }
        widgets::sentence(
            ui,
            match does {
                Does::Raise | Does::Lower => {
                    "Hold the left button over it. Shift goes the other way, Ctrl smooths."
                }
                Does::Smooth => "Hold the left button over it to even it out.",
                Does::Level => "Hold the left button: it goes to the height you began at.",
                Does::Paint => "Paint it with the earth chosen below.",
                Does::Hole => "Cut a hole: a cave's mouth, a well. Shift fills it again.",
            },
        );
    }
    fields::group_heading(ui, "Made of");
    let mut gone = None;
    let count = ground.earths.len();
    for (n, earth) in ground.earths.iter_mut().enumerate() {
        fields::row(ui, &format!("Earth {}", n + 1), |ui| {
            let mut is_chosen = usize::from(brush.earth) == n;
            let name = format!("Paint with earth {}", n + 1);
            fields::checkbox_of(ui, &name, &mut is_chosen, false).on_hover_text("Paint with this");
            if is_chosen {
                brush.earth = n as u8;
            }
            let label = format!("Earth {}'s colour", n + 1);
            let held = colour_field(ui, &label, &mut earth.colour, false, || rows.step("ground"));
            rows.hold(held);
        });
        if count > 1 && n == count - 1 {
            gone = Some(n);
        }
    }
    ui.horizontal(|ui| {
        if count < MOST_EARTHS && widgets::plain(ui, "+ Earth").clicked() {
            let next = [[0.45, 0.42, 0.38], [0.62, 0.55, 0.4], [0.82, 0.84, 0.86]];
            ground.earths.push(Earth {
                colour: next[(count - 1) % next.len()],
                ..Earth::default()
            });
            rows.step("ground");
        }
        if let Some(gone) = gone
            && widgets::plain(ui, "Remove the last").clicked()
        {
            ground.earths.truncate(gone);
            brush.earth = brush.earth.min(gone as u8 - 1);
            rows.step("ground");
        }
    });
    let chosen = usize::from(brush.earth).min(ground.earths.len() - 1);
    brush.earth = chosen as u8;
    let material = &mut ground.earths[chosen].material;
    let own = "The collider's";
    if super::materials::made_of_row(ui, material, materials, own) {
        rows.step("ground");
    }
    fields::group_heading(ui, "Size");
    let mut size = ground.pieces();
    let mut resized = false;
    for (n, label) in ["Wide", "Deep"].into_iter().enumerate() {
        fields::row(ui, label, |ui| {
            let mut pieces = size[n] as f32;
            let number = fields::Number {
                range: 1.0..=f64::from(MOST_PIECES),
                speed: 0.05,
                decimals: 0,
                ..fields::Number::default()
            }
            .unit(" pieces");
            let r = fields::number_box(ui, label, &mut pieces, &number, f32::INFINITY);
            rows.note(&r, "ground");
            if pieces.round() as u32 != size[n] {
                size[n] = pieces.round() as u32;
                resized = true;
            }
        });
    }
    if resized {
        ground.resize(size);
    }
    let row = ("Cells", " m", "ground");
    rows.number(ui, row, &mut ground.cell, CELLS, false);
    let [w, d] = ground.wide();
    let words = format!(
        "{w:.0} by {d:.0} m. A piece is {ACROSS} cells each way: digging makes only those it's in again."
    );
    widgets::sentence(ui, &words);
    fields::group_heading(ui, "Hills");
    let [high, wide] = &mut brush.hills;
    for (label, unit, value, range) in [
        ("High", " m", high, 0.1..=200.0),
        ("Apart", " m", wide, 1.0..=500.0),
    ] {
        fields::row(ui, label, |ui| {
            let number = fields::Number {
                range,
                speed: 0.1,
                ..fields::Number::default()
            }
            .unit(unit);
            let name = format!("Hills {label}");
            fields::number_box(ui, &name, value, &number, f32::INFINITY);
        });
    }
    if widgets::plain(ui, "Make hills").clicked() {
        ground.roll(brush.hills[0], brush.hills[1], brush.seed);
        brush.seed = brush.seed.wrapping_add(1);
        rows.step("ground");
    }
    widgets::sentence(ui, "Others each time. They take the place of what's there.");
}

impl Editor {
    /// The Ground card of what's picked. Whether a field's held.
    pub(super) fn ground_card3(
        &mut self,
        ui: &mut egui::Ui,
        picked: &Picked,
        now: &mut In3d,
    ) -> bool {
        let materials = self.made_of_choices();
        let has_body = now.body.is_some();
        let Some(ground) = now.ground.as_deref_mut() else {
            return false;
        };
        let mut rows = Rows::new(&mut self.pending, picked);
        let brush = &mut self.brush3;
        let remove = std::cell::Cell::new(false);
        fields::card_folding(
            ui,
            "Ground",
            |ui| {
                if widgets::menu_row(ui, "Remove the ground", "").clicked() {
                    remove.set(true);
                    ui.close();
                }
            },
            |ui| {
                if has_body {
                    let words = "Ground stands still: with a Body it isn't solid.";
                    widgets::sentence(ui, words);
                }
                ground_rows(ui, &mut rows, ground, brush, &materials);
            },
        );
        let holding = rows.holding();
        if remove.get() {
            now.ground = None;
            self.pending.step = Some(picked.change("ground"));
        }
        holding
    }

    /// Adds level ground round the middle of the level.
    pub(super) fn add_ground3(&mut self) {
        let made = In3d {
            ground: Some(Box::default()),
            collider: Some(Collider3::default()),
            ..In3d::default()
        };
        self.add3("Ground", "Add ground", made);
        self.brush3.does = Some(Does::Raise);
    }

    /// Whose ground the brush goes over: the one picked, while there's a brush
    /// in hand.
    pub(super) fn brushed3(&self) -> Option<EntityId> {
        let [one] = self.selection.ids() else {
            return None;
        };
        self.brush3.does?;
        let entity = self.world.get(*one)?;
        let has = entity.in3d.as_deref()?.ground.is_some();
        (has && !entity.in_copy && self.game.is_none()).then_some(*one)
    }

    /// Where the window point `at` is on the ground `id`, from its place, and
    /// how high.
    fn on_ground3(&self, id: EntityId, view: &View3, at: egui::Pos2) -> Option<V3> {
        let place = self.world.place3(id)?;
        let (from, way) = view.line(at);
        let ground = self.world.in3d(id)?.ground.as_deref()?;
        let size = place.size.max(f32::EPSILON);
        let (from, way) = (place.into_own(from), place.turn.back(way).map(|v| v / size));
        let met = ground.meets(from, way, 1.0e4)?;
        Some(game::in3d::along(from, way, met.far))
    }

    /// The left button held over ground with a brush in hand. Whether the mouse
    /// is the brush's now.
    pub(super) fn brush_ground3(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &View3,
    ) -> bool {
        let Some(id) = self.brushed3() else {
            self.brush3.stroke = None;
            return false;
        };
        let down = response.is_pointer_button_down_on()
            && ui.input(|i| i.pointer.button_down(PointerButton::Primary) && !i.modifiers.alt);
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) && !down {
            self.brush3.does = None;
            return true;
        }
        if !down {
            self.end_stroke3();
            return response.hovered() && !ui.input(|i| i.pointer.any_down());
        }
        let at = ui.input(|i| i.pointer.latest_pos());
        if let Some(place) = at.and_then(|at| self.on_ground3(id, view, at)) {
            let seconds = ui.input(|i| i.stable_dt).min(0.05);
            let (other, smooths) = ui.input(|i| (i.modifiers.shift, i.modifiers.command));
            self.stroke3(id, place, seconds, other, smooths);
        }
        ui.ctx().request_repaint();
        true
    }

    /// Lifts the brush off the ground: a step to undo, if anything changed.
    pub(super) fn end_stroke3(&mut self) {
        let Some((id, _, true)) = self.brush3.stroke.take() else {
            return;
        };
        let what = match self.brush3.does {
            Some(Does::Paint) => "Paint",
            Some(Does::Hole) => "Cut",
            _ => "Shape",
        };
        let step = super::selection::step_name(&self.world, what, &[id]);
        self.commit(&step);
        self.message = Some(step);
    }

    /// Goes over the ground `id` at a place for so many seconds: `other` for
    /// the other way round, `smooths` for evening it out.
    fn stroke3(&mut self, id: EntityId, at: V3, seconds: f32, other: bool, smooths: bool) {
        let brush = &mut self.brush3;
        let Some(does) = brush.does else {
            return;
        };
        let began = match brush.stroke {
            Some((whose, began, _)) if whose == id => began,
            _ => at[1],
        };
        let up = brush.strong * seconds;
        let quick = (brush.strong * 4.0 * seconds).min(1.0);
        let does = match does {
            Does::Raise | Does::Lower | Does::Level if smooths => Brush::Smooth(quick),
            Does::Raise | Does::Lower => Brush::Raise(if (does == Does::Raise) == other {
                -up
            } else {
                up
            }),
            Does::Smooth => Brush::Smooth(quick),
            Does::Level => Brush::Level(began, quick),
            Does::Paint => Brush::Paint(brush.earth),
            Does::Hole => Brush::Hole(!other),
        };
        let wide = brush.wide;
        let is = self.world.get_mut(id).and_then(|e| e.in3d.as_deref_mut());
        let ground = is.and_then(|is| is.ground.as_deref_mut());
        let was = ground.as_deref().cloned();
        let changed = ground.is_some_and(|ground| ground.brush([at[0], at[2]], wide, does));
        if let Some(was) = was.filter(|_| changed) {
            self.carry_on_ground3(id, &was);
        }
        let was = self.brush3.stroke.is_some_and(|(_, _, changed)| changed);
        self.brush3.stroke = Some((id, began, was || changed));
    }

    /// Takes what stood on the ground `id` as it `was` up or down with it.
    pub(super) fn carry_on_ground3(&mut self, id: EntityId, was: &Ground3) {
        let Some(place) = self.world.place3(id) else {
            return;
        };
        let now = self.world.in3d(id).and_then(|is| is.ground.clone());
        let Some(now) = now else {
            return;
        };
        let tops: Vec<EntityId> = (self.world.iter())
            .filter(|(other, e)| *other != id && e.in3d.is_some() && e.parent().is_none())
            .map(|(other, _)| other)
            .collect();
        for other in tops {
            // On nothing, it stands where it says.
            let Some(stands) = self.world.in3d(other).map(|is| is.position) else {
                continue;
            };
            let [x, y, z] = place.into_own(stands);
            let Some(((old, _), (new, _))) = was.at(x, z).zip(now.at(x, z)) else {
                continue;
            };
            if old != new && (y - old).abs() * place.size < STANDS_ON {
                let Some(stands) = self.world.place3(other) else {
                    continue;
                };
                let at = place.point([x, y + new - old, z]);
                self.world.put3(other, &game::in3d::Place3 { at, ..stands });
            }
        }
    }

    /// The ring that shows how far the brush reaches, lying on the ground under
    /// the mouse.
    pub(super) fn draw_brush3(&self, ui: &egui::Ui, painter: &egui::Painter, view: &View3) {
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let pointer = pointer.filter(|at| view.picture.contains(*at));
        let Some((id, at)) = self.brushed3().zip(pointer) else {
            return;
        };
        let place = self.world.place3(id);
        let ground = self.world.in3d(id).and_then(|is| is.ground.as_deref());
        let (Some(place), Some(ground), Some(on)) = (place, ground, self.on_ground3(id, view, at))
        else {
            return;
        };
        for (share, ink) in [
            (1.0, colour::PIVOT),
            (0.5, colour::PIVOT.gamma_multiply(0.5)),
        ] {
            let spot = |n: usize| {
                let turn = std::f32::consts::TAU * n as f32 / RING as f32;
                let wide = self.brush3.wide * share;
                let (x, z) = (on[0] + wide * turn.cos(), on[2] + wide * turn.sin());
                let up = ground.at(x, z)?.0;
                Some(place.point([x, up + 0.02, z]))
            };
            for n in 0..RING {
                if let Some((a, b)) = spot(n).zip(spot(n + 1)) {
                    line3(painter, view, [a, b], ink);
                }
            }
        }
    }
}

/// The pieces of ground on the graphics card, each made again only when it
/// changes.
#[derive(Debug, Default)]
pub(super) struct GroundsOnCard {
    known: BTreeMap<EntityId, (Ground3, Vec<Option<MeshId>>)>,
}

impl GroundsOnCard {
    /// The pieces of the ground `id`, to draw.
    pub(super) fn pieces(&self, id: EntityId) -> impl Iterator<Item = MeshId> + '_ {
        let known = self.known.get(&id).into_iter();
        known.flat_map(|(_, pieces)| pieces.iter().copied().flatten())
    }

    /// Has them as `world` has its ground: whether any was made again.
    pub(super) fn follow(
        &mut self,
        gpu: &egui_wgpu::RenderState,
        solids: &mut Solids,
        world: &World,
    ) -> bool {
        let mut any = false;
        let shown = world.having(Kind::Ground3);
        self.known.retain(|id, (_, pieces)| {
            let stays = shown.contains(id);
            if !stays {
                pieces.drain(..).flatten().for_each(|m| solids.forget(m));
            }
            stays
        });
        for id in shown {
            let Some(ground) = world.in3d(id).and_then(|is| is.ground.as_deref()) else {
                continue;
            };
            let (was, pieces) = match self.known.get_mut(&id) {
                Some((was, pieces)) => (Some(was), pieces),
                None => {
                    let made = self.known.entry(id);
                    let made = made.or_insert((ground.clone(), Vec::new()));
                    (None, &mut made.1)
                }
            };
            let is_other = |was: &Option<&mut Ground3>, n: usize| {
                was.as_ref().is_none_or(|was| !ground.is_same_piece(was, n))
            };
            for mesh in pieces.drain(ground.count().min(pieces.len())..).flatten() {
                solids.forget(mesh);
            }
            pieces.resize(ground.count(), None);
            for (n, piece) in pieces.iter_mut().enumerate() {
                if is_other(&was, n) {
                    any = true;
                    *piece = piece_mesh(gpu, solids, (ground, n), piece.take());
                }
            }
            if let Some(was) = was {
                *was = ground.clone();
            }
        }
        any
    }
}

/// Puts the piece `which` of `ground` on the graphics card, in the place of what it
/// `was` there.
fn piece_mesh(
    gpu: &egui_wgpu::RenderState,
    solids: &mut Solids,
    (ground, which): (&Ground3, usize),
    was: Option<MeshId>,
) -> Option<MeshId> {
    let (made, colours) = ground.drawn(which);
    let corners = made.corners.iter().zip(&colours);
    let corners = corners.map(|((at, out), [r, g, b])| Corner {
        at: *at,
        out: *out,
        colour: [*r, *g, *b, 1.0].map(|v| (v * 255.0).round() as u8),
        on: [0.0; 2],
    });
    let mesh = Mesh {
        corners: corners.collect(),
        triangles: made.each.clone(),
        holds: Vec::new(),
        skin: None,
    };
    match was {
        Some(was) => solids.change_mesh(&gpu.device, &gpu.queue, was, &mesh),
        None => solids.add_mesh(&gpu.device, &gpu.queue, &mesh),
    }
}

#[cfg(test)]
#[path = "ground_card3d_tests.rs"]
mod tests;
