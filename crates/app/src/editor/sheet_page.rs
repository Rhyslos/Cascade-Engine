//! A sprite sheet's page: a `.csheet` opened from the Library on a tab of
//! its own, a picture cut into named pieces kept apart from the picture.
//! The middle shows the picture large with the grid or the boxes over it,
//! looked around as every view is; Properties holds how it's cut (by grid
//! or by hand), the grid's settings, snapping and the pieces' names; down
//! the left, the project's sprite sheets. Saved with Ctrl + S, undone a
//! change at a time.

use super::cut_picture::{
    Cutting, all_bordering, drag_grid, draw_board, first_grid, join_marked, mark_on_grid,
    name_rows, overlap, piece_rect, pieces_of, renames_between, split_marked, take_marked,
};
use super::doc_tabs::Front;
use super::effects_tab::{FileAct, file_menu};
use super::library_panel::read_picture;
use super::sheet_board::show_switch;
use super::steps::Steps;
use super::tile_map_page::OpenTileMap;
use super::{Editor, piece_names};
use crate::library::{AssetId, Kind, MOST_PIECES, Piece};
use crate::sheet::{self, Sheet};
use crate::ui::fields::{self, Axis, Number};
use crate::ui::frame;
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, Rect, Sense, Stroke, Ui, pos2, vec2};
use game::tiles::{Tile, TileMap};

/// The sprite sheet open on its page.
pub(super) struct OpenSheet {
    /// Its place in the Library, and its name without its ending.
    pub(super) path: String,
    pub(super) name: String,
    /// The sheet as it is now: what's saved, and what undo steps through.
    sheet: Sheet,
    /// The picture being cut, when it can be read: made as the page is
    /// first drawn (`tried` then).
    pub(super) cutting: Option<Cutting>,
    tried: bool,
    /// The sheet's pieces when it was opened or last saved, to rename
    /// renamed pieces wherever they're shown.
    saved_pieces: Vec<Piece>,
    /// The sheet's steps, each with how many strokes were on its picture,
    /// and how many the sheet as it is now was noted with.
    steps: Steps<(Sheet, usize)>,
    noted: usize,
    /// Drawing on its picture (`sheet_drawing.rs`).
    pub(super) drawing: super::sheet_drawing::Drawing,
    /// Whether it has changes not saved.
    pub(super) unsaved: bool,
    /// When its picture last changed, as it was cut: a change after it
    /// (the artist's new version) cuts the new picture again.
    pub(super) picture_changed: Option<std::time::SystemTime>,
    /// The `.rip` file beside its picture as it was read (`rip.rs`): its
    /// size and when it changed.
    rip_read: Option<(u64, Option<std::time::SystemTime>)>,
    /// Its warnings, worked out when its pieces change.
    checked: super::sheet_checks::Checked,
    /// Its pieces' panel, in the Library's place (`sheet_panel.rs`).
    pub(super) panel: super::sheet_panel::PanelState,
    /// Its pieces as the tiles they are in a tile map, with their
    /// settings, changed with the tile map page's own parts.
    pub(super) tiles: Option<OpenTileMap>,
    /// Whether collision is being edited (the Collision card's switch):
    /// the blue over what collides (`sheet_collision.rs`).
    pub(super) collision_mode: bool,
    /// An animation being made or changed (`sheet_animation.rs`).
    pub(super) making: Option<super::sheet_animation::Making>,
}

impl OpenSheet {
    /// The file it shows.
    pub(super) fn file(&self) -> &str {
        &self.path
    }

    /// Whether there's a step to undo (`back`) or redo.
    pub(super) fn can_step(&self, back: bool) -> bool {
        self.steps.can(back)
    }
}

#[cfg(test)]
impl OpenSheet {
    /// The sheet as it is now.
    pub(super) fn sheet_for_tests(&self) -> &Sheet {
        &self.sheet
    }

    /// Joins the first two cells and takes the last away.
    pub(super) fn join_and_take_for_tests(&mut self) {
        let cutting = self.cutting.as_mut().expect("drawn once");
        cutting.marked = [[0, 0, 16, 16], [16, 0, 16, 16]].into_iter().collect();
        join_marked(cutting);
        cutting.marked = [[48, 16, 16, 16]].into_iter().collect();
        take_marked(cutting);
    }

    /// Takes the cell at `rect` away.
    pub(super) fn take_for_tests(&mut self, rect: [u32; 4]) {
        let cutting = self.cutting.as_mut().expect("drawn once");
        cutting.marked = std::iter::once(rect).collect();
        take_marked(cutting);
    }
}

/// The sheet `cutting` makes, of the picture `picture`.
fn sheet_of(cutting: &Cutting, picture: &str, tiles: Option<&OpenTileMap>) -> Sheet {
    let pieces = pieces_of(cutting);
    // What's kept about pieces is kept only for those still there: one
    // joined, split or taken away loses its tags and its sorting.
    let there: std::collections::HashSet<[u32; 4]> = pieces.iter().map(Piece::rect).collect();
    let mut tags = cutting.tags.clone();
    for tag in &mut tags {
        tag.pieces.retain(|r| there.contains(r));
    }
    let mut folders = cutting.folders.clone();
    for folder in &mut folders {
        folder.pieces.retain(|r| there.contains(r));
    }
    let mut animations = cutting.animations.clone();
    for animation in &mut animations {
        animation.frames.retain(|r| there.contains(r));
    }
    Sheet {
        animations,
        format: 4,
        picture: picture.to_string(),
        // Every sheet is its grid's cells and pieces of its own now: one
        // cut by hand opens as such, written so from then on.
        by_hand: false,
        looks: cutting.looks.clone(),
        grid: Some(cutting.grid),
        names: cutting.prefix.clone(),
        skip_empty: cutting.skip_empty,
        snap_to_grid: cutting.snap_to_grid,
        taken: Some(cutting.removed.iter().copied().collect()),
        confirmed: cutting.confirmed.clone(),
        as_cells: cutting
            .as_cells
            .iter()
            .copied()
            .filter(|r| there.contains(r))
            .collect(),
        as_assets: cutting
            .as_assets
            .iter()
            .copied()
            .filter(|r| there.contains(r))
            .collect(),
        tags,
        folders,
        // Only pieces with settings of their own are written.
        settings: tiles.map_or_else(Vec::new, |open| {
            open.map
                .tiles
                .iter()
                .filter(|t| **t != plain_tile(&t.name, &t.picture, t.part))
                .cloned()
                .collect()
        }),
        sets: tiles.map_or_else(Vec::new, |open| open.map.sets.to_vec()),
        values: tiles.map_or_else(Vec::new, |open| open.map.values.to_vec()),
        code: tiles.map_or_else(Vec::new, |open| open.map.code.clone()),
        pieces,
    }
}

/// A piece as a tile with no settings of its own: solid, untagged, still.
pub(super) fn plain_tile(name: &str, picture: &str, part: Option<[u32; 4]>) -> Tile {
    Tile {
        plays: game::tiles::Plays::Loop,
        random_start: false,
        folder: String::new(),
        pivot: None,
        one_way: false,
        others: Vec::new(),
        kept_off: false,
        stops_light: false,
        round: None,
        labels: Vec::new(),
        asset: None,
        name: name.to_string(),
        picture: picture.to_string(),
        at: [0, 0],
        part,
        solid: true,
        material: String::new(),
        strength: 0.0,
        tag: String::new(),
        joins: String::new(),
        sides: 0,
        frames: Vec::new(),
        speed: game::tiles::FRAME_SPEED,
        random: Vec::new(),
        weight: 1,
        stands: 0,
        outline: Vec::new(),
    }
}

/// `pieces` as tiles of the picture `picture`, each keeping the settings
/// `had` holds for it: found by its box first (renamed, it keeps them, and
/// other tiles naming it follow), then by its name.
pub(super) fn tiles_for(pieces: &[Piece], picture: &str, had: &[Tile]) -> Vec<Tile> {
    let mut renamed: Vec<(String, String)> = Vec::new();
    let mut tiles: Vec<Tile> = pieces
        .iter()
        .map(|piece| {
            let rect = piece.rect();
            let found = had
                .iter()
                .find(|t| t.part == Some(rect))
                .or_else(|| had.iter().find(|t| t.name == piece.name));
            match found {
                Some(old) => {
                    if old.name != piece.name && old.part == Some(rect) {
                        renamed.push((old.name.clone(), piece.name.clone()));
                    }
                    let mut tile = old.clone();
                    tile.name.clone_from(&piece.name);
                    tile.picture = picture.to_string();
                    tile.part = Some(rect);
                    tile
                }
                None => plain_tile(&piece.name, picture, Some(rect)),
            }
        })
        .collect();
    for (was, now) in &renamed {
        for tile in &mut tiles {
            for frame in &mut tile.frames {
                if frame == was {
                    frame.clone_from(now);
                }
            }
            for look in &mut tile.random {
                if look.tile == *was {
                    look.tile.clone_from(now);
                }
            }
        }
    }
    tiles
}

/// Keeps the open sheet's tiles (`page.tiles`) its pieces, as they are
/// now, each with its settings, the picked piece's tile picked: worked out
/// again only when the pieces changed (`had` sets the settings to keep,
/// after an undo).
fn sync_tiles(page: &mut OpenSheet, had: Option<&[Tile]>) {
    let Some(cutting) = &page.cutting else {
        return;
    };
    let pieces = pieces_of(cutting);
    let picture = page.sheet.picture.clone();
    let cell = cutting.grid.cell;
    let picked = cutting.picked_cell;
    let open = page.tiles.get_or_insert_with(|| {
        let mut map = TileMap::new(&picture, cell);
        map.pictures = vec![picture.clone()];
        OpenTileMap::new(&page.path, &picture, map)
    });
    let same = had.is_none()
        && open.map.cell == cell
        && open.map.tiles.len() == pieces.len()
        && open
            .map
            .tiles
            .iter()
            .zip(&pieces)
            .all(|(t, p)| t.name == p.name && t.part == Some(p.rect()));
    if !same {
        let had = had.map_or_else(|| open.map.tiles.to_vec(), <[Tile]>::to_vec);
        open.map.cell = cell;
        open.map.tiles = std::sync::Arc::new(tiles_for(&pieces, &picture, &had));
    }
    let now = picked.and_then(|rect| open.map.tiles.iter().position(|t| t.part == Some(rect)));
    if open.tile != now {
        open.tile = now;
        open.outline = None;
    }
}

/// Sets `cutting` as `sheet` has it: a grid's pieces named otherwise than
/// the grid would name them keep their names.
fn put_sheet(cutting: &mut Cutting, sheet: &Sheet) {
    let size = [cutting.picture.width(), cutting.picture.height()];
    cutting.grid = sheet.grid.unwrap_or_else(|| first_grid(size));
    cutting.by_hand = false;
    cutting.skip_empty = sheet.skip_empty;
    cutting.snap_to_grid = sheet.snap_to_grid;
    cutting.confirmed.clone_from(&sheet.confirmed);
    cutting.as_cells = sheet.as_cells.iter().copied().collect();
    cutting.as_assets = sheet.as_assets.iter().copied().collect();
    cutting.tags.clone_from(&sheet.tags);
    cutting.looks.clone_from(&sheet.looks);
    cutting.folders.clone_from(&sheet.folders);
    cutting.animations.clone_from(&sheet.animations);
    if !sheet.names.is_empty() {
        cutting.prefix.clone_from(&sheet.names);
    }
    cutting.renamed.clear();
    cutting.extra.clear();
    cutting.removed.clear();
    {
        cutting.boxes.clear();
        // The grid's cells kept, renamed or not; pieces that aren't cells
        // are its own (drawn or joined); cells neither kept nor covered by
        // one were taken away.
        let made = cutting.grid_cells();
        for piece in &sheet.pieces {
            match made.iter().find(|m| m.rect() == piece.rect()) {
                Some(cell) if cell.name != piece.name => {
                    cutting.renamed.insert(piece.rect(), piece.name.clone());
                }
                Some(_) => {}
                None => cutting.extra.push(piece.clone()),
            }
        }
        // A sheet with no pieces yet (just made) takes nothing away; one
        // that keeps what it took away takes only those; an older one, every
        // cell not among its pieces.
        let mut names: std::collections::HashSet<String> =
            sheet.pieces.iter().map(|p| p.name.clone()).collect();
        for cell in made.iter().filter(|_| !sheet.pieces.is_empty()) {
            let kept = sheet.pieces.iter().any(|p| p.rect() == cell.rect());
            let covered = cutting
                .extra
                .iter()
                .any(|e| super::cut_picture::overlap(e.rect(), cell.rect()));
            if kept || covered {
                continue;
            }
            let taken = match &sheet.taken {
                Some(taken) => taken.contains(&cell.rect()),
                None => true,
            };
            if taken {
                cutting.removed.insert(cell.rect());
            } else if !names.insert(cell.name.clone()) {
                // A new cell (the picture grew, or an empty cell was drawn
                // in) never takes a name a piece has: the pieces' names
                // stay put, and it has the next free one.
                let name = (1..)
                    .map(|n| format!("{}{n}", cutting.prefix))
                    .find(|name| !names.contains(name))
                    .unwrap_or_default();
                names.insert(name.clone());
                cutting.renamed.insert(cell.rect(), name);
            }
        }
    }
    cutting
        .marked
        .retain(|r| sheet.pieces.iter().any(|p| p.rect() == *r));
    cutting.picked = cutting.picked.filter(|n| *n < cutting.boxes.len());
    cutting.naming = None;
}

impl Editor {
    /// Opens the sprite sheet at `path` on its page, in front.
    pub(super) fn open_sheet(&mut self, path: &str) {
        if self.sheet_page.as_ref().is_some_and(|p| p.path == path) {
            self.bring_sheet_forward();
            return;
        }
        if let Some(open) = &self.sheet_page
            && open.unsaved
        {
            self.keep_unsaved_page(super::doc_tabs::DocTab::Sheet, path);
            return;
        }
        let Some(library) = &self.library else {
            return;
        };
        let Some(entry) = library.at(path).cloned() else {
            return;
        };
        let read = crate::files::read_text(&library.full_path(&entry), sheet::MAX_BYTES)
            .map_err(|e| e.to_string())
            .and_then(|text| sheet::read(&text));
        let sheet = match read {
            Ok(sheet) => sheet,
            Err(why) => {
                self.message = Some(format!("Couldn't open {}: {why}", entry.name()));
                return;
            }
        };
        let saved_pieces = sheet.pieces.clone();
        self.sheet_page = Some(OpenSheet {
            path: path.to_string(),
            name: entry.stem().to_string(),
            sheet,
            cutting: None,
            tried: false,
            saved_pieces,
            steps: Steps::default(),
            noted: 0,
            drawing: super::sheet_drawing::Drawing::default(),
            unsaved: false,
            picture_changed: None,
            rip_read: None,
            checked: super::sheet_checks::Checked::default(),
            panel: super::sheet_panel::PanelState::default(),
            tiles: None,
            collision_mode: false,
            making: None,
        });
        self.bring_sheet_forward();
    }

    /// Reads the open sheet's picture to cut, the first time its page is
    /// drawn. A sheet whose pieces the picture would now cut otherwise (a
    /// new one, or its picture changed) has that as a change to keep.
    fn ready_sheet(&mut self, ctx: &egui::Context) {
        let Some(page) = &self.sheet_page else {
            return;
        };
        let (changed, rip) = self
            .library
            .as_ref()
            .and_then(|library| {
                let entry = library.get(&AssetId::parse(&page.sheet.picture)?)?;
                Some((library.pixels_modified(entry), entry.rip))
            })
            .unwrap_or_default();
        if page.tried && changed == page.picture_changed {
            if rip != page.rip_read {
                self.read_rip();
            }
            return;
        }
        if page.tried && page.drawing.unsaved() {
            // What's drawn here isn't lost to a change made outside.
            if let Some(page) = &mut self.sheet_page {
                page.picture_changed = changed;
            }
            self.message = Some(
                "The picture was changed outside too: saving here writes over that".to_string(),
            );
            return;
        }
        let made = self.cutting_of(ctx, &page.path, &page.sheet);
        let Some(page) = &mut self.sheet_page else {
            return;
        };
        if let Some(cutting) = &made {
            page.drawing.start_on(&cutting.picture);
        }
        page.tried = true;
        page.picture_changed = changed;
        page.tiles = None;
        // A new picture is checked afresh.
        page.checked = super::sheet_checks::Checked::default();
        // The view stays where it was when the picture is cut again.
        let before = page.cutting.take().map(|c| (c.look, c.apart));
        page.cutting = made;
        if let (Some(cutting), Some((look, apart))) = (&mut page.cutting, before) {
            cutting.look = look;
            cutting.apart = apart;
        }
        // Its pieces' settings, as the file has them.
        let settings = page.sheet.settings.clone();
        sync_tiles(page, Some(&settings));
        if let Some(open) = &mut page.tiles {
            open.map.sets = std::sync::Arc::new(page.sheet.sets.clone());
            open.map.values = std::sync::Arc::new(page.sheet.values.clone());
            open.map.code.clone_from(&page.sheet.code);
        }
        if let Some(cutting) = &page.cutting {
            // Filling in what the file left out (its grid, its names) is no
            // change; only pieces that came out otherwise are.
            let now = sheet_of(cutting, &page.sheet.picture, page.tiles.as_ref());
            if now.pieces != page.sheet.pieces {
                page.unsaved = true;
            }
            page.sheet = now;
        }
        self.read_rip();
    }

    /// Reads the `.rip` file beside the open sheet's picture again. One that
    /// can't be used is said in the Console, and the picture shown whole.
    fn read_rip(&mut self) {
        let (Some(page), Some(library)) = (&mut self.sheet_page, &self.library) else {
            return;
        };
        let entry = AssetId::parse(&page.sheet.picture).and_then(|id| library.get(&id));
        page.rip_read = entry.and_then(|e| e.rip);
        let (Some(cutting), Some(entry)) = (&mut page.cutting, entry) else {
            return;
        };
        let size = [cutting.picture.width(), cutting.picture.height()];
        let read = entry
            .rip
            .map(|_| crate::rip::beside(&library.full_path(entry), size));
        let (rip, trouble) = match read {
            None => (None, None),
            Some(Ok(rip)) => (Some(rip), None),
            Some(Err(why)) => (None, Some(why)),
        };
        if let Some(why) = &trouble {
            let words = format!(
                "{}.{} isn't used, so its sheet is shown plain: {why}",
                entry.stem(),
                crate::rip::EXTENSION
            );
            self.console.add(super::console::Level::Warning, &words);
        }
        let was = cutting.apart.shown().map(|r| r.size);
        cutting.apart.rip = rip;
        cutting.apart.trouble = trouble;
        if cutting.apart.shown().map(|r| r.size) != was {
            cutting.fit_again();
        }
    }

    /// The picture of `sheet` (the file at `path`), ready to cut as the
    /// sheet has it; none when it can't be read.
    fn cutting_of(&self, ctx: &egui::Context, path: &str, sheet: &Sheet) -> Option<Cutting> {
        let library = self.library.as_ref()?;
        let entry = library.at(path)?;
        let picture_entry = AssetId::parse(&sheet.picture).and_then(|id| library.get(&id))?;
        let picture = read_picture(&library.full_path(picture_entry)).ok()?;
        let texture = ctx.load_texture(
            format!("sheet {}", entry.path),
            egui::ColorImage::from_rgba_unmultiplied(
                [picture.width() as usize, picture.height() as usize],
                picture.as_raw(),
            ),
            egui::TextureOptions::NEAREST,
        );
        let mut cutting = Cutting::new(
            entry.stem(),
            picture,
            texture,
            piece_names::code_name(picture_entry.stem()),
        );
        put_sheet(&mut cutting, sheet);
        Some(cutting)
    }

    /// Brings the sheet's page forward.
    pub(super) fn bring_sheet_forward(&mut self) {
        self.in_front = Front::Sheet;
    }

    /// Whether the sheet's page is in front.
    pub(super) fn sheet_in_front(&self) -> bool {
        self.front() == Front::Sheet
    }

    /// Makes a sprite sheet of the picture at `picture` beside it, named
    /// after it (`KnightSheet`), starting from its pieces if it's cut
    /// already, and opens it.
    pub(super) fn new_sheet_of(&mut self, picture: &str) {
        if let Some(path) = self.write_sheet_of(picture) {
            self.open_sheet(&path);
        }
    }

    /// Makes that sheet without opening it: its place in the Library.
    pub(super) fn write_sheet_of(&mut self, picture: &str) -> Option<String> {
        let library = self.library.as_mut()?;
        let entry = library.at(picture).cloned()?;
        let id = entry.id?;
        let mut sheet = Sheet::of(id.as_str());
        if !entry.pieces.is_empty() {
            sheet.by_hand = entry.grid.is_none();
            sheet.grid = entry.grid;
            sheet.pieces.clone_from(&entry.pieces);
        }
        let stem = format!("{}Sheet", piece_names::code_name(entry.stem()));
        let folder = entry.folder().to_string();
        let taken = |name: &str| {
            let path = if folder.is_empty() {
                name.to_string()
            } else {
                format!("{folder}/{name}")
            };
            library.at(&path).is_some()
        };
        let name = (1..)
            .map(|n| match n {
                1 => format!("{stem}.{}", sheet::EXTENSION),
                n => format!("{stem}{n}.{}", sheet::EXTENSION),
            })
            .find(|name| !taken(name))
            .unwrap_or_default();
        let full = library.root().join(&folder).join(&name);
        if let Err(why) = crate::files::write_whole(&full, sheet::write(&sheet)) {
            self.message = Some(format!("Couldn't make {name}: {why}"));
            return None;
        }
        library.rescan();
        let path = if folder.is_empty() {
            name.clone()
        } else {
            format!("{folder}/{name}")
        };
        self.message = Some(format!(
            "Made {name}: set its grid or draw its pieces, then Ctrl + S"
        ));
        Some(path)
    }

    /// Saves the open sheet, and renames its renamed pieces wherever
    /// they're shown; whether it's saved.
    pub(super) fn save_sheet(&mut self) -> bool {
        let (Some(page), Some(library)) = (&mut self.sheet_page, &mut self.library) else {
            return false;
        };
        if let Some(why) = crate::library::pieces_trouble(&page.sheet.pieces) {
            self.message = Some(format!("Couldn't save {}: {why}", page.name));
            return false;
        }
        let Some(entry) = library.at(&page.path) else {
            self.message = Some(format!("Couldn't save {}: its file has gone", page.name));
            return false;
        };
        let full = library.full_path(entry);
        let sheet_id = entry.id;
        let picture = AssetId::parse(&page.sheet.picture).filter(|_| page.drawing.unsaved());
        if let (Some(id), Some(cutting)) = (&picture, &page.cutting) {
            let written = library
                .get(id)
                .ok_or_else(|| "its file has gone".to_string())
                .and_then(|entry| {
                    let bytes = super::sheet_drawing::png_of(&cutting.picture)?;
                    crate::files::write_whole(&library.full_path(entry), bytes)
                        .map_err(|e| e.to_string())
                });
            if let Err(why) = written {
                self.message = Some(format!("Couldn't save {}'s picture: {why}", page.name));
                return false;
            }
            page.drawing.saved();
        }
        let written = crate::files::write_whole(&full, sheet::write(&page.sheet));
        if let Err(why) = written {
            self.message = Some(format!("Couldn't save {}: {why}", page.name));
            return false;
        }
        page.unsaved = false;
        let renames = renames_between(&page.saved_pieces, &page.sheet.pieces);
        let value_renames = page
            .tiles
            .as_mut()
            .map(|t| std::mem::take(&mut t.value_renames))
            .unwrap_or_default();
        page.saved_pieces.clone_from(&page.sheet.pieces);
        let path = page.path.clone();
        let count = page.sheet.pieces.len();
        let name = page.name.clone();
        let changes = library.rescan();
        if let Some(entry) = picture.and_then(|id| library.get(&id)) {
            // Its own change: the page has it already.
            page.picture_changed = library.pixels_modified(entry);
        }
        self.show_files_anew(&changes.changed);
        self.sights_stamp += 1;
        // Maps painting with it take its pieces and settings again.
        if let Some(id) = sheet_id {
            self.follow_tile_files(&[id]);
        }
        self.rename_pieces_everywhere(&path, &renames);
        self.follow_pieces_in_tables(&renames);
        // Cells painted with a renamed piece, and cells keeping a renamed
        // value, in every level painting with the sheet, follow.
        if let Some(id) = sheet_id {
            self.rename_through_maps(id.as_str(), &renames, &value_renames);
        }
        if renames.is_empty() {
            self.message = Some(format!("Saved {name}: {count} pieces"));
        }
        true
    }

    /// Renames, in every level, the cells painted with the pieces of the
    /// sheet with ID `sheet` (`renames`, old name to new, an Asset's other
    /// cells with it) and the cell values renamed on it (`values`): through
    /// every tile map painting with the sheet.
    fn rename_through_maps(
        &mut self,
        sheet: &str,
        renames: &piece_names::Renames,
        values: &piece_names::Renames,
    ) {
        if renames.is_empty() && values.is_empty() {
            return;
        }
        let Some(library) = &self.library else {
            return;
        };
        let maps: Vec<String> = library
            .entries()
            .iter()
            .filter(|e| e.kind == Kind::TileMap)
            .filter_map(|e| {
                let text =
                    crate::files::read_text(&library.full_path(e), game::tiles::MAX_BYTES).ok()?;
                let map = game::tiles::read(&text).ok()?;
                map.sheets
                    .iter()
                    .any(|s| s == sheet)
                    .then(|| e.id.map(|id| id.as_str().to_string()))
                    .flatten()
            })
            .collect();
        for file in maps {
            self.rename_tiles_everywhere(&file, renames, values);
        }
    }

    /// Undoes (`back`) or redoes a change to the open sheet, saying what.
    pub(super) fn step_sheet(&mut self, back: bool) -> String {
        let Some(page) = &mut self.sheet_page else {
            return String::new();
        };
        if let Some(cutting) = &page.cutting
            && page.drawing.end_stroke(cutting)
        {
            let now = page.sheet.clone();
            keep(page, now, true);
        }
        let mut now = (page.sheet.clone(), page.noted);
        let done = page.steps.step(back, &mut now);
        if done {
            page.unsaved = true;
            page.sheet = now.0;
            if let Some(cutting) = &mut page.cutting {
                page.drawing.go_to(now.1, cutting);
                page.noted = page.drawing.drawn();
                cutting.forget_cells();
                put_sheet(cutting, &page.sheet);
            }
            let settings = page.sheet.settings.clone();
            let sets = page.sheet.sets.clone();
            let values = page.sheet.values.clone();
            let code = page.sheet.code.clone();
            sync_tiles(page, Some(&settings));
            if let Some(open) = &mut page.tiles {
                open.map.sets = std::sync::Arc::new(sets);
                open.map.values = std::sync::Arc::new(values);
                open.map.code = code;
            }
        }
        super::steps::said(done, back, &page.name)
    }

    /// The project's sprite sheets, as their place and their name.
    fn sheet_files(&self) -> Vec<(String, String)> {
        self.library
            .iter()
            .flat_map(|library| library.entries())
            .filter(|e| e.kind == Kind::Sheet)
            .map(|e| (e.path.clone(), e.stem().to_string()))
            .collect()
    }

    /// Down the left: the project's sprite sheets, the one open lit, a
    /// click opening another; each with the files' menu (Rename,
    /// Duplicate, Show in Library, Delete).
    pub(super) fn sheet_list(&mut self, ui: &mut Ui, area: Rect) {
        let files = self.sheet_files();
        let head = frame::column_head(ui, area, "Sprite sheets", &files.len().to_string(), "");
        let mut inside =
            ui.new_child(egui::UiBuilder::new().max_rect(head.shrink2(vec2(size::GAP, size::GAP))));
        inside.spacing_mut().item_spacing.y = 0.0;
        let open = self.sheet_page.as_ref().map(|p| p.path.clone());
        self.claim_keys(ui, area, super::commands::KeysOn::Sheets);
        let mut act: Option<(String, FileAct)> = None;
        if self.delete_key_on(ui, super::commands::KeysOn::Sheets)
            && let Some(path) = &open
        {
            act = Some((path.clone(), FileAct::Delete));
        }
        let mut opened = None;
        for (path, name) in &files {
            let (_, response) = frame::list_row(
                &mut inside,
                Some((Icon::TileMap, colour::KIND_PICTURE)),
                name,
                "",
                0,
                open.as_ref() == Some(path),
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
        if let Some(path) = opened {
            self.open_sheet(&path);
        }
        match act {
            Some((path, FileAct::Rename)) => {
                self.show_in_library(&path);
                let name = path.rsplit('/').next().unwrap_or(&path).to_string();
                self.library_panel.renaming = Some((path, name, true));
            }
            Some((path, FileAct::Duplicate)) => {
                if let Some(copy) = self.duplicate_file(&path) {
                    self.open_sheet(&copy);
                }
            }
            Some((path, FileAct::ShowInLibrary)) => self.show_in_library(&path),
            Some((path, FileAct::Delete)) => {
                if open.as_deref() == Some(path.as_str()) {
                    self.sheet_page = None;
                    self.put_behind(Front::Sheet);
                }
                self.delete_file(&path);
            }
            None => {}
        }
    }

    /// The middle: the picture as large as fits in whole steps, the grid
    /// or the boxes over it. Cut by grid, the start point and lines drag
    /// and a click picks a piece to rename; by hand, a drag draws a box, a
    /// click picks one, its edges resize it and Delete takes it away. The
    /// wheel zooms, the middle button drags, F fits it again.
    pub(super) fn sheet_centre(&mut self, ui: &mut Ui, view: Rect) {
        ui.painter().rect_filled(view, 0.0, colour::VIEWPORT);
        self.ready_sheet(ui.ctx());
        self.claim_keys(ui, view, super::commands::KeysOn::SheetBoard);
        let board_keys = self.keys_on == super::commands::KeysOn::SheetBoard;
        let settled = !ui.input(|i| i.pointer.any_down()) && !ui.ctx().text_edit_focused();
        // A piece's collision outline is changed in the middle, alone.
        if self
            .sheet_page
            .as_ref()
            .and_then(|p| p.tiles.as_ref())
            .is_some_and(|t| t.outline.is_some())
        {
            self.outline_centre(ui, view);
            if let Some(page) = &mut self.sheet_page
                && let Some(cutting) = &page.cutting
            {
                let now = sheet_of(cutting, &page.sheet.picture, page.tiles.as_ref());
                keep(page, now, settled);
            }
            return;
        }
        let Some(page) = &mut self.sheet_page else {
            return;
        };
        sync_tiles(page, None);
        let Some(cutting) = &mut page.cutting else {
            widgets::words(
                ui,
                view,
                Align2::CENTER_CENTER,
                "This sheet's picture can't be read: it may be gone. Delete the sheet, or bring the picture back.",
                text::row(),
                colour::TEXT_META,
            );
            return;
        };
        let pieces = pieces_of(cutting);
        let board = view.shrink(size::GAP * 2.0);
        let response = ui.interact(board, ui.id().with("sheet board"), Sense::click_and_drag());
        let drawing = page.drawing.on;
        cutting.look.steer(ui, &response, board, !drawing);
        if crate::ui::look_around::fit_asked(ui, &response) {
            // F: fitted to the board as it is now.
            cutting.settled_fit = None;
        }
        let drawn = draw_board(ui, board, cutting, &pieces);
        show_switch(ui, board, cutting);
        // Its warnings, worked out again once a drag or typing ends, each
        // area outlined in amber, the one taken to more strongly.
        if settled {
            page.checked
                .of(&cutting.picture, &pieces, &cutting.confirmed);
        }
        for (place, check) in drawn
            .places
            .iter()
            .flat_map(|p| page.checked.checks.iter().map(move |c| (p, c)))
            .filter(|(p, c)| overlap(p.area, c.area))
        {
            let edge = place.rect.expand(2.0).intersect(board);
            let painter = ui.painter().with_clip_rect(edge);
            let [x, y, w, h] = check.area;
            let rect = piece_rect(
                place.shown,
                place.zoom,
                &Piece {
                    name: String::new(),
                    x,
                    y,
                    w,
                    h,
                },
            );
            let strong = cutting.shown_area == Some(check.area);
            if strong {
                painter.rect_filled(rect, 0.0, colour::WARNING.gamma_multiply(0.18));
            }
            painter.rect_stroke(
                rect.expand(1.0),
                0.0,
                Stroke::new(if strong { 2.0 } else { 1.0 }, colour::WARNING),
                egui::StrokeKind::Outside,
            );
        }
        // Collision mode: the blue over what collides, and the picture only
        // marks pieces, its other setup set aside.
        let collision = page.collision_mode;
        let mut moving_shape = false;
        // Making an animation: clicks number the pieces as its frames,
        // and nothing else on the board answers.
        if drawing {
            let ended = page
                .drawing
                .on_board(ui, &response, &drawn.pointer(), cutting, &pieces);
            if ended {
                // A cell drawn in for the first time is a piece now.
                cutting.forget_cells();
                put_sheet(cutting, &page.sheet);
                page.checked = super::sheet_checks::Checked::default();
            }
        } else if let Some(making) = page.making.as_mut() {
            cutting.new_cell = false;
            let stop = super::sheet_animation::pick_on_board(
                ui, &response, &drawn, &pieces, making, board_keys,
            );
            if stop {
                page.making = None;
            }
        } else if collision {
            cutting.new_cell = false;
            let marked = drawn.marked();
            moving_shape = super::sheet_collision::drag_round(
                ui,
                &response,
                marked.shown,
                marked.zoom,
                cutting,
                page.tiles.as_mut(),
            );
            for (place, inside) in drawn.each(&pieces) {
                let tiles = page.tiles.as_ref();
                super::sheet_collision::draw_collision(ui, &place, inside, tiles);
            }
        } else {
            // The picked piece's pivot, then its edges: the grid's lines
            // under them stay put while either is dragged.
            let marked = drawn.marked();
            let (shown, zoom) = (marked.shown, marked.zoom);
            let held = drag_pivot(ui, &response, shown, zoom, cutting, page.tiles.as_mut())
                || super::cut_picture::resize_marked(ui, &response, &marked, cutting);
            if !held {
                drag_grid(ui, &response, &drawn.grid(), cutting);
            }
        }
        // A drag holding a round shape moves it, and marks nothing.
        if !moving_shape && page.making.is_none() && !drawing {
            mark_on_grid(
                ui,
                &response,
                &drawn.pointer(),
                cutting,
                board_keys && !collision,
            );
        }
        let words = format!(
            "{}% · {}{} · the wheel zooms, the middle button drags, F fits it again",
            (drawn.zoom * 100.0).round(),
            match pieces.len() {
                1 => "1 piece".to_string(),
                n => format!("{n} pieces"),
            },
            match drawn.left_out(&pieces) {
                0 => String::new(),
                n => format!(", {n} outside the parts (see Plain)"),
            }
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
        let now = sheet_of(cutting, &page.sheet.picture, page.tiles.as_ref());
        keep(page, now, settled);
    }

    /// Properties beside the sheet: how it's cut, the grid's settings or
    /// the boxes, snapping, and the pieces' names.
    pub(super) fn sheet_properties(&mut self, ui: &mut Ui, area: Rect) {
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        self.ready_sheet(ui.ctx());
        let pictures = self.picture_choices();
        // An outline asked to be traced last frame.
        self.trace_asked_outline();
        let settled = !ui.input(|i| i.pointer.any_down()) && !ui.ctx().text_edit_focused();
        let materials = self.material_names();
        let tags: Vec<String> = self
            .project
            .as_ref()
            .map(|p| p.file.tags.clone())
            .unwrap_or_default();
        let modules: Vec<String> = self
            .code
            .last
            .as_ref()
            .map(|c| c.modules.iter().map(|m| m.name.clone()).collect())
            .unwrap_or_default();
        let picture_name = self
            .sheet_page
            .as_ref()
            .and_then(|p| AssetId::parse(&p.sheet.picture))
            .and_then(|id| self.library.as_ref()?.get(&id))
            .map(|e| e.name().to_string())
            .unwrap_or_default();
        let Some(page) = &mut self.sheet_page else {
            return;
        };
        let head = frame::column_head(ui, area, "Properties", &page.name, "");
        sync_tiles(page, None);
        let names: std::collections::HashMap<String, String> =
            std::iter::once((page.sheet.picture.clone(), picture_name.clone())).collect();
        let open_folder = page.panel.folder().to_string();
        let checked = &page.checked;
        let tiles = &mut page.tiles;
        let making = &mut page.making;
        let drawing = &mut page.drawing;
        let Some(cutting) = &mut page.cutting else {
            return;
        };
        let pieces = pieces_of(cutting);
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(head.shrink(size::CARD_GAP)));
        let collision = &mut page.collision_mode;
        egui::ScrollArea::vertical()
            .id_salt("sheet properties")
            .auto_shrink([false, false])
            .show(&mut side, |ui| {
                ui.spacing_mut().item_spacing.y = size::CARD_GAP;
                fields::card(ui, "Sprite sheet", |ui| {
                    fields::row(ui, "Picture", |ui| {
                        widgets::label(ui, &picture_name, text::row(), colour::TEXT_BODY);
                    });
                    fields::tip_line(
                        ui,
                        "Each cell of the grid is a piece, named in reading order (Knight1, Knight2…); New cell draws a piece of any size on top. Drag the start point or a line in the middle to fit the grid.",
                    );
                });
                if drawing.card(ui) {
                    // One way of working on the picture at a time.
                    *collision = false;
                    *making = None;
                    cutting.marked.clear();
                    cutting.picked_cell = None;
                    cutting.new_cell = false;
                }
                fields::card(ui, "Checks", |ui| {
                    check_rows(ui, cutting, checked);
                });
                fields::card(ui, "Grid", |ui| {
                    grid_rows(ui, cutting);
                });
                fields::card(ui, "View", |ui| {
                    let mut ticked = false;
                    if let Some(why) = &cutting.apart.trouble {
                        let words = format!("Its .rip file isn't used: {why}.");
                        fields::tip_line_in(ui, &words, colour::WARNING);
                    } else if cutting.apart.rip.is_some() {
                        fields::tip_line(
                            ui,
                            "Ripped shows the sheet pulled apart in named parts, as the .rip file beside its picture says; Plain shows the picture as it is. Pieces are cut and saved the same in both.",
                        );
                    }
                    fields::row(ui, "Contrast", |ui| {
                        ticked = fields::checkbox_words(
                            ui,
                            "Show the picture on a colour of its own",
                            "On a colour of its own",
                            &mut cutting.contrast,
                        )
                        .changed()
                            && cutting.contrast;
                    });
                    // Ticked, its colour's picker opens at once.
                    if cutting.contrast {
                        fields::row(ui, "Background", |ui| {
                            fields::colour_box_opening(
                                ui,
                                "Background",
                                &mut cutting.backdrop,
                                false,
                                ticked,
                            );
                        });
                    }
                    fields::tip_line(
                        ui,
                        "Pick a colour behind the picture to see its edges against; untick Contrast for the dark grey again. Only the view changes, never the picture.",
                    );
                });
                fields::card(ui, "Snapping", |ui| {
                    fields::tip_line(
                        ui,
                        "Where a piece's edges stop while you draw one with New cell, or drag a piece or its edges.",
                    );
                    fields::row(ui, "Pixels", |ui| {
                        widgets::label(ui, "Always whole pixels", text::row(), colour::TEXT_BODY);
                    });
                    fields::row(ui, "Grid", |ui| {
                        fields::checkbox_words(
                            ui,
                            "Edges stop on the grid's lines",
                            "Edges stop on the grid's lines",
                            &mut cutting.snap_to_grid,
                        );
                    });
                    fields::tip_line(
                        ui,
                        "With Grid ticked, a house or tree drawn by hand covers exactly whole cells, so it lines up with the tiles painted beside it.",
                    );
                });
                fields::card(ui, "Pieces", |ui| {
                    grid_piece_tools(ui, cutting);
                    let picking = making.is_some();
                    let label = if picking {
                        "New tile animation · on"
                    } else {
                        "New tile animation"
                    };
                    let asked = widgets::hue_button(ui, label, "", colour::ANIMATION, picking)
                        .on_hover_text(
                            "Click pieces on the sheet in the order they play, then make it in the card under this one. Click again to stop.",
                        )
                        .clicked();
                    if asked && picking {
                        *making = None;
                    } else if asked {
                        let taken: Vec<String> = pieces
                            .iter()
                            .map(|p| p.name.clone())
                            .chain(cutting.animations.iter().map(|a| a.name.clone()))
                            .collect();
                        *making = Some(super::sheet_animation::Making::new(&open_folder, &taken));
                        cutting.marked.clear();
                    }
                    name_rows(ui, cutting, &pieces);
                    kept_as_rows(ui, cutting, &pieces);
                    if pieces.len() > MOST_PIECES {
                        fields::tip_line_in(
                            ui,
                            &format!(
                                "{} pieces: a sheet holds at most {MOST_PIECES}. Make the cells bigger or leave out empty ones.",
                                pieces.len()
                            ),
                            colour::ERROR,
                        );
                    }
                });
                fields::card(ui, "Looks", |ui| {
                    super::looks_rows::looks_rows(
                        ui,
                        &mut cutting.looks,
                        &page.sheet.picture,
                        &pictures,
                        "Other pictures cut the same way, such as a season's. World.setLook in game code shows everything drawn from this sheet in one, and everything else that has a look by that name.",
                    );
                });
                // An animation being made, under the button that started it.
                if let Some(made) = making.as_mut() {
                    match super::sheet_animation::making_card(ui, made, cutting) {
                        Some(super::sheet_animation::Done::Keep) => {
                            if super::sheet_animation::keep_made(made, cutting, &pieces) {
                                *making = None;
                            }
                        }
                        Some(super::sheet_animation::Done::Cancel) => *making = None,
                        None => {}
                    }
                }
                // The picked piece's settings, as the tile it is in any
                // tile map using the sheet.
                if let Some(open) = tiles.as_mut().filter(|t| t.tile.is_some()) {
                    fields::card(ui, "Piece settings", |ui| {
                        super::tile_map_page::tile_settings(ui, open, &names, &tags, true);
                        pivot_rows(ui, open);
                        let marked = super::sheet_collision::marked_tiles(cutting, open);
                        super::tile_map_page::standing_settings(ui, open, &marked);
                    });
                } else if let Some(open) = tiles.as_mut()
                    && cutting.marked.len() > 1
                {
                    // Several marked: what's set for all of them at once.
                    let marked = super::sheet_collision::marked_tiles(cutting, open);
                    fields::card(ui, "Piece settings", |ui| {
                        super::tile_map_page::standing_settings(ui, open, &marked);
                    });
                }
                // Collision: off, or editing, the other cards kept.
                if let Some(open) = tiles.as_mut() {
                    super::sheet_collision::collision_card(
                        ui, cutting, open, collision, &materials,
                    );
                }
                if *collision || making.is_some() || cutting.new_cell {
                    drawing.on = false;
                }
                // What every tile map painting with the sheet gets.
                if let Some(open) = tiles.as_mut() {
                    super::tile_map_page::cell_values_card(ui, open);
                    super::tile_map_page::code_card(ui, open, &modules);
                }
            });
        let now = sheet_of(cutting, &page.sheet.picture, page.tiles.as_ref());
        keep(page, now, settled);
    }
}

/// The picked piece's pivot, where it stands on its cell when painted:
/// its X and Y in the piece's pixels, typed or dragged across (the dot in
/// the sheet drags it too); its bottom middle unless moved.
fn pivot_rows(ui: &mut Ui, open: &mut OpenTileMap) {
    let Some(n) = open.tile else {
        return;
    };
    let Some(tile) = open.map.tiles.get(n) else {
        return;
    };
    let [_, _, w, h] = open.map.part_of(tile);
    let plain = [w as f32 / 2.0, h as f32];
    let before = tile.pivot.unwrap_or(plain);
    let mut at = before.map(f64::from);
    fields::row(ui, "Pivot", |ui| {
        let width = fields::share_of(ui, 2);
        let across = fields::Number::whole(0.0, f64::from(w)).unit(" px");
        let down = fields::Number::whole(0.0, f64::from(h)).unit(" px");
        fields::number_box(
            ui,
            "Pivot X",
            &mut at[0],
            &across.on(fields::Axis::X),
            width,
        );
        fields::number_box(ui, "Pivot Y", &mut at[1], &down.on(fields::Axis::Y), width);
    });
    let now = at.map(|v| v as f32);
    if now != before {
        set_pivot(open, n, now, plain);
    }
    fields::tip_line(
        ui,
        "Where it stands on its cell when painted: drag the yellow dot in the sheet to line up art that isn't in the middle of its piece. Its collision moves with it.",
    );
}

/// Sets tile `n`'s pivot to `at`, none when that's its `plain` one.
fn set_pivot(open: &mut OpenTileMap, n: usize, at: [f32; 2], plain: [f32; 2]) {
    let mut kept = open.map.tiles.to_vec();
    kept[n].pivot = (at != plain).then_some(at);
    open.map.tiles = std::sync::Arc::new(kept);
}

/// Draws the picked piece's pivot on the board (a yellow ring and cross)
/// and moves it by a drag that began on it, on whole pixels inside the
/// piece. Whether a drag is holding it.
fn drag_pivot(
    ui: &Ui,
    response: &egui::Response,
    shown: Rect,
    zoom: f32,
    cutting: &Cutting,
    open: Option<&mut OpenTileMap>,
) -> bool {
    let held_id = ui.id().with("pivot held");
    let Some(open) = open else {
        return false;
    };
    let Some(n) = open.tile.filter(|_| cutting.marked.len() <= 1) else {
        return false;
    };
    let Some(tile) = open.map.tiles.get(n) else {
        return false;
    };
    let [x, y, w, h] = open.map.part_of(tile);
    let plain = [w as f32 / 2.0, h as f32];
    let [px, py] = tile.pivot.unwrap_or(plain);
    let corner = shown.min + vec2(x as f32, y as f32) * zoom;
    let dot = corner + vec2(px, py) * zoom;
    let painter = ui.painter().with_clip_rect(response.rect);
    let ink = Stroke::new(2.0, colour::PIVOT);
    painter.circle_stroke(dot, PIVOT_R, ink);
    painter.line_segment(
        [
            dot - vec2(PIVOT_R * 1.6, 0.0),
            dot + vec2(PIVOT_R * 1.6, 0.0),
        ],
        ink,
    );
    painter.line_segment(
        [
            dot - vec2(0.0, PIVOT_R * 1.6),
            dot + vec2(0.0, PIVOT_R * 1.6),
        ],
        ink,
    );
    let near = |at: egui::Pos2| at.distance(dot) <= PIVOT_R + 4.0;
    if response.hover_pos().is_some_and(near) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
    if response.drag_started_by(egui::PointerButton::Primary)
        && ui.input(|i| i.pointer.press_origin()).is_some_and(near)
    {
        ui.data_mut(|d| d.insert_temp(held_id, true));
    }
    if !ui.data(|d| d.get_temp::<bool>(held_id)).unwrap_or(false) {
        return false;
    }
    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    if let Some(now) = ui.input(|i| i.pointer.latest_pos()) {
        let local = (now - corner) / zoom.max(f32::EPSILON);
        let at = [
            local.x.round().clamp(0.0, w as f32),
            local.y.round().clamp(0.0, h as f32),
        ];
        if at != [px, py] {
            set_pivot(open, n, at, plain);
        }
    }
    if !response.dragged() {
        ui.data_mut(|d| d.remove::<bool>(held_id));
    }
    true
}

/// How big the pivot's ring is, in board points.
const PIVOT_R: f32 = 6.0;

/// Cut by grid, with pieces marked: whether they're kept with the Cells or
/// the Assets (neither lifted while they differ), set for every marked
/// piece at once; one marked alone also shows its size.
fn kept_as_rows(ui: &mut Ui, cutting: &mut Cutting, pieces: &[Piece]) {
    if cutting.by_hand {
        return;
    }
    let marked: Vec<Piece> = pieces
        .iter()
        .filter(|p| cutting.marked.contains(&p.rect()))
        .cloned()
        .collect();
    if marked.is_empty() {
        return;
    }
    let cells = marked
        .iter()
        .filter(|p| super::cut_picture::is_cell(cutting, p))
        .count();
    let mut kept = match cells {
        0 => Some(false),
        n if n == marked.len() => Some(true),
        _ => None,
    };
    let before = kept;
    fields::row(ui, "Kept as", |ui| {
        widgets::segmented(
            ui,
            "Kept as",
            &mut kept,
            &[(Some(true), "Cell"), (Some(false), "Asset")],
        );
    });
    if kept != before
        && let Some(cell) = kept
    {
        for piece in &marked {
            super::sheet_panel::move_to(cutting, piece.rect(), cell);
        }
    }
    if let [piece] = &marked[..] {
        fields::row(ui, "Size", |ui| {
            let words = format!("{} × {} px", piece.w, piece.h);
            widgets::label(ui, &words, text::row(), colour::TEXT_BODY);
        });
    }
    fields::tip_line(
        ui,
        match marked.len() {
            1 => {
                "Drag its edges in the sheet to make it bigger or smaller: it becomes an Asset unless kept as a Cell."
            }
            _ => "Each marked piece is kept so on its own.",
        },
    );
}

/// Notes the sheet and what's drawn on its picture as they are now: unsaved if it changed, one undo step once
/// a drag or typing ends. Nothing is copied while nothing changes.
fn keep(page: &mut OpenSheet, now: Sheet, settled: bool) {
    let drawn = page.drawing.drawn();
    if now != page.sheet || drawn != page.noted {
        page.unsaved = true;
        let sheet = std::mem::replace(&mut page.sheet, now);
        let before = (sheet, std::mem::replace(&mut page.noted, drawn));
        let now = (page.sheet.clone(), drawn);
        page.steps.watch(before, &now, settled);
    } else if settled && page.steps.going_on() {
        page.steps.settle_now(&(page.sheet.clone(), drawn));
    }
}

/// Cut by grid: New cell (the next drag in the middle draws a piece of its
/// own, for art bigger than a cell), and for the marked pieces, Join (one
/// piece round them all, with a warning when they don't all touch) and
/// Take away.
fn grid_piece_tools(ui: &mut Ui, cutting: &mut Cutting) {
    ui.horizontal(|ui| {
        let armed = cutting.new_cell;
        let label = if armed { "New cell · on" } else { "New cell" };
        if widgets::hue_button(ui, label, "", colour::TOOL_NEW, armed)
            .on_hover_text(
                "Each drag in the sheet draws a piece of its own, any size: a house, a tree. Stays on until clicked again or a right-click.",
            )
            .clicked()
        {
            cutting.new_cell = !armed;
        }
    });
    // What's done to the marked pieces, on a row of its own so all three
    // fit a narrow Properties.
    ui.horizontal(|ui| {
        let marked = cutting.marked.len();
        let can_split = cutting
            .marked
            .iter()
            .any(|r| cutting.extra.iter().any(|e| e.rect() == *r));
        let tools = [
            (
                "Join",
                "J",
                colour::TOOL_JOIN,
                marked >= 2,
                "One piece round all the marked ones (J)",
            ),
            (
                "Split",
                "⌫",
                colour::TOOL_SPLIT,
                can_split,
                "Back into the grid's cells the marked pieces cover (Backspace)",
            ),
            (
                "Take away",
                "Del",
                colour::TOOL_TAKE,
                marked >= 1,
                "Leave the marked pieces out (Delete)",
            ),
        ];
        for (label, key, hue, can, tip) in tools {
            let clicked = ui
                .add_enabled_ui(can, |ui| widgets::hue_button(ui, label, key, hue, false))
                .inner
                .on_hover_text(tip)
                .on_disabled_hover_text(tip)
                .clicked();
            if clicked {
                match label {
                    "Join" => join_marked(cutting),
                    "Split" => split_marked(cutting),
                    _ => take_marked(cutting),
                }
            }
        }
    });
    let marked: Vec<[u32; 4]> = cutting.marked.iter().copied().collect();
    let reach = cutting.grid.gap[0].max(cutting.grid.gap[1]);
    if marked.len() >= 2 && !all_bordering(&marked, reach) {
        fields::tip_line_in(
            ui,
            "These pieces don't all touch: joined, the new piece covers the space between them too.",
            colour::WARNING,
        );
    } else {
        fields::tip_line(
            ui,
            match marked.len() {
                0 => {
                    "Click a piece to mark it, Ctrl + click to mark more, or drag across the sheet to mark several."
                }
                1 => "1 piece marked: rename it below, or mark more to join.",
                _ => "Marked pieces join into one, or are taken away.",
            },
        );
    }
    if !cutting.removed.is_empty() && widgets::plain(ui, "Bring back taken cells").clicked() {
        cutting.removed.clear();
    }
}

/// The sheet's warnings, each with Take me there (the view brought to its
/// area, outlined) and Confirmed (no warning there again, kept in the
/// sheet), or a line saying there's nothing to warn about.
fn check_rows(ui: &mut Ui, cutting: &mut Cutting, checked: &super::sheet_checks::Checked) {
    if checked.checks.is_empty() {
        fields::tip_line(
            ui,
            "Nothing to warn about: every pixel seen is in a piece, and no pieces overlap.",
        );
    }
    for check in &checked.checks {
        fields::tip_line_in(ui, &check.words, colour::WARNING);
        ui.horizontal(|ui| {
            if widgets::plain(ui, "Take me there")
                .on_hover_text("Bring this area into the middle of the view, outlined")
                .clicked()
            {
                cutting.go_to = Some(check.area);
            }
            if widgets::plain(ui, "Confirmed")
                .on_hover_text(
                    "It's meant to be so: no warning about this area again (saved with the sheet)",
                )
                .clicked()
            {
                cutting.confirmed.push(check.area);
                if cutting.shown_area == Some(check.area) {
                    cutting.shown_area = None;
                }
            }
        });
    }
    if checked.more > 0 {
        fields::tip_line(
            ui,
            &format!(
                "And {} more: fix or confirm these to see the rest.",
                checked.more
            ),
        );
    }
    if !cutting.confirmed.is_empty()
        && widgets::plain(ui, "Warn about confirmed areas again")
            .on_hover_text("Forget every Confirmed, so their warnings show again")
            .clicked()
    {
        cutting.confirmed.clear();
    }
}

/// The grid's settings: each cell's size, where the first starts, the gap
/// between cells, what the names start with, and whether empty cells are
/// left out.
fn grid_rows(ui: &mut Ui, cutting: &mut Cutting) {
    fields::row(ui, "Cell size", |ui| {
        let width = fields::share_of(ui, 2);
        let number = Number::whole(1.0, 8192.0).unit(" px");
        fields::number_box(
            ui,
            "Cell width",
            &mut cutting.grid.cell[0],
            &number.clone().on(Axis::W),
            width,
        );
        fields::number_box(
            ui,
            "Cell height",
            &mut cutting.grid.cell[1],
            &number.on(Axis::H),
            width,
        );
    });
    fields::row(ui, "Start at", |ui| {
        let width = fields::share_of(ui, 2);
        let number = Number::whole(0.0, 8192.0).unit(" px");
        fields::number_box(
            ui,
            "Start across",
            &mut cutting.grid.offset[0],
            &number.clone().on(Axis::X),
            width,
        );
        fields::number_box(
            ui,
            "Start down",
            &mut cutting.grid.offset[1],
            &number.on(Axis::Y),
            width,
        );
    });
    fields::row(ui, "Gap", |ui| {
        let width = fields::share_of(ui, 2);
        let number = Number::whole(0.0, 8192.0).unit(" px");
        fields::number_box(
            ui,
            "Gap across",
            &mut cutting.grid.gap[0],
            &number.clone().on(Axis::X),
            width,
        );
        fields::number_box(
            ui,
            "Gap down",
            &mut cutting.grid.gap[1],
            &number.on(Axis::Y),
            width,
        );
    });
    fields::row(ui, "Names", |ui| {
        fields::text_box(
            ui,
            "Names start with",
            &mut cutting.prefix,
            "Knight",
            f32::INFINITY,
        )
        .on_hover_text(
            "Each piece is named this and its number, in reading order: Knight1, Knight2…",
        );
    });
    if !piece_names::usable(&format!("{}1", cutting.prefix)) {
        fields::tip_line_in(
            ui,
            "Game code can't use names starting so: use letters and digits, starting with a letter.",
            colour::ERROR,
        );
    }
    fields::row(ui, "Empty cells", |ui| {
        fields::checkbox_words(
            ui,
            "Leave out empty cells",
            "Leave them out",
            &mut cutting.skip_empty,
        );
    });
}
