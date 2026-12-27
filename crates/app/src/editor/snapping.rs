//! The view's grid and snapping: the grid drawn faintly over the level (faint lines each cell, stronger ones every few, the origin's
//! axes), its settings in the ribbon's Grid part, and Snap in the view's
//! tool bar, after the transform tools: what's moved by dragging lands on
//! whole pixels, on the grid, or anywhere, and an axis locked keeps its
//! place. Kept in the project file (`crate::project::ViewGrid`).

use super::Editor;
use super::handles3d::Steps3;
use crate::project::{Grid3, SnapTo, ViewGrid};
use crate::ui::fields::{self, Number};
use crate::ui::ribbon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Stroke};
use render::Scaling;

/// Where a moved thing lands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Snap {
    /// Anywhere.
    Off,
    /// On whole game pixels.
    #[default]
    Pixels,
    /// On the grid.
    Grid,
}

impl Snap {
    /// Every choice, in the Snap menu's order.
    pub(crate) const ALL: [Self; 3] = [Self::Off, Self::Pixels, Self::Grid];

    /// Its name, after "Snap:".
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Pixels => "Whole pixels",
            Self::Grid => "Grid",
        }
    }
}

/// The least and most a grid's cell may be, in game pixels.
pub(crate) const GRID_RANGE: (f64, f64) = (1.0, 512.0);

/// The least and most a grid's cell may be in a 3D game, in units.
const CELL_3D: (f64, f64) = (0.05, 100.0);

/// How far apart the places and the turns offered in a 3D game are.
const STEPS_3D: [f32; 6] = [0.0, 0.05, 0.1, 0.25, 0.5, 1.0];
const TURNS_3D: [f32; 5] = [0.0, 5.0, 15.0, 45.0, 90.0];

/// The most cells between stronger lines.
pub(crate) const STRONG_MOST: f64 = 64.0;

/// The grid and how moves snap.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Snapping {
    pub(crate) snap: Snap,
    /// A grid cell's side, in game pixels.
    pub(crate) grid: u32,
    /// A stronger line every this many cells; 0 or 1 for none.
    pub(crate) strong_every: u32,
    /// Whether the grid is drawn.
    pub(crate) show_grid: bool,
    /// Whether moving along X and along Y is locked (not kept in the
    /// project: a moment's help).
    pub(crate) lock: [bool; 2],
    /// The grid and the steps in a 3D game.
    pub(crate) in_3d: Grid3,
}

impl Default for Snapping {
    /// As a new project has it: shown, 16 pixels, stronger every 4,
    /// moves landing on whole pixels.
    fn default() -> Self {
        Self::from_kept(&ViewGrid::default())
    }
}

impl Snapping {
    /// The grid kept in a project file, nothing locked.
    pub(crate) fn from_kept(kept: &ViewGrid) -> Self {
        Self {
            snap: match kept.snap {
                SnapTo::Off => Snap::Off,
                SnapTo::Pixels => Snap::Pixels,
                SnapTo::Grid => Snap::Grid,
            },
            grid: kept.cell.clamp(GRID_RANGE.0 as u32, GRID_RANGE.1 as u32),
            strong_every: kept.strong_every.min(STRONG_MOST as u32),
            show_grid: !kept.hidden,
            lock: [false, false],
            in_3d: Grid3 {
                cell: kept.in_3d.cell.clamp(CELL_3D.0 as f32, CELL_3D.1 as f32),
                step: kept.in_3d.step.clamp(0.0, 1000.0),
                turns: kept.in_3d.turns.clamp(0.0, 180.0),
            },
        }
    }

    /// The grid as a project file keeps it.
    pub(crate) fn kept(&self) -> ViewGrid {
        ViewGrid {
            cell: self.grid,
            strong_every: self.strong_every,
            hidden: !self.show_grid,
            snap: match self.snap {
                Snap::Off => SnapTo::Off,
                Snap::Pixels => SnapTo::Pixels,
                Snap::Grid => SnapTo::Grid,
            },
            in_3d: self.in_3d,
        }
    }

    /// The steps moved and turned things land on in a 3D game.
    pub(super) fn steps3(&self) -> Steps3 {
        Steps3 {
            step: self.in_3d.step,
            turns: self.in_3d.turns,
        }
    }

    /// Those steps in words, as the tool bar and the status bar say them.
    pub(super) fn words3(&self) -> String {
        if self.in_3d.step > 0.0 {
            format!("Snap: {} m", self.in_3d.step)
        } else {
            "Snap: Off".to_string()
        }
    }

    /// The step a moved thing lands on, in world units, at `per_unit`
    /// game pixels a unit: none while snapping is off.
    pub(crate) fn step(&self, per_unit: f32) -> Option<f32> {
        let per_unit = per_unit.max(f32::EPSILON);
        match self.snap {
            Snap::Off => None,
            Snap::Pixels => Some(1.0 / per_unit),
            Snap::Grid => Some(self.grid.max(1) as f32 / per_unit),
        }
    }

    /// `by`, a move, with each locked axis kept still.
    pub(crate) fn locked(&self, mut by: [f32; 2]) -> [f32; 2] {
        for (axis, locked) in self.lock.iter().enumerate() {
            if *locked {
                by[axis] = 0.0;
            }
        }
        by
    }
}

/// How a grid line at cell `n` is drawn: the origin's axis, a stronger
/// line every `strong_every` cells, or a faint one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GridLine {
    Axis,
    Strong,
    Faint,
}

/// The kind of the grid line `n` cells from the origin.
pub(crate) fn grid_line(n: i64, strong_every: u32) -> GridLine {
    if n == 0 {
        GridLine::Axis
    } else if strong_every > 1 && n.rem_euclid(i64::from(strong_every)) == 0 {
        GridLine::Strong
    } else {
        GridLine::Faint
    }
}

impl Editor {
    /// The ribbon's Grid part, after Create: show the grid, its cell, how
    /// often a stronger line comes, and whether the game's pixels are
    /// drawn sharp.
    pub(super) fn grid_ribbon(&mut self, row: &mut egui::Ui) {
        ribbon::divider(row);
        ribbon::part_name(row, "Grid");
        ribbon::check_row(row, "Show", &mut self.snapping.show_grid)
            .on_hover_text("Show the grid over the level, faintly (kept in the project)");
        if self.in_3d() {
            let number = Number {
                range: CELL_3D.0..=CELL_3D.1,
                ..Number::default()
            }
            .unit(" m");
            let cell = &mut self.snapping.in_3d.cell;
            fields::number_box(row, "Grid cell", cell, &number, size::GRID_BOX_W)
                .on_hover_text("How wide a grid cell is");
            return;
        }
        let number = Number::whole(GRID_RANGE.0, GRID_RANGE.1).unit(" px");
        fields::number_box(
            row,
            "Grid cell",
            &mut self.snapping.grid,
            &number,
            size::GRID_BOX_W,
        )
        .on_hover_text("A grid cell's side, in game pixels: what Snap: Grid lands on");
        widgets::label(row, "every", text::ribbon_label(), colour::TEXT_META);
        let every = Number::whole(0.0, STRONG_MOST);
        fields::number_box(
            row,
            "Stronger line every",
            &mut self.snapping.strong_every,
            &every,
            size::GRID_BOX_W * 0.7,
        )
        .on_hover_text("A stronger line every this many cells (0 for none)");
        let mut sharp = self.pixels.scaling == Scaling::PixelPerfect;
        if ribbon::check_row(row, "Pixel perfect", &mut sharp)
            .on_hover_text("Draw the game's pixels sharp, each a whole number of screen pixels")
            .changed()
        {
            self.pixels.scaling = if sharp {
                Scaling::PixelPerfect
            } else {
                Scaling::Smooth
            };
        }
    }

    /// Snap's menu in a 3D game: how far apart the places and the turns things
    /// land on are.
    fn snap_menu3(&mut self, button: &egui::Response) {
        let kept = &mut self.snapping.in_3d;
        egui::Popup::menu(button)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.set_width(size::FILE_MENU_W);
                for (heading, offered, unit, chosen) in [
                    ("Moved things land", &STEPS_3D[..], " m", &mut kept.step),
                    ("Turned things land", &TURNS_3D[..], "°", &mut kept.turns),
                ] {
                    widgets::menu_heading(ui, heading);
                    for step in offered {
                        let words = if *step == 0.0 {
                            "Anywhere".to_string()
                        } else {
                            format!("Every {step}{unit}")
                        };
                        let mark = if step == chosen { "✓" } else { "" };
                        if widgets::menu_row(ui, &words, mark).clicked() {
                            *chosen = *step;
                        }
                    }
                }
                widgets::menu_line(ui);
                widgets::sentence(ui, "Hold Ctrl while dragging to land anywhere.");
            });
    }

    /// Snap's menu, from its button on the view's tool bar: where moved
    /// things land, and locking an axis.
    pub(super) fn snap_menu(&mut self, button: &egui::Response) {
        if self.in_3d() {
            self.snap_menu3(button);
            return;
        }
        egui::Popup::menu(button)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.set_width(size::FILE_MENU_W);
                widgets::label(ui, "Moved things land", text::small(), colour::TEXT_META);
                for snap in Snap::ALL {
                    let mark = if snap == self.snapping.snap {
                        "✓"
                    } else {
                        ""
                    };
                    if widgets::menu_row(ui, snap.name(), mark).clicked() {
                        self.snapping.snap = snap;
                        ui.close();
                    }
                }
                widgets::menu_line(ui);
                for (axis, words) in [
                    (0, "Lock X: move only up and down"),
                    (1, "Lock Y: move only across"),
                ] {
                    let mark = if self.snapping.lock[axis] { "✓" } else { "" };
                    if widgets::menu_row(ui, words, mark).clicked() {
                        self.snapping.lock[axis] = !self.snapping.lock[axis];
                    }
                }
            });
    }

    /// Keeps the grid in the project's file when it changes.
    pub(super) fn keep_grid(&mut self) {
        let now = self.snapping.kept();
        let Some(project) = &mut self.project else {
            return;
        };
        if project.file.grid == now {
            return;
        }
        project.file.grid = now;
        if let Err(why) = project.save() {
            self.message = Some(format!("Couldn't keep the grid's settings: {why}"));
        }
    }

    /// The grid behind the level, in the view's picture, while it's shown:
    /// a faint line each cell (when they're far enough apart to see
    /// between), a stronger one every few cells, and the origin's axes in
    /// their colours.
    pub(super) fn draw_grid(&self, ui: &egui::Ui, view: &super::viewport::View) {
        // A picked tile map shows its own cells in the grid's place.
        if let Some((seen, cell)) = self.tile_grid() {
            if !self.tile_grid_hidden {
                draw_tile_grid(ui, view, &seen, cell);
            }
            return;
        }
        if !self.snapping.show_grid {
            return;
        }
        let cell = self.snapping.grid.max(1) as f32 / self.pixels.per_unit.max(f32::EPSILON);
        let picture = view.picture;
        let [left, top] = view.world_at(picture.left_top());
        let [right, bottom] = view.world_at(picture.right_bottom());
        let apart = (view.screen_of([cell, 0.0]).x - view.screen_of([0.0, 0.0]).x).abs();
        let strong = self.snapping.strong_every;
        // Too close to see between: only the stronger lines, if they're far
        // enough apart, and the axes.
        let faint_shown = apart >= size::GRID_LEAST_APART;
        let strong_shown = strong > 1 && apart * strong as f32 >= size::GRID_LEAST_APART;
        let step = if faint_shown {
            1
        } else if strong_shown {
            i64::from(strong)
        } else {
            0
        };
        let painter = ui.painter().with_clip_rect(picture);
        let ink = |kind: GridLine, axis: usize| match kind {
            GridLine::Axis => {
                let c = if axis == 0 {
                    colour::AXIS_Y
                } else {
                    colour::AXIS_X
                };
                Stroke::new(size::LINE, c.gamma_multiply(0.45))
            }
            GridLine::Strong => Stroke::new(size::LINE, colour::GRID_STRONG),
            GridLine::Faint => Stroke::new(size::LINE, colour::GRID),
        };
        let (x0, x1) = (left.min(right), left.max(right));
        let (y0, y1) = (top.min(bottom), top.max(bottom));
        if step > 0 {
            let span = cell * step as f32;
            let mut n = (x0 / span).floor() as i64 * step;
            while (n as f32) * cell <= x1 {
                let kind = grid_line(n, strong);
                if kind != GridLine::Axis {
                    let at = view.screen_of([n as f32 * cell, 0.0]).x;
                    painter.vline(at, picture.y_range(), ink(kind, 0));
                }
                n += step;
            }
            let mut n = (y0 / span).floor() as i64 * step;
            while (n as f32) * cell <= y1 {
                let kind = grid_line(n, strong);
                if kind != GridLine::Axis {
                    let at = view.screen_of([0.0, n as f32 * cell]).y;
                    painter.hline(picture.x_range(), at, ink(kind, 1));
                }
                n += step;
            }
        }
        // The axes, over the lines: the up one green, the across one red.
        let origin = view.screen_of([0.0, 0.0]);
        if picture.x_range().contains(origin.x) {
            painter.vline(origin.x, picture.y_range(), ink(GridLine::Axis, 0));
        }
        if picture.y_range().contains(origin.y) {
            painter.hline(picture.x_range(), origin.y, ink(GridLine::Axis, 1));
        }
    }
}

/// The most lines a tile map's grid draws each way: past it, the cells are
/// too small to see apart and the grid isn't drawn.
const MOST_TILE_LINES: i32 = 1_000;

/// A tile map's cells drawn across the whole view, however the map stands:
/// `seen` is where it stands, `cell` a cell's size in units.
fn draw_tile_grid(
    ui: &egui::Ui,
    view: &super::viewport::View,
    seen: &game::world::Transform,
    cell: [f32; 2],
) {
    let picture = view.picture;
    let apart = view.screen_of(
        seen.then(&game::world::Transform::at([cell[0], 0.0]))
            .position,
    ) - view.screen_of(seen.position);
    if apart.length() < size::GRID_LEAST_APART {
        return;
    }
    let corners = [
        picture.left_top(),
        picture.right_top(),
        picture.left_bottom(),
        picture.right_bottom(),
    ]
    .map(|p| game::tiles::cell_at(seen, cell, view.world_at(p)));
    let x0 = corners.iter().map(|c| c.0).min().unwrap_or(0);
    let x1 = corners.iter().map(|c| c.0).max().unwrap_or(0) + 1;
    let y0 = corners.iter().map(|c| c.1).min().unwrap_or(0);
    let y1 = corners.iter().map(|c| c.1).max().unwrap_or(0) + 1;
    if x1 - x0 > MOST_TILE_LINES || y1 - y0 > MOST_TILE_LINES {
        return;
    }
    let painter = ui.painter().with_clip_rect(picture);
    let stroke = Stroke::new(size::LINE, colour::GRID_STRONG);
    let at = |x: i32, y: i32| {
        view.screen_of(
            seen.then(&game::world::Transform::at([
                x as f32 * cell[0],
                y as f32 * cell[1],
            ]))
            .position,
        )
    };
    for x in x0..=x1 {
        painter.line_segment([at(x, y0), at(x, y1)], stroke);
    }
    for y in y0..=y1 {
        painter.line_segment([at(x0, y), at(x1, y)], stroke);
    }
}

#[cfg(test)]
#[path = "snapping_tests.rs"]
mod tests;
