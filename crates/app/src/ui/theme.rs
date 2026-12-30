//! The look: the project lead's dark design's colours, sizes and type, as
//! the earlier engine's design tokens have them. Every part of the
//! interface takes its colours and sizes from here. Only what Cascade draws
//! so far is here; more comes over as features need it.

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, Visuals};
use std::sync::Arc;

const fn grey(v: u8) -> Color32 {
    Color32::from_rgb(v, v, v)
}

/// `top` laid over `under`, `share` of it showing (0 to 1).
pub(crate) const fn mix(top: Color32, under: Color32, share: f32) -> Color32 {
    const fn one(a: u8, b: u8, share: f32) -> u8 {
        let v = a as f32 * share + b as f32 * (1.0 - share);
        (v + 0.5) as u8
    }
    Color32::from_rgb(
        one(top.r(), under.r(), share),
        one(top.g(), under.g(), share),
        one(top.b(), under.b(), share),
    )
}

/// The colours, darkest first.
pub(crate) mod colour {
    use super::{Color32, grey, mix};

    /// Behind everything: the page, the tab bar.
    pub(crate) const APP: Color32 = grey(0x0e);
    /// The bottom panel's bar.
    pub(crate) const SHELF_BAR: Color32 = grey(0x14);
    /// The status bar.
    pub(crate) const STATUS: Color32 = grey(0x16);
    /// Text boxes, number boxes and dropdowns.
    pub(crate) const FIELD: Color32 = grey(0x12);
    /// The launcher's column; the tab in front; the ribbon.
    pub(crate) const RIBBON: Color32 = grey(0x18);
    /// The side slots and the bottom panel: the columns' body.
    pub(crate) const PANEL: Color32 = grey(0x1a);
    /// The viewport's background.
    pub(crate) const VIEWPORT: Color32 = grey(0x1c);
    /// A row of the launcher's column under the pointer, or the page in
    /// front.
    pub(crate) const GROUP_GAP: Color32 = grey(0x1e);
    /// A row of a list under the pointer.
    pub(crate) const ROW_HOVER: Color32 = grey(0x27);
    /// A dropdown menu's row or a ribbon button under the pointer.
    pub(crate) const HOVER: Color32 = grey(0x2b);
    /// A card.
    pub(crate) const CARD: Color32 = grey(0x1f);
    /// A plain button's fill; lines between parts.
    pub(crate) const LINE: Color32 = grey(0x26);
    /// A card's border.
    pub(crate) const CARD_BORDER: Color32 = grey(0x2a);
    /// A plain button's fill under the pointer.
    pub(crate) const PRESSED: Color32 = grey(0x2e);
    /// A plain button's border.
    pub(crate) const STRONG_LINE: Color32 = grey(0x33);
    /// A field's border; the chosen part of a segmented switch.
    pub(crate) const FIELD_BORDER: Color32 = grey(0x2c);
    /// The brightest words: titles, what's in front.
    pub(crate) const TEXT_EMPHASIS: Color32 = grey(0xff);
    /// Words on buttons and under the pointer.
    pub(crate) const TEXT_PRIMARY: Color32 = grey(0xe6);
    /// Ordinary words.
    pub(crate) const TEXT_BODY: Color32 = grey(0xc8);
    /// Menu items and tabs at rest.
    pub(crate) const TEXT_LABEL: Color32 = grey(0xa6);
    /// Quiet words: explanations, a version.
    pub(crate) const TEXT_META: Color32 = grey(0x8c);
    /// Words that can't be used now.
    pub(crate) const TEXT_FAINT: Color32 = grey(0x6e);
    /// The slash between a project and its level.
    pub(crate) const TEXT_SEPARATOR: Color32 = grey(0x5a);
    /// The accent: the main button, the tab in front's underline.
    pub(crate) const ACCENT: Color32 = Color32::from_rgb(0x5c, 0x9c, 0xff);
    /// Words on the accent.
    pub(crate) const ON_ACCENT: Color32 = grey(0x0e);
    /// Went well: the status bar's dot. Always beside a word.
    pub(crate) const SUCCESS: Color32 = Color32::from_rgb(0x4f, 0xc2, 0x8a);
    /// A picked entity's collider, outlined in the view.
    /// The Level list's families: each a step lighter than the panel, a
    /// family inside a family lighter again.
    pub(crate) const FAMILY_1: Color32 = grey(0x20);
    pub(crate) const FAMILY_2: Color32 = grey(0x26);
    pub(crate) const FAMILY_3: Color32 = grey(0x2b);
    /// A pill floating on the view.
    pub(crate) const PILL: Color32 = grey(0x14);
    /// The grid's lines over the level.
    pub(crate) const GRID: Color32 = Color32::from_rgba_premultiplied(0x30, 0x30, 0x30, 0x30);
    /// The view grid's stronger line, every few cells: a little brighter
    /// than its faint one.
    pub(crate) const GRID_STRONG: Color32 =
        Color32::from_rgba_premultiplied(0x50, 0x50, 0x50, 0x50);
    pub(crate) const COLLIDER: Color32 = Color32::from_rgb(0x7f, 0xe0, 0x9a);
    /// A trigger zone, outlined in the view: Solis's teal, apart from the
    /// colliders' green.
    /// What joins two bodies, in the view.
    pub(crate) const JOINT: Color32 = Color32::from_rgb(0xe8, 0xb1, 0x5c);
    pub(crate) const ZONE: Color32 = Color32::from_rgb(0x4f, 0xc2, 0xa8);
    /// A camera area, drawn in the view: orange.
    pub(crate) const CAMERA_AREA: Color32 = Color32::from_rgb(0xe0, 0x91, 0x3d);
    /// A path, drawn in the view: purple, apart from zones and colliders.
    pub(crate) const PATH: Color32 = Color32::from_rgb(0xc7, 0x8b, 0xff);
    /// The small letters before numbers along an axis: across (red), up
    /// (green).
    pub(crate) const AXIS_X_TEXT: Color32 = Color32::from_rgb(0xf0, 0x8a, 0x84);
    /// The axes' arrows in the view: across red, up green.
    pub(crate) const AXIS_X: Color32 = Color32::from_rgb(0xe5, 0x53, 0x4b);
    pub(crate) const AXIS_Y: Color32 = Color32::from_rgb(0x6c, 0xc2, 0x4a);
    /// Forward: blue.
    pub(crate) const AXIS_Z: Color32 = Color32::from_rgb(0x4d, 0x8b, 0xf0);
    pub(crate) const AXIS_Z_TEXT: Color32 = Color32::from_rgb(0x8c, 0xb4, 0xf0);
    /// Behind a 3D level being worked on: straight up, at the horizon and
    /// under it.
    pub(crate) const VIEW_TOP: Color32 = grey(0x14);
    pub(crate) const VIEW_FOOT: Color32 = grey(0x2a);
    pub(crate) const VIEW_UNDER: Color32 = grey(0x1c);
    /// The tools' bar floating in the view: #121212 at 85%.
    pub(crate) const TOOL_BAR: Color32 = Color32::from_rgba_premultiplied(0x0f, 0x0f, 0x0f, 0xd9);
    pub(crate) const AXIS_Y_TEXT: Color32 = Color32::from_rgb(0x8f, 0xd4, 0x7a);
    /// The kinds of file, as dots and icons in the Library.
    pub(crate) const KIND_FOLDER: Color32 = Color32::from_rgb(0xc9, 0xa3, 0x5a);
    pub(crate) const KIND_PICTURE: Color32 = Color32::from_rgb(0xe5, 0x7f, 0x6a);
    pub(crate) const KIND_LEVEL: Color32 = Color32::from_rgb(0x6c, 0xc2, 0x8a);
    pub(crate) const KIND_CLIPS: Color32 = Color32::from_rgb(0xb4, 0x8c, 0xff);
    pub(crate) const KIND_TILE_MAP: Color32 = Color32::from_rgb(0x5f, 0xc4, 0xd6);
    pub(crate) const KIND_ENTITY: Color32 = Color32::from_rgb(0xe0, 0x9a, 0x5c);
    /// Data tables: a warm sand.
    pub(crate) const KIND_TABLE: Color32 = Color32::from_rgb(0xd9, 0xb8, 0x6c);
    /// Game code (`.cas` files): a clear red, apart from saved entities'
    /// orange, which Solis's code colour sat too near.
    /// A screen's colour in the Library.
    pub(crate) const KIND_SCREEN: Color32 = Color32::from_rgb(0x8c, 0xb4, 0xf0);
    pub(crate) const KIND_SKELETON: Color32 = Color32::from_rgb(0xd9, 0xb2, 0x4a);
    /// An effect's kind: a warm spark.
    pub(crate) const KIND_EFFECT: Color32 = Color32::from_rgb(0xf2, 0xa1, 0x4d);
    /// A sound file's dot and icon, as the earlier engine's.
    pub(crate) const KIND_SOUND: Color32 = Color32::from_rgb(0xe8, 0xb0, 0x4a);
    /// A moment's: a hot pink, apart from code's red.
    pub(crate) const KIND_MOMENT: Color32 = Color32::from_rgb(0xf0, 0x7a, 0xb8);
    /// The line a dragged part has snapped to.
    pub(crate) const SNAP_LINE: Color32 = KIND_MOMENT;
    /// A 3D model's.
    pub(crate) const KIND_MATERIAL: Color32 = Color32::from_rgb(0xd9, 0x8f, 0x5c);
    /// A look's.
    pub(crate) const KIND_LOOK: Color32 = Color32::from_rgb(0xb9, 0x8a, 0xe6);
    /// A page of states'.
    pub(crate) const KIND_STATES: Color32 = Color32::from_rgb(0x8f, 0x9d, 0xf5);
    pub(crate) const KIND_MODEL: Color32 = Color32::from_rgb(0x8f, 0xa8, 0xc8);
    pub(crate) const KIND_CODE: Color32 = Color32::from_rgb(0xeb, 0x55, 0x5d);
    /// A flow's: a mint, beside code's red.
    pub(crate) const KIND_FLOW: Color32 = Color32::from_rgb(0x74, 0xd0, 0xb4);
    /// A conversation's colour in the Library: a light lime, apart from
    /// the level's green by its lightness.
    pub(crate) const KIND_CONVERSATION: Color32 = Color32::from_rgb(0xc4, 0xdc, 0x6a);
    /// A warning, as a dot or an icon; an error.
    pub(crate) const WARNING: Color32 = Color32::from_rgb(0xe8, 0xb0, 0x4a);
    /// A keycap's fill when its key sets off two actions.
    pub(crate) const CLASH_FILL: Color32 = mix(WARNING, CARD, 0.14);
    /// The band under the input table saying a key sets off two actions.
    pub(crate) const CLASH_BAND: Color32 = mix(WARNING, CARD, 0.1);
    pub(crate) const ERROR: Color32 = Color32::from_rgb(0xf0, 0x6a, 0x6a);
    /// A sprite sheet's tools, each its own colour so they're told apart
    /// at a glance: New cell's green, Join's violet, Split's amber and
    /// Take away's coral.
    pub(crate) const TOOL_NEW: Color32 = Color32::from_rgb(0x4f, 0xc2, 0x8a);
    pub(crate) const TOOL_JOIN: Color32 = Color32::from_rgb(0xa0, 0x98, 0xf0);
    pub(crate) const TOOL_SPLIT: Color32 = Color32::from_rgb(0xef, 0x9f, 0x27);
    pub(crate) const TOOL_TAKE: Color32 = Color32::from_rgb(0xf0, 0x80, 0x60);
    /// A sprite sheet's collision being edited: the see-through blue laid
    /// over every piece that collides, in its shape.
    pub(crate) const COLLISION_VIEW: Color32 = Color32::from_rgb(0x4a, 0x9c, 0xf0);
    /// A sprite sheet piece's pivot, the dot it stands on its cell by.
    pub(crate) const PIVOT: Color32 = Color32::from_rgb(0xff, 0xcf, 0x4d);
    /// A sprite sheet's animation: its frames' numbers, and its button.
    pub(crate) const ANIMATION: Color32 = Color32::from_rgb(0xaf, 0xa9, 0xec);
    /// The logo's light tile.
    pub(crate) const LOGO_TILE: Color32 = grey(0xe6);
    /// A picked row of a list: the accent mixed into the column.
    pub(crate) const SELECT_ROW: Color32 = mix(ACCENT, PANEL, 0.22);
    /// The outline of what a click in the view would pick.
    pub(crate) const HOVER_OUTLINE: Color32 = mix(ACCENT, VIEWPORT, 0.5);
    /// The accent mixed over the ribbon: a ribbon button that's on.
    pub(crate) const ACTIVE_BUTTON: Color32 = mix(ACCENT, RIBBON, 0.22);
    /// "Up to date", as words.
    pub(crate) const SUCCESS_TEXT: Color32 = Color32::from_rgb(0x8f, 0xd4, 0xa8);
    /// An error, as words.
    pub(crate) const ERROR_TEXT: Color32 = Color32::from_rgb(0xf0, 0x8a, 0x84);
}

/// Sizes, in points.
pub(crate) mod size {
    /// The usual gap between things side by side.
    pub(crate) const GAP: f32 = 6.0;
    /// A line's width.
    pub(crate) const LINE: f32 = 1.0;
    /// A menu row's icon, and a tool's in the view's tool bar.
    pub(crate) const TOOL_ICON: f32 = 15.0;
    /// The view's tool bar: a button's side, the gap between buttons, the
    /// room round them, and how far above the view's foot it floats.
    pub(crate) const TOOL_BUTTON: f32 = 30.0;
    pub(crate) const TOOL_GAP: f32 = 2.0;
    pub(crate) const TOOL_PAD: f32 = 4.0;
    pub(crate) const TOOL_BAR_GAP: f32 = 12.0;
    /// A page's button: its height, and the room each side of its word.
    pub(crate) const PAGE_BUTTON_H: f32 = 30.0;
    pub(crate) const PAGE_BUTTON_PAD: f32 = 14.0;
    /// Between a page's heading and what's under it.
    pub(crate) const PAGE_BLOCK_GAP: f32 = 22.0;
    /// The editor's window the first time it opens (it starts maximised).
    pub(crate) const EDITOR_WINDOW: [f32; 2] = [1440.0, 900.0];
    /// A page's padding (the launcher's pages, Project settings' tab): top
    /// and bottom, then left and right.
    pub(crate) const PAGE_PAD: [f32; 2] = [24.0, 28.0];
    /// A menu row: its height, its room on the left, the gap from icon to
    /// word, and the gap between rows.
    pub(crate) const MENU_ITEM_H: f32 = 36.0;
    pub(crate) const MENU_ITEM_PAD: f32 = 14.0;
    pub(crate) const MENU_ITEM_GAP: f32 = 10.0;
    pub(crate) const MENU_GAP: f32 = 2.0;
    /// A dropdown menu: its row's height, the room round its rows, and
    /// the room each side of a row's words.
    pub(crate) const MENU_ROW_H: f32 = 24.0;
    pub(crate) const MENU_PAD: f32 = 4.0;
    pub(crate) const MENU_ROW_PAD: f32 = 7.0;
    /// The editor's frame, as the design lays it out: the ribbon's
    /// height, the status bar's, a document tab strip's, a side slot's
    /// or the bottom panel's header, and the bottom panel's bar.
    pub(crate) const RIBBON_H: f32 = 44.0;
    pub(crate) const STATUS_BAR_H: f32 = 24.0;
    pub(crate) const DOC_TAB_H: f32 = 30.0;
    pub(crate) const DOC_TAB_PAD: f32 = 12.0;
    pub(crate) const COLUMN_HEADER_H: f32 = 30.0;
    pub(crate) const BOTTOM_BAR_H: f32 = 30.0;
    /// A Console line's height, and its search box's width.
    pub(crate) const CONSOLE_ROW_H: f32 = 18.0;
    pub(crate) const CONSOLE_SEARCH_W: f32 = 180.0;
    /// The Console's command line, along its foot.
    pub(crate) const CONSOLE_LINE_H: f32 = 30.0;
    /// A filter chip's height: the Console's Info, Warnings and Errors.
    pub(crate) const CHIP_H: f32 = 22.0;
    /// A keycap's height, and its least width.
    pub(crate) const KEYCAP: f32 = 22.0;
    /// The room each side of a keycap's words.
    pub(crate) const KEYCAP_PAD: f32 = 7.0;
    /// The room for a removable keycap's ×, and the ×'s size.
    pub(crate) const KEYCAP_CROSS: f32 = 16.0;
    pub(crate) const KEYCAP_CROSS_ICON: f32 = 9.0;
    /// A dashed edge's dashes and gaps.
    pub(crate) const DASH: f32 = 3.0;
    /// The input settings: the card column's width, a table row's
    /// height, the test's stick ring.
    pub(crate) const INPUT_SIDE_W: f32 = 320.0;
    /// Project settings › General's width at most.
    pub(crate) const SETTINGS_W: f32 = 560.0;
    /// A settings page's row, as Solis's: its control column's width, the
    /// room above and under it, the room before it for the changed dot,
    /// the dot, the room over a section's heading, and the widest the
    /// rows go.
    pub(crate) const SETTING_CONTROL_W: f32 = 260.0;
    pub(crate) const SETTING_PAD: f32 = 10.0;
    pub(crate) const SETTING_INDENT: f32 = 14.0;
    /// How high a card of the graphics' order is, on Project settings.
    pub(crate) const ORDER_CARD_H: f32 = 66.0;
    pub(crate) const SETTING_DOT: f32 = 6.0;
    pub(crate) const SECTION_GAP: f32 = 18.0;
    pub(crate) const SETTINGS_PAGE_W: f32 = 760.0;
    /// The search box over a settings page.
    pub(crate) const SEARCH_SETTINGS_W: f32 = 220.0;
    pub(crate) const INPUT_ROW_H: f32 = 34.0;
    pub(crate) const INPUT_RING: f32 = 64.0;
    /// The tab bar's search box, and its list of results.
    pub(crate) const SEARCH_BOX_W: f32 = 380.0;
    pub(crate) const SEARCH_BOX_H: f32 = 24.0;
    pub(crate) const SEARCH_LIST_W: f32 = 460.0;
    pub(crate) const SEARCH_LIST_H: f32 = 360.0;
    pub(crate) const SEARCH_ROW_H: f32 = 26.0;
    /// An empty entity's marker in the view, the same size at any zoom.
    pub(crate) const MARKER: f32 = 16.0;
    /// The view's overlays: how far in from its edges they sit, and a
    /// pill's height and the room either side of its words.
    pub(crate) const OVERLAY_INSET: f32 = 8.0;
    pub(crate) const PILL_H: f32 = 22.0;
    pub(crate) const PILL_PAD: f32 = 8.0;
    /// The small arrow after a pill's words when it opens a menu.
    pub(crate) const PILL_ARROW: f32 = 6.0;
    /// The ribbon's grid box, the room between its rows of small parts,
    /// and how far apart the grid's lines must be on screen to be drawn.
    pub(crate) const GRID_BOX_W: f32 = 64.0;
    /// A compact ribbon row's checkbox (Solis's grid group).
    pub(crate) const RIBBON_CHECK: f32 = 12.0;
    pub(crate) const GRID_LEAST_APART: f32 = 6.0;
    /// A bottom panel's tab: its height and the room each side.
    pub(crate) const BOTTOM_TAB_H: f32 = 26.0;
    pub(crate) const BOTTOM_TAB_PAD: f32 = 10.0;
    /// The room inside a column, at its sides.
    pub(crate) const ROW_PAD: f32 = 12.0;
    pub(crate) const RIBBON_GROUP_PAD: f32 = 10.0;
    pub(crate) const RIBBON_GAP: f32 = 4.0;
    /// A small ribbon row: its height, its icon and its room.
    pub(crate) const RIBBON_ROW_H: f32 = 30.0;
    pub(crate) const RIBBON_ROW_ICON: f32 = 16.0;
    pub(crate) const RIBBON_ROW_PAD: f32 = 9.0;
    /// A small icon: on a tab, a row, the status bar.
    pub(crate) const ICON_SMALL: f32 = 13.0;
    /// The status bar's dot, and the gap between its parts.
    pub(crate) const STATUS_DOT: f32 = 6.0;
    pub(crate) const STATUS_GAP: f32 = 14.0;
    /// A field: its height, the room each side of its words, its
    /// label's column in a card's row.
    pub(crate) const FIELD_H: f32 = 24.0;
    /// The widest the pop-up over the view saying something broke is.
    pub(crate) const BROKEN_BAR_W: f32 = 460.0;
    pub(crate) const FIELD_PAD: f32 = 7.0;
    pub(crate) const FIELD_LABEL_W: f32 = 84.0;
    /// A slider's knob, across; its track's thickness; the number box
    /// beside it, as Solis's.
    pub(crate) const SLIDER_KNOB: f32 = 13.0;
    /// A place on the pad something is pinned to, and the room between two.
    pub(crate) const PIN_CELL: f32 = 18.0;
    pub(crate) const PIN_GAP: f32 = 3.0;
    pub(crate) const SLIDER_TRACK: f32 = 4.0;
    pub(crate) const SLIDER_NUMBER_W: f32 = 64.0;
    /// A checkbox's side, and an icon button's.
    pub(crate) const CHECKBOX: f32 = 12.0;
    pub(crate) const ICON_BUTTON: f32 = 26.0;
    /// Inside a card in Properties, and between its rows.
    pub(crate) const PANEL_CARD_PAD: f32 = 10.0;
    pub(crate) const ROW_GAP: f32 = 4.0;
    /// Between Properties' cards.
    pub(crate) const CARD_GAP: f32 = 10.0;
    /// A colour's swatch in its box.
    pub(crate) const SWATCH: f32 = 14.0;
    /// The colour picker: its width, its square's height, its strips'
    /// height, the see-through box's width, and its swatches and the gap
    /// between them.
    pub(crate) const PICKER_W: f32 = 228.0;
    pub(crate) const PICKER_SQUARE_H: f32 = 140.0;
    pub(crate) const PICKER_STRIP_H: f32 = 12.0;
    pub(crate) const PICKER_ALPHA_W: f32 = 72.0;
    pub(crate) const PICKER_SWATCH: f32 = 15.0;
    pub(crate) const PICKER_SWATCH_GAP: f32 = 4.0;
    pub(crate) const PICKER_PAD: f32 = 6.0;
    /// A tree's row: its height, how far in each level of children
    /// goes, the fold arrow's room and size, and a row's icon.
    pub(crate) const TREE_ROW_H: f32 = 24.0;
    pub(crate) const TREE_LEVEL: f32 = 18.0;
    pub(crate) const TREE_FOLD_W: f32 = 14.0;
    pub(crate) const FOLD_ICON: f32 = 9.0;
    pub(crate) const ROW_ICON: f32 = 12.0;
    /// The Library: its folder column's width, its header's height, a
    /// tile's side, the room under it for its name and kind, the gap
    /// between tiles, and a kind's icon on a tile.
    pub(crate) const LIBRARY_FOLDERS_W: f32 = 180.0;
    pub(crate) const LIBRARY_HEAD_H: f32 = 28.0;
    pub(crate) const LIBRARY_TILE: f32 = 62.0;
    pub(crate) const LIBRARY_TILE_WORDS: f32 = 34.0;
    pub(crate) const LIBRARY_TILE_GAP: f32 = 10.0;
    pub(crate) const LIBRARY_ICON: f32 = 24.0;
    /// A pop-up's width and the room inside it; Cut picture's board.
    pub(crate) const DIALOG_W: f32 = 560.0;
    pub(crate) const DIALOG_PAD: f32 = 20.0;
    /// The New project pop-up's width.
    pub(crate) const NEW_PROJECT_W: f32 = 480.0;
    /// A template's tile in a pop-up (New entity's): the picture's
    /// height over its name, the name's room, and the gap between tiles.
    pub(crate) const TEMPLATE_TILE_H: f32 = 64.0;
    pub(crate) const TEMPLATE_WORDS_H: f32 = 22.0;
    pub(crate) const TEMPLATE_GAP: f32 = 10.0;
    /// The Clips page: its list's and settings' widths, the strip of
    /// frames' height, and a frame's tile.
    pub(crate) const CLIPS_LIST_W: f32 = 200.0;
    pub(crate) const CLIPS_SETTINGS_W: f32 = 300.0;
    /// The narrowest the Clips page's three columns become, in a narrow
    /// window: the clip list, the settings, and the frames between them.
    pub(crate) const CLIPS_LIST_MIN_W: f32 = 120.0;
    pub(crate) const CLIPS_SETTINGS_MIN_W: f32 = 220.0;
    pub(crate) const CLIPS_MIDDLE_MIN_W: f32 = 200.0;
    pub(crate) const CLIP_STRIP_H: f32 = 80.0;
    pub(crate) const CLIP_FRAME: f32 = 56.0;
    /// A tile to paint with in Properties.
    pub(crate) const PALETTE_TILE: f32 = 30.0;
    /// A problem's row: its height, its room on the left, its icon.
    pub(crate) const PROBLEM_ROW_H: f32 = 26.0;
    pub(crate) const PROBLEM_ROW_PAD: f32 = 14.0;
    /// A row of the Changes tab: tall enough for its buttons.
    pub(crate) const CHANGE_ROW_H: f32 = 36.0;
    pub(crate) const PROBLEM_ICON: f32 = 13.0;
    /// How far either side of an edge the pointer can grab it.
    pub(crate) const EDGE_REACH: f32 = 3.0;
    /// The File menu's width.
    pub(crate) const FILE_MENU_W: f32 = 220.0;
    /// Room kept at a menu row's right for its key.
    pub(crate) const MENU_AFTER_W: f32 = 24.0;
    /// A segmented switch: a choice's height, the room each side of its
    /// word, and the well's room round the choices.
    pub(crate) const SEGMENT_H: f32 = 20.0;
    pub(crate) const SEGMENT_PAD: f32 = 9.0;
    pub(crate) const SEGMENT_WELL_PAD: f32 = 2.0;
    /// Inside a card.
    pub(crate) const CARD_PAD: f32 = 16.0;
    /// The accent line under a tab in front.
    pub(crate) const TAB_UNDERLINE: f32 = 2.0;
    /// How far the logo sits inside its light tile.
    pub(crate) const LOGO_INSET: f32 = 2.0;

    /// Rounded corners.
    pub(crate) mod radius {
        /// A dropdown menu's row.
        pub(crate) const SMALL: u8 = 4;
        /// A small control: the logo's tile.
        pub(crate) const CONTROL: u8 = 5;
        /// A button; a tab's top.
        pub(crate) const TAB: u8 = 6;
        /// A menu row.
        pub(crate) const MENU: u8 = 7;
        /// A card.
        pub(crate) const CARD: u8 = 8;
        /// A project's card.
        pub(crate) const PROJECT_CARD: u8 = 10;
    }

    /// The launcher's own sizes.
    pub(crate) mod launcher {
        /// The launcher's window the first time it opens, and the smallest
        /// it gets.
        pub(crate) const WINDOW: [f32; 2] = [1000.0, 640.0];
        pub(crate) const MIN_WINDOW: [f32; 2] = [760.0, 520.0];
        /// The column down the left: its width, and its padding (top and
        /// bottom, then left and right).
        pub(crate) const SIDE_W: f32 = 210.0;
        pub(crate) const SIDE_PAD: [f32; 2] = [16.0, 10.0];
        /// The logo at the column's top, the gap to the name beside it,
        /// and the gap from them to the first page.
        pub(crate) const LOGO: f32 = 30.0;
        pub(crate) const LOGO_GAP: f32 = 10.0;
        pub(crate) const BRAND_GAP: f32 = 22.0;
        /// A recent project's card, and the gap between cards.
        pub(crate) const PROJECT_CARD_W: f32 = 260.0;
        pub(crate) const PROJECT_CARD_H: f32 = 96.0;
        pub(crate) const CARD_GAP: f32 = 16.0;
        /// A kind of game to choose for a new project: its card, and the
        /// picture at its top.
        pub(crate) const KIND_CARD_H: f32 = 168.0;
        pub(crate) const KIND_PICTURE_H: f32 = 100.0;
    }
}

/// A graph's node's head, by the job the node does.
pub(crate) mod node {
    use super::Color32;

    /// Starts a line, and ends one.
    pub(crate) const STARTS: Color32 = Color32::from_rgb(0x4a, 0x3d, 0x73);
    /// Chooses which way a line goes.
    pub(crate) const CHOOSES: Color32 = Color32::from_rgb(0x24, 0x47, 0x2c);
    /// A state.
    pub(crate) const STATE: Color32 = Color32::from_rgb(0x17, 0x7a, 0x68);
    /// Does something to an entity.
    pub(crate) const ENTITY: Color32 = Color32::from_rgb(0x2f, 0x4a, 0x70);
    /// Changes what's seen.
    pub(crate) const SEEN: Color32 = Color32::from_rgb(0x23, 0x80, 0x9e);
    /// Changes the world.
    pub(crate) const WORLD: Color32 = Color32::from_rgb(0x66, 0x48, 0x2c);
    /// Makes a sound.
    pub(crate) const SOUND: Color32 = Color32::from_rgb(0x7a, 0x2f, 0x36);
    /// Gives a value, or sets a variable.
    pub(crate) const VALUE: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);
    /// An operator.
    pub(crate) const OPERATOR: Color32 = Color32::from_rgb(0x47, 0x47, 0x47);
    /// One of the project's own.
    pub(crate) const OWN: Color32 = Color32::from_rgb(0x80, 0x62, 0x1c);
}

/// A value's colour, by its type: its slots and its lines.
pub(crate) mod value {
    use super::Color32;

    pub(crate) const WHOLE: Color32 = Color32::from_rgb(0x2f, 0x62, 0xe0);
    pub(crate) const NUMBER: Color32 = Color32::from_rgb(0x7c, 0xc8, 0xff);
    pub(crate) const BOOL: Color32 = Color32::from_rgb(0xe5, 0x48, 0x4d);
    pub(crate) const CHOICE: Color32 = Color32::from_rgb(0x1f, 0xa3, 0x8c);
    pub(crate) const ENTITY: Color32 = Color32::from_rgb(0xf2, 0x99, 0x4a);
    pub(crate) const WORDS: Color32 = Color32::from_rgb(0xe8, 0x38, 0xc8);
    pub(crate) const PLACE: Color32 = Color32::from_rgb(0xff, 0xd2, 0x57);
    pub(crate) const COLOUR: Color32 = Color32::from_rgb(0xa9, 0xdd, 0x4b);
    /// Any type, until something is joined.
    pub(crate) const OPEN: Color32 = Color32::from_rgb(0x8f, 0x8f, 0x8f);
}

/// The type: Inter at four weights for words, and JetBrains Mono for
/// numbers, keys and versions, as the design has them.
pub(crate) mod text {
    use super::{FontFamily, FontId};

    pub(super) const MEDIUM: &str = "Inter Medium";
    pub(super) const SEMIBOLD: &str = "Inter SemiBold";
    pub(crate) const BOLD: &str = "Inter Bold";

    /// The interface's usual size.
    pub(crate) const UI_SIZE: f32 = 12.0;

    fn named(size: f32, family: &str) -> FontId {
        FontId::new(size, FontFamily::Name(family.into()))
    }

    /// Ordinary words at `size`.
    pub(crate) fn regular(size: f32) -> FontId {
        FontId::new(size, FontFamily::Proportional)
    }

    /// A tab at rest: 12, regular.
    pub(crate) fn tab() -> FontId {
        regular(UI_SIZE)
    }

    /// The tab in front, and a plain button's word: 12, medium.
    pub(crate) fn tab_active() -> FontId {
        named(UI_SIZE, MEDIUM)
    }

    /// The main button's word: 12, semibold.
    pub(crate) fn button_primary() -> FontId {
        named(UI_SIZE, SEMIBOLD)
    }

    /// A page's title: 22, bold.
    pub(crate) fn page_title() -> FontId {
        named(22.0, BOLD)
    }

    /// The line under a page's title: 12.5, regular.
    pub(crate) fn page_subtitle() -> FontId {
        regular(12.5)
    }

    /// A menu row: 13, medium.
    pub(crate) fn menu_item() -> FontId {
        named(13.0, MEDIUM)
    }

    /// The program's name in the launcher, and a card's title: 13,
    /// semibold.
    pub(crate) fn card_name() -> FontId {
        named(13.0, SEMIBOLD)
    }

    /// A setting's name: 12.5, medium.
    pub(crate) fn setting_name() -> FontId {
        named(12.5, MEDIUM)
    }

    /// Quiet words under a name; a row's value: 11.5, regular.
    pub(crate) fn setting_hint() -> FontId {
        regular(11.5)
    }

    /// A ribbon button's word: 13, regular, bigger than a tab's so the
    /// ribbon reads easily.
    pub(crate) fn ribbon_button() -> FontId {
        regular(13.0)
    }

    /// A ribbon button's word, and a ribbon group's label: 10, regular.
    pub(crate) fn ribbon_label() -> FontId {
        regular(10.0)
    }

    /// A column's title: 11.5, semibold.
    pub(crate) fn column_title() -> FontId {
        named(11.5, SEMIBOLD)
    }

    /// A row of a list, a field's label: 11.5, regular.
    pub(crate) fn row() -> FontId {
        regular(11.5)
    }

    /// A card's title in Properties: 12, semibold.
    pub(crate) fn card_title() -> FontId {
        named(UI_SIZE, SEMIBOLD)
    }

    /// A tile's name and kind: 10.5, regular.
    pub(crate) fn tile_name() -> FontId {
        regular(10.5)
    }

    /// A segmented switch's words: 11, medium.
    pub(crate) fn segment() -> FontId {
        named(11.0, MEDIUM)
    }

    /// Small words: a version under a name.
    pub(crate) fn small() -> FontId {
        regular(11.0)
    }

    /// Numbers, keys, times and versions: mono, 11.
    pub(crate) fn mono() -> FontId {
        FontId::monospace(11.0)
    }

    /// A tool's key in the corner of its button: mono, 8.
    pub(crate) fn tool_key() -> FontId {
        FontId::monospace(8.0)
    }
}

fn add_font(fonts: &mut FontDefinitions, name: &str, data: &'static [u8]) {
    fonts
        .font_data
        .insert(name.into(), Arc::new(FontData::from_static(data)));
}

/// Inter at four weights, in front of egui's own fonts (kept for
/// symbols), with a family for each weight.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    add_font(
        &mut fonts,
        "Inter",
        include_bytes!("../../assets/fonts/Inter-Regular.ttf"),
    );
    add_font(
        &mut fonts,
        text::MEDIUM,
        include_bytes!("../../assets/fonts/Inter-Medium.ttf"),
    );
    add_font(
        &mut fonts,
        text::SEMIBOLD,
        include_bytes!("../../assets/fonts/Inter-SemiBold.ttf"),
    );
    add_font(
        &mut fonts,
        text::BOLD,
        include_bytes!("../../assets/fonts/Inter-Bold.ttf"),
    );
    add_font(
        &mut fonts,
        "JetBrains Mono",
        include_bytes!("../../assets/fonts/JetBrainsMonoNL-Regular.ttf"),
    );
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "JetBrains Mono".into());
    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    proportional.insert(0, "Inter".into());
    let fallbacks: Vec<String> = proportional.iter().skip(1).cloned().collect();
    for weight in [text::MEDIUM, text::SEMIBOLD, text::BOLD] {
        let mut family = vec![weight.to_string()];
        family.extend(fallbacks.iter().cloned());
        fonts
            .families
            .insert(FontFamily::Name(weight.into()), family);
    }
    fonts
}

/// The family a project's font, by its name, is drawn in on screens.
pub(crate) fn project_family(name: &str) -> FontFamily {
    FontFamily::Name(format!("project font: {name}").into())
}

/// Whether `data` is a font the window can read.
pub(crate) fn readable_font(data: &[u8]) -> bool {
    skrifa::FontRef::from_index(data, 0).is_ok()
}

/// Gives the window the editor's fonts and the project's `fonts` (each its
/// name and its file's bytes, read already: see [`readable_font`]), each a
/// family of its own ([`project_family`]), falling back on the editor's
/// for any letter it lacks.
pub(crate) fn apply_fonts(ctx: &egui::Context, fonts: &[(String, Arc<Vec<u8>>)]) {
    let mut all = self::fonts();
    let fallbacks: Vec<String> = all
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    for (name, data) in fonts {
        let key = format!("project font: {name}");
        all.font_data.insert(
            key.clone(),
            Arc::new(FontData::from_owned(data.as_ref().clone())),
        );
        let mut family = vec![key];
        family.extend(fallbacks.iter().cloned());
        all.families.insert(project_family(name), family);
    }
    ctx.set_fonts(all);
}

/// Gives the window the look: fonts and colours.
pub(crate) fn apply(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    let mut visuals = Visuals::dark();
    visuals.panel_fill = colour::APP;
    visuals.override_text_color = Some(colour::TEXT_BODY);
    // Dropdown menus: the column's grey with a strong line round it, its
    // corners rounded as a menu row's, and no shadow.
    visuals.window_fill = colour::RIBBON;
    visuals.window_stroke = egui::Stroke::new(size::LINE, colour::STRONG_LINE);
    visuals.menu_corner_radius = egui::CornerRadius::same(size::radius::MENU);
    visuals.popup_shadow = egui::Shadow::NONE;
    ctx.set_visuals(visuals);
    ctx.global_style_mut(|style| {
        style.spacing.menu_margin = egui::Margin::same(size::MENU_PAD as i8);
    });
}
