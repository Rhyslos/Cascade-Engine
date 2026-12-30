//! The running game: the clock that drives it, its input as named
//! actions, its entities and the grid of what's where, levels saved as
//! text, undo and redo,
//! sprites' clips, tile maps, colliders, data tables, seeded random numbers, and the bridge game
//! code calls the engine through.
//! It knows nothing of drawing or the editor: games ship without the
//! editor, and the renderer only draws what it's handed.

pub mod animation_is;
pub mod areas;
pub mod areas3;
pub mod asking;
pub mod asking3;
pub mod blocks3;
pub mod bodies;
mod bodies3;
pub mod body;
pub mod body_calls;
pub mod body_calls3;
mod body_ground;
pub mod borrowed;
pub mod breaking;
mod breaking3;
pub mod bridge;
pub mod broken3;
pub mod cameras;
pub mod carrying;
mod carrying3;
pub mod character;
pub mod character3;
pub mod clips;
mod clock;
pub mod code;
pub mod colliders;
pub mod conversations;
pub mod copies;
pub mod dialogue_box;
pub mod drawing;
#[cfg(test)]
mod drawn_tests;
pub mod effects;
pub mod fastened3;
mod felt3;
pub mod files;
pub mod flow;
pub mod grid;
pub mod hills;
pub mod history;
pub mod hitboxes;
pub mod in3d;
pub mod input;
pub mod input_script;
pub mod jiggle;
pub mod joints;
pub mod joints3;
pub mod keyboard;
pub mod kinds;
#[cfg(test)]
mod kinds_tests;
pub mod laid3;
pub mod lamps3;
pub mod level;
pub mod lights;
pub mod limbs3;
pub mod limp;
pub mod limp3;
pub mod lines;
pub mod lines3;
pub mod links;
pub mod look_files;
pub mod material_files;
pub mod materials;
pub mod mine3;
pub mod mixes;
pub mod model_is;
pub mod moments;
mod mover;
pub mod moves3;
pub mod moving;
pub mod names;
pub mod palettes;
pub mod parallax;
pub mod paths;
pub mod patterns;
pub mod placed_sounds;
pub mod pointing;
pub mod pointing3;
pub mod projectiles;
pub mod random;
pub mod rays;
pub mod reaching3;
pub mod recorder;
pub mod ripples;
pub mod routes;
pub mod saves;
pub mod screens;
pub mod shaped;
pub mod shapes;
pub mod short;
pub mod shots3;
pub mod shown3;
pub mod skeletons;
pub mod solid3;
pub mod starting;
pub mod states3;
pub mod strands;
pub mod strikes3;
pub mod sways3;
pub mod tables;
pub mod tables_text;
pub mod tanks3;
pub mod texts;
pub mod tiles;
pub mod traces;
pub mod trails;
pub mod trying3;
pub mod turns;
pub mod typing;
pub mod visiting;
pub mod walkers;
pub mod world;
pub mod zones;

pub use clock::{
    Clock, MOST_CATCH_UP, MOST_TICKS_A_FRAME, TICKS_A_SECOND_RANGE, TICKS_PER_SECOND,
    ticks_a_second,
};
pub use world::World;

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "input_tests.rs"]
mod input_tests;

#[cfg(test)]
#[path = "input_script_tests.rs"]
mod input_script_tests;

#[cfg(test)]
#[path = "skeletons_tests.rs"]
mod skeletons_tests;

#[cfg(test)]
#[path = "effects_tests.rs"]
mod effects_tests;

pub mod speed_test;

#[cfg(test)]
mod manual_tests;

#[cfg(test)]
mod recipes_tests;

#[cfg(test)]
#[path = "paths_tests.rs"]
mod paths_tests;

#[cfg(test)]
#[path = "hitboxes_tests.rs"]
mod hitboxes_tests;

#[cfg(test)]
#[path = "character_tests.rs"]
mod character_tests;

#[cfg(test)]
#[path = "world_tests.rs"]
mod world_tests;

#[cfg(test)]
#[path = "level_tests.rs"]
mod level_tests;

#[cfg(test)]
#[path = "links_tests.rs"]
mod links_tests;

#[cfg(test)]
#[path = "history_tests.rs"]
mod history_tests;

#[cfg(test)]
#[path = "tables_tests.rs"]
mod tables_tests;

#[cfg(test)]
#[path = "zones_tests.rs"]
mod zones_tests;

#[cfg(test)]
#[path = "stops_tests.rs"]
mod stops_tests;

#[cfg(test)]
mod physics_scale_tests;

#[cfg(test)]
mod scale3_tests;

#[cfg(test)]
mod feel_tests;
