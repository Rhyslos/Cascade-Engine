//! The Skeleton page: a skeleton file (`.cskeleton`)
//! opened on a tab of its own, as the mock-up the project lead approved:
//! its bones down the left as a tree (+ Bone hangs a new one on the one
//! picked), the skeleton drawn in the middle with its pictures and bones,
//! and the picked bone's card on the right. On the drawing a click picks a
//! bone, dragging the picked bone's end turns it, and dragging its joint
//! moves it; the wheel zooms. A bone that reaches for another is drawn
//! holding its grip, a green cross, and marked → in the list. Under it
//! all, the clips strip (`clip_strip`): a clip picked, its length, whether
//! it loops, and its poses on a timeline; bones turned in the drawing at a
//! moment are a pose once keyed. Every change is saved at once, and undone
//! a drag at a time.

use super::Editor;
use super::doc_tabs::Front;
use super::look_card::{chosen_piece, piece_names};
use super::steps::Steps;
use crate::library::AssetId;
use crate::ui::fields::{self, Axis, Number};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Ui, pos2, vec2};
use game::skeletons::{self, Bend, Bone, BoneClip, Placed, Pose, Reach, Skeleton};
use std::collections::HashMap;

/// How far from a handle, in screen pixels, a press still takes it.
const HANDLE_REACH: f32 = 7.0;
/// A handle's size, across, in screen pixels.
const HANDLE: f32 = 9.0;
/// The most and least the drawing is zoomed: screen pixels a game pixel.
const ZOOM: (f32, f32) = (1.0, 24.0);
/// The clips strip's height, in screen pixels.
const STRIP_H: f32 = 132.0;
/// How far from a pose's diamond, in screen pixels, a click still takes it.
const POSE_REACH: f32 = 7.0;

/// What a drag on the drawing does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dragging {
    /// Turns the bone at this place in the list.
    Turn(usize),
    /// Moves its joint.
    Move(usize),
    /// Moves the grip the bone here reaches for, along the bone it holds.
    Grip(usize),
}

/// A skeleton open on its tab.
#[derive(Debug)]
pub(crate) struct OpenSkeleton {
    /// Whether it has changes not saved yet (Ctrl + S saves them).
    pub(super) unsaved: bool,
    /// Its place in the project.
    path: String,
    /// Its name, as people see it.
    name: String,
    skeleton: Skeleton,
    /// The bone picked, by its place in the list.
    picked: Option<usize>,
    /// The picked bone's name as it's being typed, and why it can't be.
    typed: Option<(String, Option<String>)>,
    /// Earlier and undone versions, for undo and redo.
    steps: Steps<Skeleton>,
    /// Where the drawing looks, in the skeleton's pixels, and how many
    /// screen pixels a game pixel is: fitted to the skeleton as it opens.
    looking: Option<([f32; 2], f32)>,
    /// How the drawing is looked at over its fit: moved and zoomed.
    look: crate::ui::look_around::Look,
    dragging: Option<Dragging>,
    /// The clip shown, by its place in the list: none for the skeleton's
    /// own pose.
    clip: Option<usize>,
    /// The moment shown in it, in seconds.
    moment: f32,
    /// Whether it's playing.
    playing: bool,
    /// Bones turned in the drawing at this moment and not keyed yet.
    posing: HashMap<String, f32>,
    /// The clip's name as it's being typed in its ⋯ menu.
    clip_typed: Option<String>,
    /// A bone renamed in its list row: which, what's typed so far, and
    /// whether it started this frame.
    renaming: Option<(usize, String, bool)>,
    /// A bone's row being dragged, to hang it on another.
    dragged: Option<usize>,
}

impl OpenSkeleton {
    /// Its file's place in the project.
    pub(super) fn file(&self) -> &str {
        &self.path
    }

    /// The bone picked, by its place in the list.
    pub(super) fn picked(&self) -> Option<usize> {
        self.picked
    }

    /// Follows its file's move from `from` to `to` (or its folder's).
    pub(super) fn moved(&mut self, from: &str, to: &str) {
        super::table_page::follow_path(&mut self.path, from, to);
    }

    /// The turns shown in place of the file's: the clip's at the moment,
    /// with bones turned and not keyed yet over them.
    fn shown_turns(&self) -> HashMap<String, f32> {
        let Some(clip) = self.clip.and_then(|at| self.skeleton.clips.get(at)) else {
            return HashMap::new();
        };
        let mut turns = clip.turns_at(self.moment);
        turns.extend(self.posing.iter().map(|(n, t)| (n.clone(), *t)));
        turns
    }

    /// Keys the pose shown at the moment into the clip: every bone's turn.
    fn key(&mut self) {
        let turns = self.skeleton.turns_now(&self.shown_turns());
        if let Some(clip) = self.clip.and_then(|at| self.skeleton.clips.get_mut(at)) {
            clip.key(Pose {
                at: self.moment,
                turns,
            });
        }
        self.posing.clear();
    }

    /// Shows the moment `at` of the clip, letting go of turns not keyed.
    fn go_to(&mut self, at: f32) {
        if (at - self.moment).abs() > f32::EPSILON {
            self.posing.clear();
        }
        self.moment = at;
    }

    /// Its name, for its tab.
    pub(super) fn name(&self) -> &str {
        &self.name
    }

    /// Whether there's a change to undo (`back`) or redo.
    pub(super) fn can_step(&self, back: bool) -> bool {
        self.steps.can(back)
    }

    /// Undoes (`back`) or redoes the last change; whether there was one.
    /// What's picked stays within the skeleton.
    pub(super) fn step(&mut self, back: bool) -> bool {
        if !self.steps.step(back, &mut self.skeleton) {
            return false;
        }
        self.picked = self.picked.filter(|&at| at < self.skeleton.bones.len());
        self.clip = self.clip.filter(|&at| at < self.skeleton.clips.len());
        self.typed = None;
        self.posing.clear();
        true
    }
}

/// The pictures a skeleton's bones show, ready to draw: by picture and
/// piece, its texture, the part of it shown (0 to 1 each way) and its size
/// in pixels.
type BonePictures = HashMap<(String, Option<String>), (egui::TextureId, Rect, [f32; 2])>;

impl Editor {
    /// Opens the skeleton at `path` in the project on its tab.
    pub(super) fn open_skeleton(&mut self, path: &str) {
        if self.skeleton_page.as_ref().is_some_and(|p| p.unsaved) {
            self.keep_unsaved_page(super::doc_tabs::DocTab::Skeleton, path);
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
        match crate::files::read_text(&full, skeletons::MAX_BYTES)
            .and_then(|text| skeletons::read(&text).map_err(|e| e.0))
        {
            Ok(skeleton) => {
                self.skeleton_page = Some(OpenSkeleton {
                    unsaved: false,
                    path: path.to_string(),
                    name,
                    skeleton,
                    picked: None,
                    typed: None,
                    steps: Steps::default(),
                    looking: None,
                    look: crate::ui::look_around::Look::default(),
                    dragging: None,
                    clip: None,
                    moment: 0.0,
                    playing: false,
                    posing: HashMap::new(),
                    clip_typed: None,
                    renaming: None,
                    dragged: None,
                });
                self.in_front = Front::Skeleton;
            }
            Err(why) => self.message = Some(format!("Couldn't open {}: {why}", entry.name())),
        }
    }

    /// Makes a new skeleton in the folder asked for, "Skeleton" (or
    /// "Skeleton2"…), with one bone standing up, and opens it.
    pub(super) fn new_skeleton_file(&mut self, stem: &str) {
        let folder = self.new_file_folder();
        let Some(library) = &mut self.library else {
            return;
        };
        let extension = skeletons::EXTENSION;
        let name = format!("{stem}.{extension}");
        let full = library.root().join(&folder).join(&name);
        let skeleton = Skeleton {
            clips: Vec::new(),
            bones: vec![Bone::new("Body", None)],
        };
        if let Err(why) = crate::files::write_whole(&full, skeletons::write(&skeleton)) {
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
        self.open_skeleton(&path);
    }

    /// Undoes (`back`) or redoes a change to the open skeleton, saving it;
    /// what the status bar says.
    pub(super) fn step_skeleton(&mut self, back: bool) -> String {
        let Some(page) = &mut self.skeleton_page else {
            return String::new();
        };
        let done = page.step(back);
        let name = page.name.clone();
        if done {
            page.unsaved = true;
        }
        super::steps::said(done, back, &name)
    }

    /// Saves the open skeleton; whether it's saved.
    pub(super) fn save_skeleton(&mut self) -> bool {
        let (Some(page), Some(library)) = (&mut self.skeleton_page, &self.library) else {
            return false;
        };
        let full = library.root().join(&page.path);
        match crate::files::write_whole(&full, skeletons::write(&page.skeleton)) {
            Ok(()) => {
                page.unsaved = false;
                true
            }
            Err(why) => {
                self.message = Some(format!("Couldn't save {}: {why}", page.name));
                false
            }
        }
    }

    /// Renames the pieces of the picture `picture` (by key) the open
    /// skeleton's bones show, as `renames` says, and saves it: its place in
    /// the Library if one is open, to leave its file alone.
    pub(super) fn rename_pieces_in_skeleton_page(
        &mut self,
        picture: &str,
        renames: &std::collections::BTreeMap<String, String>,
    ) -> Option<String> {
        let page = self.skeleton_page.as_mut()?;
        let path = page.path.clone();
        if page.skeleton.rename_pieces(picture, renames) {
            self.save_skeleton();
        }
        Some(path)
    }

    /// The pictures `skeleton`'s bones show, ready to draw. A missing
    /// picture or piece is left out.
    fn bone_pictures(&mut self, ctx: &egui::Context, skeleton: &Skeleton) -> BonePictures {
        let mut found = BonePictures::new();
        for bone in skeleton.bones.iter().filter(|b| !b.picture.is_empty()) {
            let key = (bone.picture.clone(), bone.piece.clone());
            if found.contains_key(&key) {
                continue;
            }
            let Some(id) = AssetId::parse(&bone.picture) else {
                continue;
            };
            let Some((texture, [w, h])) = self.full_texture(ctx, &id) else {
                continue;
            };
            let [w, h] = [w.max(1) as f32, h.max(1) as f32];
            let (part, size) = match &bone.piece {
                None => (Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), [w, h]),
                Some(name) => {
                    let Some(cut) = self
                        .pieces_of(&bone.picture)
                        .iter()
                        .find(|p| &p.name == name)
                    else {
                        continue;
                    };
                    let [x, y, pw, ph] = cut.rect().map(|v| v as f32);
                    (
                        Rect::from_min_size(pos2(x / w, y / h), vec2(pw / w, ph / h)),
                        [pw, ph],
                    )
                }
            };
            found.insert(key, (texture, part, size));
        }
        found
    }

    /// Draws the Skeleton page over `area`.
    pub(super) fn skeleton_page(&mut self, ui: &mut Ui, area: Rect) {
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let Some(shown) = self.skeleton_page.as_ref().map(|p| p.skeleton.clone()) else {
            return;
        };
        let pictures = self.bone_pictures(ui.ctx(), &shown);
        let picture_choices = self.picture_choices();
        let picked_picture = self
            .skeleton_page
            .as_ref()
            .and_then(|page| Some(page.skeleton.bones.get(page.picked?)?.picture.clone()));
        let pieces: Vec<String> = picked_picture
            .map(|key| {
                self.pieces_of(&key)
                    .iter()
                    .map(|p| p.name.clone())
                    .collect()
            })
            .unwrap_or_default();
        let Some(page) = &mut self.skeleton_page else {
            return;
        };
        let before = page.skeleton.clone();
        let strip = Rect::from_min_max(
            pos2(area.left(), (area.bottom() - STRIP_H).max(area.top())),
            area.max,
        );
        ui.painter().hline(
            area.x_range(),
            strip.top(),
            egui::Stroke::new(size::LINE, colour::LINE),
        );
        let area = Rect::from_min_max(area.min, pos2(area.right(), strip.top()));
        let list_w = size::CLIPS_LIST_W.min(area.width() / 4.0);
        let settings_w = size::CLIPS_SETTINGS_W.min(area.width() / 3.0);
        let list = Rect::from_min_max(area.min, pos2(area.left() + list_w, area.bottom()));
        let settings = Rect::from_min_max(pos2(area.right() - settings_w, area.top()), area.max);
        let middle = Rect::from_min_max(
            pos2(list.right(), area.top()),
            pos2(settings.left(), area.bottom()),
        );
        let line = egui::Stroke::new(size::LINE, colour::LINE);
        ui.painter().vline(list.right(), area.y_range(), line);
        ui.painter().vline(settings.left(), area.y_range(), line);
        bone_list(ui, list, page);
        drawing(ui, middle, page, &pictures);
        clip_strip(ui, strip, page);
        let mut side =
            ui.new_child(egui::UiBuilder::new().max_rect(settings.shrink(size::CARD_GAP)));
        egui::ScrollArea::vertical()
            .id_salt("skeleton settings")
            .auto_shrink([false, false])
            .show(&mut side, |ui| {
                bone_card(ui, page, &picture_choices, &pieces);
            });
        // A drag or a field being typed in is one step, noted as it ends.
        let settled = !ui.input(|i| i.pointer.any_down()) && !ui.ctx().text_edit_focused();
        if page.skeleton != before {
            page.unsaved = true;
        }
        page.steps.watch(before, &page.skeleton, settled);
    }
}

/// The bones in the tree's order: each with how deep it hangs, a parent
/// before its children, siblings in the list's order. A bone whose parent
/// is missing is at the top.
fn tree(skeleton: &Skeleton) -> Vec<(usize, usize)> {
    let mut order = Vec::new();
    let parent_of = |bone: &Bone| bone.parent.as_deref().and_then(|p| skeleton.find(p));
    let mut waiting: Vec<(usize, usize)> = (0..skeleton.bones.len())
        .rev()
        .filter(|at| parent_of(&skeleton.bones[*at]).is_none())
        .map(|at| (at, 0))
        .collect();
    while let Some((at, depth)) = waiting.pop() {
        if order.iter().any(|(seen, _)| *seen == at) {
            continue;
        }
        order.push((at, depth));
        let children = (0..skeleton.bones.len())
            .rev()
            .filter(|c| parent_of(&skeleton.bones[*c]) == Some(at));
        waiting.extend(children.map(|c| (c, depth + 1)));
    }
    order
}

/// The bones down the left as a tree, as every list: a click picks one,
/// a double-click renames it in place, a right-click opens its menu
/// (Rename, Duplicate, Delete), and dragging it onto another bone hangs it
/// there (onto the space under the rows, on the entity). The + in the
/// head and + Bone under the rows hang a new bone on the picked one.
fn bone_list(ui: &mut Ui, area: Rect, page: &mut OpenSkeleton) {
    let (head, add) = crate::ui::frame::column_head_add(
        ui,
        area,
        "Bones",
        &page.skeleton.bones.len().to_string(),
        "Add a bone",
    );
    let mut inside =
        ui.new_child(egui::UiBuilder::new().max_rect(head.shrink2(vec2(size::GAP, size::GAP))));
    inside.spacing_mut().item_spacing.y = 0.0;
    let mut act = None;
    let mut dropped_on: Option<Option<usize>> = None;
    let released = inside.input(|i| i.pointer.any_released());
    for (at, depth) in tree(&page.skeleton) {
        let bone = &page.skeleton.bones[at];
        let renaming = matches!(&page.renaming, Some((r, ..)) if *r == at);
        let name = if renaming {
            String::new()
        } else if bone.reach.is_some() {
            format!("{} →", bone.name)
        } else {
            bone.name.clone()
        };
        let was = bone.name.clone();
        let (row, response) = crate::ui::frame::list_row_sensing(
            &mut inside,
            None,
            &name,
            "",
            depth,
            page.picked == Some(at),
            Sense::click_and_drag(),
        );
        if renaming && let Some((_, typed, first)) = &mut page.renaming {
            let field = Rect::from_min_max(
                pos2(
                    row.left() + size::ROW_PAD + depth as f32 * size::TREE_LEVEL - 3.0,
                    row.top() + 1.0,
                ),
                pos2(row.right() - size::GAP, row.bottom() - 1.0),
            );
            let answer = fields::rename_in(
                &mut inside,
                field,
                egui::Id::new(("rename bone", at)),
                &was,
                typed,
                *first,
            );
            *first = false;
            match answer {
                fields::Renamed::Typing => {}
                fields::Renamed::Leave => page.renaming = None,
                fields::Renamed::Keep(new) => {
                    page.renaming = None;
                    if bone_name_trouble(&page.skeleton, at, &new).is_none() {
                        rename_bone(page, at, &new);
                    }
                }
            }
            continue;
        }
        if response.clicked() || response.secondary_clicked() {
            page.picked = Some(at);
            page.typed = None;
        }
        if response.double_clicked() {
            act = Some((at, BoneAct::Rename));
        }
        if response.drag_started_by(egui::PointerButton::Primary) {
            page.dragged = Some(at);
            page.picked = Some(at);
        }
        // Where a dragged bone would hang: this row, lit along its edge.
        if let Some(moving) = page.dragged
            && moving != at
            && response.contains_pointer()
        {
            let can = !page.skeleton.is_below(at, moving);
            if can {
                inside.painter().rect_stroke(
                    row,
                    egui::CornerRadius::same(size::radius::SMALL),
                    egui::Stroke::new(size::LINE, colour::ACCENT),
                    egui::StrokeKind::Inside,
                );
            }
            if released && can {
                dropped_on = Some(Some(at));
            }
        }
        response.context_menu(|ui| {
            ui.set_width(size::FILE_MENU_W);
            if widgets::menu_row(ui, "Rename", "").clicked() {
                act = Some((at, BoneAct::Rename));
                ui.close();
            }
            if widgets::menu_row(ui, "Duplicate", "").clicked() {
                act = Some((at, BoneAct::Duplicate));
                ui.close();
            }
            widgets::menu_line(ui);
            if widgets::menu_row(ui, "Delete", "Delete").clicked() {
                act = Some((at, BoneAct::Delete));
                ui.close();
            }
        });
    }
    // Let go under the rows: it hangs on the entity itself.
    let rest = Rect::from_min_max(pos2(head.left(), inside.cursor().top()), head.max);
    if page.dragged.is_some()
        && released
        && dropped_on.is_none()
        && inside
            .input(|i| i.pointer.latest_pos())
            .is_some_and(|p| rest.contains(p))
    {
        dropped_on = Some(None);
    }
    if let (Some(moving), Some(onto)) = (page.dragged, dropped_on) {
        hang_bone(page, moving, onto);
    }
    if released {
        page.dragged = None;
    }
    inside.add_space(size::CARD_GAP);
    let full = page.skeleton.bones.len() >= skeletons::MOST_BONES;
    if (widgets::dashed_button(&mut inside, "+ Bone").clicked() || add) && !full {
        let parent = page
            .picked
            .and_then(|at| page.skeleton.bones.get(at))
            .cloned();
        let name = page.skeleton.free_name("Bone");
        page.skeleton.bones.push(Bone::new(&name, parent.as_ref()));
        page.picked = Some(page.skeleton.bones.len() - 1);
        page.typed = None;
    }
    match act {
        Some((at, BoneAct::Rename)) => {
            page.picked = Some(at);
            page.renaming = Some((at, page.skeleton.bones[at].name.clone(), true));
        }
        Some((at, BoneAct::Duplicate)) => duplicate_bone(page, at),
        Some((at, BoneAct::Delete)) => remove_bone(page, at),
        None => {}
    }
}

/// What a bone's menu does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BoneAct {
    Rename,
    Duplicate,
    Delete,
}

/// Why the bone at `at` can't be called `wanted`, if it can't.
fn bone_name_trouble(skeleton: &Skeleton, at: usize, wanted: &str) -> Option<String> {
    let wanted = wanted.trim();
    if skeleton
        .bones
        .iter()
        .enumerate()
        .any(|(n, b)| n != at && b.name == wanted)
    {
        Some(format!("There's a bone called {wanted} already."))
    } else if !game::bridge::usable_action(wanted) {
        Some("Use letters, digits and _, starting with a letter.".to_string())
    } else {
        None
    }
}

/// Renames the bone at `at`: what hangs from it, reaches for it and its
/// clips' poses follow.
fn rename_bone(page: &mut OpenSkeleton, at: usize, name: &str) {
    let title = page.skeleton.bones[at].name.clone();
    for other in &mut page.skeleton.bones {
        if other.parent.as_deref() == Some(title.as_str()) {
            other.parent = Some(name.to_string());
        }
        if let Some(reach) = &mut other.reach
            && reach.bone == title
        {
            reach.bone = name.to_string();
        }
    }
    for pose in page.skeleton.clips.iter_mut().flat_map(|c| &mut c.poses) {
        if let Some(turn) = pose.turns.remove(&title) {
            pose.turns.insert(name.to_string(), turn);
        }
    }
    page.skeleton.bones[at].name = name.to_string();
}

/// Takes the bone at `at` away: what hung from it hangs on its parent,
/// anything reaching for it stops, and the clips forget it.
fn remove_bone(page: &mut OpenSkeleton, at: usize) {
    if at >= page.skeleton.bones.len() {
        return;
    }
    let bone = page.skeleton.bones.remove(at);
    for other in &mut page.skeleton.bones {
        if other.parent.as_deref() == Some(bone.name.as_str()) {
            other.parent.clone_from(&bone.parent);
        }
        if other.reach.as_ref().is_some_and(|r| r.bone == bone.name) {
            other.reach = None;
        }
    }
    for pose in page.skeleton.clips.iter_mut().flat_map(|c| &mut c.poses) {
        pose.turns.remove(&bone.name);
    }
    page.picked = None;
    page.typed = None;
    page.renaming = None;
}

/// A copy of the bone at `at` under a free name, hanging where it hangs,
/// picked; what hangs from it isn't copied.
fn duplicate_bone(page: &mut OpenSkeleton, at: usize) {
    if page.skeleton.bones.len() >= skeletons::MOST_BONES {
        return;
    }
    let mut copy = page.skeleton.bones[at].clone();
    copy.name = page.skeleton.free_name(&copy.name);
    page.skeleton.bones.insert(at + 1, copy);
    page.picked = Some(at + 1);
    page.typed = None;
}

/// Hangs the bone at `at` on the bone `onto` (none: on the entity),
/// unless that's itself or a bone below it.
fn hang_bone(page: &mut OpenSkeleton, at: usize, onto: Option<usize>) {
    if onto.is_some_and(|o| o == at || page.skeleton.is_below(o, at)) {
        return;
    }
    let parent = onto.map(|o| page.skeleton.bones[o].name.clone());
    if let Some(bone) = page.skeleton.bones.get_mut(at) {
        bone.parent = parent;
    }
}

/// Where a point of the skeleton is on the screen, looking at `centre`
/// at `zoom` within `room`.
fn on_screen(room: Rect, centre: [f32; 2], zoom: f32, point: [f32; 2]) -> Pos2 {
    room.center() + vec2(point[0] - centre[0], centre[1] - point[1]) * zoom
}

/// The point of the skeleton at `at` on the screen.
fn in_skeleton(room: Rect, centre: [f32; 2], zoom: f32, at: Pos2) -> [f32; 2] {
    let off = (at - room.center()) / zoom;
    [centre[0] + off.x, centre[1] - off.y]
}

/// How far `point` is from the line from `a` to `b`.
fn distance_to_line(point: Pos2, a: Pos2, b: Pos2) -> f32 {
    let along = b - a;
    let share = ((point - a).dot(along) / along.length_sq().max(f32::EPSILON)).clamp(0.0, 1.0);
    (a + along * share).distance(point)
}

/// Where to look and how close, to see all of `skeleton` in `room`.
fn fitted(skeleton: &Skeleton, pictures: &BonePictures, room: Rect) -> ([f32; 2], f32) {
    let rest = skeleton.rest();
    let mut points: Vec<[f32; 2]> = vec![[0.0, 0.0]];
    for (bone, at) in skeleton.bones.iter().zip(&rest) {
        points.extend([at.start, at.end]);
        if let Some((_, _, [w, h])) = pictures.get(&(bone.picture.clone(), bone.piece.clone())) {
            let [x, y] = at.start;
            points.extend([
                [x - bone.pin[0], y + bone.pin[1]],
                [x - bone.pin[0] + w, y + bone.pin[1] - h],
            ]);
        }
    }
    let least = points
        .iter()
        .fold([f32::MAX; 2], |a, p| [a[0].min(p[0]), a[1].min(p[1])]);
    let most = points
        .iter()
        .fold([f32::MIN; 2], |a, p| [a[0].max(p[0]), a[1].max(p[1])]);
    let span = [(most[0] - least[0]).max(8.0), (most[1] - least[1]).max(8.0)];
    let zoom = ((room.width() / span[0]).min(room.height() / span[1]) * 0.7)
        .clamp(ZOOM.0, ZOOM.1)
        .floor()
        .max(ZOOM.0);
    (
        [(least[0] + most[0]) / 2.0, (least[1] + most[1]) / 2.0],
        zoom,
    )
}

/// The skeleton drawn in the middle: the entity's place as a cross, each
/// bone's picture, then the bones over them, the picked one's joint and
/// end as handles. A click picks a bone, a drag on the picked bone's end
/// turns it, on its joint moves it; the wheel zooms.
fn drawing(ui: &mut Ui, area: Rect, page: &mut OpenSkeleton, pictures: &BonePictures) {
    let room = area.shrink(size::CARD_GAP * 2.0);
    let response = ui.interact(
        room,
        ui.id().with("skeleton drawing"),
        Sense::click_and_drag(),
    );
    // Looked around as every view is: middle or right drag, the wheel, F.
    page.look.steer(ui, &response, room, true);
    if page.look.fitted() {
        page.looking = None;
    }
    let (centre, fit_zoom) = *page
        .looking
        .get_or_insert_with(|| fitted(&page.skeleton, pictures, room));
    let look = page.look;
    let zoom = fit_zoom * look.zoom;
    let painter = ui.painter().with_clip_rect(area);
    painter.rect_filled(room, 0.0, colour::VIEWPORT);
    // Pictures stay within the drawing, however far it's zoomed in.
    let mut clipped = ui.new_child(egui::UiBuilder::new().max_rect(room));
    clipped.set_clip_rect(room.intersect(ui.clip_rect()));
    let at = |point: [f32; 2]| look.place(room, on_screen(room, centre, fit_zoom, point));
    // The entity's place: where the skeleton stands.
    let origin = at([0.0, 0.0]);
    let faint = egui::Stroke::new(size::LINE, colour::LINE);
    painter.hline(room.x_range(), origin.y, faint);
    painter.vline(origin.x, room.y_range(), faint);
    let posed = page.skeleton.pose(&page.shown_turns());
    let rest = page.skeleton.rest();
    // Each bone's picture as drawn: which bone, its box before turning,
    // the joint it turns round and how far, to pick a bone by its picture.
    let mut shown_pictures: Vec<(usize, Rect, Pos2, f32)> = Vec::new();
    let bones_now = &page.skeleton.bones;
    let index_of = |bone: &game::skeletons::Bone| {
        bones_now
            .iter()
            .position(|b| std::ptr::eq(b, bone))
            .unwrap_or(0)
    };
    for ((bone, placed), still) in page.skeleton.bones.iter().zip(&posed).zip(&rest) {
        let Some((texture, part, [w, h])) =
            pictures.get(&(bone.picture.clone(), bone.piece.clone()))
        else {
            continue;
        };
        // In its own pose a picture stands as drawn, its pin on the joint;
        // a bone turned by reaching turns it round the pin.
        let joint = at(placed.start);
        let corner = joint - vec2(bone.pin[0], bone.pin[1]) * zoom;
        let rect = Rect::from_min_size(corner, vec2(*w, *h) * zoom);
        let turned = (placed.angle - still.angle).to_radians();
        let pin = vec2(bone.pin[0] / w.max(1.0), bone.pin[1] / h.max(1.0));
        shown_pictures.push((index_of(bone), rect, joint, turned));
        egui::Image::new((*texture, rect.size()))
            .uv(*part)
            .rotate(-turned, pin)
            .texture_options(egui::TextureOptions::NEAREST)
            .paint_at(&clipped, rect);
    }
    // The bone under the pointer: near its line, or on its picture (the
    // last drawn, on top, first).
    let bone_at = |point: Pos2| -> Option<usize> {
        let near_line = posed
            .iter()
            .enumerate()
            .map(|(i, p)| (i, distance_to_line(point, at(p.start), at(p.end))))
            .filter(|(_, far)| *far <= HANDLE_REACH)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i);
        near_line.or_else(|| {
            shown_pictures
                .iter()
                .rev()
                .find_map(|(index, rect, joint, turned)| {
                    // Turned back round its joint, the point on its upright picture.
                    let (sin, cos) = (-turned).sin_cos();
                    let d = point - *joint;
                    let back = *joint + vec2(d.x * cos + d.y * sin, -d.x * sin + d.y * cos);
                    rect.contains(back).then_some(*index)
                })
        })
    };
    let hovered = if page.dragging.is_none() {
        response.hover_pos().and_then(bone_at)
    } else {
        None
    };
    for (index, placed) in posed.iter().enumerate() {
        draw_bone(
            &painter,
            at(placed.start),
            at(placed.end),
            page.picked == Some(index),
            hovered == Some(index),
        );
    }
    for index in 0..page.skeleton.bones.len() {
        if let Some(grip) = page.skeleton.grip(index, &posed) {
            let held = page.skeleton.bones[index]
                .reach
                .as_ref()
                .map(|r| r.bone.as_str())
                .unwrap_or_default();
            grip_cross(ui, &painter, at(grip), held, page.picked == Some(index));
        }
    }
    if let Some(picked) = page.picked.and_then(|p| posed.get(p)) {
        for spot in [at(picked.start), at(picked.end)] {
            painter.circle(
                spot,
                HANDLE / 2.0,
                colour::PANEL,
                egui::Stroke::new(size::LINE * 1.5, colour::ACCENT),
            );
        }
    }
    // Pressed: a handle of the picked bone, or else the bone nearest.
    // Only the left button picks, moves and turns, as in every view.
    if response.drag_started_by(egui::PointerButton::Primary) || response.clicked() {
        let pressed = ui.input(|i| i.pointer.press_origin());
        if let Some(pressed) = pressed {
            page.dragging = None;
            if let Some(index) = page.picked
                && let Some(placed) = posed.get(index)
            {
                if at(placed.end).distance(pressed) <= HANDLE_REACH {
                    page.dragging = Some(Dragging::Turn(index));
                } else if at(placed.start).distance(pressed) <= HANDLE_REACH {
                    page.dragging = Some(Dragging::Move(index));
                }
            }
            // A grip's cross drags the grip along the bone it's on.
            if page.dragging.is_none() && response.drag_started_by(egui::PointerButton::Primary) {
                page.dragging = (0..page.skeleton.bones.len())
                    .find(|i| {
                        page.skeleton
                            .grip(*i, &posed)
                            .is_some_and(|g| at(g).distance(pressed) <= HANDLE_REACH)
                    })
                    .map(Dragging::Grip);
                if let Some(Dragging::Grip(index)) = page.dragging {
                    page.picked = Some(index);
                }
            }
            if page.dragging.is_none() {
                page.picked = bone_at(pressed);
                page.typed = None;
            }
        }
    }
    if response.drag_stopped_by(egui::PointerButton::Primary) {
        page.dragging = None;
    }
    if response.dragged_by(egui::PointerButton::Primary)
        && let Some(pointer) = ui.input(|i| i.pointer.interact_pos())
    {
        let point = in_skeleton(room, centre, fit_zoom, look.unplace(room, pointer));
        match page.dragging {
            Some(Dragging::Turn(index)) => {
                let turn = turn_toward(&page.skeleton, &posed, index, point);
                // In a clip, a turn is the pose's until it's keyed.
                if page.clip.is_some() {
                    let name = page.skeleton.bones[index].name.clone();
                    page.posing.insert(name, turn);
                    page.playing = false;
                } else {
                    page.skeleton.bones[index].turn = turn;
                }
            }
            Some(Dragging::Move(index)) => move_joint(&mut page.skeleton, &posed, index, point),
            Some(Dragging::Grip(index)) => {
                let held = page.skeleton.bones[index]
                    .reach
                    .as_ref()
                    .and_then(|r| page.skeleton.find(&r.bone))
                    .and_then(|h| posed.get(h).copied());
                if let (Some(held), Some(reach)) = (held, page.skeleton.bones[index].reach.as_mut())
                {
                    // The point from the held bone's joint, along its way and across.
                    let off = [point[0] - held.start[0], point[1] - held.start[1]];
                    let along = game::skeletons::turned(off, -held.angle);
                    reach.grip = along.map(|v| v.round());
                }
            }
            None => {}
        }
    }
}

/// The clips strip under the page: the clip shown (or none, for the
/// skeleton's own pose), + Clip, and for a clip its ⋯ menu (its name,
/// removing it), length, whether it loops, play and ◆ Key; under them its
/// timeline, a click or drag there showing that moment, a pose's diamond
/// taking its moment exactly and its right-click removing it.
fn clip_strip(ui: &mut Ui, area: Rect, page: &mut OpenSkeleton) {
    let room = area.shrink2(vec2(size::CARD_GAP * 1.5, size::CARD_GAP));
    let bar = Rect::from_min_size(room.min, vec2(room.width(), size::FIELD_H));
    let mut top = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(bar)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    top.spacing_mut().item_spacing.x = size::GAP;
    widgets::label(
        &mut top,
        "Animation",
        text::column_title(),
        colour::TEXT_PRIMARY,
    );
    let mut words: Vec<&str> = vec!["Own pose"];
    words.extend(page.skeleton.clips.iter().map(|c| c.name.as_str()));
    let now = page.clip.map_or(0, |at| at + 1);
    let mut chosen = now;
    if fields::dropdown(&mut top, "Animation", &mut chosen, &words, 140.0) && chosen != now {
        page.clip = chosen.checked_sub(1);
        page.playing = false;
        page.go_to(0.0);
        page.posing.clear();
    }
    if let Some(at) = page.clip {
        clip_menu(&mut top, page, at);
    }
    let full = page.skeleton.clips.len() >= skeletons::MOST_CLIPS;
    if widgets::plain(&mut top, "+ Animation").clicked() && !full {
        let name = page.skeleton.free_clip_name();
        let mut clip = BoneClip::new(&name);
        // It starts from the pose shown.
        clip.key(Pose {
            at: 0.0,
            turns: page.skeleton.turns_now(&page.shown_turns()),
        });
        page.skeleton.clips.push(clip);
        page.clip = Some(page.skeleton.clips.len() - 1);
        page.playing = false;
        page.moment = 0.0;
        page.posing.clear();
    }
    let Some(at) = page.clip.filter(|at| *at < page.skeleton.clips.len()) else {
        let mut words = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(
            pos2(room.left(), bar.bottom() + size::CARD_GAP),
            room.max,
        )));
        fields::tip_line(
            &mut words,
            "An animation is poses at moments, a walk or a reload: + Animation makes one from the pose shown. Between poses, every bone turns smoothly.",
        );
        return;
    };
    let clip = &mut page.skeleton.clips[at];
    widgets::label(&mut top, "Length", text::row(), colour::TEXT_LABEL);
    let length = Number {
        range: f64::from(skeletons::SHORTEST)..=f64::from(skeletons::LONGEST),
        decimals: 2,
        speed: 0.01,
        ..Number::default()
    }
    .unit(" s");
    if fields::number_box(
        &mut top,
        "Animation length",
        &mut clip.length,
        &length,
        80.0,
    )
    .changed()
    {
        // Poses past the new end go.
        let end = clip.length;
        clip.poses.retain(|p| p.at <= end);
    }
    crate::ui::ribbon::check_row(&mut top, "Loop", &mut clip.looping);
    let (length, looping) = (clip.length, clip.looping);
    let poses: Vec<f32> = clip.poses.iter().map(|p| p.at).collect();
    page.moment = page.moment.clamp(0.0, length);
    top.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if widgets::plain(ui, "◆ Key").clicked() {
            page.playing = false;
            page.key();
        }
        let (icon, says) = if page.playing {
            (Icon::Pause, "Pause the animation")
        } else {
            (Icon::Play, "Play the animation")
        };
        // Space plays or pauses it too, while nothing's being typed in.
        let space = !ui.ctx().text_edit_focused()
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space));
        if fields::icon_button(ui, icon, &format!("{says} (Space)")).clicked() || space {
            page.playing = !page.playing;
            page.posing.clear();
            if page.playing && !looping && page.moment >= length {
                page.moment = 0.0;
            }
        }
    });
    if page.playing {
        let step = ui.input(|i| i.stable_dt).min(0.1);
        page.moment += step;
        if page.moment >= length {
            if looping {
                page.moment = page.moment.rem_euclid(length);
            } else {
                page.moment = length;
                page.playing = false;
            }
        }
        ui.ctx().request_repaint();
    }
    // The timeline: the seconds, then the poses' track, the moment's line
    // over both.
    let line = Rect::from_min_max(
        pos2(room.left() + 64.0, bar.bottom() + size::GAP),
        pos2(room.right() - size::GAP, bar.bottom() + size::GAP + 18.0),
    );
    let track = Rect::from_min_size(
        pos2(room.left(), line.bottom() + size::GAP / 2.0),
        vec2(room.width(), size::FIELD_H),
    );
    let x_of = |t: f32| line.left() + line.width() * (t / length.max(f32::EPSILON));
    let painter = ui.painter().with_clip_rect(area);
    for n in 0..=4 {
        let t = length * n as f32 / 4.0;
        let x = x_of(t);
        widgets::words(
            ui,
            Rect::from_center_size(pos2(x, line.center().y), vec2(60.0, line.height())),
            Align2::CENTER_CENTER,
            &format!("{t:.2}"),
            text::small(),
            colour::TEXT_FAINT,
        );
    }
    painter.rect_filled(track, size::radius::SMALL, colour::CARD);
    widgets::words(
        ui,
        Rect::from_min_size(track.min + vec2(size::GAP, 0.0), vec2(60.0, track.height())),
        Align2::LEFT_CENTER,
        "Poses",
        text::small(),
        colour::TEXT_LABEL,
    );
    for t in &poses {
        let spot = pos2(x_of(*t), track.center().y);
        let r = 5.0;
        let on = (t - page.moment).abs() < 0.001;
        painter.add(egui::Shape::convex_polygon(
            vec![
                spot - vec2(0.0, r),
                spot + vec2(r, 0.0),
                spot + vec2(0.0, r),
                spot - vec2(r, 0.0),
            ],
            if on {
                colour::ACCENT
            } else {
                colour::KIND_SKELETON
            },
            egui::Stroke::NONE,
        ));
    }
    let x = x_of(page.moment);
    painter.vline(
        x,
        line.top()..=track.bottom(),
        egui::Stroke::new(size::LINE * 1.5, colour::ACCENT),
    );
    let time_room = Rect::from_min_max(
        pos2(line.left() - POSE_REACH, line.top()),
        pos2(line.right() + POSE_REACH, track.bottom()),
    );
    let response = ui.interact(
        time_room,
        ui.id().with("bone clip time"),
        Sense::click_and_drag(),
    );
    let near_pose = |pointer: Pos2| {
        poses
            .iter()
            .copied()
            .map(|t| (t, (x_of(t) - pointer.x).abs()))
            .filter(|(_, far)| *far <= POSE_REACH)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(t, _)| t)
    };
    let time_at = |pointer: Pos2| {
        let share = ((pointer.x - line.left()) / line.width().max(1.0)).clamp(0.0, 1.0);
        (share * length * 100.0).round() / 100.0
    };
    // A drag that starts on a pose's diamond moves the pose in time.
    let held_id = response.id.with("pose held");
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(pressed) = ui.input(|i| i.pointer.press_origin())
        && let Some(t) = near_pose(pressed)
    {
        ui.memory_mut(|m| m.data.insert_temp(held_id, t));
    }
    let held = ui.memory(|m| m.data.get_temp::<f32>(held_id));
    if let Some(was) = held {
        if let Some(pointer) = response.interact_pointer_pos() {
            let now = time_at(pointer);
            let poses_now = &mut page.skeleton.clips[at].poses;
            let taken = poses_now
                .iter()
                .any(|p| (p.at - now).abs() < 0.001 && (p.at - was).abs() > 0.001);
            if !taken && let Some(pose) = poses_now.iter_mut().find(|p| (p.at - was).abs() < 0.001)
            {
                pose.at = now;
                ui.memory_mut(|m| m.data.insert_temp(held_id, now));
                page.playing = false;
                page.go_to(now);
            }
        }
        if response.drag_stopped() {
            ui.memory_mut(|m| m.data.remove::<f32>(held_id));
            page.skeleton.clips[at]
                .poses
                .sort_by(|a, b| a.at.total_cmp(&b.at));
        }
    } else if (response.clicked() || response.dragged_by(egui::PointerButton::Primary))
        && let Some(pointer) = response.interact_pointer_pos()
    {
        page.playing = false;
        let t = near_pose(pointer).unwrap_or_else(|| time_at(pointer));
        page.go_to(t);
    }
    if response.secondary_clicked()
        && let Some(pointer) = response.interact_pointer_pos()
        && let Some(t) = near_pose(pointer)
    {
        page.skeleton.clips[at]
            .poses
            .retain(|p| (p.at - t).abs() > 0.001);
    }
    let mut words = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(
        pos2(room.left(), track.bottom() + size::GAP),
        room.max,
    )));
    let tip = if page.posing.is_empty() {
        "Turn bones in the drawing at a moment, and press Key: a pose. Between poses, bones turn smoothly. Drag a pose to move it in time; right-click it to remove it."
    } else {
        "Turned and not keyed yet: press Key to keep this pose, or pick another moment to let it go."
    };
    fields::tip_line(&mut words, tip);
}

/// The clip's ⋯ menu: its name, typed in, and removing it.
fn clip_menu(ui: &mut Ui, page: &mut OpenSkeleton, at: usize) {
    let button = fields::icon_button(ui, Icon::More, "The animation's menu");
    let was = page.skeleton.clips[at].name.clone();
    let mut remove = false;
    egui::Popup::menu(&button)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_min_width(220.0);
            let typed = page.clip_typed.get_or_insert_with(|| was.clone());
            let field = fields::text_box(ui, "Animation's name", typed, "Walk", f32::INFINITY);
            let wanted = typed.trim().to_string();
            let why = if wanted == was {
                None
            } else if page.skeleton.find_clip(&wanted).is_some() {
                Some(format!("There's an animation called {wanted} already."))
            } else if !game::bridge::usable_action(&wanted) {
                Some("Use letters, digits and _, starting with a letter.".to_string())
            } else {
                None
            };
            if let Some(why) = &why {
                ui.colored_label(colour::ERROR_TEXT, why);
            }
            if field.lost_focus() {
                if why.is_none() {
                    page.skeleton.clips[at].name = wanted;
                }
                page.clip_typed = None;
            }
            widgets::menu_line(ui);
            if widgets::menu_row(ui, "Remove the animation", "").clicked() {
                remove = true;
                ui.close();
            }
        });
    if remove {
        page.skeleton.clips.remove(at);
        page.clip = None;
        page.playing = false;
        page.posing.clear();
        page.clip_typed = None;
    }
}

/// A grip drawn at `spot`: a green cross in a ring, named when its bone
/// is picked.
fn grip_cross(ui: &Ui, painter: &egui::Painter, spot: Pos2, held: &str, picked: bool) {
    let ink = egui::Stroke::new(size::LINE * 1.5, colour::COLLIDER);
    let r = HANDLE * 0.8;
    painter.circle_stroke(spot, r, ink);
    painter.hline((spot.x - r * 1.4)..=(spot.x + r * 1.4), spot.y, ink);
    painter.vline(spot.x, (spot.y - r * 1.4)..=(spot.y + r * 1.4), ink);
    if picked {
        let room = Rect::from_min_size(spot + vec2(r * 2.0, -r * 2.0), vec2(200.0, r * 2.0));
        widgets::words(
            ui,
            room,
            Align2::LEFT_CENTER,
            &format!("grip on {held}"),
            text::row(),
            colour::COLLIDER,
        );
    }
}

/// A bone drawn from `start` to `end`: a narrow wedge with a ring at its
/// joint, in the skeleton's colour, or the accent when picked.
fn draw_bone(painter: &egui::Painter, start: Pos2, end: Pos2, picked: bool, hovered: bool) {
    let ink = if picked {
        colour::ACCENT
    } else if hovered {
        // Under the pointer: lit, so it's clear what a click picks.
        crate::ui::theme::mix(colour::KIND_SKELETON, colour::TEXT_EMPHASIS, 0.5)
    } else {
        colour::KIND_SKELETON
    };
    let along = end - start;
    let length = along.length();
    if length > 1.0 {
        let side = vec2(-along.y, along.x) / length * (length * 0.12).clamp(2.0, 6.0);
        let shoulder = start + along * 0.15;
        painter.add(egui::Shape::convex_polygon(
            vec![start, shoulder + side, end, shoulder - side],
            ink.gamma_multiply(0.35),
            egui::Stroke::new(size::LINE, ink),
        ));
    }
    painter.circle_stroke(start, 3.0, egui::Stroke::new(size::LINE, ink));
}

/// The turn that points the bone at `index` at `point`, from its
/// parent's way, in whole degrees.
fn turn_toward(skeleton: &Skeleton, posed: &[Placed], index: usize, point: [f32; 2]) -> f32 {
    let Some(placed) = posed.get(index) else {
        return skeleton.bones[index].turn;
    };
    let way = (point[1] - placed.start[1])
        .atan2(point[0] - placed.start[0])
        .to_degrees();
    let parent_way = skeleton.bones[index]
        .parent
        .as_deref()
        .and_then(|p| skeleton.find(p))
        .and_then(|p| posed.get(p))
        .map_or(0.0, |p| p.angle);
    let turn = (way - parent_way).round();
    (turn + 180.0).rem_euclid(360.0) - 180.0
}

/// Moves the joint of the bone at `index` to `point`, kept in its
/// parent's way, on whole pixels.
fn move_joint(skeleton: &mut Skeleton, posed: &[Placed], index: usize, point: [f32; 2]) {
    let bone = &skeleton.bones[index];
    let (origin, way) = match bone
        .parent
        .as_deref()
        .and_then(|p| skeleton.find(p))
        .and_then(|p| posed.get(p))
    {
        Some(parent) => (parent.start, parent.angle),
        None => ([0.0, 0.0], 0.0),
    };
    let off = skeletons::turned([point[0] - origin[0], point[1] - origin[1]], -way);
    skeleton.bones[index].joint = [off[0].round(), off[1].round()];
}

/// The picked bone's card: its name, what it hangs from, its joint,
/// length and turn, its picture, piece and pin, and what it's drawn in
/// front of; its ⋯ menu removes it (its children hang on its parent).
fn bone_card(
    ui: &mut Ui,
    page: &mut OpenSkeleton,
    pictures: &[(String, String)],
    pieces: &[String],
) {
    let Some(at) = page.picked.filter(|at| *at < page.skeleton.bones.len()) else {
        widgets::sentence(
            ui,
            "Pick a bone in the list or on the drawing, or add one with + Bone. Drag a picked bone's end to turn it, its joint to move it. A hand's bone can reach for a grip on another bone, its arm following it. Pictures stand as drawn here, with the bones laid over them; game code turns them with their bones.",
        );
        return;
    };
    let names: Vec<String> = page.skeleton.bones.iter().map(|b| b.name.clone()).collect();
    // Bones it may hang from: not itself, nor any below it.
    let parents: Vec<String> = (0..names.len())
        .filter(|other| !page.skeleton.is_below(*other, at))
        .map(|other| names[other].clone())
        .collect();
    let mut remove = false;
    let mut renamed = None;
    let mut drawn_after: Option<Option<usize>> = None;
    let title = names[at].clone();
    fields::card_with_menu(
        ui,
        &title,
        |ui| {
            if widgets::menu_row(ui, "Remove the bone", "Delete").clicked() {
                remove = true;
                ui.close();
            }
        },
        |ui| {
            let (mut typed, mut why) = page.typed.take().unwrap_or_else(|| (title.clone(), None));
            let done = fields::row(ui, "Name", |ui| {
                let field = fields::text_box(ui, "Bone's name", &mut typed, "Gun", f32::INFINITY);
                if field.changed() {
                    why = if typed.trim() == title {
                        None
                    } else {
                        bone_name_trouble(&page.skeleton, at, &typed)
                    };
                }
                field.lost_focus()
            });
            if let Some(why) = &why {
                ui.colored_label(colour::ERROR_TEXT, why);
            }
            if done {
                if why.is_none() && typed.trim() != title {
                    renamed = Some(typed.trim().to_string());
                }
            } else {
                page.typed = Some((typed, why));
            }
            let bone = &mut page.skeleton.bones[at];
            fields::row(ui, "Parent", |ui| {
                let mut words: Vec<&str> = vec!["The entity"];
                words.extend(parents.iter().map(String::as_str));
                let now = bone
                    .parent
                    .as_ref()
                    .and_then(|p| parents.iter().position(|n| n == p))
                    .map_or(0, |at| at + 1);
                let mut chosen = now;
                if fields::dropdown(ui, "Parent", &mut chosen, &words, f32::INFINITY)
                    && chosen != now
                {
                    bone.parent = chosen.checked_sub(1).map(|p| parents[p].clone());
                }
            });
            let far = f64::from(skeletons::FURTHEST);
            let pixels = Number::whole(-far, far).unit(" px");
            fields::row(ui, "Joint", |ui| {
                let width = fields::share_of(ui, 2);
                fields::number_box(
                    ui,
                    "Joint across",
                    &mut bone.joint[0],
                    &pixels.clone().on(Axis::X),
                    width,
                );
                fields::number_box(
                    ui,
                    "Joint up",
                    &mut bone.joint[1],
                    &pixels.clone().on(Axis::Y),
                    width,
                );
            });
            fields::row(ui, "Length", |ui| {
                let number = Number::whole(0.0, far).unit(" px");
                fields::number_box(ui, "Length", &mut bone.length, &number, f32::INFINITY);
            });
            fields::row(ui, "Turn", |ui| {
                let number = Number {
                    range: -360.0..=360.0,
                    decimals: 1,
                    speed: 0.5,
                    ..Number::default()
                }
                .unit("°");
                fields::number_box(ui, "Turn", &mut bone.turn, &number, f32::INFINITY);
            });
            fields::row(ui, "Picture", |ui| {
                let mut chosen = pictures
                    .iter()
                    .position(|(key, _)| *key == bone.picture)
                    .unwrap_or(0);
                let words: Vec<&str> = pictures.iter().map(|(_, name)| name.as_str()).collect();
                if fields::dropdown(ui, "Picture", &mut chosen, &words, f32::INFINITY)
                    && let Some((key, _)) = pictures.get(chosen)
                {
                    bone.picture = if key == game::world::NO_PICTURE {
                        String::new()
                    } else {
                        key.clone()
                    };
                    bone.piece = None;
                }
            });
            if !pieces.is_empty() || bone.piece.is_some() {
                fields::row(ui, "Piece", |ui| {
                    let (names, mut chosen) = piece_names(pieces, bone.piece.as_deref());
                    if fields::dropdown(ui, "Piece", &mut chosen, &names, f32::INFINITY)
                        && let Some(now) = chosen_piece(pieces, bone.piece.as_deref(), chosen)
                    {
                        bone.piece = now;
                    }
                });
            }
            fields::row(ui, "Pin", |ui| {
                let width = fields::share_of(ui, 2);
                let number = Number::whole(-far, far).unit(" px");
                fields::number_box(
                    ui,
                    "Pin across",
                    &mut bone.pin[0],
                    &number.clone().on(Axis::X),
                    width,
                );
                fields::number_box(ui, "Pin down", &mut bone.pin[1], &number.on(Axis::Y), width);
            });
            fields::tip_line(
                ui,
                "The pin is the picture's pixel that sits on the joint, from its top left.",
            );
            loose_rows(ui, &mut page.skeleton.bones[at]);
            reach_rows(ui, &mut page.skeleton, at, &names);
            fields::row(ui, "Drawn", |ui| {
                let mut words: Vec<String> = vec!["Behind the rest".to_string()];
                let others: Vec<usize> = (0..names.len()).filter(|o| *o != at).collect();
                words.extend(others.iter().map(|o| format!("In front of {}", names[*o])));
                let now = at
                    .checked_sub(1)
                    .and_then(|before| others.iter().position(|o| *o == before))
                    .map_or(0, |p| p + 1);
                let mut chosen = now;
                let shown: Vec<&str> = words.iter().map(String::as_str).collect();
                if fields::dropdown(ui, "Drawn", &mut chosen, &shown, f32::INFINITY)
                    && chosen != now
                {
                    drawn_after = Some(chosen.checked_sub(1).map(|p| others[p]));
                }
            });
        },
    );
    if let Some(name) = renamed {
        rename_bone(page, at, &name);
    }
    if let Some(after) = drawn_after {
        let bone = page.skeleton.bones.remove(at);
        let place = after.map_or(0, |o| if o > at { o } else { o + 1 });
        page.skeleton.bones.insert(place, bone);
        page.picked = Some(place);
    }
    if remove || widgets::delete_pressed(ui) {
        remove_bone(page, at);
    }
}

/// The bones the bone at `at` may reach for: none that turn with the
/// arm that reaches (it and its parent, and all below them).
fn reachable(skeleton: &Skeleton, at: usize) -> Vec<usize> {
    let turning = skeleton.bones[at]
        .parent
        .as_deref()
        .and_then(|p| skeleton.find(p))
        .unwrap_or(at);
    (0..skeleton.bones.len())
        .filter(|other| !skeleton.is_below(*other, turning))
        .collect()
}

/// The rows for how a bone goes when it isn't only animated: how much it
/// jiggles, and how it bends and how thick it is once it's limp.
fn loose_rows(ui: &mut Ui, bone: &mut skeletons::Bone) {
    fields::group_heading(ui, "Loose");
    fields::row(ui, "Jiggles", |ui| {
        let number = Number {
            range: 0.0..=1.0,
            decimals: 2,
            speed: 0.01,
            ..Number::default()
        };
        fields::number_box(ui, "Jiggles", &mut bone.jiggles, &number, f32::INFINITY);
    });
    fields::row(ui, "Limp, bends", |ui| {
        let bends = game::limp::BENDS;
        let mut now = bone.bends.unwrap_or([-bends, bends]);
        let width = fields::share_of(ui, 2);
        let number = Number {
            range: -180.0..=180.0,
            decimals: 0,
            speed: 0.5,
            ..Number::default()
        }
        .unit("°");
        let least = fields::number_box(ui, "Bends least", &mut now[0], &number, width);
        let most = fields::number_box(ui, "Bends most", &mut now[1], &number, width);
        if least.changed() || most.changed() {
            bone.bends = (now != [-bends, bends]).then_some(now);
        }
    });
    fields::row(ui, "Limp, thick", |ui| {
        let mut now = bone
            .thick
            .unwrap_or(bone.length * game::limp::THICK)
            .max(1.0);
        let number = Number {
            range: 1.0..=1_000.0,
            decimals: 1,
            speed: 0.1,
            ..Number::default()
        }
        .unit(" px");
        if fields::number_box(ui, "Thick when limp", &mut now, &number, f32::INFINITY).changed() {
            bone.thick = Some(now);
        }
    });
    fields::tip_line(
        ui,
        "Jiggling is for a tail or hair: 0 not at all, 1 loosely. Bends are from how the bone's drawn here, once game code has it go limp.",
    );
}

/// The picked bone's reaching: what it reaches for (or nothing), and
/// while it reaches, its grip on that bone and which way its elbow bends,
/// with a line saying what turns.
fn reach_rows(ui: &mut Ui, skeleton: &mut Skeleton, at: usize, names: &[String]) {
    let choices = reachable(skeleton, at);
    let parent = skeleton.bones[at].parent.clone();
    let bone = &mut skeleton.bones[at];
    fields::row(ui, "Reaches for", |ui| {
        let mut words: Vec<&str> = vec!["Nothing"];
        words.extend(choices.iter().map(|c| names[*c].as_str()));
        let now = bone
            .reach
            .as_ref()
            .and_then(|r| choices.iter().position(|c| names[*c] == r.bone))
            .map_or(0, |p| p + 1);
        let mut chosen = now;
        if fields::dropdown(ui, "Reaches for", &mut chosen, &words, f32::INFINITY) && chosen != now
        {
            bone.reach = chosen.checked_sub(1).map(|c| Reach {
                bone: names[choices[c]].clone(),
                grip: bone.reach.as_ref().map_or([0.0, 0.0], |r| r.grip),
                bend: bone.reach.as_ref().map_or(Bend::Down, |r| r.bend),
            });
        }
    });
    let Some(reach) = &mut bone.reach else {
        return;
    };
    let far = f64::from(skeletons::FURTHEST);
    let number = Number::whole(-far, far).unit(" px");
    fields::row(ui, "Grip", |ui| {
        let width = fields::share_of(ui, 2);
        fields::number_box(
            ui,
            "Grip along",
            &mut reach.grip[0],
            &number.clone().on(Axis::X),
            width,
        );
        fields::number_box(
            ui,
            "Grip across",
            &mut reach.grip[1],
            &number.clone().on(Axis::Y),
            width,
        );
    });
    if parent.is_some() {
        fields::row(ui, "Elbow", |ui| {
            let words = ["Bends up", "Bends down"];
            let mut chosen = usize::from(reach.bend == Bend::Down);
            if fields::dropdown(ui, "Elbow", &mut chosen, &words, f32::INFINITY) {
                reach.bend = if chosen == 0 { Bend::Up } else { Bend::Down };
            }
        });
    }
    let tip = match &parent {
        Some(up) => format!(
            "This bone and {up} turn so its end reaches the grip, wherever {} points.",
            reach.bone
        ),
        None => format!(
            "This bone turns to point at the grip, wherever {} points.",
            reach.bone
        ),
    };
    fields::tip_line(ui, &tip);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bone(name: &str, parent: Option<&str>) -> Bone {
        Bone {
            parent: parent.map(str::to_string),
            ..Bone::new(name, None)
        }
    }

    #[test]
    fn the_tree_lists_parents_before_their_children() {
        let skeleton = Skeleton {
            clips: Vec::new(),
            bones: vec![
                bone("Arm", Some("Body")),
                bone("Body", None),
                bone("Hand", Some("Arm")),
                bone("Head", Some("Body")),
                bone("Lost", Some("Nobody")),
            ],
        };
        let names: Vec<(&str, usize)> = tree(&skeleton)
            .into_iter()
            .map(|(at, depth)| (skeleton.bones[at].name.as_str(), depth))
            .collect();
        assert_eq!(
            names,
            [
                ("Body", 0),
                ("Arm", 1),
                ("Hand", 2),
                ("Head", 1),
                ("Lost", 0)
            ]
        );
    }

    #[test]
    fn dragging_an_end_turns_a_bone_from_its_parents_way() {
        let body = Bone {
            length: 10.0,
            ..Bone::new("Body", None)
        };
        let arm = Bone::new("Arm", Some(&body));
        let mut skeleton = Skeleton {
            clips: Vec::new(),
            bones: vec![body, arm],
        };
        let posed = skeleton.rest();
        // The arm starts at the body's top, pointing up with it; dragged to
        // its right, it turns a quarter clockwise from the body's way.
        skeleton.bones[1].turn = turn_toward(&skeleton, &posed, 1, [5.0, 10.0]);
        assert_eq!(skeleton.bones[1].turn, -90.0);
    }

    #[test]
    fn a_bone_may_reach_only_for_bones_that_dont_turn_with_its_arm() {
        let skeleton = Skeleton {
            clips: Vec::new(),
            bones: vec![
                bone("Body", None),
                bone("Upper", Some("Body")),
                bone("Fore", Some("Upper")),
                bone("Gun", Some("Body")),
                bone("Hand", Some("Fore")),
            ],
        };
        // The forearm turns with the upper arm: neither, nor the hand
        // below them, can be held.
        let names: Vec<&str> = reachable(&skeleton, 2)
            .into_iter()
            .map(|at| skeleton.bones[at].name.as_str())
            .collect();
        assert_eq!(names, ["Body", "Gun"]);
    }

    fn page(skeleton: Skeleton) -> OpenSkeleton {
        OpenSkeleton {
            unsaved: false,
            path: String::new(),
            name: "Soldier".to_string(),
            skeleton,
            picked: None,
            typed: None,
            steps: Steps::default(),
            looking: None,
            look: crate::ui::look_around::Look::default(),
            dragging: None,
            clip: None,
            moment: 0.0,
            playing: false,
            posing: HashMap::new(),
            clip_typed: None,
            renaming: None,
            dragged: None,
        }
    }

    #[test]
    fn keying_keeps_every_bones_turn_shown_at_the_moment() {
        let mut clip = BoneClip::new("Walk");
        clip.key(Pose {
            at: 0.0,
            turns: [("Arm".to_string(), 10.0)].into(),
        });
        let mut page = page(Skeleton {
            bones: vec![bone("Body", None), bone("Arm", Some("Body"))],
            clips: vec![clip],
        });
        // Its own pose shows the file's turns, with no clip.
        assert!(page.shown_turns().is_empty());
        page.clip = Some(0);
        page.go_to(0.5);
        page.posing.insert("Arm".to_string(), 40.0);
        assert_eq!(page.shown_turns()["Arm"], 40.0);
        page.key();
        let poses = &page.skeleton.clips[0].poses;
        assert_eq!(poses.len(), 2);
        assert_eq!(poses[1].at, 0.5);
        assert_eq!(poses[1].turns["Arm"], 40.0);
        // The body isn't turned by the clip: its file's turn is kept.
        assert_eq!(poses[1].turns["Body"], 90.0);
        assert!(page.posing.is_empty());
    }

    #[test]
    fn going_to_another_moment_lets_unkeyed_turns_go() {
        let mut page = page(Skeleton {
            bones: vec![bone("Body", None)],
            clips: vec![BoneClip::new("Walk")],
        });
        page.clip = Some(0);
        page.posing.insert("Body".to_string(), 5.0);
        page.go_to(0.0);
        assert_eq!(page.posing.len(), 1);
        page.go_to(0.2);
        assert!(page.posing.is_empty());
    }

    #[test]
    fn a_grip_s_cross_drags_the_grip_along_the_bone_it_holds() {
        use crate::ui::test_window::{Window, press, release};
        let body = Bone {
            length: 40.0,
            ..Bone::new("Body", None)
        };
        let mut hand = Bone::new("Hand", Some(&body));
        hand.reach = Some(game::skeletons::Reach {
            bone: "Body".to_string(),
            grip: [10.0, 0.0],
            bend: game::skeletons::Bend::default(),
        });
        let mut window = Window::high(500.0);
        let page = std::cell::RefCell::new(page(Skeleton {
            bones: vec![body, hand],
            clips: Vec::new(),
        }));
        let area = std::cell::Cell::new(Rect::NOTHING);
        let mut draw = |ui: &mut Ui| {
            let room = ui.max_rect();
            area.set(room);
            drawing(ui, room, &mut page.borrow_mut(), &BonePictures::new());
        };
        window.frame(vec![], &mut draw);
        // Where the grip is drawn, as the drawing places it.
        let spot = {
            let page = page.borrow();
            let room = area.get().shrink(size::CARD_GAP * 2.0);
            let (centre, zoom) = page.looking.unwrap();
            let posed = page.skeleton.pose(&page.shown_turns());
            on_screen(room, centre, zoom, page.skeleton.grip(1, &posed).unwrap())
        };
        // The body points up, so up the screen is along it.
        let to = spot - vec2(0.0, 40.0);
        window.frame(press(spot), &mut draw);
        window.frame(
            vec![egui::Event::PointerMoved(spot - vec2(0.0, 20.0))],
            &mut draw,
        );
        window.frame(vec![egui::Event::PointerMoved(to)], &mut draw);
        window.frame(release(to), &mut draw);
        let page = page.borrow();
        let grip = page.skeleton.bones[1].reach.as_ref().unwrap().grip;
        assert!(grip[0] > 10.0, "moved along the body: {grip:?}");
        assert_eq!(page.picked, Some(1), "the hand is picked");
    }

    fn three_bones() -> OpenSkeleton {
        let body = Bone::new("Body", None);
        let arm = Bone::new("Arm", Some(&body));
        let hand = Bone::new("Hand", Some(&arm));
        page(Skeleton {
            bones: vec![body, arm, hand],
            clips: Vec::new(),
        })
    }

    #[test]
    fn the_bone_list_renames_duplicates_deletes_and_hangs_bones() {
        let mut page = three_bones();
        // Renamed: what hangs from it follows.
        assert!(bone_name_trouble(&page.skeleton, 1, "Body").is_some());
        assert!(bone_name_trouble(&page.skeleton, 1, "2arm").is_some());
        assert_eq!(bone_name_trouble(&page.skeleton, 1, "Arm"), None);
        rename_bone(&mut page, 1, "Sleeve");
        assert_eq!(page.skeleton.bones[2].parent.as_deref(), Some("Sleeve"));
        // Duplicated beside it, hanging where it hangs.
        duplicate_bone(&mut page, 1);
        assert_eq!(page.skeleton.bones.len(), 4);
        assert_eq!(page.picked, Some(2));
        assert_ne!(page.skeleton.bones[2].name, "Sleeve");
        assert_eq!(page.skeleton.bones[2].parent.as_deref(), Some("Body"));
        // Never hung on itself or below itself.
        hang_bone(&mut page, 0, Some(3));
        assert_eq!(page.skeleton.bones[0].parent, None);
        // The hand onto the copy, then onto the entity.
        hang_bone(&mut page, 3, Some(2));
        assert_eq!(
            page.skeleton.bones[3].parent.as_deref(),
            Some(page.skeleton.bones[2].name.as_str())
        );
        hang_bone(&mut page, 3, None);
        assert_eq!(page.skeleton.bones[3].parent, None);
        // Deleted: what hung from it hangs on its parent.
        hang_bone(&mut page, 3, Some(1));
        remove_bone(&mut page, 1);
        assert_eq!(page.skeleton.bones.len(), 3);
        assert_eq!(page.skeleton.bones[2].parent.as_deref(), Some("Body"));
    }

    #[test]
    fn a_bone_s_row_dragged_onto_another_hangs_it_there() {
        use crate::ui::test_window::{Window, press, release};
        let page = std::cell::RefCell::new(three_bones());
        let mut window = Window::high(400.0);
        let mut draw = |ui: &mut Ui| {
            let room = ui.max_rect();
            bone_list(ui, room, &mut page.borrow_mut());
        };
        window.frame(vec![], &mut draw);
        let hand = window.find("Hand").center();
        let body = window.find("Body").center();
        window.frame(press(hand), &mut draw);
        window.frame(
            vec![egui::Event::PointerMoved(hand - vec2(0.0, 10.0))],
            &mut draw,
        );
        window.frame(vec![egui::Event::PointerMoved(body)], &mut draw);
        window.frame(release(body), &mut draw);
        assert_eq!(
            page.borrow().skeleton.bones[2].parent.as_deref(),
            Some("Body")
        );
        assert_eq!(page.borrow().dragged, None);
    }

    #[test]
    fn dragging_a_joint_keeps_it_in_its_parents_way() {
        let body = Bone {
            length: 10.0,
            ..Bone::new("Body", None)
        };
        let arm = Bone::new("Arm", Some(&body));
        let mut skeleton = Skeleton {
            clips: Vec::new(),
            bones: vec![body, arm],
        };
        let posed = skeleton.rest();
        // The body points up: 3 to the right of its start is 3 down its
        // own across.
        move_joint(&mut skeleton, &posed, 1, [3.0, 4.0]);
        assert_eq!(skeleton.bones[1].joint, [4.0, -3.0]);
    }
}
