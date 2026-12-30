//! What lies along a line in a 3D level: the list of it, and how the one that's picked
//! there is.

use super::Editor;
use super::cards3d::colour_field;
use super::properties::Picked;
use super::solid_cards3d::Rows;
use super::view3d::View3;
use crate::ui::fields::{self, Number};
use crate::ui::frame;
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size};
use crate::ui::widgets;
use eframe::egui::{self, Rect, pos2, vec2};
use game::in3d::In3d;
use game::laid3::{Along3, Runs3};
use game::lines3::{Line3, MOST_ALONG};

/// The list of what lies along a line: which is picked, and the one being renamed.
#[derive(Debug, Clone, Default)]
pub(super) struct LineList {
    picked: usize,
    renaming: Option<(usize, String, bool)>,
}

/// One of them, dragged to another place in its list.
#[derive(Clone, Copy)]
struct DraggedAlong(usize);

/// What the list asked for.
enum Asked {
    Rename(usize),
    Renamed(usize, String),
    Duplicate(usize),
    Delete(usize),
    /// To before another, or the end.
    Move(usize, usize),
}

/// How far left what lies along `line` reaches, from the line: none of it's to the right.
fn left_of(line: &Line3) -> f32 {
    let each = line.along.iter();
    let each = each.map(|own| own.beside[0] - 0.5 * own.size[0]);
    each.fold(None, |least: Option<f32>, v| {
        Some(least.map_or(v, |least| least.min(v)))
    })
    .unwrap_or(0.0)
}

fn icon_of(is: Runs3) -> Icon {
    match is {
        Runs3::Road => Icon::Ramp,
        Runs3::Wall => Icon::Walls,
        Runs3::Pipe => Icon::Pillar,
    }
}

/// `base`, or with the next number none along `line` has.
fn free_among(line: &Line3, base: &str) -> String {
    game::names::free_with(base, "", |name| {
        line.along.iter().any(|own| own.name == name)
    })
}

fn list(ui: &mut egui::Ui, list: &mut LineList, line: &Line3) -> Option<Asked> {
    let mut asked = None;
    let mut spots: Vec<Rect> = Vec::new();
    for (n, own) in line.along.iter().enumerate() {
        let renaming = list.renaming.as_mut().filter(|(which, ..)| *which == n);
        let shown = if renaming.is_some() { "" } else { &own.name };
        let (rect, response) = frame::list_row_sensing(
            ui,
            Some((icon_of(own.is), colour::TEXT_LABEL)),
            shown,
            "bends with it",
            0,
            list.picked == n,
            egui::Sense::click_and_drag(),
        );
        spots.push(rect);
        if let Some((_, typed, first)) = renaming {
            let left = rect.left() + size::ROW_PAD + size::ICON_SMALL + 1.0;
            let min = pos2(left, rect.top() + 1.0);
            let field = Rect::from_min_max(min, rect.max - vec2(size::GAP, 1.0));
            let id = egui::Id::new(("rename along a line", n));
            let answer = fields::rename_in(ui, field, id, &own.name, typed, *first);
            *first = false;
            match answer {
                fields::Renamed::Typing => {}
                fields::Renamed::Leave => list.renaming = None,
                fields::Renamed::Keep(name) => {
                    list.renaming = None;
                    asked = Some(Asked::Renamed(n, name));
                }
            }
            continue;
        }
        if response.clicked() || response.secondary_clicked() {
            list.picked = n;
        }
        if response.drag_started() {
            egui::DragAndDrop::set_payload(ui.ctx(), DraggedAlong(n));
        }
        if response.double_clicked() {
            asked = Some(Asked::Rename(n));
        }
        response.context_menu(|ui| {
            ui.set_width(size::FILE_MENU_W);
            ui.spacing_mut().item_spacing.y = 0.0;
            if widgets::menu_row(ui, "Rename", "").clicked() {
                asked = Some(Asked::Rename(n));
                ui.close();
            }
            if widgets::menu_row(ui, "Duplicate", "").clicked() {
                asked = Some(Asked::Duplicate(n));
                ui.close();
            }
            widgets::menu_line(ui);
            if widgets::menu_row(ui, "Delete", "").clicked() {
                asked = Some(Asked::Delete(n));
                ui.close();
            }
        });
    }
    let held = egui::DragAndDrop::payload::<DraggedAlong>(ui.ctx());
    let at = ui.input(|i| i.pointer.latest_pos());
    if let (Some(held), Some(at), Some(first), Some(last)) = (held, at, spots.first(), spots.last())
        && Rect::from_min_max(first.min, last.max)
            .expand(4.0)
            .contains(at)
    {
        let before = spots.iter().position(|spot| at.y < spot.center().y);
        let y = before.map_or(last.bottom(), |n| spots[n].top());
        let ink = egui::Stroke::new(2.0, colour::ACCENT);
        ui.painter().hline(first.x_range(), y, ink);
        if ui.input(|i| i.pointer.any_released()) {
            egui::DragAndDrop::clear_payload(ui.ctx());
            asked = Some(Asked::Move(held.0, before.unwrap_or(spots.len())));
        }
    }
    asked
}

/// Does what the list asked for: what was done, if it's a step to undo.
fn answer(list: &mut LineList, line: &mut Line3, asked: Asked) -> Option<&'static str> {
    match asked {
        Asked::Rename(n) => {
            let name = line.along.get(n)?.name.clone();
            list.renaming = Some((n, name, true));
            None
        }
        Asked::Renamed(n, name) => {
            let own = line.along.get_mut(n)?;
            if own.name == name {
                return None;
            }
            own.name = name;
            Some("shape's name")
        }
        Asked::Duplicate(n) => {
            let mut own = line.along.get(n)?.clone();
            own.name = free_among(line, &own.name);
            // Beside it, not in it.
            own.beside[0] += own.size[0];
            line.along.insert(n + 1, own);
            list.picked = n + 1;
            Some("shapes")
        }
        Asked::Delete(n) => {
            line.along.remove(n);
            list.picked = list.picked.min(line.along.len().saturating_sub(1));
            Some("shapes")
        }
        Asked::Move(n, before) => {
            let to = if before > n { before - 1 } else { before };
            if to == n {
                return None;
            }
            let own = line.along.remove(n);
            line.along.insert(to, own);
            list.picked = to;
            Some("shapes' order")
        }
    }
}

/// The rows of one of them.
fn thing_rows(
    ui: &mut egui::Ui,
    rows: &mut Rows<'_>,
    own: &mut Along3,
    materials: &[(String, String)],
) {
    fields::row(ui, "Shape", |ui| {
        let choices = Runs3::ALL.map(|is| (is, is.name()));
        let before = own.is;
        if widgets::segmented(ui, "Shape", &mut own.is, &choices) && before != own.is {
            if own.size == before.size() {
                own.size = own.is.size();
            }
            rows.step("shapes");
        }
    });
    let mut pair =
        |ui: &mut egui::Ui, label: &str, names: [&str; 2], both: &mut [f32; 2], least| {
            fields::row(ui, label, |ui| {
                let width = fields::share_of(ui, 2);
                for (name, value) in names.into_iter().zip(both) {
                    let number = Number {
                        range: least..=1_000.0,
                        speed: 0.01,
                        ..Number::default()
                    };
                    let r = fields::number_box(ui, name, value, &number.unit(" m"), width);
                    rows.note(&r.on_hover_text(name), "shapes");
                }
            });
        };
    pair(ui, "Measures", ["Wide", "High"], &mut own.size, 0.001);
    let beside = ["To the right of the line", "Up from the line"];
    pair(ui, "Beside", beside, &mut own.beside, -1_000.0);
    let mut wears = own.material.clone();
    super::materials::file_row(ui, "Material", &mut wears, materials);
    if wears != own.material {
        own.wear(&wears);
        rows.step("shapes");
    }
    fields::row(ui, "Colour", |ui| {
        let held = colour_field(ui, "Colour along the line", &mut own.colour, false, || {
            rows.step("shapes");
        });
        rows.hold(held);
    });
    let mut check = |ui: &mut egui::Ui, label: &str, words: &str, no: &mut bool| {
        fields::row(ui, label, |ui| {
            let mut yes = !*no;
            let r = fields::checkbox_words(ui, label, words, &mut yes);
            *no = !yes;
            rows.note(&r, "shapes");
        });
    };
    check(ui, "Solid", "As it looks", &mut own.not_solid);
    check(ui, "Shadow", "Throws one", &mut own.no_shadow);
}

impl Editor {
    /// A material let go over what lies along a line: that's made of it. Whether it was.
    pub(super) fn drop_on_line3(&mut self, view: &View3, at: egui::Pos2, key: &str) -> bool {
        let (from, way) = view.line(at);
        let met = self.world.met3(from, way, None);
        let line = met.and_then(|met| {
            let line = self.world.in3d(met.id)?.line.as_deref()?.clone();
            Some((met.id, line, self.world.place3(met.id)?))
        });
        let Some((id, mut line, place)) = line else {
            return false;
        };
        let n = line.laid().met(place.into_own(from), place.turn.back(way));
        let Some(own) = n.and_then(|n| line.along.get_mut(n)) else {
            return false;
        };
        own.wear(key);
        let is = self.world.get_mut(id).and_then(|e| e.in3d.as_deref_mut());
        if let Some(is) = is {
            is.line = Some(Box::new(line));
        }
        let step = super::selection::step_name(&self.world, "Change what's along", &[id]);
        self.commit(&step);
        self.message = Some(step);
        true
    }

    /// The cards of a line that's picked: what lies along it, and the one picked in that
    /// list. Whether a field's held.
    pub(super) fn line_cards3(
        &mut self,
        ui: &mut egui::Ui,
        picked: &Picked,
        now: &mut In3d,
    ) -> bool {
        let materials = self.material_file_choices();
        let has_body = now.body.is_some();
        let Some(line) = now.line.as_deref_mut() else {
            return false;
        };
        let mut rows = Rows::new(&mut self.pending, picked);
        let state = &mut self.line_list;
        state.picked = state.picked.min(line.along.len().saturating_sub(1));
        let remove = std::cell::Cell::new(false);
        fields::card_folding(
            ui,
            "Along the line",
            |ui| {
                if widgets::menu_row(ui, "Remove the line", "").clicked() {
                    remove.set(true);
                    ui.close();
                }
            },
            |ui| {
                if has_body {
                    let words = "A line stands still: with a Body it isn't solid.";
                    widgets::sentence(ui, words);
                }
                if line.along.is_empty() {
                    let words = "Nothing lies along it yet: add a road, a wall or a pipe, and it bends with the line.";
                    widgets::sentence(ui, words);
                }
                if let Some(asked) = list(ui, state, line)
                    && let Some(what) = answer(state, line, asked)
                {
                    rows.step(what);
                }
                let button = widgets::plain(ui, "+ A shape");
                egui::Popup::menu(&button).show(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.set_width(size::FILE_MENU_W);
                    let says = ["flat, to go along", "upright beside it", "round"];
                    for (is, says) in Runs3::ALL.into_iter().zip(says) {
                        if !widgets::menu_row(ui, is.name(), says).clicked() {
                            continue;
                        }
                        ui.close();
                        if line.along.len() < MOST_ALONG {
                            let mut own = Along3::new(is);
                            if is != Runs3::Road && !line.along.is_empty() {
                                // Beside what's there, to the left of it.
                                own.beside[0] = left_of(line) - 0.5 * own.size[0];
                            }
                            own.name = free_among(line, is.name());
                            line.along.push(own);
                            state.picked = line.along.len() - 1;
                            rows.step("shapes");
                        }
                    }
                });
            },
        );
        if let Some(own) = line.along.get_mut(state.picked) {
            let title = own.name.clone();
            fields::card(ui, &title, |ui| {
                thing_rows(ui, &mut rows, own, &materials);
            });
        }
        let holding = rows.holding();
        if remove.get() {
            now.line = None;
            self.pending.step = Some(picked.change("line"));
        }
        holding
    }
}
