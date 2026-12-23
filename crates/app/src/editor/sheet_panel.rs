//! A sprite sheet's pieces in the bottom panel, in the Library's place
//! while the sheet is in front, as the mock-up has it: the sheet's tags
//! as chips over two halves, Cells (pieces the grid's cell size, or put
//! there by hand) on the left and Assets (any other size) on the right.
//! A click marks a piece as a click on the board does (Ctrl + click adds
//! or takes off), a double-click on its name renames it in place, a
//! double-click on its picture brings it into view, and a right-click
//! offers Rename, its tags, moving it to the other half and Take away. A
//! piece dragged onto the other half moves there. Folders, shared by both
//! halves (`sheet_folders.rs`), show first in each: a click opens one,
//! the ↑ tile goes back up, a right-click on one offers Rename and Delete
//! and on a half's empty room New folder, and a piece dragged onto a
//! folder goes in it. Only the rows in view are drawn, however many
//! pieces the sheet has.

use super::cut_picture::{Cutting, is_cell, pieces_of, set_name, take_marked};
use super::sheet_folders::{
    delete_folder, folder_of, new_folder, put_in_folder, rename_folder, subfolders,
};
use super::{Editor, piece_names};
use crate::library::Piece;
use crate::sheet::{ANIMATION_TAG, LONGEST_TAG, MOST_TAGS, PieceTag, SheetAnimation};
use crate::ui::fields::{self, Renamed};
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, Id, Rect, Sense, Ui, pos2, vec2};

/// A piece's tile: its picture's square and its name under it.
pub(super) const PICTURE: f32 = 44.0;
pub(super) const NAME_H: f32 = 16.0;
pub(super) const TILE_W: f32 = 56.0;
pub(super) const TILE_H: f32 = PICTURE + NAME_H + 4.0;

/// What the panel is doing between frames.
#[derive(Debug, Default)]
pub(super) struct PanelState {
    /// The tag whose pieces alone are shown, if one is chosen.
    filter: Option<String>,
    /// A piece being renamed in place: its box, the name typed, and
    /// whether it started this frame.
    renaming: Option<([u32; 4], String, bool)>,
    /// A tag being renamed in place: its place, the name typed, and
    /// whether it started this frame.
    tag_naming: Option<(usize, String, bool)>,
    /// The piece being dragged to the other half, by its box.
    dragging: Option<[u32; 4]>,
    /// Why the last rename wasn't kept.
    said: Option<String>,
    /// The folder open in both halves, by its path ("" the top).
    folder: String,
    /// A folder being renamed in place: its path, the name typed,
    /// whether it started this frame, and the half it's typed in (each
    /// half shows the folder).
    folder_naming: Option<(String, String, bool, Half)>,
}

impl PanelState {
    /// The folder open in the drawer, by its path ("" the top).
    pub(super) fn folder(&self) -> &str {
        &self.folder
    }
}

/// Which half a piece is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Half {
    Cells,
    Assets,
}

/// What a tile asked for this frame.
enum Asked {
    Nothing,
    Mark {
        rect: [u32; 4],
        add: bool,
    },
    Rename([u32; 4], String),
    GoTo([u32; 4]),
    Tag {
        rect: [u32; 4],
        tag: usize,
        on: bool,
    },
    Move([u32; 4], Half),
    TakeAway([u32; 4]),
    /// Open the folder at this path ("" the top).
    Open(String),
    /// A new folder, named in the half asked from.
    NewFolder(Half),
    RenameFolder(String, String),
    DeleteFolder(String),
    /// Put a piece (and the others marked with it) in a folder.
    ToFolder([u32; 4], String),
    /// Change animation `n` (open it in Properties).
    EditAnimation(usize),
    AnimationToFolder(usize, String),
    DeleteAnimation(usize),
}

/// What a half shows, in order: the way back up, its folders, its pieces.
enum Item<'a> {
    Up,
    Folder(&'a crate::sheet::PieceFolder),
    Piece(&'a Piece),
    Animation(usize, &'a SheetAnimation),
}

/// Puts the piece with box `rect` in `half`, sorted by hand only where its
/// size would put it in the other.
pub(super) fn move_to(cutting: &mut Cutting, rect: [u32; 4], cells: bool) {
    cutting.as_cells.remove(&rect);
    cutting.as_assets.remove(&rect);
    let natural = [rect[2], rect[3]] == cutting.grid.cell;
    match (cells, natural) {
        (true, false) => {
            cutting.as_cells.insert(rect);
        }
        (false, true) => {
            cutting.as_assets.insert(rect);
        }
        _ => {}
    }
}

/// Puts tag `tag` on the piece with box `rect`, or takes it off.
pub(super) fn set_tag(cutting: &mut Cutting, rect: [u32; 4], tag: usize, on: bool) {
    let Some(tag) = cutting.tags.get_mut(tag) else {
        return;
    };
    tag.pieces.retain(|r| *r != rect);
    if on {
        tag.pieces.push(rect);
    }
}

/// The pieces a right-click on the piece with box `rect` is for: every
/// marked piece when it's one of them, otherwise it alone.
pub(super) fn with_marked(cutting: &Cutting, rect: [u32; 4]) -> Vec<[u32; 4]> {
    if cutting.marked.contains(&rect) {
        cutting.marked.iter().copied().collect()
    } else {
        vec![rect]
    }
}

/// A new tag's name: Tag1, Tag2… the first not taken.
fn free_tag_name(tags: &[PieceTag]) -> String {
    (1..)
        .map(|n| format!("Tag{n}"))
        .find(|name| !tags.iter().any(|t| t.name == *name))
        .unwrap_or_default()
}

impl Editor {
    /// The open sheet's pieces, over `area` of the bottom panel.
    pub(super) fn sheet_pieces_panel(&mut self, ui: &mut Ui, area: Rect) {
        self.claim_keys(ui, area, super::commands::KeysOn::SheetBoard);
        let Some(page) = &mut self.sheet_page else {
            return;
        };
        let making = &mut page.making;
        let (Some(cutting), state) = (&mut page.cutting, &mut page.panel) else {
            widgets::words(
                ui,
                area,
                Align2::CENTER_CENTER,
                "This sheet's picture can't be read.",
                text::row(),
                colour::TEXT_META,
            );
            return;
        };
        let inner = area.shrink(size::GAP * 1.5);
        let chips_h = size::KEYCAP + size::GAP;
        let chips = Rect::from_min_size(inner.min, vec2(inner.width(), chips_h));
        tag_chips(ui, chips, cutting, state);
        let below = Rect::from_min_max(pos2(inner.left(), chips.bottom() + size::GAP), inner.max);
        let pieces = pieces_of(cutting);
        // A folder open that's gone (renamed, deleted, undone): the top.
        if !state.folder.is_empty() && !cutting.folders.iter().any(|f| f.path == state.folder) {
            state.folder.clear();
        }
        let open = state.folder.clone();
        let shown: Vec<&Piece> = pieces
            .iter()
            .filter(|p| folder_of(cutting, p.rect()) == open)
            .filter(|p| match &state.filter {
                None => true,
                Some(name) => cutting
                    .tags
                    .iter()
                    .find(|t| t.name == *name)
                    .is_some_and(|t| t.pieces.contains(&p.rect())),
            })
            .collect();
        let only_animations = state.filter.as_deref() == Some(ANIMATION_TAG)
            && !cutting.tags.iter().any(|t| t.name == ANIMATION_TAG);
        let shown: Vec<&Piece> = if only_animations { Vec::new() } else { shown };
        let (cells, assets): (Vec<&Piece>, Vec<&Piece>) =
            shown.into_iter().partition(|p| is_cell(cutting, p));
        // The animations in the folder, in the half of their first frame.
        let animations: Vec<(usize, &SheetAnimation, bool)> = cutting
            .animations
            .iter()
            .enumerate()
            .filter(|(_, a)| a.folder == open)
            .filter(|_| state.filter.is_none() || state.filter.as_deref() == Some(ANIMATION_TAG))
            .map(|(n, a)| {
                let cell = a
                    .frames
                    .first()
                    .and_then(|r| pieces.iter().find(|p| p.rect() == *r))
                    .is_none_or(|p| is_cell(cutting, p));
                (n, a, cell)
            })
            .collect();
        let middle = below.center().x;
        let left = Rect::from_min_max(below.min, pos2(middle - size::GAP, below.bottom()));
        let right = Rect::from_min_max(pos2(middle + size::GAP, below.top()), below.max);
        ui.painter().vline(
            middle,
            below.y_range(),
            egui::Stroke::new(size::LINE, colour::LINE),
        );
        let [cw, ch] = cutting.grid.cell;
        let place = if open.is_empty() {
            String::new()
        } else {
            format!(" · {}", open.replace('/', " › "))
        };
        let mut asked = Vec::new();
        let mut targets = Vec::new();
        let folders = subfolders(cutting, &open);
        for (half, room, list, title) in [
            (
                Half::Cells,
                left,
                &cells,
                format!("Cells · {cw} × {ch}{place}  ({})", cells.len()),
            ),
            (
                Half::Assets,
                right,
                &assets,
                format!("Assets{place}  ({})", assets.len()),
            ),
        ] {
            let mut items: Vec<Item> = Vec::new();
            if !open.is_empty() {
                items.push(Item::Up);
            }
            items.extend(folders.iter().map(|f| Item::Folder(f)));
            items.extend(list.iter().map(|p| Item::Piece(p)));
            items.extend(
                animations
                    .iter()
                    .filter(|(_, _, cell)| *cell == (half == Half::Cells))
                    .map(|(n, a, _)| Item::Animation(*n, a)),
            );
            let (more, drop) = half_tiles(ui, room, half, &items, &title, cutting, state);
            asked.extend(more);
            targets.extend(drop);
        }
        // A piece dropped on a folder goes in it.
        if let Some(rect) = state.dragging
            && ui.input(|i| i.pointer.any_released())
            && let Some(at) = ui.input(|i| i.pointer.latest_pos())
            && let Some((_, path)) = targets.iter().find(|(r, _)| r.contains(at))
        {
            asked.push(Asked::ToFolder(rect, path.clone()));
            state.dragging = None;
        }
        // A piece dropped on the other half moves there.
        if let Some(rect) = state.dragging {
            if let Some(at) = ui.input(|i| i.pointer.latest_pos()) {
                let ghost = Rect::from_center_size(at, vec2(PICTURE, PICTURE));
                ui.painter().rect_stroke(
                    ghost,
                    egui::CornerRadius::same(size::radius::TAB),
                    egui::Stroke::new(size::LINE, colour::ACCENT),
                    egui::StrokeKind::Inside,
                );
                if ui.input(|i| i.pointer.any_released()) {
                    if left.contains(at) {
                        asked.push(Asked::Move(rect, Half::Cells));
                    } else if right.contains(at) {
                        asked.push(Asked::Move(rect, Half::Assets));
                    }
                    state.dragging = None;
                }
            }
            if !ui.input(|i| i.pointer.any_down()) {
                state.dragging = None;
            }
        }
        for ask in asked {
            match ask {
                Asked::Nothing => {}
                Asked::Mark { rect, add } => {
                    if add {
                        if !cutting.marked.remove(&rect) {
                            cutting.marked.insert(rect);
                        }
                    } else {
                        cutting.marked = std::iter::once(rect).collect();
                    }
                    cutting.picked_cell = (cutting.marked.len() == 1)
                        .then(|| cutting.marked.first().copied())
                        .flatten();
                }
                Asked::Rename(rect, name) => {
                    let others = pieces
                        .iter()
                        .filter(|p| p.rect() != rect)
                        .map(|p| p.name.as_str());
                    match piece_names::name_trouble(&name, others) {
                        Some(why) => state.said = Some(why),
                        None => {
                            set_name(cutting, rect, name);
                            state.said = None;
                        }
                    }
                }
                Asked::GoTo(rect) => cutting.go_to = Some(rect),
                // On a marked piece, a tag or a move is for every marked
                // piece.
                Asked::Tag { rect, tag, on } => {
                    for rect in with_marked(cutting, rect) {
                        set_tag(cutting, rect, tag, on);
                    }
                }
                Asked::Move(rect, half) => {
                    for rect in with_marked(cutting, rect) {
                        move_to(cutting, rect, half == Half::Cells);
                    }
                }
                Asked::TakeAway(rect) => {
                    if !cutting.marked.contains(&rect) {
                        cutting.marked = std::iter::once(rect).collect();
                    }
                    take_marked(cutting);
                }
                Asked::Open(path) => {
                    state.folder = path;
                    state.folder_naming = None;
                }
                Asked::NewFolder(half) => match new_folder(cutting, &open) {
                    Some(path) => {
                        let name = path.rsplit('/').next().unwrap_or(&path).to_string();
                        state.folder_naming = Some((path, name, true, half));
                    }
                    None => state.said = Some("A sheet holds at most 256 folders".to_string()),
                },
                Asked::RenameFolder(path, name) => match rename_folder(cutting, &path, &name) {
                    Ok(_) => state.said = None,
                    Err(why) => state.said = Some(why),
                },
                Asked::DeleteFolder(path) => delete_folder(cutting, &path),
                Asked::ToFolder(rect, path) => {
                    for rect in with_marked(cutting, rect) {
                        put_in_folder(cutting, rect, &path);
                    }
                }
                Asked::EditAnimation(n) => {
                    if let Some(animation) = cutting.animations.get(n) {
                        *making = Some(super::sheet_animation::Making::of(n, animation));
                    }
                }
                Asked::AnimationToFolder(n, path) => {
                    if let Some(animation) = cutting.animations.get_mut(n) {
                        animation.folder = path;
                    }
                }
                Asked::DeleteAnimation(n) => {
                    if n < cutting.animations.len() {
                        cutting.animations.remove(n);
                        *making = None;
                    }
                }
            }
        }
        if let Some(why) = &state.said {
            widgets::words(
                ui,
                Rect::from_min_max(pos2(inner.left(), inner.bottom() - 16.0), inner.max),
                Align2::LEFT_CENTER,
                why,
                text::small(),
                colour::ERROR,
            );
        }
    }
}

/// The sheet's tags as chips over the halves: All, each tag (a click shows
/// only its pieces, a double-click renames it, a right-click offers Rename
/// and Delete) and + Tag.
fn tag_chips(ui: &mut Ui, room: Rect, cutting: &mut Cutting, state: &mut PanelState) {
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(room)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    row.set_clip_rect(room);
    row.spacing_mut().item_spacing.x = size::GAP / 2.0;
    let (all, _) = widgets::tag_chip(&mut row, "All", false);
    paint_chosen(&row, all.rect, state.filter.is_none());
    if all.clicked() {
        state.filter = None;
    }
    let mut delete = None;
    for (n, tag) in cutting.tags.iter_mut().enumerate() {
        if let Some((at, typed, first)) = &mut state.tag_naming
            && *at == n
        {
            let width = 120.0_f32.min(row.available_width());
            let (rect, _) = row.allocate_exact_size(vec2(width, size::KEYCAP), Sense::hover());
            let id = Id::new(("sheet tag name", n));
            match fields::rename_in(&mut row, rect, id, &tag.name, typed, *first) {
                Renamed::Typing => *first = false,
                Renamed::Keep(name) => {
                    let name: String = name.chars().take(LONGEST_TAG).collect();
                    if state.filter.as_ref() == Some(&tag.name) {
                        state.filter = Some(name.clone());
                    }
                    tag.name = name;
                    state.tag_naming = None;
                }
                Renamed::Leave => state.tag_naming = None,
            }
            continue;
        }
        let (chip, _) = widgets::tag_chip(&mut row, &tag.name, false);
        let chosen = state.filter.as_ref() == Some(&tag.name);
        paint_chosen(&row, chip.rect, chosen);
        if chip.double_clicked() {
            state.tag_naming = Some((n, tag.name.clone(), true));
        } else if chip.clicked() {
            state.filter = (!chosen).then(|| tag.name.clone());
        }
        let count = tag.pieces.len();
        chip.on_hover_text(format!("{count} pieces"))
            .context_menu(|ui| {
                ui.set_width(size::FILE_MENU_W);
                if widgets::menu_row(ui, "Rename", "F2").clicked() {
                    state.tag_naming = Some((n, tag.name.clone(), true));
                    ui.close();
                }
                if widgets::menu_row(ui, "Delete", "").clicked() {
                    delete = Some(n);
                    ui.close();
                }
            });
    }
    if let Some(n) = delete {
        let gone = cutting.tags.remove(n);
        if state.filter.as_ref() == Some(&gone.name) {
            state.filter = None;
        }
    }
    // Animations are found by a tag of their own, while there are any.
    if !cutting.animations.is_empty() && !cutting.tags.iter().any(|t| t.name == ANIMATION_TAG) {
        let (chip, _) = widgets::tag_chip(&mut row, ANIMATION_TAG, false);
        let chosen = state.filter.as_deref() == Some(ANIMATION_TAG);
        paint_chosen(&row, chip.rect, chosen);
        if chip.on_hover_text("The sheet's tile animations").clicked() {
            state.filter = (!chosen).then(|| ANIMATION_TAG.to_string());
        }
    }
    if cutting.tags.len() < MOST_TAGS
        && widgets::dashed_button(&mut row, "+ Tag")
            .on_hover_text("A tag to sort pieces by: right-click a piece to put it on")
            .clicked()
    {
        let name = free_tag_name(&cutting.tags);
        cutting.tags.push(PieceTag {
            name: name.clone(),
            pieces: Vec::new(),
        });
        state.tag_naming = Some((cutting.tags.len() - 1, name, true));
    }
}

/// An accent ring round a chip that's chosen.
fn paint_chosen(ui: &Ui, rect: Rect, chosen: bool) {
    if chosen {
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(size::radius::TAB),
            egui::Stroke::new(size::LINE, colour::ACCENT),
            egui::StrokeKind::Inside,
        );
    }
}

/// One half's title and its items' tiles in rows (the way up, its
/// folders, its pieces), only the rows in view drawn; what they asked for,
/// and where a dragged piece can be dropped into a folder.
fn half_tiles(
    ui: &mut Ui,
    room: Rect,
    half: Half,
    items: &[Item],
    title: &str,
    cutting: &Cutting,
    state: &mut PanelState,
) -> (Vec<Asked>, Vec<(Rect, String)>) {
    let title_h = 18.0;
    widgets::words_cut(
        ui,
        Rect::from_min_size(room.min, vec2(room.width(), title_h)),
        Align2::LEFT_CENTER,
        title,
        text::small(),
        colour::TEXT_META,
    );
    let list = Rect::from_min_max(pos2(room.left(), room.top() + title_h), room.max);
    let mut asked = Vec::new();
    let mut targets = Vec::new();
    // A right-click on the half's empty room makes a folder.
    let room_click = ui.interact(
        list,
        Id::new(("sheet half room", half == Half::Cells)),
        Sense::click(),
    );
    room_click.context_menu(|ui| {
        ui.set_width(size::FILE_MENU_W);
        if widgets::menu_row(ui, "New folder", "").clicked() {
            asked.push(Asked::NewFolder(half));
            ui.close();
        }
    });
    if items.is_empty() {
        let none = match half {
            Half::Cells => "No pieces the grid's cell size here.",
            Half::Assets => "None here: New cell draws a piece of any size.",
        };
        widgets::words(
            ui,
            list,
            Align2::LEFT_TOP,
            none,
            text::small(),
            colour::TEXT_FAINT,
        );
        return (asked, targets);
    }
    let across = ((list.width() / TILE_W).floor() as usize).max(1);
    let rows = items.len().div_ceil(across);
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(list));
    inside.set_clip_rect(list);
    let size = [cutting.picture.width(), cutting.picture.height()];
    let texture = cutting.texture.id();
    egui::ScrollArea::vertical()
        .id_salt(("sheet half", half == Half::Cells))
        .auto_shrink([false, false])
        .show_rows(&mut inside, TILE_H, rows, |ui, seen| {
            for row in seen {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for item in items.iter().skip(row * across).take(across) {
                        match item {
                            Item::Piece(piece) => {
                                asked.push(piece_tile(ui, piece, texture, size, cutting, state));
                            }
                            Item::Animation(n, animation) => {
                                asked.push(animation_tile(
                                    ui, *n, animation, texture, size, cutting,
                                ));
                            }
                            Item::Up => {
                                let up = crate::sheet::parent_of(&state.folder).to_string();
                                let (tile, a) = folder_tile(ui, None, half, state);
                                asked.push(a);
                                targets.push((tile, up));
                            }
                            Item::Folder(folder) => {
                                let (tile, a) = folder_tile(ui, Some(folder), half, state);
                                asked.push(a);
                                targets.push((tile, folder.path.clone()));
                            }
                        }
                    }
                });
            }
        });
    (asked, targets)
}

/// An animation's tile: its frames playing, a small film mark, and its
/// name; a click opens it in Properties to change, a right-click offers
/// Edit, Move to folder and Delete.
fn animation_tile(
    ui: &mut Ui,
    n: usize,
    animation: &SheetAnimation,
    texture: egui::TextureId,
    size: [u32; 2],
    cutting: &Cutting,
) -> Asked {
    let (tile, response) = ui.allocate_exact_size(vec2(TILE_W, TILE_H), Sense::click());
    let picture = Rect::from_center_size(
        pos2(tile.center().x, tile.top() + 2.0 + PICTURE / 2.0),
        vec2(PICTURE, PICTURE),
    );
    widgets::tile_back(ui, picture, false, response.hovered());
    let count = animation.frames.len();
    if count > 0 {
        let now = ui.input(|i| i.time);
        let step = (now * f64::from(animation.speed)).floor().max(0.0) as usize;
        let at = animation.plays.frame(step, count);
        widgets::paint_piece(
            ui,
            picture.shrink(3.0),
            texture,
            size,
            animation.frames[at],
            false,
            false,
        );
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(50));
    }
    let mark = Rect::from_min_size(
        pos2(picture.right() - 15.0, picture.bottom() - 13.0),
        vec2(12.0, 10.0),
    );
    ui.painter().rect_filled(mark, 2.0, colour::ANIMATION);
    widgets::words_cut(
        ui,
        Rect::from_min_size(
            pos2(tile.left() + 2.0, picture.bottom() + 2.0),
            vec2(TILE_W - 4.0, NAME_H),
        ),
        Align2::CENTER_CENTER,
        &animation.name,
        text::small(),
        colour::TEXT_LABEL,
    );
    let mut asked = Asked::Nothing;
    let response = response.on_hover_text(format!(
        "{} · tile animation of {count} frames",
        animation.name
    ));
    if response.clicked() {
        asked = Asked::EditAnimation(n);
    }
    response.context_menu(|ui| {
        ui.set_width(size::FILE_MENU_W);
        ui.spacing_mut().item_spacing.y = 0.0;
        if widgets::menu_row(ui, "Edit tile animation", "").clicked() {
            asked = Asked::EditAnimation(n);
            ui.close();
        }
        if !cutting.folders.is_empty() {
            widgets::menu_line(ui);
            widgets::menu_heading(ui, "Move to folder");
            for path in std::iter::once("").chain(cutting.folders.iter().map(|f| f.path.as_str())) {
                let label = if path.is_empty() {
                    "The top".to_string()
                } else {
                    path.replace('/', " › ")
                };
                let row = ui.add_enabled_ui(path != animation.folder, |ui| {
                    widgets::menu_row(ui, &label, "")
                });
                if row.inner.clicked() {
                    asked = Asked::AnimationToFolder(n, path.to_string());
                    ui.close();
                }
            }
        }
        widgets::menu_line(ui);
        if widgets::menu_row(ui, "Delete", "").clicked() {
            asked = Asked::DeleteAnimation(n);
            ui.close();
        }
    });
    asked
}

/// A folder's tile (or, for none, the way back up): a folder's picture and
/// its name, renamed in place; a click opens it, a right-click offers
/// Rename and Delete. Its place, and what it asked for.
fn folder_tile(
    ui: &mut Ui,
    folder: Option<&crate::sheet::PieceFolder>,
    half: Half,
    state: &mut PanelState,
) -> (Rect, Asked) {
    let (tile, response) = ui.allocate_exact_size(vec2(TILE_W, TILE_H), Sense::click());
    let picture = Rect::from_center_size(
        pos2(tile.center().x, tile.top() + 2.0 + PICTURE / 2.0),
        vec2(PICTURE, PICTURE),
    );
    let dropping = state.dragging.is_some() && response.contains_pointer();
    widgets::tile_back(ui, picture, dropping, response.hovered());
    let icon = if folder.is_some() {
        crate::ui::icons::Icon::Library
    } else {
        crate::ui::icons::Icon::ChevronUp
    };
    crate::ui::icons::icon(
        ui.painter(),
        Rect::from_center_size(picture.center(), vec2(PICTURE * 0.5, PICTURE * 0.5)),
        icon,
        colour::KIND_FOLDER,
    );
    let name_at = Rect::from_min_size(
        pos2(tile.left() + 2.0, picture.bottom() + 2.0),
        vec2(TILE_W - 4.0, NAME_H),
    );
    let Some(folder) = folder else {
        widgets::words_cut(
            ui,
            name_at,
            Align2::CENTER_CENTER,
            "Up",
            text::small(),
            colour::TEXT_LABEL,
        );
        let up = crate::sheet::parent_of(&state.folder).to_string();
        let asked = if response.on_hover_text("Back up a folder").clicked() {
            Asked::Open(up)
        } else {
            Asked::Nothing
        };
        return (tile, asked);
    };
    let mut asked = Asked::Nothing;
    if let Some((at, typed, first, typed_in)) = &mut state.folder_naming
        && *at == folder.path
        && *typed_in == half
    {
        let id = Id::new(("sheet folder name", &folder.path, half == Half::Cells));
        match fields::rename_in(ui, name_at, id, folder.name(), typed, *first) {
            Renamed::Typing => *first = false,
            Renamed::Keep(name) => {
                state.folder_naming = None;
                return (tile, Asked::RenameFolder(folder.path.clone(), name));
            }
            Renamed::Leave => state.folder_naming = None,
        }
    } else {
        widgets::words_cut(
            ui,
            name_at,
            Align2::CENTER_CENTER,
            folder.name(),
            text::small(),
            colour::TEXT_LABEL,
        );
    }
    let count = folder.pieces.len();
    let response = response.on_hover_text(format!("{} · {count} pieces", folder.name()));
    if response.clicked() {
        asked = Asked::Open(folder.path.clone());
    }
    response.context_menu(|ui| {
        ui.set_width(size::FILE_MENU_W);
        ui.spacing_mut().item_spacing.y = 0.0;
        if widgets::menu_row(ui, "Open", "").clicked() {
            asked = Asked::Open(folder.path.clone());
            ui.close();
        }
        if widgets::menu_row(ui, "Rename", "").clicked() {
            state.folder_naming =
                Some((folder.path.clone(), folder.name().to_string(), true, half));
            ui.close();
        }
        widgets::menu_line(ui);
        if widgets::menu_row(ui, "Delete", "").clicked() {
            asked = Asked::DeleteFolder(folder.path.clone());
            ui.close();
        }
        widgets::sentence(ui, "Deleting keeps its pieces: they move up a folder.");
    });
    (tile, asked)
}

/// One piece's tile: its picture, marked as the board marks it, and its
/// name under it, renamed in place; what it asked for.
fn piece_tile(
    ui: &mut Ui,
    piece: &Piece,
    texture: egui::TextureId,
    size: [u32; 2],
    cutting: &Cutting,
    state: &mut PanelState,
) -> Asked {
    let rect = piece.rect();
    let (tile, response) = ui.allocate_exact_size(vec2(TILE_W, TILE_H), Sense::click_and_drag());
    let picture = Rect::from_center_size(
        pos2(tile.center().x, tile.top() + 2.0 + PICTURE / 2.0),
        vec2(PICTURE, PICTURE),
    );
    let marked = cutting.marked.contains(&rect);
    widgets::tile_back(ui, picture, marked, response.hovered());
    widgets::paint_piece(ui, picture.shrink(3.0), texture, size, rect, false, false);
    let name_at = Rect::from_min_size(
        pos2(tile.left() + 2.0, picture.bottom() + 2.0),
        vec2(TILE_W - 4.0, NAME_H),
    );
    let mut asked = Asked::Nothing;
    if let Some((at, typed, first)) = &mut state.renaming
        && *at == rect
    {
        let id = Id::new(("sheet piece name", rect));
        match fields::rename_in(ui, name_at, id, &piece.name, typed, *first) {
            Renamed::Typing => *first = false,
            Renamed::Keep(name) => {
                state.renaming = None;
                return Asked::Rename(rect, name);
            }
            Renamed::Leave => state.renaming = None,
        }
    } else {
        widgets::words_cut(
            ui,
            name_at,
            Align2::CENTER_CENTER,
            &piece.name,
            text::small(),
            if marked {
                colour::TEXT_PRIMARY
            } else {
                colour::TEXT_LABEL
            },
        );
    }
    let on_name = response
        .interact_pointer_pos()
        .is_some_and(|at| at.y > picture.bottom());
    if response.double_clicked() {
        if on_name {
            state.renaming = Some((rect, piece.name.clone(), true));
        } else {
            asked = Asked::GoTo(rect);
        }
    } else if response.clicked() {
        let add = ui.input(|i| i.modifiers.command);
        asked = Asked::Mark { rect, add };
    }
    if response.drag_started_by(egui::PointerButton::Primary) {
        state.dragging = Some(rect);
    }
    if ui.input(|i| i.key_pressed(egui::Key::F2))
        && cutting.picked_cell == Some(rect)
        && state.renaming.is_none()
        && !ui.ctx().text_edit_focused()
    {
        state.renaming = Some((rect, piece.name.clone(), true));
    }
    let tags: Vec<(usize, String, bool)> = cutting
        .tags
        .iter()
        .enumerate()
        .map(|(n, t)| (n, t.name.clone(), t.pieces.contains(&rect)))
        .collect();
    let cell = is_cell(cutting, piece);
    response
        .on_hover_text(format!("{} · {} × {} px", piece.name, piece.w, piece.h))
        .context_menu(|ui| {
            ui.set_width(size::FILE_MENU_W);
            ui.spacing_mut().item_spacing.y = 0.0;
            if widgets::menu_row(ui, "Rename", "F2").clicked() {
                state.renaming = Some((rect, piece.name.clone(), true));
                ui.close();
            }
            if widgets::menu_row(ui, "Show it in the sheet", "").clicked() {
                asked = Asked::GoTo(rect);
                ui.close();
            }
            let (label, to) = if cell {
                ("Move to Assets", Half::Assets)
            } else {
                ("Move to Cells", Half::Cells)
            };
            if widgets::menu_row(ui, label, "").clicked() {
                asked = Asked::Move(rect, to);
                ui.close();
            }
            widgets::menu_line(ui);
            let many = if cutting.marked.contains(&rect) {
                cutting.marked.len()
            } else {
                1
            };
            if many > 1 {
                widgets::menu_heading(ui, &format!("Tags, on all {many} marked"));
            } else {
                widgets::menu_heading(ui, "Tags");
            }
            if tags.is_empty() {
                widgets::sentence(ui, "None yet: + Tag above makes one.");
            }
            for (n, name, on) in &tags {
                let mut now = *on;
                if fields::checkbox_row(ui, name, &mut now).changed() {
                    asked = Asked::Tag {
                        rect,
                        tag: *n,
                        on: now,
                    };
                }
            }
            widgets::menu_line(ui);
            widgets::menu_heading(ui, "Move to folder");
            let here = folder_of(cutting, rect);
            if cutting.folders.is_empty() {
                widgets::sentence(
                    ui,
                    "None yet: right-click a half's empty room for New folder.",
                );
            } else {
                for path in
                    std::iter::once("").chain(cutting.folders.iter().map(|f| f.path.as_str()))
                {
                    let label = if path.is_empty() {
                        "The top".to_string()
                    } else {
                        path.replace('/', " › ")
                    };
                    let row =
                        ui.add_enabled_ui(path != here, |ui| widgets::menu_row(ui, &label, ""));
                    if row.inner.clicked() {
                        asked = Asked::ToFolder(rect, path.to_string());
                        ui.close();
                    }
                }
            }
            widgets::menu_line(ui);
            if widgets::menu_row(ui, "Take away", "Delete").clicked() {
                asked = Asked::TakeAway(rect);
                ui.close();
            }
        });
    asked
}

#[cfg(test)]
#[path = "sheet_panel_tests.rs"]
mod tests;
