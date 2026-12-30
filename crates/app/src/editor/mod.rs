//! The editor, laid out as the project lead's design: the tab bar (File, whose menu opens and saves levels, and Home; the level's
//! name at the right), the ribbon (Edit, Create and, at the right end,
//! Play), then the frame: the Level slot on the left, Properties on the
//! right, the centre between them (a tab for each level or entity file
//! open, over the viewport) with the bottom panel under it (Library, Console, Problems
//! and Changes; `Ctrl + Space` folds it to its tab bar and opens it
//! again), and the status bar along the foot. The level starts as the
//! test scene, and every change can be undone and redone, or, made while
//! playing, kept or thrown away.

mod about_page;
mod aligning;
mod alone;
mod area_card;
mod atlas;
mod between;
mod camera_areas;
mod changes_panel;
mod character_card;
mod character_card3d;
mod clip_hitboxes;
mod clip_sounds;
mod clips_page;
mod code_cards;
mod code_page;
mod collider_shaping;
mod console;
mod conversation_page;
mod copies;
mod cut_picture;
mod doc_tabs;
mod documents;
mod effect_cards;
mod effect_preview;
mod effects_tab;
mod ends;
mod input_page;
mod material_looks;
mod material_page;
mod model_animation;
mod model_limbs;
mod model_mix;
mod model_motion;
mod model_page;
mod model_sways;
mod moment_page;
mod new_files;
mod open_files;
mod project_settings;
mod states_cards;
mod states_page;
mod stops;
mod stops_page;
#[cfg(test)]
pub(crate) use conversation_page::{
    graph_nodes as conversation_page_nodes, problems as conversation_page_problems,
};
mod area_card3d;
mod bits3d;
mod block_card3d;
mod block_pulling3d;
mod block_tool3d;
mod blocks3d;
mod body_card;
mod breaks_card;
mod camera_card;
mod cards3d;
mod collider_card;
mod commands;
mod component_menu;
mod draw_layers;
mod entity_picker;
mod export_beside;
mod export_done;
mod export_making;
mod export_page;
mod export_rows;
mod flow_cards;
mod flow_cas;
mod flow_files;
mod flow_nodes;
mod flow_page;
mod flow_watch;
mod frame_picker;
mod graphics_page;
mod ground_card3d;
mod handles3d;
mod headless;
mod held_mouse;
mod importing;
mod input_devices_page;
mod joint_card;
mod joint_handles3d;
mod level_card;
mod level_panel;
mod library_panel;
mod light_card;
mod light_card3d;
mod line_card3d;
mod line_tool3d;
mod lines3d;
mod links_tab;
mod live_cards;
mod loading;
mod look_card;
mod looking_back;
mod looks_rows;
mod materials;
mod model_files;
mod opening;
mod paint_drawer;
mod palettes;
mod part_cards;
pub(crate) mod particles;
mod picture_card3d;
mod picture_view;
mod piece_names;
mod placed_sounds;
mod play;
pub(crate) mod pointer;
mod problems;
mod properties;
mod review;
mod save_pictures;
mod scattering;
mod screen_canvas;
mod screen_card;
mod screen_draw;
mod screen_elements;
mod screen_fonts;
mod screen_looks;
mod screen_page;
mod screen_pen;
mod screen_pieces;
mod screen_tools;
mod screen_values;
mod screen_view;
mod search;
mod seasons;
mod selection;
mod shapes3d;
mod sheet_animation;
mod sheet_board;
mod sheet_checks;
mod sheet_collision;
mod sheet_drawing;
mod sheet_folders;
mod sheet_page;
mod sheet_panel;
mod skeleton_page;
mod snapping;
mod solid_cards3d;
mod sound_card;
mod sound_page;
mod sound_settings;
mod sounds;
mod speed_window;
mod stage3d;
mod status_bar;
mod steps;
mod strands;
mod table_page;
mod table_things;
mod tags;
mod templates;
mod templates_joined;
mod tile_files;
mod tile_map_page;
mod tile_map_sheets;
mod tile_paint;
mod top_bar;
mod trace_card;
mod trail_card;
pub(crate) mod trails;
mod transform_tools;
mod translations;
mod translations_page;
mod unsaved;
mod used_by;
mod view3d;
mod view_pills;
mod walls3d;
mod water3d;

pub(crate) use alone::Going;
pub(crate) use code_cards::{SAVES, game_name};
pub(crate) use headless::{MOST_TICKS, Played, Playing};
pub(crate) use library_panel::read_picture;
pub(crate) use palettes::Recoloured;
#[cfg(test)]
pub(crate) use problems::code_problems;
pub(crate) use unsaved::Leaving;
mod path_cards;
mod path_points;
mod viewport;
mod window_page;
mod zone_points;
mod zone_shaping;

use crate::gamepad::Gamepads;
use crate::level_file::{FileWindow, Purpose};
use crate::scene;
use crate::ui::fields;
use crate::ui::frame::{self, Places, Sizes};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size};
use commands::{Command, KeysOn, keys};
use doc_tabs::Front;
use eframe::egui::{self, Rect, pos2, vec2};
use eframe::{egui_wgpu, wgpu};
use game::Clock;
use game::history::History;
use game::input::{Actions, Devices};
use game::world::{EntityId, NO_PICTURE, World};
use loading::load_picture;
use render::{Camera, PictureId, PixelSettings, Renderer, Target};
use std::path::PathBuf;

/// The test sprite: a 16 by 16 pixel character.
const TEST_SPRITE: &[u8] = include_bytes!("../../assets/test-sprite.png");

/// The viewport's background, behind everything drawn: the theme's
/// viewport grey.
const BACKGROUND: [f32; 4] = [
    colour::VIEWPORT.r() as f32 / 255.0,
    colour::VIEWPORT.g() as f32 / 255.0,
    colour::VIEWPORT.b() as f32 / 255.0,
    1.0,
];

/// The level's name before it's saved or opened.
const UNSAVED_NAME: &str = "Test scene";

/// A new entity's name before it's saved.
const UNSAVED_ENTITY: &str = "New entity";

/// The editor: the level being edited, its history, the view onto it,
/// and the frame round them.
pub(crate) struct Editor {
    /// What was last brought forward; [`Editor::front`] says what's in
    /// front now.
    in_front: Front,
    /// What draws the level, and the test sprite's picture, the one shown
    /// for a picture that's missing: none when the editor runs with no
    /// window (`headless`), checking or playing from the command line.
    renderer: Option<Renderer>,
    slime: Option<PictureId>,
    /// The pictures particles are drawn with: one white pixel, and a soft
    /// white dot.
    square: Option<PictureId>,
    dot: Option<PictureId>,
    /// The particles of the effects playing, while the game runs.
    particles: particles::Particles,
    /// What the game's code stops at, and the tick it has stopped in.
    stops: stops::Stops,
    /// The trails of what moves, while the game runs.
    trails: trails::Trails,
    /// Strands and the water's surface.
    soft: strands::Soft,
    /// The level being edited.
    world: World,
    /// Its undo and redo.
    history: History,
    /// Its file, once it's been saved or opened.
    path: Option<PathBuf>,
    /// Whether what's open is a saved entity (a `.centity` file, or a new
    /// one not saved yet), not a level: one entity at the top, everything
    /// made going under it.
    entity_file: bool,
    /// A sprite's Atlas open, cutting its look's picture (`atlas.rs`).
    atlas: Option<atlas::Atlas>,
    /// The entity whose Atlas opens next frame (Properties' Atlas…, or a
    /// sprite just made from a picture).
    atlas_asked: Option<EntityId>,
    /// Copies' files, read, by their IDs: what the Copy card compares a
    /// copy with. Forgotten when another level opens.
    copy_files: std::collections::HashMap<String, (game::World, game::world::EntityId)>,
    /// The Open or Save window, while one is open.
    file_window: FileWindow,
    /// What the last save, open, undo or redo said, shown in the status
    /// bar.
    message: Option<String>,
    /// The game's clock: it runs while playing, and game code runs on it.
    clock: Clock,
    /// The pictures of each sheet a finished game has them on, by its number,
    /// that are on the graphics card.
    sheets_loaded: std::collections::BTreeMap<u32, Vec<String>>,
    /// The keyboard, mouse and gamepad, fed while the game plays.
    devices: Devices,
    gamepads: Gamepads,
    pointer_use: pointer::PointerUse,
    /// The game's input actions: the project's, or the ready-made ones.
    actions: Actions,
    /// File › Project settings › Input's own state, and the tab in front.
    input_page: input_page::InputPage,
    tags_page: tags::TagsPage,
    palettes_page: palettes::PalettesPage,
    /// Project settings › Materials' own state.
    materials_page: materials::MaterialsPage,
    /// The last seconds of play, and the past being looked at.
    looking_back: looking_back::LookingBack,
    /// The scatter brush, and its ring to draw this frame: its middle and
    /// how far it reaches, in the window's points.
    scattering: scattering::Scattering,
    scatter_ring: Option<(egui::Pos2, f32)>,
    /// A palette's pop-up, and one asked to open next frame.
    palette_window: Option<palettes::PaletteWindow>,
    palette_asked: Option<palettes::Asked>,
    /// The pictures drawn in palettes.
    recoloured: palettes::Recoloured,
    /// Project settings › Draw layers' own state.
    draw_layers_page: draw_layers::DrawLayersPage,
    settings_page: project_settings::SettingsPage,
    /// Project settings' categories folded away in the left panel.
    settings_folded: std::collections::BTreeSet<&'static str>,
    /// What's typed in Project settings' search.
    settings_search: String,
    /// The game code, while the game runs.
    game: Option<game::bridge::Bridge>,
    camera: Camera,
    /// Where a 3D level's looked at from.
    look3: view3d::Look3,
    /// The handle being dragged in a 3D level, and the one under the mouse.
    dragged3: Option<handles3d::Drag3>,
    /// The brush that shapes ground.
    brush3: ground_card3d::GroundBrush,
    over_handle3: Option<handles3d::Handle3>,
    /// What a 3D level is drawn with, once one has been.
    drawn3: Option<view3d::Drawn3>,
    /// The project's 3D models, as they were read.
    models: model_files::ModelFiles,
    /// The camera the Game tab sees through while playing: the game's own,
    /// at the game's size, apart from the level's view, which stays free
    /// to edit with.
    game_camera: Camera,
    /// Whether the Game tab is open (while playing), and whether it's in
    /// front, with the mouse and keys.
    game_tab: bool,
    /// Where the view looked when Play was pressed, put back on Stop: while
    /// playing it looks through the level's active camera, if it has one.
    looked_before_play: Option<[f32; 2]>,
    /// The game's pixels: drawn at its resolution, then scaled.
    pixels: PixelSettings,
    /// The game's ticks a second: 60 unless its settings say otherwise.
    ticks_per_second: u32,
    /// How the game plays: its random seed and steepest slope.
    rules: crate::project::PlayRules,
    /// The wheel's notches not yet turned into a zoom step.
    scrolled: f32,
    shown: Option<Shown>,
    /// How wide the side slots are and how tall the bottom panel is.
    sizes: Sizes,
    /// The bottom panel's tab in front.
    bottom_tab: BottomTab,
    /// Whether the bottom panel is open, or folded to its tab bar.
    drawer_open: bool,
    /// What the editor said and game code printed.
    console: console::Console,
    /// The search in the ribbon.
    search: search::Search,
    /// The list the Delete key works on: the one clicked in last.
    keys_on: KeysOn,
    /// The grid, and where moved things land.
    snapping: snapping::Snapping,
    /// Whether every collider on screen is outlined (Show), not only the
    /// picked ones'.
    show_colliders: bool,
    /// Whether bodies are drawn as the physics sees them: sleeping ones
    /// faint, and a short line where each touches another.
    show_bodies: bool,
    /// Whether game code's line traces are drawn while playing (Show ›
    /// Line traces), and its traces from the last few ticks, each with the
    /// tick it was made on.
    show_traces: bool,
    /// Whether a picked tile map's grid is hidden, by the view's Tile grid
    /// pill, to see the painting without it.
    tile_grid_hidden: bool,
    traces: Vec<(u64, game::bridge::TraceSeen)>,
    /// A command asked for by the search or the Console, done this frame.
    asked_command: Option<Command>,
    /// The document tabs' order, as dragged: each known by its file.
    tab_order: Vec<String>,
    /// What was picked and in front last frame, to drop the keyboard when
    /// it changes.
    shown_last: String,
    /// The field that had the keyboard as last frame began.
    focus_last: Option<egui::Id>,
    /// Whether a field was being typed in as last frame ended: Esc takes
    /// the keyboard away before a frame begins, and is still the field's.
    typing_last: bool,
    /// Where the Game tab showed the game last frame, and how its points
    /// go to the world's: the game's mouse is placed by it as events come.
    game_seen: Option<(egui::Rect, viewport::View)>,
    /// The mouse, while a game in 3D holds it.
    held_mouse: held_mouse::HeldMouse,
    /// The folder a file being made now goes in, while it's made.
    making_in: Option<String>,
    /// The computer's window for picking files to bring in, while open.
    import_window: importing::ImportWindow,
    /// Where the Library was drawn this frame, for files dropped on it.
    library_room: egui::Rect,
    /// Changes made while playing, to keep or throw away.
    review: review::Review,
    /// What's picked in the level.
    selection: selection::Selection,
    /// What a click in the view would pick, while the mouse rests on it.
    hovered: Option<EntityId>,
    /// The tool in hand for what's picked.
    tool: transform_tools::Tool,
    /// Each tile map file as last read or saved, to tell a change made
    /// outside from painting not yet saved.
    /// Tile map files changed outside while the game ran, taken in at Stop.
    tile_files_waiting: Vec<String>,
    /// Every sprite's outline in the world as last drawn, for framing.
    shapes: Vec<(EntityId, selection::Quad)>,
    /// A drag with the left button in the view, while one is going on.
    dragging: Option<Drag>,
    /// What the Level slot remembers: folded families, a rename.
    level: level_panel::LevelPanel,
    /// A change made in Properties, not yet an undo step.
    pending: properties::Pending,
    /// The right column's tab in front: Properties or Links.
    right_tab: links_tab::RightTab,
    /// What the Links tab remembers.
    links_tab: links_tab::LinksTab,
    /// A link the Links tab's form has just made, added once it's drawn.
    pending_link: Option<(EntityId, game::links::Link)>,
    /// What the links' watcher knows: what's broken, and its pop-up.
    watch: links_tab::Watch,
    /// The files in the level's folder, once there is one.
    library: Option<crate::library::Library>,
    /// What the Library panel remembers.
    library_panel: library_panel::LibraryPanel,
    /// A picture being cut into pieces, while its pop-up is open.
    /// A clips file open on its page, and whether its tab is in front of
    /// the level's.
    clips_page: Option<clips_page::OpenClips>,
    /// The screen open on its tab, and whether its tab is in front.
    screen_page: Option<screen_page::OpenScreen>,
    /// The window screens are tried in on their page, and what's shown there.
    screen_view: screen_view::ScreenView,
    /// The picture whose pieces the Pictures tab shows, by its key.
    screen_picture: Option<String>,
    /// The piece picked there, which the picture tool puts down.
    screen_piece: Option<screen_pieces::DraggedPiece>,
    /// The Screen page's tool in hand.
    screen_tool: screen_tools::ScreenTool,
    /// What the game's screens showed when it was last stopped.
    screens_played: game::bridge::ScreenState,
    /// Other screens open on tabs behind it, kept as they are, undo and
    /// all, until they come forward again.
    screens_behind: Vec<screen_page::OpenScreen>,
    /// The project's fonts the window has, for screens' words.
    screen_fonts: screen_fonts::ScreenFonts,
    /// The conversation open on its page, if one is.
    conversation_page: Option<conversation_page::OpenConversation>,
    /// Other conversations open on tabs behind it, as [`Editor::screens_behind`].
    conversations_behind: Vec<conversation_page::OpenConversation>,
    /// The flows open, each on its tab, and which was last in front.
    flows: Vec<flow_page::OpenFlow>,
    flow_front: usize,
    /// The window showing a flow as Cas, while it's open.
    flow_cas: Option<flow_cas::ShownCas>,
    /// Which of the flows' lines ran, while the game plays.
    watching: flow_watch::Watching,
    /// Where the flow in front was last drawn.
    flow_area: Rect,
    /// The Translations page, while open.
    translations_page: Option<translations_page::TranslationsPage>,
    /// Project settings › Languages' own state.
    languages_tab: translations_page::LanguagesTab,
    /// The skeleton open on its tab, and whether it's in front.
    skeleton_page: Option<skeleton_page::OpenSkeleton>,
    /// The tile map open on its page, and whether its tab is in front.
    tile_map_page: Option<tile_map_page::OpenTileMap>,
    /// The picture shown large on its tab, and whether it's in front.
    picture_view: Option<picture_view::OpenPicture>,
    /// The sprite sheet open on its page, and whether it's in front.
    sheet_page: Option<sheet_page::OpenSheet>,
    /// The Effects tab: the effects open and how the preview plays.
    effects: effects_tab::EffectsTab,
    /// What of the project's settings is changed and not in its file yet, in
    /// words: written once a drag or typing ends.
    project_unkept: Option<&'static str>,
    /// A finished game's sheets, open while pictures on them are read.
    open_sheets: std::cell::RefCell<crate::pictures::OpenSheets>,
    /// The sounds open on their pages.
    sound_page: sound_page::SoundPage,
    /// The moments open, each on its tab.
    material_page: material_page::MaterialPage,
    /// The project's looks for the picture.
    kept_looks: picture_card3d::KeptLooks,
    /// Drawing 3D levels out of blocks.
    block_tool: block_tool3d::BlockTool,
    pulling: block_pulling3d::BlockPulling,
    /// The block that the next one clicked is joined to.
    joining3: Option<EntityId>,
    /// What its card was asked just now.
    block_asked: Option<block_card3d::Asked>,
    line_tool: line_tool3d::LineTool,
    line_list: line_card3d::LineList,
    states_page: states_page::StatesPage,
    model_page: model_page::ModelPage,
    material_looks: material_looks::MaterialLooks,
    moment_page: moment_page::MomentPage,
    /// Whether File › Project settings is open on its tab, and in front.
    settings_open: bool,
    /// File › Export…: its page, and the export being made.
    export_page: export_page::ExportPage,
    /// The data tables open, each on a tab of its own, and which is in
    /// front of the level's, if one is.
    tables: Vec<table_page::OpenTable>,
    /// What the tables' cells can name.
    table_things: table_things::TableThings,
    /// The built-in code open on the code page, if any.
    code_page: Option<code_page::CodePage>,
    /// The sound card and the sound files read.
    sounds: sounds::Sounds,
    /// The painting tool in hand and the tile it paints with.
    painting: tile_paint::Painting,
    /// A freeform zone's shape being drawn in the view.
    zone_points: zone_points::ZonePoints,
    path_points: path_points::PathPoints,
    area_shaping: camera_areas::AreaShaping,
    /// Whether the picked light's ring is held by its dot, and whether it
    /// has moved since.
    light_held: bool,
    light_moved: bool,
    /// The picked sound's ring held by its dot, and whether it moved.
    sound_held: Option<sound_card::Ring>,
    sound_moved: bool,
    /// The level's sounds that are playing, and whether they're heard while
    /// it's edited.
    placed_sounds: placed_sounds::PlacedSounds,
    listening: bool,
    /// A freeform zone's shape being edited in the view: what's picked in it.
    shaping: zone_shaping::Shaping,
    /// Shaping a picked line or box collider in the view.
    /// The end being dragged in the view.
    ends_dragged: ends::EndsDragged,
    collider_shaping: collider_shaping::ColliderShaping,
    /// The level as it was when Play was pressed, while the game runs.
    play: play::PlayState,
    /// The small pictures of saved games.
    save_pictures: save_pictures::SavePictures,
    /// The project open, if one is: its folder is the Library's.
    project: Option<crate::project::Project>,
    /// The question asked before changes would be lost.
    unsaved: unsaved::Unsaved,
    speed: speed_window::SpeedTest,
    /// Whether to close the window this frame, closing having been agreed.
    quit_now: bool,
    /// Where things were a tick ago, for drawing between ticks.
    between: between::Between,
    /// What the view last found to draw.
    found_last: Vec<game::world::EntityId>,
    /// This computer's graphics, for Project settings › Graphics.
    this_computer: graphics_page::ThisComputer,
    /// Whether the window isn't in front while the game plays.
    is_away: bool,
    /// The game played with no editor round it, in the player.
    alone: Option<alone::Alone>,
    /// The problems found last, when, and the files' texts read for them.
    problems: Vec<problems::Problem>,
    problems_found: Option<std::time::Instant>,
    read_files: problems::ReadFiles,
    /// Each file's problems as last found, kept until it changes.
    checked_files: problems::CheckedFiles,
    /// The game's code, checked on a thread of its own as its files change
    /// (`code_cards.rs`).
    code: crate::code::Checker,
    /// The project's pictures uploaded for drawing, by ID, with when
    /// their file last changed; none for a picture that can't be read.
    pictures: rustc_hash::FxHashMap<String, (Option<PictureId>, Option<std::time::SystemTime>)>,
    /// The clips files the level's looks play, read, by ID, with when
    /// their file last changed; none for one that can't be read.
    clips_files:
        rustc_hash::FxHashMap<String, (Option<game::clips::Clips>, Option<std::time::SystemTime>)>,
    /// The skeleton files the level's entities use, read once (none for
    /// one that can't be), by ID, with when each last changed.
    skeleton_files: rustc_hash::FxHashMap<
        String,
        (
            Option<game::skeletons::Skeleton>,
            Option<std::time::SystemTime>,
        ),
    >,
    /// The open tabs: the documents not in front wait here.
    tabs: documents::Tabs,
    /// Counts each change to how big the level's looks are (a picture
    /// loaded or changed, a clips file read, a picture cut again), so the
    /// grid of what's where works out every entity's box again
    /// ([`game::world::World::seen_in`]).
    sights_stamp: u64,
    /// The look the level is shown in while it's edited (the Show menu).
    look_shown: Option<String>,
    /// What stands in for each picture in the look shown now.
    worn: seasons::Worn,
    /// The stamp when what the level shows was last looked for
    /// ([`Editor::load_pictures`]).
    loaded_stamp: Option<u64>,
    /// The project's tile map files, read as the Library was at a folder
    /// and revision.
    tile_maps_read: Option<((PathBuf, u64), Vec<game::tiles::TileMap>)>,
}

/// A drag with the left button in the view.
enum Drag {
    /// Moving what's picked: where in the world the drag started, where
    /// each moved entity started, and the axis it's kept to, if any (0
    /// across, 1 up).
    Moving {
        from: [f32; 2],
        starts: Vec<(EntityId, [f32; 2])>,
        axis: Option<usize>,
    },
    /// Turning what's picked round `centre` (window points; `pivot` in
    /// the world), from where the drag started, with each turned entity
    /// as it was then.
    Turning {
        centre: egui::Pos2,
        pivot: [f32; 2],
        from: egui::Pos2,
        starts: Vec<transform_tools::Start>,
    },
    /// Sizing what's picked from `centre` (`pivot` in the world), with
    /// each one as it was then.
    Sizing {
        centre: egui::Pos2,
        pivot: [f32; 2],
        from: egui::Pos2,
        starts: Vec<transform_tools::Start>,
    },
    /// Drawing a box that picks what's wholly inside it, from a corner in
    /// the world; adding to what's picked if Ctrl was held.
    Boxing { from: [f32; 2], ctrl: bool },
}

/// The picture the game is drawn into, as the window knows it.
struct Shown {
    target: Target,
    /// How it's put in the window, where that can be done the quick way.
    quick: Option<crate::ui::game_picture::GamePicture>,
    texture: egui::TextureId,
    /// How the window samples it: nearest for pixel-perfect, smoothed
    /// otherwise.
    filter: wgpu::FilterMode,
}

/// The bottom panel's tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BottomTab {
    Library,
    /// On a screen's page: pictures to put on it.
    Pictures,
    /// What the editor said and game code printed.
    Console,
    Problems,
    /// Changes made while playing.
    Changes,
    /// The lines the game stops at.
    Stops,
}

impl Editor {
    /// Opens the editor on the window's GPU, or explains why it can't.
    pub(crate) fn new(gpu: &egui_wgpu::RenderState) -> Result<Self, String> {
        let mut editor = Self::headless();
        editor.draw_with(gpu)?;
        editor.sounds = sounds::Sounds::open();
        Ok(editor)
    }

    /// Draws with `gpu` from now on: everything kept on the last one is made
    /// again as it's needed.
    pub(crate) fn draw_with(&mut self, gpu: &egui_wgpu::RenderState) -> Result<(), String> {
        let mut renderer = if crate::graphics::is_without_a_card(&gpu.adapter) {
            Renderer::without_a_card(&gpu.device)
        } else {
            Renderer::new(&gpu.device)
        };
        self.slime = Some(load_picture(&mut renderer, gpu, TEST_SPRITE)?);
        self.square = renderer.add_picture(&gpu.device, &gpu.queue, [1, 1], &[255; 4]);
        self.dot = renderer.add_picture(
            &gpu.device,
            &gpu.queue,
            [particles::DOT, particles::DOT],
            &particles::dot_picture(),
        );
        self.renderer = Some(renderer);
        self.shown = None;
        self.drawn3 = None;
        self.material_looks.forget_card();
        self.pictures.clear();
        self.recoloured = palettes::Recoloured::default();
        self.worn = seasons::Worn::default();
        self.loaded_stamp = None;
        self.trails.clear();
        self.soft.clear();
        self.save_pictures.forget_shown();
        self.library_panel.forget_pictures();
        self.screen_fonts = screen_fonts::ScreenFonts::default();
        Ok(())
    }

    /// The editor with nothing to draw with, on the test scene: for
    /// checking and playing a project from the command line, as the editor
    /// would.
    pub(crate) fn headless() -> Self {
        let mut editor = Self {
            in_front: Front::Level,
            renderer: None,
            slime: None,
            square: None,
            dot: None,
            particles: particles::Particles::default(),
            trails: trails::Trails::default(),
            soft: strands::Soft::default(),
            stops: stops::Stops::default(),
            world: World::default(),
            history: History::new(&World::default()),
            path: None,
            file_window: FileWindow::default(),
            message: None,
            clock: play::stopped_clock(),
            save_pictures: save_pictures::SavePictures::default(),
            devices: Devices::default(),
            gamepads: Gamepads::default(),
            pointer_use: Default::default(),
            actions: Actions::default(),
            input_page: input_page::InputPage::default(),
            tags_page: tags::TagsPage::default(),
            palettes_page: palettes::PalettesPage::default(),
            materials_page: materials::MaterialsPage::default(),
            looking_back: looking_back::LookingBack::default(),
            scattering: scattering::Scattering::default(),
            scatter_ring: None,
            palette_window: None,
            palette_asked: None,
            recoloured: palettes::Recoloured::default(),
            draw_layers_page: draw_layers::DrawLayersPage::default(),
            settings_page: project_settings::SettingsPage::default(),
            settings_folded: std::collections::BTreeSet::new(),
            settings_search: String::new(),
            game: None,
            camera: Camera::default(),
            look3: view3d::Look3::default(),
            drawn3: None,
            models: model_files::ModelFiles::default(),
            dragged3: None,
            brush3: Default::default(),
            over_handle3: None,
            game_camera: Camera::default(),
            game_tab: false,
            looked_before_play: None,
            entity_file: false,
            atlas: None,
            atlas_asked: None,
            copy_files: std::collections::HashMap::new(),
            pixels: PixelSettings::default(),
            ticks_per_second: game::TICKS_PER_SECOND,
            rules: crate::project::PlayRules::default(),
            scrolled: 0.0,
            shown: None,
            sizes: Sizes::default(),
            bottom_tab: BottomTab::Library,
            drawer_open: true,
            console: started(),
            search: search::Search::default(),
            keys_on: KeysOn::default(),
            snapping: snapping::Snapping::default(),
            show_colliders: false,
            show_bodies: false,
            show_traces: false,
            tile_grid_hidden: false,
            traces: Vec::new(),
            asked_command: None,
            tab_order: Vec::new(),
            shown_last: String::new(),
            focus_last: None,
            typing_last: false,
            game_seen: None,
            held_mouse: held_mouse::HeldMouse::default(),
            making_in: None,
            import_window: importing::ImportWindow::default(),
            library_room: egui::Rect::NOTHING,
            review: review::Review::default(),
            selection: selection::Selection::default(),
            hovered: None,
            tool: transform_tools::Tool::default(),
            tile_files_waiting: Vec::new(),
            shapes: Vec::new(),
            dragging: None,
            level: level_panel::LevelPanel::default(),
            pending: properties::Pending::default(),
            right_tab: links_tab::RightTab::default(),
            links_tab: links_tab::LinksTab::default(),
            pending_link: None,
            watch: links_tab::Watch::default(),
            library: None,
            library_panel: library_panel::LibraryPanel::default(),
            clips_page: None,
            screen_page: None,
            screen_view: screen_view::ScreenView::default(),
            screen_picture: None,
            screen_piece: None,
            screen_tool: Default::default(),
            screens_played: Default::default(),
            screens_behind: Vec::new(),
            screen_fonts: screen_fonts::ScreenFonts::default(),
            conversation_page: None,
            conversations_behind: Vec::new(),
            flows: Vec::new(),
            flow_front: 0,
            flow_cas: None,
            watching: flow_watch::Watching::default(),
            flow_area: Rect::NOTHING,
            translations_page: None,
            languages_tab: translations_page::LanguagesTab::default(),
            skeleton_page: None,
            tile_map_page: None,
            picture_view: None,
            sheet_page: None,
            effects: effects_tab::EffectsTab::default(),
            project_unkept: None,
            open_sheets: Default::default(),
            sound_page: sound_page::SoundPage::default(),
            material_page: material_page::MaterialPage::default(),
            kept_looks: picture_card3d::KeptLooks::default(),
            block_tool: block_tool3d::BlockTool::default(),
            pulling: block_pulling3d::BlockPulling::default(),
            joining3: None,
            block_asked: None,
            line_tool: line_tool3d::LineTool::default(),
            line_list: line_card3d::LineList::default(),
            states_page: states_page::StatesPage::default(),
            model_page: model_page::ModelPage::default(),
            material_looks: material_looks::MaterialLooks::default(),
            moment_page: moment_page::MomentPage::default(),
            settings_open: false,
            export_page: Default::default(),
            tables: Vec::new(),
            table_things: table_things::TableThings::default(),
            code_page: None,
            sounds: sounds::Sounds::default(),
            painting: tile_paint::Painting::default(),
            zone_points: zone_points::ZonePoints::default(),
            path_points: path_points::PathPoints::default(),
            area_shaping: camera_areas::AreaShaping::default(),
            light_held: false,
            light_moved: false,
            sound_held: None,
            sound_moved: false,
            placed_sounds: placed_sounds::PlacedSounds::default(),
            listening: false,
            shaping: zone_shaping::Shaping::default(),
            ends_dragged: ends::EndsDragged::default(),
            collider_shaping: collider_shaping::ColliderShaping::default(),
            play: play::PlayState::default(),
            project: None,
            unsaved: unsaved::Unsaved::default(),
            speed: speed_window::SpeedTest::default(),
            quit_now: false,
            between: between::Between::default(),
            found_last: Vec::new(),
            this_computer: graphics_page::ThisComputer::default(),
            is_away: false,
            sheets_loaded: Default::default(),
            alone: None,
            problems: Vec::new(),
            problems_found: None,
            read_files: problems::ReadFiles::default(),
            checked_files: problems::CheckedFiles::default(),
            code: crate::code::Checker::default(),
            pictures: rustc_hash::FxHashMap::default(),
            clips_files: rustc_hash::FxHashMap::default(),
            skeleton_files: rustc_hash::FxHashMap::default(),
            sights_stamp: 0,
            look_shown: None,
            worn: seasons::Worn::default(),
            loaded_stamp: None,
            tile_maps_read: None,
            tabs: documents::Tabs::default(),
        };
        editor.show_level(scene::test_level());
        editor
    }

    /// Keeps a change to the level called `step`: an undo step, or while
    /// the game runs, a change in the review list.
    fn commit(&mut self, step: &str) {
        if self.looks_back() {
            self.message = Some(
                "That's how it was then, and isn't kept: Back to now to change things".to_string(),
            );
        } else if let Some(level) = self.play.elsewhere() {
            // Playing in another level: there's nothing of the editor's to
            // keep it in, so it says so.
            self.message = Some(play::not_kept_in(level));
        } else if self.running() {
            self.review.record(&self.world, step);
        } else {
            self.history.commit(&self.world, step);
        }
    }

    /// Says `words` in the status bar.
    pub(crate) fn say(&mut self, words: String) {
        self.message = Some(words);
    }

    /// Keeps the game's settings (its pixels and ticks a second) in the
    /// project's file when they change.
    /// How far a gamepad's stick must lean before the game counts it: the
    /// project's own, or as a new project has it.
    pub(super) fn stick_dead_zone(&self) -> f32 {
        self.project
            .as_ref()
            .map_or(game::input::DEAD_ZONE, |p| p.file.game.stick_dead_zone())
    }

    /// Project settings › While playing: what's shown while playing.
    pub(super) fn debugging(&self) -> crate::project::Debugging {
        self.project
            .as_ref()
            .map(|p| p.file.debug)
            .unwrap_or_default()
    }

    /// Whether game code's line traces are drawn while playing: Show ›
    /// Line traces, or Project settings › While playing.
    pub(super) fn traces_shown(&self) -> bool {
        self.show_traces || self.debugging().traces
    }

    /// What the game does while its window isn't in front: in the editor,
    /// the editor's.
    pub(super) fn when_away(&self) -> crate::window_settings::Away {
        if self.is_only_tried() {
            return crate::window_settings::Away::GoesOn;
        }
        self.project
            .as_ref()
            .map(|p| p.file.window.away)
            .unwrap_or_default()
    }

    pub(super) fn keep_project_settings(&mut self) {
        let Some(project) = &mut self.project else {
            return;
        };
        let mut now = project
            .file
            .game
            .with_pixels(&self.pixels)
            .with_rules(self.rules);
        now.ticks_per_second = self.ticks_per_second;
        if now == project.file.game {
            return;
        }
        project.file.game = now;
        if let Err(why) = project.save() {
            self.message = Some(format!("Couldn't keep the game's settings: {why}"));
        }
    }

    /// [`Editor::keep_project`], once nothing is dragged or typed in.
    fn keep_project_settled(&mut self, ui: &egui::Ui) {
        if !ui.input(|i| i.pointer.any_down()) && !ui.ctx().text_edit_focused() {
            self.keep_project();
        }
    }

    /// Writes the project's settings to its file, if they changed since: each
    /// write has the whole project looked through again, so not on each step
    /// of a drag.
    pub(crate) fn keep_project(&mut self) {
        if let Some(what) = self.project_unkept.take()
            && let Some(project) = &mut self.project
            && let Err(why) = project.save()
        {
            self.message = Some(format!("Couldn't keep {what}: {why}"));
        }
    }

    /// What's picked and what's in front, as words: when they change, the
    /// fields shown are others.
    fn shown_now(&self) -> String {
        format!(
            "{:?} {:?} {} {:?} {:?} {:?} {:?} {:?} {:?} {:?}",
            self.selection.ids(),
            self.front(),
            self.tabs_front(),
            self.screen_page.as_ref().and_then(|p| p.picked()),
            self.skeleton_page.as_ref().and_then(|p| p.picked()),
            self.conversation_page
                .as_ref()
                .map(|p| (p.picked, p.speaker)),
            self.effect_front(),
            self.sound_front(),
            self.front_flow()
                .map(|f| (f.picked.last(), &f.thing, &f.inside)),
            self.tile_map_page.as_ref().and_then(|p| p.tile),
        )
    }

    /// Lets go of the keyboard when what's picked or in front changes. A
    /// field's place among the fields can then belong to another field,
    /// so what's typed next would land in the wrong box.
    /// A field that took the keyboard as the change was made (a rename
    /// started from a menu) keeps it: only one held from before lets go.
    fn drop_focus_on_change(&mut self, ctx: &egui::Context) {
        let now = self.shown_now();
        let focused = ctx.memory(|m| m.focused());
        if now != self.shown_last {
            if !self.shown_last.is_empty()
                && let Some(held) = focused.filter(|f| Some(*f) == self.focus_last)
            {
                ctx.memory_mut(|m| m.surrender_focus(held));
            }
            self.shown_last = now;
        }
        self.focus_last = ctx.memory(|m| m.focused());
    }

    /// The frame's slot sizes, as dragged.
    /// The level's world, for the scale check to fill.
    #[cfg(test)]
    pub(crate) fn world_for_scale(&mut self) -> &mut game::World {
        &mut self.world
    }

    /// Plays the level, for the scale check.
    #[cfg(test)]
    pub(crate) fn play_for_scale(&mut self) {
        self.play();
    }

    /// Hands back the view's picture the window's drawing was given, so a
    /// hidden editor leaves nothing behind.
    #[cfg(test)]
    pub(crate) fn let_go_of_view(&mut self, gpu: &egui_wgpu::RenderState) {
        if let Some(shown) = self.shown.take() {
            gpu.renderer.write().free_texture(&shown.texture);
        }
    }

    pub(crate) fn sizes(&self) -> Sizes {
        self.sizes
    }

    /// Sets the frame's slot sizes, as remembered from an earlier run.
    pub(crate) fn set_sizes(&mut self, sizes: Sizes) {
        self.sizes = sizes.sane();
    }

    /// The level's name: its file's, or the test scene's.
    fn level_name(&self) -> String {
        documents::name_of(self.path.as_deref(), self.entity_file)
    }

    /// Draws the editor.
    pub(crate) fn ui(&mut self, ui: &mut egui::Ui, gpu: &egui_wgpu::RenderState) {
        self.know_gpu(gpu);
        self.keep_project_settled(ui);
        self.drop_focus_on_change(ui.ctx());
        self.keep_screen_fonts(ui.ctx());
        self.keep_drawing();
        self.keep_materials(ui.ctx(), gpu);
        self.library_room = egui::Rect::NOTHING;
        // A click anywhere gives the Delete key back to the level, unless
        // it lands in a list that claims it as it's drawn.
        if ui.input(|i| i.pointer.any_pressed()) {
            self.keys_on = KeysOn::Level;
        }
        // The Game tab in front has the keys: the editor's are quiet, but
        // Shift + Esc, which lets go of them and brings the level forward.
        if self.front() == Front::Game
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, egui::Key::Escape))
        {
            self.let_go_of_game();
        }
        // A field being typed in, or a menu open, has Esc to itself.
        let typing = ui.ctx().text_edit_focused()
            || self.typing_last
            || egui::Popup::is_any_open(ui.ctx())
            || self.front() != Front::Level
            // Flying, the keys fly; dragging, Esc lets go.
            || self.look3.flying
            || self.dragged3.is_some();
        let painted = !typing
            && ui.input(|input| {
                self.path_keys(input)
                    || self.shape_keys(input)
                    || self.collider_keys(input)
                    || self.zone_keys(input)
                    || self.scatter_keys(input)
                    || self.paint_keys(input)
                    || self.line_keys(input)
                    || self.pulling_keys(input)
                    || self.tool_keys(input)
            });
        let mut command = ui.input_mut(|input| keys(input, typing || painted));
        self.search_key(ui, typing || painted);
        let room = ui.max_rect();
        ui.painter().rect_filled(room, 0.0, colour::APP);
        self.keep_library_current(ui.ctx());
        if !self.tile_files_waiting.is_empty() && !self.running() {
            self.follow_tile_files(&[]);
        }
        self.find_problems();
        self.keep_sounds();
        self.keep_rumbling(ui.input(|i| i.focused));
        self.listen(ui);
        let open = ui.ctx().animate_bool_with_time(
            egui::Id::new("bottom panel open"),
            self.drawer_open,
            DRAWER_SECONDS,
        );
        let mut places = frame::place_folding(room, &self.sizes, open);
        if !self.front().has_a_list() {
            places = places.without_left();
        }
        self.ribbon(ui, places.ribbon, places.right.x_range(), &mut command);
        match self.front() {
            Front::TileMap => self.tile_map_pictures(ui, places.left),
            Front::Sheet => self.sheet_list(ui, places.left),
            Front::Picture => self.picture_list(ui, places.left),
            Front::Effect => self.effects_list(ui, places.left),
            Front::Sound => self.sounds_list(ui, places.left),
            Front::Moment => self.moments_list(ui, places.left),
            Front::Model => self.model_parts(ui, places.left),
            Front::States => self.states_list(ui, places.left),
            Front::Screen => self.screen_elements(ui, places.left),
            Front::Settings => self.settings_list(ui, places.left),
            Front::Export => self.exports_list(ui, places.left),
            // The Conversation and flow pages take the left and right slots themselves.
            Front::Conversation | Front::Flow => {}
            front if !front.has_a_list() => {}
            _ => self.level_panel(ui, places.left, &mut command),
        }
        self.slots(ui, &places);
        let view = self.document_strip(ui, places.centre);
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(view));
        inside.set_clip_rect(view);
        // Asked again, as a tab may have been clicked in the strip.
        match self.front() {
            Front::Level => self.viewport(&mut inside, gpu),
            Front::Game => self.game_view(&mut inside, gpu),
            Front::Clips => self.clips_page(&mut inside, view),
            Front::Screen => self.screen_page(&mut inside, view, Some(gpu)),
            Front::Translations => self.translations_view(&mut inside, view),
            Front::Conversation => {
                self.conversation_view(ui, places.left, view, places.right);
            }
            Front::Flow => {
                // Watched, its game goes on; the keys stay the page's.
                self.run(ui);
                self.flow_view(ui, places.left, view, places.right);
            }
            Front::Skeleton => self.skeleton_page(&mut inside, view),
            Front::TileMap => self.tile_map_centre(&mut inside, view),
            Front::Picture => self.picture_centre(&mut inside, view),
            Front::Sheet => self.sheet_centre(&mut inside, view),
            Front::Code => self.code_page_view(&mut inside, view),
            Front::Table(_) => self.table_page(&mut inside, view),
            Front::Settings => self.settings_page(&mut inside, view),
            Front::Export => self.exports_page(&mut inside, view),
            Front::Effect => self.effects_centre(&mut inside, view),
            Front::Sound => self.sound_centre(&mut inside, view),
            Front::Moment => self.moment_centre(&mut inside, view, Some(gpu)),
            Front::Material => self.material_centre(&mut inside, view, gpu),
            Front::States => self.states_centre(&mut inside, view, gpu),
            Front::Model => self.model_centre(&mut inside, view, gpu),
        }
        self.finish_frame(ui, &places, command);
    }

    /// The end of each frame, whichever top tab is in front: the status
    /// bar, the slots' lines and edges, and what was asked for.
    /// Gives the level the project's draw layers, when they changed or
    /// another level opened.
    pub(super) fn keep_drawing(&mut self) {
        let drawing = self.project_drawing();
        if *self.world.drawing() != drawing {
            self.world.set_drawing(drawing);
        }
    }

    fn finish_frame(&mut self, ui: &mut egui::Ui, places: &Places, command: Option<Command>) {
        self.typing_last = ui.ctx().text_edit_focused();
        self.keep_importing(ui.ctx());
        self.note_said();
        self.status_bar(ui, places.status);
        frame::lines(ui, places);
        frame::drag_edges(ui, places, &mut self.sizes);
        self.keep_project_settings();
        self.keep_grid();
        if let Some(command) = command.or(self.asked_command.take())
            && self.can_do(command)
        {
            self.carry_out(command);
        }
        match self.file_window.chosen() {
            Some((Purpose::Open, Some(path))) => self.leave(Leaving::Level(path)),
            Some((Purpose::Save, Some(path))) => {
                let saved = self.save(path);
                self.saved_as(saved);
            }
            Some((Purpose::Save, None)) => self.saved_as(false),
            Some((Purpose::Folder, Some(path))) => self.show_folder(&path),
            Some((purpose @ (Purpose::ExportFolder | Purpose::Certificate), Some(path))) => {
                self.chosen_for_export(purpose, &path);
            }
            // The computer showed no window at all: say what works instead.
            Some((_, None)) if self.file_window.never_shown() => {
                self.message = Some(
                    "This computer showed no file window: open levels from the Library or the level's name at the top, and Save as names the file in the editor."
                        .to_string(),
                );
            }
            _ => {}
        }
        self.unsaved_question(ui.ctx());
        self.naming_dialog(ui.ctx());
        self.grid_copies_dialog(ui.ctx());
        self.atlas_dialog(ui.ctx());
        self.palette_dialog(ui.ctx());
        self.speed_window(ui.ctx());
        self.flow_cas_window(ui.ctx());
        self.keep_exporting(ui.ctx());
        self.password_dialog(ui.ctx());
        if std::mem::take(&mut self.quit_now) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// The bottom panel: its bar of tabs, and for now a note of what will
    /// be there.
    fn slots(&mut self, ui: &mut egui::Ui, places: &Places) {
        let tile_map = self.tile_map_in_front();
        let picked_map = if tile_map {
            None
        } else {
            self.tile_map_picked()
        };
        let tiles_tab = tile_map || picked_map.is_some();
        // A sprite sheet's pieces take the Library's place while it's in
        // front.
        let sheet_tab = self.sheet_in_front();
        match self.front() {
            Front::TileMap => self.tile_map_properties(ui, places.right),
            Front::Picture => self.picture_properties(ui, places.right),
            Front::Sheet => self.sheet_properties(ui, places.right),
            Front::Effect => self.effects_properties(ui, places.right),
            Front::Sound => self.sound_properties(ui, places.right),
            Front::Moment => self.moment_properties(ui, places.right),
            Front::Material => self.material_properties(ui, places.right),
            Front::States => self.states_properties(ui, places.right),
            Front::Model => self.model_properties(ui, places.right),
            Front::Conversation | Front::Flow => {}
            Front::Screen => self.screen_properties(ui, places.right),
            Front::Table(_) => self.table_properties(ui, places.right),
            Front::Code if self.stops.now.is_some() => {
                self.stopped_properties(ui, places.right);
            }
            Front::Export => self.exports_beside(ui, places.right),
            Front::Settings if self.settings_page == project_settings::SettingsPage::Graphics => {
                self.graphics_beside(ui, places.right);
            }
            _ => self.properties(ui, places.right),
        }
        ui.painter().rect_filled(places.bottom, 0.0, colour::PANEL);
        let bar = Rect::from_min_size(
            places.bottom.min,
            vec2(places.bottom.width(), size::BOTTOM_BAR_H),
        );
        ui.painter().rect_filled(bar, 0.0, colour::SHELF_BAR);
        let tabs = bar.shrink2(vec2(size::GAP, 0.0));
        let mut strip = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(tabs)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        strip.spacing_mut().item_spacing.x = 2.0;
        let count = match self.problems.len() {
            0 => String::new(),
            n => n.to_string(),
        };
        let waiting = match self.review.changes.len() {
            0 => String::new(),
            n => n.to_string(),
        };
        let stops = match self.stops.lines.iter().filter(|l| l.on).count() {
            0 => String::new(),
            n => n.to_string(),
        };
        // Pictures are a screen's page's own: elsewhere it's the Library.
        let on_screen = self.front() == Front::Screen;
        let front_tab = match self.bottom_tab {
            BottomTab::Pictures if !on_screen => BottomTab::Library,
            tab => tab,
        };
        let tabs_shown = [
            // A tile map's tiles take the Library's place while it's in
            // front or picked in the level.
            if sheet_tab {
                (BottomTab::Library, Icon::TileMap, "Sheet", String::new())
            } else if picked_map.is_some() {
                // Painting: the same drawer as a sprite sheet's.
                (BottomTab::Library, Icon::TileMap, "Sheet", String::new())
            } else if tiles_tab {
                (BottomTab::Library, Icon::TileMap, "Tile map", String::new())
            } else {
                (BottomTab::Library, Icon::Library, "Library", String::new())
            },
            (
                BottomTab::Pictures,
                Icon::Picture,
                "Pictures",
                String::new(),
            ),
            (BottomTab::Console, Icon::Console, "Console", String::new()),
            (BottomTab::Problems, Icon::WarningOutline, "Problems", count),
            (BottomTab::Changes, Icon::Check, "Changes", waiting),
            (BottomTab::Stops, Icon::Stop, "Stops", stops),
        ];
        for (tab, icon, name, count) in tabs_shown {
            if tab == BottomTab::Pictures && !on_screen {
                continue;
            }
            if frame::bottom_tab(&mut strip, icon, name, &count, front_tab == tab).clicked() {
                // A click on the tab in front folds the panel; any tab
                // opens it again.
                if front_tab == tab && self.drawer_open {
                    self.drawer_open = false;
                } else {
                    self.drawer_open = true;
                    self.bottom_tab = tab;
                }
            }
        }
        // The tools use only the room after the tabs.
        let after_tabs = Rect::from_min_max(
            pos2(strip.min_rect().right() + size::GAP * 2.0, tabs.top()),
            tabs.max,
        );
        let mut tools = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(after_tabs)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        tools.set_clip_rect(after_tabs);
        tools.spacing_mut().item_spacing.x = size::GAP;
        let (fold, name) = if self.drawer_open {
            (Icon::ChevronDown, "Fold the panel (Ctrl + Space)")
        } else {
            (Icon::ChevronUp, "Open the panel (Ctrl + Space)")
        };
        if fields::icon_button(&mut tools, fold, name).clicked() {
            self.drawer_open = !self.drawer_open;
        }
        if self.bottom_tab == BottomTab::Console && self.drawer_open {
            self.console_tools(&mut tools);
        }
        ui.painter().hline(
            bar.x_range(),
            bar.bottom() - 0.5,
            egui::Stroke::new(size::LINE, colour::LINE),
        );
        let under = Rect::from_min_max(pos2(bar.left(), bar.bottom()), places.bottom.max);
        if under.height() < 1.0 {
            return;
        }
        let mut body = ui.new_child(egui::UiBuilder::new().max_rect(under));
        body.set_clip_rect(under);
        let ui = &mut body;
        match front_tab {
            BottomTab::Pictures => self.screen_pieces(ui, under),
            BottomTab::Console => self.console_panel(ui, under),
            BottomTab::Library if sheet_tab => self.sheet_pieces_panel(ui, under),
            BottomTab::Library if tile_map => self.tile_map_tiles_panel(ui, under),
            BottomTab::Library => match picked_map {
                Some(id) => self.paint_drawer(ui, under, id),
                None => self.library_panel(ui, under),
            },
            BottomTab::Problems => self.problems_panel(ui, under),
            BottomTab::Changes => self.changes_panel(ui, under),
            BottomTab::Stops => self.stops_panel(ui, under),
        }
    }

    /// The centre's strip of document tabs: every level and entity open,
    /// the clips file open, every table open, and the + for a new entity. What's left under
    /// it, for the view.
    fn document_strip(&mut self, ui: &mut egui::Ui, centre: Rect) -> Rect {
        let whole = Rect::from_min_size(centre.min, vec2(centre.width(), size::DOC_TAB_H));
        ui.painter().rect_filled(whole, 0.0, colour::APP);
        // At the right, a list of every tab, for those run off the strip.
        let list = Rect::from_min_max(
            pos2(whole.right() - size::DOC_TAB_H, whole.top()),
            whole.max,
        );
        let mut corner = ui.new_child(egui::UiBuilder::new().max_rect(list).layout(
            egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
        ));
        self.all_tabs_menu(&mut corner);
        let strip = Rect::from_min_max(whole.min, pos2(list.left(), whole.bottom()));
        let mut tabs = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(strip)
                .layout(egui::Layout::left_to_right(egui::Align::Min)),
        );
        tabs.set_clip_rect(strip);
        // Every document open on its tab, then the + for a new entity.
        self.doc_tabs(&mut tabs);
        if frame::new_tab_button(&mut tabs, "New entity").clicked() {
            self.ask_new_entity();
        }
        Rect::from_min_max(pos2(centre.left(), whole.bottom()), centre.max)
    }
}

#[cfg(test)]
impl Editor {
    /// What the frame's start does with the Delete key's owner, for tests
    /// that draw one panel alone.
    pub(super) fn keys_frame_for_tests(&mut self, ui: &egui::Ui) {
        if ui.input(|i| i.pointer.any_pressed()) {
            self.keys_on = KeysOn::Level;
        }
    }
}

/// How long the bottom panel takes to fold or open, in seconds.
const DRAWER_SECONDS: f32 = 0.18;

/// A Console that starts by saying the editor started.
fn started() -> console::Console {
    let mut console = console::Console::default();
    console.add(
        console::Level::Info,
        &format!(
            "{} {} started.",
            crate::branding::NAME,
            env!("CARGO_PKG_VERSION")
        ),
    );
    console
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

/// Particles playing `effect` (as the file `torch`), for the scale check.
#[cfg(test)]
pub(crate) fn particles_for_scale(effect: game::effects::Effect) -> particles::Particles {
    let mut particles = particles::Particles::default();
    particles.start(vec![("Torch".to_string(), "torch".to_string(), effect)]);
    particles
}
