//! The interface's look and its shared parts: the theme, the icons and the
//! widgets every window is built from. Remade from the earlier engine's,
//! a piece at a time as features need them.

pub(crate) mod arrows;
pub(crate) mod code_colours;
pub(crate) mod code_lines;
pub(crate) mod colour_picker;
pub(crate) mod fields;
pub(crate) mod frame;
pub(crate) mod game_picture;
pub(crate) mod graph;
pub(crate) mod graph_draw;
pub(crate) mod graph_menu;
pub(crate) mod icons;
pub(crate) mod look_around;
pub(crate) mod ribbon;
pub(crate) mod theme;
pub(crate) mod timeline;
pub(crate) mod tool_bar;
pub(crate) mod widgets;
pub(crate) mod window_painter;

#[cfg(test)]
pub(crate) mod test_window;
