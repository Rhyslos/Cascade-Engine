//! Draw order in the editor: the project's draw layers in File › Project
//! settings › Rendering › Draw layers (front at the top, each renamed in
//! place, sorted by where things stand or not, moved up and down, made
//! the default, deleted, and + Add layer), an entity's Draw order card in
//! Properties (`draw_card`), the entity menu's Bring to front, Bring
//! forward, Send backward and Send to back (`restack`), the sort line in
//! the view, and Problems for a draw layer the project hasn't. The layers
//! are kept in the project file; an entity's draw settings in its level.

use super::Editor;
use super::problems::{Cause, Problem, Weight};
use crate::ui::fields::{self, Number, Renamed};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align, Align2, Layout, Ui, vec2};
use game::drawing::{Draw, DrawLayer, Drawing, MOST_LAYERS};
use game::world::{EntityId, World};

/// Project settings › Draw layers' own state: the layer being renamed, as
/// typed.
#[derive(Debug, Default)]
pub(crate) struct DrawLayersPage {
    renaming: Option<(String, String, bool)>,
}

/// A move in the draw order, from the entity menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Restack {
    /// In front of everything else on its layer.
    ToFront,
    /// One order further forward.
    Forward,
    /// One order further back.
    Backward,
    /// Behind everything else on its layer.
    ToBack,
}

impl Restack {
    /// Every move, as the menu lists them.
    pub(crate) const ALL: [Restack; 4] = [
        Restack::ToFront,
        Restack::Forward,
        Restack::Backward,
        Restack::ToBack,
    ];

    /// Its words in the menu.
    pub(crate) fn words(self) -> &'static str {
        match self {
            Restack::ToFront => "Bring to front",
            Restack::Forward => "Bring forward",
            Restack::Backward => "Send backward",
            Restack::ToBack => "Send to back",
        }
    }
}

impl Editor {
    /// The project's draw layers, or the ready-made ones with no project.
    pub(super) fn project_drawing(&self) -> Drawing {
        self.project
            .as_ref()
            .map(|p| p.file.drawing())
            .unwrap_or_default()
    }

    /// Keeps `drawing` as the project's draw layers, in its file, and gives
    /// it to the level.
    fn set_project_drawing(&mut self, drawing: Drawing) {
        let Some(project) = &mut self.project else {
            return;
        };
        project.file.set_drawing(&drawing);
        if let Err(why) = project.save() {
            self.message = Some(format!("Couldn't keep the game's draw layers: {why}"));
        }
        self.keep_drawing();
    }

    /// Project settings › Draw layers: what they're for, + Add layer, and a
    /// row for each layer, the front one first.
    pub(super) fn draw_layers_tab(&mut self, ui: &mut Ui) {
        let room = vec2(
            size::SETTINGS_W.min(ui.available_width()),
            ui.available_height(),
        );
        ui.allocate_ui_with_layout(room, Layout::top_down(Align::Min), |ui| {
            widgets::sentence(
                ui,
                "What's drawn in front of what. A layer higher in the list is always in front of a lower one. On a layer sorted by where things stand, whoever stands lower on screen is in front, so a character walks behind a tree and in front of it again; on the others, things keep their order. Entities choose their layer and order in Properties › Draw order.",
            );
            ui.add_space(size::CARD_GAP);
            let bar = vec2(ui.available_width(), size::PAGE_BUTTON_H);
            ui.allocate_ui_with_layout(bar, Layout::right_to_left(Align::Center), |ui| {
                let drawing = self.project_drawing();
                if drawing.layers.len() < MOST_LAYERS
                    && widgets::primary(ui, "+ Add layer").clicked()
                {
                    self.add_draw_layer();
                }
            });
            ui.add_space(size::CARD_GAP);
            widgets::table_card(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let drawing = self.project_drawing();
                let count = drawing.layers.len();
                for (at, layer) in drawing.layers.iter().enumerate().rev() {
                    self.draw_layer_row(ui, &drawing, at, layer, count);
                }
            });
            ui.add_space(size::CARD_GAP);
            widgets::label(
                ui,
                "Front at the top, back at the bottom.",
                text::small(),
                colour::TEXT_META,
            );
        });
    }

    /// One layer's row: its name (a click renames it; Default after the
    /// default one), Sorted by where things stand, how many in the open
    /// level are on it, move up and down, and Delete; a right-click offers
    /// Make it the default.
    fn draw_layer_row(
        &mut self,
        ui: &mut Ui,
        drawing: &Drawing,
        at: usize,
        layer: &DrawLayer,
        count: usize,
    ) {
        let name = layer.name.as_str();
        let (row, response) = crate::ui::frame::table_row(ui, size::INPUT_ROW_H, name, false);
        let inside = row.shrink2(vec2(size::ROW_PAD, 0.0));
        let name_room = inside.with_max_x(inside.left() + inside.width() * 0.34);
        let renaming = self
            .draw_layers_page
            .renaming
            .clone()
            .filter(|(was, _, _)| was == name);
        if let Some((was, mut typed, first)) = renaming {
            let field = name_room.shrink2(vec2(0.0, (row.height() - size::FIELD_H) / 2.0));
            match fields::rename_in(
                ui,
                field,
                egui::Id::new(("draw layer", &was)),
                &was,
                &mut typed,
                first,
            ) {
                Renamed::Typing => self.draw_layers_page.renaming = Some((was, typed, false)),
                Renamed::Keep(now) => {
                    self.draw_layers_page.renaming = None;
                    self.rename_draw_layer(&was, &now);
                }
                Renamed::Leave => self.draw_layers_page.renaming = None,
            }
        } else {
            let shown = ui.painter().text(
                Align2::LEFT_CENTER.pos_in_rect(&name_room),
                Align2::LEFT_CENTER,
                name,
                text::row(),
                colour::TEXT_PRIMARY,
            );
            if at == drawing.default {
                let after = egui::pos2(shown.right() + size::ROW_GAP, row.center().y);
                ui.painter().text(
                    after,
                    Align2::LEFT_CENTER,
                    "Default",
                    text::small(),
                    colour::TEXT_META,
                );
            }
            if response.clicked() {
                self.draw_layers_page.renaming = Some((name.to_string(), name.to_string(), true));
            }
        }
        // Sorted by where things stand.
        let sort_room = egui::Rect::from_min_max(
            egui::pos2(name_room.right() + size::ROW_GAP, row.top()),
            egui::pos2(inside.left() + inside.width() * 0.72, row.bottom()),
        );
        let mut sorts = layer.by_feet;
        let mut at_sort = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(sort_room)
                .layout(Layout::left_to_right(Align::Center)),
        );
        if fields::checkbox_words(
            &mut at_sort,
            &format!("Sort {name} by where things stand"),
            "Sorted by where things stand",
            &mut sorts,
        )
        .changed()
        {
            let mut changed = drawing.clone();
            changed.layers[at].by_feet = sorts;
            self.set_project_drawing(changed);
        }
        // How many in the open level are on it.
        let on_it = self
            .world
            .iter()
            .filter(|(id, _)| self.world.draw_place(*id).is_some_and(|p| p.layer == at))
            .count();
        let count_room = egui::Rect::from_min_max(
            egui::pos2(sort_room.right(), row.top()),
            egui::pos2(inside.right() - 3.0 * size::ICON_BUTTON, row.bottom()),
        );
        widgets::words(
            ui,
            count_room,
            Align2::LEFT_CENTER,
            &format!("{on_it} here"),
            text::row(),
            colour::TEXT_META,
        );
        // Up, down and Delete.
        let button = |n: f32| {
            egui::Rect::from_center_size(
                egui::pos2(
                    inside.right() - size::ICON_BUTTON * (n + 0.5),
                    row.center().y,
                ),
                vec2(size::ICON_BUTTON, size::ICON_BUTTON),
            )
        };
        let mut up = ui.new_child(egui::UiBuilder::new().max_rect(button(2.0)));
        up.add_enabled_ui(at + 1 < count, |ui| {
            if fields::icon_button(ui, Icon::ChevronUp, &format!("Move {name} forward")).clicked() {
                self.move_draw_layer(at, at + 1);
            }
        });
        let mut down = ui.new_child(egui::UiBuilder::new().max_rect(button(1.0)));
        down.add_enabled_ui(at > 0, |ui| {
            if fields::icon_button(ui, Icon::ChevronDown, &format!("Move {name} back")).clicked() {
                self.move_draw_layer(at, at - 1);
            }
        });
        let mut bin = ui.new_child(egui::UiBuilder::new().max_rect(button(0.0)));
        bin.add_enabled_ui(count > 1, |ui| {
            if fields::icon_button(ui, Icon::Trash, &format!("Delete the draw layer {name}"))
                .clicked()
            {
                self.delete_draw_layer(name);
            }
        });
        response.context_menu(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_width(size::FILE_MENU_W);
            let default = at == drawing.default;
            if ui
                .add_enabled_ui(!default, |ui| {
                    widgets::menu_row(ui, "Make it the default", "")
                })
                .inner
                .clicked()
            {
                let mut changed = drawing.clone();
                changed.default = at;
                self.set_project_drawing(changed);
                ui.close();
            }
            if widgets::menu_row(ui, "Rename", "").clicked() {
                self.draw_layers_page.renaming = Some((name.to_string(), name.to_string(), true));
                ui.close();
            }
            if ui
                .add_enabled_ui(count > 1, |ui| widgets::menu_row(ui, "Delete", ""))
                .inner
                .clicked()
            {
                self.delete_draw_layer(name);
                ui.close();
            }
        });
    }

    /// Adds a new layer, "Layer" (or "Layer2" and on), in front of the
    /// others, and starts renaming it.
    fn add_draw_layer(&mut self) {
        let mut drawing = self.project_drawing();
        let name = (1..)
            .map(|n| {
                if n == 1 {
                    "Layer".to_string()
                } else {
                    format!("Layer{n}")
                }
            })
            .find(|n| drawing.find(n).is_none())
            .unwrap_or_default();
        drawing.layers.push(DrawLayer::new(&name, false));
        self.set_project_drawing(drawing);
        self.draw_layers_page.renaming = Some((name.clone(), name, true));
    }

    /// Renames the layer `was` to `name`, on the open level's entities too
    /// (one undo step), unless game code can't use the name or it's taken.
    fn rename_draw_layer(&mut self, was: &str, name: &str) {
        let mut drawing = self.project_drawing();
        if let Some(why) = draw_layer_name_trouble(&drawing, was, name) {
            self.message = Some(why);
            return;
        }
        let Some(at) = drawing.find(was) else {
            return;
        };
        drawing.layers[at].name = name.to_string();
        self.set_project_drawing(drawing);
        if game::drawing::rename_layer(&mut self.world, was, Some(name)) {
            self.commit(&format!("Rename draw layer {was} to {name}"));
        }
        self.message = Some(format!("Renamed the draw layer {was} to {name}"));
    }

    /// Deletes the layer `name`: what the open level put on it goes to the
    /// default layer (one undo step). The default moves to the layer that
    /// was behind it, or the one in front.
    fn delete_draw_layer(&mut self, name: &str) {
        let mut drawing = self.project_drawing();
        let Some(at) = drawing.find(name) else {
            return;
        };
        if drawing.layers.len() < 2 {
            return;
        }
        drawing.layers.remove(at);
        if drawing.default > at || (drawing.default == at && at > 0) {
            drawing.default -= 1;
        }
        self.set_project_drawing(drawing);
        if game::drawing::rename_layer(&mut self.world, name, None) {
            self.commit(&format!("Delete draw layer {name}"));
        }
        self.message = Some(format!(
            "Deleted the draw layer {name}: what was on it is on the default layer"
        ));
    }

    /// Moves the layer at `from` to `to`, the default staying the same
    /// layer.
    fn move_draw_layer(&mut self, from: usize, to: usize) {
        let mut drawing = self.project_drawing();
        if from >= drawing.layers.len() || to >= drawing.layers.len() {
            return;
        }
        let default = drawing.default_name().to_string();
        let layer = drawing.layers.remove(from);
        drawing.layers.insert(to, layer);
        drawing.default = drawing.find(&default).unwrap_or(0);
        self.set_project_drawing(drawing);
    }

    /// Makes the entity `id` a background filling the game's frame: its
    /// picture centred on the active camera (or the middle of the world),
    /// sized to cover the whole frame, and on the back draw layer when it
    /// had none of its own. One undo step.
    pub(super) fn fill_frame(&mut self, id: EntityId) {
        let Some(units) = self.look_units(id) else {
            self.message =
                Some("Give it a picture first: then it can fill the game's frame.".to_string());
            return;
        };
        if units[0] <= 0.0 || units[1] <= 0.0 {
            return;
        }
        let per_unit = self.pixels.per_unit.max(1.0);
        let [w, h] = self.pixels.resolution;
        let frame = [w as f32 / per_unit, h as f32 / per_unit];
        let centre = self
            .world
            .active_camera()
            .and_then(|c| self.world.world_transform(c))
            .map_or([0.0, 0.0], |t| t.position);
        let size = (frame[0] / units[0]).max(frame[1] / units[1]);
        let back = self.world.drawing().layers.first().map(|l| l.name.clone());
        let name = self
            .world
            .get(id)
            .map(|e| e.name.clone())
            .unwrap_or_default();
        let has_parent = self.world.get(id).and_then(|e| e.parent()).is_some();
        let parent_at = if has_parent {
            self.world
                .get(id)
                .and_then(|e| e.parent())
                .and_then(|p| self.world.world_transform(p))
        } else {
            None
        };
        // Its feet, the middle of its picture's bottom edge, half its
        // height below the frame's middle; in its parent's terms for a child.
        let feet = [centre[0], centre[1] - units[1] * size / 2.0];
        let Some(place) = self.world.place_mut(id) else {
            return;
        };
        match parent_at {
            Some(parent) => {
                let scale = parent.scale.max(f32::EPSILON);
                let (sin, cos) = (-parent.rotation).sin_cos();
                let d = [
                    (feet[0] - parent.position[0]) / scale,
                    (feet[1] - parent.position[1]) / scale,
                ];
                place.position = [d[0] * cos - d[1] * sin, d[0] * sin + d[1] * cos];
                place.scale = size / scale;
            }
            None => {
                place.position = feet;
                place.scale = size;
            }
        }
        place.rotation = 0.0;
        if let Some(entity) = self.world.state_mut(id)
            && entity.draw.as_deref().is_none_or(|d| d.layer.is_none())
            && let Some(back) = back
        {
            let draw = entity.draw.get_or_insert_with(Box::default);
            draw.layer = Some(back);
        }
        self.commit(&format!("Fill the game's frame with {name}"));
        self.message = Some(format!("{name} fills the game's frame"));
    }

    /// Moves the picked entities in the draw order: in front of or behind
    /// everything else on their layer, or one order further, as one undo
    /// step.
    pub(super) fn restack(&mut self, how: Restack) {
        let picked: Vec<EntityId> = self.selection.ids().to_vec();
        if picked.is_empty() {
            return;
        }
        let mut moved = 0;
        for id in &picked {
            let Some(place) = self.world.draw_place(*id) else {
                continue;
            };
            let others = self.world.orders_on(place.layer, *id);
            let order = match how {
                Restack::ToFront => {
                    others.map_or(place.order, |(_, high)| (high + 1).max(place.order))
                }
                Restack::ToBack => {
                    others.map_or(place.order, |(low, _)| (low - 1).min(place.order))
                }
                Restack::Forward => place.order + 1,
                Restack::Backward => place.order - 1,
            }
            .clamp(*game::drawing::ORDERS.start(), *game::drawing::ORDERS.end());
            let Some(entity) = self.world.state_mut(*id) else {
                continue;
            };
            let draw = entity.draw.get_or_insert_with(Box::default);
            if draw.order != order {
                draw.order = order;
                moved += 1;
            }
            if draw.is_plain() {
                entity.draw = None;
            }
        }
        if moved > 0 {
            let what = match picked.as_slice() {
                [one] => self
                    .world
                    .get(*one)
                    .map(|e| e.name.clone())
                    .unwrap_or_default(),
                many => format!("{} entities", many.len()),
            };
            self.commit(&format!("{} {what}", how.words()));
            self.message = Some(format!("{}: {what}", how.words()));
        } else {
            self.message = Some(format!("{}: it's there already", how.words()));
        }
    }
}

/// Whether `entity` draws anything a draw order could move: a look, a
/// tile map, a skeleton or an effect.
pub(super) fn draws(entity: &game::world::Entity) -> bool {
    entity.look.is_some()
        || entity.tiles.is_some()
        || entity.skeleton.is_some()
        || entity.effect.is_some()
}

/// Properties › Draw order, for the picked entities `ids`: their draw
/// layer (their parent's or the default, or one of the project's), their
/// order in it, and on a layer sorted by where things stand, their sort
/// point. A change goes to all of them; its ⋯ menu resets it. Once a field
/// lets go, the step its change makes, for the caller to keep.
pub(super) fn draw_card(
    ui: &mut Ui,
    world: &mut World,
    pending: &mut super::properties::Pending,
    ids: &[EntityId],
) -> Option<String> {
    let first = *ids.first()?;
    let drawing = world.drawing().clone();
    let draws: Vec<Draw> = ids
        .iter()
        .map(|id| {
            world
                .get(*id)
                .and_then(|e| e.draw.as_deref().cloned())
                .unwrap_or_default()
        })
        .collect();
    let name = match ids {
        [one] => world.get(*one).map(|e| e.name.clone()).unwrap_or_default(),
        many => format!("{} entities", many.len()),
    };
    let whose = |what: &str| format!("Change {name}'s {what}");
    let has_parent = world.get(first).and_then(|e| e.parent()).is_some();
    let shown_draw = draws.first().cloned().unwrap_or_default();
    let mixed_layer = draws.iter().any(|d| d.layer != shown_draw.layer);
    let mixed_order = draws.iter().any(|d| d.order != shown_draw.order);
    let mixed_point = draws.iter().any(|d| d.sort_point != shown_draw.sort_point);
    let follows = if has_parent {
        "Same as its parent".to_string()
    } else if drawing.default_name() == game::drawing::DEFAULT_LAYER {
        "The default layer".to_string()
    } else {
        format!("The default layer ({})", drawing.default_name())
    };
    let mut layer_to: Option<Option<String>> = None;
    let mut order = shown_draw.order;
    let mut point = shown_draw.sort_point;
    let mut order_changed = false;
    let mut point_changed = false;
    let mut holding = false;
    let reset = std::cell::Cell::new(false);
    let layer_at = shown_draw
        .layer
        .as_deref()
        .and_then(|n| drawing.find(n))
        .or_else(|| world.draw_place(first).map(|p| p.layer))
        .unwrap_or(drawing.default);
    let by_feet = drawing.layers.get(layer_at).is_none_or(|l| l.by_feet);
    fields::card_folding(
        ui,
        "Draw order",
        |ui| {
            if widgets::menu_row(ui, "Reset the draw order", "").clicked() {
                reset.set(true);
                ui.close();
            }
        },
        |ui| {
            fields::row(ui, "Layer", |ui| {
                // Its parent's or the default first, then the layers, front
                // first.
                let mut options: Vec<Option<String>> = vec![None];
                options.extend(drawing.layers.iter().rev().map(|l| Some(l.name.clone())));
                let mut words: Vec<String> = options
                    .iter()
                    .map(|o| o.clone().unwrap_or_else(|| follows.clone()))
                    .collect();
                let found = options.iter().position(|o| *o == shown_draw.layer);
                let mut chosen = match (mixed_layer, found) {
                    (false, Some(at)) => at,
                    _ => {
                        words.push(if mixed_layer {
                            fields::MIXED.to_string()
                        } else {
                            format!("{} (missing)", shown_draw.layer.clone().unwrap_or_default())
                        });
                        words.len() - 1
                    }
                };
                let before = chosen;
                let choices: Vec<&str> = words.iter().map(String::as_str).collect();
                if fields::dropdown(ui, "Draw layer", &mut chosen, &choices, f32::INFINITY)
                    && chosen != before
                    && let Some(picked) = options.get(chosen)
                {
                    layer_to = Some(picked.clone());
                }
            });
            fields::row(ui, "Order", |ui| {
                let number = Number::whole(
                    f64::from(*game::drawing::ORDERS.start()),
                    f64::from(*game::drawing::ORDERS.end()),
                )
                .mixed(mixed_order);
                let r = fields::number_box(ui, "Order", &mut order, &number, ui.available_width());
                order_changed |= r.changed();
                holding |= pending.note(&r, || whose("draw order"));
            });
            fields::tip_line(ui, "A higher order is in front on its layer.");
            if by_feet {
                fields::row(ui, "Sort point", |ui| {
                    let most = f64::from(game::drawing::MOST_SORT_POINT);
                    let number = Number {
                        range: -most..=most,
                        ..Number::default()
                    }
                    .unit(" u")
                    .mixed(mixed_point);
                    let r = fields::number_box(
                        ui,
                        "Sort point",
                        &mut point,
                        &number,
                        ui.available_width(),
                    );
                    point_changed |= r.changed();
                    holding |= pending.note(&r, || whose("sort point"));
                });
                fields::tip_line(
                    ui,
                    "How far above its feet the line is that it's sorted by: a house by its front wall.",
                );
            }
        },
    );
    if let Some(layer) = &layer_to {
        pending.step = Some(format!(
            "Put {name} on the draw layer {}",
            layer.as_deref().unwrap_or(if has_parent {
                "of its parent"
            } else {
                "Default"
            })
        ));
    }
    if reset.get() {
        pending.step = Some(format!("Reset {name}'s draw order"));
    }
    if layer_to.is_some() || order_changed || point_changed || reset.get() {
        for id in ids {
            let Some(entity) = world.state_mut(*id) else {
                continue;
            };
            let mut own = entity.draw.as_deref().cloned().unwrap_or_default();
            if let Some(layer) = &layer_to {
                own.layer.clone_from(layer);
            }
            if order_changed {
                own.order = order;
            }
            if point_changed {
                own.sort_point = point;
            }
            if reset.get() {
                own = Draw::default();
            }
            entity.draw = (!own.is_plain()).then(|| Box::new(own));
        }
    }
    if holding {
        return None;
    }
    pending.take()
}

/// Why the layer `was` can't be renamed `name`, if it can't: game code
/// names a layer `DrawLayer.Ground`, so it's a name Cas can use, and each
/// is once.
pub(super) fn draw_layer_name_trouble(drawing: &Drawing, was: &str, name: &str) -> Option<String> {
    if name == was {
        None
    } else if drawing.find(name).is_some() {
        Some(format!("There's a draw layer called {name} already"))
    } else if !game::bridge::usable_action(name) {
        Some(format!(
            "A draw layer can't be called {name}: use letters, digits and _, starting with a letter, and not one of Cas's own words"
        ))
    } else {
        None
    }
}

/// The entities in `world` on a draw layer the project hasn't: they're
/// drawn on the default one.
pub(super) fn draw_layer_problems(world: &World) -> Vec<Problem> {
    let mut found = Vec::new();
    for (id, entity) in world.iter() {
        let Some(name) = entity.draw.as_deref().and_then(|d| d.layer.as_deref()) else {
            continue;
        };
        if world.drawing().find(name).is_none() {
            found.push(Problem {
                weight: Weight::Warning,
                words: format!(
                    "{} is on the draw layer {name}, which the project doesn't have, so it's drawn on the default layer: add the layer in File › Project settings › Draw layers, or pick another in Properties › Draw order.",
                    entity.name
                ),
                place: entity.name.clone(),
                cause: Cause::Entity(id),
            });
        }
    }
    found
}

#[cfg(test)]
#[path = "draw_layers_tests.rs"]
mod tests;
