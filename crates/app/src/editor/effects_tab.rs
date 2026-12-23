//! Effects, as the mock-up the project lead approved
//! (`docs/design/effects-tab/`): each effect open is a document tab beside
//! the levels' (Phase 5 of the fix list), and while one is in front the
//! ribbon's row makes a new effect and sets how the preview plays (Loop,
//! its speed, what's behind it), the left column lists the project's
//! effects, and the middle has its preview playing over a grid (with
//! Restart, Pause and how far through a round it is), and its emitter as a
//! column of cards in a fixed order (Burst, Where, Particle, Gravity, Sway,
//! Colour over life, Look); the
//! picked card's settings are in Properties. Every change is saved at once
//! and undone a field at a time. Effects are made with no game running.

use super::Editor;
use super::doc_tabs::Front;
use super::steps::Steps;
use crate::library::{AssetId, Kind};
use crate::ui::fields::{self, Number};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::{frame, ribbon, widgets};
use eframe::egui::{self, Align2, Color32, Rect, Sense, Ui, pos2, vec2};
use game::effects::{self, Blend, ColourStop, Effect, Playing, Shape, Where};

/// The emitter column's width, in screen pixels.
const COLUMN_W: f32 = 270.0;
/// The preview's bar at its foot: its height.
const BAR_H: f32 = 30.0;
/// The grid's cell, in game pixels.
const GRID: f32 = 16.0;
/// A seed no play had before, for an effect that isn't baked: from the
/// clock, mixed so seeds taken close together differ in every bit.
pub(crate) fn fresh_seed() -> u64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    // splitmix64's mixing.
    let mut z = now.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}
/// The preview's speeds, and their words.
const SPEEDS: [(f32, &str); 4] = [
    (0.25, "Speed: ¼×"),
    (0.5, "Speed: ½×"),
    (1.0, "Speed: 1×"),
    (2.0, "Speed: 2×"),
];

/// One of an emitter's cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Card {
    /// How many particles start, and when.
    #[default]
    Burst,
    /// Where they start.
    Where,
    /// How each particle starts.
    Particle,
    /// The pull on them.
    Gravity,
    /// How they go from side to side.
    Sway,
    /// Their colour through their life.
    Colour,
    /// How they're drawn.
    Look,
}

impl Card {
    /// Every card, in the column's order, with the stage it's under.
    const ALL: [(Card, &'static str); 7] = [
        (Card::Burst, "SPAWN"),
        (Card::Where, "SPAWN"),
        (Card::Particle, "START"),
        (Card::Gravity, "UPDATE"),
        (Card::Sway, "UPDATE"),
        (Card::Colour, "UPDATE"),
        (Card::Look, "DRAW"),
    ];

    /// Its name, as its card shows it.
    fn name(self) -> &'static str {
        match self {
            Card::Burst => "Burst",
            Card::Where => "Where",
            Card::Particle => "Particle",
            Card::Gravity => "Gravity",
            Card::Sway => "Sway",
            Card::Colour => "Colour over life",
            Card::Look => "Look",
        }
    }
}

/// The preview's start point's ring, across, in screen pixels.
const START_HANDLE: f32 = 14.0;
/// How far Step moves the preview on: one frame at 60 a second.
const STEP_SECONDS: f32 = 1.0 / 60.0;

/// Plays `playing` again from its start, with the same random numbers, to
/// `time` seconds in, a frame at a time, so it's just as it was then.
fn scrub_to(playing: &mut Playing, effect: &Effect, time: f32) {
    playing.restart();
    let mut left = time.max(0.0);
    while left > 0.0 {
        let step = left.min(STEP_SECONDS);
        playing.step(effect, step);
        left -= step;
    }
}

/// What's behind the preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Background {
    /// The view's dark, with a grid.
    #[default]
    Grid,
    /// Plain dark.
    Dark,
    /// Plain light.
    Light,
}

/// An effect open on its tab.
#[derive(Debug)]
pub(crate) struct OpenEffect {
    /// Whether it has changes not saved yet (Ctrl + S saves them).
    pub(super) unsaved: bool,
    /// Its place in the project.
    path: String,
    /// Its name, as people see it.
    name: String,
    effect: Effect,
    steps: Steps<Effect>,
    /// Its preview, playing.
    playing: Playing,
    paused: bool,
    /// Where the preview plays it from, moved from the middle by dragging
    /// its start point, in game pixels. Only the preview's: never saved.
    start: [f32; 2],
    /// How the preview is looked at over its fit: moved and zoomed.
    look: crate::ui::look_around::Look,
}

/// The Effects tab: the effects open and how the preview plays.
#[derive(Debug)]
pub(crate) struct EffectsTab {
    open: Vec<OpenEffect>,
    /// The one in front, by its place in `open`.
    front: Option<usize>,
    /// The card picked: its settings are in Properties.
    card: Card,
    /// Whether the preview starts again once it has finished.
    looping: bool,
    /// How fast the preview plays: 1 is the game's speed.
    speed: f32,
    background: Background,
    /// An effect renamed in the list: its place, what's typed so far, and
    /// whether it started this frame.
    renaming: Option<(String, String, bool)>,
}

impl Default for EffectsTab {
    fn default() -> Self {
        Self {
            open: Vec::new(),
            front: None,
            card: Card::default(),
            looping: true,
            speed: 1.0,
            background: Background::default(),
            renaming: None,
        }
    }
}

impl EffectsTab {
    /// Follows a file's move from `from` to `to` (or its folder's), so
    /// an effect open there is saved where it is.
    pub(super) fn moved(&mut self, from: &str, to: &str) {
        for open in &mut self.open {
            if super::table_page::follow_path(&mut open.path, from, to) {
                let file = open.path.rsplit('/').next().unwrap_or(&open.path);
                open.name = file.split('.').next().unwrap_or(file).to_string();
            }
        }
    }

    /// The effect in front, if one is open.
    fn front_mut(&mut self) -> Option<&mut OpenEffect> {
        self.open.get_mut(self.front?)
    }

    /// Whether the effect in front has a change to undo (`back`) or redo.
    pub(super) fn can_step(&self, back: bool) -> bool {
        self.front
            .and_then(|at| self.open.get(at))
            .is_some_and(|open| open.steps.can(back))
    }
}

impl Editor {
    /// The project's effects, each by its path and name, in the Library's
    /// order.
    fn effect_files(&self) -> Vec<(String, String)> {
        self.library
            .iter()
            .flat_map(|library| library.entries())
            .filter(|e| e.kind == Kind::Effect)
            .map(|e| (e.path.clone(), e.stem().to_string()))
            .collect()
    }

    /// Opens the effect at `path` in the project on its tab, in front,
    /// with the Effects tab in front.
    pub(super) fn open_effect(&mut self, path: &str) {
        if let Some(at) = self.effects.open.iter().position(|o| o.path == path) {
            self.bring_effect_forward(at);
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
        match crate::files::read_text(&full, effects::MAX_BYTES)
            .and_then(|text| effects::read(&text).map_err(|e| e.0))
        {
            Ok(effect) => {
                let seed = effect.seed_or(fresh_seed());
                self.effects.open.push(OpenEffect {
                    unsaved: false,
                    path: path.to_string(),
                    name,
                    effect,
                    steps: Steps::default(),
                    playing: Playing::new(seed),
                    paused: false,
                    start: [0.0, 0.0],
                    look: crate::ui::look_around::Look::default(),
                });
                self.bring_effect_forward(self.effects.open.len() - 1);
            }
            Err(why) => self.message = Some(format!("Couldn't open {}: {why}", entry.name())),
        }
    }

    /// Makes a new effect in the folder asked for, "Effect" (or "Effect2"…),
    /// a burst of sparks, and opens it.
    pub(super) fn new_effect_file(&mut self, stem: &str) {
        let folder = self.new_file_folder();
        let Some(library) = &mut self.library else {
            self.message = Some("Open a project first: effects are kept in it".to_string());
            return;
        };
        let extension = effects::EXTENSION;
        let name = format!("{stem}.{extension}");
        let full = library.root().join(&folder).join(&name);
        if let Err(why) = crate::files::write_whole(&full, effects::write(&Effect::default())) {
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
        self.open_effect(&path);
    }

    /// Undoes (`back`) or redoes a change to the effect in front, saving
    /// it; what the status bar says.
    pub(super) fn step_effect(&mut self, back: bool) -> String {
        let Some(open) = self.effects.front_mut() else {
            return String::new();
        };
        let done = open.steps.step(back, &mut open.effect);
        let name = open.name.clone();
        if done {
            open.unsaved = true;
        }
        super::steps::said(done, back, &name)
    }

    /// Saves the effect in front; whether it's saved.
    pub(super) fn save_effect(&mut self) -> bool {
        let Some(library) = &self.library else {
            return false;
        };
        let Some(open) = self
            .effects
            .front
            .and_then(|at| self.effects.open.get_mut(at))
        else {
            return false;
        };
        let full = library.root().join(&open.path);
        match crate::files::write_whole(&full, effects::write(&open.effect)) {
            Ok(()) => {
                open.unsaved = false;
                true
            }
            Err(why) => {
                self.message = Some(format!("Couldn't save {}: {why}", open.name));
                false
            }
        }
    }

    /// Notes a change to the effect in front as a step once it settles,
    /// marking it unsaved if it changed.
    fn keep_effect(&mut self, ui: &Ui, before: Effect) {
        let settled = !ui.input(|i| i.pointer.any_down()) && !ui.ctx().text_edit_focused();
        let Some(open) = self.effects.front_mut() else {
            return;
        };
        if open.effect != before {
            open.unsaved = true;
        }
        open.steps.watch(before, &open.effect, settled);
    }

    /// The ribbon's row on the Effects tab, after Undo and Redo: New
    /// effect, then the preview's Loop, speed and background.
    pub(super) fn effects_ribbon(&mut self, row: &mut Ui) {
        let new = ribbon::row(row, Icon::Sparkle, "New effect");
        if new.clicked() {
            self.ask_name(super::new_files::NewFile::Effect);
        }
        new.on_hover_text("Make a new effect in the folder asked for: a burst of sparks");
        ribbon::divider(row);
        ribbon::part_name(row, "Preview");
        ribbon::check_row(row, "Loop", &mut self.effects.looping)
            .on_hover_text("Play the preview again once it has finished");
        let words: Vec<&str> = SPEEDS.iter().map(|(_, w)| *w).collect();
        let mut chosen = SPEEDS
            .iter()
            .position(|(s, _)| *s == self.effects.speed)
            .unwrap_or(2);
        if fields::dropdown(row, "Preview speed", &mut chosen, &words, 110.0) {
            self.effects.speed = SPEEDS[chosen].0;
        }
        let backgrounds = ["Background: Grid", "Background: Dark", "Background: Light"];
        let mut chosen = match self.effects.background {
            Background::Grid => 0,
            Background::Dark => 1,
            Background::Light => 2,
        };
        if fields::dropdown(row, "Preview background", &mut chosen, &backgrounds, 150.0) {
            self.effects.background =
                [Background::Grid, Background::Dark, Background::Light][chosen];
        }
    }

    /// The left column on the Effects tab: the project's effects, the one
    /// in front lit; a click opens one.
    pub(super) fn effects_list(&mut self, ui: &mut Ui, area: Rect) {
        let files = self.effect_files();
        let (head, add) =
            frame::column_head_add(ui, area, "Effects", &files.len().to_string(), "New effect");
        let mut inside =
            ui.new_child(egui::UiBuilder::new().max_rect(head.shrink2(vec2(size::GAP, size::GAP))));
        inside.spacing_mut().item_spacing.y = 0.0;
        let front = self
            .effects
            .front
            .and_then(|at| self.effects.open.get(at))
            .map(|o| o.path.clone());
        let mut opened = None;
        let mut act: Option<(String, FileAct)> = None;
        self.claim_keys(ui, area, super::commands::KeysOn::Effects);
        if self.delete_key_on(ui, super::commands::KeysOn::Effects)
            && let Some(front) = &front
        {
            act = Some((front.clone(), FileAct::Delete));
        }
        let mut renamed = None;
        for (path, name) in &files {
            let renaming = matches!(&self.effects.renaming, Some((p, ..)) if p == path);
            let (row, response) = crate::ui::frame::list_row(
                &mut inside,
                Some((Icon::Sparkle, colour::KIND_EFFECT)),
                if renaming { "" } else { name },
                "",
                0,
                front.as_ref() == Some(path),
            );
            if renaming && let Some((_, typed, first)) = &mut self.effects.renaming {
                let left = row.left() + size::ROW_PAD + size::ICON_SMALL + size::GAP - 3.0;
                let field = Rect::from_min_max(
                    pos2(left, row.top() + 1.0),
                    pos2(row.right() - size::GAP, row.bottom() - 1.0),
                );
                let answer = fields::rename_in(
                    &mut inside,
                    field,
                    egui::Id::new(("rename effect", path)),
                    name,
                    typed,
                    *first,
                );
                *first = false;
                match answer {
                    fields::Renamed::Typing => {}
                    fields::Renamed::Leave => self.effects.renaming = None,
                    fields::Renamed::Keep(new) => {
                        self.effects.renaming = None;
                        renamed = Some((path.clone(), new));
                    }
                }
                continue;
            }
            if response.clicked() {
                opened = Some(path.clone());
            }
            if response.double_clicked() {
                act = Some((path.clone(), FileAct::Rename));
            }
            response.context_menu(|ui| {
                if let Some(chosen) = file_menu(ui) {
                    act = Some((path.clone(), chosen));
                }
            });
        }
        if files.is_empty() {
            widgets::sentence(
                &mut inside,
                "No effects yet: New effect, in the ribbon or the + above, makes one in the folder asked for.",
            );
        }
        if add {
            let stem = self.free_effect_stem();
            self.new_effect_file(&stem);
        }
        if let Some(path) = opened {
            self.open_effect(&path);
        }
        if let Some((path, new)) = renamed {
            let file = format!("{new}.{}", effects::EXTENSION);
            self.rename_file(&path, &file);
        }
        match act {
            Some((path, FileAct::Rename)) => {
                let stem = files
                    .iter()
                    .find(|(p, _)| *p == path)
                    .map(|(_, n)| n.clone())
                    .unwrap_or_default();
                self.effects.renaming = Some((path, stem, true));
            }
            Some((path, FileAct::Duplicate)) => {
                if let Some(copy) = self.duplicate_file(&path) {
                    self.open_effect(&copy);
                }
            }
            Some((path, FileAct::ShowInLibrary)) => self.show_in_library(&path),
            Some((path, FileAct::Delete)) => {
                self.close_effect_at(&path);
                self.delete_file(&path);
            }
            None => {}
        }
    }

    /// How many effects are open, each on its tab.
    pub(super) fn effects_open(&self) -> usize {
        self.effects.open.len()
    }

    /// The place of the effect open at `at`.
    pub(super) fn effect_path(&self, at: usize) -> Option<String> {
        self.effects.open.get(at).map(|o| o.path.clone())
    }

    /// Whether the effect open at `at` has changes not saved.
    pub(super) fn effect_unsaved(&self, at: usize) -> bool {
        self.effects.open.get(at).is_some_and(|o| o.unsaved)
    }

    /// The name of the effect open at `at`.
    pub(super) fn effect_name(&self, at: usize) -> Option<String> {
        self.effects.open.get(at).map(|o| o.name.clone())
    }

    /// Which open effect is the one in front, when its tab is.
    pub(super) fn effect_front(&self) -> Option<usize> {
        self.effects.front
    }

    /// A name for a new effect not taken in the folder asked for.
    fn free_effect_stem(&self) -> String {
        let folder = self.library_folder();
        let taken = |stem: &str| {
            let name = format!("{stem}.{}", effects::EXTENSION);
            let path = if folder.is_empty() {
                name
            } else {
                format!("{folder}/{name}")
            };
            self.library.as_ref().is_some_and(|l| l.at(&path).is_some())
        };
        std::iter::once("Effect".to_string())
            .chain((2..1000).map(|n| format!("Effect {n}")))
            .find(|stem| !taken(stem))
            .unwrap_or_else(|| "Effect".to_string())
    }

    /// Closes the effect open on `path`, if it is.
    pub(super) fn close_effect_at(&mut self, path: &str) {
        if let Some(at) = self.effects.open.iter().position(|o| o.path == path) {
            self.effects.open.remove(at);
            self.effects.front = match self.effects.front {
                _ if self.effects.open.is_empty() => None,
                Some(front) if front > at => Some(front - 1),
                Some(front) => Some(front.min(self.effects.open.len() - 1)),
                None => None,
            };
            if self.effects.front.is_none() {
                self.put_behind(Front::Effect);
            }
        }
    }

    /// The middle on the Effects tab: a tab for each effect open, then the
    /// one in front's preview and its emitter's cards.
    /// Whether an effect's tab is in front.
    pub(super) fn effect_in_front(&self) -> bool {
        self.front() == Front::Effect
    }

    /// Brings the open effect `at` to the front, on its tab, every other
    /// page going behind.
    pub(super) fn bring_effect_forward(&mut self, at: usize) {
        self.effects.front = Some(at);
        self.in_front = Front::Effect;
    }

    /// The middle while an effect's tab is in front: its preview and its
    /// emitter's cards.
    pub(super) fn effects_centre(&mut self, ui: &mut Ui, area: Rect) {
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let room = area;
        let Some(at) = self
            .effects
            .front
            .filter(|at| *at < self.effects.open.len())
        else {
            let mut words =
                ui.new_child(egui::UiBuilder::new().max_rect(room.shrink(size::CARD_GAP * 2.0)));
            widgets::sentence(
                &mut words,
                "Pick an effect on the left to open it, or make one with New effect in the ribbon. An effect plays here over a grid as you change it; it's placed in a level with + Component › Effect, or played by game code.",
            );
            return;
        };
        // A picture's look needs its picture ready to draw.
        let look = self.effects.open[at].effect.emitters[0].look.clone();
        let picture = if look.shape == Shape::Picture {
            AssetId::parse(&look.picture).and_then(|id| self.full_texture(ui.ctx(), &id))
        } else {
            None
        };
        let column = Rect::from_min_max(
            pos2((room.right() - COLUMN_W).max(room.left()), room.top()),
            room.max,
        );
        let preview_room = Rect::from_min_max(room.min, pos2(column.left(), room.bottom()));
        ui.painter().vline(
            column.left(),
            room.y_range(),
            egui::Stroke::new(size::LINE, colour::LINE),
        );
        let before = self.effects.open[at].effect.clone();
        let (looping, speed, background) = (
            self.effects.looping,
            self.effects.speed,
            self.effects.background,
        );
        let open = &mut self.effects.open[at];
        open.playing.view = self.pixels.resolution.map(|v| v as f32);
        preview(ui, preview_room, open, looping, speed, background, picture);
        emitter_column(ui, column, open, &mut self.effects.card);
        self.keep_effect(ui, before);
    }

    /// Properties on the Effects tab: the emitter's name and whether it
    /// plays, then the picked card's settings.
    pub(super) fn effects_properties(&mut self, ui: &mut Ui, area: Rect) {
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let card = self.effects.card;
        let head = frame::column_head(ui, area, "Properties", card.name(), "");
        // Only the Look card picks a picture.
        let pictures = if card == Card::Look {
            self.picture_choices()
        } else {
            Vec::new()
        };
        let Some(open) = self.effects.front_mut() else {
            let mut words =
                ui.new_child(egui::UiBuilder::new().max_rect(head.shrink(size::CARD_GAP)));
            widgets::sentence(
                &mut words,
                "Open an effect to see its cards' settings here.",
            );
            return;
        };
        let before = open.effect.clone();
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(head.shrink(size::CARD_GAP)));
        egui::ScrollArea::vertical()
            .id_salt("effect settings")
            .auto_shrink([false, false])
            .show(&mut side, |ui| {
                let mut baked = open.effect.baked.is_some();
                fields::card(ui, "Effect", |ui| {
                    if fields::checkbox_row(ui, "Baked", &mut baked).changed() {
                        // What the preview shows now is what it keeps.
                        open.effect.baked = baked.then(|| open.playing.seed());
                    }
                    fields::tip_line(
                        ui,
                        "Plays the same way every time, as the preview shows it now. Not baked, each play is new.",
                    );
                });
                let emitter = &mut open.effect.emitters[0];
                fields::card(ui, "Emitter", |ui| {
                    fields::row(ui, "Name", |ui| {
                        fields::text_box(
                            ui,
                            "Emitter's name",
                            &mut emitter.name,
                            "Sparks",
                            f32::INFINITY,
                        );
                    });
                    fields::checkbox_row(ui, "Plays", &mut emitter.on);
                });
                card_settings(ui, card, emitter, &pictures);
            });
        if open.effect != before {
            // The preview starts again with what changed.
            open.playing.restart();
        }
        self.keep_effect(ui, before);
    }
}

/// The preview over `area`: the effect playing over its background, from
/// a point a little below the middle, its particle count at the top
/// right; at its foot, Restart, Pause and how far through a round it is.
fn preview(
    ui: &mut Ui,
    area: Rect,
    open: &mut OpenEffect,
    looping: bool,
    speed: f32,
    background: Background,
    picture: Option<(egui::TextureId, [u32; 2])>,
) {
    let painter = ui.painter().with_clip_rect(area);
    let (ground, lines) = match background {
        Background::Grid => (colour::VIEWPORT, Some(colour::LINE)),
        Background::Dark => (colour::APP, None),
        Background::Light => (Color32::from_gray(0xd8), None),
    };
    painter.rect_filled(area, 0.0, ground);
    let stage = Rect::from_min_max(
        area.min,
        pos2(area.right(), area.bottom() - BAR_H - size::GAP),
    );
    // Looked around as every view is: middle or right drag, the wheel, F.
    let stage_click = ui.interact(stage, ui.id().with("effect stage"), Sense::click_and_drag());
    open.look.steer(ui, &stage_click, stage, true);
    // An effect over the whole view shows all of it, round the middle.
    let view = open.playing.view;
    let over_view = open.effect.emitters.iter().any(|e| e.place == Where::View);
    let (zoom, low) = match over_view {
        true => (
            (stage.width() / view[0]).min(stage.height() / view[1]) * 0.9,
            0.5,
        ),
        false => ((stage.height() / 140.0).floor().clamp(1.0, 8.0), 0.62),
    };
    let zoom = zoom * open.look.zoom;
    let middle = open.look.place(
        stage,
        pos2(stage.center().x, stage.top() + stage.height() * low),
    );
    let origin = middle + vec2(open.start[0], -open.start[1]) * zoom;
    if let Some(ink) = lines {
        let step = GRID * zoom;
        let faint = egui::Stroke::new(size::LINE, ink);
        let mut x = middle.x - ((middle.x - stage.left()) / step).floor() * step;
        while x <= stage.right() {
            painter.vline(x, stage.y_range(), faint);
            x += step;
        }
        let mut y = middle.y - ((middle.y - stage.top()) / step).floor() * step;
        while y <= stage.bottom() {
            painter.hline(stage.x_range(), y, faint);
            y += step;
        }
        let strong = egui::Stroke::new(size::LINE, colour::STRONG_LINE);
        painter.hline(stage.x_range(), middle.y, strong);
        painter.vline(middle.x, stage.y_range(), strong);
    }
    // The stage: a click plays it again from the start; its start point,
    // a ring, drags to play it from somewhere else.
    let handle = Rect::from_center_size(origin, vec2(START_HANDLE, START_HANDLE));
    let pressed_on_handle = stage_click
        .interact_pointer_pos()
        .is_some_and(|at| handle.expand(2.0).contains(at));
    if stage_click.drag_started() && pressed_on_handle {
        ui.memory_mut(|m| m.data.insert_temp(ui.id().with("dragging start"), true));
    }
    let dragging =
        ui.memory(|m| m.data.get_temp::<bool>(ui.id().with("dragging start"))) == Some(true);
    if dragging {
        let moved = stage_click.drag_delta() / zoom;
        open.start[0] += moved.x;
        open.start[1] -= moved.y;
        if stage_click.drag_stopped() {
            ui.memory_mut(|m| m.data.remove::<bool>(ui.id().with("dragging start")));
        }
    } else if stage_click.clicked() {
        open.playing.again(open.effect.seed_or(fresh_seed()));
        open.paused = false;
    }
    let lit = dragging
        || stage_click.hovered()
            && stage_click
                .hover_pos()
                .is_some_and(|at| handle.expand(2.0).contains(at));
    painter.circle_stroke(
        origin,
        START_HANDLE / 2.0 - 1.0,
        egui::Stroke::new(
            if lit { 2.0 } else { size::LINE },
            if lit {
                colour::ACCENT
            } else {
                colour::TEXT_META
            },
        ),
    );
    if stage_click.hovered() {
        stage_click
            .on_hover_text("Click to play it again; drag the ring to play it from somewhere else");
    }
    // Where particles start: a box round the start point, or the view.
    for emitter in &open.effect.emitters {
        let edge = match emitter.place {
            Where::Point => continue,
            Where::Box { size: [w, h] } => Rect::from_center_size(origin, vec2(w, h) * zoom),
            Where::View => Rect::from_center_size(middle, vec2(view[0], view[1]) * zoom),
        };
        painter.rect_stroke(
            edge,
            0.0,
            egui::Stroke::new(size::LINE, colour::TEXT_META),
            egui::StrokeKind::Outside,
        );
    }
    // Play on, then draw.
    if !open.paused {
        let step = ui.input(|i| i.stable_dt).min(0.1) * speed;
        open.playing.step(&open.effect, step);
        if open.playing.finished(&open.effect) && looping {
            // Each round takes new random numbers, unless it's baked.
            open.playing.again(open.effect.seed_or(fresh_seed()));
        }
        ui.ctx().request_repaint();
    }
    for (emitter, particles) in open.effect.emitters.iter().zip(&open.playing.particles) {
        for p in particles {
            let [r, g, b, a] = emitter.colour.at(p.share());
            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            let ink = match emitter.look.blend {
                Blend::Normal => {
                    Color32::from_rgba_unmultiplied(byte(r), byte(g), byte(b), byte(a))
                }
                // Light added: its colour with nothing taken from behind.
                Blend::Add => {
                    Color32::from_rgba_premultiplied(byte(r * a), byte(g * a), byte(b * a), 0)
                }
            };
            let at = p.seen(emitter);
            let spot = match emitter.place {
                Where::View => {
                    let [x, y] = effects::over_view(at, [0.0, 0.0], view);
                    // Past the view's edges, they're out of sight.
                    if x.abs() > view[0] / 2.0 || y.abs() > view[1] / 2.0 {
                        continue;
                    }
                    middle + vec2(x, -y) * zoom
                }
                _ => origin + vec2(at[0], -at[1]) * zoom,
            };
            let side = (p.size * zoom).max(1.0);
            // Long, it's drawn along the way it goes.
            let way = p.way().filter(|_| emitter.look.long > 1.0);
            if let Some([x, y]) = way {
                let half = vec2(x, -y) * side * emitter.look.long / 2.0;
                match (emitter.look.shape, picture) {
                    (Shape::Picture, Some((texture, [w, h]))) => {
                        let tall = side * h.max(1) as f32 / w.max(1) as f32 * emitter.look.long;
                        let mut mesh = egui::Mesh::with_texture(texture);
                        mesh.add_rect_with_uv(
                            Rect::from_center_size(spot, vec2(side, tall)),
                            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                            ink,
                        );
                        mesh.rotate(egui::emath::Rot2::from_angle(x.atan2(y)), spot);
                        painter.add(mesh);
                    }
                    _ => {
                        painter
                            .line_segment([spot - half, spot + half], egui::Stroke::new(side, ink));
                    }
                }
                continue;
            }
            match (emitter.look.shape, picture) {
                (Shape::Square, _) => {
                    // Square pixels land on the game's pixels.
                    let corner = pos2(
                        origin.x + ((spot.x - origin.x) / zoom).floor() * zoom,
                        origin.y + ((spot.y - origin.y) / zoom).floor() * zoom,
                    );
                    painter.rect_filled(Rect::from_min_size(corner, vec2(side, side)), 0.0, ink);
                }
                (Shape::Dot, _) => {
                    painter.circle_filled(spot, side, ink.gamma_multiply(0.25));
                    painter.circle_filled(spot, side * 0.55, ink);
                }
                (Shape::Picture, Some((texture, [w, h]))) => {
                    let tall = side * h.max(1) as f32 / w.max(1) as f32;
                    let rect = Rect::from_center_size(spot, vec2(side, tall));
                    painter.image(
                        texture,
                        rect,
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        ink,
                    );
                }
                (Shape::Picture, None) => {
                    painter.rect_stroke(
                        Rect::from_center_size(spot, vec2(side, side)),
                        0.0,
                        egui::Stroke::new(size::LINE, ink),
                        egui::StrokeKind::Inside,
                    );
                }
            }
        }
    }
    // The count, at the top right.
    let count = format!("{} particles", open.playing.alive());
    let width = widgets::width_of(ui, &count, text::mono()) + size::GAP * 2.0;
    let pill = Rect::from_min_size(
        pos2(
            area.right() - width - size::CARD_GAP,
            area.top() + size::CARD_GAP,
        ),
        vec2(width, size::FIELD_H),
    );
    painter.rect_filled(pill, size::radius::SMALL, colour::PILL);
    widgets::words(
        ui,
        pill,
        Align2::CENTER_CENTER,
        &count,
        text::mono(),
        colour::TEXT_BODY,
    );
    // The bar at its foot.
    let bar = Rect::from_min_max(
        pos2(
            area.left() + size::CARD_GAP,
            area.bottom() - BAR_H - size::GAP,
        ),
        pos2(area.right() - size::CARD_GAP, area.bottom() - size::GAP),
    );
    painter.rect_filled(bar, size::radius::SMALL, colour::PILL);
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(bar.shrink2(vec2(size::GAP, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    if fields::icon_button(&mut row, Icon::Reset, "Restart the preview").clicked() {
        open.playing.again(open.effect.seed_or(fresh_seed()));
        open.paused = false;
    }
    let (icon, says) = if open.paused {
        (Icon::Play, "Play the preview")
    } else {
        (Icon::Pause, "Pause the preview")
    };
    if fields::icon_button(&mut row, icon, says).clicked() {
        open.paused = !open.paused;
    }
    // A frame back or on, pausing it: the buttons, or the left and right
    // arrow keys while nothing's being typed in.
    let (mut back, mut on) = (false, false);
    if !ui.ctx().text_edit_focused() && !ui.ctx().any_popup_open() {
        ui.input_mut(|i| {
            back = i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft);
            on = i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight);
        });
    }
    back |=
        fields::icon_button(&mut row, Icon::StepBack, "Step back one frame (pausing it)").clicked();
    on |= fields::icon_button(&mut row, Icon::Step, "Step on one frame (pausing it)").clicked();
    if back {
        open.paused = true;
        let to = (open.playing.time - STEP_SECONDS).max(0.0);
        scrub_to(&mut open.playing, &open.effect, to);
    } else if on {
        open.paused = true;
        open.playing.step(&open.effect, STEP_SECONDS);
    }
    let length = open.effect.length();
    let time = if open.effect.repeats() {
        open.playing.time.rem_euclid(length)
    } else {
        open.playing.time.min(length)
    };
    let said = format!("{time:.2} / {length:.2} s");
    let said_w = widgets::width_of(ui, &said, text::mono()) + size::GAP;
    let track = Rect::from_min_max(
        pos2(row.cursor().left() + size::GAP, bar.center().y - 2.0),
        pos2(bar.right() - said_w - size::GAP * 2.0, bar.center().y + 2.0),
    );
    if track.width() > 8.0 {
        // Dragging along the line moves the preview to that moment,
        // paused there: played again from its start to it.
        let reach = track.expand2(vec2(0.0, BAR_H / 2.0 - 2.0));
        let scrub = ui.interact(reach, ui.id().with("effect scrub"), Sense::click_and_drag());
        if (scrub.dragged() || scrub.clicked())
            && let Some(at) = scrub.interact_pointer_pos()
        {
            let share = ((at.x - track.left()) / track.width()).clamp(0.0, 1.0);
            let round_start = if open.effect.repeats() {
                (open.playing.time / length).floor() * length
            } else {
                0.0
            };
            let target = round_start + share * length;
            scrub_to(&mut open.playing, &open.effect, target);
            open.paused = true;
        }
        if scrub.hovered() {
            scrub.on_hover_text("Drag to move through it");
        }
        painter.rect_filled(track, 2.0, colour::LINE);
        let done = Rect::from_min_max(
            track.min,
            pos2(
                track.left() + track.width() * (time / length).clamp(0.0, 1.0),
                track.bottom(),
            ),
        );
        painter.rect_filled(done, 2.0, colour::ACCENT);
    }
    widgets::words(
        ui,
        Rect::from_min_max(pos2(bar.right() - said_w - size::GAP, bar.top()), bar.max),
        Align2::LEFT_CENTER,
        &said,
        text::mono(),
        colour::TEXT_BODY,
    );
}

/// The emitter's column: its name and whether it plays, then its cards
/// under their stages, each with its settings in short; a click
/// picks one, and Properties shows its settings.
fn emitter_column(ui: &mut Ui, area: Rect, open: &mut OpenEffect, picked: &mut Card) {
    let count = open.effect.emitters.len().to_string();
    let head = frame::column_head(ui, area, "Emitters", "", &count);
    let mut inside = ui
        .new_child(egui::UiBuilder::new().max_rect(head.shrink2(vec2(size::CARD_GAP, size::GAP))));
    let emitter = &mut open.effect.emitters[0];
    // The emitter's bar: its name (a double-click renames it in place)
    // and whether it plays.
    let (bar, bar_click) = inside.allocate_exact_size(
        vec2(inside.available_width(), size::FIELD_H + 8.0),
        Sense::click(),
    );
    inside
        .painter()
        .rect_filled(bar, size::radius::SMALL, colour::SELECT_ROW);
    let renaming_id = inside.id().with("renaming emitter");
    if bar_click.double_clicked() {
        inside.memory_mut(|m| m.data.insert_temp(renaming_id, true));
    }
    let renaming = inside.memory(|m| m.data.get_temp::<bool>(renaming_id)) == Some(true);
    if renaming {
        let field_room = bar
            .shrink2(vec2(size::GAP, 4.0))
            .with_max_x(bar.right() - size::ICON_BUTTON);
        let mut field = inside.new_child(egui::UiBuilder::new().max_rect(field_room));
        let mut name = emitter.name.clone();
        let typed = fields::text_box(
            &mut field,
            "Emitter's name",
            &mut name,
            "Sparks",
            f32::INFINITY,
        );
        if !typed.has_focus() && !typed.lost_focus() {
            typed.request_focus();
        }
        if !name.trim().is_empty() {
            emitter.name = name;
        }
        if typed.lost_focus() {
            inside.memory_mut(|m| m.data.remove::<bool>(renaming_id));
        }
    } else {
        widgets::words(
            &inside,
            bar.shrink2(vec2(size::GAP * 1.5, 0.0)),
            Align2::LEFT_CENTER,
            &emitter.name,
            text::card_title(),
            colour::TEXT_PRIMARY,
        );
        bar_click.on_hover_text("Double-click to rename it");
    }
    let mut toggle = inside.new_child(
        egui::UiBuilder::new()
            .max_rect(bar.shrink2(vec2(size::GAP, 0.0)))
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    fields::checkbox(&mut toggle, "Plays", &mut emitter.on);
    egui::ScrollArea::vertical()
        .id_salt("emitter cards")
        .auto_shrink([false, false])
        .show(&mut inside, |ui| {
            let mut stage = "";
            for (card, under) in Card::ALL {
                if under != stage {
                    stage = under;
                    ui.add_space(size::GAP);
                    widgets::label(ui, under, text::small(), colour::TEXT_FAINT);
                }
                let rows = summary(card, emitter);
                let shown: Vec<(&str, &str)> = rows.iter().map(|(l, v)| (*l, v.as_str())).collect();
                let (response, room) =
                    widgets::summary_card(ui, card.name(), &shown, *picked == card);
                if card == Card::Colour {
                    let strip = Rect::from_min_size(
                        pos2(room.left(), room.top() + size::FIELD_H - 2.0),
                        vec2(room.width(), 10.0),
                    );
                    gradient(ui.painter(), strip, &emitter.colour.stops);
                }
                if response.clicked() {
                    *picked = card;
                }
                ui.add_space(size::GAP / 2.0);
            }
        });
}

/// A card's settings in short, as its card in the column shows them.
fn summary(card: Card, emitter: &effects::Emitter) -> Vec<(&'static str, String)> {
    let two = |[a, b]: [f32; 2], unit: &str| {
        if (a - b).abs() < f32::EPSILON {
            format!("{}{unit}", short(a))
        } else {
            format!("{} – {}{unit}", short(a), short(b))
        }
    };
    let start = &emitter.particle;
    match card {
        Card::Burst => vec![
            ("Count", emitter.burst.count.to_string()),
            (
                "Every",
                emitter
                    .burst
                    .every
                    .map_or("once".to_string(), |e| format!("{} s", short(e))),
            ),
        ],
        Card::Where => vec![(
            "From",
            match emitter.place {
                Where::Point => "a point".to_string(),
                Where::Box { size: [w, h] } => format!("a box, {} × {} px", short(w), short(h)),
                Where::View => "the whole view".to_string(),
            },
        )],
        Card::Particle => vec![
            ("Lifetime", two(start.lifetime, " s")),
            ("Speed", two(start.speed, " px/s")),
            (
                "Direction",
                format!(
                    "{}, {}° spread",
                    way_word(start.direction),
                    short(start.spread)
                ),
            ),
            ("Size", two(start.size, " px")),
        ],
        Card::Gravity => vec![("Pull", short(emitter.gravity.pull))],
        Card::Sway => vec![(
            "Side to side",
            match emitter.sway.far {
                0.0 => "none".to_string(),
                far => format!("{} px, {} s", short(far), short(emitter.sway.every)),
            },
        )],
        Card::Colour => vec![("", String::new())],
        Card::Look => vec![
            (
                "Picture",
                match emitter.look.shape {
                    Shape::Square => "Square",
                    Shape::Dot => "Soft dot",
                    Shape::Picture => "A picture",
                }
                .to_string()
                    + &match emitter.look.long {
                        1.0 => String::new(),
                        long => format!(", {}× long", short(long)),
                    },
            ),
            (
                "Blend",
                match emitter.look.blend {
                    Blend::Normal => "Normal".to_string(),
                    Blend::Add => "Adds light".to_string(),
                },
            ),
        ],
    }
}

/// A number as short as it can be said: no trailing zeros.
fn short(n: f32) -> String {
    let words = format!("{n:.2}");
    words
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

/// A way in words when it's one of the four, else in degrees.
fn way_word(degrees: f32) -> String {
    match degrees.rem_euclid(360.0).round() as i32 {
        0 => "right".to_string(),
        90 => "up".to_string(),
        180 => "left".to_string(),
        270 => "down".to_string(),
        _ => format!("{}°", short(degrees)),
    }
}

/// Colour over life's bar in Properties: the colours as a strip, each
/// stop a mark under it to drag along, and a click on the bar adding a stop
/// there, its colour the one the bar has there. Whether a mark is being
/// dragged (so the stops aren't put in order under it).
fn stops_bar(ui: &mut Ui, stops: &mut Vec<ColourStop>) -> bool {
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), STOP_STRIP_H + STOP_MARK),
        Sense::click_and_drag(),
    );
    let strip = Rect::from_min_size(rect.min, vec2(rect.width(), STOP_STRIP_H));
    gradient(ui.painter(), strip, stops);
    let x_of = |at: f32| strip.left() + at.clamp(0.0, 1.0) * strip.width();
    let share_of = |x: f32| ((x - strip.left()) / strip.width()).clamp(0.0, 1.0);
    let held_id = response.id.with("stop held");
    // The stop picked, by where it is: Delete takes it away.
    let picked_id = response.id.with("stop picked");
    let mark_at = |stops: &[ColourStop], x: f32| {
        stops
            .iter()
            .enumerate()
            .filter(|(_, s)| (x_of(s.at) - x).abs() <= STOP_MARK)
            .min_by(|a, b| {
                (x_of(a.1.at) - x)
                    .abs()
                    .total_cmp(&(x_of(b.1.at) - x).abs())
            })
            .map(|(n, _)| n)
    };
    // The mark under where the drag began, not where the pointer has got to.
    if response.drag_started()
        && let Some(at) = ui.input(|i| i.pointer.press_origin())
        && let Some(n) = mark_at(stops, at.x)
    {
        ui.memory_mut(|m| m.data.insert_temp(held_id, n));
    }
    let held = ui.memory(|m| m.data.get_temp::<usize>(held_id));
    if let (Some(n), Some(at)) = (held, response.interact_pointer_pos())
        && let Some(stop) = stops.get_mut(n)
    {
        stop.at = (share_of(at.x) * 100.0).round() / 100.0;
        ui.memory_mut(|m| m.data.insert_temp(picked_id, stop.at));
    }
    if response.drag_stopped() {
        ui.memory_mut(|m| m.data.remove::<usize>(held_id));
    }
    // A click on a mark picks it; anywhere else on the bar adds a stop.
    if response.clicked()
        && held.is_none()
        && let Some(at) = response.interact_pointer_pos()
    {
        if let Some(n) = mark_at(stops, at.x).filter(|_| at.y > strip.bottom()) {
            let at = stops[n].at;
            ui.memory_mut(|m| m.data.insert_temp(picked_id, at));
        } else if stops.len() < effects::MOST_STOPS {
            let share = (share_of(at.x) * 100.0).round() / 100.0;
            let colour = game::effects::ColourOverLife {
                stops: stops.clone(),
            }
            .at(share);
            stops.push(ColourStop { at: share, colour });
            stops.sort_by(|a, b| a.at.total_cmp(&b.at));
            ui.memory_mut(|m| m.data.insert_temp(picked_id, share));
        }
    }
    let picked = ui
        .memory(|m| m.data.get_temp::<f32>(picked_id))
        .and_then(|at| stops.iter().position(|s| s.at == at));
    if let Some(n) = picked
        && widgets::delete_pressed(ui)
    {
        stops.remove(n);
        ui.memory_mut(|m| m.data.remove::<f32>(picked_id));
    }
    let picked = picked.filter(|n| *n < stops.len());
    let painter = ui.painter();
    for (n, stop) in stops.iter().enumerate() {
        let x = x_of(stop.at);
        let lit = held.or(picked) == Some(n);
        let tip = pos2(x, strip.bottom() + 1.0);
        let points = vec![
            tip,
            pos2(x - STOP_MARK / 2.0, tip.y + STOP_MARK),
            pos2(x + STOP_MARK / 2.0, tip.y + STOP_MARK),
        ];
        let [r, g, b, _] = stop.colour;
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        painter.add(egui::Shape::convex_polygon(
            points,
            Color32::from_rgb(byte(r), byte(g), byte(b)),
            egui::Stroke::new(
                if lit { 2.0 } else { size::LINE },
                if lit {
                    colour::ACCENT
                } else {
                    colour::TEXT_BODY
                },
            ),
        ));
    }
    response.on_hover_text(
        "Drag a stop's mark along, or click it to pick it (Delete takes it away); click the bar to add a stop there",
    );
    held.is_some()
}

/// What a file's menu in a list does: the same everywhere a list shows
/// files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FileAct {
    Rename,
    Duplicate,
    ShowInLibrary,
    Delete,
}

/// A file's menu rows in a list (Rename, Duplicate, Show in Library,
/// Delete); the one clicked.
pub(super) fn file_menu(ui: &mut Ui) -> Option<FileAct> {
    ui.set_width(size::FILE_MENU_W);
    let mut act = None;
    if widgets::menu_row(ui, "Rename", "").clicked() {
        act = Some(FileAct::Rename);
    }
    if widgets::menu_row(ui, "Duplicate", "").clicked() {
        act = Some(FileAct::Duplicate);
    }
    if widgets::menu_row(ui, "Show in Library", "").clicked() {
        act = Some(FileAct::ShowInLibrary);
    }
    widgets::menu_line(ui);
    if widgets::menu_row(ui, "Delete", "").clicked() {
        act = Some(FileAct::Delete);
    }
    if act.is_some() {
        ui.close();
    }
    act
}

/// Colour over life's bar: its strip's height, and a stop's mark under it.
const STOP_STRIP_H: f32 = 16.0;
const STOP_MARK: f32 = 9.0;

/// A colour over life's stops drawn as a strip, over a checker so
/// see-through shows.
fn gradient(painter: &egui::Painter, strip: Rect, stops: &[ColourStop]) {
    let cells = (strip.width() / 5.0).ceil() as usize;
    for n in 0..cells {
        let x = strip.left() + n as f32 * 5.0;
        for row in 0..2 {
            let shade = if (n + row) % 2 == 0 { 0x55 } else { 0x33 };
            let cell = Rect::from_min_size(
                pos2(x, strip.top() + row as f32 * strip.height() / 2.0),
                vec2(5.0, strip.height() / 2.0),
            )
            .intersect(strip);
            painter.rect_filled(cell, 0.0, Color32::from_gray(shade));
        }
    }
    let colours = game::effects::ColourOverLife {
        stops: stops.to_vec(),
    };
    let steps = (strip.width() / 2.0).ceil().max(1.0) as usize;
    for n in 0..steps {
        let share = n as f32 / steps as f32;
        let [r, g, b, a] = colours.at(share);
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        let x = strip.left() + share * strip.width();
        let slice = Rect::from_min_max(
            pos2(x, strip.top()),
            pos2((x + 2.5).min(strip.right()), strip.bottom()),
        );
        painter.rect_filled(
            slice,
            0.0,
            Color32::from_rgba_unmultiplied(byte(r), byte(g), byte(b), byte(a)),
        );
    }
}

/// The picked card's settings, in Properties.
fn card_settings(
    ui: &mut Ui,
    card: Card,
    emitter: &mut effects::Emitter,
    pictures: &[(String, String)],
) {
    let seconds = Number {
        range: 0.0..=f64::from(effects::LONGEST),
        decimals: 2,
        speed: 0.01,
        ..Number::default()
    }
    .unit(" s");
    let fast = f64::from(effects::FASTEST);
    match card {
        Card::Burst => fields::card(ui, "Burst", |ui| {
            fields::row(ui, "Count", |ui| {
                let number = Number::whole(0.0, f64::from(effects::MOST_IN_A_BURST));
                fields::number_box(
                    ui,
                    "Count",
                    &mut emitter.burst.count,
                    &number,
                    f32::INFINITY,
                );
            });
            fields::row(ui, "Every", |ui| {
                let words = ["Once", "Again and again"];
                let mut chosen = usize::from(emitter.burst.every.is_some());
                if fields::dropdown(ui, "Every", &mut chosen, &words, f32::INFINITY) {
                    emitter.burst.every =
                        (chosen == 1).then_some(emitter.burst.every.unwrap_or(0.5));
                }
            });
            if let Some(every) = &mut emitter.burst.every {
                fields::row(ui, "Wait", |ui| {
                    let number = Number {
                        range: f64::from(effects::SHORTEST_WAIT)..=f64::from(effects::LONGEST),
                        ..seconds.clone()
                    };
                    fields::number_box(ui, "Wait between bursts", every, &number, f32::INFINITY);
                });
            }
            fields::tip_line(
                ui,
                "How many particles start at once: as the effect starts, or again every so many seconds.",
            );
        }),
        Card::Where => fields::card(ui, "Where", |ui| {
            fields::row(ui, "From", |ui| {
                let words = ["A point", "A box", "The whole view"];
                let mut chosen = match emitter.place {
                    Where::Point => 0,
                    Where::Box { .. } => 1,
                    Where::View => 2,
                };
                if fields::dropdown(ui, "From", &mut chosen, &words, f32::INFINITY) {
                    emitter.place = match chosen {
                        0 => Where::Point,
                        1 => Where::Box { size: [32.0, 16.0] },
                        _ => Where::View,
                    };
                }
            });
            if let Where::Box { size } = &mut emitter.place {
                fields::row(ui, "Size", |ui| {
                    let width = fields::share_of(ui, 2);
                    let number = Number::whole(0.0, f64::from(effects::BIGGEST_BOX)).unit(" px");
                    fields::number_box(ui, "Box across", &mut size[0], &number, width);
                    fields::number_box(ui, "Box up", &mut size[1], &number, width);
                });
            }
            fields::tip_line(
                ui,
                match emitter.place {
                    Where::Point => "All start where the effect is.",
                    Where::Box { .. } => "Each starts anywhere in a box, the effect at its middle.",
                    Where::View => {
                        "Each starts anywhere the game's camera sees, wherever the effect is, and the view stays as full as the camera moves: rain and snow."
                    }
                },
            );
        }),
        Card::Sway => fields::card(ui, "Sway", |ui| {
            fields::row(ui, "Far", |ui| {
                let number = Number::whole(0.0, f64::from(effects::BIGGEST_BOX)).unit(" px");
                fields::number_box(
                    ui,
                    "Sway far",
                    &mut emitter.sway.far,
                    &number,
                    f32::INFINITY,
                );
            });
            fields::row(ui, "Every", |ui| {
                let number = Number {
                    range: f64::from(effects::SHORTEST_WAIT)..=f64::from(effects::LONGEST),
                    ..seconds.clone()
                };
                fields::number_box(
                    ui,
                    "Sway every",
                    &mut emitter.sway.every,
                    &number,
                    f32::INFINITY,
                );
            });
            fields::tip_line(
                ui,
                "How far to each side they drift, and how long there and back takes: snow and falling leaves. 0 px for none.",
            );
        }),
        Card::Particle => fields::card(ui, "Particle", |ui| {
            let start = &mut emitter.particle;
            let pair = |ui: &mut Ui, name: &str, ends: &mut [f32; 2], number: &Number| {
                fields::row(ui, name, |ui| {
                    let width = fields::share_of(ui, 2);
                    fields::number_box(ui, &format!("{name} from"), &mut ends[0], number, width);
                    fields::number_box(ui, &format!("{name} to"), &mut ends[1], number, width);
                });
            };
            pair(ui, "Lifetime", &mut start.lifetime, &seconds);
            pair(
                ui,
                "Speed",
                &mut start.speed,
                &Number::whole(-fast, fast).unit(" px/s"),
            );
            fields::row(ui, "Direction", |ui| {
                let number = Number::whole(-360.0, 360.0).unit("°");
                fields::number_box(
                    ui,
                    "Direction",
                    &mut start.direction,
                    &number,
                    f32::INFINITY,
                );
            });
            fields::row(ui, "Spread", |ui| {
                let number = Number::whole(0.0, 360.0).unit("°");
                fields::number_box(ui, "Spread", &mut start.spread, &number, f32::INFINITY);
            });
            pair(
                ui,
                "Size",
                &mut start.size,
                &Number::whole(0.0, f64::from(effects::BIGGEST)).unit(" px"),
            );
            fields::tip_line(
                ui,
                "Each particle picks its own between the two ends. Direction is from right, anticlockwise: 90° is up.",
            );
        }),
        Card::Gravity => fields::card(ui, "Gravity", |ui| {
            fields::row(ui, "Pull", |ui| {
                let number = Number::whole(-fast, fast).unit(" px/s²");
                fields::number_box(
                    ui,
                    "Pull",
                    &mut emitter.gravity.pull,
                    &number,
                    f32::INFINITY,
                );
            });
            fields::tip_line(
                ui,
                "Below 0 pulls the particles down, above 0 lifts them, as smoke rises.",
            );
        }),
        Card::Colour => fields::card(ui, "Colour over life", |ui| {
            let dragging = stops_bar(ui, &mut emitter.colour.stops);
            let stops = &mut emitter.colour.stops;
            let mut remove = None;
            for (n, stop) in stops.iter_mut().enumerate() {
                ui.add_space(size::GAP / 2.0);
                fields::row(ui, "Stop at", |ui| {
                    let mut percent = stop.at * 100.0;
                    let number = Number::whole(0.0, 100.0).unit("%");
                    let width = ui.available_width() - size::ICON_BUTTON - size::GAP;
                    if fields::number_box(
                        ui,
                        &format!("Stop {} at", n + 1),
                        &mut percent,
                        &number,
                        width,
                    )
                    .changed()
                    {
                        stop.at = (percent / 100.0).clamp(0.0, 1.0);
                    }
                    if fields::icon_button(ui, Icon::Trash, "Remove the stop").clicked() {
                        remove = Some(n);
                    }
                });
                fields::row(ui, "Colour", |ui| {
                    fields::colour_box(
                        ui,
                        &format!("Stop {} colour", n + 1),
                        &mut stop.colour,
                        false,
                    );
                });
            }
            if let Some(n) = remove {
                stops.remove(n);
            }
            // Stops stay in order of where they are, once one being
            // dragged is let go.
            if !dragging {
                stops.sort_by(|a, b| a.at.total_cmp(&b.at));
            }
            ui.add_space(size::GAP);
            if stops.len() < effects::MOST_STOPS && widgets::dashed_button(ui, "+ Stop").clicked() {
                let colour = game::effects::ColourOverLife {
                    stops: stops.clone(),
                }
                .at(0.5);
                stops.push(ColourStop { at: 0.5, colour });
                stops.sort_by(|a, b| a.at.total_cmp(&b.at));
            }
            fields::tip_line(
                ui,
                "A particle's colour from its birth (0%) to its death (100%), blended between the stops: drag a stop's mark along the bar, or click the bar to add one there. A see-through colour fades it out.",
            );
        }),
        Card::Look => fields::card(ui, "Look", |ui| {
            let look = &mut emitter.look;
            fields::row(ui, "Shape", |ui| {
                let words = ["Square pixels", "Soft dot", "A picture"];
                let mut chosen = match look.shape {
                    Shape::Square => 0,
                    Shape::Dot => 1,
                    Shape::Picture => 2,
                };
                if fields::dropdown(ui, "Shape", &mut chosen, &words, f32::INFINITY) {
                    look.shape = [Shape::Square, Shape::Dot, Shape::Picture][chosen];
                }
            });
            if look.shape == Shape::Picture {
                fields::row(ui, "Picture", |ui| {
                    let mut chosen = pictures
                        .iter()
                        .position(|(key, _)| *key == look.picture)
                        .unwrap_or(0);
                    let words: Vec<&str> = pictures.iter().map(|(_, name)| name.as_str()).collect();
                    if fields::dropdown(ui, "Picture", &mut chosen, &words, f32::INFINITY)
                        && let Some((key, _)) = pictures.get(chosen)
                    {
                        look.picture = if key == game::world::NO_PICTURE {
                            String::new()
                        } else {
                            key.clone()
                        };
                    }
                });
            }
            fields::row(ui, "Long", |ui| {
                let number = Number {
                    range: 1.0..=f64::from(effects::MOST_LONG),
                    decimals: 1,
                    speed: 0.1,
                    ..Number::default()
                }
                .unit("×");
                fields::number_box(ui, "Long", &mut look.long, &number, f32::INFINITY);
            });
            fields::row(ui, "Blend", |ui| {
                let words = ["Normal", "Adds light"];
                let mut chosen = usize::from(look.blend == Blend::Add);
                if fields::dropdown(ui, "Blend", &mut chosen, &words, f32::INFINITY) {
                    look.blend = if chosen == 1 {
                        Blend::Add
                    } else {
                        Blend::Normal
                    };
                }
            });
            fields::tip_line(
                ui,
                "Square pixels stay crisp, for pixel art. Long stretches each along the way it goes: rain, or a spark's streak. Adds light makes sparks and fire glow over what's behind.",
            );
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::test_window::{Window, click, press, release};

    #[test]
    fn a_click_on_the_colour_bar_adds_a_stop_and_a_mark_drags_along() {
        let mut window = Window::new();
        let stops = std::cell::RefCell::new(vec![
            ColourStop {
                at: 0.0,
                colour: [1.0, 0.0, 0.0, 1.0],
            },
            ColourStop {
                at: 1.0,
                colour: [0.0, 0.0, 1.0, 1.0],
            },
        ]);
        let strip = std::cell::Cell::new(Rect::NOTHING);
        let mut draw = |ui: &mut Ui| {
            let corner = ui.cursor().min;
            let width = ui.available_width();
            strip.set(Rect::from_min_size(corner, vec2(width, STOP_STRIP_H)));
            stops_bar(ui, &mut stops.borrow_mut());
        };
        window.frame(vec![], &mut draw);
        let bar = strip.get();
        let at = |share: f32| pos2(bar.left() + share * bar.width(), bar.center().y);
        // A click at a quarter of the way adds a stop there, its colour
        // the bar's there.
        click(&mut window, at(0.25), &mut draw);
        assert_eq!(stops.borrow().len(), 3);
        assert_eq!(stops.borrow()[1].at, 0.25);
        assert!((stops.borrow()[1].colour[0] - 0.75).abs() < 0.01);
        // Its mark, under the bar, drags to half way.
        let mark = |share: f32| pos2(bar.left() + share * bar.width(), bar.bottom() + 5.0);
        window.frame(press(mark(0.25)), &mut draw);
        window.frame(vec![egui::Event::PointerMoved(mark(0.35))], &mut draw);
        window.frame(vec![egui::Event::PointerMoved(mark(0.5))], &mut draw);
        window.frame(release(mark(0.5)), &mut draw);
        window.frame(vec![], &mut draw);
        assert_eq!(stops.borrow().len(), 3, "a drag adds nothing");
        assert!((stops.borrow()[1].at - 0.5).abs() < 0.02);
        // A click on the last mark picks it, adding nothing; Delete takes
        // it away.
        click(&mut window, mark(1.0), &mut draw);
        assert_eq!(stops.borrow().len(), 3, "a click on a mark adds nothing");
        window.frame(crate::ui::test_window::key(egui::Key::Delete), &mut draw);
        let stops = stops.borrow();
        assert_eq!(stops.len(), 2);
        assert!(stops.iter().all(|s| s.at < 1.0), "the last went");
    }

    #[test]
    fn moving_through_a_preview_lands_on_the_same_moment_each_time() {
        let effect = Effect::default();
        let mut playing = Playing::new(5);
        scrub_to(&mut playing, &effect, 0.3);
        assert!((playing.time - 0.3).abs() < 1e-4);
        let there = playing.particles.clone();
        playing.step(&effect, 0.2);
        scrub_to(&mut playing, &effect, 0.3);
        assert_eq!(playing.particles, there, "the same seed, the same moment");
        scrub_to(&mut playing, &effect, 0.0);
        assert_eq!(playing.alive(), 0, "back at the very start");
        // A step back lands one frame earlier, the same as going there.
        scrub_to(&mut playing, &effect, 0.3);
        let back = (playing.time - STEP_SECONDS).max(0.0);
        scrub_to(&mut playing, &effect, back);
        let stepped = playing.particles.clone();
        scrub_to(&mut playing, &effect, 0.3 - STEP_SECONDS);
        assert_eq!(playing.particles, stepped);
    }

    #[test]
    fn an_effect_opens_on_a_document_tab_in_front_and_a_level_goes_back() {
        let inside = std::env::temp_dir().join(format!("cas-effect-tab-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&inside);
        std::fs::create_dir_all(&inside).unwrap();
        let project = crate::project::create(&inside, "Game").unwrap();
        let main = project.main_level();
        let mut editor = Editor::headless();
        editor.library = Some(crate::library::Library::open(&project.root));
        editor.project = Some(project);
        editor.new_effect_file("Sparks");
        assert!(editor.effect_in_front());
        assert_eq!(editor.effects.open.len(), 1);
        // A page brought forward puts the effect behind, open still.
        editor.show_project_settings();
        assert!(!editor.effect_in_front());
        editor.bring_effect_forward(0);
        assert!(editor.effect_in_front() && editor.front() != Front::Settings);
        // Opening the level brings it in front.
        editor.open_in_tab(main);
        assert!(!editor.effect_in_front());
        assert_eq!(editor.effects.open.len(), 1, "still open on its tab");
        let _ = std::fs::remove_dir_all(&inside);
    }

    #[test]
    fn an_effect_renamed_or_duplicated_from_its_list_keeps_its_tab_right() {
        let inside = std::env::temp_dir().join(format!("cas-effect-list-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&inside);
        std::fs::create_dir_all(&inside).unwrap();
        let project = crate::project::create(&inside, "Game").unwrap();
        let mut editor = Editor::headless();
        editor.library = Some(crate::library::Library::open(&project.root));
        editor.project = Some(project);
        editor.new_effect_file("Sparks");
        let path = editor.effects.open[0].path.clone();
        // A new one from the + takes the next free name.
        assert_eq!(editor.free_effect_stem(), "Effect");
        // Renamed: its tab follows, by place and name.
        let to = editor.rename_file(&path, "Embers.ceffect").unwrap();
        assert_eq!(editor.effects.open[0].path, to);
        assert_eq!(editor.effects.open[0].name, "Embers");
        // Duplicated: a copy beside it.
        let copy = editor.duplicate_file(&to).unwrap();
        assert!(copy.ends_with("Embers 2.ceffect"), "{copy}");
        assert!(editor.library.as_ref().unwrap().at(&copy).is_some());
        // Closed when its file goes.
        editor.close_effect_at(&to);
        assert!(editor.effects.open.is_empty());
        assert!(!editor.effect_in_front());
        let _ = std::fs::remove_dir_all(&inside);
    }

    #[test]
    fn an_open_effect_follows_its_file_or_folder_moved() {
        let open = |path: &str| OpenEffect {
            unsaved: false,
            path: path.to_string(),
            name: String::new(),
            effect: Effect::default(),
            steps: Steps::default(),
            playing: Playing::new(1),
            paused: false,
            start: [0.0, 0.0],
            look: crate::ui::look_around::Look::default(),
        };
        let mut tab = EffectsTab {
            open: vec![
                open("sparks.ceffect"),
                open("fx/smoke.ceffect"),
                open("fxa/x.ceffect"),
            ],
            ..EffectsTab::default()
        };
        tab.moved("sparks.ceffect", "fx/sparks.ceffect");
        tab.moved("fx", "art/fx");
        let paths: Vec<&str> = tab.open.iter().map(|o| o.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "art/fx/sparks.ceffect",
                "art/fx/smoke.ceffect",
                "fxa/x.ceffect"
            ]
        );
    }

    #[test]
    fn numbers_are_said_short() {
        assert_eq!(short(2.0), "2");
        assert_eq!(short(0.35), "0.35");
        assert_eq!(short(-120.0), "-120");
    }

    #[test]
    fn the_four_ways_are_words() {
        assert_eq!(way_word(90.0), "up");
        assert_eq!(way_word(-90.0), "down");
        assert_eq!(way_word(45.0), "45°");
    }

    #[test]
    fn a_cards_summary_says_its_settings() {
        let emitter = effects::Emitter::default();
        let burst = summary(Card::Burst, &emitter);
        assert_eq!(burst[0], ("Count", "20".to_string()));
        assert_eq!(burst[1], ("Every", "once".to_string()));
        let start = summary(Card::Particle, &emitter);
        assert_eq!(start[0].1, "0.3 – 0.6 s");
        assert_eq!(start[2].1, "up, 70° spread");
    }
}
