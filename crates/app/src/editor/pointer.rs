//! The game's pointer: the computer's own, a picture of the project's or
//! none, gone while a gamepad is used or it's been still for a while. In the
//! editor its picture is drawn over the Game tab; in a window of its own the
//! window has it, so it's never a frame behind the mouse.

use super::Editor;
use crate::input_settings::Pointer;
use crate::library::AssetId;
use eframe::egui;
use game::input::Sticks;
use std::time::Instant;

/// The largest a pointer is drawn, a side, in the screen's pixels.
const LARGEST: u32 = 256;

/// What the mouse and the gamepad did last.
#[derive(Debug, Default)]
pub(super) struct PointerUse {
    /// When the mouse last moved or was pressed.
    moved: Option<Instant>,
    /// Whether the gamepad was used since.
    pad: bool,
}

/// A picture to point with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PointerPicture {
    /// The project's picture, by its ID.
    pub(crate) id: String,
    /// How many of the screen's pixels each of its own is.
    pub(crate) times: u32,
    /// Whether it points with its middle, not its top left corner.
    pub(crate) middle: bool,
}

impl PointerUse {
    /// Notes what was used: whether the mouse was, and the gamepad's buttons
    /// down and sticks.
    pub(super) fn used(&mut self, mouse: bool, buttons: usize, sticks: Sticks) {
        let leans = |[x, y]: [f32; 2]| x.hypot(y) > 0.5;
        if mouse || self.moved.is_none() {
            self.moved = Some(Instant::now());
            self.pad = false;
        }
        if buttons > 0 || leans(sticks.left) || leans(sticks.right) {
            self.pad = true;
        }
    }

    /// Whether the pointer is out of the way, when it goes after `after`
    /// seconds: 0 for never.
    fn is_gone(&self, after: f32) -> bool {
        after > 0.0
            && (self.pad
                || self
                    .moved
                    .is_some_and(|moved| moved.elapsed().as_secs_f32() >= after))
    }
}

impl Editor {
    /// Shows the game's pointer over `picture`, the game in `ui`, `times` of
    /// the screen's points to each of its pixels.
    pub(super) fn show_pointer(&mut self, ui: &egui::Ui, picture: egui::Rect, times: f32) {
        if let Some(alone) = &mut self.alone {
            alone.pointer = None;
        }
        if !self.running() || self.clock.paused {
            return;
        }
        let Some(mouse) = self.project.as_ref().map(|p| p.file.mouse.clone()) else {
            return;
        };
        let Some(at) = ui
            .ctx()
            .pointer_hover_pos()
            .filter(|at| self.is_alone() || picture.contains(*at))
            .filter(|_| self.is_alone() || ui.ui_contains_pointer())
        else {
            return;
        };
        if self.pointer_use.is_gone(mouse.hide_after) || mouse.pointer == Pointer::None {
            ui.ctx().set_cursor_icon(egui::CursorIcon::None);
            // It goes by itself, with nothing else to draw for.
            return;
        }
        let Pointer::Picture(id) = mouse.pointer else {
            return;
        };
        let a_point = ui.ctx().pixels_per_point();
        let times = (times * a_point).round().max(1.0) as u32;
        if let Some(alone) = &mut self.alone {
            alone.pointer = Some(PointerPicture {
                id,
                times,
                middle: mouse.middle,
            });
            return;
        }
        // One that's gone from the project leaves the computer's own.
        let texture = AssetId::parse(&id).and_then(|id| self.full_texture(ui.ctx(), &id));
        let Some((texture, size)) = texture else {
            return;
        };
        ui.ctx().set_cursor_icon(egui::CursorIcon::None);
        let times = fitting(size, times) as f32 / a_point;
        let size = egui::vec2(size[0] as f32, size[1] as f32) * times;
        let corner = if mouse.middle { at - size / 2.0 } else { at };
        let whole = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
        ui.painter().image(
            texture,
            egui::Rect::from_min_size(corner, size),
            whole,
            egui::Color32::WHITE,
        );
    }
}

/// As many `times` a picture of `size` as keeps it within [`LARGEST`].
fn fitting(size: [u32; 2], times: u32) -> u32 {
    times.min(LARGEST / size[0].max(size[1]).max(1)).max(1)
}

/// The PNG `png` as `shown` has it: its colours, its size, and the pixel it
/// points with. None when it can't be read, or is too big to point with.
pub(crate) fn drawn(png: &[u8], shown: &PointerPicture) -> Option<(Vec<u8>, [u16; 2], [u16; 2])> {
    let picture = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .ok()?
        .to_rgba8();
    let size = [picture.width(), picture.height()];
    if size[0].max(size[1]) > LARGEST || size.contains(&0) {
        return None;
    }
    let times = fitting(size, shown.times);
    let [w, h] = size.map(|side| side * times);
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            pixels.extend_from_slice(&picture.get_pixel(x / times, y / times).0);
        }
    }
    let size = [w as u16, h as u16];
    let point = if shown.middle {
        size.map(|side| side / 2)
    } else {
        [0, 0]
    };
    Some((pixels, size, point))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn it_goes_when_still_or_when_a_gamepad_is_used_and_comes_back() {
        let mut used = PointerUse::default();
        used.used(false, 0, Sticks::default());
        assert!(!used.is_gone(3.0));
        used.moved = Instant::now().checked_sub(Duration::from_secs(4));
        assert!(used.is_gone(3.0));
        assert!(!used.is_gone(0.0), "it never goes");
        used.used(true, 0, Sticks::default());
        assert!(!used.is_gone(3.0), "back as it moves");
        used.used(false, 1, Sticks::default());
        assert!(used.is_gone(3.0), "a gamepad's button");
        used.used(true, 0, Sticks::default());
        let leant = Sticks {
            left: [0.9, 0.0],
            ..Sticks::default()
        };
        used.used(false, 0, leant);
        assert!(used.is_gone(3.0), "a gamepad's stick");
    }

    #[test]
    fn its_picture_is_drawn_larger_in_whole_steps() {
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_fn(2, 1, |x, _| image::Rgba([x as u8 * 255, 0, 0, 255]))
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let mut shown = PointerPicture {
            id: String::new(),
            times: 3,
            middle: false,
        };
        let (pixels, size, point) = drawn(png.get_ref(), &shown).unwrap();
        assert_eq!((size, point), ([6, 3], [0, 0]));
        assert_eq!(pixels.len(), 6 * 3 * 4);
        assert_eq!([pixels[2 * 4], pixels[3 * 4]], [0, 255]);
        shown.middle = true;
        shown.times = 1000;
        let (_, size, point) = drawn(png.get_ref(), &shown).unwrap();
        assert_eq!((size, point), ([256, 128], [128, 64]), "never too big");
        assert!(drawn(b"not a picture", &shown).is_none());
    }
}
