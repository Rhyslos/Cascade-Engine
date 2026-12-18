//! The Clips page: a clips file open in the centre, as a document tab
//! beside the level's. Its clips down the left (picked, added, renamed,
//! duplicated, deleted); the picked clip playing in the middle, facing the
//! way chosen, over a strip of its frames (added from the picture's
//! pieces, picked, taken out); and on the right its settings (speed,
//! looping, how many ways it faces), its frame events, and the file's
//! looks. Each change is saved at once and can be undone while the page
//! is in front; a change made to the file outside the editor is taken in.

use super::Editor;
use super::library_panel::read_picture;
use super::steps::Steps;
use crate::library::{AssetId, Kind, Piece};
use crate::ui::fields::{self, Number, Renamed};
use crate::ui::frame;
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, Id, Rect, Sense, pos2, vec2};
use game::clips::{self, Clip, ClipLook, Clips, Event, Facing, Ways};
use std::time::SystemTime;

/// A clips file open on its page.
pub(super) struct OpenClips {
    /// Its place in the Library, and its ID.
    pub(super) path: String,
    pub(super) id: AssetId,
    /// What it holds now, and the text last written or read, to tell a
    /// change made outside from our own.
    pub(super) clips: Clips,
    written: String,
    /// The clip picked, and the way it's shown facing.
    picked: usize,
    facing: Facing,
    /// The frame shown while paused, or the time it started playing.
    paused_at: Option<usize>,
    /// The frames picked in the strip, to take out together: Ctrl + click
    /// adds one, Shift + click the ones between.
    frames_picked: Vec<usize>,
    started: f64,
    /// Earlier and undone versions, for undo and redo.
    steps: Steps<Clips>,
    /// The clip being renamed, what's typed, and whether it started now.
    renaming: Option<(usize, String, bool)>,
    /// A new event's frame and name, as typed.
    event_frame: u32,
    event_name: String,
    /// The picture, drawn whole for its pieces: its ID, texture, size and
    /// when its file last changed.
    picture: Option<(AssetId, egui::TextureHandle, [u32; 2], Option<SystemTime>)>,
    /// Its hitboxes' picking and dragging.
    pub(super) hitboxes: super::clip_hitboxes::HitboxPicking,
    /// How the frame is looked at over its fit: moved and zoomed.
    look: crate::ui::look_around::Look,
    /// Changed since it was last saved, waiting for a drag or typing to
    /// end.
    unsaved: bool,
}

impl OpenClips {
    /// The file at `path` with `id`, whose text is `written`.
    pub(super) fn new(path: &str, id: AssetId, clips: Clips, written: String) -> Self {
        Self {
            path: path.to_string(),
            id,
            clips,
            written,
            picked: 0,
            facing: Facing::Right,
            paused_at: None,
            frames_picked: Vec::new(),
            started: 0.0,
            steps: Steps::default(),
            renaming: None,
            event_frame: 1,
            event_name: String::new(),
            picture: None,
            hitboxes: super::clip_hitboxes::HitboxPicking::default(),
            look: crate::ui::look_around::Look::default(),
            unsaved: false,
        }
    }

    /// Its name, for its tab.
    pub(super) fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }

    /// Notes the clips as they were before a change, to undo it.
    fn before_change(&mut self, was: Clips) {
        self.steps.note(was);
    }

    /// Whether there's a change to undo (`back`) or redo.
    pub(super) fn can_step(&self, back: bool) -> bool {
        self.steps.can(back)
    }

    /// Undoes or redoes the last change; whether there was one.
    pub(super) fn step(&mut self, back: bool) -> bool {
        if !self.steps.step(back, &mut self.clips) {
            return false;
        }
        self.picked = self.picked.min(self.clips.clips.len().saturating_sub(1));
        true
    }
}

impl Editor {
    /// Opens the clips file at `path` on its page, in front.
    pub(super) fn open_clips(&mut self, path: &str) {
        self.save_clips_waiting();
        let Some(library) = &self.library else {
            return;
        };
        let Some(entry) = library.at(path) else {
            return;
        };
        let Some(id) = entry.id.clone() else {
            return;
        };
        let full = library.full_path(entry);
        let opened = crate::files::read_text(&full, clips::MAX_BYTES).and_then(|text| {
            clips::read(&text)
                .map(|c| (c, text))
                .map_err(|e| e.to_string())
        });
        match opened {
            Ok((clips, text)) => {
                self.clips_page = Some(OpenClips::new(path, id, clips, text));
                self.front_clips = true;
                self.front_game = false;
                self.front_skeleton = false;
                self.front_settings = false;
                self.front_table = None;
                self.front_code = false;
                self.front_effect = false;
            }
            Err(why) => self.message = Some(format!("Couldn't open {}: {why}", entry.name())),
        }
    }

    /// Makes a clips file beside the picture at `path`, with one clip of
    /// all its pieces, and opens it.
    pub(super) fn make_clips(&mut self, ctx: &egui::Context, path: &str) {
        let Some(library) = &mut self.library else {
            return;
        };
        let Some(entry) = library.at(path).cloned() else {
            return;
        };
        let Some(id) = entry.id.clone() else {
            return;
        };
        // A clip's frames are a picture's pieces: one not cut yet is cut
        // first, in the Atlas, which opens.
        if entry.pieces.is_empty() {
            self.message = Some(format!(
                "{} isn't cut into pieces yet, and a clip's frames are pieces: cut it in the Atlas, then Make clips again",
                entry.name()
            ));
            self.start_cutting(ctx, &entry);
            return;
        }
        let folder = entry.folder().to_string();
        // Named after the picture as game code can use it (`Knight`,
        // `Knight2`).
        let stem = crate::code::module_name(entry.stem());
        let mut name = format!("{stem}.{}", clips::EXTENSION);
        let mut n = 2;
        while library.root().join(&folder).join(&name).exists() {
            name = format!("{stem}{n}.{}", clips::EXTENSION);
            n += 1;
        }
        let frames: Vec<String> = entry.pieces.iter().map(|p| p.name.clone()).collect();
        let mut made = Clips::new(id.as_str());
        made.clips.push(Clip::new("Idle", frames));
        let full = library.root().join(&folder).join(&name);
        if let Err(why) = std::fs::write(&full, clips::write(&made)) {
            self.message = Some(format!("Couldn't make {name}: {why}"));
            return;
        }
        library.rescan();
        let made_path = if folder.is_empty() {
            name.clone()
        } else {
            format!("{folder}/{name}")
        };
        self.message = Some(format!("Made {name}"));
        self.open_clips(&made_path);
    }

    /// Takes in a change made to the open clips file outside the editor,
    /// and follows it when it's renamed or moved.
    pub(super) fn follow_clips_file(&mut self) {
        let (Some(page), Some(library)) = (&mut self.clips_page, &self.library) else {
            return;
        };
        let Some(entry) = library.get(&page.id) else {
            self.message = Some(format!("{} is gone", page.name()));
            self.clips_page = None;
            self.front_clips = false;
            self.front_game = false;
            self.front_skeleton = false;
            self.front_settings = false;
            return;
        };
        page.path.clone_from(&entry.path);
        let Ok(text) = crate::files::read_text(&library.full_path(entry), clips::MAX_BYTES) else {
            return;
        };
        if text != page.written
            && let Ok(clips) = clips::read(&text)
        {
            let was = std::mem::replace(&mut page.clips, clips);
            page.before_change(was);
            page.written = text;
            page.picked = page.picked.min(page.clips.clips.len().saturating_sub(1));
            self.message = Some(format!("{} changed outside, taken in", page.name()));
        }
    }

    /// Saves the open clips file as it is now (after an undo or redo).
    pub(super) fn save_clips_now(&mut self) {
        self.save_clips();
    }

    /// Renames the pieces of the picture `picture` (by ID) in the open
    /// clips file, as `renames` says, and saves it: its place in the
    /// Library if it's open (changed or not), to leave its file alone.
    pub(super) fn rename_pieces_in_clips_page(
        &mut self,
        picture: &str,
        renames: &std::collections::BTreeMap<String, String>,
    ) -> Option<String> {
        let page = self.clips_page.as_mut()?;
        let path = page.path.clone();
        if page.clips.rename_pieces(picture, renames) {
            self.save_clips();
        }
        Some(path)
    }

    /// Saves a change to the open clips file still waiting to settle, as
    /// its page closes or another opens.
    pub(super) fn save_clips_waiting(&mut self) {
        if self.clips_page.as_ref().is_some_and(|p| p.unsaved) {
            self.save_clips();
        }
    }

    /// Saves the open clips file as it is now.
    fn save_clips(&mut self) {
        let (Some(page), Some(library)) = (&mut self.clips_page, &self.library) else {
            return;
        };
        let Some(entry) = library.get(&page.id) else {
            return;
        };
        let text = clips::write(&page.clips);
        let full = library.full_path(entry);
        let mut temporary = full.as_os_str().to_owned();
        temporary.push(".saving");
        let temporary = std::path::PathBuf::from(temporary);
        let saved =
            std::fs::write(&temporary, &text).and_then(|()| std::fs::rename(&temporary, &full));
        match saved {
            Ok(()) => page.written = text,
            Err(why) => {
                let _ = std::fs::remove_file(&temporary);
                self.message = Some(format!("Couldn't save {}: {why}", page.name()));
            }
        }
    }

    /// Draws the Clips page over `area`, the centre under its tabs.
    pub(super) fn clips_page(&mut self, ui: &mut egui::Ui, area: Rect) {
        let now = ui.input(|i| i.time);
        self.picture_for_clips(ui.ctx());
        let picture_names = self.picture_choices();
        let layer_names = self.layer_names();
        let per_unit = self.pixels.per_unit;
        let Some(page) = &mut self.clips_page else {
            return;
        };
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let before = page.clips.clone();
        let (list_w, settings_w) = column_widths(area.width());
        let list = Rect::from_min_max(area.min, pos2(area.left() + list_w, area.bottom()));
        let settings = Rect::from_min_max(pos2(area.right() - settings_w, area.top()), area.max);
        let middle = Rect::from_min_max(
            pos2(list.right() + size::LINE, area.top()),
            pos2(settings.left() - size::LINE, area.bottom()),
        );
        let painter = ui.painter();
        painter.vline(
            list.right() + 0.5,
            area.y_range(),
            egui::Stroke::new(size::LINE, colour::LINE),
        );
        painter.vline(
            settings.left() - 0.5,
            area.y_range(),
            egui::Stroke::new(size::LINE, colour::LINE),
        );
        clip_list(ui, list, page);
        let pieces = self
            .library
            .as_ref()
            .and_then(|l| {
                l.get(&AssetId::parse(&page.clips.picture)?)
                    .map(|e| e.pieces.clone())
            })
            .unwrap_or_default();
        let picture = page.picture.as_ref().map(|(_, t, size, _)| (t.id(), *size));
        page.hitboxes.follow(page.picked);
        playing(ui, middle, page, &pieces, picture, now, per_unit);
        clip_settings(ui, settings, page, &picture_names, &layer_names);
        // A drag or a field being typed in is one step, saved as it ends.
        let settled = !ui.input(|i| i.pointer.any_down()) && !ui.ctx().text_edit_focused();
        if page.clips != before {
            page.unsaved = true;
        }
        page.steps.watch(before, &page.clips, settled);
        if page.unsaved && settled {
            page.unsaved = false;
            self.save_clips();
        }
    }

    /// Loads the clips file's picture for drawing its pieces, again when
    /// its file changes.
    fn picture_for_clips(&mut self, ctx: &egui::Context) {
        let (Some(page), Some(library)) = (&mut self.clips_page, &self.library) else {
            return;
        };
        let Some(id) = AssetId::parse(&page.clips.picture) else {
            page.picture = None;
            return;
        };
        let Some(entry) = library.get(&id).filter(|e| e.kind == Kind::Picture) else {
            page.picture = None;
            return;
        };
        let current = page
            .picture
            .as_ref()
            .is_some_and(|(had, _, _, when)| *had == id && *when == entry.modified);
        if current {
            return;
        }
        page.picture = read_picture(&library.full_path(entry)).ok().map(|picture| {
            let size = [picture.width(), picture.height()];
            let texture = ctx.load_texture(
                format!("clips picture {}", id.as_str()),
                egui::ColorImage::from_rgba_unmultiplied(
                    [size[0] as usize, size[1] as usize],
                    picture.as_raw(),
                ),
                egui::TextureOptions::NEAREST,
            );
            (id, texture, size, entry.modified)
        });
    }
}

/// The list of clips down the left.
fn clip_list(ui: &mut egui::Ui, rect: Rect, page: &mut OpenClips) {
    let under = frame::column_head(ui, rect, "Clips", "", &page.clips.clips.len().to_string());
    let head = Rect::from_min_max(rect.min, pos2(rect.right(), under.top()));
    let mut tools = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(head.shrink2(vec2(size::GAP + 22.0, 2.0)))
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    if fields::icon_button(&mut tools, Icon::Plus, "Add a clip").clicked() {
        // A new clip starts with no frames: + under the strip adds them.
        let name = page.clips.free_name("Clip");
        page.clips.clips.push(Clip::new(&name, Vec::new()));
        page.frames_picked.clear();
        page.picked = page.clips.clips.len() - 1;
        page.renaming = Some((page.picked, name, true));
    }
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(under));
    inside.set_clip_rect(under);
    inside.spacing_mut().item_spacing.y = 0.0;
    let mut remove = None;
    let mut copy = None;
    for n in 0..page.clips.clips.len() {
        let picked = n == page.picked;
        let name = page.clips.clips[n].name.clone();
        let renaming = matches!(&page.renaming, Some((at, ..)) if *at == n);
        // While it's renamed, the field is drawn over the row.
        let shown = if renaming { "" } else { name.as_str() };
        let (row, response) = crate::ui::frame::list_row(&mut inside, None, shown, "", 0, picked);
        let words_at = row.shrink2(vec2(size::ROW_PAD, 0.0));
        if renaming && let Some((_, typed, first)) = &mut page.renaming {
            let answer = fields::rename_in(
                &mut inside,
                words_at.expand2(vec2(4.0, -1.0)),
                Id::new(("rename clip", n)),
                &name,
                typed,
                *first,
            );
            *first = false;
            match answer {
                Renamed::Typing => {}
                Renamed::Leave => page.renaming = None,
                Renamed::Keep(new) => {
                    page.renaming = None;
                    if page.clips.clip(&new).is_none() {
                        page.clips.clips[n].name = new;
                    }
                }
            }
        }
        if response.clicked() {
            page.picked = n;
            page.paused_at = None;
            page.frames_picked.clear();
        }
        if response.double_clicked() {
            page.renaming = Some((n, name.clone(), true));
        }
        response.context_menu(|ui| {
            ui.set_width(size::FILE_MENU_W);
            if widgets::menu_row(ui, "Rename", "").clicked() {
                page.renaming = Some((n, name.clone(), true));
                ui.close();
            }
            if widgets::menu_row(ui, "Duplicate", "").clicked() {
                copy = Some(n);
                ui.close();
            }
            widgets::menu_line(ui);
            if widgets::menu_row(ui, "Delete", "Delete").clicked() {
                remove = Some(n);
                ui.close();
            }
        });
    }
    // Delete takes the picked clip, unless a hitbox is picked (its card
    // takes that).
    if page.hitboxes.picked.is_none()
        && page.frames_picked.is_empty()
        && widgets::delete_pressed(ui)
    {
        remove = Some(page.picked).filter(|n| *n < page.clips.clips.len());
    }
    if let Some(n) = copy
        && let Some(clip) = page.clips.clips.get(n).cloned()
    {
        let name = page.clips.free_name(&clip.name);
        page.clips.clips.insert(n + 1, Clip { name, ..clip });
        page.picked = n + 1;
    }
    if let Some(n) = remove {
        page.clips.clips.remove(n);
        page.picked = page.picked.min(page.clips.clips.len().saturating_sub(1));
    }
}

/// The picked clip playing over its frames.
fn playing(
    ui: &mut egui::Ui,
    rect: Rect,
    page: &mut OpenClips,
    pieces: &[Piece],
    picture: Option<(egui::TextureId, [u32; 2])>,
    now: f64,
    per_unit: f32,
) {
    use super::clip_hitboxes::{self as hitboxes, BAR_ROW, OnFrame};
    let Some(clip) = page.clips.clips.get(page.picked).cloned() else {
        frame::empty_note(
            ui,
            rect,
            "No clips yet: add one with + at the top of the list.",
        );
        return;
    };
    let room = rect.shrink(size::ROW_PAD);
    // The way it faces, and play or pause.
    let bar = Rect::from_min_size(room.min, vec2(room.width(), size::FIELD_H));
    let mut top = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(bar)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let facings = Facing::of(clip.ways);
    if !facings.contains(&page.facing) {
        page.facing = facings[0];
    }
    let paused = page.paused_at.is_some();
    let (icon, says) = if paused {
        (Icon::Play, "Play the clip")
    } else {
        (Icon::Pause, "Pause the clip")
    };
    if fields::icon_button(&mut top, icon, says).clicked() {
        page.paused_at = if paused {
            None
        } else {
            Some(clip.frame_at(now - page.started, clip.frames(page.facing).len()))
        };
        page.started = now;
    }
    // A frame back or on, pausing it: the buttons, or the arrow keys
    // while nothing's being typed in.
    let count = clip.frames(page.facing).len();
    let showing = page
        .paused_at
        .unwrap_or_else(|| clip.frame_at(now - page.started, count));
    let mut step = None;
    if fields::icon_button(&mut top, Icon::StepBack, "A frame back (pausing it)").clicked() {
        step = Some(-1);
    }
    if fields::icon_button(&mut top, Icon::Step, "A frame on (pausing it)").clicked() {
        step = Some(1);
    }
    if !top.ctx().text_edit_focused() && !top.ctx().any_popup_open() {
        top.input_mut(|i| {
            if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft) {
                step = Some(-1);
            }
            if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight) {
                step = Some(1);
            }
        });
    }
    if let Some(by) = step.filter(|_| count > 0) {
        page.paused_at = Some(stepped(showing, by, count));
    }
    if facings.len() > 1 {
        let words: Vec<&str> = facings.iter().map(|f| f.word()).collect();
        let mut chosen = facings.iter().position(|f| *f == page.facing).unwrap_or(0);
        widgets::label(&mut top, "Facing", text::row(), colour::TEXT_LABEL);
        if fields::dropdown(&mut top, "Facing", &mut chosen, &words, 140.0) {
            page.facing = facings[chosen];
        }
    }
    // + Hitbox, at the bar's right end.
    let add_hitbox = top
        .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let can = clip.hitboxes.len() < clips::MOST_HITBOXES;
            ui.add_enabled_ui(can, |ui| widgets::plain(ui, "+ Hitbox"))
                .inner
                .on_hover_text("A box on the frames you choose, telling game code what it strikes")
                .clicked()
        })
        .inner;
    let frames = clip.frames(page.facing).to_vec();
    let shown = page
        .paused_at
        .unwrap_or_else(|| clip.frame_at(now - page.started, frames.len()));
    if page.paused_at.is_none() {
        // Drawn again when the next frame is due, not every screen
        // refresh: a clip at 8 frames a second costs 8 drawings, not 60.
        let fps = f64::from(clip.fps.clamp(clips::FPS_RANGE.0, clips::FPS_RANGE.1));
        let elapsed = (now - page.started).max(0.0) * fps;
        let next = (elapsed.floor() + 1.0 - elapsed) / fps;
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs_f64(next.clamp(0.001, 1.0)));
    }
    if add_hitbox
        && let Some(editing) = page.clips.clips.get_mut(page.picked)
        && let Ok(n) = hitboxes::add_hitbox(editing, shown)
    {
        page.hitboxes.picked = Some(n);
    }
    // The strip grows a row of bars for each hitbox.
    let strip_h = size::CLIP_STRIP_H + clip.hitboxes.len() as f32 * BAR_ROW;
    // The frame playing, as large as fits.
    let stage = Rect::from_min_max(
        pos2(room.left(), bar.bottom() + size::GAP),
        pos2(room.right(), room.bottom() - strip_h - size::GAP),
    );
    ui.painter().rect_filled(
        stage,
        egui::CornerRadius::same(size::radius::TAB),
        colour::VIEWPORT,
    );
    let counter = format!(
        "Frame {} of {}",
        if frames.is_empty() { 0 } else { shown + 1 },
        frames.len()
    );
    widgets::words(
        ui,
        stage.shrink(size::GAP),
        Align2::LEFT_TOP,
        &counter,
        text::small(),
        colour::TEXT_META,
    );
    if let (Some(name), Some((texture, size))) = (frames.get(shown), picture) {
        match pieces.iter().find(|p| p.name == *name) {
            Some(piece) => {
                // Looked around as every view is: middle or right drag,
                // the wheel, F; the hitboxes follow.
                page.look.steer_over(ui, stage, true);
                let (fitted, fit) = widgets::fitted_piece(
                    stage.shrink(size::ROW_PAD * 2.0),
                    size,
                    piece.rect(),
                    true,
                );
                let mut clipped = ui.new_child(egui::UiBuilder::new().max_rect(stage));
                clipped.set_clip_rect(stage.intersect(ui.clip_rect()));
                let (shown_at, _) = widgets::paint_piece(
                    &clipped,
                    page.look.rect(stage, fitted),
                    texture,
                    size,
                    piece.rect(),
                    true,
                    false,
                );
                let fit = fit * page.look.zoom;
                // Its entity stands at the middle of the picture's bottom.
                let on = OnFrame {
                    feet: shown_at.center_bottom(),
                    per_unit: fit * per_unit,
                };
                hitboxes::on_the_frame(ui, stage, page, page.picked, shown, on);
            }
            None => widgets::words(
                ui,
                stage,
                Align2::CENTER_CENTER,
                &format!("{name} is missing"),
                text::row(),
                colour::ERROR_TEXT,
            ),
        }
    } else if frames.is_empty() {
        widgets::words(
            ui,
            stage,
            Align2::CENTER_CENTER,
            "No frames yet: add them with + under here",
            text::row(),
            colour::TEXT_META,
        );
    } else if picture.is_none() {
        widgets::words(
            ui,
            stage,
            Align2::CENTER_CENTER,
            "Its picture is missing",
            text::row(),
            colour::ERROR_TEXT,
        );
    }
    // The strip of frames.
    let strip = Rect::from_min_max(pos2(room.left(), room.bottom() - strip_h), room.max);
    let rows = clip.hitboxes.len() as f32 * BAR_ROW;
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(strip)
            .layout(egui::Layout::left_to_right(egui::Align::Min)),
    );
    row.set_clip_rect(strip);
    row.spacing_mut().item_spacing.x = size::GAP;
    let mut take_out = None;
    let mut hold: Option<(usize, u32)> = None;
    let mut tiles = Vec::with_capacity(frames.len());
    let mut dragged = None;
    let mut dropped = None;
    egui::ScrollArea::horizontal()
        .id_salt("clip frames")
        .show(&mut row, |ui| {
            ui.horizontal(|ui| {
                for (n, name) in frames.iter().enumerate() {
                    let (whole, _) = ui.allocate_exact_size(
                        vec2(size::CLIP_FRAME, size::CLIP_STRIP_H - 16.0 + rows),
                        Sense::hover(),
                    );
                    let tile = Rect::from_min_size(
                        whole.min,
                        vec2(size::CLIP_FRAME, size::CLIP_STRIP_H - 16.0),
                    );
                    let response = ui.interact(
                        tile,
                        ui.id().with(("clip frame", n)),
                        Sense::click_and_drag(),
                    );
                    tiles.push(tile);
                    if response.dragged_by(egui::PointerButton::Primary) {
                        dragged = Some(n);
                    }
                    if let Some(editing) = page.clips.clips.get_mut(page.picked) {
                        hitboxes::bars_under(ui, tile, n, editing, &mut page.hitboxes.picked);
                    }
                    let square =
                        Rect::from_min_size(tile.min, vec2(size::CLIP_FRAME, size::CLIP_FRAME));
                    widgets::tile_back(ui, square, n == shown, response.hovered());
                    if let (Some(piece), Some((texture, size))) =
                        (pieces.iter().find(|p| p.name == *name), picture)
                    {
                        widgets::paint_piece(
                            ui,
                            square.shrink(size::GAP),
                            texture,
                            size,
                            piece.rect(),
                            false,
                            false,
                        );
                    }
                    let under = Rect::from_min_max(pos2(tile.left(), square.bottom()), tile.max);
                    // Its number, and how long it's held when that's more
                    // than a step.
                    let held = clip.hold(n);
                    let label = if held > 1 {
                        format!("{} ×{held}", n + 1)
                    } else {
                        (n + 1).to_string()
                    };
                    widgets::words(
                        ui,
                        under,
                        Align2::CENTER_CENTER,
                        &label,
                        text::small(),
                        colour::TEXT_META,
                    );
                    if response.clicked() {
                        page.paused_at = Some(n);
                        let (ctrl, shift) = ui.input(|i| (i.modifiers.command, i.modifiers.shift));
                        page.frames_picked = picked_frames(&page.frames_picked, n, ctrl, shift);
                    }
                    if page.frames_picked.contains(&n) {
                        ui.painter().rect_stroke(
                            square,
                            egui::CornerRadius::same(size::radius::SMALL),
                            egui::Stroke::new(2.0, colour::ACCENT),
                            egui::StrokeKind::Inside,
                        );
                    }
                    if response.drag_stopped_by(egui::PointerButton::Primary)
                        && let Some(x) = response.interact_pointer_pos().map(|p| p.x)
                    {
                        dropped = Some((n, x));
                    }
                    let several = page.frames_picked.len() > 1 && page.frames_picked.contains(&n);
                    response.on_hover_text(name).context_menu(|ui| {
                        ui.set_width(size::FILE_MENU_W);
                        let words = if several {
                            format!("Take the {} picked frames out", page.frames_picked.len())
                        } else {
                            "Take the frame out".to_string()
                        };
                        if widgets::menu_row(ui, &words, "Delete").clicked() {
                            take_out = Some(if several {
                                page.frames_picked.clone()
                            } else {
                                vec![n]
                            });
                            ui.close();
                        }
                        if widgets::menu_row(ui, "Take every frame out", "").clicked() {
                            take_out = Some((0..frames.len()).collect());
                            ui.close();
                        }
                        widgets::menu_line(ui);
                        // How long it shows, in steps of the clip's speed.
                        for steps in 1..=4u32 {
                            let words = if steps == 1 {
                                "Shows for 1 step".to_string()
                            } else {
                                format!("Shows for {steps} steps")
                            };
                            let tick = if held == u64::from(steps) { "✓" } else { "" };
                            if widgets::menu_row(ui, &words, tick).clicked() {
                                hold = Some((n, steps));
                                ui.close();
                            }
                        }
                    });
                }
                // Where a frame being dragged would go: a line between
                // the tiles.
                if dragged.is_some()
                    && let Some(x) = ui.input(|i| i.pointer.latest_pos()).map(|p| p.x)
                {
                    let place = drop_place(&tiles, x);
                    let line_x = tiles.get(place).map_or_else(
                        || tiles.last().map_or(x, |t| t.right() + size::GAP / 2.0),
                        |t| t.left() - size::GAP / 2.0,
                    );
                    let top = tiles.first().map_or(strip.top(), |t| t.top());
                    ui.painter().vline(
                        line_x,
                        top..=top + size::CLIP_FRAME,
                        egui::Stroke::new(2.0, colour::ACCENT),
                    );
                }
                let response = widgets::add_tile(ui, size::CLIP_FRAME, "Add a frame");
                let tile = response.rect;
                if let Some(editing) = page.clips.clips.get(page.picked) {
                    let at = pos2(
                        tile.right() + size::GAP,
                        tile.top() + size::CLIP_STRIP_H - 16.0,
                    );
                    hitboxes::names_after(ui, at, editing);
                }
                // The pieces as pictures, each named when pointed at: a
                // click adds it as the last frame, and the list stays open
                // to add more.
                egui::Popup::menu(&response)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .show(|ui| {
                        ui.set_width(PICKER_W);
                        if pieces.is_empty() {
                            widgets::label(
                                ui,
                                "Make the picture an atlas first",
                                text::row(),
                                colour::TEXT_META,
                            );
                        }
                        egui::ScrollArea::vertical()
                            .max_height(size::MENU_ROW_H * 12.0)
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = vec2(size::GAP, size::GAP);
                                    for piece in pieces {
                                        if piece_tile(ui, piece, picture).clicked() {
                                            add_frame(page, &piece.name);
                                        }
                                    }
                                });
                            });
                    });
            });
        });
    if let Some((from, x)) = dropped {
        move_frame(page, from, drop_place(&tiles, x));
    }
    // Delete takes the picked frames out, when frames are picked and no
    // hitbox is (the clip list leaves them to this).
    if take_out.is_none()
        && !page.frames_picked.is_empty()
        && page.hitboxes.picked.is_none()
        && widgets::delete_pressed(ui)
    {
        take_out = Some(page.frames_picked.clone());
    }
    if let Some(gone) = take_out {
        take_frames_out(page, &gone);
    }
    if let Some((n, steps)) = hold
        && let Some(clip) = page.clips.clips.get_mut(page.picked)
    {
        clip.set_hold(n, steps);
    }
}

/// How wide the frame picker is: room for a few pieces across.
const PICKER_W: f32 = 6.0 * (PICKER_TILE + size::GAP);

/// A piece's side in the frame picker.
const PICKER_TILE: f32 = 44.0;

/// A piece of the clip's picture as a tile to click in the frame picker,
/// named when pointed at.
fn piece_tile(
    ui: &mut egui::Ui,
    piece: &Piece,
    picture: Option<(egui::TextureId, [u32; 2])>,
) -> egui::Response {
    let (square, response) = ui.allocate_exact_size(vec2(PICKER_TILE, PICKER_TILE), Sense::click());
    widgets::tile_back(ui, square, false, response.hovered());
    if let Some((texture, size)) = picture {
        widgets::paint_piece(
            ui,
            square.shrink(size::GAP),
            texture,
            size,
            piece.rect(),
            false,
            false,
        );
    }
    #[cfg(test)]
    crate::ui::test_window::note(&response, &format!("Frame {}", piece.name));
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(&piece.name)
}

/// The frames picked after a click on frame `n`: it alone; with Ctrl, it
/// added or taken away; with Shift, every frame from the last picked to
/// it.
fn picked_frames(was: &[usize], n: usize, ctrl: bool, shift: bool) -> Vec<usize> {
    if shift && let Some(&from) = was.last() {
        let mut picked: Vec<usize> = was.to_vec();
        for at in from.min(n)..=from.max(n) {
            if !picked.contains(&at) {
                picked.push(at);
            }
        }
        picked
    } else if ctrl {
        let mut picked: Vec<usize> = was.iter().copied().filter(|&at| at != n).collect();
        if !was.contains(&n) {
            picked.push(n);
        }
        picked
    } else {
        vec![n]
    }
}

/// Takes the frames `gone` (their places in the strip) out of the picked
/// clip facing the way shown, all at once; nothing is left picked.
fn take_frames_out(page: &mut OpenClips, gone: &[usize]) {
    let facing = page.facing;
    if let Some(direction) = page
        .clips
        .clips
        .get_mut(page.picked)
        .and_then(|c| c.directions.iter_mut().find(|d| d.facing == facing))
    {
        let count = direction.frames.len();
        let mut at = 0;
        direction.frames.retain(|_| {
            let keep = !gone.contains(&at);
            at += 1;
            keep
        });
        let last = direction.frames.len().saturating_sub(1);
        page.paused_at = page.paused_at.map(|p| p.min(last));
        // The holds of those taken out go with them.
        if let Some(clip) = page.clips.clips.get_mut(page.picked) {
            let kept: Vec<u32> = (0..count)
                .filter(|at| !gone.contains(at))
                .map(|at| clip.hold(at) as u32)
                .collect();
            clip.holds.clear();
            for (at, steps) in kept.into_iter().enumerate() {
                clip.set_hold(at, steps);
            }
        }
    }
    page.frames_picked.clear();
}

/// The frame `by` frames from `at`, among `count`, going round.
fn stepped(at: usize, by: i32, count: usize) -> usize {
    let count = count.max(1) as i64;
    (at as i64 + i64::from(by)).rem_euclid(count) as usize
}

/// Where a frame dragged in the strip goes, given the tiles' rects and
/// the pointer's place across: before the first tile whose middle is past
/// it, else at the end.
fn drop_place(tiles: &[Rect], x: f32) -> usize {
    tiles
        .iter()
        .position(|t| x < t.center().x)
        .unwrap_or(tiles.len())
}

/// Moves frame `from` to before `to` (counted as the strip was) in the
/// picked clip facing the way shown; whether it moved.
fn move_frame(page: &mut OpenClips, from: usize, to: usize) -> bool {
    let facing = page.facing;
    let Some(direction) = page
        .clips
        .clips
        .get_mut(page.picked)
        .and_then(|c| c.directions.iter_mut().find(|d| d.facing == facing))
    else {
        return false;
    };
    let to = if to > from { to - 1 } else { to };
    if from >= direction.frames.len() || to == from {
        return false;
    }
    let frame = direction.frames.remove(from);
    let to = to.min(direction.frames.len());
    direction.frames.insert(to, frame);
    // Its hold goes with it.
    if let Some(clip) = page.clips.clips.get_mut(page.picked) {
        let mut holds: Vec<u32> = (0..=from.max(to)).map(|at| clip.hold(at) as u32).collect();
        let held = holds.remove(from);
        holds.insert(to, held);
        for (at, steps) in holds.into_iter().enumerate() {
            clip.set_hold(at, steps);
        }
    }
    page.paused_at = Some(to);
    true
}

/// Adds the piece `name` as the picked clip's last frame facing the way
/// shown.
fn add_frame(page: &mut OpenClips, name: &str) {
    let facing = page.facing;
    let Some(clip) = page.clips.clips.get_mut(page.picked) else {
        return;
    };
    if clip.directions.is_empty() {
        clip.set_ways(clip.ways);
    }
    let direction: usize = clip
        .directions
        .iter()
        .position(|d| d.facing == facing)
        .unwrap_or_default();
    if let Some(direction) = clip.directions.get_mut(direction)
        && direction.frames.len() < clips::MOST_FRAMES
    {
        direction.frames.push(name.to_string());
    }
}

/// The picked clip's settings, its events and the file's looks.
fn clip_settings(
    ui: &mut egui::Ui,
    rect: Rect,
    page: &mut OpenClips,
    pictures: &[(String, String)],
    layer_names: &[String],
) {
    let under = frame::column_head(
        ui,
        rect,
        "Clip",
        page.clips
            .clips
            .get(page.picked)
            .map_or("", |c| c.name.as_str()),
        "",
    );
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(under.shrink(size::GAP + 2.0)));
    inside.set_clip_rect(under);
    egui::ScrollArea::vertical()
        .id_salt("clip settings")
        .auto_shrink([false, false])
        .show(&mut inside, |ui| {
            ui.spacing_mut().item_spacing.y = size::CARD_GAP;
            if let Some(clip) = page.clips.clips.get_mut(page.picked) {
                fields::card(ui, "Playing", |ui| {
                    fields::row(ui, "Speed", |ui| {
                        let number = Number {
                            speed: 0.1,
                            range: f64::from(clips::FPS_RANGE.0)..=f64::from(clips::FPS_RANGE.1),
                            decimals: 1,
                            ..Number::default()
                        }
                        .unit(" a second");
                        fields::number_box(ui, "Speed", &mut clip.fps, &number, f32::INFINITY);
                    });
                    fields::row(ui, "Loops", |ui| {
                        fields::checkbox(ui, "Loops", &mut clip.looping);
                    });
                    fields::row(ui, "Faces", |ui| {
                        let ways = [
                            (Ways::One, "One way"),
                            (Ways::Four, "Four ways"),
                            (Ways::Eight, "Eight ways"),
                        ];
                        let mut chosen =
                            ways.iter().position(|(w, _)| *w == clip.ways).unwrap_or(0);
                        let names = ways.map(|(_, n)| n);
                        if fields::dropdown(ui, "Faces", &mut chosen, &names, f32::INFINITY) {
                            clip.set_ways(ways[chosen].0);
                        }
                    });
                });
                fields::card(ui, "Frame events", |ui| {
                    let mut remove = None;
                    for (n, event) in clip.events.iter().enumerate() {
                        ui.horizontal(|ui| {
                            widgets::label(
                                ui,
                                &format!("Frame {}", event.frame),
                                text::row(),
                                colour::TEXT_LABEL,
                            );
                            widgets::label(ui, &event.name, text::row(), colour::TEXT_PRIMARY);
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if fields::icon_button(ui, Icon::Close, "Remove the event")
                                        .clicked()
                                    {
                                        remove = Some(n);
                                    }
                                },
                            );
                        });
                    }
                    if let Some(n) = remove {
                        clip.events.remove(n);
                    }
                    if clip.events.is_empty() {
                        widgets::sentence(ui, "Nothing happens on its frames yet.");
                    }
                    ui.horizontal(|ui| {
                        let most = clip
                            .directions
                            .iter()
                            .map(|d| d.frames.len())
                            .max()
                            .unwrap_or(1)
                            .max(1);
                        page.event_frame = page.event_frame.clamp(1, most as u32);
                        fields::number_box(
                            ui,
                            "Event frame",
                            &mut page.event_frame,
                            &Number::whole(1.0, most as f64),
                            56.0,
                        );
                        // The name takes what the frame and Add leave, so
                        // the row fits however narrow the column is.
                        let gaps = 2.0 * ui.spacing().item_spacing.x;
                        let name_w = (ui.available_width() - 56.0 - gaps - widgets::plain_width(ui, "Add")).max(60.0);
                        fields::text_box(ui, "Event name", &mut page.event_name, "step", name_w);
                        let name = page.event_name.trim().to_string();
                        let can = !name.is_empty() && clip.events.len() < clips::MOST_EVENTS;
                        if ui
                            .add_enabled_ui(can, |ui| widgets::plain(ui, "Add"))
                            .inner
                            .clicked()
                        {
                            clip.events.push(Event {
                                frame: page.event_frame,
                                name,
                            });
                            clip.events.sort_by_key(|e| e.frame);
                            page.event_name.clear();
                        }
                    });
                });
            }
            super::clip_hitboxes::hitbox_card(ui, page, page.picked, layer_names);
            fields::card(ui, "Looks", |ui| {
                widgets::sentence(
                    ui,
                    "Other pictures with the same atlas pieces, any of which these clips can be shown in.",
                );
                let mut remove = None;
                let names: Vec<&str> = pictures.iter().map(|(_, n)| n.as_str()).collect();
                for (n, look) in page.clips.looks.iter_mut().enumerate() {
                    fields::row(ui, &look.name.clone(), |ui| {
                        let mut chosen = pictures
                            .iter()
                            .position(|(k, _)| *k == look.picture)
                            .unwrap_or(0);
                        if fields::dropdown(
                            ui,
                            &format!("Look {}", n + 1),
                            &mut chosen,
                            &names,
                            ui.available_width() - size::ICON_BUTTON - size::GAP,
                        ) && let Some((key, _)) = pictures.get(chosen)
                        {
                            look.picture.clone_from(key);
                        }
                        if fields::icon_button(ui, Icon::Close, "Remove the look").clicked() {
                            remove = Some(n);
                        }
                    });
                }
                if let Some(n) = remove {
                    page.clips.looks.remove(n);
                }
                if page.clips.looks.len() < clips::MOST_LOOKS
                    && widgets::plain(ui, "Add a look").clicked()
                {
                    let name = (1..)
                        .map(|n| format!("Look {n}"))
                        .find(|n| !page.clips.looks.iter().any(|l| l.name == *n))
                        .unwrap_or_default();
                    page.clips.looks.push(ClipLook {
                        name,
                        picture: page.clips.picture.clone(),
                    });
                }
            });
        });
}

/// The widths of the clip list and the settings on a page `width` wide.
/// They're their full widths while the frames between them keep room;
/// in a narrower window they give way, down to their narrowest, so the
/// frames always show.
fn column_widths(width: f32) -> (f32, f32) {
    let full = size::CLIPS_LIST_W + size::CLIPS_SETTINGS_W;
    let room = (width - size::CLIPS_MIDDLE_MIN_W).max(0.0);
    if room >= full {
        return (size::CLIPS_LIST_W, size::CLIPS_SETTINGS_W);
    }
    let least = size::CLIPS_LIST_MIN_W + size::CLIPS_SETTINGS_MIN_W;
    let share = ((room - least) / (full - least)).clamp(0.0, 1.0);
    (
        size::CLIPS_LIST_MIN_W + share * (size::CLIPS_LIST_W - size::CLIPS_LIST_MIN_W),
        size::CLIPS_SETTINGS_MIN_W + share * (size::CLIPS_SETTINGS_W - size::CLIPS_SETTINGS_MIN_W),
    )
}

#[cfg(test)]
#[path = "clips_page_tests.rs"]
mod tests;
