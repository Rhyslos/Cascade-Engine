//! Hitboxes on the Clips page (Alpha 1): a clip's hitboxes drawn on the
//! frame shown, red, from the place its entity stands (the middle of the
//! picture's bottom edge); a strip under the frames for each, where a
//! click turns it on or off for a frame; + Hitbox adds one; and the picked
//! one's card (its name, size, offset, the frames it's on and the layers
//! it hits). The picked hitbox's edges are dragged on the frame. Each
//! change is saved at once and undone with the page, as the page's other
//! changes are.

use super::clips_page::OpenClips;
use crate::ui::fields::{self, Axis, Number};
use crate::ui::theme::{colour, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, Rect, Sense, pos2, vec2};
use game::clips::{Clip, Hitbox, MOST_HITBOXES};
use game::colliders::BIGGEST;

/// A hitbox's red, as the mock-up has it.
pub(super) const RED: egui::Color32 = egui::Color32::from_rgb(0xe8, 0x5c, 0x5c);

/// How tall a hitbox's row of frame bars is, with its gap.
pub(super) const BAR_H: f32 = 10.0;
pub(super) const BAR_ROW: f32 = BAR_H + 4.0;

/// How near the pointer must be to a handle, in screen points.
const REACH: f32 = 6.0;

/// The longest hitbox name.
const LONGEST_NAME: usize = 100;

/// Where a box is held: one of its edges, a corner, or its middle (which
/// moves it whole).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    Left,
    Right,
    Bottom,
    Top,
    BottomLeft,
    BottomRight,
    TopLeft,
    TopRight,
    Middle,
}

impl Side {
    /// Which edges it moves: across (-1 left, 1 right) and up (-1
    /// bottom, 1 top); 0 neither.
    fn edges(self) -> [i8; 2] {
        match self {
            Side::Left => [-1, 0],
            Side::Right => [1, 0],
            Side::Bottom => [0, -1],
            Side::Top => [0, 1],
            Side::BottomLeft => [-1, -1],
            Side::BottomRight => [1, -1],
            Side::TopLeft => [-1, 1],
            Side::TopRight => [1, 1],
            Side::Middle => [0, 0],
        }
    }

    /// The one across from it, left for right.
    fn across(self) -> Self {
        match self {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
            Side::TopLeft => Side::TopRight,
            Side::TopRight => Side::TopLeft,
            Side::BottomLeft => Side::BottomRight,
            Side::BottomRight => Side::BottomLeft,
            Side::Top | Side::Bottom | Side::Middle => self,
        }
    }

    /// The pointer's look over it.
    fn cursor(self) -> egui::CursorIcon {
        match self {
            Side::Left | Side::Right => egui::CursorIcon::ResizeHorizontal,
            Side::Top | Side::Bottom => egui::CursorIcon::ResizeVertical,
            Side::TopLeft | Side::BottomRight => egui::CursorIcon::ResizeNwSe,
            Side::TopRight | Side::BottomLeft => egui::CursorIcon::ResizeNeSw,
            Side::Middle => egui::CursorIcon::Move,
        }
    }
}

/// A box's size and offset.
type SizeAndOffset = ([f32; 2], [f32; 2]);

/// What the page remembers of its hitboxes between frames: the one
/// picked, its name as typed, and an edge being dragged with the box as
/// the drag began.
#[derive(Debug, Default)]
pub(super) struct HitboxPicking {
    /// The clip they're of; picking another forgets them.
    clip: usize,
    pub(super) picked: Option<usize>,
    typed: Option<(usize, String)>,
    /// The hitbox, where it's held, the box as the drag began, and where
    /// the drag began (in units).
    drag: Option<(usize, Side, SizeAndOffset, [f32; 2])>,
}

impl HitboxPicking {
    /// Lets go of a drag going on: an undo or redo in the middle of one
    /// isn't written over as it goes on.
    pub(super) fn let_go(&mut self) {
        self.drag = None;
    }
}

impl HitboxPicking {
    /// Forgets what was picked when the page shows another `clip`.
    pub(super) fn follow(&mut self, clip: usize) {
        if self.clip != clip {
            *self = Self {
                clip,
                ..Self::default()
            };
        }
    }
}

/// Where the frame is drawn: the place its entity stands, on the screen,
/// and how many screen points a unit is.
#[derive(Debug, Clone, Copy)]
pub(super) struct OnFrame {
    pub(super) feet: egui::Pos2,
    pub(super) per_unit: f32,
    /// Whether the frame is shown mirrored, its hitboxes with it, as the game
    /// has them.
    pub(super) flipped: bool,
}

impl OnFrame {
    /// A box of `size` with its middle at `offset`, in units from the
    /// entity's place, on the screen.
    pub(super) fn rect(&self, size: [f32; 2], offset: [f32; 2]) -> Rect {
        let middle = self.feet + vec2(self.way() * offset[0], -offset[1]) * self.per_unit;
        Rect::from_center_size(middle, vec2(size[0], size[1]) * self.per_unit)
    }

    /// The screen point `at` in units from the entity's place.
    pub(super) fn units(&self, at: egui::Pos2) -> [f32; 2] {
        let d = (at - self.feet) / self.per_unit.max(f32::EPSILON);
        [self.way() * d.x, -d.y]
    }

    fn way(&self) -> f32 {
        if self.flipped { -1.0 } else { 1.0 }
    }

    /// The side of the box itself that's at `side` as it's shown.
    fn side(&self, side: Side) -> Side {
        if self.flipped { side.across() } else { side }
    }
}

/// A box (`before`, its size and offset in units, the offset its middle)
/// held by `side` and dragged from `from` to `to`: an edge or corner moves
/// with the opposite ones staying, never past them; the middle moves it
/// whole.
pub(super) fn side_moved(
    before: ([f32; 2], [f32; 2]),
    side: Side,
    from: [f32; 2],
    to: [f32; 2],
) -> ([f32; 2], [f32; 2]) {
    let (size, offset) = before;
    let clamp = |v: f32| v.clamp(-BIGGEST, BIGGEST);
    if side == Side::Middle {
        return (
            size,
            [
                clamp(offset[0] + to[0] - from[0]),
                clamp(offset[1] + to[1] - from[1]),
            ],
        );
    }
    let mut new_size = size;
    let mut new_offset = offset;
    for way in 0..2 {
        let (mut low, mut high) = (offset[way] - size[way] / 2.0, offset[way] + size[way] / 2.0);
        match side.edges()[way] {
            -1 => low = to[way].min(high),
            1 => high = to[way].max(low),
            _ => continue,
        }
        new_size[way] = (high - low).clamp(0.0, BIGGEST);
        new_offset[way] = clamp((low + high) / 2.0);
    }
    (new_size, new_offset)
}

/// A name for a new hitbox in `clip`: Hitbox, or Hitbox 2, 3 and on.
pub(super) fn free_hitbox_name(clip: &Clip) -> String {
    let taken = |name: &str| clip.hitboxes.iter().any(|h| h.name == name);
    if !taken("Hitbox") {
        return "Hitbox".to_string();
    }
    (2..)
        .map(|n| format!("Hitbox {n}"))
        .find(|name| !taken(name))
        .unwrap_or_default()
}

/// Adds a hitbox to `clip`, on the frame `shown` (counted from 0), in
/// front of its entity: one unit square at its middle's height. Its place
/// in the list, or why it can't.
pub(super) fn add_hitbox(clip: &mut Clip, shown: usize) -> Result<usize, String> {
    if clip.hitboxes.len() >= MOST_HITBOXES {
        return Err(format!("An animation has at most {MOST_HITBOXES} hitboxes"));
    }
    clip.hitboxes.push(Hitbox {
        name: free_hitbox_name(clip),
        size: [1.0, 1.0],
        offset: [1.0, 0.5],
        frames: vec![shown as u32 + 1],
        layers: 1,
    });
    Ok(clip.hitboxes.len() - 1)
}

/// Turns `hitbox` on or off for the frame `n` (counted from 0), keeping
/// its frames in order.
pub(super) fn toggle_frame(hitbox: &mut Hitbox, n: usize) {
    let frame = n as u32 + 1;
    if let Some(at) = hitbox.frames.iter().position(|f| *f == frame) {
        hitbox.frames.remove(at);
    } else {
        hitbox.frames.push(frame);
        hitbox.frames.sort_unstable();
    }
}

/// A hitbox's frames, short: "3 – 4, 6".
pub(super) fn frames_words(frames: &[u32]) -> String {
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for &f in frames {
        match runs.last_mut() {
            Some((_, end)) if *end + 1 == f => *end = f,
            _ => runs.push((f, f)),
        }
    }
    if runs.is_empty() {
        return "none: click its strip under the frames".to_string();
    }
    runs.iter()
        .map(|(a, b)| {
            if a == b {
                a.to_string()
            } else {
                format!("{a} – {b}")
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The four handles of a box on the screen: the middle of each edge.
fn handles(rect: Rect) -> [(Side, egui::Pos2); 8] {
    [
        (Side::Left, rect.left_center()),
        (Side::Right, rect.right_center()),
        (Side::Bottom, rect.center_bottom()),
        (Side::Top, rect.center_top()),
        (Side::BottomLeft, rect.left_bottom()),
        (Side::BottomRight, rect.right_bottom()),
        (Side::TopLeft, rect.left_top()),
        (Side::TopRight, rect.right_top()),
    ]
}

/// Where the picked box (`rect`) is held at `at`: a handle within reach,
/// else its middle when inside it.
fn held_at(rect: Rect, at: egui::Pos2) -> Option<Side> {
    handles(rect)
        .into_iter()
        .find(|(_, spot)| spot.distance(at) <= REACH)
        .map(|(side, _)| side)
        .or_else(|| rect.contains(at).then_some(Side::Middle))
}

/// Draws the picked clip's hitboxes over the frame `shown` (counted from
/// 0): those on for it filled, the others dashed; the picked one with its
/// name and its edges' handles, dragged to size it. A click on a hitbox
/// picks it. `stage` takes the clicks.
pub(super) fn on_the_frame(
    ui: &mut egui::Ui,
    stage: Rect,
    page: &mut OpenClips,
    clip_at: usize,
    shown: usize,
    on: OnFrame,
) {
    let response = ui.interact(
        stage,
        ui.id().with("hitboxes on the frame"),
        Sense::click_and_drag(),
    );
    let picked = page.hitboxes.picked;
    let Some(clip) = page.clips.clips.get_mut(clip_at) else {
        return;
    };
    // A drag going on.
    if let Some((index, side, before, from)) = page.hitboxes.drag {
        ui.ctx().set_cursor_icon(on.side(side).cursor());
        if let (Some(hitbox), Some(at)) = (
            clip.hitboxes.get_mut(index),
            ui.input(|i| i.pointer.latest_pos()),
        ) {
            let (size, offset) = side_moved(before, side, from, on.units(at));
            hitbox.size = size;
            hitbox.offset = offset;
        }
        if !response.dragged_by(egui::PointerButton::Primary) {
            page.hitboxes.drag = None;
        }
    } else if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(index) = picked
        && let Some(hitbox) = clip.hitboxes.get(index)
        && let Some(at) = ui.input(|i| i.pointer.press_origin())
        && let Some(side) = held_at(on.rect(hitbox.size, hitbox.offset), at)
    {
        page.hitboxes.drag = Some((
            index,
            on.side(side),
            (hitbox.size, hitbox.offset),
            on.units(at),
        ));
    } else if response.clicked()
        && let Some(at) = response.interact_pointer_pos()
    {
        page.hitboxes.picked = clip
            .hitboxes
            .iter()
            .rposition(|h| on.rect(h.size, h.offset).contains(at));
    }
    if page.hitboxes.drag.is_none()
        && let Some(hitbox) = picked.and_then(|n| clip.hitboxes.get(n))
        && let Some(side) = response
            .hover_pos()
            .and_then(|at| held_at(on.rect(hitbox.size, hitbox.offset), at))
    {
        ui.ctx().set_cursor_icon(side.cursor());
    }
    let painter = ui.painter().with_clip_rect(stage);
    let frame = shown as u32 + 1;
    for (n, hitbox) in clip.hitboxes.iter().enumerate() {
        let rect = on.rect(hitbox.size, hitbox.offset);
        let lit = hitbox.frames.contains(&frame);
        let chosen = page.hitboxes.picked == Some(n);
        if lit {
            painter.rect_filled(rect, 0.0, RED.gamma_multiply(0.25));
        }
        if lit || chosen {
            painter.rect_stroke(
                rect,
                0.0,
                egui::Stroke::new(if chosen { 2.0 } else { 1.0 }, RED),
                egui::StrokeKind::Middle,
            );
        } else {
            let ring = [
                rect.left_top(),
                rect.right_top(),
                rect.right_bottom(),
                rect.left_bottom(),
                rect.left_top(),
            ];
            painter.extend(egui::Shape::dashed_line(
                &ring,
                egui::Stroke::new(1.0, RED),
                4.0,
                3.0,
            ));
        }
        if chosen || lit {
            painter.text(
                rect.left_top() - vec2(0.0, 4.0),
                Align2::LEFT_BOTTOM,
                format!("Hitbox: {}", hitbox.name),
                text::row(),
                RED,
            );
        }
        if chosen {
            for (_, at) in handles(rect) {
                painter.rect_filled(Rect::from_center_size(at, vec2(7.0, 7.0)), 1.0, RED);
            }
        }
    }
    // Where its entity stands: a small cross.
    let s = 4.0;
    let faint = egui::Stroke::new(1.0, colour::TEXT_META);
    painter.line_segment([on.feet - vec2(s, 0.0), on.feet + vec2(s, 0.0)], faint);
    painter.line_segment([on.feet - vec2(0.0, s), on.feet + vec2(0.0, s)], faint);
}

/// The strip under a frame tile `tile` for each of `clip`'s hitboxes: a
/// bar, red where it's on for the frame `n` (counted from 0), a click
/// turning it on or off and picking that hitbox.
pub(super) fn bars_under(
    ui: &mut egui::Ui,
    tile: Rect,
    n: usize,
    clip: &mut Clip,
    picked: &mut Option<usize>,
) {
    for (row, hitbox) in clip.hitboxes.iter_mut().enumerate() {
        let bar = Rect::from_min_size(
            pos2(tile.left(), tile.bottom() + 2.0 + row as f32 * BAR_ROW),
            vec2(tile.width(), BAR_H),
        );
        let response = ui.interact(bar, ui.id().with(("hitbox bar", row, n)), Sense::click());
        let on = hitbox.frames.contains(&(n as u32 + 1));
        let ink = if on {
            RED
        } else if response.hovered() {
            colour::STRONG_LINE
        } else {
            colour::HOVER
        };
        ui.painter().rect_filled(bar, 2.0, ink);
        if response.clicked() {
            toggle_frame(hitbox, n);
            *picked = Some(row);
        }
        response.on_hover_text(format!(
            "{}: {} on frame {}",
            hitbox.name,
            if on { "turn it off" } else { "turn it on" },
            n + 1
        ));
    }
}

/// The hitboxes' names after the strip's last frame, one a row.
pub(super) fn names_after(ui: &egui::Ui, at: egui::Pos2, clip: &Clip) {
    for (row, hitbox) in clip.hitboxes.iter().enumerate() {
        ui.painter().text(
            at + vec2(0.0, 2.0 + row as f32 * BAR_ROW + BAR_H / 2.0),
            Align2::LEFT_CENTER,
            &hitbox.name,
            text::small(),
            RED,
        );
    }
}

/// The picked hitbox's card: its Name, Size, Offset, the frames it's On
/// (set on the strip), and the layers it Hits; its ⋯ menu removes it.
pub(super) fn hitbox_card(
    ui: &mut egui::Ui,
    page: &mut OpenClips,
    clip_at: usize,
    layer_names: &[String],
) {
    let Some(index) = page.hitboxes.picked else {
        return;
    };
    let Some(clip) = page.clips.clips.get_mut(clip_at) else {
        return;
    };
    if index >= clip.hitboxes.len() {
        page.hitboxes.picked = None;
        return;
    }
    let others: Vec<String> = clip
        .hitboxes
        .iter()
        .enumerate()
        .filter(|(n, _)| *n != index)
        .map(|(_, h)| h.name.clone())
        .collect();
    if page
        .hitboxes
        .typed
        .as_ref()
        .is_none_or(|(at, _)| *at != index)
    {
        page.hitboxes.typed = Some((index, clip.hitboxes[index].name.clone()));
    }
    let Some((_, typed)) = page.hitboxes.typed.as_mut() else {
        return;
    };
    let hitbox = &mut clip.hitboxes[index];
    let remove = std::cell::Cell::new(false);
    fields::card_with_menu(
        ui,
        "Hitbox",
        |ui| {
            if widgets::menu_row(ui, "Remove the hitbox", "Delete").clicked() {
                remove.set(true);
                ui.close();
            }
        },
        |ui| {
            fields::row(ui, "Name", |ui| {
                let r = fields::text_box(ui, "Hitbox name", typed, "", f32::INFINITY);
                let name = typed.trim();
                let fits = !name.is_empty()
                    && name.chars().count() <= LONGEST_NAME
                    && !others.iter().any(|o| o == name);
                if r.changed() && fits {
                    hitbox.name = name.to_string();
                }
                // Not being typed in: it shows the name (after an undo, or
                // a name that couldn't be taken).
                if !r.has_focus() && typed.trim() != hitbox.name {
                    *typed = hitbox.name.clone();
                }
            });
            for (label, names, values, axes, low) in [
                (
                    "Size",
                    ["Hitbox width", "Hitbox height"],
                    &mut hitbox.size,
                    [Axis::W, Axis::H],
                    0.0,
                ),
                (
                    "Offset",
                    ["Hitbox offset across", "Hitbox offset up"],
                    &mut hitbox.offset,
                    [Axis::X, Axis::Y],
                    -BIGGEST,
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
                        fields::number_box(ui, names[n], &mut values[n], &number, width);
                    }
                });
            }
            fields::row(ui, "On frames", |ui| {
                widgets::label(
                    ui,
                    &frames_words(&hitbox.frames),
                    text::row(),
                    colour::TEXT_PRIMARY,
                );
            });
            fields::row(ui, "Hits layers", |ui| {
                fields::layers(ui, &mut hitbox.layers, layer_names);
            });
            widgets::sentence(
                ui,
                "While it's on, game code hears entity.Struck(Entity what, Hitbox with), once for each thing it touches in the swing, and that hears StruckBy. Drag its edges on the frame; click its strip under the frames to turn it on or off for each. Mirrors with the entity.",
            );
        },
    );
    if remove.get() || widgets::delete_pressed(ui) {
        clip.hitboxes.remove(index);
        page.hitboxes.picked = None;
        page.hitboxes.typed = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_on_the_frame_and_back_in_units() {
        let on = OnFrame {
            feet: pos2(100.0, 200.0),
            per_unit: 10.0,
            flipped: false,
        };
        // Two across, one up, its middle one unit ahead and half up.
        let rect = on.rect([2.0, 1.0], [1.0, 0.5]);
        assert_eq!(
            rect,
            Rect::from_min_max(pos2(100.0, 190.0), pos2(120.0, 200.0))
        );
        assert_eq!(on.units(pos2(120.0, 190.0)), [2.0, 1.0]);
    }

    #[test]
    fn an_edge_moves_with_the_opposite_one_staying_never_past_it() {
        let before = ([2.0, 1.0], [1.0, 0.5]);
        assert_eq!(
            side_moved(before, Side::Right, [0.0, 0.0], [3.0, 0.0]),
            ([3.0, 1.0], [1.5, 0.5])
        );
        assert_eq!(
            side_moved(before, Side::Top, [0.0, 0.0], [0.0, 2.0]),
            ([2.0, 2.0], [1.0, 1.0])
        );
        // Past the left edge: no width, at the left edge.
        assert_eq!(
            side_moved(before, Side::Right, [0.0, 0.0], [-5.0, 0.0]),
            ([0.0, 1.0], [0.0, 0.5])
        );
    }

    #[test]
    fn a_corner_moves_two_edges_and_the_middle_moves_it_whole() {
        let before = ([2.0, 1.0], [1.0, 0.5]);
        // The top-right corner to (3, 2): the left and bottom stay.
        assert_eq!(
            side_moved(before, Side::TopRight, [0.0, 0.0], [3.0, 2.0]),
            ([3.0, 2.0], [1.5, 1.0])
        );
        // Held in the middle and moved by (1, -1).
        assert_eq!(
            side_moved(before, Side::Middle, [1.0, 0.5], [2.0, -0.5]),
            ([2.0, 1.0], [2.0, -0.5])
        );
        // The middle is held inside the box, a corner at its handle.
        let rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(40.0, 20.0));
        assert_eq!(held_at(rect, pos2(20.0, 10.0)), Some(Side::Middle));
        assert_eq!(held_at(rect, pos2(41.0, 21.0)), Some(Side::BottomRight));
        assert_eq!(held_at(rect, pos2(60.0, 10.0)), None);
    }

    #[test]
    fn hitboxes_are_added_named_afresh_up_to_the_most() {
        let mut clip = Clip::new("Slash", vec!["a".into(), "b".into()]);
        assert_eq!(add_hitbox(&mut clip, 1), Ok(0));
        assert_eq!(clip.hitboxes[0].name, "Hitbox");
        assert_eq!(clip.hitboxes[0].frames, vec![2]);
        assert_eq!(add_hitbox(&mut clip, 0), Ok(1));
        assert_eq!(clip.hitboxes[1].name, "Hitbox 2");
        while clip.hitboxes.len() < MOST_HITBOXES {
            add_hitbox(&mut clip, 0).unwrap();
        }
        assert!(add_hitbox(&mut clip, 0).is_err());
    }

    #[test]
    fn a_frame_is_turned_on_and_off_in_order_and_said_short() {
        let mut clip = Clip::new("Slash", vec![]);
        add_hitbox(&mut clip, 3).unwrap();
        let hitbox = &mut clip.hitboxes[0];
        toggle_frame(hitbox, 2);
        toggle_frame(hitbox, 5);
        assert_eq!(hitbox.frames, vec![3, 4, 6]);
        assert_eq!(frames_words(&hitbox.frames), "3 – 4, 6");
        toggle_frame(hitbox, 3);
        assert_eq!(frames_words(&hitbox.frames), "3, 6");
        toggle_frame(hitbox, 2);
        toggle_frame(hitbox, 5);
        assert!(frames_words(&hitbox.frames).starts_with("none"));
    }
}
