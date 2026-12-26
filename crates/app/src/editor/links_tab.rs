//! The Links tab, beside Properties: every link the
//! picked entity is part of, and what it points at, with anything broken
//! marked and the fix said under it. "All in level" shows every link in
//! the level instead.
//!
//! - **Sends:** the links made in the editor from the entity's events
//!   ([`game::links::Link`], kept on the sender), each with an × to remove
//!   it (one undo step).
//! - **Hears:** links made in the editor from other entities to its
//!   components, and the links written in code in its components' modules,
//!   with their file and line; a click on one opens its file.
//! - **Points at:** the entities its camera follows and stays inside, and
//!   the files it uses (its saved entity file, picture, clips, tile map).
//!
//! The + Link button opens a short form: the entity's event, the entity it goes to
//! (chosen in a list, or by dragging the form's handle onto an entity in
//! the view) and one of that entity's components' methods, only those that
//! take exactly what the event carries being offered, so a link made here
//! can't be wrong when it's made.
//!
//! A link is broken when [`game::links::trouble`] says so, once the game's
//! code reads without mistakes; a file or entity pointed at is broken when
//! it's gone. Nothing broken is ever removed by itself. The watcher
//! ([`Watch`]) looks again with Problems, twice a second: what's broken is
//! marked on its entity in the Level list, and something that a change has
//! just broken pops up over the bottom of the view until it's closed or
//! fixed (not what was broken already as the level opened).

use super::Editor;
use crate::ui::fields;
use crate::ui::frame;
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Color32, Rect, vec2};
use game::links::{ENTITY, Link};
use game::world::{EntityId, World};

/// The right column's tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum RightTab {
    /// The picked entity's settings.
    #[default]
    Properties,
    /// The links it's part of.
    Links,
}

/// What the Links tab remembers.
#[derive(Debug, Clone, Default)]
pub(super) struct LinksTab {
    /// Showing every link in the level, not only the picked entity's.
    pub(super) all: bool,
    /// A link being made with + Link, while its form is open.
    pub(super) making: Option<Making>,
}

/// A link being made: from the entity `sender`, its event chosen by its
/// place in [`events_of`]'s list, the entity it goes to, and the method by
/// its place in [`fitting`]'s list.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Making {
    pub(super) sender: EntityId,
    pub(super) event: usize,
    pub(super) to: Option<EntityId>,
    pub(super) method: usize,
}

/// What's carried while the form's handle is dragged onto an entity in the
/// view: the entity the link is being made from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct LinkDrag {
    pub(super) sender: EntityId,
}

/// An event a link can be made from: whose it is ([`ENTITY`] or a
/// component's module) and the event.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Sent {
    pub(super) from: String,
    pub(super) event: game::code::Signature,
}

impl Sent {
    /// As the form lists it: `Entered(Entity)`, `Door.Opened(int)`.
    pub(super) fn shown(&self) -> String {
        if self.from == ENTITY {
            self.event.shown()
        } else {
            format!("{}.{}", self.from, self.event.shown())
        }
    }
}

/// The events `id` can send: every entity's own, then each of its
/// components' in the order added.
pub(super) fn events_of(world: &World, id: EntityId, checked: &crate::code::Checked) -> Vec<Sent> {
    let Some(entity) = world.get(id) else {
        return Vec::new();
    };
    let mut found: Vec<Sent> = checked
        .entity_events
        .iter()
        .map(|e| Sent {
            from: ENTITY.to_string(),
            event: e.clone(),
        })
        .collect();
    for component in &entity.code {
        if let Some(module) = checked.module(&component.module) {
            found.extend(module.events.iter().map(|e| Sent {
                from: module.name.clone(),
                event: e.clone(),
            }));
        }
    }
    found
}

/// The methods of `to`'s components that take exactly `takes`, as each
/// component's module and the method, in the order the components were
/// added.
pub(super) fn fitting(
    world: &World,
    to: EntityId,
    takes: &[String],
    checked: &crate::code::Checked,
) -> Vec<(String, String)> {
    let Some(entity) = world.get(to) else {
        return Vec::new();
    };
    entity
        .code
        .iter()
        .filter_map(|c| checked.module(&c.module))
        .flat_map(|m| {
            m.methods
                .iter()
                .filter(|method| method.takes == takes)
                .map(|method| (m.name.clone(), method.name.clone()))
        })
        .collect()
}

/// The entities a link can go to: those with a component, in the world's
/// order.
pub(super) fn hearers(world: &World) -> Vec<EntityId> {
    world
        .iter()
        .filter(|(_, e)| !e.code.is_empty() && !e.in_copy)
        .map(|(id, _)| id)
        .collect()
}

/// What the watcher knows: what's broken now, by the entity it's marked
/// on and in words, what was broken when it last looked (none before its
/// first look at a level), and the pop-up for what's just broken.
#[derive(Debug, Clone, Default)]
pub(super) struct Watch {
    pub(super) broken: Vec<(EntityId, String)>,
    pub(super) known: Option<std::collections::BTreeSet<String>>,
    pub(super) alert: Option<(EntityId, String)>,
}

impl Watch {
    /// Whether anything on `id` is broken.
    pub(super) fn marks(&self, id: EntityId) -> bool {
        self.broken.iter().any(|(e, _)| *e == id)
    }

    /// Takes in what's broken `now`: what wasn't broken when it last
    /// looked pops up (the last of them); the pop-up goes when what it
    /// says is fixed. The first look at a level pops up nothing.
    pub(super) fn take_in(&mut self, now: Vec<(EntityId, String)>) {
        let words: std::collections::BTreeSet<String> =
            now.iter().map(|(_, w)| w.clone()).collect();
        if let Some(known) = &self.known
            && let Some(new) = now.iter().rev().find(|(_, w)| !known.contains(w))
        {
            self.alert = Some(new.clone());
        }
        if self.alert.as_ref().is_some_and(|(_, w)| !words.contains(w)) {
            self.alert = None;
        }
        self.known = Some(words);
        self.broken = now;
    }

    /// Forgets the level: the next look is a first look.
    pub(super) fn forget(&mut self) {
        *self = Watch::default();
    }
}

/// Everything broken in the level, each on the entity it's marked on, in
/// a few words: links made in the editor that are broken (on the entity
/// sending them) and things pointed at that are gone. Links are only
/// judged once the code reads without mistakes.
pub(super) fn broken_now(
    world: &World,
    checked: Option<&crate::code::Checked>,
    file: &dyn Fn(&str) -> Option<String>,
) -> Vec<(EntityId, String)> {
    let mut found = Vec::new();
    for link in every(world) {
        if broken(world, &link, checked).is_some() {
            let from = world.get(link.sender).map_or("", |e| e.name.as_str());
            found.push((
                link.sender,
                format!(
                    "{from}'s link {} → {}.{}",
                    event_words(&link.link),
                    link.link.module,
                    link.link.method
                ),
            ));
        }
    }
    for (id, entity) in world.iter() {
        for pointer in points_at(world, id, file) {
            if pointer.gone {
                found.push((
                    id,
                    format!("{}'s {}", entity.name, pointer.what.to_lowercase()),
                ));
            }
        }
    }
    found
}

/// A link made in the editor, found in the world: the entity sending it,
/// its place in that entity's list, and the link.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Found {
    pub(super) sender: EntityId,
    pub(super) index: usize,
    pub(super) link: Link,
}

/// The links made in the editor that `id` sends, in order.
pub(super) fn sends(world: &World, id: EntityId) -> Vec<Found> {
    world
        .get(id)
        .map(|e| {
            e.links
                .iter()
                .enumerate()
                .map(|(index, link)| Found {
                    sender: id,
                    index,
                    link: link.clone(),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The links made in the editor that go to `id`'s components, from any
/// entity, in the world's order.
pub(super) fn hears(world: &World, id: EntityId) -> Vec<Found> {
    every(world)
        .into_iter()
        .filter(|f| f.link.to == id)
        .collect()
}

/// Every link made in the editor in the level, in the world's order.
pub(super) fn every(world: &World) -> Vec<Found> {
    world.iter().flat_map(|(id, _)| sends(world, id)).collect()
}

/// The links written in code in the modules on `id`, in the order the
/// checker found them.
pub(super) fn written_for<'a>(
    links: &'a [game::code::CodeLink],
    world: &World,
    id: EntityId,
) -> Vec<&'a game::code::CodeLink> {
    let Some(entity) = world.get(id) else {
        return Vec::new();
    };
    links
        .iter()
        .filter(|l| {
            l.module
                .as_ref()
                .is_some_and(|m| entity.code.iter().any(|c| &c.module == m))
        })
        .collect()
}

/// What's wrong with a link made in the editor, in words with the fix, if
/// anything: only once the game's code reads without mistakes, as
/// Problems checks it.
pub(super) fn broken(
    world: &World,
    found: &Found,
    checked: Option<&crate::code::Checked>,
) -> Option<String> {
    let checked = checked.filter(|c| c.mistakes.is_empty())?;
    game::links::trouble(
        world,
        found.sender,
        &found.link,
        &checked.modules,
        &checked.entity_events,
    )
}

/// One thing an entity points at: what it is to the entity ("Follows",
/// "Clips"), its name, whether it's an entity or a file, and whether it's
/// gone.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Pointer {
    pub(super) what: &'static str,
    pub(super) name: String,
    pub(super) entity: bool,
    pub(super) gone: bool,
    /// Where a click on it goes, while it's there.
    pub(super) goes: Option<Goes>,
}

/// What a "Points at" row leads to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Goes {
    Entity(EntityId),
    /// A file, by its Library ID.
    File(String),
}

/// Everything `id` points at, given how to name a file from its Library
/// ID (`None` for one that isn't there; with no Library, nothing is gone).
pub(super) fn points_at(
    world: &World,
    id: EntityId,
    file: &dyn Fn(&str) -> Option<String>,
) -> Vec<Pointer> {
    let Some(entity) = world.get(id) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut to_entity = |what: &'static str, other: Option<EntityId>| {
        if let Some(other) = other {
            let name = world.get(other).map(|e| e.name.clone());
            found.push(Pointer {
                what,
                gone: name.is_none(),
                goes: name.is_some().then_some(Goes::Entity(other)),
                name: name.unwrap_or_else(|| "a deleted entity".to_string()),
                entity: true,
            });
        }
    };
    if let Some(camera) = &entity.camera {
        to_entity("Follows", camera.follows);
        to_entity("Stays inside", camera.stay_inside);
    }
    if let Some(joint) = &entity.joint {
        to_entity("Joined to", joint.to);
    }
    let mut to_file = |what: &'static str, key: &str| {
        if key.is_empty() {
            return;
        }
        let name = file(key);
        found.push(Pointer {
            what,
            gone: name.is_none(),
            goes: name.is_some().then(|| Goes::File(key.to_string())),
            name: name.unwrap_or_else(|| "a missing file".to_string()),
            entity: false,
        });
    };
    if let Some(link) = &entity.link {
        to_file("Its file", &link.file);
    }
    if let Some(look) = &entity.look {
        match &look.clips {
            Some(clips) => to_file("Animations", &clips.file),
            None => to_file("Picture", &look.picture),
        }
    }
    if let Some(tiles) = &entity.tiles {
        to_file("Tile map", &tiles.file);
    }
    found
}

/// A link's event as a chip shows it: `Entered`, `Door.Opened`.
fn event_words(link: &Link) -> String {
    if link.from == ENTITY {
        link.event.clone()
    } else {
        format!("{}.{}", link.from, link.event)
    }
}

/// The chip's colour for a link's event: the entity's own in the zone's
/// green, a component's in code's red.
fn event_ink(link: &Link) -> Color32 {
    if link.from == ENTITY {
        colour::ZONE
    } else {
        colour::KIND_CODE
    }
}

impl Editor {
    /// The right column's head: its two tabs, Properties and Links (with a
    /// count of what's broken in red), and what's picked after them. The
    /// room under it.
    pub(super) fn right_head(&mut self, ui: &mut egui::Ui, slot: Rect, quiet: &str) -> Rect {
        let head = Rect::from_min_size(slot.min, vec2(slot.width(), size::COLUMN_HEADER_H));
        ui.painter().rect_filled(slot, 0.0, colour::PANEL);
        let mut strip = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(head.shrink2(vec2(size::GAP, 0.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        strip.spacing_mut().item_spacing.x = 2.0;
        let broken = self.watch.broken.len();
        let count = if broken == 0 {
            String::new()
        } else {
            broken.to_string()
        };
        for (tab, icon, name, count) in [
            (
                RightTab::Properties,
                Icon::Properties,
                "Properties",
                String::new(),
            ),
            (RightTab::Links, Icon::Link, "Links", count),
        ] {
            if frame::counted_tab(
                &mut strip,
                icon,
                name,
                &count,
                colour::ERROR,
                self.right_tab == tab,
            )
            .clicked()
            {
                self.right_tab = tab;
            }
        }
        if !quiet.is_empty() {
            strip.add_space(size::GAP);
            widgets::shortened(&mut strip, quiet, text::row(), colour::TEXT_META);
        }
        Rect::from_min_max(egui::pos2(slot.left(), head.bottom()), slot.max)
    }

    /// Names a file from its Library ID, as the Links tab shows it: `None`
    /// for one that's gone. With no Library (the test scene), every name
    /// is taken as it is.
    fn file_namer(&self) -> impl Fn(&str) -> Option<String> + '_ {
        move |key: &str| match &self.library {
            None => Some(key.to_string()),
            Some(library) => crate::library::AssetId::parse(key)
                .and_then(|id| library.get(&id))
                .map(|e| e.name().to_string()),
        }
    }

    /// Draws the Links tab under its head, over `under`.
    pub(super) fn links_tab(&mut self, ui: &mut egui::Ui, under: Rect) {
        let room = under.shrink2(vec2(size::GAP + 2.0, size::GAP + 2.0));
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(room));
        inside.set_clip_rect(under);
        let picked = self.selection.ids().first().copied();
        egui::ScrollArea::vertical()
            .id_salt("links")
            .auto_shrink([false, false])
            .show(&mut inside, |ui| {
                ui.spacing_mut().item_spacing.y = size::GAP;
                let mut all = self.links_tab.all || picked.is_none();
                ui.horizontal(|ui| {
                    if picked.is_some()
                        && widgets::segmented(
                            ui,
                            "Links shown",
                            &mut all,
                            &[(false, "This entity"), (true, "All in level")],
                        )
                    {
                        self.links_tab.all = all;
                    }
                    if let Some(id) = picked
                        && !all
                        && self.links_tab.making.is_none()
                    {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if widgets::plain(ui, "+ Link").clicked() {
                                self.links_tab.making = Some(Making {
                                    sender: id,
                                    event: 0,
                                    to: None,
                                    method: 0,
                                });
                            }
                        });
                    }
                });
                // The form closes when another entity is picked.
                if self
                    .links_tab
                    .making
                    .as_ref()
                    .is_some_and(|m| Some(m.sender) != picked || all)
                {
                    self.links_tab.making = None;
                }
                if self.links_tab.making.is_some() {
                    self.making_card(ui);
                }
                let mut removing: Option<(EntityId, usize)> = None;
                let mut opening: Option<String> = None;
                let mut going: Option<EntityId> = None;
                let mut pointed: Option<Goes> = None;
                match picked {
                    Some(id) if !all && self.world.get(id).is_some() => {
                        self.entity_links(
                            ui,
                            id,
                            &mut removing,
                            &mut opening,
                            &mut going,
                            &mut pointed,
                        );
                    }
                    _ => self.level_links(ui, &mut removing, &mut opening, &mut going),
                }
                // A link's row clicked: what it goes to is picked and framed.
                if let Some(id) = going
                    && self.world.get(id).is_some()
                {
                    self.selection.only(id);
                    self.asked_command = Some(super::commands::Command::Frame);
                }
                // A "Points at" row clicked: its entity framed, or its file
                // shown in the Library.
                match pointed {
                    Some(Goes::Entity(id)) if self.world.get(id).is_some() => {
                        self.selection.only(id);
                        self.asked_command = Some(super::commands::Command::Frame);
                    }
                    Some(Goes::File(key)) => {
                        let path = self.library.as_ref().and_then(|l| {
                            let id = crate::library::AssetId::parse(&key)?;
                            l.get(&id).map(|e| e.path.clone())
                        });
                        if let Some(path) = path {
                            self.show_in_library(&path);
                        }
                    }
                    _ => {}
                }
                if let Some((sender, index)) = removing {
                    self.remove_link(sender, index);
                }
                if let Some(file) = opening {
                    self.open_code_of(&file);
                }
            });
    }

    /// The picked entity's links and what it points at, as cards.
    fn entity_links(
        &self,
        ui: &mut egui::Ui,
        id: EntityId,
        removing: &mut Option<(EntityId, usize)>,
        opening: &mut Option<String>,
        going: &mut Option<EntityId>,
        pointed: &mut Option<Goes>,
    ) {
        let checked = self.code.last.as_ref();
        let sent = sends(&self.world, id);
        fields::card(ui, "Sends", |ui| {
            if sent.is_empty() {
                widgets::sentence(ui, "No links from this entity's events yet.");
            }
            for found in &sent {
                if self.link_row(ui, found, checked, false, going) {
                    *removing = Some((found.sender, found.index));
                }
            }
        });
        let heard = hears(&self.world, id);
        let written = checked
            .map(|c| written_for(&c.links, &self.world, id))
            .unwrap_or_default();
        fields::card(ui, "Hears", |ui| {
            if heard.is_empty() && written.is_empty() {
                widgets::sentence(ui, "No links to this entity's components yet.");
            }
            for found in &heard {
                if self.link_row(ui, found, checked, true, going) {
                    *removing = Some((found.sender, found.index));
                }
            }
            for link in &written {
                if code_row(ui, link) {
                    *opening = Some(link.file.clone());
                }
            }
        });
        let name_file = self.file_namer();
        let pointers = points_at(&self.world, id, &name_file);
        if !pointers.is_empty() {
            fields::card(ui, "Points at", |ui| {
                for pointer in &pointers {
                    if pointer_row(ui, pointer) {
                        *pointed = pointer.goes.clone();
                    }
                }
            });
        }
    }

    /// Every link in the level: a card for each entity that sends any, and
    /// one for the links written in code.
    fn level_links(
        &self,
        ui: &mut egui::Ui,
        removing: &mut Option<(EntityId, usize)>,
        opening: &mut Option<String>,
        going: &mut Option<EntityId>,
    ) {
        let checked = self.code.last.as_ref();
        let mut any = false;
        for (id, entity) in self.world.iter() {
            let sent = sends(&self.world, id);
            if sent.is_empty() {
                continue;
            }
            any = true;
            fields::card(ui, &entity.name, |ui| {
                for found in &sent {
                    if self.link_row(ui, found, checked, false, going) {
                        *removing = Some((found.sender, found.index));
                    }
                }
            });
        }
        if let Some(checked) = checked
            && !checked.links.is_empty()
        {
            any = true;
            fields::card(ui, "Written in code", |ui| {
                for link in &checked.links {
                    if code_row(ui, link) {
                        *opening = Some(link.file.clone());
                    }
                }
            });
        }
        if !any {
            fields::card(ui, "Links", |ui| {
                widgets::sentence(
                    ui,
                    "No links in this level yet. A link runs a component's method each time \
                     an entity's event happens, such as a door opening when something enters \
                     a zone.",
                );
            });
        }
    }

    /// A link made in the editor as a row: its event, the method it runs
    /// and where (or, when `heard`, which entity sends it); in red with the
    /// fix under it when broken. A click on it goes to the entity at its
    /// other end (into `going`). Whether its × was clicked.
    fn link_row(
        &self,
        ui: &mut egui::Ui,
        found: &Found,
        checked: Option<&crate::code::Checked>,
        heard: bool,
        going: &mut Option<EntityId>,
    ) -> bool {
        let link = &found.link;
        let method = format!("{}.{}", link.module, link.method);
        let other = if heard {
            let name = self
                .world
                .get(found.sender)
                .map_or("a deleted entity", |e| e.name.as_str());
            format!("from {name}")
        } else {
            let name = self
                .world
                .get(link.to)
                .map_or("a deleted entity", |e| e.name.as_str());
            format!("on {name}")
        };
        let trouble = broken(&self.world, found, checked);
        let ink = if trouble.is_some() {
            colour::ERROR_TEXT
        } else {
            colour::TEXT_PRIMARY
        };
        let shown = event_words(link);
        let (row, removed) = fields::link_row(
            ui,
            &shown,
            event_ink(link),
            &[(&method, ink), (&other, colour::TEXT_META)],
            trouble.is_some(),
            true,
            &format!("{shown} → {method} {other}"),
        );
        if row.clicked() && !removed {
            *going = Some(if heard { found.sender } else { link.to });
        }
        if let Some(words) = trouble {
            fields::tip_line_in(ui, &words, colour::ERROR_TEXT);
        }
        removed
    }

    /// Looks at what's broken again, with Problems: the Level list's marks,
    /// the Links tab's count and the pop-up follow. Until the code has been
    /// read, and while it has mistakes, links can't be judged, so nothing
    /// changes.
    pub(super) fn watch_links(&mut self) {
        let checked = self.code.last.as_ref();
        if checked.is_none_or(|c| !c.mistakes.is_empty()) {
            return;
        }
        let now = {
            let name_file = self.file_namer();
            broken_now(&self.world, checked, &name_file)
        };
        self.watch.take_in(now);
    }

    /// The pop-up for what a change has just broken, over the bottom of
    /// the view `area`, above `above`, until it's closed or fixed: what
    /// broke, Show (picking its entity and opening the Links tab) and ×.
    pub(super) fn broken_bar(&mut self, ui: &mut egui::Ui, area: Rect, above: f32) {
        let Some((id, words)) = self.watch.alert.clone() else {
            return;
        };
        let width = (area.width() - 4.0 * size::GAP).min(size::BROKEN_BAR_W);
        let bar = Rect::from_center_size(
            egui::pos2(area.center().x, above - size::GAP - size::FIELD_H),
            vec2(width, size::FIELD_H + 2.0 * size::GAP),
        );
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(bar));
        let (show, close) = fields::alert_bar(
            &mut inside,
            bar,
            Icon::Link,
            &format!("Something broke: {words}"),
            "Show",
        );
        if show {
            self.selection.only(id);
            self.right_tab = RightTab::Links;
            self.links_tab.all = false;
            self.watch.alert = None;
        }
        if close {
            self.watch.alert = None;
        }
    }

    /// The form for a link being made: its event, where it goes and the
    /// method, then Add and Cancel.
    fn making_card(&mut self, ui: &mut egui::Ui) {
        let Some(mut making) = self.links_tab.making.clone() else {
            return;
        };
        let Some(checked) = self.code.last.as_ref().filter(|c| c.mistakes.is_empty()) else {
            fields::card(ui, "New link", |ui| {
                widgets::sentence(
                    ui,
                    "The game's code has mistakes (Problems lists them): fix them to make a link.",
                );
                if widgets::plain(ui, "Cancel").clicked() {
                    self.links_tab.making = None;
                }
            });
            return;
        };
        let events = events_of(&self.world, making.sender, checked);
        let hearers = hearers(&self.world);
        let mut done: Option<bool> = None;
        fields::card(ui, "New link", |ui| {
            if events.is_empty() {
                widgets::sentence(ui, "This entity sends no events yet.");
            } else {
                let names: Vec<String> = events.iter().map(Sent::shown).collect();
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                making.event = making.event.min(events.len() - 1);
                fields::row(ui, "Event", |ui| {
                    if fields::dropdown(ui, "Event", &mut making.event, &names, f32::INFINITY) {
                        making.method = 0;
                    }
                });
            }
            // Where it goes: a list, or the handle dragged onto the view.
            let mut names = vec!["Choose an entity"];
            let shown: Vec<String> = hearers
                .iter()
                .map(|id| {
                    self.world
                        .get(*id)
                        .map(|e| e.name.clone())
                        .unwrap_or_default()
                })
                .collect();
            names.extend(shown.iter().map(String::as_str));
            let mut at = making
                .to
                .and_then(|to| hearers.iter().position(|h| *h == to))
                .map_or(0, |n| n + 1);
            fields::row(ui, "Goes to", |ui| {
                let handle = fields::drag_handle(ui, Icon::Link, "Drag onto an entity in the view");
                if handle.drag_started() {
                    egui::DragAndDrop::set_payload(
                        ui.ctx(),
                        LinkDrag {
                            sender: making.sender,
                        },
                    );
                }
                if fields::dropdown(ui, "Goes to", &mut at, &names, f32::INFINITY) {
                    making.to = at.checked_sub(1).and_then(|n| hearers.get(n).copied());
                    making.method = 0;
                }
            });
            let sent = events.get(making.event);
            let methods = match (sent, making.to) {
                (Some(sent), Some(to)) => fitting(&self.world, to, &sent.event.takes, checked),
                _ => Vec::new(),
            };
            if let (Some(sent), Some(to)) = (sent, making.to) {
                if methods.is_empty() {
                    let name = self.world.get(to).map_or("It", |e| e.name.as_str());
                    fields::tip_line_in(
                        ui,
                        &format!(
                            "{name} has no method taking what {} carries. Write one in one of its \
                             components, such as `method {}`.",
                            sent.event.name,
                            game::code::Signature {
                                name: format!("on{}", sent.event.name),
                                takes: sent.event.takes.clone(),
                            }
                            .shown()
                        ),
                        colour::TEXT_META,
                    );
                } else {
                    let names: Vec<String> =
                        methods.iter().map(|(m, f)| format!("{m}.{f}")).collect();
                    let names: Vec<&str> = names.iter().map(String::as_str).collect();
                    making.method = making.method.min(methods.len() - 1);
                    fields::row(ui, "Runs", |ui| {
                        fields::dropdown(ui, "Runs", &mut making.method, &names, f32::INFINITY);
                    });
                }
            }
            ui.horizontal(|ui| {
                let ready = sent.is_some() && !methods.is_empty();
                if ui
                    .add_enabled_ui(ready, |ui| widgets::primary(ui, "Add link"))
                    .inner
                    .clicked()
                {
                    done = Some(true);
                }
                if widgets::plain(ui, "Cancel").clicked() {
                    done = Some(false);
                }
            });
            if done == Some(true)
                && let (Some(sent), Some(to), Some((module, method))) =
                    (sent, making.to, methods.get(making.method))
            {
                let link = Link {
                    from: sent.from.clone(),
                    event: sent.event.name.clone(),
                    to,
                    module: module.clone(),
                    method: method.clone(),
                };
                self.pending_link = Some((making.sender, link));
            }
        });
        self.links_tab.making = match done {
            Some(_) => None,
            None => Some(making),
        };
        if let Some((sender, link)) = self.pending_link.take() {
            self.add_link(sender, link);
        }
    }

    /// Adds `link` to what `sender` sends: one undo step.
    pub(super) fn add_link(&mut self, sender: EntityId, link: Link) {
        let Some(entity) = self.world.get_mut(sender) else {
            return;
        };
        if entity.links.contains(&link) || entity.links.len() >= game::links::MOST_LINKS {
            return;
        }
        let step = format!(
            "Add link {} → {}.{}",
            event_words(&link),
            link.module,
            link.method
        );
        entity.links.push(link);
        self.commit(&step);
        self.message = Some(step);
    }

    /// The form's handle dropped on the entity `id` in the view: the link
    /// being made goes to it.
    pub(super) fn dropped_link_on(&mut self, drag: LinkDrag, id: EntityId) {
        if let Some(making) = &mut self.links_tab.making
            && making.sender == drag.sender
        {
            making.to = Some(id);
            making.method = 0;
        }
    }

    /// Removes the link made in the editor numbered `index` that `sender`
    /// sends: one undo step.
    fn remove_link(&mut self, sender: EntityId, index: usize) {
        let Some(entity) = self.world.get_mut(sender) else {
            return;
        };
        if index >= entity.links.len() {
            return;
        }
        let link = entity.links.remove(index);
        let step = format!("Remove link {}", event_words(&link));
        self.commit(&step);
        self.message = Some(step);
    }
}

/// A link written in code as a row: a code mark's colour on its event, the
/// method it runs, and its file and line in the accent. Whether it was
/// clicked (to open its file).
fn code_row(ui: &mut egui::Ui, link: &game::code::CodeLink) -> bool {
    let method = match &link.module {
        Some(module) => format!("{module}.{}", link.method),
        None => link.method.clone(),
    };
    let place = format!("{}:{}", link.file, link.line);
    let event = if link.unlink {
        format!("unlink {}", link.event_written())
    } else {
        link.event_written()
    };
    let (response, _) = fields::link_row(
        ui,
        &event,
        colour::KIND_CODE,
        &[(&method, colour::TEXT_PRIMARY), (&place, colour::ACCENT)],
        false,
        false,
        &format!("{event} → {method}, written in {place}"),
    );
    response
        .on_hover_text(format!("Written in code: open {}", link.file))
        .clicked()
}

/// One thing an entity points at as a row: what it is to the entity, then
/// its name, in red when it's gone.
fn pointer_row(ui: &mut egui::Ui, pointer: &Pointer) -> bool {
    let top = ui.cursor().top();
    fields::row(ui, pointer.what, |ui| {
        let ink = if pointer.gone {
            colour::ERROR_TEXT
        } else {
            colour::TEXT_PRIMARY
        };
        widgets::shortened(ui, &pointer.name, text::row(), ink);
    });
    if pointer.gone {
        let fix = if pointer.entity {
            "It was deleted: choose another on its card in Properties."
        } else {
            "It isn't in the project any more: choose another, or put it back."
        };
        fields::tip_line_in(ui, fix, colour::ERROR_TEXT);
    }
    // A row that leads somewhere is clicked to go there.
    if pointer.goes.is_none() {
        return false;
    }
    let row = Rect::from_min_max(
        egui::pos2(ui.max_rect().left(), top),
        egui::pos2(ui.max_rect().right(), ui.cursor().top()),
    );
    let response = ui
        .interact(
            row,
            ui.id().with(("points at", pointer.what)),
            egui::Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Go to it");
    if response.hovered() {
        ui.painter()
            .rect_filled(row, 2.0, colour::ROW_HOVER.gamma_multiply(0.5));
    }
    response.clicked()
}

#[cfg(test)]
#[path = "links_tab_tests.rs"]
mod tests;
