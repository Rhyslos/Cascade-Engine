//! How the Screen page looks at a screen: the window it's tried in, the
//! level behind it, the safe area and snapping, with their part of the bar
//! across the top and the pills over the canvas.

use super::Editor;
use super::screen_values::Trying;
use super::view_pills::{pill_at, zoom_words};
use crate::ui::look_around::Look;
use crate::ui::theme::{colour, size};
use crate::ui::{fields, ribbon, widgets};
use eframe::egui::{self, Rect, Ui};
use game::screens::{ForPlayer, Sizes};

/// The windows a screen can be tried in: a name, and its size in pixels.
const WINDOWS: [(&str, [u32; 2]); 8] = [
    ("Full HD · 1920 × 1080", [1920, 1080]),
    ("Handheld · 1280 × 800", [1280, 800]),
    ("Tall · 2560 × 1600", [2560, 1600]),
    ("Old monitor · 1024 × 768", [1024, 768]),
    ("Ultrawide · 3440 × 1440", [3440, 1440]),
    ("Widest · 5120 × 1440", [5120, 1440]),
    ("Phone · 2340 × 1080", [2340, 1080]),
    ("Upright phone · 1080 × 2340", [1080, 2340]),
];

/// How wide the sizes to try are.
const SIZES_W: f32 = 96.0;

/// How much of the picture's edge a television or a rounded corner can
/// hide: what matters stays inside it.
const EDGE_SHARE: f32 = 0.05;

/// How every screen is looked at on its page.
#[derive(Debug, Clone, Copy)]
pub(super) struct ScreenView {
    /// The window it's tried in, by its place among [`WINDOWS`].
    window: usize,
    /// Whether the safe area is outlined.
    safe: bool,
    /// Whether what's dragged lands on others' edges and middles.
    pub(super) snap: bool,
    /// The sizes a player could have, tried on it.
    pub(super) sizes: Sizes,
    /// Whether the open level is shown behind it.
    pub(super) level: bool,
}

impl Default for ScreenView {
    fn default() -> Self {
        Self {
            window: 0,
            safe: true,
            snap: true,
            sizes: Sizes::default(),
            level: true,
        }
    }
}

impl ScreenView {
    /// The window's size, in pixels.
    pub(super) fn window(&self) -> [u32; 2] {
        WINDOWS[self.window.min(WINDOWS.len() - 1)].1
    }

    /// The safe area of `picture`, if it's shown.
    pub(super) fn safe_area(&self, picture: Rect) -> Option<Rect> {
        self.safe
            .then(|| picture.shrink2(picture.size() * EDGE_SHARE))
    }
}

impl Editor {
    /// The Screen page's part of the ribbon's row.
    pub(super) fn screen_ribbon(&mut self, row: &mut Ui) {
        let view = &mut self.screen_view;
        ribbon::part_name(row, "Screen");
        let names = WINDOWS.map(|(name, _)| name);
        fields::dropdown(
            row,
            "Window to try",
            &mut view.window,
            &names,
            size::SETTING_CONTROL_W * 0.75,
        );
        let given = self.screen_page.as_ref().map(|p| p.screen.player);
        sizes_button(row, &mut view.sizes, &given.unwrap_or_default());
        ribbon::divider(row);
        ribbon::check_row(row, "Safe area", &mut view.safe).on_hover_text(
            "Outline what every television and phone shows: some hide a little at the edges",
        );
        row.add_space(size::GAP);
        ribbon::check_row(row, "Snap", &mut view.snap).on_hover_text(
            "What's dragged lands in line with the parts round it, by their edges and middles",
        );
        ribbon::divider(row);
        self.values_button(row);
    }

    /// The pills over the canvas in `area`: its zoom (a window pixel at
    /// 100% is one of the screen's; `whole` points wide it's fitted), and
    /// what's behind the screen.
    pub(super) fn screen_pills(&mut self, ui: &Ui, area: Rect, whole: f32) {
        let at = area.min + egui::vec2(size::OVERLAY_INSET, size::OVERLAY_INSET);
        let level = self.level_name();
        let full = self.screen_view.window()[0] as f32 / ui.ctx().pixels_per_point();
        let Some(page) = &mut self.screen_page else {
            return;
        };
        let zoom = format!("2D · {}", zoom_words(whole * page.look.zoom / full));
        let spot = pill_at(ui, at.x, at.y, &zoom);
        let pill = widgets::pill(ui, spot, &zoom, true, false, "screen zoom pill")
            .on_hover_text("How big the window is shown");
        egui::Popup::menu(&pill).show(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_width(size::FILE_MENU_W);
            if widgets::menu_row(ui, "Fit it all", "F").clicked() {
                page.look = Look::default();
                ui.close();
            }
            widgets::menu_line(ui);
            for step in [0.5, 1.0, 2.0] {
                if widgets::menu_row(ui, &zoom_words(step), "").clicked() {
                    page.look.zoom = step * full / whole.max(1.0);
                    ui.close();
                }
            }
        });
        let behind = match self.screen_view.level {
            true => format!("Behind it: {level}"),
            false => "Behind it: Nothing".to_string(),
        };
        let spot = pill_at(ui, spot.right() + size::GAP, at.y, &behind);
        let pill = widgets::pill(ui, spot, &behind, true, false, "screen behind pill")
            .on_hover_text("What the screen is shown over");
        // Values being tried are said, so they're not taken for the game's.
        let trying = match page.trying.count() {
            0 => None,
            1 => Some("Trying a value".to_string()),
            n => Some(format!("Trying {n} values")),
        };
        if let Some(words) = trying {
            let left = spot.right() + size::GAP;
            let wide = widgets::pill_width(ui, &words, false);
            let spot = Rect::from_min_size(egui::pos2(left, at.y), egui::vec2(wide, size::PILL_H));
            let stop = widgets::pill(ui, spot, &words, false, true, "screen trying pill")
                .on_hover_text("Click to show what the game last showed again");
            if stop.clicked() {
                page.trying = Trying::default();
            }
        }
        egui::Popup::menu(&pill).show(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_width(size::FILE_MENU_W);
            for (name, on) in [(level.as_str(), true), ("Nothing", false)] {
                let mark = if self.screen_view.level == on {
                    "✓"
                } else {
                    ""
                };
                if widgets::menu_row(ui, name, mark).clicked() {
                    self.screen_view.level = on;
                    ui.close();
                }
            }
        });
    }
}

/// The sizes to try, on the ribbon: how big a player has words, and whole
/// screens, as far as the open one's `limits` go.
fn sizes_button(row: &mut Ui, sizes: &mut Sizes, limits: &ForPlayer) {
    let now = limits.given(*sizes);
    let said = format!("Text {}", zoom_words(now.text));
    let button = fields::dropdown_box(row, "Sizes to try", &said, SIZES_W)
        .on_hover_text("Try the sizes a player can choose: only on this page");
    let list = button.id.with("list");
    egui::Popup::menu(&button).id(list).show(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.set_width(size::FILE_MENU_W);
        widgets::menu_heading(ui, "Words");
        size_rows(ui, &mut sizes.text, now.text, limits.text);
        widgets::menu_line(ui);
        widgets::menu_heading(ui, "The whole screen");
        size_rows(ui, &mut sizes.screen, now.screen, limits.screen);
    });
}

/// A row for each size to try: the least, as made, half way to the most if
/// that's far, and the most.
fn size_rows(ui: &mut Ui, size: &mut f32, now: f32, [least, most]: [f32; 2]) {
    let half = (50.0 + most * 50.0).round() / 100.0;
    let half = if most >= 1.4 { half } else { 1.0 };
    let mut steps = vec![least, 1.0, half, most];
    steps.dedup();
    for step in steps {
        let mark = if step == now { "✓" } else { "" };
        if widgets::menu_row(ui, &zoom_words(step), mark).clicked() {
            *size = step;
            ui.close();
        }
    }
}

/// Outlines the safe area `safe`, dashed.
pub(super) fn draw_safe_area(painter: &egui::Painter, safe: Rect) {
    let corners = [
        safe.left_top(),
        safe.right_top(),
        safe.right_bottom(),
        safe.left_bottom(),
        safe.left_top(),
    ];
    let stroke = egui::Stroke::new(size::LINE, colour::TEXT_EMPHASIS.gamma_multiply(0.7));
    painter.extend(egui::Shape::dashed_line(
        &corners,
        stroke,
        size::DASH,
        size::DASH,
    ));
}
