//! Lining up what's picked: by an edge or the middle, or spread so the gaps
//! between are even. By what's seen of each (its picture, its tiles), so
//! things of different sizes line up as they look.

use super::commands::Command;
use super::{Editor, selection};
use crate::ui::fields;
use crate::ui::icons::Icon;
use eframe::egui::{self, vec2};
use game::grid::Area;
use game::world::EntityId;

/// A way to line things up, or to spread them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Align {
    Left,
    Centre,
    Right,
    Top,
    Middle,
    Bottom,
    SpreadAcross,
    SpreadUp,
}

impl Align {
    /// Lining up, then spreading, in the order they're shown.
    const LINING: [Self; 6] = [
        Self::Left,
        Self::Centre,
        Self::Right,
        Self::Top,
        Self::Middle,
        Self::Bottom,
    ];
    const SPREADING: [Self; 2] = [Self::SpreadAcross, Self::SpreadUp];

    /// What it does, as its button and the search say it.
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Left => "Align left edges",
            Self::Centre => "Align centres, one above another",
            Self::Right => "Align right edges",
            Self::Top => "Align tops",
            Self::Middle => "Align middles, side by side",
            Self::Bottom => "Align bottoms",
            Self::SpreadAcross => "Spread evenly across",
            Self::SpreadUp => "Spread evenly up",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Left => Icon::AlignLeft,
            Self::Centre => Icon::AlignCentre,
            Self::Right => Icon::AlignRight,
            Self::Top => Icon::AlignTop,
            Self::Middle => Icon::AlignMiddle,
            Self::Bottom => Icon::AlignBottom,
            Self::SpreadAcross => Icon::SpreadAcross,
            Self::SpreadUp => Icon::SpreadUp,
        }
    }

    /// The axis it moves things along: 0 across, 1 up.
    fn axis(self) -> usize {
        match self {
            Self::Left | Self::Centre | Self::Right | Self::SpreadAcross => 0,
            Self::Top | Self::Middle | Self::Bottom | Self::SpreadUp => 1,
        }
    }

    /// The fewest things it does anything to.
    fn fewest(self) -> usize {
        if Self::SPREADING.contains(&self) {
            3
        } else {
            2
        }
    }
}

/// How far each of `boxes` moves along `align`'s axis, in their order.
/// Lined up to the edge, or the middle, of the box round them all; spread,
/// the two furthest apart stay and the gaps between them all become even.
fn moves(align: Align, boxes: &[Area]) -> Vec<f32> {
    let n = align.axis();
    if boxes.len() < align.fewest() {
        return vec![0.0; boxes.len()];
    }
    let least = boxes.iter().map(|b| b[0][n]).fold(f32::INFINITY, f32::min);
    let most = boxes
        .iter()
        .map(|b| b[1][n])
        .fold(f32::NEG_INFINITY, f32::max);
    let middle = |b: &Area| (b[0][n] + b[1][n]) / 2.0;
    match align {
        Align::Left | Align::Bottom => boxes.iter().map(|b| least - b[0][n]).collect(),
        Align::Right | Align::Top => boxes.iter().map(|b| most - b[1][n]).collect(),
        Align::Centre | Align::Middle => boxes
            .iter()
            .map(|b| (least + most) / 2.0 - middle(b))
            .collect(),
        Align::SpreadAcross | Align::SpreadUp => {
            let mut order: Vec<usize> = (0..boxes.len()).collect();
            order.sort_by(|a, b| middle(&boxes[*a]).total_cmp(&middle(&boxes[*b])));
            let (first, last) = (order[0], order[order.len() - 1]);
            let size = |b: &Area| b[1][n] - b[0][n];
            let filled: f32 = boxes.iter().map(size).sum();
            let room = boxes[last][1][n] - boxes[first][0][n];
            let gap = (room - filled) / (boxes.len() - 1) as f32;
            let mut moved = vec![0.0; boxes.len()];
            let mut at = boxes[first][0][n];
            for k in order {
                moved[k] = at - boxes[k][0][n];
                at += size(&boxes[k]) + gap;
            }
            moved
        }
    }
}

/// The Transform card's Align and Spread rows for `count` things picked;
/// the one clicked.
pub(super) fn align_rows(ui: &mut egui::Ui, count: usize) -> Option<Align> {
    let mut asked = None;
    let rows: [(&str, &[Align]); 2] = [("Align", &Align::LINING), ("Spread", &Align::SPREADING)];
    for (label, offered) in rows {
        fields::row(ui, label, |ui| {
            ui.spacing_mut().item_spacing = vec2(2.0, 0.0);
            for align in offered {
                ui.add_enabled_ui(count >= align.fewest(), |ui| {
                    if fields::icon_button(ui, align.icon(), align.name()).clicked() {
                        asked = Some(*align);
                    }
                });
            }
        });
    }
    asked
}

/// Every way, as the search's commands.
pub(super) const fn command(align: Align) -> (Command, &'static str, &'static str) {
    (Command::Align(align), align.name(), "")
}

impl Editor {
    /// The box in the world of what's seen of entity `id`: its picture and
    /// its tiles; for one with neither, of its children, if they show any.
    fn seen_box(&self, id: EntityId) -> Option<Area> {
        let entity = self.world.get(id)?;
        let placed = self.world.world_transform(id)?;
        let look = self.look_units(id).map(|[w, h]| {
            let [across, up] = entity.look.as_ref().map_or([1.0, 1.0], |l| l.stretch);
            let half = w * across / 2.0;
            game::grid::around(&placed, [[-half, 0.0], [half, h * up]])
        });
        let tiles = entity
            .tiles
            .as_deref()
            .and_then(|map| game::tiles::painted_area(map, &placed, self.pixels.per_unit));
        let own = look.into_iter().chain(tiles).reduce(joined);
        own.or_else(|| {
            let children = entity.children().iter();
            children.filter_map(|c| self.seen_box(*c)).reduce(joined)
        })
    }

    /// Lines up or spreads what's picked, in whole pixels of the game's: one
    /// undo step.
    pub(super) fn align(&mut self, align: Align) {
        let ids: Vec<EntityId> = selection::tops(&self.world, self.selection.ids())
            .into_iter()
            .filter(|id| !self.world.get(*id).is_some_and(|e| e.in_copy))
            .collect();
        if ids.len() < align.fewest() {
            self.message = Some(format!(
                "{}: pick at least {} things first",
                align.name(),
                align.fewest()
            ));
            return;
        }
        let (ids, boxes): (Vec<EntityId>, Vec<Area>) = ids
            .into_iter()
            .filter_map(|id| {
                // One with nothing to see lines up by where it stands.
                let place = || self.world.world_transform(id).map(|t| [t.position; 2]);
                Some((id, self.seen_box(id).or_else(place)?))
            })
            .unzip();
        let pixel = 1.0 / self.pixels.per_unit.max(f32::EPSILON);
        for (id, by) in ids.iter().zip(moves(align, &boxes)) {
            let mut step = [0.0; 2];
            step[align.axis()] = (by / pixel).round() * pixel;
            let local = selection::into_parent(&self.world, *id, step);
            if step != [0.0; 2]
                && local.iter().all(|v| v.is_finite())
                && let Some(place) = self.world.place_mut(*id)
            {
                place.position = [place.position[0] + local[0], place.position[1] + local[1]];
            }
        }
        let step = format!("{}: {} entities", align.name(), ids.len());
        self.commit(&step);
        self.message = Some(step);
    }
}

/// The box round two.
fn joined(a: Area, b: Area) -> Area {
    [
        [a[0][0].min(b[0][0]), a[0][1].min(b[0][1])],
        [a[1][0].max(b[1][0]), a[1][1].max(b[1][1])],
    ]
}

#[cfg(test)]
#[path = "aligning_tests.rs"]
mod tests;
