//! The Screen page: a screen file (`.cscreen`) opened on
//! a tab of its own. Its parts are listed on the left
//! (`screen_elements.rs`), it's drawn over the level in the middle
//! (`screen_canvas.rs`), and the picked part's settings are on the right
//! (`screen_card.rs`). Saved with Ctrl + S, as every page is.

use super::Editor;
use super::doc_tabs::Front;
use super::screen_canvas::{Canvas, Held, canvas, pin_ways};
use super::screen_card::settings_card;
use super::screen_draw::Frame;
use super::screen_elements::{Act, act_on, element_list, holds_part};
use super::screen_pen::Pen;
use super::screen_pieces::drop_piece;
use super::screen_tools::{ScreenTool, TOOLS_W, tool_key, tools};
use super::screen_values::{Trying, hidden_by};
use super::screen_view::draw_safe_area;
use super::steps::Steps;
use crate::ui::theme::{colour, size};
use crate::ui::tool_bar::key_hints;
use eframe::egui::{self, Rect, Sense, Ui, vec2};
use eframe::egui_wgpu;
use game::screens::{self, Element, Screen, Shows};
use std::collections::HashSet;

/// A screen open on its tab.
#[derive(Debug)]
pub(crate) struct OpenScreen {
    /// Whether it has changes not saved yet (Ctrl + S saves them).
    pub(super) unsaved: bool,
    /// Its place in the project.
    pub(super) path: String,
    /// Its name, as game code names it.
    pub(super) name: String,
    pub(super) screen: Screen,
    /// The element picked, by its place in the list.
    pub(super) picked: Option<usize>,
    /// The others picked with it, by name: none unless the part they were
    /// picked with is still the one picked.
    also: Also,
    /// The picked element's name as it's being typed, and why it can't be.
    pub(super) typed: Option<(String, Option<String>)>,
    /// Earlier and undone versions, for undo and redo.
    pub(super) steps: Steps<Screen>,
    /// How the canvas is looked at over its fit: moved and zoomed.
    pub(super) look: crate::ui::look_around::Look,
    /// A field of the picked element's card to type in next frame.
    pub(super) focus: Option<Focus>,
    /// A part's row being dragged in the list.
    pub(super) dragged: Option<usize>,
    /// The values tried on it: never saved.
    pub(super) trying: Trying,
    /// Where on the canvas a part began to be drawn, in the screen's pixels.
    pub(super) drawing: Option<egui::Pos2>,
    /// Which of its looks the picked part's Reacts card shows: as made,
    /// pointed at or pressed.
    pub(super) reacting: usize,
    /// What the pen is doing.
    pub(super) pen: Pen,
    /// What's being dragged on the canvas.
    pub(super) held: Option<Held>,
    /// How big the picked part was last drawn, in the screen's pixels.
    pub(super) picked_size: Option<[f32; 2]>,
    /// The parts folded away in the list, by name.
    pub(super) folded: HashSet<String>,
    /// The file's text as last read or written here: a file whose text
    /// differs was changed outside, and is taken in.
    pub(super) written: String,
}

/// Parts picked together with another.
#[derive(Debug, Clone, Default, PartialEq)]
struct Also {
    with: String,
    names: Vec<String>,
}

/// A field of the picked element's card brought into focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Focus {
    Name,
    Words,
}

impl OpenScreen {
    /// The screen at `path`, called `name`, as its file, `written`, has it.
    fn new(path: &str, name: &str, screen: Screen, written: String) -> Self {
        Self {
            unsaved: false,
            path: path.to_string(),
            name: name.to_string(),
            screen,
            picked: None,
            also: Also::default(),
            typed: None,
            steps: Steps::default(),
            look: crate::ui::look_around::Look::default(),
            focus: None,
            dragged: None,
            held: None,
            drawing: None,
            reacting: 0,
            pen: Pen::default(),
            trying: Trying::default(),
            picked_size: None,
            folded: HashSet::new(),
            written,
        }
    }

    /// `screen` open, called `name`, for tests.
    #[cfg(test)]
    pub(super) fn for_tests(name: &str, screen: Screen) -> Self {
        let path = format!("{}.cscreen", name.to_lowercase());
        Self::new(&path, name, screen, String::new())
    }

    /// Notes a change since `before`: a drag, or a field being typed in, is
    /// one step to undo, noted as it ends.
    fn keep(&mut self, ui: &Ui, before: Screen) {
        let settled = !ui.input(|i| i.pointer.any_down()) && !ui.ctx().text_edit_focused();
        self.unsaved |= self.screen != before;
        self.steps.watch(before, &self.screen, settled);
    }

    /// Follows its file moved or renamed from `from` to `to` (or its
    /// folder's): it saves there, under its new name.
    pub(super) fn moved(&mut self, from: &str, to: &str) {
        if super::table_page::follow_path(&mut self.path, from, to) {
            let file = self.path.rsplit('/').next().unwrap_or(&self.path);
            self.name = file.split('.').next().unwrap_or(file).to_string();
        }
    }

    /// Its file's place in the project.
    pub(super) fn file(&self) -> &str {
        &self.path
    }

    /// The part picked, by its place in the list.
    pub(super) fn picked(&self) -> Option<usize> {
        self.picked
    }

    /// Every part picked, the one picked last at the front.
    pub(super) fn all_picked(&self) -> Vec<usize> {
        let elements = &self.screen.elements;
        let Some(first) = self.picked.filter(|at| *at < elements.len()) else {
            return Vec::new();
        };
        let mut all = vec![first];
        if self.also.with == elements[first].name {
            let named = |name: &String| elements.iter().position(|e| e.name == *name);
            all.extend(self.also.names.iter().filter_map(named));
        }
        all
    }

    /// The parts picked that aren't in another one picked, which takes them
    /// with it, by name.
    pub(super) fn picked_tops(&self) -> Vec<String> {
        let all = self.all_picked();
        let inside = |at: usize| {
            all.iter()
                .any(|other| *other != at && holds_part(&self.screen, *other, at))
        };
        let tops = all.iter().filter(|at| !inside(**at));
        tops.map(|at| self.screen.elements[*at].name.clone())
            .collect()
    }

    /// Picks the part at `at` alone, or none.
    pub(super) fn pick(&mut self, at: Option<usize>) {
        self.picked = at;
        self.also = Also::default();
        self.typed = None;
    }

    /// Picks the part at `at` with those picked, or lets go of it alone if
    /// it's one of them.
    pub(super) fn pick_more(&mut self, at: usize) {
        let mut all = self.all_picked();
        match all.iter().position(|other| *other == at) {
            Some(n) => {
                all.remove(n);
            }
            None => all.insert(0, at),
        }
        self.pick_all(&all);
    }

    /// Picks every part of `all`, the first as the one picked last.
    pub(super) fn pick_all(&mut self, all: &[usize]) {
        self.pick(all.first().copied());
        if let Some((first, others)) = all.split_first() {
            let name = |at: &usize| self.screen.elements[*at].name.clone();
            self.also = Also {
                with: name(first),
                names: others.iter().map(name).collect(),
            };
        }
    }

    /// Its name, for its tab.
    pub(super) fn name(&self) -> &str {
        &self.name
    }

    /// Whether there's a change to undo (`back`) or redo.
    pub(super) fn can_step(&self, back: bool) -> bool {
        self.steps.can(back)
    }

    /// Undoes (`back`) or redoes the last change; whether there was one.
    /// What's picked stays within the screen.
    pub(super) fn step(&mut self, back: bool) -> bool {
        if !self.steps.step(back, &mut self.screen) {
            return false;
        }
        self.picked = self.picked.filter(|&at| at < self.screen.elements.len());
        self.typed = None;
        true
    }
}

impl Editor {
    /// Opens the screen at `path` in the project on its tab.
    pub(super) fn open_screen(&mut self, path: &str) {
        // Open already in front: brought forward as it is.
        if self.screen_page.as_ref().is_some_and(|p| p.path == path) {
            self.in_front = Front::Screen;
            return;
        }
        // The one in front goes behind, on its own tab, changes and undo
        // kept for when it comes back.
        if let Some(page) = self.screen_page.take() {
            self.screens_behind.push(page);
        }
        // One open behind comes forward as it was left.
        if let Some(at) = self.screens_behind.iter().position(|p| p.path == path) {
            self.screen_page = Some(self.screens_behind.remove(at));
            self.screen_in_front();
            return;
        }
        let Some(library) = &self.library else {
            return;
        };
        let Some(entry) = library.at(path) else {
            return;
        };
        let full = library.full_path(entry);
        let name = entry.stem().to_string();
        match crate::files::read_text(&full, screens::MAX_BYTES)
            .and_then(|text| Ok((screens::read(&text).map_err(|e| e.0)?, text)))
        {
            Ok((screen, written)) => {
                let page = OpenScreen::new(path, &name, screen, written);
                self.screen_page = Some(page);
                self.screen_in_front();
            }
            Err(why) => self.message = Some(format!("Couldn't open {}: {why}", entry.name())),
        }
    }

    /// Puts the screen's tab in front.
    fn screen_in_front(&mut self) {
        self.in_front = Front::Screen;
    }

    /// Makes a new screen in the folder asked for, "Screen" (or
    /// "Screen2"…), with a text on it, and opens it.
    pub(super) fn new_screen_file(&mut self, stem: &str) {
        let folder = self.new_file_folder();
        let Some(library) = &mut self.library else {
            return;
        };
        let extension = screens::EXTENSION;
        let name = format!("{stem}.{extension}");
        let full = library.root().join(&folder).join(&name);
        let screen = Screen {
            design: None,
            stays: false,
            keys: game::screens::Keys::WhileHeld,
            style: Default::default(),
            steps: false,
            player: Default::default(),
            elements: vec![Element::text("Title")],
        };
        if let Err(why) = crate::files::write_whole(&full, screens::write(&screen)) {
            self.message = Some(format!("Couldn't make {name}: {why}"));
            return;
        }
        library.rescan();
        let path = if folder.is_empty() {
            name.clone()
        } else {
            format!("{folder}/{name}")
        };
        self.message = Some(format!("Made {name}"));
        self.open_screen(&path);
    }

    /// Undoes (`back`) or redoes a change to the open screen, saving it;
    /// what the status bar says.
    pub(super) fn step_screen(&mut self, back: bool) -> String {
        let Some(page) = &mut self.screen_page else {
            return String::new();
        };
        let done = page.step(back);
        let name = page.name.clone();
        if done {
            page.unsaved = true;
        }
        super::steps::said(done, back, &name)
    }

    /// Saves the open screen; whether it's saved.
    pub(super) fn save_screen(&mut self) -> bool {
        let (Some(page), Some(library)) = (&mut self.screen_page, &self.library) else {
            return false;
        };
        let full = library.root().join(&page.path);
        let text = screens::write(&page.screen);
        match crate::files::write_whole(&full, &text) {
            Ok(()) => {
                page.written = text;
                page.unsaved = false;
                true
            }
            Err(why) => {
                self.message = Some(format!("Couldn't save {}: {why}", page.name));
                false
            }
        }
    }

    /// Takes in the open screen's file when it was changed outside the
    /// editor (its text differs from what was last read or written here),
    /// as a step Ctrl + Z can take back; a file that doesn't read is left
    /// alone, and the screen as it's shown kept.
    pub(super) fn follow_screen_file(&mut self) {
        let (Some(page), Some(library)) = (&mut self.screen_page, &self.library) else {
            return;
        };
        let full = library.root().join(&page.path);
        let Ok(text) = crate::files::read_text(&full, screens::MAX_BYTES) else {
            return;
        };
        if text == page.written {
            return;
        }
        let Ok(screen) = screens::read(&text) else {
            return;
        };
        let was = std::mem::replace(&mut page.screen, screen);
        page.steps.note(was);
        page.written = text;
        page.typed = None;
        page.focus = None;
        page.dragged = None;
        if page
            .picked
            .is_some_and(|at| at >= page.screen.elements.len())
        {
            page.picked = None;
        }
        self.message = Some(format!("{} changed outside, taken in", page.name));
    }

    /// Draws the Screen page over `area`.
    /// What the screen's Properties offer: the Library's pictures, the
    /// picked picture element's pieces, and the project's sounds.
    fn screen_choices(&self) -> (Vec<(String, String)>, Vec<String>, Vec<String>) {
        let picture_choices = self.picture_choices();
        let sounds: Vec<String> = self
            .library
            .as_ref()
            .map(|l| {
                super::code_cards::sound_files(l)
                    .into_iter()
                    .map(|(name, _)| name)
                    .collect()
            })
            .unwrap_or_default();
        // The pieces of the picked element's picture, for its Piece row.
        let picked_picture = self.screen_page.as_ref().and_then(|page| {
            match &page.screen.elements.get(page.picked?)?.shows {
                Shows::Picture { picture, .. } => Some(picture.clone()),
                _ => None,
            }
        });
        let pieces: Vec<String> = picked_picture
            .map(|key| {
                self.pieces_of(&key)
                    .iter()
                    .map(|p| p.name.clone())
                    .collect()
            })
            .unwrap_or_default();
        (picture_choices, pieces, sounds)
    }

    /// The screen's settings in the Properties slot, where everything else
    /// is edited: the screen's own, or the picked element's.
    pub(super) fn screen_properties(&mut self, ui: &mut Ui, area: Rect) {
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let (picture_choices, pieces, sounds) = self.screen_choices();
        let checked = self.code.last.as_ref();
        let mut lists = checked.map_or_else(Default::default, |c| c.lists.clone());
        // A table's rows are the game's own as well.
        let tables = checked.map_or(&[][..], |c| &c.tables);
        lists
            .types
            .extend(tables.iter().map(|(_, t)| t.row_name.clone()));
        lists.types.sort();
        let Some(page) = &mut self.screen_page else {
            return;
        };
        let quiet = match page.all_picked()[..] {
            [] => "The screen".to_string(),
            [at] => page.screen.elements[at].name.clone(),
            ref all => format!("{} parts", all.len()),
        };
        let head = crate::ui::frame::column_head(ui, area, "Properties", &quiet, "");
        let before = page.screen.clone();
        let fonts = &self.screen_fonts;
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(head.shrink(size::CARD_GAP)));
        egui::ScrollArea::vertical()
            .id_salt("screen settings")
            .auto_shrink([false, false])
            .show(&mut side, |ui| {
                settings_card(
                    ui,
                    page,
                    &picture_choices,
                    &pieces,
                    fonts.names(),
                    &sounds,
                    &lists,
                );
            });
        page.keep(ui, before);
    }

    /// The open screen's parts, in the column on the left.
    pub(super) fn screen_elements(&mut self, ui: &mut Ui, area: Rect) {
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let Some(page) = &mut self.screen_page else {
            return;
        };
        let before = page.screen.clone();
        element_list(ui, area, page);
        page.keep(ui, before);
    }

    /// The Screen page's middle: the window it's tried in, the level behind
    /// it, and the screen drawn on that as the game would.
    pub(super) fn screen_page(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        gpu: Option<&egui_wgpu::RenderState>,
    ) {
        ui.painter().rect_filled(area, 0.0, colour::APP);
        self.screen_keys(ui);
        let Some(page) = &self.screen_page else {
            return;
        };
        let state = page.trying.state(page, &self.screens_played);
        let shown = [(page.name.clone(), page.screen.clone())];
        let pictures = self.screen_pictures(ui.ctx(), &shown, Some(&state));
        let view = self.screen_view;
        let window = view.window().map(|v| v as f32);
        let Some(page) = &mut self.screen_page else {
            return;
        };
        // Clear of the pills over it and the keys under it.
        let clear = size::PILL_H + 2.0 * size::OVERLAY_INSET;
        let mut room = area.shrink2(vec2(size::CARD_GAP * 2.0, clear));
        room.min.x = area.left() + TOOLS_W;
        let whole = (room.width() / window[0])
            .min(room.height() / window[1])
            .max(0.001);
        let fitted = Rect::from_center_size(room.center(), egui::Vec2::from(window) * whole);
        // Looked around as every view is: middle or right drag, the wheel, F.
        let response = ui.interact(area, ui.id().with("screen canvas"), Sense::click_and_drag());
        page.look.steer(ui, &response, area, true);
        let glass = page.look.rect(area, fitted);
        let scale = glass.width() / window[0];
        let fit = self.pixels.fit_shape(window, self.pixels.shapes);
        let picture = Rect::from_min_size(
            glass.min + egui::Vec2::from(fit.offset) * scale,
            egui::Vec2::from(fit.size) * scale,
        );
        ui.painter().rect_filled(glass, 0.0, colour::VIEWPORT);
        ui.painter().rect_stroke(
            glass,
            0.0,
            egui::Stroke::new(size::LINE, colour::STRONG_LINE),
            egui::StrokeKind::Outside,
        );
        if view.level
            && let Some(gpu) = gpu
        {
            let dots = scale * ui.ctx().pixels_per_point();
            let shrunk = render::ShapeFit {
                size: fit.size.map(|v| v * dots),
                offset: fit.offset.map(|v| v * dots),
                scale: fit.scale.map(|v| v * dots),
                resolution: fit.resolution,
            };
            self.draw_behind(ui, gpu, glass, shrunk);
        }
        let dropped = self.piece_let_go(ui, &response);
        let resolution = self.pixels.resolution;
        let fonts = &self.screen_fonts;
        let Some(page) = &mut self.screen_page else {
            return;
        };
        let before = page.screen.clone();
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(area));
        let frame = Frame {
            rect: picture,
            resolution,
            seen: fit.resolution,
            dots: 1.0 / scale,
            sizes: view.sizes,
        };
        let mut on = Canvas {
            frame,
            glass,
            room: area,
            response,
            pictures: &pictures,
            state: &state,
            gone: hidden_by(&state),
            fonts,
            snap: view.snap,
            tool: &mut self.screen_tool,
            picture: self.screen_piece.as_ref(),
        };
        inside.set_clip_rect(area.intersect(ui.clip_rect()));
        if let (Some(piece), Some(at)) = (dropped, ui.ctx().pointer_latest_pos()) {
            let ground = frame.ground(&page.screen);
            let at = (at - ground.origin) / ground.scale;
            drop_piece(page, &piece, at.into(), ground.size);
        }
        canvas(&mut inside, page, &mut on);
        page.keep(ui, before);
        if let Some(safe) = view.safe_area(glass.intersect(picture)) {
            draw_safe_area(&ui.painter().with_clip_rect(area), safe);
        }
        self.screen_pills(ui, area, fitted.width());
        let under = area.min + vec2(size::OVERLAY_INSET, clear);
        tools(ui, under, &mut self.screen_tool);
        let hints: &[(&str, &str)] = match self.screen_tool {
            ScreenTool::Pen => &PEN_HINTS,
            _ => &HINTS,
        };
        key_hints(ui, area, area.bottom() - size::OVERLAY_INSET, hints);
    }

    /// The keys over the open screen, while nothing is typed in: the arrows
    /// move what's picked a pixel, Ctrl + D copies it, Esc lets go of it.
    fn screen_keys(&mut self, ui: &Ui) {
        let Some(page) = &mut self.screen_page else {
            return;
        };
        if ui.ctx().text_edit_focused() || egui::Popup::is_any_open(ui.ctx()) {
            return;
        }
        if let Some(tool) = ui.input_mut(tool_key) {
            self.screen_tool = tool;
        }
        // Esc puts the tool down first, then lets go of what's picked.
        let esc =
            |i: &mut egui::InputState| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
        if self.screen_tool != ScreenTool::Select && ui.input_mut(esc) {
            // The pen first lets go of what it's drawing, or of a point.
            if self.screen_tool != ScreenTool::Pen || !page.pen.let_go() {
                self.screen_tool = ScreenTool::Select;
            }
            page.drawing = None;
        }
        let Some(&at) = page.all_picked().first() else {
            return;
        };
        let before = page.screen.clone();
        let none = egui::Modifiers::NONE;
        let (moved, copied, let_go) = ui.input_mut(|i| {
            let mut pressed = |key| i.consume_key(none, key) as i8 as f32;
            let across = pressed(egui::Key::ArrowRight) - pressed(egui::Key::ArrowLeft);
            let down = pressed(egui::Key::ArrowDown) - pressed(egui::Key::ArrowUp);
            let let_go = pressed(egui::Key::Escape) > 0.0;
            let copied = i.consume_shortcut(&super::commands::DUPLICATE);
            ([across, down], copied, let_go)
        });
        if moved != [0.0, 0.0] {
            let tops = page.picked_tops();
            for element in &mut page.screen.elements {
                if tops.contains(&element.name) {
                    let ways = pin_ways(element.pin);
                    for n in 0..2 {
                        element.offset[n] += moved[n] * ways[n];
                    }
                }
            }
        }
        if copied {
            act_on(page, at, Act::Duplicate);
        }
        if let_go {
            page.pick(None);
        }
        page.keep(ui, before);
    }
}

/// What the mouse and keys do with the pen in hand.
const PEN_HINTS: [(&str, &str); 5] = [
    ("Click", "a point"),
    ("Drag", "a bend"),
    ("Alt click", "sharp or round"),
    ("Enter", "finish"),
    ("Esc", "let go"),
];

/// What the keys do on the canvas.
const HINTS: [(&str, &str); 6] = [
    ("1-8", "tools"),
    ("Shift", "pick more"),
    ("Arrows", "move by one"),
    ("Ctrl D", "copy"),
    ("Delete", "take away"),
    ("F", "fit it all"),
];

#[cfg(test)]
#[path = "screen_page_tests.rs"]
mod tests;
