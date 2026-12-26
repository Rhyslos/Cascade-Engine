//! Camera areas in the editor (Alpha 1): the Camera area card in
//! Properties, with the active camera's card under it, and the areas in
//! the view. Every area is an orange box, dashed, its name inside its top
//! left corner; the picked one solid, with a square handle in the middle
//! of each edge whose drag moves that edge, the opposite one staying (one
//! undo step). A click on an area's edge picks it.

use super::Editor;
use super::collider_shaping::{Edge, box_handles, edge_moved};
use super::properties::Pending;
use super::selection::Quad;
use super::viewport::View;
use crate::ui::fields::{self, Axis, Number};
use crate::ui::theme::colour;
use crate::ui::widgets;
use eframe::egui;
use game::cameras::{CameraArea, LONGEST_SLIDE};
use game::colliders::BIGGEST;
use game::world::{EntityId, World};

/// How near the pointer must be to a handle or an edge, in screen points.
pub(super) const REACH: f32 = 6.0;

/// A box's size and offset.
type SizeAndOffset = ([f32; 2], [f32; 2]);

/// What shaping a camera area remembers between frames: the edge being
/// dragged, with the area's size and offset as the drag began.
#[derive(Debug, Default)]
pub(super) struct AreaShaping {
    drag: Option<(EntityId, Edge, SizeAndOffset)>,
}

impl AreaShaping {
    /// Lets go of a drag going on: an undo or redo in the middle of one
    /// isn't written over as it goes on.
    pub(super) fn let_go(&mut self) {
        self.drag = None;
    }
}

/// The Camera area card of the entity `id`, if it has one (or one is
/// `add`ed, asked by + Component): its Size and Offset, and how the camera
/// Moves in (sliding over some seconds, or cutting); its ⋯ menu removes
/// it. Under it, the active camera's card, its Follows and whether it
/// stays inside its areas. Gives back an undo step's name when a change is
/// to be kept.
pub(super) fn camera_area_card(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
    add: bool,
) -> Option<String> {
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let before = entity.camera_area;
    let mut area = before;
    let mut holding = false;
    let whose = |what: &str| format!("Change {name}'s {what}");
    match &mut area {
        Some(shown) => {
            let remove_asked = std::cell::Cell::new(false);
            fields::card_folding(
                ui,
                "Camera area",
                |ui| {
                    if widgets::menu_row(ui, "Remove the camera area", "").clicked() {
                        remove_asked.set(true);
                        ui.close();
                    }
                },
                |ui| {
                    for (label, names, values, axes, low, what) in [
                        (
                            "Size",
                            ["Camera area width", "Camera area height"],
                            &mut shown.size,
                            [Axis::W, Axis::H],
                            0.0,
                            "camera area's size",
                        ),
                        (
                            "Offset",
                            ["Camera area offset across", "Camera area offset up"],
                            &mut shown.offset,
                            [Axis::X, Axis::Y],
                            -BIGGEST,
                            "camera area's offset",
                        ),
                    ] {
                        fields::row(ui, label, |ui| {
                            let width = fields::share_of(ui, 2);
                            for n in 0..2 {
                                let number = Number {
                                    range: f64::from(low)..=f64::from(BIGGEST),
                                    ..Number::default()
                                }
                                .on(axes[n]);
                                let r = fields::number_box(
                                    ui,
                                    names[n],
                                    &mut values[n],
                                    &number,
                                    width,
                                );
                                holding |= pending.note(&r, || whose(what));
                            }
                        });
                    }
                    fields::row(ui, "Moving in", |ui| {
                        let names = ["Slides", "Cuts"];
                        let now = usize::from(shown.slide <= 0.0);
                        let mut chosen = now;
                        let width = fields::share_of(ui, 2);
                        if fields::dropdown(
                            ui,
                            "How the camera moves in",
                            &mut chosen,
                            &names,
                            width,
                        ) && chosen != now
                        {
                            shown.slide = if chosen == 1 {
                                0.0
                            } else {
                                CameraArea::default().slide
                            };
                            pending.step = Some(whose("camera area's moving in"));
                        }
                        if shown.slide > 0.0 {
                            let number = Number {
                                range: 0.01..=f64::from(LONGEST_SLIDE),
                                decimals: 2,
                                speed: 0.01,
                                ..Number::default()
                            }
                            .unit(" s");
                            let r = fields::number_box(
                                ui,
                                "Slides over",
                                &mut shown.slide,
                                &number,
                                width,
                            );
                            holding |= pending.note(&r, || whose("camera area's slide"));
                        }
                    });
                    widgets::sentence(
                        ui,
                        "A camera that stays inside its areas keeps to the one what it follows is in, sliding or cutting to the next as it crosses. Smaller than the camera's view one way? The camera is centred on it that way. Game code hears CameraAreaChanged.",
                    );
                },
            );
            if remove_asked.get() {
                area = None;
                pending.step = Some(format!("Remove {name}'s camera area"));
            }
        }
        None => {
            if add {
                area = Some(CameraArea::default());
                pending.step = Some(format!("Make {name} a camera area"));
            }
        }
    }
    if area != before {
        world.get_mut(id)?.camera_area = area;
    }
    let kept = pending.take();
    // The active camera, under it: what it follows, and whether it stays
    // inside its areas.
    let mut camera_step = None;
    if area.is_some()
        && let Some(camera) = world.active_camera()
        && camera != id
    {
        // A camera from a copy's file is the file's: shown, not changed here.
        let from_file = world.get(camera).is_some_and(|e| e.in_copy);
        camera_step = ui
            .add_enabled_ui(!from_file, |ui| camera_under(ui, world, pending, camera))
            .inner;
    }
    kept.or(camera_step)
}

/// The active camera's short card under a camera area's: what it Follows
/// and whether it Stays inside its areas.
fn camera_under(
    ui: &mut egui::Ui,
    world: &mut World,
    pending: &mut Pending,
    id: EntityId,
) -> Option<String> {
    let entity = world.get(id)?;
    let name = entity.name.clone();
    let before = *entity.camera.as_deref()?;
    let mut camera = before;
    fields::card_with_note(ui, "Camera", &format!("on “{name}”"), |ui| {
        if super::entity_picker::pick_from_world(
            ui,
            "Follows",
            &mut camera.follows,
            world,
            |o, _| o != id,
        ) {
            pending.step = Some(format!("Change {name}'s camera's target"));
        }
        let r = fields::checkbox_row(ui, "Stays inside its camera areas", &mut camera.areas);
        pending.note(&r, || format!("Change {name}'s camera areas"));
    });
    if camera != before {
        world.get_mut(id)?.camera = Some(Box::new(camera));
    }
    pending.take()
}

impl Editor {
    /// The camera area that can be shaped: the one entity picked, while
    /// stopped, if it has one and isn't part of a copy's file.
    fn area_to_shape(&self) -> Option<EntityId> {
        if self.running() {
            return None;
        }
        let [id] = self.selection.ids() else {
            return None;
        };
        let entity = self.world.get(*id)?;
        (entity.camera_area.is_some() && !entity.in_copy).then_some(*id)
    }

    /// Takes the view's presses and drags on camera areas: the picked
    /// one's edge handles, or a click on an area's edge picking it.
    /// Whether it took them, so they don't pick or move things too.
    pub(super) fn camera_area_in_view(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &View,
        shapes: &[(EntityId, Quad)],
    ) -> bool {
        if self.running() {
            return false;
        }
        let step = self.snapping.step(self.pixels.per_unit);
        let snap = |at: [f32; 2]| match step {
            Some(s) if s > 0.0 => [(at[0] / s).round() * s, (at[1] / s).round() * s],
            _ => at,
        };
        if let Some((id, edge, before)) = self.area_shaping.drag {
            let placed = self.world.world_transform(id);
            if response.dragged_by(egui::PointerButton::Primary)
                && let Some(now) = ui.input(|i| i.pointer.latest_pos())
                && let Some(placed) = placed
            {
                let (size, offset) =
                    edge_moved(&placed, 0.0, before, edge, snap(view.world_at(now)));
                if let Some(area) = self.world.get_mut(id).and_then(|e| e.camera_area.as_mut()) {
                    area.size = size;
                    area.offset = offset;
                }
            }
            if response.drag_stopped_by(egui::PointerButton::Primary) {
                self.area_shaping.drag = None;
                let now = self
                    .world
                    .get(id)
                    .and_then(|e| e.camera_area)
                    .map(|a| (a.size, a.offset));
                if now != Some(before) {
                    let name = self
                        .world
                        .get(id)
                        .map(|e| e.name.clone())
                        .unwrap_or_default();
                    let step = format!("Resize {name}'s camera area");
                    self.commit(&step);
                    self.message = Some(step);
                }
            }
            return true;
        }
        let started = response.drag_started_by(egui::PointerButton::Primary);
        let at = if started {
            ui.input(|i| i.pointer.press_origin())
        } else if response.clicked_by(egui::PointerButton::Primary) {
            response.interact_pointer_pos()
        } else {
            None
        };
        let Some(at) = at.filter(|at| view.picture.contains(*at)) else {
            return false;
        };
        if let Some(id) = self.area_to_shape()
            && let (Some(placed), Some(area)) = (
                self.world.world_transform(id),
                self.world.get(id).and_then(|e| e.camera_area),
            )
        {
            if started && self.on_handle(view, shapes, at) {
                return false;
            }
            if let Some(edge) = box_handles(view, &placed, 0.0, area.size, area.offset)
                .into_iter()
                .find(|(_, spot)| spot.distance(at) <= REACH)
                .map(|(edge, _)| edge)
            {
                if started {
                    self.area_shaping.drag = Some((id, edge, (area.size, area.offset)));
                }
                return true;
            }
        }
        false
    }

    /// The camera area whose edge passes within reach of `at` on the
    /// screen, the last in the level's order if several do.
    pub(super) fn area_edge_at(&self, view: &View, at: egui::Pos2) -> Option<EntityId> {
        self.world
            .iter()
            .filter(|(id, e)| e.camera_area.is_some() && !self.selection.has(*id))
            .filter_map(|(id, _)| Some((id, self.world.camera_area_box(id)?)))
            .filter(|(_, b)| {
                let corners = corners_on_screen(view, *b);
                (0..4).any(|n| {
                    super::path_points::near_segment(corners[n], corners[(n + 1) % 4], at) <= REACH
                })
            })
            .map(|(id, _)| id)
            .last()
    }

    /// Every camera area over the level, while stopped: orange, dashed, its
    /// name inside its top left corner; the picked one solid over a faint
    /// fill, with its edges' handles.
    pub(super) fn camera_area_boxes(&self, ui: &egui::Ui, view: &View) {
        if self.running() && !self.debugging().paths_and_areas {
            return;
        }
        let painter = ui.painter().with_clip_rect(view.picture);
        let shaped = self.area_to_shape();
        for (id, entity) in self.world.iter() {
            let Some(area_box) = self.world.camera_area_box(id) else {
                continue;
            };
            let picked = self.selection.has(id);
            let corners = corners_on_screen(view, area_box);
            let rect = egui::Rect::from_points(&corners);
            if picked {
                painter.rect_filled(rect, 0.0, colour::CAMERA_AREA.gamma_multiply(0.08));
                painter.rect_stroke(
                    rect,
                    0.0,
                    egui::Stroke::new(1.5, colour::CAMERA_AREA),
                    egui::StrokeKind::Middle,
                );
            } else {
                let ring = [corners[0], corners[1], corners[2], corners[3], corners[0]];
                painter.extend(egui::Shape::dashed_line(
                    &ring,
                    egui::Stroke::new(1.0, colour::CAMERA_AREA),
                    5.0,
                    4.0,
                ));
            }
            painter.text(
                rect.left_top() + egui::vec2(8.0, 8.0),
                egui::Align2::LEFT_TOP,
                &entity.name,
                egui::FontId::proportional(11.0),
                colour::CAMERA_AREA,
            );
            if shaped == Some(id)
                && let (Some(placed), Some(area)) =
                    (self.world.world_transform(id), entity.camera_area)
            {
                for (_, at) in box_handles(view, &placed, 0.0, area.size, area.offset) {
                    let handle = egui::Rect::from_center_size(at, egui::vec2(7.0, 7.0));
                    painter.rect_filled(handle, 1.0, colour::CAMERA_AREA);
                }
            }
        }
    }
}

/// A box's four corners on the screen, going round.
fn corners_on_screen(view: &View, [[x0, y0], [x1, y1]]: [[f32; 2]; 2]) -> [egui::Pos2; 4] {
    [[x0, y0], [x1, y0], [x1, y1], [x0, y1]].map(|p| view.screen_of(p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::test_window::{Window, click, press, release};
    use eframe::egui::{Event, vec2};
    use game::cameras::Camera;
    use game::history::History;
    use game::world::Transform;

    #[test]
    fn a_camera_area_is_added_sized_cut_and_its_camera_set_to_stay_inside() {
        let mut world = World::default();
        let room = world.spawn("Room", Transform::default());
        let camera = world.spawn("Camera", Transform::default());
        world.get_mut(camera).unwrap().camera = Some(Box::new(Camera {
            active: true,
            ..Camera::default()
        }));
        let mut history = History::new(&world);
        let mut pending = Pending::default();
        let mut window = Window::new();
        let mut kept = Vec::new();
        let mut add = true;
        let mut draw = |ui: &mut egui::Ui| {
            pending.start_frame();
            if let Some(step) = camera_area_card(ui, &mut world, &mut pending, room, add) {
                history.commit(&world, &step);
                kept.push(step);
            }
            add = false;
        };
        window.frame(vec![], &mut draw);
        window.frame(vec![], &mut draw);
        // A drag across its width: one step, kept when let go.
        let width = window.find("Camera area width").center();
        window.frame(press(width), &mut draw);
        for n in 1..=10 {
            window.frame(
                vec![Event::PointerMoved(width + vec2(n as f32 * 4.0, 0.0))],
                &mut draw,
            );
        }
        window.frame(release(width + vec2(40.0, 0.0)), &mut draw);
        window.frame(vec![], &mut draw);
        // Its camera stays inside its areas, from here.
        let stays = window.find("Stays inside its camera areas").center();
        click(&mut window, stays, &mut draw);
        window.frame(vec![], &mut draw);
        assert_eq!(
            kept,
            [
                "Make Room a camera area",
                "Change Room's camera area's size",
                "Change Camera's camera areas"
            ]
        );
        assert!(world.get(room).unwrap().camera_area.unwrap().size[0] > 20.0);
        assert!(world.get(camera).unwrap().camera.as_deref().unwrap().areas);
    }
}
