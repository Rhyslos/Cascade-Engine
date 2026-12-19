//! A picture on its own tab, to see it large: opened by a double-click on
//! a picture in the Library. The middle shows it at a whole zoom (pixel
//! art stays crisp), looked around as every view is; down the left, the
//! project's pictures, a click showing another; Properties says what it is.

use super::Editor;
use super::effects_tab::{FileAct, file_menu};
use crate::library::{AssetId, Kind};
use crate::ui::frame;
use crate::ui::icons::Icon;
use crate::ui::look_around::Look;
use crate::ui::theme::{colour, size, text};
use crate::ui::{fields, widgets};
use eframe::egui::{self, Align2, Rect, Sense, Ui, pos2, vec2};

/// The picture open on its tab.
pub(super) struct OpenPicture {
    /// Its place in the Library.
    pub(super) path: String,
    /// How it's looked at: panned and zoomed over its fit.
    look: Look,
}

impl OpenPicture {
    /// The file it shows.
    pub(super) fn file(&self) -> &str {
        &self.path
    }
}

impl Editor {
    /// Opens the picture at `path` on its tab, in front: one picture tab,
    /// showing the picture opened last.
    pub(super) fn open_picture(&mut self, path: &str) {
        if self.picture_view.as_ref().is_none_or(|p| p.path != path) {
            self.picture_view = Some(OpenPicture {
                path: path.to_string(),
                look: Look::default(),
            });
        }
        self.bring_picture_forward();
    }

    /// Brings the picture's tab forward.
    pub(super) fn bring_picture_forward(&mut self) {
        self.all_pages_behind();
        self.front_picture = true;
    }

    /// Whether the picture's tab is in front.
    pub(super) fn picture_in_front(&self) -> bool {
        self.front_picture && self.picture_view.is_some() && !self.front_sheet
    }

    /// The picture tab's name: its file's name without its extension.
    pub(super) fn picture_view_name(&self) -> String {
        self.picture_view
            .as_ref()
            .map(|p| {
                let name = p.path.rsplit('/').next().unwrap_or(&p.path);
                name.rsplit_once('.')
                    .map_or(name, |(stem, _)| stem)
                    .to_string()
            })
            .unwrap_or_default()
    }

    /// The project's pictures, as their place and their name.
    fn picture_files(&self) -> Vec<(String, String, AssetId)> {
        self.library
            .iter()
            .flat_map(|library| library.entries())
            .filter(|e| e.kind == Kind::Picture)
            .filter_map(|e| Some((e.path.clone(), e.stem().to_string(), e.id?)))
            .collect()
    }

    /// Down the left: the project's pictures, the one shown lit, a click
    /// showing another; each with the files' menu (Rename, Duplicate, Show
    /// in Library, Delete).
    pub(super) fn picture_list(&mut self, ui: &mut Ui, area: Rect) {
        let files = self.picture_files();
        let head = frame::column_head(ui, area, "Pictures", &files.len().to_string(), "");
        let mut inside =
            ui.new_child(egui::UiBuilder::new().max_rect(head.shrink2(vec2(size::GAP, size::GAP))));
        inside.spacing_mut().item_spacing.y = 0.0;
        let shown = self.picture_view.as_ref().map(|p| p.path.clone());
        self.claim_keys(ui, area, super::KeysOn::Pictures);
        let mut act: Option<(String, FileAct)> = None;
        if self.delete_key_on(ui, super::KeysOn::Pictures)
            && let Some(path) = &shown
        {
            act = Some((path.clone(), FileAct::Delete));
        }
        let mut opened = None;
        egui::ScrollArea::vertical()
            .id_salt("picture list")
            .auto_shrink([false, false])
            .show(&mut inside, |ui| {
                for (path, name, _) in &files {
                    let (_, response) = frame::list_row(
                        ui,
                        Some((Icon::Sprite, colour::KIND_PICTURE)),
                        name,
                        "",
                        0,
                        shown.as_ref() == Some(path),
                    );
                    if response.clicked() {
                        opened = Some(path.clone());
                    }
                    response.context_menu(|ui| {
                        if let Some(chosen) = file_menu(ui) {
                            act = Some((path.clone(), chosen));
                        }
                    });
                }
            });
        if let Some(path) = opened {
            self.open_picture(&path);
        }
        match act {
            Some((path, FileAct::Rename)) => {
                self.show_in_library(&path);
                self.library_panel.renaming = Some((
                    path.clone(),
                    path.rsplit('/').next().unwrap_or(&path).to_string(),
                    true,
                ));
            }
            Some((path, FileAct::Duplicate)) => {
                if let Some(copy) = self.duplicate_file(&path) {
                    self.open_picture(&copy);
                }
            }
            Some((path, FileAct::ShowInLibrary)) => self.show_in_library(&path),
            Some((path, FileAct::Delete)) => {
                if shown.as_deref() == Some(path.as_str()) {
                    self.picture_view = None;
                    self.front_picture = false;
                }
                self.delete_file(&path);
            }
            None => {}
        }
    }

    /// The middle: the picture, fitted at a whole zoom when it fits (at a
    /// share of its size when it's bigger than the room), on the view's
    /// dark, with its size at the foot. The middle button drags it, the
    /// wheel zooms towards the pointer, `F` fits it again.
    pub(super) fn picture_centre(&mut self, ui: &mut Ui, view: Rect) {
        ui.painter().rect_filled(view, 0.0, colour::VIEWPORT);
        let Some(open) = &self.picture_view else {
            return;
        };
        let key = self
            .library
            .as_ref()
            .and_then(|l| l.at(&open.path))
            .and_then(|e| e.id);
        let texture = key.and_then(|key| self.full_texture(ui.ctx(), &key));
        let Some(open) = &mut self.picture_view else {
            return;
        };
        let Some((texture, [w, h])) = texture else {
            widgets::words(
                ui,
                view,
                Align2::CENTER_CENTER,
                "This picture can't be read: its file may be gone or damaged.",
                text::row(),
                colour::TEXT_META,
            );
            return;
        };
        let response = ui.interact(view, ui.id().with("picture view"), Sense::click_and_drag());
        open.look.steer(ui, &response, view, true);
        let room = view.shrink(size::GAP * 6.0);
        let (wf, hf) = (w.max(1) as f32, h.max(1) as f32);
        let fit = (room.width() / wf).min(room.height() / hf);
        let fit = if fit >= 1.0 { fit.floor() } else { fit };
        let fitted = Rect::from_center_size(view.center(), vec2(wf, hf) * fit);
        let shown = open.look.rect(view, fitted);
        let painter = ui.painter().with_clip_rect(view);
        painter.rect_filled(shown, 0.0, colour::APP);
        painter.image(
            texture,
            shown,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
        painter.rect_stroke(
            shown,
            0.0,
            egui::Stroke::new(size::LINE, colour::LINE),
            egui::StrokeKind::Outside,
        );
        let zoom = fit * open.look.zoom;
        let words = format!(
            "{w} × {h} px · {}% · the wheel zooms, the middle button drags, F fits it again",
            (zoom * 100.0).round()
        );
        widgets::words(
            ui,
            Rect::from_min_max(
                pos2(
                    view.left() + size::GAP * 2.0,
                    view.bottom() - size::GAP * 6.0,
                ),
                pos2(view.right() - size::GAP * 2.0, view.bottom() - size::GAP),
            ),
            Align2::LEFT_CENTER,
            &words,
            text::small(),
            colour::TEXT_META,
        );
    }

    /// Properties beside the picture: its name, where it is, its size and
    /// how many pieces it's cut into.
    pub(super) fn picture_properties(&mut self, ui: &mut Ui, area: Rect) {
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let name = self.picture_view_name();
        let head = frame::column_head(ui, area, "Properties", &name, "");
        let Some(open) = &self.picture_view else {
            return;
        };
        let path = open.path.clone();
        let entry = self.library.as_ref().and_then(|l| l.at(&path)).cloned();
        let size = entry
            .as_ref()
            .and_then(|e| e.id)
            .and_then(|id| self.full_texture(ui.ctx(), &id))
            .map(|(_, size)| size);
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(head.shrink(size::CARD_GAP)));
        let mut show = false;
        fields::card(&mut side, "Picture", |ui| {
            fields::row(ui, "Name", |ui| {
                widgets::label(ui, &name, text::row(), colour::TEXT_PRIMARY);
            });
            fields::row(ui, "File", |ui| {
                widgets::label(ui, &path, text::row(), colour::TEXT_BODY);
            });
            if let Some([w, h]) = size {
                fields::row(ui, "Size", |ui| {
                    widgets::label(ui, &format!("{w} × {h} px"), text::row(), colour::TEXT_BODY);
                });
            }
            if let Some(entry) = &entry {
                let pieces = entry.pieces.len();
                fields::row(ui, "Pieces", |ui| {
                    let words = match pieces {
                        0 => "None: shown whole".to_string(),
                        1 => "1".to_string(),
                        n => n.to_string(),
                    };
                    widgets::label(ui, &words, text::row(), colour::TEXT_BODY);
                });
            }
            ui.add_space(size::GAP);
            show = widgets::dashed_button(ui, "Show in Library").clicked();
        });
        if show {
            self.show_in_library(&path);
        }
    }
}
