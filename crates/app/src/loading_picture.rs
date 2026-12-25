//! What a game's window shows while the game loads: the project's picture on
//! its background.

use eframe::egui;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The picture and its background, and until when they're shown.
pub(crate) struct LoadingPicture {
    background: egui::Color32,
    picture: Option<Arc<egui::ColorImage>>,
    /// It on the card in use.
    shown: Option<egui::TextureHandle>,
    at_least: Duration,
    /// When it was first seen.
    since: Option<Instant>,
}

impl LoadingPicture {
    /// As `settings` say, with the PNG `picture` its picture. One that can't
    /// be read is left out.
    pub(crate) fn new(
        settings: &crate::window_settings::Settings,
        picture: Option<Vec<u8>>,
    ) -> Self {
        let [r, g, b] = settings.background.map(|v| (v * 255.0).round() as u8);
        let read = |png: Vec<u8>| {
            let picture = image::load_from_memory_with_format(&png, image::ImageFormat::Png);
            let picture = picture.ok()?.to_rgba8();
            let size = [picture.width() as usize, picture.height() as usize];
            let pixels = egui::ColorImage::from_rgba_unmultiplied(size, picture.as_raw());
            Some(Arc::new(pixels))
        };
        Self {
            background: egui::Color32::from_rgb(r, g, b),
            picture: picture.and_then(read),
            shown: None,
            at_least: Duration::from_secs_f32(settings.at_least.max(0.0)),
            since: None,
        }
    }

    /// Draws it filling `ui`.
    pub(crate) fn show(&mut self, ui: &egui::Ui) {
        self.since.get_or_insert_with(Instant::now);
        let room = ui.max_rect();
        ui.painter().rect_filled(room, 0.0, self.background);
        let Some(picture) = &self.picture else {
            return;
        };
        let most = ui.input(|i| i.max_texture_side);
        if picture.size.iter().any(|side| *side == 0 || *side > most) {
            return;
        }
        let texture = self.shown.get_or_insert_with(|| {
            let look = egui::TextureOptions {
                // Whole pixels when it's shown larger, smooth when smaller.
                magnification: egui::TextureFilter::Nearest,
                ..egui::TextureOptions::LINEAR
            };
            ui.ctx()
                .load_texture("the loading picture", Arc::clone(picture), look)
        });
        let whole = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
        let place = place(room, texture.size_vec2(), ui.ctx().pixels_per_point());
        ui.painter()
            .image(texture.id(), place, whole, egui::Color32::WHITE);
    }

    /// Lets go of it on the card there was: it's put on the next one.
    pub(crate) fn let_go(&mut self) {
        self.shown = None;
    }

    /// When it's been shown for long enough: none before it's been seen.
    pub(crate) fn until(&self) -> Option<Instant> {
        self.since.map(|since| since + self.at_least)
    }
}

/// Where a picture of `size` pixels goes in the middle of `room`, as large as
/// fits in whole steps, or smaller when it doesn't. `a_point` is how many of
/// the screen's pixels a point is.
fn place(room: egui::Rect, size: egui::Vec2, a_point: f32) -> egui::Rect {
    let fits = (room.size() * a_point / size).min_elem();
    let times = if fits >= 1.0 { fits.floor() } else { fits };
    let size = (size * times).round();
    let corner = ((room.center() * a_point) - size / 2.0).round();
    egui::Rect::from_min_size(corner / a_point, size / a_point)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Pos2, Rect, vec2};

    #[test]
    fn it_grows_in_whole_steps_and_shrinks_to_fit() {
        let room = Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 500.0));
        let at = place(room, vec2(200.0, 100.0), 1.0);
        assert_eq!(at.size(), vec2(1000.0, 500.0));
        let at = place(room, vec2(300.0, 200.0), 1.0);
        assert_eq!(at.size(), vec2(600.0, 400.0));
        assert_eq!(at.center(), room.center());
        let at = place(room, vec2(2000.0, 400.0), 1.0);
        assert_eq!(at.size(), vec2(1000.0, 200.0));
        // Whole pixels of the screen, not whole points.
        let at = place(room, vec2(300.0, 200.0), 1.5);
        assert_eq!(at.size() * 1.5, vec2(900.0, 600.0));
        assert_eq!((at.min * 1.5).x.fract(), 0.0);
    }

    #[test]
    fn it_s_shown_for_long_enough_from_when_it_s_first_seen() {
        let settings = crate::window_settings::Settings {
            at_least: 2.0,
            ..Default::default()
        };
        let mut loading = LoadingPicture::new(&settings, Some(b"not a picture".to_vec()));
        assert!(loading.picture.is_none());
        assert_eq!(loading.until(), None);
        let ctx = egui::Context::default();
        let before = Instant::now();
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| loading.show(ui));
        let until = loading.until().unwrap();
        assert!(until >= before + Duration::from_secs(2));
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| loading.show(ui));
        assert_eq!(loading.until(), Some(until), "counted from the first time");
    }
}
