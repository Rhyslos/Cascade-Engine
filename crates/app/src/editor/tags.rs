//! Tags in the editor: the project's list in File ›
//! Project settings › Tags (each with how many in the open level have it,
//! renamed in place or deleted, and + Add tag), an entity's tags as chips
//! under its name in Properties (`chip_row`; + Tag adds one of the list), and Problems
//! for a tag the list doesn't have. The list is kept in the project file;
//! an entity's tags in its level.

use super::Editor;
use super::doc_tabs::Front;
use super::problems::{Cause, Problem, Weight};
use crate::ui::fields::{self, Renamed};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align, Align2, Layout, Sense, Ui, vec2};
use game::world::{EntityId, World};

/// The most tags a project has.
pub(super) const MOST_TAGS: usize = 1000;

/// Project settings › Tags' own state: the tag being renamed, as typed.
#[derive(Debug, Default)]
pub(crate) struct TagsPage {
    renaming: Option<(String, String, bool)>,
}

impl Editor {
    /// The project's tags.
    pub(super) fn project_tags(&self) -> Vec<String> {
        self.project
            .as_ref()
            .map(|p| p.file.tags.clone())
            .unwrap_or_default()
    }

    /// Adds `tag` to the project's list, if it hasn't it yet.
    pub(super) fn keep_tag(&mut self, tag: &str) {
        let mut tags = self.project_tags();
        if self.project.is_some() && !tags.iter().any(|t| t == tag) {
            tags.push(tag.to_string());
            self.set_tags(tags);
        }
    }

    /// Keeps `tags` as the project's, in its file.
    pub(super) fn set_tags(&mut self, tags: Vec<String>) {
        let Some(project) = &mut self.project else {
            return;
        };
        project.file.tags = tags;
        if let Err(why) = project.save() {
            self.message = Some(format!("Couldn't keep the game's tags: {why}"));
        }
    }

    /// Project settings › Tags: a row for each tag (its name, how many in
    /// the open level have it, Delete), + Add tag, and a word on what tags
    /// are for.
    pub(super) fn tags_tab(&mut self, ui: &mut Ui) {
        let room = vec2(
            size::SETTINGS_W.min(ui.available_width()),
            ui.available_height(),
        );
        ui.allocate_ui_with_layout(room, Layout::top_down(Align::Min), |ui| {
            widgets::sentence(
                ui,
                "Labels for entities, such as Enemy or Pickup: game code asks which have one, and which are near.",
            );
            ui.add_space(size::CARD_GAP);
            let bar = vec2(ui.available_width(), size::PAGE_BUTTON_H);
            ui.allocate_ui_with_layout(bar, Layout::right_to_left(Align::Center), |ui| {
                let tags = self.project_tags();
                if tags.len() < MOST_TAGS && widgets::primary(ui, "+ Add tag").clicked() {
                    self.add_tag();
                }
            });
            ui.add_space(size::CARD_GAP);
            widgets::table_card(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let tags = self.project_tags();
                if tags.is_empty() {
                    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), size::INPUT_ROW_H), Sense::hover());
                    let left = row.shrink2(vec2(size::ROW_PAD, 0.0));
                    widgets::words(ui, left, Align2::LEFT_CENTER, "No tags yet: Add tag makes one.", text::row(), colour::TEXT_META);
                }
                for tag in tags {
                    self.tag_row(ui, &tag);
                }
            });
        });
    }

    /// One tag's row: its name (a click renames it), how many in the open
    /// level have it, and Delete.
    fn tag_row(&mut self, ui: &mut Ui, tag: &str) {
        let (row, response) = crate::ui::frame::table_row(ui, size::INPUT_ROW_H, tag, false);
        let inside = row.shrink2(vec2(size::ROW_PAD, 0.0));
        let name_room = inside.with_max_x(inside.left() + inside.width() * 0.5);
        let renaming = self
            .tags_page
            .renaming
            .clone()
            .filter(|(was, _, _)| was == tag);
        if let Some((was, mut typed, first)) = renaming {
            let field = name_room.shrink2(vec2(0.0, (row.height() - size::FIELD_H) / 2.0));
            match fields::rename_in(
                ui,
                field,
                egui::Id::new(("tag", &was)),
                &was,
                &mut typed,
                first,
            ) {
                Renamed::Typing => self.tags_page.renaming = Some((was, typed, false)),
                Renamed::Keep(name) => {
                    self.tags_page.renaming = None;
                    self.rename_tag(&was, &name);
                }
                Renamed::Leave => self.tags_page.renaming = None,
            }
        } else {
            widgets::words(
                ui,
                name_room,
                Align2::LEFT_CENTER,
                tag,
                text::row(),
                colour::TEXT_PRIMARY,
            );
            if response.clicked() {
                self.tags_page.renaming = Some((tag.to_string(), tag.to_string(), true));
            }
        }
        let count = self
            .world
            .iter()
            .filter(|(_, e)| e.tags.iter().any(|t| t == tag))
            .count();
        let said = match count {
            1 => "1 in this level".to_string(),
            n => format!("{n} in this level"),
        };
        let count_room = inside.with_min_x(name_room.right());
        let said_rect = ui.painter().text(
            Align2::LEFT_CENTER.pos_in_rect(&count_room),
            Align2::LEFT_CENTER,
            &said,
            text::row(),
            colour::TEXT_META,
        );
        // A click on the count picks them all in the level.
        if count > 0 {
            let picks = ui
                .interact(
                    said_rect,
                    ui.id().with(("tag count", tag)),
                    egui::Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(format!("Pick every entity tagged {tag}"));
            if picks.hovered() {
                ui.painter().hline(
                    said_rect.x_range(),
                    said_rect.bottom(),
                    egui::Stroke::new(1.0, colour::TEXT_META),
                );
            }
            if picks.clicked() {
                self.pick_tagged(tag);
            }
        }
        let bin = egui::Rect::from_center_size(
            egui::pos2(inside.right() - size::ICON_BUTTON / 2.0, row.center().y),
            vec2(size::ICON_BUTTON, size::ICON_BUTTON),
        );
        let mut at = ui.new_child(egui::UiBuilder::new().max_rect(bin));
        if fields::icon_button(&mut at, Icon::Trash, &format!("Delete the tag {tag}")).clicked() {
            self.delete_tag(tag);
        }
    }

    /// Picks every entity in the level with the tag `tag`, and shows the
    /// level with them.
    fn pick_tagged(&mut self, tag: &str) {
        let tagged: Vec<EntityId> = self
            .world
            .iter()
            .filter(|(_, e)| e.tags.iter().any(|t| t == tag))
            .map(|(id, _)| id)
            .collect();
        let count = tagged.len();
        self.selection.set(tagged);
        self.put_behind(Front::Settings);
        self.asked_command = Some(super::commands::Command::Frame);
        self.message = Some(format!("Picked {count} tagged {tag}"));
    }

    /// Adds a new tag, "Tag" (or "Tag2" and on), first in the list, and
    /// starts renaming it.
    fn add_tag(&mut self) {
        let mut tags = self.project_tags();
        let name = (1..)
            .map(|n| {
                if n == 1 {
                    "Tag".to_string()
                } else {
                    format!("Tag{n}")
                }
            })
            .find(|n| !tags.contains(n))
            .unwrap_or_default();
        tags.insert(0, name.clone());
        self.set_tags(tags);
        self.tags_page.renaming = Some((name.clone(), name, true));
    }

    /// Renames the tag `was` to `name`, on the open level's entities too
    /// (one undo step), unless game code can't use the name or it's taken.
    pub(super) fn rename_tag(&mut self, was: &str, name: &str) {
        let mut tags = self.project_tags();
        if let Some(why) = tag_name_trouble(&tags, was, name) {
            self.message = Some(why);
            return;
        }
        let Some(at) = tags.iter().position(|t| t == was) else {
            return;
        };
        tags[at] = name.to_string();
        self.set_tags(tags);
        if retag(&mut self.world, was, Some(name)) {
            self.commit(&format!("Rename tag {was} to {name}"));
        }
        let renames = [(was.to_string(), name.to_string())].into();
        self.rename_in_tables(game::tables::Kind::Tag, &renames);
        self.message = Some(format!("Renamed the tag {was} to {name}"));
    }

    /// Deletes the tag `tag` from the list and from the open level's
    /// entities (one undo step).
    fn delete_tag(&mut self, tag: &str) {
        let mut tags = self.project_tags();
        tags.retain(|t| t != tag);
        self.set_tags(tags);
        if retag(&mut self.world, tag, None) {
            self.commit(&format!("Delete tag {tag}"));
        }
        self.message = Some(format!("Deleted the tag {tag}"));
    }

    /// Puts `tag` on every entity of `ids` (`on`), or takes it off: one
    /// undo step.
    pub(super) fn change_tag(&mut self, ids: &[EntityId], tag: &str, on: bool) {
        for id in ids {
            if let Some(entity) = self.world.get_mut(*id) {
                if on
                    && !entity.tags.iter().any(|t| t == tag)
                    && entity.tags.len() < game::world::MOST_TAGS
                {
                    entity.tags.push(tag.to_string());
                } else if !on {
                    entity.tags.retain(|t| t != tag);
                }
            }
        }
        let step = if on {
            format!("Tag {tag}")
        } else {
            format!("Take off tag {tag}")
        };
        self.commit(&step);
    }
}

/// An entity's tags `shown` as chips, each with ×, and + Tag offering the
/// project's others (`tags`) and, under a line, a New tag box: a name
/// typed there and kept with Enter makes the tag (said under it when it
/// can't be one). A tag put on (true) or taken off, if one was; a tag put
/// on may be new to the project.
pub(super) fn chip_row(ui: &mut Ui, shown: &[String], tags: &[String]) -> Option<(String, bool)> {
    names_row(
        ui,
        shown,
        tags,
        "+ Tag",
        "No other tags yet",
        Some(&|typed: &str| tag_name_trouble(tags, "", typed)),
    )
}

/// Why a name typed can't be a new one, if it can't.
pub(super) type NameTrouble<'a> = dyn Fn(&str) -> Option<String> + 'a;

/// Names `shown` as chips, each with × to take it away, then `add`, a menu
/// of the others in `all` (or `none_left` when there are none) and, when
/// `new` is given, a box under a line to type a new name in, `new` saying
/// why a name typed can't be one. A name added (true) or taken away, if one
/// was.
pub(super) fn names_row(
    ui: &mut Ui,
    shown: &[String],
    all: &[String],
    add: &str,
    none_left: &str,
    new: Option<&NameTrouble<'_>>,
) -> Option<(String, bool)> {
    let tags = all;
    let mut change = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(size::ROW_GAP, size::ROW_GAP);
        for tag in shown {
            if widgets::tag_chip(ui, tag, true).1 {
                change = Some((tag.clone(), false));
            }
        }
        let label = add;
        let add = widgets::dashed_button(ui, label);
        #[cfg(test)]
        crate::ui::test_window::note(&add, label);
        let typed_id = add.id.with("new name");
        egui::Popup::menu(&add)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.set_width(size::FILE_MENU_W);
                let offered: Vec<&String> = tags.iter().filter(|t| !shown.contains(t)).collect();
                if offered.is_empty() {
                    widgets::label(ui, none_left, text::small(), colour::TEXT_META);
                }
                for tag in offered {
                    if widgets::menu_row(ui, tag, "").clicked() {
                        change = Some((tag.clone(), true));
                        ui.close();
                    }
                }
                let Some(trouble) = new else {
                    return;
                };
                widgets::menu_line(ui);
                let mut typed: String = ui.data_mut(|d| d.get_temp(typed_id).unwrap_or_default());
                let field = crate::ui::fields::text_box(
                    ui,
                    "New name",
                    &mut typed,
                    "New: type a name, Enter",
                    f32::INFINITY,
                );
                let name = typed.trim().to_string();
                let why = (!name.is_empty()).then(|| trouble(&name)).flatten();
                if let Some(why) = &why {
                    crate::ui::fields::tip_line_in(ui, why, colour::ERROR);
                }
                let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if entered && !name.is_empty() && why.is_none() {
                    change = Some((name, true));
                    typed.clear();
                    ui.close();
                }
                ui.data_mut(|d| d.insert_temp(typed_id, typed));
            });
    });
    change
}

/// Gives every entity in `world` with the tag `was` the tag `now` instead
/// (once), or takes it off for none. Whether any had it.
pub(super) fn retag(world: &mut World, was: &str, now: Option<&str>) -> bool {
    let ids: Vec<EntityId> = world
        .iter()
        .filter(|(_, e)| {
            let never = e.collider.iter().flat_map(|c| &c.never);
            let solid = e.in3d.iter().filter_map(|is| is.collider.as_ref());
            let never = never.chain(solid.flat_map(|c| &c.never));
            let area = e.zone.iter().filter_map(|z| z.area.as_deref());
            let moved = area.flat_map(|a| &a.tags);
            e.tags.iter().chain(never).chain(moved).any(|t| t == was)
        })
        .map(|(id, _)| id)
        .collect();
    for id in &ids {
        if let Some(entity) = world.get_mut(*id) {
            let never = entity.collider.as_mut().map(|c| &mut c.never);
            let solid = entity
                .in3d
                .as_deref_mut()
                .and_then(|is| is.collider.as_mut());
            let solid = solid.map(|c| &mut c.never);
            let area = entity.zone.as_mut().and_then(|z| z.area.as_deref_mut());
            let moved = area.map(|a| &mut a.tags);
            for names in [Some(&mut entity.tags), never, solid, moved]
                .into_iter()
                .flatten()
            {
                let had = names.iter().any(|t| t == was);
                names.retain(|t| t != was);
                if let Some(now) = now.filter(|now| had && !names.iter().any(|t| t == now)) {
                    names.push(now.to_string());
                }
            }
        }
    }
    !ids.is_empty()
}

/// Why `was` can't be renamed `name` among `tags`, if it can't: game code
/// names a tag `Tag.Enemy`, so it's a name Cas can use, and each is once.
pub(super) fn tag_name_trouble(tags: &[String], was: &str, name: &str) -> Option<String> {
    if name == was {
        None
    } else if tags.iter().any(|t| t == name) {
        Some(format!("There's a tag called {name} already"))
    } else if !game::bridge::usable_action(name) {
        Some(format!(
            "A tag can't be called {name}: use letters, digits and _, starting with a letter, and not one of Cas's own words"
        ))
    } else {
        None
    }
}

/// The entities in `world` with a tag the project's `tags` don't have.
pub(super) fn tag_problems(world: &World, tags: &[String]) -> Vec<Problem> {
    let mut found = Vec::new();
    for (id, entity) in world.iter() {
        for tag in entity.tags.iter().filter(|t| !tags.contains(t)) {
            found.push(Problem {
                weight: Weight::Warning,
                words: format!(
                    "{} has the tag {tag}, which the project doesn't have: add it in File › Project settings › Tags, or take it off in Properties.",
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
#[path = "tags_tests.rs"]
mod tests;
