//! A sprite sheet file (`.csheet`): a picture cut into named pieces, kept
//! apart from the picture, so one picture can be cut several ways. Its
//! pieces are used as a picture's are: a look or a clip names the sheet
//! and one of its pieces, and is drawn from the sheet's picture.

use crate::library::{Grid, MOST_PIECES, Piece};
use serde::{Deserialize, Serialize};

/// The file's ending.
pub(crate) const EXTENSION: &str = "csheet";

/// The most bytes a sheet file is read from.
pub(crate) const MAX_BYTES: usize = 4 * 1024 * 1024;

/// The format written: 2 keeps the cells taken away (`taken`), 3 the
/// areas whose warnings were confirmed (`confirmed`), 4 the pieces sorted
/// by hand and the tags (`as_cells`, `as_assets`, `tags`), 5 the pieces'
/// settings as tiles (`settings`, `sets`), 6 the values every cell of a
/// map using it keeps and the code put on such maps (`values`, `code`), 7
/// the folders its pieces are sorted into (`folders`), 8 its animations
/// (`animations`), 9 its looks (`looks`), 10 the sets a set also joins
/// (`also`).
const FORMAT: u32 = 10;

/// A sprite sheet: its picture, how it's cut, and the pieces.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Sheet {
    /// The format it was written in.
    #[serde(default = "format")]
    pub(crate) format: u32,
    /// The picture cut, by its ID.
    pub(crate) picture: String,
    /// Other pictures cut the same way, by name, any of which game code can
    /// show everything drawn from this one in: a season's.
    #[serde(default, rename = "look", skip_serializing_if = "Vec::is_empty")]
    pub(crate) looks: Vec<game::clips::ClipLook>,
    /// Whether the pieces were drawn by hand rather than cut by the grid.
    #[serde(default)]
    pub(crate) by_hand: bool,
    /// The grid, when cut by one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) grid: Option<Grid>,
    /// What a grid's pieces' names start with, before their number.
    #[serde(default)]
    pub(crate) names: String,
    /// Whether a grid's cells with nothing in them are left out.
    #[serde(default = "yes")]
    pub(crate) skip_empty: bool,
    /// Whether boxes drawn by hand snap to the grid's lines (they always
    /// snap to whole pixels).
    #[serde(default)]
    pub(crate) snap_to_grid: bool,
    /// The grid's cells taken away, each its place and size in pixels:
    /// any other cell not among the pieces is new (its picture grew, or a
    /// cell that was empty was drawn in) and joins as a piece. None in a
    /// sheet from before they were kept: then every cell not among its
    /// pieces counts as taken away.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) taken: Option<Vec<[u32; 4]>>,
    /// Areas of the picture (left, top, width, height in pixels) whose
    /// warnings were marked Confirmed: no warning inside one is given.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) confirmed: Vec<[u32; 4]>,
    /// Pieces counted as Cells or as Assets by hand, by their boxes, over
    /// their sizes (a piece the grid's cell size is a Cell, any other an
    /// Asset).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) as_cells: Vec<[u32; 4]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) as_assets: Vec<[u32; 4]>,
    /// The sheet's tags, each with the pieces it's on, by their boxes: a
    /// piece may have several.
    #[serde(default, rename = "tag", skip_serializing_if = "Vec::is_empty")]
    pub(crate) tags: Vec<PieceTag>,
    /// The folders its pieces are sorted into, shared by Cells and
    /// Assets: each its path (`Town/Paths`) and its pieces, by their
    /// boxes; a piece is in one folder at most.
    #[serde(default, rename = "folder", skip_serializing_if = "Vec::is_empty")]
    pub(crate) folders: Vec<PieceFolder>,
    /// Its animations: pieces shown one after another, painted as one
    /// tile that plays them.
    #[serde(default, rename = "animation", skip_serializing_if = "Vec::is_empty")]
    pub(crate) animations: Vec<SheetAnimation>,
    /// The settings of the pieces that have any (solid or not, tag,
    /// joining, animation, random looks, collision outline), each as the
    /// tile it is in a tile map using the sheet, found by its name.
    #[serde(default, rename = "setting", skip_serializing_if = "Vec::is_empty")]
    pub(crate) settings: Vec<game::tiles::Tile>,
    /// The sets of pieces that join each other.
    #[serde(default, rename = "set", skip_serializing_if = "Vec::is_empty")]
    pub(crate) sets: Vec<game::tiles::JoinSet>,
    /// The values every cell of a tile map using it keeps.
    #[serde(default, rename = "value", skip_serializing_if = "Vec::is_empty")]
    pub(crate) values: Vec<game::tiles::CellValueKind>,
    /// Game code's modules put on every entity showing a tile map using it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) code: Vec<String>,
    /// The pieces, in order.
    #[serde(default, rename = "piece")]
    pub(crate) pieces: Vec<Piece>,
}

/// One of a sheet's tags: its name and the pieces it's on, by their boxes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PieceTag {
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) pieces: Vec<[u32; 4]>,
}

/// One of a sheet's folders: its path, folder names joined by `/`, and
/// the pieces in it, by their boxes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PieceFolder {
    pub(crate) path: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) pieces: Vec<[u32; 4]>,
}

impl PieceFolder {
    /// The folder it's in: its path up to its last `/`, or the top's "".
    pub(crate) fn parent(&self) -> &str {
        parent_of(&self.path)
    }

    /// Its own name: its path after its last `/`.
    pub(crate) fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }
}

/// One of a sheet's animations: a name game code can use, its frames (the
/// pieces it shows in turn, by their boxes, a piece may come twice), how
/// many it shows a second, how they play, whether each painted cell
/// starts at a frame of its own, and the folder it's in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SheetAnimation {
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) frames: Vec<[u32; 4]>,
    #[serde(default = "animation_speed")]
    pub(crate) speed: f32,
    #[serde(default)]
    pub(crate) plays: game::tiles::Plays,
    #[serde(default)]
    pub(crate) random_start: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) folder: String,
}

/// A new animation's frames a second: each frame a fifth of a second.
pub(crate) const ANIMATION_SPEED: f32 = 5.0;

fn animation_speed() -> f32 {
    ANIMATION_SPEED
}

/// The most animations a sheet has, and frames an animation has.
pub(crate) const MOST_ANIMATIONS: usize = 256;
pub(crate) const MOST_FRAMES: usize = 64;

/// The tag every animation is found by, in the drawers.
pub(crate) const ANIMATION_TAG: &str = "Animation";

/// The folder path `path` is in: up to its last `/`, or the top's "".
pub(crate) fn parent_of(path: &str) -> &str {
    path.rfind('/').map_or("", |at| &path[..at])
}

/// The most folders a sheet has.
pub(crate) const MOST_FOLDERS: usize = 256;

/// The most tags a sheet has, and the longest a tag's name is.
pub(crate) const MOST_TAGS: usize = 64;
pub(crate) const LONGEST_TAG: usize = 32;

fn format() -> u32 {
    FORMAT
}

fn yes() -> bool {
    true
}

impl Sheet {
    /// A sheet of the picture `picture` (by its ID), not cut yet.
    pub(crate) fn of(picture: &str) -> Self {
        Self {
            animations: Vec::new(),
            folders: Vec::new(),
            format: FORMAT,
            picture: picture.to_string(),
            looks: Vec::new(),
            by_hand: false,
            grid: None,
            names: String::new(),
            skip_empty: true,
            snap_to_grid: false,
            taken: None,
            confirmed: Vec::new(),
            as_cells: Vec::new(),
            as_assets: Vec::new(),
            tags: Vec::new(),
            settings: Vec::new(),
            sets: Vec::new(),
            values: Vec::new(),
            code: Vec::new(),
            pieces: Vec::new(),
        }
    }
}

/// The sheet in `text`, or why it can't be read: its pieces kept to the
/// most a picture may have, and a grid's cells never empty.
pub(crate) fn read(text: &str) -> Result<Sheet, String> {
    let mut sheet: Sheet = toml::from_str(text).map_err(|e| e.message().to_string())?;
    if sheet.format > FORMAT {
        return Err(format!(
            "it was made by a newer version (format {}); this one reads up to {FORMAT}",
            sheet.format
        ));
    }
    sheet.pieces.truncate(MOST_PIECES);
    sheet.tags.truncate(MOST_TAGS);
    sheet.looks.truncate(game::clips::MOST_LOOKS);
    sheet.settings.truncate(MOST_PIECES);
    for tag in &mut sheet.tags {
        tag.pieces.truncate(MOST_PIECES);
    }
    sheet.animations.truncate(MOST_ANIMATIONS);
    for animation in &mut sheet.animations {
        animation.frames.truncate(MOST_FRAMES);
        if !animation.speed.is_finite() || animation.speed <= 0.0 {
            animation.speed = ANIMATION_SPEED;
        }
    }
    sheet.folders.truncate(MOST_FOLDERS);
    sheet.folders.retain(|f| !f.path.is_empty());
    for folder in &mut sheet.folders {
        folder.pieces.truncate(MOST_PIECES);
    }
    if let Some(grid) = &mut sheet.grid {
        grid.cell = [grid.cell[0].max(1), grid.cell[1].max(1)];
    }
    Ok(sheet)
}

/// The sheet as its file's text.
pub(crate) fn write(sheet: &Sheet) -> String {
    let mut sheet = sheet.clone();
    sheet.format = FORMAT;
    toml::to_string(&sheet).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn folders_are_kept_and_read_back_and_one_with_no_path_is_dropped() {
        let mut sheet = Sheet::of("aaaaaaaaaaaaaaaa");
        sheet.folders = vec![
            PieceFolder {
                path: "Town".into(),
                pieces: vec![[0, 0, 16, 16]],
            },
            PieceFolder {
                path: "Town/Paths".into(),
                pieces: Vec::new(),
            },
        ];
        let text = write(&sheet);
        let back = read(&text).unwrap();
        assert_eq!(back.folders, sheet.folders, "{text}");
        assert_eq!(PieceFolder::name(&back.folders[1]), "Paths");
        assert_eq!(back.folders[1].parent(), "Town");
        let broken = text.replace("path = \"Town/Paths\"", "path = \"\"");
        assert_eq!(read(&broken).unwrap().folders.len(), 1);
    }

    #[test]
    fn a_sheet_keeps_its_picture_grid_and_pieces() {
        let mut sheet = Sheet::of("0123456789abcdef");
        sheet.grid = Some(Grid {
            cell: [16, 16],
            offset: [0, 0],
            gap: [1, 1],
        });
        sheet.names = "Knight".into();
        sheet.pieces = vec![Piece {
            name: "Knight1".into(),
            x: 0,
            y: 0,
            w: 16,
            h: 16,
        }];
        assert_eq!(read(&write(&sheet)), Ok(sheet));
    }

    #[test]
    fn the_cells_taken_away_are_kept_and_an_older_sheet_has_none() {
        let mut sheet = Sheet::of("0123456789abcdef");
        sheet.taken = Some(vec![[16, 16, 16, 16]]);
        let text = write(&sheet);
        assert!(text.contains("format = 10"));
        assert_eq!(read(&text).unwrap().taken, Some(vec![[16, 16, 16, 16]]));
        let older = read("format = 1\npicture = \"x\"\n").unwrap();
        assert_eq!(
            older.taken, None,
            "an older sheet's taken cells are worked out"
        );
    }

    #[test]
    fn a_sheets_looks_are_kept() {
        let mut sheet = Sheet::of("0123456789abcdef");
        sheet.looks = vec![game::clips::ClipLook {
            name: "Winter".into(),
            picture: "fedcba9876543210".into(),
        }];
        let text = write(&sheet);
        assert_eq!(read(&text), Ok(sheet), "{text}");
    }

    #[test]
    fn a_newer_or_broken_sheet_says_why() {
        assert!(
            read("format = 99\npicture = \"x\"\n")
                .unwrap_err()
                .contains("newer")
        );
        assert!(read("picture = ").is_err());
        assert!(read("").is_err(), "a sheet names its picture");
        let zero = read("picture = \"x\"\n[grid]\ncell = [0, 0]\n").unwrap();
        assert_eq!(zero.grid.unwrap().cell, [1, 1], "a cell is never empty");
    }

    proptest! {
        #[test]
        fn reading_any_text_never_panics(text in ".{0,400}") {
            let _ = read(&text);
        }
    }
}
