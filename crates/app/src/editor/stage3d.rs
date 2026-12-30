//! The stage: something on its own, looked round by dragging and gone nearer to
//! with the wheel, in the light of day, of evening or indoors. A material's page
//! has it, and whatever else shows one thing in 3D.

use super::view3d::{Drawn3, shares};
use crate::ui::theme::{colour, size};
use crate::ui::widgets;
use eframe::egui::{self, Color32, Pos2, Rect, Sense, pos2};
use eframe::{egui_wgpu, wgpu};
use game::in3d::{Is3, V3};
use render::Target;
use render::eye::{Eye, Width};
use render::solid::{Behind, Day, Rows, Scene, Solid, Stands};

/// How far a drag of one point turns it, in degrees.
const TURNS: f32 = 0.35;
/// How far down and up it's looked at from, in degrees.
const LEAN: [f32; 2] = [-85.0, 15.0];
/// Where it's seen from at first, round and up, in degrees: from the front, a
/// little to the side.
const TURNED: [f32; 2] = [205.0, -14.0];
/// How much of what's seen it sees, in degrees.
const ANGLE: f32 = 30.0;
/// How wide the floor is, in what fits the picture.
const FLOOR: f32 = 2.4;

/// The light something's looked at in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Light {
    #[default]
    Day,
    Evening,
    Indoors,
}

impl Light {
    const ALL: [(Light, &'static str); 3] = [
        (Light::Day, "Day"),
        (Light::Evening, "Evening"),
        (Light::Indoors, "Indoors"),
    ];

    fn day(self) -> Day {
        let plain = Day {
            fog: None,
            ..Day::default()
        };
        match self {
            Self::Day => Day {
                to_sun: [0.55, 0.65, 0.5],
                ..plain
            },
            Self::Evening => Day {
                to_sun: [-0.75, 0.3, 0.55],
                sun: [1.0, 0.62, 0.36],
                sun_bright: 1.6,
                top: [0.3, 0.29, 0.44],
                foot: [0.9, 0.62, 0.45],
                ground: [0.3, 0.24, 0.24],
                ..plain
            },
            Self::Indoors => Day {
                to_sun: [-0.35, 0.8, 0.5],
                sun: [1.0, 0.86, 0.7],
                sun_bright: 0.9,
                top: [0.3, 0.29, 0.29],
                foot: [0.42, 0.39, 0.36],
                ground: [0.25, 0.22, 0.2],
                ..plain
            },
        }
    }
}

/// A picture drawn off screen, and what the window knows it by.
struct Shown {
    target: Target,
    texture: egui::TextureId,
}

/// What's on it, to be drawn.
#[derive(Default)]
pub(super) struct Set {
    /// Each thing, but for the floor.
    pub(super) things: Vec<Solid>,
    /// The middle of them all, and how far from it the farthest is.
    pub(super) middle: V3,
    pub(super) reach: f32,
    /// How high its floor is.
    pub(super) floor: f32,
    /// Where what bends has its hooks.
    pub(super) hooks: Vec<Rows>,
    /// Seen as plain clay, whatever it wears.
    pub(super) clay: bool,
    /// The mouse is dragging something on it: it isn't turned.
    pub(super) held: bool,
}

/// The stage as it's looked at.
pub(super) struct Stage {
    /// How far round and up it's looked at from, in degrees.
    turned: [f32; 2],
    /// How near: 1 for all of it in the picture.
    near: f32,
    light: Light,
    shown: Option<Shown>,
    last: Option<(Scene, Vec<Solid>, Vec<Rows>)>,
}

impl Default for Stage {
    fn default() -> Self {
        Self {
            turned: TURNED,
            near: 1.0,
            light: Light::Day,
            shown: None,
            last: None,
        }
    }
}

impl Stage {
    /// Has all of what's on it seen from its front.
    pub(super) fn see_front(&mut self) {
        (self.turned, self.near) = (TURNED, 1.0);
    }

    /// Where it's seen from, to see `set`.
    fn eye(&self, set: &Set) -> Eye {
        let half = (ANGLE * 0.5).to_radians();
        let far = set.reach.max(0.01) / half.sin() * self.near;
        let [round, up] = self.turned;
        let eye = Eye::looking([0.0; 3], round, up, Width::Angle(ANGLE));
        let at = [0, 1, 2].map(|n| set.middle[n] - eye.ways[2][n] * far);
        Eye { at, ..eye }
    }

    /// Draws `set` over `area`, turned and gone nearer to as the mouse says.
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        area: Rect,
        gpu: &egui_wgpu::RenderState,
        drawn: &mut Drawn3,
        set: &Set,
    ) -> egui::Response {
        let response = ui.interact(area, ui.id().with("stage"), Sense::click_and_drag());
        if set.held {
            // What's dragged says how the mouse looks.
        } else if response.dragged() {
            let by = response.drag_delta();
            self.turned[0] = (self.turned[0] + by.x * TURNS).rem_euclid(360.0);
            self.turned[1] = (self.turned[1] - by.y * TURNS).clamp(LEAN[0], LEAN[1]);
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if response.hovered() {
            let by = ui.input(|i| i.smooth_scroll_delta().y);
            self.near = (self.near * (-by * 0.002).exp()).clamp(0.25, 4.0);
        }
        if response.double_clicked() {
            *self = Self {
                light: self.light,
                shown: self.shown.take(),
                ..Self::default()
            };
        }
        let per_point = ui.ctx().pixels_per_point();
        let size = [area.width(), area.height()].map(|v| ((v * per_point).round() as u32).max(1));
        let made = self.keep_picture(gpu, size);
        let mut things = set.things.clone();
        let wide = set.reach * FLOOR * 2.0;
        if let Some(mesh) = drawn.shape_of(Is3::Cylinder) {
            let thin = set.reach * 0.02;
            things.push(Solid {
                mesh,
                wears: None,
                stands: Stands {
                    ways: [[wide, 0.0, 0.0], [0.0, thin, 0.0], [0.0, 0.0, wide]],
                    at: [set.middle[0], set.floor - thin, set.middle[2]],
                },
                tint: [0.3, 0.31, 0.33],
                hooks: None,
                shades: false,
                picked: false,
                stays_out: false,
            });
        }
        let dark = shares(colour::VIEW_FOOT);
        let scene = Scene {
            eye: self.eye(set),
            day: self.light.day(),
            behind: Some(Behind {
                top: dark,
                foot: dark,
                under: dark,
            }),
            grid: None,
            outline: (shares(colour::ACCENT), 1.5 * per_point),
            plain: set.clay,
            dry: [None; render::solid::MOST_DRY],
            time: 0.0,
            under: None,
        };
        let Some(shown) = &self.shown else {
            return response;
        };
        let now = (scene, things, set.hooks.clone());
        if made || drawn.changed || self.last.as_ref() != Some(&now) {
            let (scene, things, hooks) = &now;
            drawn.draw_apart(gpu, &shown.target, scene, things, hooks);
            self.last = Some(now);
        }
        ui.painter().image(
            shown.texture,
            area,
            Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        response
    }

    /// How `set` is seen in `area` now, to draw over it and to ask what's under
    /// the mouse.
    pub(super) fn sight(&self, set: &Set, area: Rect) -> Sight {
        Sight {
            eye: self.eye(set),
            area,
        }
    }

    /// Has a picture `size` pixels to draw into: whether it's a new one.
    fn keep_picture(&mut self, gpu: &egui_wgpu::RenderState, size: [u32; 2]) -> bool {
        if self.shown.as_ref().is_some_and(|s| s.target.size() == size) {
            return false;
        }
        let target = Target::new(&gpu.device, size);
        let mut renderer = gpu.renderer.write();
        let smooth = wgpu::FilterMode::Linear;
        let texture = match self.shown.take() {
            Some(old) => {
                renderer.update_egui_texture_from_wgpu_texture(
                    &gpu.device,
                    target.view(),
                    smooth,
                    old.texture,
                );
                old.texture
            }
            None => renderer.register_native_texture(&gpu.device, target.view(), smooth),
        };
        self.shown = Some(Shown { target, texture });
        true
    }

    /// The light to choose, at the right end of `area`'s top.
    pub(super) fn light_pills(&mut self, ui: &mut egui::Ui, area: Rect) {
        let row = Rect::from_min_size(
            area.min + egui::vec2(0.0, size::GAP),
            egui::vec2(area.width() - size::GAP, size::FIELD_H),
        );
        let mut at = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(row)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        widgets::segmented(&mut at, "Light", &mut self.light, &Light::ALL);
    }
}

/// How what's on the stage is seen.
pub(super) struct Sight {
    eye: Eye,
    area: Rect,
}

impl Sight {
    fn size(&self) -> [u32; 2] {
        [self.area.width(), self.area.height()].map(|v| (v.round() as u32).max(1))
    }

    /// Where `point` is in the window: none for one behind.
    pub(super) fn spot(&self, point: V3) -> Option<Pos2> {
        let ([x, y], _) = self.eye.to_pixel(point, self.size())?;
        Some(self.area.min + egui::vec2(x, y))
    }

    /// The line going in under `at`: where it starts, and its way.
    pub(super) fn line(&self, at: Pos2) -> (V3, V3) {
        let by = at - self.area.min;
        self.eye.line([by.x, by.y], self.size())
    }

    /// Where `point` goes, dragged to `to` in the window: as far from the eye as it
    /// was.
    pub(super) fn dragged(&self, point: V3, to: Pos2) -> V3 {
        let (from, way) = self.line(to);
        let ahead = self.eye.ways[2];
        let by = [0, 1, 2].map(|n| point[n] - from[n]);
        let far = render::eye::dot(by, ahead) / render::eye::dot(way, ahead).max(1.0e-6);
        [0, 1, 2].map(|n| from[n] + way[n] * far)
    }

    /// Whether the side of `three` that's outside faces the eye.
    pub(super) fn faces(&self, [a, b, c]: [V3; 3]) -> bool {
        let less = |a: V3, b: V3| [0, 1, 2].map(|n| a[n] - b[n]);
        let out = render::eye::cross(less(b, a), less(c, a));
        render::eye::dot(out, less(self.eye.at, a)) > 0.0
    }
}

/// Draws a ball that wears `skin` over all of `target`, in the light of day.
pub(super) fn draw_ball(
    gpu: &egui_wgpu::RenderState,
    drawn: &mut Drawn3,
    target: &Target,
    skin: render::solid::SkinId,
) {
    let Some(mesh) = drawn.shape_of(Is3::Ball) else {
        return;
    };
    let ball = Solid {
        mesh,
        wears: Some(skin),
        stands: Stands {
            ways: [[2.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, 0.0, 2.0]],
            at: [0.0; 3],
        },
        tint: [1.0; 3],
        hooks: None,
        shades: false,
        picked: false,
        stays_out: false,
    };
    let set = Set {
        middle: [0.0, 1.0, 0.0],
        reach: 1.12,
        ..Set::default()
    };
    let behind = shares(colour::HOVER);
    let scene = Scene {
        eye: Stage::default().eye(&set),
        day: Light::Day.day(),
        behind: Some(Behind {
            top: behind,
            foot: behind,
            under: behind,
        }),
        grid: None,
        outline: ([0.0; 3], 0.0),
        plain: false,
        dry: [None; render::solid::MOST_DRY],
        time: 0.0,
        under: None,
    };
    drawn.draw_apart(gpu, target, &scene, &[ball], &[]);
}
