//! Project settings › Graphics: what the game draws with outside the editor
//! and in what order, how smoothly, and, beside it, this computer's own
//! graphics and buttons to play the game with each.

use super::Editor;
use crate::graphics::{self, Card, Mode, NoCard, Settings, Vsync};
use crate::player::{self, Asked};
use crate::ui::fields::{self, Number};
use crate::ui::theme::{colour, size, text};
use crate::ui::{frame, widgets};
use eframe::egui::{self, Rect, Ui};
use std::sync::mpsc::{Receiver, channel};

/// This computer's graphics, looked for on a worker the first time the page
/// is in front.
#[derive(Debug, Default)]
pub(super) struct ThisComputer {
    looking: Option<Receiver<Vec<(Mode, String)>>>,
    /// Each mode there's a card for, with its name.
    found: Option<Vec<(Mode, String)>>,
}

impl ThisComputer {
    fn look(&mut self, ctx: &egui::Context) {
        if self.found.is_none() && self.looking.is_none() {
            let (send, looking) = channel();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = send.send(graphics::on_this_computer());
                ctx.request_repaint();
            });
            self.looking = Some(looking);
        }
        if let Some(found) = self.looking.as_ref().and_then(|l| l.try_recv().ok()) {
            self.found = Some(found);
            self.looking = None;
        }
    }
}

/// The three places in the order, as chosen from `order`: a mode each, or
/// none.
fn places(order: &[Mode]) -> [Option<Mode>; 3] {
    let mut modes = order.iter().filter(|m| **m != Mode::Compatibility);
    std::array::from_fn(|_| modes.next().copied())
}

/// `order` with `mode` in place `at`: one already in another place changes
/// places with it.
fn with(order: &[Mode], at: usize, mode: Option<Mode>) -> Vec<Mode> {
    let mut places = places(order);
    let was = places[at];
    if let Some(other) = (0..3).find(|n| *n != at && mode.is_some() && places[*n] == mode) {
        places[other] = was;
    }
    places[at] = mode;
    places.into_iter().flatten().collect()
}

/// When a mode is the one used, in a line.
fn about(mode: Mode) -> &'static str {
    match mode {
        Mode::DirectX12 => "Windows 10 and later",
        Mode::Vulkan => "Most cards since 2016",
        Mode::OpenGl => "Older cards, some laptops",
        Mode::Compatibility => "No graphics card needed",
    }
}

impl Editor {
    /// The page's rows, each kept in the project file as it changes.
    pub(super) fn graphics_rows(&mut self, ui: &mut Ui) {
        let Some(project) = &self.project else {
            return;
        };
        let was = project.file.graphics.clone();
        let mut now = was.clone();
        every_row(ui, &mut now);
        if now == was {
            return;
        }
        if let Some(project) = &mut self.project {
            project.file.graphics = now;
            if let Err(why) = project.save() {
                self.message = Some(format!("Couldn't keep the graphics settings: {why}"));
            }
        }
    }

    /// The right side while the page is in front: this computer's graphics,
    /// and playing the game with each.
    pub(super) fn graphics_beside(&mut self, ui: &mut Ui, area: Rect) {
        self.this_computer.look(ui.ctx());
        let under = frame::column_head(ui, area, "Graphics here", "", "");
        let mut inside = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(under.shrink(size::CARD_GAP))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        let ui = &mut inside;
        let mine = self.card();
        let none = Vec::new();
        let found = self.this_computer.found.as_ref();
        fields::card(ui, "Your computer", |ui| {
            if let Some((name, drawing)) = &mine {
                fields::row(ui, "The editor", |ui| {
                    widgets::label(ui, drawing, text::row(), colour::TEXT_BODY)
                });
                fields::row(ui, "Card", |ui| {
                    widgets::shortened(ui, name, text::row(), colour::TEXT_BODY)
                });
            }
            let all = found.unwrap_or(&none);
            let words = match found {
                None => "Looking…".to_string(),
                Some(_) => all
                    .iter()
                    .map(|(m, _)| m.name())
                    .collect::<Vec<_>>()
                    .join(", "),
            };
            fields::row(ui, "It can use", |ui| {
                widgets::shortened(ui, &words, text::row(), colour::TEXT_BODY)
            });
        });
        ui.add_space(size::CARD_GAP);
        let mut play = None;
        fields::card(ui, "Try it in its own window", |ui| {
            widgets::sentence(
                ui,
                "Plays the game as others will, from its first level, as last saved.",
            );
            ui.add_space(size::GAP);
            if widgets::primary(ui, "Play").clicked() {
                play = Some(None);
            }
            for (mode, card) in found.unwrap_or(&none) {
                ui.add_space(size::GAP);
                if widgets::plain(ui, &format!("Play in {}", mode.name()))
                    .on_hover_text(card)
                    .clicked()
                {
                    play = Some(Some(*mode));
                }
            }
        });
        if let Some(mode) = play {
            self.play_outside(mode);
        }
    }

    /// Starts the game in the player, drawn by `mode` or by what it finds.
    fn play_outside(&mut self, mode: Option<Mode>) {
        let saved = self.save_pages_for_play();
        let Some(project) = &self.project else {
            return;
        };
        let asked = Asked {
            project: project.root.clone(),
            graphics: mode,
            beside: true,
            ..Asked::default()
        };
        let started = player::program().and_then(|program| {
            std::process::Command::new(program)
                .args(player::arguments(&asked))
                .spawn()
                .map_err(|e| e.to_string())
        });
        self.message = Some(match started {
            Err(why) => format!("The game couldn't be started in its own window: {why}"),
            Ok(_) if self.any_unsaved() => {
                "Playing in its own window, as last saved: some changes here aren't saved yet"
                    .into()
            }
            Ok(_) if !saved.is_empty() => {
                format!("Saved {}, and playing in its own window", saved.join(", "))
            }
            Ok(_) => "Playing in its own window".into(),
        });
    }
}

/// Every setting of what a game draws with, for the project or for one of
/// its exports.
pub(super) fn every_row(ui: &mut Ui, now: &mut Settings) {
    fields::section_caps(ui, "What it draws with");
    drawing_rows(ui, now);
    fields::section_caps(ui, "Smoothness");
    smooth_rows(ui, now);
    fields::section_caps(ui, "Memory");
    memory_rows(ui, now);
    fields::section_caps(ui, "For players");
    if fields::setting_row(
        ui,
        "Players can choose",
        "What a player picks on the options screen counts: the graphics mode, vertical sync, most frames and full screen. Off, the game keeps to what's set here.",
        !now.players_choose,
        |ui| {
            fields::checkbox(ui, "Players can choose", &mut now.players_choose);
        },
    ) {
        now.players_choose = true;
    }
}

fn drawing_rows(ui: &mut Ui, now: &mut Settings) {
    let new = Settings::default();
    let mut own = !now.order.is_empty();
    if fields::setting_row(
        ui,
        "Graphics",
        "Automatic takes the best one the player's computer has, and the next if it fails. Or choose which, and in what order.",
        own,
        |ui| {
            let choices = [(false, "Automatic"), (true, "Choose…")];
            widgets::segmented(ui, "Graphics", &mut own, &choices);
        },
    ) {
        own = false;
    }
    if own && now.order.is_empty() {
        now.order = Mode::ALL[..3].to_vec();
    } else if !own {
        now.order.clear();
    }
    order_row(ui, now);
    if fields::setting_row(
        ui,
        "Compatibility mode",
        "Draws with the processor when no graphics card will do: old computers, virtual ones, broken drivers. Slower, and it looks the same.",
        now.compatibility != new.compatibility,
        |ui| {
            let choices = [
                (NoCard::Never, "Never"),
                (NoCard::IfNeeded, "If needed"),
                (NoCard::Always, "Always"),
            ];
            widgets::segmented(ui, "Compatibility mode", &mut now.compatibility, &choices);
        },
    ) {
        now.compatibility = new.compatibility;
    }
    if fields::setting_row(
        ui,
        "Remember what worked",
        "A mode that failed on a player's computer isn't tried again until its driver changes, so the game starts at once.",
        !now.remember,
        |ui| {
            fields::checkbox(ui, "Remember what worked", &mut now.remember);
        },
    ) {
        now.remember = true;
    }
    if fields::setting_row(
        ui,
        "Graphics card",
        "On a computer with two. Battery saver suits most 2D games.",
        now.card != new.card,
        |ui| {
            let cards = [Card::First, Card::Saving, Card::Fastest];
            let names = ["Let Windows choose", "Battery saver", "The fastest"];
            let mut at = cards.iter().position(|c| *c == now.card).unwrap_or(0);
            if fields::dropdown(ui, "Graphics card", &mut at, &names, f32::INFINITY) {
                now.card = cards[at];
            }
        },
    ) {
        now.card = new.card;
    }
    if fields::setting_row(
        ui,
        "If the driver stops",
        "Starts drawing again by itself, where the player was, rather than closing.",
        !now.recover,
        |ui| {
            fields::checkbox(ui, "If the driver stops", &mut now.recover);
        },
    ) {
        now.recover = true;
    }
}

/// The modes in order, side by side; when the project chooses, each a
/// dropdown.
fn order_row(ui: &mut Ui, now: &mut Settings) {
    let own = !now.order.is_empty();
    let chosen = if own { &now.order } else { &Mode::ALL.to_vec() };
    let shown = places(chosen);
    let last = now.compatibility != NoCard::Never;
    let mut change = None;
    let (row, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), size::ORDER_CARD_H),
        egui::Sense::hover(),
    );
    let row = row.with_min_x(row.left() + size::SETTING_INDENT);
    let wide = (row.width() - size::GAP * 3.0) / 4.0;
    for (at, when) in ["First", "Then", "Then", "Last"].into_iter().enumerate() {
        let mode = match at {
            3 => last.then_some(Mode::Compatibility),
            _ if now.compatibility == NoCard::Always => None,
            _ => shown[at],
        };
        let left = row.left() + (wide + size::GAP) * at as f32;
        let spot = Rect::from_min_size(egui::pos2(left, row.top()), egui::vec2(wide, row.height()));
        ui.painter().rect(
            spot,
            size::radius::CARD,
            colour::CARD,
            egui::Stroke::new(size::LINE, colour::CARD_BORDER),
            egui::StrokeKind::Inside,
        );
        let mut card = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(spot.shrink(size::PANEL_CARD_PAD))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        card.set_clip_rect(spot);
        card.spacing_mut().item_spacing.y = 2.0;
        widgets::label(&mut card, when, text::small(), colour::TEXT_META);
        if own && at < 3 {
            // The first place always has one.
            let mut modes: Vec<Option<Mode>> = Mode::ALL[..3].iter().copied().map(Some).collect();
            if at > 0 {
                modes.push(None);
            }
            let names: Vec<&str> = modes
                .iter()
                .map(|m| m.map_or("Nothing", Mode::name))
                .collect();
            let mut pick = modes.iter().position(|m| *m == shown[at]).unwrap_or(0);
            let name = format!("Graphics, place {}", at + 1);
            if fields::dropdown(&mut card, &name, &mut pick, &names, f32::INFINITY) {
                change = Some((at, modes[pick]));
            }
        } else {
            let name = mode.map_or("Nothing", Mode::name);
            widgets::label(&mut card, name, text::card_title(), colour::TEXT_BODY);
            let note = mode.map_or("", about);
            widgets::shortened(&mut card, note, text::small(), colour::TEXT_META);
        }
    }
    ui.add_space(size::GAP);
    if let Some((at, mode)) = change {
        now.order = with(&now.order, at, mode);
    }
}

fn smooth_rows(ui: &mut Ui, now: &mut Settings) {
    let new = Settings::default();
    if fields::setting_row(
        ui,
        "Vertical sync",
        "On waits for the screen, so the picture never tears. Quick shows the newest frame with no wait, where the computer can.",
        now.vsync != new.vsync,
        |ui| {
            let choices = [
                (Vsync::Off, "Off"),
                (Vsync::On, "On"),
                (Vsync::Quick, "Quick"),
            ];
            widgets::segmented(ui, "Vertical sync", &mut now.vsync, &choices);
        },
    ) {
        now.vsync = new.vsync;
    }
    let frames = Number::whole(0.0, f64::from(graphics::MOST_FRAMES));
    if fields::setting_row(
        ui,
        "Most frames a second",
        "Beyond the screen's own, more only makes heat. 0 for no limit.",
        now.most_frames != new.most_frames,
        |ui| {
            fields::number_box(
                ui,
                "Most frames a second",
                &mut now.most_frames,
                &frames,
                f32::INFINITY,
            );
        },
    ) {
        now.most_frames = new.most_frames;
    }
    if fields::setting_row(
        ui,
        "Most when away",
        "While another window is in front. 0 for no limit.",
        now.most_away != new.most_away,
        |ui| {
            fields::number_box(
                ui,
                "Most when away",
                &mut now.most_away,
                &frames,
                f32::INFINITY,
            );
        },
    ) {
        now.most_away = new.most_away;
    }
    if fields::setting_row(
        ui,
        "Frames made ahead",
        "1 answers buttons soonest. 2 is steadier on slow computers.",
        now.frames_ahead != new.frames_ahead,
        |ui| {
            let choices = [(1, "1"), (2, "2"), (3, "3")];
            widgets::segmented(ui, "Frames made ahead", &mut now.frames_ahead, &choices);
        },
    ) {
        now.frames_ahead = new.frames_ahead;
    }
    if fields::setting_row(
        ui,
        "Between ticks",
        "Moves things smoothly between ticks on fast screens. They're drawn up to one tick later. In the editor's Game tab too.",
        now.between_ticks,
        |ui| {
            fields::checkbox(ui, "Between ticks", &mut now.between_ticks);
        },
    ) {
        now.between_ticks = false;
    }
}

fn memory_rows(ui: &mut Ui, now: &mut Settings) {
    let new = Settings::default();
    if fields::setting_row(
        ui,
        "Biggest picture sheet",
        "Pictures are drawn from shared sheets this big, in pixels a side. A card that can't take it uses smaller ones by itself.",
        now.biggest_sheet != new.biggest_sheet,
        |ui| {
            let choices = graphics::SHEETS.map(|side| (side, side.to_string()));
            let choices: Vec<(u32, &str)> = choices.iter().map(|(n, w)| (*n, w.as_str())).collect();
            widgets::segmented(
                ui,
                "Biggest picture sheet",
                &mut now.biggest_sheet,
                &choices,
            );
        },
    ) {
        now.biggest_sheet = new.biggest_sheet;
    }
    if fields::setting_row(
        ui,
        "Pictures kept ready",
        "Past this, pictures the level doesn't show are let go, and read again when a level needs them. 0 for no limit.",
        now.pictures_kept != new.pictures_kept,
        |ui| {
            let most = Number::whole(0.0, f64::from(graphics::MOST_KEPT)).unit("MB");
            fields::number_box(
                ui,
                "Pictures kept ready",
                &mut now.pictures_kept,
                &most,
                f32::INFINITY,
            );
        },
    ) {
        now.pictures_kept = new.pictures_kept;
    }
}

#[cfg(test)]
#[path = "graphics_page_tests.rs"]
mod tests;
