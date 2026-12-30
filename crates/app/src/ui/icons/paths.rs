//! The icon table: every icon's name and its drawing, as path text on a
//! 16 × 16 grid ([`super::reader`] says how the text is read).
//!
//! The drawings are the project lead's own, from the design's screens and
//! the earlier engine's table. Only the icons Cascade uses are here: each
//! comes over when a feature needs it. Nothing is taken from an icon
//! library or another program.
//!
//! An entry is the icon's name in code, its name in the design's files,
//! how heavy its lines are ([`Weight`]), and its parts: `lines` are
//! stroked, `fills` filled, `dashed` stroked in dashes (so long on, so
//! long off, in grid units), `faint` stroked at half strength.

/// How heavy an icon's lines are, as the design draws that kind of icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Weight {
    /// Nearly every icon.
    Line,
    /// Small marks that must carry: an error's cross, a warning, close,
    /// back.
    Mark,
}

/// One icon's drawing: its parts, each a list of paths.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Drawing {
    /// How heavy its lines are.
    pub(crate) weight: Weight,
    /// Paths stroked with the icon's colour.
    pub(crate) lines: &'static [&'static str],
    /// Paths filled with it.
    pub(crate) fills: &'static [&'static str],
    /// Paths stroked in dashes.
    pub(crate) dashed: &'static [&'static str],
    /// A dash's length and the gap after it, in grid units.
    pub(crate) dash: [f32; 2],
    /// Paths stroked at half strength.
    pub(crate) faint: &'static [&'static str],
}

macro_rules! icons {
    (@dash) => {
        [0.0, 0.0]
    };
    (@dash $on:literal, $off:literal) => {
        [$on, $off]
    };
    ($(
        $(#[$doc:meta])*
        $name:ident = $label:literal, $weight:ident
        $(, lines: [$($line:literal),* $(,)?])?
        $(, fills: [$($fill:literal),* $(,)?])?
        $(, dashed($on:literal, $off:literal): [$($dash:literal),* $(,)?])?
        $(, faint: [$($faint:literal),* $(,)?])?
        ;
    )*) => {
        /// An icon: a small line drawing on a tab, a button or a row.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub(crate) enum Icon {
            $($(#[$doc])* $name,)*
        }

        impl Icon {
            /// Every icon, in the table's order.
            pub(crate) const ALL: &'static [Self] = &[$(Self::$name),*];

            /// The icon's drawing.
            pub(crate) fn drawing(self) -> Drawing {
                match self {
                    $(Self::$name => Drawing {
                        weight: Weight::$weight,
                        lines: &[$($($line),*)?],
                        fills: &[$($($fill),*)?],
                        dashed: &[$($($dash),*)?],
                        dash: icons!(@dash $($on, $off)?),
                        faint: &[$($($faint),*)?],
                    },)*
                }
            }
        }
    };
}

icons! {
    /// A chevron pointing left: Back to the editor.
    ChevronLeft = "chevron-left", Mark,
        lines: ["M10 3L5 8l5 5"];
    /// Four tiles: Projects.
    FourSquares = "four-squares", Line,
        lines: [
            "M3 2h3a1 1 0 0 1 1 1v3a1 1 0 0 1 -1 1h-3a1 1 0 0 1 -1 -1v-3a1 1 0 0 1 1 -1z",
            "M10 2h3a1 1 0 0 1 1 1v3a1 1 0 0 1 -1 1h-3a1 1 0 0 1 -1 -1v-3a1 1 0 0 1 1 -1z",
            "M3 9h3a1 1 0 0 1 1 1v3a1 1 0 0 1 -1 1h-3a1 1 0 0 1 -1 -1v-3a1 1 0 0 1 1 -1z",
            "M10 9h3a1 1 0 0 1 1 1v3a1 1 0 0 1 -1 1h-3a1 1 0 0 1 -1 -1v-3a1 1 0 0 1 1 -1z",
        ];
    /// An arrow into a tray: Updates.
    Import = "import", Line,
        lines: ["M8 2v8M4.5 6.5L8 10l3.5-3.5M2.5 12.5v1h11v-1"];

    /// An arrow out of a tray: Export.
    Export = "export", Line,
        lines: ["M8 10v-8M4.5 5.5L8 2l3.5 3.5M2.5 12.5v1h11v-1"];

    /// A cog: Project settings.
    Gear = "gear", Line,
        lines: [
            "M5.5 8a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0 -5 0z",
            "M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4",
        ];
    /// An arrow bending back: Undo.
    Undo = "undo", Line,
        lines: ["M5.5 3.5l-3 3 3 3", "M2.5 6.5H10a3.5 3.5 0 010 7H6.5"];
    /// An arrow bending forward: Redo.
    Redo = "redo", Line,
        lines: ["M10.5 3.5l3 3-3 3", "M13.5 6.5H6a3.5 3.5 0 000 7h3.5"];
    /// A triangle: Play.
    Play = "play", Line,
        fills: ["M4 2.5l9 5.5-9 5.5z"];
    /// Two bars: Pause.
    Pause = "pause", Line,
        lines: [
            "M4.5 3h1.5a0.5 0.5 0 0 1 0.5 0.5v9a0.5 0.5 0 0 1 -0.5 0.5h-1.5a0.5 0.5 0 0 1 -0.5 -0.5v-9a0.5 0.5 0 0 1 0.5 -0.5z",
            "M10 3h1.5a0.5 0.5 0 0 1 0.5 0.5v9a0.5 0.5 0 0 1 -0.5 0.5h-1.5a0.5 0.5 0 0 1 -0.5 -0.5v-9a0.5 0.5 0 0 1 0.5 -0.5z",
        ];
    /// A little ghost-like figure: a sprite.
    Sprite = "sprite", Line,
        lines: ["M4 13.5V7a4 4 0 018 0v6.5l-2-1.6-2 1.6-2-1.6z"],
        fills: [
            "M5.7 7a0.8 0.8 0 1 0 1.6 0a0.8 0.8 0 1 0 -1.6 0z",
            "M8.7 7a0.8 0.8 0 1 0 1.6 0a0.8 0.8 0 1 0 -1.6 0z",
        ];
    /// A tree of rows: the Level panel.
    Level = "level-tree", Line,
        lines: ["M2.5 3h5", "M4 3v9.5h2.5", "M4 7.75h2.5", "M8.5 7.75h5", "M8.5 12.5h5"];
    /// Hills and a sun: a level file.
    LevelFile = "level", Line,
        lines: ["M1.5 13L6 6.5l3 4 2-2.5 3.5 5z", "M10 4.5a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0 -3 0z"];
    /// Three sliders: Properties.
    Properties = "properties", Line,
        lines: ["M2.5 4H5M7 4h6.5", "M2.5 8H5M7 8h6.5", "M2.5 12H5M7 12h6.5"];
    /// A prompt on a screen: the Console's tab.
    Console = "console", Line,
        lines: [
            "M3.5 3h9a1.5 1.5 0 0 1 1.5 1.5v7a1.5 1.5 0 0 1 -1.5 1.5h-9a1.5 1.5 0 0 1 -1.5 -1.5v-7a1.5 1.5 0 0 1 1.5 -1.5z",
            "M4.5 6.5L7 8.5l-2.5 2",
            "M8.5 10.5h3",
        ];
    /// An i in a ring: the Console's Info.
    Info = "info", Line,
        lines: ["M2 8a6 6 0 1 0 12 0a6 6 0 1 0 -12 0z", "M8 7.5V11"],
        fills: ["M7.15 5.2a0.85 0.85 0 1 0 1.7 0a0.85 0.85 0 1 0 -1.7 0z"];
    /// Three dots: a menu of more.
    More = "more", Line,
        fills: [
            "M2.3 8a1.2 1.2 0 1 0 2.4 0a1.2 1.2 0 1 0 -2.4 0z",
            "M6.8 8a1.2 1.2 0 1 0 2.4 0a1.2 1.2 0 1 0 -2.4 0z",
            "M11.3 8a1.2 1.2 0 1 0 2.4 0a1.2 1.2 0 1 0 -2.4 0z",
        ];
    /// Two chevrons closing on a bar: fold every family.
    FoldAll = "fold-all", Mark,
        lines: ["M3 8h10", "M5 3l3 3 3-3", "M5 13l3-3 3 3"];
    /// A magnifying glass: search.
    Search = "search", Line,
        lines: ["M2.5 7a4.5 4.5 0 1 0 9 0a4.5 4.5 0 1 0 -9 0z", "M10.5 10.5L14 14"];
    /// One sheet over another: Console › Copy.
    Copy = "copy", Line,
        lines: [
            "M6.5 5.5h6a1 1 0 0 1 1 1v6a1 1 0 0 1 -1 1h-6a1 1 0 0 1 -1 -1v-6a1 1 0 0 1 1 -1z",
            "M3.5 10.5h-1v-8h8v1",
        ];
    /// A bin with its lid: Console › Clear.
    Trash = "trash", Line,
        lines: ["M2.5 4.5h11", "M6 4.5v-2h4v2", "M4 4.5l.5 9h7l.5-9", "M6.75 7v4M9.25 7v4"];
    /// A folder: the Library.
    Library = "folder", Line,
        lines: ["M1.5 4.5a1 1 0 011-1h3.5l1.5 1.5h6a1 1 0 011 1v6.5a1 1 0 01-1 1h-11a1 1 0 01-1-1z"];
    /// A warning sign drawn as an outline: Problems.
    WarningOutline = "warning-outline", Mark,
        lines: ["M8 2l6.5 11.5h-13z", "M8 6.5v3"];
    /// A chevron pointing up: open a folded panel again.
    ChevronUp = "chevron-up", Mark,
        lines: ["M4 10l4-4 4 4"];
    /// A chevron pointing down: a dropdown's arrow.
    ChevronDown = "chevron-down", Mark,
        lines: ["M4 6l4 4 4-4"];
    /// A tick: a checkbox that's on.
    Check = "check", Line,
        lines: ["M3 8.5l3 3 7-7"];
    /// An arrow round to its start: put back as made.
    Reset = "reset", Line,
        lines: ["M3 8a5 5 0 101.5-3.6", "M3 2.5v3h3"];
    /// A chevron pointing right: a folded family.
    ChevronRight = "chevron-right", Mark,
        lines: ["M6 4l4 4-4 4"];
    /// A point with three spokes: an entity with nothing to see.
    Empty = "empty", Line,
        lines: ["M8 9V2.5", "M8 9l-5.5 3.5", "M8 9l5.5 3.5"],
        fills: ["M6.7 9a1.3 1.3 0 1 0 2.6 0a1.3 1.3 0 1 0 -2.6 0z"];
    /// A film camera: an entity the game can look through.
    Camera = "camera", Line,
        lines: [
            "M2.5 4.5h7a1 1 0 0 1 1 1v5a1 1 0 0 1 -1 1h-7a1 1 0 0 1 -1 -1v-5a1 1 0 0 1 1 -1z",
            "M10.5 7l4-2v6l-4-2",
        ];
    /// Two links of a chain: a copy, linked to its saved entity file.
    Link = "link", Line,
        lines: [
            "M6.5 9.5l3-3",
            "M7 4.5l1.5-1.5a2.5 2.5 0 013.5 3.5L10.5 8",
            "M9 11.5L7.5 13a2.5 2.5 0 01-3.5-3.5L5.5 8",
        ];
    /// An entity's three spokes in a frame: a saved entity's file.
    EntityFile = "entity-file", Line,
        lines: [
            "M3.5 2.5h9a1 1 0 0 1 1 1v9a1 1 0 0 1 -1 1h-9a1 1 0 0 1 -1 -1v-9a1 1 0 0 1 1 -1z",
            "M8 8.5V5",
            "M8 8.5l-3 2",
            "M8 8.5l3 2",
        ];
    /// A table: its frame, a heading row, a row and a column (a data
    /// table).
    Table = "table", Line,
        lines: ["M2.5 3h11v10h-11z", "M2.5 6.5h11", "M2.5 9.75h11", "M6.5 3v10"];
    /// Angle brackets round a slash: game code, a component written in code.
    Code = "code", Line,
        lines: ["M5.5 4.5L2 8l3.5 3.5", "M10.5 4.5L14 8l-3.5 3.5", "M9 3L7 13"];
    /// A page with angle brackets: a `.cas` file of game code.
    CodeFile = "code-file", Line,
        lines: [
            "M3.5 2.5H9l3.5 3.5v7.5h-9z",
            "M9 2.5V6h3.5",
            "M7 8.5L5.5 10 7 11.5",
            "M9 8.5l1.5 1.5L9 11.5",
        ];
    /// Two boxes joined by a line: a flow, game code made of nodes.
    Flow = "flow", Line,
        lines: [
            "M2.5 2.5h4.5v3.5h-4.5z",
            "M9 10h4.5v3.5h-4.5z",
            "M7 4.25h4.25V10",
        ];
    /// An arrow leaving a box: opens outside the editor (Open code).
    External = "external", Line,
        lines: ["M7 3.5H3.5v9h9V9", "M9.5 2.5h4v4", "M13.5 2.5L8 8"];
    /// A page of lines: a file of a kind Cascade doesn't use.
    TextFile = "text-file", Line,
        lines: ["M3.5 2.5H9l3.5 3.5v7.5h-9z", "M9 2.5V6h3.5", "M5.5 8.5h5M5.5 11h3.5"];
    /// A strip of film: clips.
    Clips = "clips", Line,
        lines: [
            "M3 3.5h10a1 1 0 0 1 1 1v7a1 1 0 0 1 -1 1h-10a1 1 0 0 1 -1 -1v-7a1 1 0 0 1 1 -1z",
            "M5 3.5v9M11 3.5v9",
            "M2 6.5h3M2 9.5h3M11 6.5h3M11 9.5h3",
        ];
    /// A cross: close, remove.
    /// A mouse pointer: the Select tool.
    Select = "select", Line,
        lines: ["M3 2l9 5-4 1.2L6.2 12z"];
    /// A cross of four arrows: the Move tool.
    Move = "move", Line,
        lines: ["M8 1.5v13M1.5 8h13M8 1.5L6 3.5M8 1.5l2 2M8 14.5l-2-2M8 14.5l2-2M1.5 8l2-2M1.5 8l2 2M14.5 8l-2-2M14.5 8l-2 2"];
    /// Two triangles either side of a line: mirroring a tile. Drawn for
    /// Cascade.
    Mirror = "mirror", Line,
        lines: ["M8 2v2.5M8 6.8v2.4M8 11.5v2.5", "M5.8 4.5v7H1.8z", "M10.2 4.5v7h4z"];
    /// Most of a ring, ending in an arrow: the Turn tool.
    Rotate = "rotate", Line,
        lines: ["M13 8a5 5 0 11-1.5-3.6M13 2.5v3h-3"];
    /// A square with an arrow leaving its corner: the Size tool.
    Scale = "scale", Line,
        lines: [
            "M3 6h6a1 1 0 0 1 1 1v6a1 1 0 0 1 -1 1h-6a1 1 0 0 1 -1 -1v-6a1 1 0 0 1 1 -1z",
            "M9 2h5v5M14 2L8.5 7.5",
        ];
    /// Two bones at a joint, each end a ring: a skeleton.
    Bones = "bones", Line,
        lines: [
            "M1.6 12.6a1.4 1.4 0 1 0 2.8 0a1.4 1.4 0 1 0 -2.8 0z",
            "M5.6 4.6a1.4 1.4 0 1 0 2.8 0a1.4 1.4 0 1 0 -2.8 0z",
            "M11.6 10.6a1.4 1.4 0 1 0 2.8 0a1.4 1.4 0 1 0 -2.8 0z",
            "M3.6 11.3l2.8-5.4",
            "M8.2 5.7l3.6 4",
        ];
    /// Three points joined by a line that bends: a path. Drawn for Cascade.
    Route = "route", Line,
        lines: [
            "M1.6 12.4a1.4 1.4 0 1 0 2.8 0a1.4 1.4 0 1 0 -2.8 0z",
            "M6.6 4a1.4 1.4 0 1 0 2.8 0a1.4 1.4 0 1 0 -2.8 0z",
            "M11.6 10.4a1.4 1.4 0 1 0 2.8 0a1.4 1.4 0 1 0 -2.8 0z",
            "M3.6 11.1l3.5-5.8",
            "M8.9 5.3l3.5 3.8",
        ];
    /// A speech bubble: a conversation.
    Talk = "speech", Line,
        lines: ["M3.5 3h9a1.5 1.5 0 0 1 1.5 1.5v5a1.5 1.5 0 0 1 -1.5 1.5h-5l-3 2.5v-2.5h-1a1.5 1.5 0 0 1 -1.5 -1.5v-5a1.5 1.5 0 0 1 1.5 -1.5z"];
    /// A four-pointed spark: an effect.
    Sparkle = "sparkle", Line,
        lines: ["M8 1.8L9.3 6.7L14.2 8L9.3 9.3L8 14.2L6.7 9.3L1.8 8L6.7 6.7Z"];
    /// A burst with short rays: a moment. Drawn for Cascade.
    Moment = "moment", Line,
        lines: ["M8 5.4a2.6 2.6 0 1 0 0 5.2a2.6 2.6 0 1 0 0 -5.2z", "M8 1.5v1.8M8 12.7v1.8M1.5 8h1.8M12.7 8h1.8M3.4 3.4l1.3 1.3M11.3 11.3l1.3 1.3M12.6 3.4l-1.3 1.3M4.7 11.3l-1.3 1.3"];
    /// A speaker with a sound wave: a sound.
    Sound = "speaker", Line,
        lines: ["M3 6v4h3l4 3V3L6 6z", "M12 6a3 3 0 010 4"];
    /// Words: a text on a screen.
    Words = "text", Line,
        lines: ["M3.5 5V3h9v2", "M8 3v10", "M6 13h4"];
    /// A picture on a screen.
    Picture = "picture", Line,
        lines: [
            "M3.5 2h9a1.5 1.5 0 0 1 1.5 1.5v9a1.5 1.5 0 0 1 -1.5 1.5h-9a1.5 1.5 0 0 1 -1.5 -1.5v-9a1.5 1.5 0 0 1 1.5 -1.5z",
            "M2 11l4-4 3 3 2-2 3 3",
        ];
    /// A button on a screen.
    Button = "button", Line,
        lines: [
            "M3.5 4.5h9a2 2 0 0 1 2 2v3a2 2 0 0 1 -2 2h-9a2 2 0 0 1 -2 -2v-3a2 2 0 0 1 2 -2z",
            "M5 8h6",
        ];
    /// Sliders: a bar on a screen, and values to try.
    Sliders = "sliders", Line,
        lines: [
            "M2 4h7M12 4h2M2 12h2M7 12h7",
            "M9 4a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0 -3 0z",
            "M4 12a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0 -3 0z",
        ];
    /// Lines one under the other: a list on a screen.
    Lines = "lines", Line,
        lines: ["M2 4h12M2 8h8M2 12h5"];
    /// An eye struck through: hidden as it starts.
    EyeOff = "eye-off", Line,
        lines: [
            "M1.5 8s2.5-4.5 6.5-4.5S14.5 8 14.5 8 12 12.5 8 12.5 1.5 8 1.5 8z",
            "M6 8a2 2 0 1 0 4 0a2 2 0 1 0 -4 0z",
            "M3 13L13 3",
        ];
    /// An ellipse on a screen.
    Ellipse = "ellipse", Line,
        lines: ["M8 3.5c3.3 0 6 2 6 4.5s-2.7 4.5-6 4.5-6-2-6-4.5 2.7-4.5 6-4.5z"];
    /// A pen: drawing a shape point by point.
    Pen = "pen", Line,
        lines: ["M8 2l3.5 6-1.5 4H6L4.5 8z", "M8 2v5.5", "M5 14h6"],
        fills: ["M7 8.5a1 1 0 1 0 2 0a1 1 0 1 0 -2 0z"];
    /// A rectangle: Tile painting › Rectangle.
    Rectangle = "rectangle", Line,
        lines: ["M3.5 4h9a1 1 0 0 1 1 1v6a1 1 0 0 1 -1 1h-9a1 1 0 0 1 -1 -1v-6a1 1 0 0 1 1 -1z"];
    /// A line between two ends: Tile painting › Line.
    Line = "line", Line,
        lines: [
            "M1.8 12.8a1.4 1.4 0 1 0 2.8 0a1.4 1.4 0 1 0 -2.8 0z",
            "M11.4 3.2a1.4 1.4 0 1 0 2.8 0a1.4 1.4 0 1 0 -2.8 0z",
            "M4.2 11.8l7.6-7.6",
        ];
    Close = "close", Mark,
        lines: ["M4 4l8 8M12 4l-8 8"];
    /// A plus: add.
    Plus = "plus", Line,
        lines: ["M8 3v10M3 8h10"];
    /// A brush: painting tiles.
    Brush = "brush", Line,
        lines: ["M10 2l4 4-6 6H4V8z"];
    /// A tipped pot, a drop falling: filling tiles.
    Fill = "fill", Line,
        lines: ["M7.5 2.5l5 5-4.3 4.3a1 1 0 01-1.4 0L2.5 7.5z"],
        fills: ["M13.5 9.6c.8 1.2 1.2 1.9 1.2 2.5a1.2 1.2 0 01-2.4 0c0-.6.4-1.3 1.2-2.5z"];
    /// A pipette, bulb at the top: picking a tile.
    Eyedropper = "eyedropper", Line,
        lines: ["M9.5 5l-6 6v1.5H5l6-6", "M8.5 4L12 7.5"],
        fills: ["M10.4 3.8a1.8 1.8 0 1 0 3.6 0a1.8 1.8 0 1 0 -3.6 0z"];
    /// An eraser on its edge: emptying tiles.
    Eraser = "eraser", Line,
        lines: ["M2.6 10.4l6.8-6.8a1 1 0 011.4 0l3.6 3.6a1 1 0 010 1.4L9 14H5.2z", "M6 7l4 4", "M9 14h5"];
    /// A grid in a frame: a tile map.
    TileMap = "tile-map", Line,
        lines: [
            "M3.5 2.5h9a1 1 0 0 1 1 1v9a1 1 0 0 1 -1 1h-9a1 1 0 0 1 -1 -1v-9a1 1 0 0 1 1 -1z",
            "M2.5 6.2h11M2.5 9.8h11",
            "M6.2 2.5v11M9.8 2.5v11",
        ];
    /// A magnet, its poles down: Snap, where moved things land. Drawn for
    /// Cascade.
    Snap = "snap", Line,
        lines: ["M4 2.5v6a4 4 0 0 0 8 0v-6", "M4 5.5h2.4M9.6 5.5H12", "M6.4 2.5v6a1.6 1.6 0 0 0 3.2 0v-6"];
    /// A cross in a ring: an error.
    Error = "error", Mark,
        lines: ["M2 8a6 6 0 1 0 12 0a6 6 0 1 0 -12 0z", "M5.5 5.5l5 5M10.5 5.5l-5 5"];
    /// A warning sign: a warning.
    Warning = "warning", Mark,
        lines: ["M8 2l6.5 11.5h-13z", "M8 6.5v3M8 11.5v.5"];
    /// A filled square: Stop.
    Stop = "stop", Line,
        fills: ["M4.5 3.5h7a1 1 0 0 1 1 1v7a1 1 0 0 1 -1 1h-7a1 1 0 0 1 -1 -1v-7a1 1 0 0 1 1 -1z"];
    /// A triangle against a bar: Step.
    Step = "step", Line,
        lines: ["M3.5 3.5L10 8l-6.5 4.5z", "M12.5 3.5v9"];
    /// Step turned round: a step back.
    StepBack = "step-back", Line,
        lines: ["M12.5 3.5L6 8l6.5 4.5z", "M3.5 3.5v9"];
    /// Move's four arrows round Turn's ring: the Transform tool (T), from
    /// Solis's table.
    Transform = "transform", Line,
        lines: [
            "M8 1.5v3M6 3.5l2-2 2 2",
            "M8 14.5v-3M6 12.5l2 2 2-2",
            "M1.5 8h3M3.5 6l-2 2 2 2",
            "M14.5 8h-3M12.5 6l2 2-2 2",
            "M5.5 8a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0 -5 0z",
        ];
    /// A ball over the ground at the top of a dashed jump: the platformer
    /// player's template, drawn for Cascade.
    Jump = "jump", Line,
        lines: ["M1.5 14.5h13"],
        fills: ["M6.4 5a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0 -3.2 0z"],
        dashed(1.2, 1.2): ["M2.5 12.5C4 6.5 12 6.5 13.5 12.5"];
    /// A blob with two eyes: the walking enemy's template, drawn for
    /// Cascade.
    Enemy = "enemy", Line,
        lines: ["M2 13.5c0-5.5 2.7-9 6-9s6 3.5 6 9z"],
        fills: [
            "M5.4 9a1 1 0 1 0 2 0a1 1 0 1 0 -2 0z",
            "M8.6 9a1 1 0 1 0 2 0a1 1 0 1 0 -2 0z",
        ];
    /// A round coin with a line across its face: the coin's template,
    /// drawn for Cascade.
    Coin = "coin", Line,
        lines: ["M2.5 8a5.5 5.5 0 1 0 11 0a5.5 5.5 0 1 0 -11 0z", "M8 5v6"];
    /// A dashed square with an arrow going into it: a trigger zone's
    /// template, drawn for Cascade.
    Trigger = "trigger", Line,
        lines: ["M1 8h7.5M6.5 6l2 2-2 2"],
        dashed(1.3, 1.2): ["M5 2.5h8.5v11H5"];
    /// A bar with arrows each way over it: the moving platform's
    /// template, drawn for Cascade.
    Platform = "platform", Line,
        lines: [
            "M3 10h10v2.5H3z",
            "M2 6h12M2 6l2-2M2 6l2 2M14 6l-2-2M14 6l-2 2",
        ];
    /// A box with a cross of planks: the crate's template, drawn for Cascade.
    Crate = "crate", Line,
        lines: ["M2.5 2.5h11v11h-11z", "M2.5 2.5l11 11M13.5 2.5l-11 11"];
    /// A ball with a curved seam: the ball's template, drawn for Cascade.
    Ball = "ball", Line,
        lines: ["M2.5 8a5.5 5.5 0 1 0 11 0a5.5 5.5 0 1 0 -11 0z", "M3.2 5.4c3 2.4 6.6 2.4 9.6 0"];
    /// A disk with one half shaded: a look, drawn for Cascade.
    Contrast = "contrast", Line,
        lines: ["M2.5 8a5.5 5.5 0 1 0 11 0a5.5 5.5 0 1 0 -11 0z", "M8 2.5v11M8 4.75h4.4M8 7h5.4M8 9.25h5.3M8 11.5h4.2"];
    /// A block with an arrow out of its top: drawing them out, drawn for Cascade.
    Block = "block", Line,
        lines: ["M2 6.5L8 4l6 2.5v5L8 14l-6-2.5z", "M2 6.5L8 9l6-2.5M8 9v5", "M8 3V.8M6.9 1.9L8 .8l1.1 1.1"];
    /// A cube, a side of it filled: a block's faces, drawn for Cascade.
    Faces = "faces", Line,
        lines: ["M8 1.71l5.71 3.09v6.4l-5.71 3.09l-5.71 -3.09V4.8zM2.29 4.8l5.71 3.2l5.71 -3.2M8 8v6.29"],
        fills: ["M2.29 4.8L8 8v6.29l-5.71 -3.09z"];
    /// A faint cube with one edge clear: a block's edges, drawn for Cascade.
    Edges = "edges", Line,
        lines: ["M8 8v6.29M6.6 8h2.8M6.6 14.29h2.8"],
        faint: ["M8 1.71l5.71 3.09v6.4l-5.71 3.09l-5.71 -3.09V4.8zM2.29 4.8l5.71 3.2l5.71 -3.2"];
    /// A faint cube with one corner filled: a block's corners, drawn for Cascade.
    Corners = "corners", Line,
        fills: ["M6 6h4v4h-4z"],
        faint: ["M8 1.71l5.71 3.09v6.4l-5.71 3.09l-5.71 -3.09V4.8zM2.29 4.8l5.71 3.2l5.71 -3.2M8 8v6.29"];
    /// Two walls meeting at a corner: drawing walls, drawn for Cascade.
    Walls = "walls", Line,
        lines: ["M2 4.5l6 -2.5l6 2.5v7l-6 2.5l-6 -2.5zM8 2v12"];
    /// A room seen from above, its door open: drawing rooms, drawn for Cascade.
    Room = "room", Line,
        lines: ["M9.5 13.5h4v-11h-11v11h3", "M9.5 13.5v-4a4 4 0 0 0 -4 4"];
    /// Steps going up: drawing stairs, drawn for Cascade.
    Stairs = "stairs", Line,
        lines: ["M2 13.5h12v-11h-3v3.7h-3v3.7h-3v3.6"];
    /// A slope: drawing ramps, drawn for Cascade.
    Ramp = "ramp", Line,
        lines: ["M2 12.5h12v-8z"];
    /// A pillar: drawing round ones, drawn for Cascade.
    Pillar = "pillar", Line,
        lines: ["M3 4a5 2 0 1 0 10 0a5 2 0 1 0 -10 0z", "M3 4v8a5 2 0 0 0 10 0v-8"];
    /// A bent line between two points: lines in a 3D level, drawn for Cascade.
    Bend = "bend", Line,
        lines: ["M4.5 12.5c5 0 2 -9 7 -9"],
        fills: ["M1.5 11h3v3h-3z", "M11.5 2h3v3h-3z"];
    /// A barrel with two hoops: the barrel's template, drawn for Cascade.
    Barrel = "barrel", Line,
        lines: ["M4.5 2h7c1.6 4 1.6 8 0 12h-7c-1.6 -4 -1.6 -8 0 -12z", "M3.6 5.5h8.8M3.6 10.5h8.8"];
    /// A plank tipped over a point: the seesaw's template, drawn for Cascade.
    Seesaw = "seesaw", Line,
        lines: ["M1.5 9.5l13-5", "M8 7.5l3 6H5z"];
    /// Planks hung between two posts: the bridge's template, drawn for
    /// Cascade.
    Bridge = "bridge", Line,
        lines: ["M1.5 3v10M14.5 3v10", "M1.5 6.5c4 3.5 9 3.5 13 0", "M5 8.7v2.3M8 9.2v2.3M11 8.7v2.3"];
    /// Three links hanging: the chain's template, drawn for Cascade.
    Chain = "chain", Line,
        lines: [
            "M6 2.8a2 1.8 0 1 0 4 0a2 1.8 0 1 0 -4 0z",
            "M6 8a2 1.8 0 1 0 4 0a2 1.8 0 1 0 -4 0z",
            "M6 13.2a2 1.8 0 1 0 4 0a2 1.8 0 1 0 -4 0z",
        ];
    /// A box on two wheels: the cart's template, drawn for Cascade.
    Cart = "cart", Line,
        lines: [
            "M1.5 4h13v5h-13z",
            "M2.7 11.5a1.8 1.8 0 1 0 3.6 0a1.8 1.8 0 1 0 -3.6 0z",
            "M9.7 11.5a1.8 1.8 0 1 0 3.6 0a1.8 1.8 0 1 0 -3.6 0z",
        ];
    /// A bar with arrows up and down by it: the lift's template, drawn for
    /// Cascade.
    Lift = "lift", Line,
        lines: ["M1.5 9h8v2.5h-8z", "M12.5 2v12M12.5 2l-2 2M12.5 2l2 2M12.5 14l-2-2M12.5 14l2-2"];
    /// A blade on a long handle: the swinging axe's template, drawn for
    /// Cascade.
    Axe = "axe", Line,
        lines: ["M8 1.5V10", "M2.5 9c1.5 6 9.5 6 11 0l-4 1.2h-3z"];
    /// A flag on a pole: the checkpoint's template, drawn for Cascade.
    Flag = "flag", Line,
        lines: ["M4 14.5V1.5", "M4 2.5h8.5l-2 2.5 2 2.5H4"];
    /// Bars against a line at their left: align left edges.
    AlignLeft = "align-left", Line,
        lines: ["M2.5 2v12", "M5 4h8.5v2.5H5z", "M5 9.5h5V12H5z"];
    /// Bars about a line down their middle: align centres.
    AlignCentre = "align-centre", Line,
        lines: ["M8 2v2M8 6.5v3M8 12v2", "M3.5 4h9v2.5h-9z", "M5.5 9.5h5V12h-5z"];
    /// Bars against a line at their right: align right edges.
    AlignRight = "align-right", Line,
        lines: ["M13.5 2v12", "M2.5 4H11v2.5H2.5z", "M6 9.5h5V12H6z"];
    /// Bars hanging from a line: align tops.
    AlignTop = "align-top", Line,
        lines: ["M2 2.5h12", "M4 5h2.5v8.5H4z", "M9.5 5H12v5H9.5z"];
    /// Bars about a line across their middle: align middles.
    AlignMiddle = "align-middle", Line,
        lines: ["M2 8h2M6.5 8h3M12 8h2", "M4 3.5h2.5v9H4z", "M9.5 5.5H12v5H9.5z"];
    /// Bars standing on a line: align bottoms.
    AlignBottom = "align-bottom", Line,
        lines: ["M2 13.5h12", "M4 2.5h2.5V11H4z", "M9.5 6H12v5H9.5z"];
    /// A bar midway between two lines: spread across.
    SpreadAcross = "spread-across", Line,
        lines: ["M2.5 2.5v11", "M13.5 2.5v11", "M6.5 4.5h3v7h-3z"];
    /// A bar midway between two lines: spread up.
    SpreadUp = "spread-up", Line,
        lines: ["M2.5 2.5h11", "M2.5 13.5h11", "M4.5 6.5h7v3h-7z"];
    /// A pencil: draw, or change something.
    Pencil = "pencil", Line,
        lines: ["M2.5 13.5l0.7-3.2L10.8 2.7a1 1 0 011.4 0l1.1 1.1a1 1 0 010 1.4L5.7 12.8z", "M9.3 4.2l2.5 2.5"];
    /// A keyboard: an action used.
    Keyboard = "keyboard", Line,
        lines: ["M1.14 3.43h13.71v9.71h-13.71z", "M4.57 9.71h6.86"];
    /// An arrow going round once: again and again.
    Again = "again", Line,
        lines: ["M13.71 8a5.71 5.71 0 1 1 -1.71 -4M13.71 1.71v2.86H10.86"];
    /// A clock: after some seconds.
    Clock = "clock", Line,
        lines: ["M1.71 8a6.29 6.29 0 1 0 12.57 0a6.29 6.29 0 1 0 -12.57 0z", "M8 4.57v3.66l2.29 1.49"];
    /// Corners round a point: a zone.
    Zone = "zone", Line,
        lines: ["M1.71 5.14v-3.43h3.43M10.86 1.71h3.43v3.43M14.29 10.86v3.43h-3.43M5.14 14.29h-3.43v-3.43", "M6.29 8a1.71 1.71 0 1 0 3.43 0a1.71 1.71 0 1 0 -3.43 0z"];
    /// A burst: something struck.
    Struck = "struck", Line,
        lines: ["M8 1.14l1.71 4.57L14.86 6.86l-4 2.86L12 14.86L8 11.77L4 14.86l1.14 -5.14L1.14 6.86l5.14 -1.14z"];
    /// An arrow down onto a line: landing.
    Land = "land", Line,
        lines: ["M8 1.71v8M4.57 6.86l3.43 3.43l3.43 -3.43M2.29 14.29h11.43"];
    /// An arrow against a line: a wall in the way.
    Wall = "wall", Line,
        lines: ["M13.71 1.71v12.57M2.29 8h8M7.43 5.14L10.29 8L7.43 10.86"];
    /// A pointer: a click.
    Pointer = "pointer", Line,
        lines: ["M4.57 2.29l0 10.29l2.63 -2.51l1.83 3.66l1.83 -0.91l-1.83 -3.54h3.54z"];
    /// A bell: hearing an event.
    Bell = "bell", Line,
        lines: ["M2.86 12c1.14 -0.76 1.71 -2.48 1.71 -5.14a3.43 3.43 0 0 1 6.86 0c0 2.67 0.57 4.38 1.71 5.14zM6.86 14.29h2.29"];
    /// A paper plane: sending an event.
    Send = "send", Line,
        lines: ["M1.71 8l12.57 -5.71l-4.57 12.57l-2.86 -5.14zM6.86 9.71l3.43 -3.43"];
    /// A line that splits: one way or another.
    Fork = "fork", Line,
        lines: ["M1.14 8h4.57l3.43 -4.57h5.71M5.71 8l3.43 4.57h5.71"];
    /// Two arrows in a circle: for each.
    Loop = "loop", Line,
        lines: ["M13.14 5.71A5.71 5.71 0 0 0 2.86 6.29M2.86 10.29a5.71 5.71 0 0 0 10.29 -0.57M13.71 2.29v3.43H10.29M2.29 13.71V10.29h3.43"];
    /// An hourglass: a cooldown.
    Hourglass = "hourglass", Line,
        lines: ["M4 1.71h8M4 14.29h8M5.14 1.71c0 2.29 0.95 4.38 2.86 6.29c1.9 -1.9 2.86 -4 2.86 -6.29M5.14 14.29c0 -2.29 0.95 -4.38 2.86 -6.29c1.9 1.9 2.86 4 2.86 6.29"];
    /// A ring round a dot: a state.
    State = "state", Line,
        lines: ["M1.71 8a6.29 6.29 0 1 0 12.57 0a6.29 6.29 0 1 0 -12.57 0z", "M5.71 8a2.29 2.29 0 1 0 4.57 0a2.29 2.29 0 1 0 -4.57 0z"];
    /// A box in the round: an entity.
    Cube = "cube", Line,
        lines: ["M8 1.71l5.71 3.09v6.4l-5.71 3.09l-5.71 -3.09V4.8zM2.29 4.8l5.71 3.2l5.71 -3.2M8 8v6.29"];
    /// Someone: a character.
    Person = "person", Line,
        lines: ["M5.71 4a2.29 2.29 0 1 0 4.57 0a2.29 2.29 0 1 0 -4.57 0z", "M3.43 14.29v-2.86c0 -1.9 1.14 -2.86 2.86 -2.86h3.43c1.71 0 2.86 0.95 2.86 2.86v2.86"];
    /// A line and an arrow from it: a push.
    Push = "push", Line,
        lines: ["M1.71 4v8M4.57 8h9.71M10.86 4.57l3.43 3.43l-3.43 3.43"];
    /// A luggage tag: a tag.
    Tag = "tag", Line,
        lines: ["M1.71 1.71h5.71l6.86 6.86l-5.71 5.71l-6.86 -6.86z", "M3.89 4.8a0.91 0.91 0 1 0 1.83 0a0.91 0.91 0 1 0 -1.83 0z"];
    /// A dashed box: what blocks.
    ColliderBox = "collider-box", Line,
        dashed(2.6, 2.2): ["M2.29 2.29h11.43v11.43h-11.43z"];
    /// An eye: seen or not.
    Eye = "eye", Line,
        lines: ["M1.14 8c4.57 -6.1 9.14 -6.1 13.71 0c-4.57 6.1 -9.14 6.1 -13.71 0z", "M6.06 8a1.94 1.94 0 1 0 3.89 0a1.94 1.94 0 1 0 -3.89 0z"];
    /// Sheets on each other: the draw order.
    Layers = "layers", Line,
        lines: ["M8 1.71l6.29 3.43L8 8.57l-6.29 -3.43zM1.71 8L8 11.43l6.29 -3.43M1.71 10.86L8 14.29l6.29 -3.43"];
    /// A sun: light.
    Sun = "sun", Line,
        lines: ["M5.14 8a2.86 2.86 0 1 0 5.71 0a2.86 2.86 0 1 0 -5.71 0z", "M8 1.14v1.71M8 13.14V14.86M1.14 8h1.71M13.14 8H14.86M3.2 3.2l1.14 1.14M11.66 11.66l1.14 1.14M12.8 3.2l-1.14 1.14M4.34 11.66l-1.14 1.14"];
    /// A bulb: a lamp.
    Bulb = "bulb", Line,
        lines: ["M4.5 6.5a3.5 3.5 0 1 0 7 0a3.5 3.5 0 1 0 -7 0z", "M6.5 12h3M7 14h2"];
    /// A letter T: words in the world.
    Letter = "letter", Line,
        lines: ["M2.86 4v-1.71h10.29v1.71M8 2.29v11.43M5.71 13.71h4.57"];
    /// A door: another level.
    Door = "door", Line,
        lines: ["M3.43 14.29v-12.57h9.14v12.57M1.71 14.29h12.57", "M9.26 8a0.8 0.8 0 1 0 1.6 0a0.8 0.8 0 1 0 -1.6 0z"];
    /// A disk: a saved game.
    Disk = "disk", Line,
        lines: ["M1.71 1.71h9.71l2.86 2.86v9.71h-12.57zM4.57 1.71v4h5.71v-4M4.57 14.29V9.71h6.86v4.57"];
    /// A star: a node of your own.
    Star = "star", Line,
        lines: ["M8 1.71l1.83 4l4.46 0.57l-3.31 2.97l0.91 4.46L8 11.43l-3.89 2.29l0.91 -4.46L1.71 6.29l4.46 -0.57z"];
    /// Four corners: everything in view.
    Fit = "fit", Line,
        lines: ["M2.5 5.5V2.5h3M10.5 2.5h3v3M13.5 10.5v3h-3M5.5 13.5h-3v-3"];
    /// An open book: the user guide.
    Book = "book", Line,
        lines: ["M2 3.5h4.5A1.5 1.5 0 018 5v8.5a1.5 1.5 0 00-1.5-1.5H2zM14 3.5H9.5A1.5 1.5 0 008 5v8.5a1.5 1.5 0 011.5-1.5H14z"];
}
