//! Project settings › Input (the design's screen 13, trimmed to
//! what games use now): the game's actions as a table, a row each with
//! its keys and gamepad buttons, the picked one's card beside it (its
//! name, Button or Axis, its bindings, Remove), and a test box showing it
//! as it's pressed. A binding is added by pressing it: the next key,
//! mouse button or gamepad button (Esc calls it off). Every change is kept
//! in the project file at once, and game code's `Action` follows.

use super::Editor;
use crate::ui::fields;
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets::{self, Cap};
use eframe::egui::{self, Align, Align2, Layout, Rect, Sense, Ui, pos2, vec2};
use game::input::{Action, Actions, Devices, Frame, PAD_BUTTONS};

/// Which of an action's lists a binding goes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Slot {
    /// A button's inputs.
    Inputs,
    Left,
    Right,
    Down,
    Up,
}

impl Slot {
    /// The list in `action`, if it has one of this kind.
    fn list(self, action: &mut Action) -> Option<&mut Vec<String>> {
        match (self, action) {
            (Slot::Inputs, Action::Button(inputs)) => Some(inputs),
            (Slot::Left, Action::Axis { left, .. }) => Some(left),
            (Slot::Right, Action::Axis { right, .. }) => Some(right),
            (Slot::Down, Action::Axis { down, .. }) => Some(down),
            (Slot::Up, Action::Axis { up, .. }) => Some(up),
            _ => None,
        }
    }
}

/// The page's own state.
#[derive(Default)]
pub(crate) struct InputPage {
    /// The action picked in the table, by name.
    picked: Option<String>,
    /// Waiting for an input to bind: the action, its list, and the
    /// gamepad buttons already down then (only a new one counts).
    listening: Option<(String, Slot, Vec<String>)>,
    /// What's typed in the table's search.
    search: String,
    /// The picked action's name as it's being typed, and why it can't be
    /// that, if it can't.
    typed: Option<(String, Option<String>)>,
    /// Whether the name's field takes the keyboard next: the action was
    /// just added.
    name_first: bool,
    /// Where the keycap saying it's listening was last drawn: a click on
    /// it binds that mouse button, a click elsewhere calls it off.
    listening_cap: Option<Rect>,
    /// The test box's own view of the devices, the gamepad's buttons down
    /// at the last frame, and the input pressed last.
    devices: Devices,
    pad_was: Vec<String>,
    last: Option<String>,
    frame: Frame,
    /// What a row's right-click menu asked, done once the actions can be
    /// changed.
    asked: Option<(String, RowAct)>,
    /// The table's column the actions are sorted by.
    sort: Option<super::table_page::Sort>,
    /// A binding being changed, taken off while the new one is listened
    /// for, put back if that's called off.
    replacing: Option<(String, usize)>,
}

/// What an action's row menu does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RowAct {
    Rename,
    Duplicate,
    Delete,
}

impl Editor {
    /// Draws Project settings › Input: the tools, the table, the picked
    /// action's card and the test box.
    pub(super) fn input_tab(&mut self, ui: &mut Ui) {
        let pad = self
            .gamepads
            .read(self.trigger_counts())
            .unwrap_or_default();
        let pad_down: Vec<String> = pad.buttons.iter().map(|b| format!("Pad {b}")).collect();
        let mut page = std::mem::take(&mut self.input_page);
        let mut actions = self.actions.clone();
        page.feed(
            ui,
            &actions,
            &pad_down,
            (pad.sticks, self.stick_dead_zone()),
        );
        let mut changed = page.heard(ui, &mut actions, &pad_down);
        changed |= page.tools(ui, &mut actions);
        changed |= page.do_asked(&mut actions);
        ui.add_space(size::CARD_GAP);
        let whole = ui.available_rect_before_wrap();
        let side_w = size::INPUT_SIDE_W.min(whole.width() / 2.0);
        let table = whole.with_max_x(whole.right() - side_w - size::launcher::CARD_GAP);
        let side = whole.with_min_x(whole.right() - side_w);
        // Clicked in, the table has the Delete key: it deletes the picked
        // action, done next frame as a row menu's Delete is.
        self.claim_keys(ui, table, super::commands::KeysOn::Input);
        if self.delete_key_on(ui, super::commands::KeysOn::Input)
            && let Some(picked) = page.picked.clone()
        {
            page.asked = Some((picked, RowAct::Delete));
        }
        let mut table_ui = ui.new_child(egui::UiBuilder::new().max_rect(table));
        egui::ScrollArea::vertical()
            .id_salt("input table")
            .auto_shrink([false, false])
            .show(&mut table_ui, |ui| page.table(ui, &actions));
        let mut side_ui = ui.new_child(egui::UiBuilder::new().max_rect(side));
        egui::ScrollArea::vertical()
            .id_salt("input card")
            .auto_shrink([false, false])
            .show(&mut side_ui, |ui| {
                ui.spacing_mut().item_spacing.y = size::CARD_GAP;
                changed |= page.card(ui, &mut actions);
                page.test_box(ui, &actions);
            });
        self.input_page = page;
        if changed {
            self.set_actions(actions);
        }
        // The test box and the gamepad are watched while the tab shows.
        ui.ctx().request_repaint();
    }

    /// The game's actions are now `actions`: kept in the project file.
    pub(super) fn set_actions(&mut self, actions: Actions) {
        if actions == self.actions {
            return;
        }
        self.actions = actions;
        let Some(project) = &mut self.project else {
            return;
        };
        project.file.actions = Some(crate::project::saved_actions(&self.actions));
        if let Err(why) = project.save() {
            self.message = Some(format!("Couldn't keep the game's input actions: {why}"));
        }
    }
}

impl InputPage {
    /// Feeds the test box what was pressed this frame, unless a binding is
    /// being listened for or words are being typed.
    fn feed(
        &mut self,
        ui: &Ui,
        actions: &Actions,
        pad_down: &[String],
        (sticks, dead_zone): (game::input::Sticks, f32),
    ) {
        let typing = ui.ctx().egui_wants_keyboard_input();
        let (events, focused) = ui.input(|i| (i.events.clone(), i.focused));
        if !focused || self.listening.is_some() {
            self.devices.release_all();
        } else {
            for event in events {
                let pressed_name = match event {
                    egui::Event::Key {
                        key,
                        pressed,
                        repeat: false,
                        ..
                    } if !typing => Some((key.name().to_string(), pressed)),
                    egui::Event::PointerButton {
                        button, pressed, ..
                    } => mouse_name(button).map(|n| (n.to_string(), pressed)),
                    _ => None,
                };
                if let Some((name, pressed)) = pressed_name {
                    self.devices.set(&name, pressed);
                    if pressed {
                        self.last = Some(name);
                    }
                }
            }
            for button in PAD_BUTTONS {
                let name = format!("Pad {button}");
                let down = pad_down.contains(&name);
                if down && !self.pad_was.contains(&name) {
                    self.last = Some(name.clone());
                }
                self.devices.set(&name, down);
            }
            self.devices.set_sticks(sticks);
        }
        self.pad_was = pad_down.to_vec();
        self.devices.set_dead_zone(dead_zone);
        self.frame = self.devices.sample(actions);
    }

    /// Binds what was pressed while listening. Whether it bound one.
    fn heard(&mut self, ui: &Ui, actions: &mut Actions, pad_down: &[String]) -> bool {
        let Some((name, slot, before)) = self.listening.clone() else {
            return false;
        };
        let events = ui.input(|i| i.events.clone());
        match heard_input(&events, pad_down, &before, self.listening_cap) {
            Heard::Nothing => false,
            Heard::CalledOff => {
                self.listening = None;
                // A binding being changed stays as it was.
                match self.replacing.take() {
                    Some((old, at)) => {
                        let added = add_input(actions, &name, slot, &old);
                        if added {
                            put_back(actions, &name, slot, at);
                        }
                        added
                    }
                    None => false,
                }
            }
            Heard::Input(input) => {
                self.listening = None;
                let added = add_input(actions, &name, slot, &input);
                let replaced = self.replacing.take();
                if let Some((_, at)) = replaced.as_ref()
                    && added
                {
                    put_back(actions, &name, slot, *at);
                }
                added || replaced.is_some()
            }
        }
    }

    /// The row over the table: the search and Add action. Whether an
    /// action was added.
    fn tools(&mut self, ui: &mut Ui, actions: &mut Actions) -> bool {
        let mut added = false;
        ui.horizontal(|ui| {
            fields::search_box(
                ui,
                "Find action or key",
                &mut self.search,
                "Find action or key",
                size::SEARCH_BOX_W,
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let room = actions.0.len() < game::input::MOST_ACTIONS;
                let add = ui
                    .add_enabled_ui(room, |ui| widgets::primary(ui, "+ Add action"))
                    .inner;
                if add.clicked() {
                    let name = free_name(actions, "NewAction");
                    actions.0.insert(name.clone(), Action::Button(Vec::new()));
                    self.picked = Some(name.clone());
                    self.typed = Some((name, None));
                    self.name_first = true;
                    added = true;
                }
            });
        });
        added
    }

    /// The table: a row per action matching the search, a click picks it;
    /// the clashes under it.
    fn table(&mut self, ui: &mut Ui, actions: &Actions) {
        let clashes = actions.clashes();
        let words = self.search.trim().to_lowercase();
        widgets::table_card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let width = ui.available_width();
            let (head, _) =
                ui.allocate_exact_size(vec2(width, size::COLUMN_HEADER_H), Sense::hover());
            for (n, title) in ["ACTION", "TYPE", "KEYBOARD AND MOUSE", "GAMEPAD"]
                .into_iter()
                .enumerate()
            {
                // A click on a heading sorts by it, as in data tables.
                let cell = column(head, n).with_max_y(head.bottom());
                let heading = ui
                    .interact(cell, ui.id().with(("input head", n)), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if heading.clicked() {
                    self.sort = super::table_page::Sort::clicked(self.sort, n);
                }
                widgets::words(
                    ui,
                    cell,
                    Align2::LEFT_CENTER,
                    &format!("{title}{}", super::table_page::Sort::arrow(self.sort, n)),
                    text::column_title(),
                    colour::TEXT_META,
                );
            }
            let mut shown: Vec<(&String, &Action)> = actions.0.iter().collect();
            super::table_page::Sort::order(self.sort, &mut shown, |(name, action), place| {
                match place {
                    0 => (*name).clone(),
                    1 => kind_name(action).to_string(),
                    n => action
                        .inputs()
                        .into_iter()
                        .filter(|i| is_pad(i) == (n == 3))
                        .collect::<Vec<_>>()
                        .join(" "),
                }
            });
            for (name, action) in shown {
                let inputs = action.inputs();
                let found = format!("{name} {}", inputs.join(" ")).to_lowercase();
                if !words.split_whitespace().all(|w| found.contains(w)) {
                    continue;
                }
                let clashing: Vec<&str> = clashes
                    .iter()
                    .filter(|(_, a, b)| a == name || b == name)
                    .map(|(input, _, _)| input.as_str())
                    .collect();
                let row = self.row(ui, name, action, &clashing);
                if row.clicked() || row.secondary_clicked() {
                    self.picked = Some(name.clone());
                    self.typed = None;
                }
                // A double-click renames it, in its card's name field.
                if row.double_clicked() {
                    self.asked = Some((name.clone(), RowAct::Rename));
                }
                row.context_menu(|ui| {
                    ui.set_width(size::FILE_MENU_W);
                    for (word, act) in
                        [("Rename", RowAct::Rename), ("Duplicate", RowAct::Duplicate)]
                    {
                        if widgets::menu_row(ui, word, "").clicked() {
                            self.asked = Some((name.clone(), act));
                            ui.close();
                        }
                    }
                    widgets::menu_line(ui);
                    if widgets::menu_row(ui, "Delete", "").clicked() {
                        self.asked = Some((name.clone(), RowAct::Delete));
                        ui.close();
                    }
                });
            }
            if actions.0.is_empty() {
                let (room, _) =
                    ui.allocate_exact_size(vec2(width, size::INPUT_ROW_H), Sense::hover());
                widgets::words(
                    ui,
                    column(room, 0),
                    Align2::LEFT_CENTER,
                    "No actions yet: Add action makes one.",
                    text::row(),
                    colour::TEXT_META,
                );
            }
            for (input, a, b) in &clashes {
                // A click on a clash goes to it: the first action picked.
                if clash_band(ui, input, a, b).clicked() {
                    self.picked = Some(a.clone());
                    self.typed = None;
                }
            }
        });
    }

    /// One action's row. Its response, for the pick.
    fn row(&self, ui: &mut Ui, name: &str, action: &Action, clashing: &[&str]) -> egui::Response {
        let picked = self.picked.as_deref() == Some(name);
        let (rect, row) = crate::ui::frame::table_row(ui, size::INPUT_ROW_H, name, picked);
        let name_w = widgets::width_of(ui, name, text::row());
        widgets::words(
            ui,
            column(rect, 0),
            Align2::LEFT_CENTER,
            name,
            text::row(),
            colour::TEXT_PRIMARY,
        );
        if !clashing.is_empty() {
            let left = column(rect, 0).left() + name_w + size::GAP;
            let spot = Rect::from_center_size(
                pos2(left + size::ICON_SMALL / 2.0, rect.center().y),
                vec2(size::ICON_SMALL, size::ICON_SMALL),
            );
            crate::ui::icons::icon(ui.painter(), spot, Icon::Warning, colour::WARNING);
        }
        widgets::words(
            ui,
            column(rect, 1),
            Align2::LEFT_CENTER,
            kind_name(action),
            text::row(),
            colour::TEXT_LABEL,
        );
        for (n, pad) in [(2, false), (3, true)] {
            let room = column(rect, n).with_max_x(if n == 2 {
                column(rect, 3).left() - size::GAP
            } else {
                rect.right() - size::GAP
            });
            let mut caps = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(room)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            caps.set_clip_rect(room.intersect(ui.clip_rect()));
            caps.spacing_mut().item_spacing.x = size::ROW_GAP;
            for input in action.inputs().into_iter().filter(|i| is_pad(i) == pad) {
                let cap = if clashing.contains(&input) {
                    Cap::Clash
                } else {
                    Cap::Bound
                };
                widgets::keycap(&mut caps, input_in_table(input), cap, false);
            }
        }
        row
    }

    /// Does what a row's menu asked last frame. Whether the actions
    /// changed.
    fn do_asked(&mut self, actions: &mut Actions) -> bool {
        let Some((name, act)) = self.asked.take() else {
            return false;
        };
        let Some(action) = actions.0.get(&name).cloned() else {
            return false;
        };
        match act {
            RowAct::Rename => {
                self.picked = Some(name.clone());
                self.typed = Some((name, None));
                self.name_first = true;
                false
            }
            RowAct::Duplicate => {
                if actions.0.len() >= game::input::MOST_ACTIONS {
                    return false;
                }
                let copy = free_name(actions, &name);
                actions.0.insert(copy.clone(), action);
                self.picked = Some(copy);
                self.typed = None;
                true
            }
            RowAct::Delete => {
                actions.0.remove(&name);
                if self.picked.as_deref() == Some(name.as_str()) {
                    self.picked = None;
                    self.typed = None;
                }
                self.listening = None;
                true
            }
        }
    }

    /// The picked action's card: its name, Button or Axis, its bindings
    /// and Remove. Whether anything changed.
    fn card(&mut self, ui: &mut Ui, actions: &mut Actions) -> bool {
        let Some(name) = self
            .picked
            .clone()
            .filter(|n| actions.0.contains_key(n))
            .or_else(|| actions.0.keys().next().cloned())
        else {
            return false;
        };
        self.picked = Some(name.clone());
        let mut changed = false;
        let mut remove = false;
        let mut renamed: Option<String> = None;
        widgets::card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = size::ROW_GAP;
            ui.horizontal(|ui| {
                widgets::label(ui, &name, text::card_name(), colour::TEXT_EMPHASIS);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    remove =
                        fields::icon_button(ui, Icon::Trash, &format!("Remove {name}")).clicked();
                });
            });
            ui.add_space(size::ROW_GAP);
            renamed = self.name_row(ui, actions, &name);
            let Some(action) = actions.0.get_mut(&name) else {
                return;
            };
            fields::row(ui, "Type", |ui| {
                let mut axis = matches!(action, Action::Axis { .. });
                if widgets::segmented(ui, "Type", &mut axis, &[(false, "Button"), (true, "Axis")]) {
                    *action = switched(action);
                    self.listening = None;
                    changed = true;
                }
            });
            ui.add_space(size::ROW_GAP);
            changed |= self.bindings(ui, &name, action);
            ui.add_space(size::ROW_GAP);
            let call = match action {
                Action::Button(_) => format!("Input.isPressed(Action.{name})"),
                Action::Axis { .. } => format!("Input.axis(Action.{name})"),
            };
            ui.horizontal(|ui| {
                widgets::label(ui, "In code:", text::small(), colour::TEXT_META);
                widgets::label(ui, &call, text::mono(), colour::TEXT_PRIMARY);
            });
        });
        if let Some(new) = renamed {
            let action = actions.0.remove(&name);
            if let Some(action) = action {
                actions.0.insert(new.clone(), action);
            }
            self.picked = Some(new);
            changed = true;
        }
        if remove {
            actions.0.remove(&name);
            self.picked = None;
            self.typed = None;
            self.listening = None;
            changed = true;
        }
        changed
    }

    /// The name, typed over: kept on Enter or a click elsewhere when game
    /// code can use it, otherwise said why under it. The new name, if it
    /// changed.
    fn name_row(&mut self, ui: &mut Ui, actions: &Actions, name: &str) -> Option<String> {
        let (mut typed, mut why) = self
            .typed
            .take()
            .unwrap_or_else(|| (name.to_string(), None));
        let done = fields::row(ui, "Name", |ui| {
            let field = fields::text_box(ui, "Action's name", &mut typed, "Jump", f32::INFINITY);
            if std::mem::take(&mut self.name_first) {
                fields::choose_all(ui, &field, &typed);
                return false;
            }
            if field.changed() {
                why = name_trouble(actions, name, typed.trim());
            }
            field.lost_focus()
        });
        if let Some(why) = &why {
            ui.colored_label(colour::ERROR_TEXT, why);
        }
        let wanted = typed.trim().to_string();
        if done {
            if why.is_none() && wanted != name {
                self.typed = None;
                return Some(wanted);
            }
            // Left as it was when what's typed can't be used.
            self.typed = None;
            return None;
        }
        self.typed = Some((typed, why));
        None
    }

    /// The action's bindings: one list for a button, one per way for an
    /// axis and its sticks, each binding a keycap with ×, then + to listen
    /// for another. Whether anything changed.
    fn bindings(&mut self, ui: &mut Ui, name: &str, action: &mut Action) -> bool {
        let mut changed = false;
        widgets::label(ui, "Bindings", text::row(), colour::TEXT_META);
        let slots: &[(Slot, &str)] = match action {
            Action::Button(_) => &[(Slot::Inputs, "Inputs")],
            Action::Axis { .. } => &[
                (Slot::Left, "Left"),
                (Slot::Right, "Right"),
                (Slot::Down, "Down"),
                (Slot::Up, "Up"),
            ],
        };
        for &(slot, label) in slots {
            let Some(list) = slot.list(action) else {
                continue;
            };
            let listening = self
                .listening
                .as_ref()
                .is_some_and(|(n, s, _)| n == name && *s == slot);
            let mut listen = false;
            fields::row(ui, label, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(size::ROW_GAP, size::ROW_GAP);
                    let mut gone = None;
                    let mut change = None;
                    for (n, input) in list.iter().enumerate() {
                        let (cap, removed) =
                            widgets::keycap(ui, &shown_input(input), Cap::Bound, true);
                        if removed {
                            gone = Some(n);
                        } else if cap.on_hover_text("Click to change it").clicked() {
                            change = Some(n);
                        }
                    }
                    if let Some(n) = gone {
                        list.remove(n);
                        changed = true;
                    }
                    // A key clicked: taken off and listened for again, in
                    // its place in the list once the new one is heard.
                    if let Some(n) = change.filter(|_| !listening) {
                        self.replacing = Some((list.remove(n), n));
                        listen = true;
                        changed = true;
                    }
                    if listening {
                        let cap =
                            widgets::keycap(ui, "Press a key… Esc cancels", Cap::Listening, false);
                        self.listening_cap = Some(cap.0.rect);
                    } else if list.len() < game::input::MOST_INPUTS {
                        let add = if slot == Slot::Inputs {
                            "+ Add binding"
                        } else {
                            "+"
                        };
                        listen = widgets::dashed_button(ui, add)
                            .on_hover_text("Then press the key, mouse button or gamepad button")
                            .clicked();
                    }
                });
            });
            if listen {
                self.listening = Some((name.to_string(), slot, self.pad_was.clone()));
                self.listening_cap = None;
            }
        }
        if let Action::Axis { sticks, .. } = action {
            fields::row(ui, "Sticks", |ui| {
                ui.horizontal(|ui| {
                    for (stick, label) in game::input::STICKS
                        .iter()
                        .zip(["Left stick", "Right stick"])
                    {
                        let mut on = sticks.iter().any(|s| s == stick);
                        if fields::checkbox(ui, label, &mut on).changed() {
                            if on {
                                sticks.push((*stick).to_string());
                            } else {
                                sticks.retain(|s| s != stick);
                            }
                            changed = true;
                        }
                        widgets::label(ui, label, text::row(), colour::TEXT_LABEL);
                        ui.add_space(size::GAP);
                    }
                });
            });
        }
        changed
    }

    /// The test box: the picked action as it is now, and the input pressed
    /// last with the actions it sets off.
    fn test_box(&self, ui: &mut Ui, actions: &Actions) {
        let Some(name) = self.picked.as_ref().filter(|n| actions.0.contains_key(*n)) else {
            return;
        };
        let state = self.frame.get(name);
        widgets::card(ui, |ui| {
            ui.horizontal(|ui| {
                let side = size::INPUT_RING;
                let (spot, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
                let painter = ui.painter();
                let ring = side / 2.0 - size::LINE;
                painter.circle_stroke(
                    spot.center(),
                    ring,
                    egui::Stroke::new(size::LINE, colour::STRONG_LINE),
                );
                let (dot, lit) = match actions.0[name] {
                    Action::Axis { .. } => (
                        spot.center() + vec2(state.axis[0], -state.axis[1]) * (ring - 6.0),
                        state.held,
                    ),
                    Action::Button(_) => (spot.center(), state.held),
                };
                let ink = if lit {
                    colour::ACCENT
                } else {
                    colour::STRONG_LINE
                };
                painter.circle_filled(dot, 5.0, ink);
                ui.vertical(|ui| {
                    widgets::label(ui, "Test input", text::card_title(), colour::TEXT_PRIMARY);
                    let now = match actions.0[name] {
                        Action::Axis { .. } => {
                            format!("{name}  x {:.2}  y {:.2}", state.axis[0], state.axis[1])
                        }
                        Action::Button(_) if state.held => format!("{name}  held"),
                        Action::Button(_) => format!("{name}  not held"),
                    };
                    widgets::label(ui, &now, text::mono(), colour::TEXT_BODY);
                    let last = match &self.last {
                        Some(input) => {
                            let hit: Vec<&str> = actions
                                .0
                                .iter()
                                .filter(|(_, a)| a.inputs().contains(&input.as_str()))
                                .map(|(n, _)| n.as_str())
                                .collect();
                            if hit.is_empty() {
                                format!("Last: {}, no action", shown_input(input))
                            } else {
                                format!("Last: {} → {}", shown_input(input), hit.join(", "))
                            }
                        }
                        None => "Press a key to try it".to_string(),
                    };
                    widgets::label(ui, &last, text::mono(), colour::TEXT_META);
                });
            });
        });
    }
}

/// Where column `n` of the table starts in `row`.
fn column(row: Rect, n: usize) -> Rect {
    const SHARES: [f32; 4] = [0.0, 0.24, 0.36, 0.72];
    let left = row.left() + size::ROW_PAD + SHARES[n] * (row.width() - size::ROW_PAD);
    Rect::from_min_max(pos2(left, row.top()), row.max)
}

/// A clash under the table: "Space sets off both Attack and Jump."
fn clash_band(ui: &mut Ui, input: &str, a: &str, b: &str) -> egui::Response {
    let said = format!(
        "{} sets off both {a} and {b}: both happen on one press.",
        shown_input(input)
    );
    egui::Frame::new()
        .fill(colour::CLASH_BAND)
        .inner_margin(egui::Margin::symmetric(
            size::ROW_PAD as i8,
            size::GAP as i8,
        ))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (spot, _) = ui
                    .allocate_exact_size(vec2(size::ICON_SMALL, size::ICON_SMALL), Sense::hover());
                crate::ui::icons::icon(ui.painter(), spot, Icon::Warning, colour::WARNING);
                widgets::label(ui, &said, text::row(), colour::WARNING);
            });
        })
        .response
        .interact(Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!("Go to {a}"))
}

/// Moves the last binding of `name`'s `slot` to place `at`: a changed
/// binding goes where the old one was.
fn put_back(actions: &mut Actions, name: &str, slot: Slot, at: usize) {
    if let Some(list) = actions.0.get_mut(name).and_then(|a| slot.list(a))
        && let Some(last) = list.pop()
    {
        list.insert(at.min(list.len()), last);
    }
}

/// What's heard while listening for a binding.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Heard {
    Nothing,
    CalledOff,
    Input(String),
}

/// What `events` and the gamepad's buttons down say while listening:
/// Esc, or a click away from the listening keycap (`cap`), calls it off;
/// otherwise the first key pressed or mouse button clicked on the keycap,
/// or a gamepad button not down when listening started (`before`).
pub(super) fn heard_input(
    events: &[egui::Event],
    pad_down: &[String],
    before: &[String],
    cap: Option<Rect>,
) -> Heard {
    for event in events {
        match event {
            egui::Event::Key {
                key: egui::Key::Escape,
                pressed: true,
                ..
            } => return Heard::CalledOff,
            egui::Event::Key {
                key,
                pressed: true,
                repeat: false,
                ..
            } => return Heard::Input(key.name().to_string()),
            egui::Event::PointerButton {
                pos,
                button,
                pressed: true,
                ..
            } => {
                if !cap.is_some_and(|c| c.contains(*pos)) {
                    return Heard::CalledOff;
                }
                if let Some(name) = mouse_name(*button) {
                    return Heard::Input(name.to_string());
                }
            }
            _ => {}
        }
    }
    match pad_down.iter().find(|b| !before.contains(b)) {
        Some(button) => Heard::Input(button.clone()),
        None => Heard::Nothing,
    }
}

/// Adds `input` to `name`'s `slot` list, unless it's there already or the
/// list is full. Whether it did.
pub(super) fn add_input(actions: &mut Actions, name: &str, slot: Slot, input: &str) -> bool {
    let Some(list) = actions.0.get_mut(name).and_then(|a| slot.list(a)) else {
        return false;
    };
    if !game::input::valid_input(input)
        || list.iter().any(|i| i == input)
        || list.len() >= game::input::MOST_INPUTS
    {
        return false;
    }
    list.push(input.to_string());
    true
}

/// Why `wanted` can't be `was`'s new name, if it can't.
pub(super) fn name_trouble(actions: &Actions, was: &str, wanted: &str) -> Option<String> {
    if wanted == was {
        None
    } else if wanted.is_empty() {
        Some("An action needs a name.".to_string())
    } else if actions.0.contains_key(wanted) {
        Some(format!("There's an action called {wanted} already."))
    } else if !game::bridge::usable_action(wanted) {
        Some(
            "Use letters, digits and _, starting with a letter, and not one of Cas's own words."
                .to_string(),
        )
    } else {
        None
    }
}

/// `base`, or `base2`, `base3`… whichever no action has.
pub(super) fn free_name(actions: &Actions, base: &str) -> String {
    (1..)
        .map(|n| {
            if n == 1 {
                base.to_string()
            } else {
                format!("{base}{n}")
            }
        })
        .find(|n| !actions.0.contains_key(n))
        .unwrap_or_default()
}

/// `action` as the other kind: a button's inputs push an axis right (one
/// press moves it one way); an axis's keys all press a button.
pub(super) fn switched(action: &Action) -> Action {
    match action {
        Action::Button(inputs) => Action::Axis {
            left: Vec::new(),
            right: inputs.clone(),
            down: Vec::new(),
            up: Vec::new(),
            sticks: Vec::new(),
        },
        Action::Axis { .. } => Action::Button(
            action
                .inputs()
                .into_iter()
                .filter(|i| !game::input::STICKS.contains(i))
                .take(game::input::MOST_INPUTS)
                .map(str::to_string)
                .collect(),
        ),
    }
}

/// "Button" or "Axis".
fn kind_name(action: &Action) -> &'static str {
    match action {
        Action::Button(_) => "Button",
        Action::Axis { .. } => "Axis",
    }
}

/// Whether `input` is a gamepad's.
fn is_pad(input: &str) -> bool {
    input.starts_with("Pad ")
}

/// An input as the page shows it: a gamepad's sticks as words.
pub(super) fn shown_input(input: &str) -> String {
    match input {
        "Pad LeftStick" => "Left stick".to_string(),
        "Pad RightStick" => "Right stick".to_string(),
        _ => input.to_string(),
    }
}

/// An input in the table, where its column says which device: a
/// gamepad's without `Pad `.
fn input_in_table(input: &str) -> &str {
    match input {
        "Pad LeftStick" => "Left stick",
        "Pad RightStick" => "Right stick",
        _ => input.trim_start_matches("Pad "),
    }
}

/// A mouse button's name as inputs write it.
pub(super) fn mouse_name(button: egui::PointerButton) -> Option<&'static str> {
    match button {
        egui::PointerButton::Primary => Some("Mouse Left"),
        egui::PointerButton::Secondary => Some("Mouse Right"),
        egui::PointerButton::Middle => Some("Mouse Middle"),
        _ => None,
    }
}

#[cfg(test)]
#[path = "input_page_tests.rs"]
mod tests;
