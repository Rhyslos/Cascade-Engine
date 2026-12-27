//! The Level slot: the level's entities as a tree, each child under its
//! parent. A click picks a row (Ctrl adds or takes away), the arrow
//! folds a family away, a double-click or `F2` renames in place, dragging
//! a row onto another makes it that one's child (onto the empty room
//! under the rows, a child of nothing), and a right-click offers Rename,
//! Duplicate and Delete. Every change is one undo step.
//!
//! Categories group entities without being entities: a folder row with
//! its entities under it, first in the list, in the level's order. A
//! right-click on the empty room makes a new one; on an entity, puts what's
//! picked in a new one or takes it out of its own; on a category, renames
//! or deletes it (its entities stay). Dragging entities onto a category
//! puts them in it. They play no part in the game.

use super::commands::Command;
use super::{Editor, selection};
use crate::ui::fields::{self, Renamed};
use crate::ui::frame;
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, Id, Rect, Sense, pos2, vec2};
use game::in3d::Is3;
use game::world::{EntityId, Transform, World};
use std::collections::HashSet;

/// What the Level slot remembers between frames: never saved, never an
/// undo step.
#[derive(Debug, Default)]
pub(super) struct LevelPanel {
    /// Families folded away.
    folded: HashSet<EntityId>,
    /// The row being renamed, and what's typed so far; and whether it
    /// started this frame.
    renaming: Option<(EntityId, String, bool)>,
    /// The row being dragged, while one is.
    dragged: Option<EntityId>,
    /// The first picked when the list was last drawn: when it changes
    /// from elsewhere (the view, Problems), the list shows its row.
    shown_pick: Option<EntityId>,
    /// Whether the list itself picked this frame, so it doesn't jump.
    picked_here: bool,
    /// The words the rows are filtered by, while the search is open.
    search: Option<String>,
    /// Categories folded away, by name.
    folded_categories: HashSet<String>,
    /// The category being renamed: its name, what's typed so far, and
    /// whether it started this frame.
    renaming_category: Option<(String, String, bool)>,
    /// The entity right-clicked in the view, whose menu is open there.
    pub(super) view_menu: Option<EntityId>,
    /// The window asking how to lay copies of an entity out in a grid,
    /// while it's open.
    pub(super) grid_copies: Option<GridCopies>,
    /// The entities' rows as last listed, top to bottom, and the row a
    /// Shift + click picks a range from (the last clicked without Shift).
    shown_rows: Vec<EntityId>,
    range_from: Option<EntityId>,
}

/// The rows from `from` to `to` in `shown` (either way round), both
/// included; just `to` when `from` isn't listed.
pub(super) fn range_of(shown: &[EntityId], from: Option<EntityId>, to: EntityId) -> Vec<EntityId> {
    let at = |id| shown.iter().position(|r| *r == id);
    match (from.and_then(at), at(to)) {
        (Some(a), Some(b)) => shown[a.min(b)..=a.max(b)].to_vec(),
        _ => vec![to],
    }
}

/// What the Copies in a grid window asks: the entity, how many across and
/// up (itself counted), and how far apart, in units.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct GridCopies {
    pub(super) id: EntityId,
    pub(super) across: u32,
    pub(super) up: u32,
    pub(super) step: [f32; 2],
}

/// One line of the Level list: a category's row, with how many entities
/// are in it, or an entity's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Line {
    Category { name: String, count: usize },
    Entity(Row),
}

/// The Level list's lines: each of the level's categories with its
/// entities' families under it (none while folded), then the entities in
/// none (or in one the level doesn't have).
pub(super) fn lines(
    world: &World,
    folded: &HashSet<EntityId>,
    folded_categories: &HashSet<String>,
) -> Vec<Line> {
    let tops: Vec<(EntityId, Option<&String>)> = world
        .iter()
        .filter(|(_, e)| e.parent().is_none())
        .map(|(id, e)| {
            (
                id,
                e.category.as_ref().filter(|c| world.categories.contains(c)),
            )
        })
        .collect();
    let mut found = Vec::new();
    for category in &world.categories {
        let inside: Vec<EntityId> = tops
            .iter()
            .filter(|(_, c)| *c == Some(category))
            .map(|(id, _)| *id)
            .collect();
        found.push(Line::Category {
            name: category.clone(),
            count: inside.len(),
        });
        if !folded_categories.contains(category) {
            found.extend(
                rows_from(world, &inside, folded, 1)
                    .into_iter()
                    .map(Line::Entity),
            );
        }
    }
    let loose: Vec<EntityId> = tops
        .iter()
        .filter(|(_, c)| c.is_none())
        .map(|(id, _)| *id)
        .collect();
    found.extend(
        rows_from(world, &loose, folded, 0)
            .into_iter()
            .map(Line::Entity),
    );
    found
}

impl LevelPanel {
    /// Starts renaming `id`, whose name is `name`.
    pub(super) fn rename(&mut self, id: EntityId, name: &str) {
        self.renaming = Some((id, name.to_string(), true));
    }

    /// The entity whose row is being renamed, if one is.
    #[cfg(test)]
    pub(super) fn renaming_now(&self) -> Option<EntityId> {
        self.renaming.as_ref().map(|(id, ..)| *id)
    }
}

/// One row of the tree: an entity, how deep it is, whether it has
/// children, how many families it's inside (its grey: a top-level entity
/// with children and everything under it is one family; a child with
/// children of its own starts a family inside it, a step lighter), and
/// whether a thin line goes above it, between one group and the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Row {
    pub(super) id: EntityId,
    pub(super) depth: usize,
    pub(super) has_children: bool,
    pub(super) family: usize,
    pub(super) line_above: bool,
}

/// The rows of `world`'s tree, parents before their children, leaving
/// out the children of `folded` families.
pub(super) fn rows(world: &World, folded: &HashSet<EntityId>) -> Vec<Row> {
    let tops: Vec<EntityId> = world
        .iter()
        .filter(|(_, e)| e.parent().is_none())
        .map(|(id, _)| id)
        .collect();
    rows_from(world, &tops, folded, 0)
}

/// The rows of the families of `tops`, `depth` steps in.
fn rows_from(
    world: &World,
    tops: &[EntityId],
    folded: &HashSet<EntityId>,
    depth: usize,
) -> Vec<Row> {
    let mut rows = Vec::with_capacity(world.len());
    // Each on the stack with its depth and the families it's inside.
    let mut stack: Vec<(EntityId, usize, usize)> = tops.iter().map(|id| (*id, depth, 0)).collect();
    stack.reverse();
    while let Some((id, depth, outside)) = stack.pop() {
        let Some(entity) = world.get(id) else {
            continue;
        };
        if rows.len() > world.len() {
            break;
        }
        let children = entity.children();
        let has_children = !children.is_empty();
        let family = outside + usize::from(has_children);
        // A line between groups: above a top-level row, unless it and the
        // row before are both on their own, outside any family.
        let line_above = entity.parent().is_none()
            && rows
                .last()
                .is_some_and(|before: &Row| before.family > 0 || has_children);
        rows.push(Row {
            id,
            depth,
            has_children,
            family,
            line_above,
        });
        if !folded.contains(&id) {
            for child in children.iter().rev() {
                stack.push((*child, depth + 1, family));
            }
        }
    }
    rows
}

/// `rows` with only the entities whose names hold `typed` (any case), and
/// the families they're in, so each stays where it sits in the tree.
pub(super) fn filtered(world: &World, rows: Vec<Row>, typed: &str) -> Vec<Row> {
    let typed = typed.trim().to_lowercase();
    if typed.is_empty() {
        return rows;
    }
    let mut kept: HashSet<EntityId> = HashSet::new();
    for row in &rows {
        let matches = world
            .get(row.id)
            .is_some_and(|e| e.name.to_lowercase().contains(&typed));
        if matches {
            let mut up = Some(row.id);
            while let Some(id) = up {
                if !kept.insert(id) {
                    break;
                }
                up = world.get(id).and_then(|e| e.parent());
            }
        }
    }
    rows.into_iter().filter(|r| kept.contains(&r.id)).collect()
}

/// The local transform that keeps `id` where it is in the world once
/// `parent` (or nothing) is its parent.
pub(super) fn kept_in_place(
    world: &World,
    id: EntityId,
    parent: Option<EntityId>,
) -> Option<Transform> {
    let seen = world.world_transform(id)?;
    let Some(parent) = parent else {
        return Some(seen);
    };
    let by = world.world_transform(parent)?;
    let scale = if by.scale.abs() > f32::EPSILON {
        by.scale
    } else {
        1.0
    };
    let (sin, cos) = (-by.rotation).sin_cos();
    let dx = seen.position[0] - by.position[0];
    let dy = seen.position[1] - by.position[1];
    let x = (dx * cos - dy * sin) / scale;
    let y = (dx * sin + dy * cos) / scale;
    let turn = seen.rotation - by.rotation;
    Some(Transform {
        position: if by.flip_x { [-x, y] } else { [x, y] },
        rotation: if by.flip_x { -turn } else { turn },
        scale: seen.scale / scale,
        flip_x: seen.flip_x != by.flip_x,
    })
}

/// Makes `id` a child of `parent` (or of nothing), staying where it is in
/// the world. Whether it moved: never under itself or its own children,
/// and never into or out of a copy's children from its file, which the
/// file has.
pub(super) fn reparent(world: &mut World, id: EntityId, parent: Option<EntityId>) -> bool {
    if world.get(id).and_then(|e| e.parent()) == parent {
        return false;
    }
    let in_3d = world.place3(id);
    let from_file = |id: Option<EntityId>| id.and_then(|i| world.get(i)).is_some_and(|e| e.in_copy);
    if from_file(Some(id)) || from_file(parent) {
        return false;
    }
    let Some(local) = kept_in_place(world, id, parent) else {
        return false;
    };
    if world.set_parent(id, parent).is_err() {
        return false;
    }
    if let Some(place) = world.place_mut(id) {
        *place = local;
    }
    if let Some(place) = in_3d {
        world.put3(id, &place);
    }
    true
}

impl Editor {
    /// Draws the Level slot over `slot`; what its right-click menu asked.
    pub(super) fn level_panel(
        &mut self,
        ui: &mut egui::Ui,
        slot: Rect,
        command: &mut Option<Command>,
    ) {
        self.claim_keys(ui, slot, super::commands::KeysOn::Level);
        // A saved entity holds an entity's parts, not a level's things.
        let title = if self.entity_file {
            "Hierarchy"
        } else {
            "Level"
        };
        let under = frame::column_head(ui, slot, title, "", "");
        let under = self.level_head_tools(ui, slot, under);
        // Something picked elsewhere: unfold its family and bring its row
        // into view.
        let first = self.selection.ids().first().copied();
        let picked_here = std::mem::take(&mut self.level.picked_here);
        let picked_elsewhere = first != self.level.shown_pick && !picked_here;
        self.level.shown_pick = first;
        if picked_elsewhere && let Some(id) = first {
            let mut top = id;
            let mut up = self.world.get(id).and_then(|e| e.parent());
            while let Some(parent) = up {
                self.level.folded.remove(&parent);
                top = parent;
                up = self.world.get(parent).and_then(|e| e.parent());
            }
            if let Some(category) = self.world.get(top).and_then(|e| e.category.as_ref()) {
                self.level.folded_categories.remove(category);
            }
        }
        // While searching, the matches show without their categories.
        let lines: Vec<Line> = match &self.level.search {
            Some(typed) if !typed.trim().is_empty() => {
                filtered(&self.world, rows(&self.world, &HashSet::new()), typed)
                    .into_iter()
                    .map(Line::Entity)
                    .collect()
            }
            _ => lines(
                &self.world,
                &self.level.folded,
                &self.level.folded_categories,
            ),
        };
        self.level.shown_rows = lines
            .iter()
            .filter_map(|l| match l {
                Line::Entity(row) => Some(row.id),
                Line::Category { .. } => None,
            })
            .collect();
        let scroll_to = picked_elsewhere
            .then(|| {
                first.and_then(|id| {
                    lines
                        .iter()
                        .position(|l| matches!(l, Line::Entity(r) if r.id == id))
                })
            })
            .flatten();
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(under));
        inside.set_clip_rect(under);
        // Rows sit edge to edge: the scrolling's sums must count them so.
        inside.spacing_mut().item_spacing.y = 0.0;
        let row_h = size::TREE_ROW_H;
        let mut dropped_on: Option<Option<EntityId>> = None;
        let mut dropped_in: Option<String> = None;
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt("level rows")
            .auto_shrink([false, false]);
        if let Some(n) = scroll_to {
            let middle = n as f32 * row_h - (under.height() - row_h) / 2.0;
            scroll = scroll.vertical_scroll_offset(middle.max(0.0));
        }
        let shown = scroll.show_rows(&mut inside, row_h, lines.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for line in &lines[range] {
                match line {
                    Line::Entity(row) => {
                        if let Some(target) = self.level_row(ui, row, command) {
                            dropped_on = Some(Some(target));
                        }
                    }
                    Line::Category { name, count } => {
                        if self.category_row(ui, name, *count) {
                            dropped_in = Some(name.clone());
                        }
                    }
                }
            }
        });
        // The room under the rows: a click there picks nothing (the
        // level's own settings show in Properties), a drop there is onto
        // nothing, and a right-click there makes a new category.
        // Where the rows end, counted from them: the scrolling's own size
        // fills the slot.
        let rows_end = shown.inner_rect.top() + lines.len() as f32 * row_h - shown.state.offset.y;
        let rest = Rect::from_min_max(pos2(under.left(), rows_end.max(under.top())), under.max);
        if rest.height() > 0.0 {
            let response = inside.interact(rest, Id::new("level room"), Sense::click());
            if self.level.dragged.is_some() && response.contains_pointer() {
                inside.painter().hline(
                    rest.x_range(),
                    rest.top() + 1.0,
                    egui::Stroke::new(2.0, colour::ACCENT),
                );
                if ui.input(|i| i.pointer.any_released()) {
                    dropped_on = Some(None);
                }
            }
            if response.clicked() && self.level.dragged.is_none() {
                self.selection.clear();
            }
            let mut add_sprite = false;
            response.context_menu(|ui| {
                ui.set_width(size::FILE_MENU_W);
                ui.spacing_mut().item_spacing.y = 0.0;
                // Add: what the ribbon's Create makes, in the middle of
                // the view.
                widgets::menu_heading(ui, "Add");
                let adds = if self.in_3d() {
                    [
                        (Icon::Empty, "Empty entity", Some(Command::AddEntity)),
                        (Icon::Cube, "Box", Some(Command::AddShape(Is3::Box))),
                        (Icon::Person, "Character", Some(Command::AddCharacter)),
                        (Icon::Camera, "Camera", Some(Command::AddCamera)),
                    ]
                } else {
                    [
                        (Icon::Empty, "Empty entity", Some(Command::AddEntity)),
                        (Icon::Sprite, "Sprite", None),
                        (Icon::Camera, "Camera", Some(Command::AddCamera)),
                        (Icon::Route, "Path", Some(Command::AddPath)),
                    ]
                };
                for (icon, label, asked) in adds {
                    if widgets::menu_row_icon(ui, icon, colour::KIND_ENTITY, label, "").clicked() {
                        match asked {
                            Some(asked) => *command = Some(asked),
                            None => add_sprite = true,
                        }
                        ui.close();
                    }
                }
                widgets::menu_line(ui);
                if widgets::menu_row(ui, "New category", "").clicked() {
                    self.new_category(&[]);
                    ui.close();
                }
            });
            if add_sprite {
                self.create_sprite(command);
            }
        }
        if ui.input(|i| i.pointer.any_released()) {
            let dragged = self.level.dragged.take();
            match (dragged, dropped_on, dropped_in) {
                (Some(id), _, Some(category)) => self.put_in_category(id, Some(&category)),
                (Some(id), Some(parent), None) => self.drop_under(id, parent),
                _ => {}
            }
        }
    }

    /// The Level list's tools at its header's right, as Solis's: search
    /// (a field under the header filtering the rows by name), fold all
    /// (every family folded, or all unfolded again) and the count. What's
    /// left under them for the rows.
    fn level_head_tools(&mut self, ui: &mut egui::Ui, slot: Rect, under: Rect) -> Rect {
        let head = Rect::from_min_max(slot.min, pos2(slot.right(), under.top()));
        let mut tools = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(head.shrink2(vec2(size::ROW_PAD / 2.0, 0.0)))
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        tools.spacing_mut().item_spacing.x = 2.0;
        widgets::label(
            &mut tools,
            &self.world.len().to_string(),
            text::row(),
            colour::TEXT_META,
        );
        tools.add_space(size::GAP);
        let any_open = self
            .world
            .iter()
            .any(|(id, e)| !e.children().is_empty() && !self.level.folded.contains(&id));
        let (fold_name, fold_all) = if any_open {
            ("Fold every family", true)
        } else {
            ("Unfold every family", false)
        };
        if fields::icon_button(&mut tools, Icon::FoldAll, fold_name).clicked() {
            if fold_all {
                self.level.folded = self
                    .world
                    .iter()
                    .filter(|(_, e)| !e.children().is_empty())
                    .map(|(id, _)| id)
                    .collect();
            } else {
                self.level.folded.clear();
            }
        }
        let searching = self.level.search.is_some();
        if fields::icon_button(&mut tools, Icon::Search, "Search the level by name").clicked() {
            self.level.search = if searching { None } else { Some(String::new()) };
        }
        let Some(typed) = &mut self.level.search else {
            return under;
        };
        let field = Rect::from_min_size(
            pos2(under.left() + size::ROW_PAD, under.top() + size::GAP),
            vec2(under.width() - 2.0 * size::ROW_PAD, size::FIELD_H),
        );
        let mut room = ui.new_child(egui::UiBuilder::new().max_rect(field));
        let response = fields::text_box(
            &mut room,
            "Search the level",
            typed,
            "Search by name",
            f32::INFINITY,
        );
        if !searching {
            response.request_focus();
        }
        if response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.level.search = None;
        }
        Rect::from_min_max(pos2(under.left(), field.bottom() + size::GAP), under.max)
    }

    /// One row: its fold arrow, icon and name, picked, renamed, dragged
    /// or dropped on. The entity a dragged row was let go on, if it's
    /// this one.
    fn level_row(
        &mut self,
        ui: &mut egui::Ui,
        row: &Row,
        command: &mut Option<Command>,
    ) -> Option<EntityId> {
        let entity = self.world.get(row.id)?;
        let name = entity.name.clone();
        let icon = if entity.in3d.is_some() {
            super::view3d::kind_of(entity).0
        } else if entity.look.is_some() {
            Icon::Sprite
        } else {
            Icon::Empty
        };
        let is_copy = entity.link.is_some() && !entity.in_copy;
        let from_file = entity.in_copy;
        let picked = self.selection.has(row.id);
        let dragging_other = self.level.dragged.is_some_and(|d| d != row.id);
        let renaming = matches!(&self.level.renaming, Some((id, ..)) if *id == row.id);
        // Something broken on it (a link, or what it points at) is marked
        // at the row's end, before a copy's link.
        let mut marks = Vec::new();
        if is_copy {
            marks.push((Icon::Link, colour::KIND_ENTITY));
        }
        if self.watch.marks(row.id) {
            marks.push((Icon::Warning, colour::ERROR));
        }
        let folded = self.level.folded.contains(&row.id);
        let answer = frame::tree_row(
            ui,
            &frame::TreeRow {
                name: if renaming { "" } else { &name },
                icon,
                depth: row.depth,
                fold_room: true,
                folded: row.has_children.then_some(folded),
                fold_id: Id::new(("fold", row.id)),
                picked,
                // A copy's children from its file are greyed: its file has them.
                quiet: from_file,
                band: (row.family > 0).then(|| family_grey(row.family)),
                line_above: row.line_above,
                drop_here: false,
                marks: &marks,
                count: "",
                count_ink: colour::TEXT_META,
                draggable: true,
            },
        );
        let response = answer.response;
        let rect = response.rect;
        // A click on a mark: a copy's link shows its file; a broken thing
        // shows the entity's links, to fix it.
        let on_mark = |n: usize| {
            response.clicked()
                && answer
                    .marks_at
                    .get(n)
                    .zip(response.interact_pointer_pos())
                    .is_some_and(|(mark, at)| mark.expand(2.0).contains(at))
        };
        let link_mark = is_copy.then_some(0);
        let broken_mark = self.watch.marks(row.id).then_some(usize::from(is_copy));
        if link_mark.is_some_and(on_mark) {
            self.selection.only(row.id);
            self.level.picked_here = true;
            *command = Some(Command::OpenCopyFile);
            return None;
        }
        if broken_mark.is_some_and(on_mark) {
            self.selection.only(row.id);
            self.level.picked_here = true;
            self.right_tab = super::links_tab::RightTab::Links;
            self.links_tab.all = false;
            return None;
        }
        let hovered_drop = dragging_other && response.contains_pointer();
        if hovered_drop && !picked {
            ui.painter().rect_stroke(
                rect.shrink(1.0),
                3.0,
                egui::Stroke::new(1.0, colour::ACCENT),
                egui::StrokeKind::Inside,
            );
        }
        if answer.fold_clicked {
            if folded {
                self.level.folded.remove(&row.id);
            } else {
                self.level.folded.insert(row.id);
            }
            return None;
        }
        if renaming && let Some((id, typed, first)) = &mut self.level.renaming {
            let field = Rect::from_min_max(
                pos2(answer.words.left() - 3.0, rect.top() + 1.0),
                pos2(rect.right() - size::GAP, rect.bottom() - 1.0),
            );
            let answer =
                fields::rename_in(ui, field, Id::new(("rename", *id)), &name, typed, *first);
            *first = false;
            match answer {
                Renamed::Typing => {}
                Renamed::Leave => self.level.renaming = None,
                Renamed::Keep(new) => {
                    let id = *id;
                    self.level.renaming = None;
                    self.rename_entity(id, &new);
                }
            }
        }
        let (ctrl, shift) = ui.input(|i| (i.modifiers.command, i.modifiers.shift));
        if response.clicked() {
            if shift {
                // Every row from the last clicked to this one (added to
                // what's picked with Ctrl too).
                let range = range_of(&self.level.shown_rows, self.level.range_from, row.id);
                if ctrl {
                    for id in range {
                        self.selection.add(id);
                    }
                } else {
                    self.selection.set(range);
                }
            } else {
                self.selection.click(Some(row.id), ctrl);
                self.level.range_from = Some(row.id);
            }
            self.level.picked_here = true;
        }
        if response.double_clicked() && !from_file {
            self.selection.only(row.id);
            self.level.picked_here = true;
            self.level.rename(row.id, &name);
        }
        if response.drag_started_by(egui::PointerButton::Primary) && !from_file {
            self.level.dragged = Some(row.id);
            if !self.selection.has(row.id) {
                self.selection.only(row.id);
                self.level.picked_here = true;
            }
        }
        if self.level.dragged == Some(row.id)
            && let Some(pointer) = ui.input(|i| i.pointer.latest_pos())
        {
            let tag = Rect::from_min_size(
                pointer + vec2(12.0, 4.0),
                vec2(
                    widgets::width_of(ui, &name, text::row()) + 12.0,
                    size::TREE_ROW_H - 4.0,
                ),
            );
            let top = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                Id::new("dragged row"),
            ));
            top.rect_filled(tag, 4.0, colour::HOVER);
            top.text(
                tag.left_center() + vec2(6.0, 0.0),
                Align2::LEFT_CENTER,
                &name,
                text::row(),
                colour::TEXT_PRIMARY,
            );
        }
        response.context_menu(|ui| self.entity_menu(ui, row.id, command));
        let released = ui.input(|i| i.pointer.any_released());
        (hovered_drop && released).then_some(row.id)
    }

    /// The Copies in a grid window, while it's open: how many across and
    /// up (the entity counted) and how far apart; Make lays them out as one
    /// undo step, picked, and Esc or Cancel leaves it.
    pub(super) fn grid_copies_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut asked) = self.level.grid_copies.take() else {
            return;
        };
        let Some(name) = self.world.get(asked.id).map(|e| e.name.clone()) else {
            return;
        };
        let (mut make, mut cancel) = (false, false);
        let modal = egui::Modal::new(egui::Id::new("grid copies"))
            .frame(widgets::dialog_frame())
            .show(ctx, |ui| {
                ui.set_width(size::DIALOG_W * 0.6);
                ui.spacing_mut().item_spacing.y = size::GAP;
                widgets::label(
                    ui,
                    &format!("Copies of {name} in a grid"),
                    text::card_name(),
                    colour::TEXT_EMPHASIS,
                );
                let most = f64::from(selection::GRID_MOST);
                fields::row(ui, "How many", |ui| {
                    let width = fields::share_of(ui, 2);
                    let count = fields::Number::whole(1.0, most);
                    fields::number_box(
                        ui,
                        "Across",
                        &mut asked.across,
                        &count.clone().unit(" across"),
                        width,
                    );
                    fields::number_box(ui, "Up", &mut asked.up, &count.unit(" up"), width);
                });
                fields::row(ui, "Apart", |ui| {
                    let width = fields::share_of(ui, 2);
                    let apart = fields::Number::default().unit(" units");
                    fields::number_box(ui, "Apart across", &mut asked.step[0], &apart, width);
                    fields::number_box(ui, "Apart up", &mut asked.step[1], &apart, width);
                });
                let copies = (asked.across * asked.up).saturating_sub(1);
                widgets::sentence(
                    ui,
                    &format!("Makes {copies} copies, {name} at the bottom left."),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    make = widgets::primary(ui, "Make").clicked();
                    cancel = widgets::plain(ui, "Cancel").clicked();
                });
            });
        if modal.should_close() || cancel {
            return;
        }
        if !make {
            self.level.grid_copies = Some(asked);
            return;
        }
        let copies = selection::copies_in_grid(
            &mut self.world,
            asked.id,
            asked.across,
            asked.up,
            asked.step,
        );
        if copies.is_empty() {
            return;
        }
        let step = format!("Lay out {} copies of {name}", copies.len());
        self.commit(&step);
        self.selection.only(asked.id);
        for copy in copies {
            self.selection.add(copy);
        }
        self.message = Some(step);
    }

    /// An entity's menu, the same on its Level row and on it in the view:
    /// Rename, Duplicate, its file, categories and Delete. What it asks of
    /// the editor goes in `command`.
    pub(super) fn entity_menu(
        &mut self,
        ui: &mut egui::Ui,
        id: EntityId,
        command: &mut Option<Command>,
    ) {
        let Some(entity) = self.world.get(id) else {
            return;
        };
        let name = entity.name.clone();
        let is_copy = entity.link.is_some() && !entity.in_copy;
        let from_file = entity.in_copy;
        ui.set_width(size::FILE_MENU_W);
        if !self.selection.has(id) {
            self.selection.only(id);
            self.level.picked_here = true;
        }
        if from_file {
            // Its file has it: changed there.
            widgets::sentence(ui, "From a copy's file: open the file to change it.");
            if widgets::menu_row(ui, "Open its file", "").clicked() {
                *command = Some(Command::OpenCopyFile);
                ui.close();
            }
            return;
        }
        if widgets::menu_row(ui, "Rename", "F2").clicked() {
            self.level.rename(id, &name);
            ui.close();
        }
        if widgets::menu_row(ui, "Duplicate", "Ctrl + D").clicked() {
            *command = Some(Command::Duplicate);
            ui.close();
        }
        // Neither knows of a third way yet.
        let flat = !self.in_3d();
        if flat && widgets::menu_row(ui, "Copies in a grid…", "").clicked() {
            // A picture's size apart, so copies sit side by side.
            let step = self.look_units(id).unwrap_or([1.0, 1.0]);
            self.level.grid_copies = Some(GridCopies {
                id,
                across: 3,
                up: 1,
                step,
            });
            ui.close();
        }
        if flat
            && widgets::menu_row(ui, "Scatter with a brush", "")
                .on_hover_text("Drag across the level to drop copies, each a little different")
                .clicked()
        {
            *command = Some(Command::Scatter);
            ui.close();
        }
        if !flat && widgets::menu_row(ui, "Stand it on what's under it", "End").clicked() {
            *command = Some(Command::PutDown);
            ui.close();
        }
        let entity = self.world.get(id);
        let has_body = entity.is_some_and(|e| {
            e.body.is_some() || e.in3d.as_deref().is_some_and(|is| is.body.is_some())
        });
        if has_body
            && widgets::menu_row(ui, "Let it settle", "")
                .on_hover_text(
                    "It falls, tumbles and lies where it comes to rest; with several picked, each",
                )
                .clicked()
        {
            *command = Some(Command::Settle);
            ui.close();
        }
        if is_copy {
            if widgets::menu_row(ui, "Open its file", "").clicked() {
                *command = Some(Command::OpenCopyFile);
                ui.close();
            }
        } else if widgets::menu_row(ui, "Save as an entity file", "").clicked() {
            *command = Some(Command::SaveAsEntityFile);
            ui.close();
        }
        widgets::menu_line(ui);
        if widgets::menu_row(ui, "Put in a new category", "").clicked() {
            let picked = selection::tops(&self.world, self.selection.ids());
            self.new_category(&picked);
            ui.close();
        }
        let category = self
            .world
            .get(id)
            .filter(|e| e.parent().is_none())
            .and_then(|e| e.category.clone());
        if let Some(category) = category
            && widgets::menu_row(ui, &format!("Take out of {category}"), "").clicked()
        {
            self.put_in_category(id, None);
            ui.close();
        }
        // Draw order, for what draws something.
        let draws = self.world.get(id).is_some_and(super::draw_layers::draws);
        if draws {
            widgets::menu_line(ui);
            for how in super::draw_layers::Restack::ALL {
                if widgets::menu_row(ui, how.words(), "").clicked() {
                    self.restack(how);
                    ui.close();
                }
            }
            let has_look = self.world.get(id).is_some_and(|e| e.look.is_some());
            if ui
                .add_enabled_ui(has_look, |ui| {
                    widgets::menu_row(ui, "Fill the game's frame", "")
                })
                .inner
                .on_hover_text("A background: centred on the camera, covering the whole frame, on the back draw layer")
                .clicked()
            {
                self.fill_frame(id);
                ui.close();
            }
        }
        widgets::menu_line(ui);
        if widgets::menu_row(ui, "Delete", "Delete").clicked() {
            *command = Some(Command::Delete);
            ui.close();
        }
    }

    /// A category's row: its fold arrow, folder, name and how many are in
    /// it, renamed in place; a click picks its entities. Whether a dragged
    /// row was let go on it.
    fn category_row(&mut self, ui: &mut egui::Ui, name: &str, count: usize) -> bool {
        let renaming = matches!(&self.level.renaming_category, Some((n, ..)) if n == name);
        let inside: Vec<EntityId> = self
            .world
            .iter()
            .filter(|(_, e)| e.parent().is_none() && e.category.as_deref() == Some(name))
            .map(|(id, _)| id)
            .collect();
        let front = !inside.is_empty() && inside.iter().all(|id| self.selection.has(*id));
        let folded = self.level.folded_categories.contains(name);
        let shown = if renaming { "" } else { name };
        let (response, fold_clicked) =
            frame::folder_row(ui, shown, 0, front, Some(folded), &count.to_string());
        if fold_clicked {
            if folded {
                self.level.folded_categories.remove(name);
            } else {
                self.level.folded_categories.insert(name.to_string());
            }
            return false;
        }
        let dropping = self.level.dragged.is_some() && response.contains_pointer();
        if dropping {
            ui.painter().rect_stroke(
                response.rect.shrink(1.0),
                3.0,
                egui::Stroke::new(1.0, colour::ACCENT),
                egui::StrokeKind::Inside,
            );
        }
        if renaming && let Some((was, typed, first)) = &mut self.level.renaming_category {
            let left = response.rect.left()
                + size::ROW_PAD
                + size::TREE_FOLD_W
                + size::ROW_ICON
                + size::GAP;
            let field = Rect::from_min_max(
                pos2(left - 3.0, response.rect.top() + 1.0),
                pos2(
                    response.rect.right() - size::GAP,
                    response.rect.bottom() - 1.0,
                ),
            );
            let answer = fields::rename_in(
                ui,
                field,
                Id::new(("rename category", was.as_str())),
                was,
                typed,
                *first,
            );
            *first = false;
            match answer {
                Renamed::Typing => {}
                Renamed::Leave => self.level.renaming_category = None,
                Renamed::Keep(new) => {
                    let was = was.clone();
                    self.level.renaming_category = None;
                    self.rename_category(&was, &new);
                }
            }
        }
        if response.clicked() {
            self.selection.clear();
            for id in &inside {
                self.selection.click(Some(*id), true);
            }
            self.level.picked_here = true;
        }
        if response.double_clicked() {
            self.level.renaming_category = Some((name.to_string(), name.to_string(), true));
        }
        response.context_menu(|ui| {
            ui.set_width(size::FILE_MENU_W);
            if widgets::menu_row(ui, "Rename", "").clicked() {
                self.level.renaming_category = Some((name.to_string(), name.to_string(), true));
                ui.close();
            }
            widgets::menu_line(ui);
            if widgets::menu_row(ui, "Delete category", "").clicked() {
                self.delete_category(name);
                ui.close();
            }
        });
        dropping && ui.input(|i| i.pointer.any_released())
    }

    /// Makes a new category, named "Category" (with a number if that's
    /// taken), first in the list, with `ids` in it, and starts renaming
    /// it: one undo step.
    fn new_category(&mut self, ids: &[EntityId]) {
        let name = free_category_name(&self.world.categories);
        self.world.categories.insert(0, name.clone());
        for id in ids {
            if let Some(entity) = self.world.get_mut(*id)
                && entity.parent().is_none()
                && !entity.in_copy
            {
                entity.category = Some(name.clone());
            }
        }
        let step = format!("New category {name}");
        self.commit(&step);
        self.message = Some(step);
        self.level.folded_categories.remove(&name);
        self.level.renaming_category = Some((name.clone(), name, true));
    }

    /// Puts what's picked (with `id` among it), or `id` alone, in the
    /// category `category`, or in none: each out of its parent first, as a
    /// category holds entities with no parent. One undo step.
    fn put_in_category(&mut self, id: EntityId, category: Option<&str>) {
        let mut moving = selection::tops(&self.world, self.selection.ids());
        if !moving.contains(&id) {
            moving = vec![id];
        }
        moving.retain(|m| self.world.get(*m).is_some_and(|e| !e.in_copy));
        let mut moved = Vec::new();
        for each in moving {
            if self.world.get(each).and_then(|e| e.parent()).is_some() {
                reparent(&mut self.world, each, None);
            }
            if let Some(entity) = self.world.get_mut(each)
                && entity.category.as_deref() != category
            {
                entity.category = category.map(str::to_string);
                moved.push(each);
            }
        }
        if moved.is_empty() {
            return;
        }
        let what = selection::step_name(&self.world, "Move", &moved);
        let step = match category {
            Some(category) => format!("{what} into {category}"),
            None => format!("{what} out of its category"),
        };
        self.commit(&step);
        self.message = Some(step);
    }

    /// Renames the category `was` to `name`, its entities going with it:
    /// one undo step. A name another category has, or none, changes
    /// nothing.
    fn rename_category(&mut self, was: &str, name: &str) {
        let name = name.trim();
        if name.is_empty() || name == was || self.world.categories.iter().any(|c| c == name) {
            if !name.is_empty() && name != was {
                self.message = Some(format!("There's already a category called {name}"));
            }
            return;
        }
        let Some(at) = self.world.categories.iter().position(|c| c == was) else {
            return;
        };
        self.world.categories[at] = name.to_string();
        let ids: Vec<EntityId> = self.world.iter().map(|(id, _)| id).collect();
        for id in ids {
            if let Some(entity) = self.world.get_mut(id)
                && entity.category.as_deref() == Some(was)
            {
                entity.category = Some(name.to_string());
            }
        }
        if self.level.folded_categories.remove(was) {
            self.level.folded_categories.insert(name.to_string());
        }
        let step = format!("Rename category {was} to {name}");
        self.commit(&step);
        self.message = Some(step);
    }

    /// Deletes the category `name`; its entities stay, in none: one undo
    /// step.
    fn delete_category(&mut self, name: &str) {
        self.world.categories.retain(|c| c != name);
        let ids: Vec<EntityId> = self.world.iter().map(|(id, _)| id).collect();
        for id in ids {
            if let Some(entity) = self.world.get_mut(id)
                && entity.category.as_deref() == Some(name)
            {
                entity.category = None;
            }
        }
        let step = format!("Delete category {name}");
        self.commit(&step);
        self.message = Some(step);
    }

    /// Renames `id` to `name`: one undo step.
    fn rename_entity(&mut self, id: EntityId, name: &str) {
        let Some(entity) = self.world.get_mut(id) else {
            return;
        };
        let was = std::mem::replace(&mut entity.name, name.to_string());
        let step = format!("Rename {was} to {name}");
        self.commit(&step);
        self.message = Some(step);
    }

    /// Makes what's picked (with `id` among it) children of `parent`, or
    /// of nothing, each staying where it is: one undo step.
    fn drop_under(&mut self, id: EntityId, parent: Option<EntityId>) {
        let mut moving = selection::tops(&self.world, self.selection.ids());
        if !moving.contains(&id) {
            moving = vec![id];
        }
        let mut moved = Vec::new();
        for each in moving {
            if Some(each) != parent && reparent(&mut self.world, each, parent) {
                moved.push(each);
            }
            // Under a parent, or let go under the rows: in no category.
            if let Some(entity) = self.world.get_mut(each)
                && entity.category.take().is_some()
                && !moved.contains(&each)
            {
                moved.push(each);
            }
        }
        if moved.is_empty() {
            return;
        }
        let under = parent
            .and_then(|p| self.world.get(p))
            .map(|p| p.name.clone());
        let what = selection::step_name(&self.world, "Move", &moved);
        let step = match under {
            Some(under) => format!("{what} under {under}"),
            None => format!("{what} out of its parent"),
        };
        if let Some(parent) = parent {
            self.level.folded.remove(&parent);
        }
        self.commit(&step);
        self.message = Some(step);
    }
}

/// A name for a new category that none of `categories` has: "Category",
/// then "Category 2" and on.
pub(super) fn free_category_name(categories: &[String]) -> String {
    game::names::free_with("Category", " ", |name| categories.iter().any(|c| c == name))
}

/// A family's grey, a step lighter for each family it's inside (the
/// project lead's choice: no colours, no tree lines).
fn family_grey(family: usize) -> egui::Color32 {
    match family {
        0 => colour::PANEL,
        1 => colour::FAMILY_1,
        2 => colour::FAMILY_2,
        _ => colour::FAMILY_3,
    }
}

#[cfg(test)]
#[path = "level_panel_tests.rs"]
mod tests;
