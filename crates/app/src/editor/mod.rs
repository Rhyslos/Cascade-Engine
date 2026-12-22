//! The editor, laid out as the project lead's design: the tab bar (File, whose menu opens and saves levels, and Home; the level's
//! name at the right), the ribbon (Edit, Create and, at the right end,
//! Play), then the frame: the Level slot on the left, Properties on the
//! right, the centre between them (a tab for each level or entity file
//! open, over the viewport) with the bottom panel under it (Library, Console, Problems
//! and Changes; `Ctrl + Space` folds it to its tab bar and opens it
//! again), and the status bar along the foot. The level starts as the
//! test scene, and every change can be undone and redone, or, made while
//! playing, kept or thrown away.

mod atlas;
mod camera_areas;
mod changes_panel;
mod character_card;
mod clip_hitboxes;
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
mod effects_tab;
mod input_page;
mod new_files;
mod project_settings;
#[cfg(test)]
pub(crate) use conversation_page::{
    graph_nodes as conversation_page_nodes, problems as conversation_page_problems,
};
mod draw_layers;
mod headless;
mod importing;
mod level_panel;
mod library_panel;
mod links_tab;
mod live_cards;
mod paint_drawer;
pub(crate) mod particles;
mod picture_view;
mod piece_names;
mod play;
mod problems;
mod properties;
mod review;
mod screen_fonts;
mod screen_page;
mod search;
mod selection;
mod sheet_animation;
mod sheet_checks;
mod sheet_collision;
mod sheet_folders;
mod sheet_page;
mod sheet_panel;
mod skeleton_page;
mod snapping;
mod sounds;
mod speed_window;
mod steps;
mod table_page;
mod tags;
mod templates;
mod tile_files;
mod tile_map_page;
mod tile_map_sheets;
mod tile_paint;
mod transform_tools;
mod translations;
mod translations_page;
mod unsaved;
mod view_pills;

pub(crate) use headless::{MOST_TICKS, Played, Playing};
#[cfg(test)]
pub(crate) use problems::code_problems;
pub(crate) use unsaved::Leaving;
mod path_cards;
mod path_points;
mod viewport;
mod zone_points;
mod zone_shaping;

use crate::gamepad::Gamepads;
use crate::level_file::{self, FileWindow, Purpose};
use crate::scene;
use crate::ui::frame::{self, Places, Sizes};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::{fields, ribbon, widgets};
use eframe::egui::{self, Align2, Rect, pos2, vec2};
use eframe::{egui_wgpu, wgpu};
use game::Clock;
use game::history::History;
use game::input::{Actions, Devices};
use game::world::{EntityId, NO_PICTURE, Transform, World};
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
    /// The keyboard, mouse and gamepad, fed while the game plays.
    devices: Devices,
    gamepads: Gamepads,
    /// The game's input actions: the project's, or the ready-made ones.
    actions: Actions,
    /// File › Project settings › Input's own state, and the tab in front.
    input_page: input_page::InputPage,
    tags_page: tags::TagsPage,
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
    /// The camera the Game tab sees through while playing: the game's own,
    /// at the game's size, apart from the level's view, which stays free
    /// to edit with.
    game_camera: Camera,
    /// Whether the Game tab is open (while playing), and whether it's in
    /// front, with the mouse and keys.
    game_tab: bool,
    front_game: bool,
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
    front_clips: bool,
    /// The screen open on its tab, and whether its tab is in front.
    screen_page: Option<screen_page::OpenScreen>,
    /// Other screens open on tabs behind it, kept as they are, undo and
    /// all, until they come forward again.
    screens_behind: Vec<screen_page::OpenScreen>,
    /// The project's fonts the window has, for screens' words.
    screen_fonts: screen_fonts::ScreenFonts,
    front_screen: bool,
    /// Whether the Translations page is in front.
    front_translations: bool,
    /// Whether the Conversation page is in front.
    front_conversation: bool,
    /// The conversation open on its page, if one is.
    conversation_page: Option<conversation_page::OpenConversation>,
    /// Other conversations open on tabs behind it, as [`Editor::screens_behind`].
    conversations_behind: Vec<conversation_page::OpenConversation>,
    /// The Translations page, while open.
    translations_page: Option<translations_page::TranslationsPage>,
    /// Project settings › Languages' own state.
    languages_tab: translations_page::LanguagesTab,
    /// The skeleton open on its tab, and whether it's in front.
    skeleton_page: Option<skeleton_page::OpenSkeleton>,
    front_skeleton: bool,
    /// The tile map open on its page, and whether its tab is in front.
    tile_map_page: Option<tile_map_page::OpenTileMap>,
    front_tile_map: bool,
    /// The picture shown large on its tab, and whether it's in front.
    picture_view: Option<picture_view::OpenPicture>,
    front_picture: bool,
    /// The sprite sheet open on its page, and whether it's in front.
    sheet_page: Option<sheet_page::OpenSheet>,
    front_sheet: bool,
    /// Which top tab is in front: Home or Effects.
    /// Whether an effect's tab is in front (`effects.front` says which).
    front_effect: bool,
    /// The Effects tab: the effects open and how the preview plays.
    effects: effects_tab::EffectsTab,
    /// Whether File › Project settings is open on its tab, and in front.
    settings_open: bool,
    front_settings: bool,
    /// The data tables open, each on a tab of its own, and which is in
    /// front of the level's, if one is.
    tables: Vec<table_page::OpenTable>,
    front_table: Option<usize>,
    /// Whether the code page (a saved entity's built-in code) is in front.
    front_code: bool,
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
    /// A freeform zone's shape being edited in the view: what's picked in it.
    shaping: zone_shaping::Shaping,
    /// Shaping a picked line or box collider in the view.
    collider_shaping: collider_shaping::ColliderShaping,
    /// The level as it was when Play was pressed, while the game runs.
    play: play::PlayState,
    /// The project open, if one is: its folder is the Library's.
    project: Option<crate::project::Project>,
    /// The question asked before changes would be lost.
    unsaved: unsaved::Unsaved,
    speed: speed_window::SpeedTest,
    /// Whether to close the window this frame, closing having been agreed.
    quit_now: bool,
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
    texture: egui::TextureId,
    /// How the window samples it: nearest for pixel-perfect, smoothed
    /// otherwise.
    filter: wgpu::FilterMode,
}

/// The bottom panel's tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BottomTab {
    Library,
    /// What the editor said and game code printed.
    Console,
    Problems,
    /// Changes made while playing.
    Changes,
}

impl Editor {
    /// Opens the editor on the window's GPU, or explains why it can't.
    pub(crate) fn new(gpu: &egui_wgpu::RenderState) -> Result<Self, String> {
        let mut renderer = Renderer::new(&gpu.device);
        let slime = load_picture(&mut renderer, gpu, TEST_SPRITE)?;
        let square = renderer.add_picture(&gpu.device, &gpu.queue, [1, 1], &[255, 255, 255, 255]);
        let dot = renderer.add_picture(
            &gpu.device,
            &gpu.queue,
            [particles::DOT, particles::DOT],
            &particles::dot_picture(),
        );
        let mut editor = Self::headless();
        editor.renderer = Some(renderer);
        editor.slime = Some(slime);
        editor.square = square;
        editor.dot = dot;
        editor.sounds = sounds::Sounds::open();
        Ok(editor)
    }

    /// The editor with nothing to draw with, on the test scene: for
    /// checking and playing a project from the command line, as the editor
    /// would.
    pub(crate) fn headless() -> Self {
        let mut editor = Self {
            renderer: None,
            slime: None,
            square: None,
            dot: None,
            particles: particles::Particles::default(),
            world: World::default(),
            history: History::new(&World::default()),
            path: None,
            file_window: FileWindow::default(),
            message: None,
            clock: play::stopped_clock(),
            devices: Devices::default(),
            gamepads: Gamepads::default(),
            actions: Actions::default(),
            input_page: input_page::InputPage::default(),
            tags_page: tags::TagsPage::default(),
            draw_layers_page: draw_layers::DrawLayersPage::default(),
            settings_page: project_settings::SettingsPage::default(),
            settings_folded: std::collections::BTreeSet::new(),
            settings_search: String::new(),
            game: None,
            camera: Camera::default(),
            game_camera: Camera::default(),
            game_tab: false,
            front_game: false,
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
            show_traces: false,
            tile_grid_hidden: false,
            traces: Vec::new(),
            asked_command: None,
            tab_order: Vec::new(),
            shown_last: String::new(),
            focus_last: None,
            typing_last: false,
            game_seen: None,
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
            front_clips: false,
            screen_page: None,
            screens_behind: Vec::new(),
            screen_fonts: screen_fonts::ScreenFonts::default(),
            front_screen: false,
            front_translations: false,
            front_conversation: false,
            conversation_page: None,
            conversations_behind: Vec::new(),
            translations_page: None,
            languages_tab: translations_page::LanguagesTab::default(),
            skeleton_page: None,
            front_skeleton: false,
            tile_map_page: None,
            front_tile_map: false,
            picture_view: None,
            front_picture: false,
            sheet_page: None,
            front_sheet: false,
            front_effect: false,
            effects: effects_tab::EffectsTab::default(),
            settings_open: false,
            front_settings: false,
            tables: Vec::new(),
            front_table: None,
            front_code: false,
            code_page: None,
            sounds: sounds::Sounds::default(),
            painting: tile_paint::Painting::default(),
            zone_points: zone_points::ZonePoints::default(),
            path_points: path_points::PathPoints::default(),
            area_shaping: camera_areas::AreaShaping::default(),
            shaping: zone_shaping::Shaping::default(),
            collider_shaping: collider_shaping::ColliderShaping::default(),
            play: play::PlayState::default(),
            project: None,
            unsaved: unsaved::Unsaved::default(),
            speed: speed_window::SpeedTest::default(),
            quit_now: false,
            problems: Vec::new(),
            problems_found: None,
            read_files: problems::ReadFiles::default(),
            checked_files: problems::CheckedFiles::default(),
            code: crate::code::Checker::default(),
            pictures: rustc_hash::FxHashMap::default(),
            clips_files: rustc_hash::FxHashMap::default(),
            skeleton_files: rustc_hash::FxHashMap::default(),
            sights_stamp: 0,
            tile_maps_read: None,
            tabs: documents::Tabs::default(),
        };
        editor.show_level(scene::test_level());
        editor
    }

    /// Makes `world` the level being edited. A running game stops first.
    fn show_level(&mut self, world: World) {
        self.stop();
        self.copy_files.clear();
        self.history = History::new(&world);
        self.world = world;
        self.selection.clear();
        self.dragging = None;
        self.level = level_panel::LevelPanel::default();
        self.review.clear();
        self.watch.forget();
    }

    /// Keeps a change to the level called `step`: an undo step, or while
    /// the game runs, a change in the review list.
    fn commit(&mut self, step: &str) {
        if let Some(level) = self.play.elsewhere() {
            // Playing in another level: there's nothing of the editor's to
            // keep it in, so it says so.
            self.message = Some(play::not_kept_in(level));
        } else if self.running() {
            self.review.record(&self.world, step);
        } else {
            self.history.commit(&self.world, step);
        }
    }

    /// With a page in front other than a level's, whether it has a change
    /// to undo and to redo.
    fn page_steps(&self) -> Option<[bool; 2]> {
        let both = |can: &dyn Fn(bool) -> bool| [can(true), can(false)];
        if self.effect_in_front() {
            return Some(both(&|back| self.effects.can_step(back)));
        }
        if let Some(open) = self.front_table.and_then(|at| self.tables.get(at)) {
            Some(both(&|back| open.can_step(back)))
        } else if self.front_clips
            && let Some(page) = &self.clips_page
        {
            Some(both(&|back| page.can_step(back)))
        } else if self.front_screen
            && let Some(page) = &self.screen_page
        {
            Some(both(&|back| page.can_step(back)))
        } else if self.tile_map_in_front()
            && let Some(page) = &self.tile_map_page
        {
            Some(both(&|back| page.can_step(back)))
        } else if self.sheet_in_front()
            && let Some(page) = &self.sheet_page
        {
            Some(both(&|back| page.can_step(back)))
        } else if self.front_skeleton
            && let Some(page) = &self.skeleton_page
        {
            Some(both(&|back| page.can_step(back)))
        } else if self.front_conversation
            && let Some(page) = &self.conversation_page
        {
            Some(both(&|back| page.can_step(back)))
        } else if self.front_settings || self.front_translations {
            Some([false, false])
        } else {
            None
        }
    }

    /// Lets go of every drag in the view and on the Clips page, as an undo
    /// or redo comes, so it isn't written over by the drag going on.
    fn let_go_of_drags(&mut self) {
        self.path_points.let_go();
        self.area_shaping.let_go();
        self.shaping.let_go();
        self.collider_shaping.let_go();
        if let Some(page) = &mut self.clips_page {
            page.hitboxes.let_go();
        }
    }

    /// Undoes or redoes the last step, saying which.
    fn step(&mut self, back: bool) {
        self.let_go_of_drags();
        if self.effect_in_front() {
            self.message = Some(self.step_effect(back));
            return;
        }
        if self.front_table.is_some() {
            self.message = Some(self.step_table(back));
            return;
        }
        if self.front_clips
            && let Some(page) = &mut self.clips_page
        {
            let done = page.step(back);
            self.message = Some(steps::said(done, back, page.name()));
            if done {
                page.unsaved = true;
            }
            return;
        }
        if self.front_screen && self.screen_page.is_some() {
            self.message = Some(self.step_screen(back));
            return;
        }
        if self.front_skeleton && self.skeleton_page.is_some() {
            self.message = Some(self.step_skeleton(back));
            return;
        }
        if self.tile_map_in_front() {
            self.message = Some(self.step_tile_map(back));
            return;
        }
        if self.sheet_in_front() {
            self.message = Some(self.step_sheet(back));
            return;
        }
        if self.front_conversation && self.conversation_page.is_some() {
            self.message = Some(self.step_conversation(back));
            return;
        }
        if self.front_settings || self.front_translations {
            return;
        }
        if back && let Some(name) = self.review.bring_back(self.history.steps_made()) {
            self.bottom_tab = BottomTab::Changes;
            self.message = Some(format!("Brought back: {name}"));
            return;
        }
        if self.running() {
            self.message = Some(
                "Stop the game to undo: changes made while playing wait in Changes".to_string(),
            );
            return;
        }
        let done = if back {
            self.history.undo(&mut self.world)
        } else {
            self.history.redo(&mut self.world)
        };
        self.message = Some(match (done, back) {
            (Some(name), true) => format!("Undid: {name}"),
            (Some(name), false) => format!("Redid: {name}"),
            (None, true) => "Nothing to undo".to_string(),
            (None, false) => "Nothing to redo".to_string(),
        });
        self.selection.keep_in(&self.world);
    }

    /// Does what the File menu, the ribbon or a key asked. While the game
    /// runs, saving waits for Stop, and Undo only brings back a change
    /// thrown away.
    fn carry_out(&mut self, command: Command) {
        if matches!(command, Command::Save | Command::SaveAs) && self.running() {
            self.message = Some(play::STOP_FIRST.to_string());
            return;
        }
        // Ctrl + S on a page's tab saves that page, not the level behind it.
        if command == Command::Save && self.save_page_in_front() {
            return;
        }
        match (command, &self.path) {
            (Command::FoldDrawer, _) => self.drawer_open = !self.drawer_open,
            (Command::Undo, _) => self.step(true),
            (Command::Redo, _) => self.step(false),
            (Command::AddEntity, _) => self.add_entity(self.camera.centre),
            (Command::AddCamera, _) => self.add_camera(self.camera.centre),
            (Command::AddSprite, _) => self.add_sprite(self.camera.centre),
            (Command::AddPath, _) => self.add_path(self.camera.centre),
            (Command::Play, _) => self.play(),
            (Command::Stop, _) => self.stop(),
            (Command::Pause, _) => self.pause(),
            (Command::Step, _) => self.step_once(),
            // Delete works on the list clicked in last; the others handle
            // their own.
            (Command::Delete, _) if self.keys_on == KeysOn::Level => self.delete_selection(),
            (Command::Delete, _) => {}
            (Command::Duplicate, _) => self.duplicate_selection(),
            (Command::Frame, _) => self.frame_selection(),
            (Command::Deselect, _) => self.selection.clear(),
            (Command::Rename, _) => {
                if let Some(id) = self.selection.ids().first().copied()
                    && let Some(entity) = self.world.get(id)
                {
                    let name = entity.name.clone();
                    self.level.rename(id, &name);
                }
            }
            (Command::Open, _) => self
                .file_window
                .ask(Purpose::Open, "", level_file::EXTENSION),
            (Command::NewEntity, _) => self.ask_new_entity(),
            (Command::New(new), _) => {
                if self.library.is_some() {
                    self.ask_name(new);
                } else {
                    self.message = Some(format!(
                        "A new {} goes in a project: open one, or save the level first",
                        new.word()
                    ));
                }
            }
            (Command::Import, _) => self.ask_import(None),
            (Command::OpenCopyFile, _) => {
                if let Some(id) = self.selection.ids().first().copied() {
                    self.open_copy_file(id);
                }
            }
            (Command::SaveAsEntityFile, _) => {
                if let Some(id) = self.selection.ids().first().copied() {
                    self.save_as_entity_file(id);
                }
            }
            (Command::Save, Some(path)) => {
                self.save(path.clone());
            }
            (Command::Save | Command::SaveAs, _) => {
                // An entity file is named after its entity, as it starts.
                let first = || {
                    self.world
                        .iter()
                        .find(|(_, e)| e.parent().is_none())
                        .map(|(_, e)| e.name.clone())
                };
                let name = self
                    .path
                    .as_ref()
                    .and_then(|p| p.file_stem())
                    .map(|n| n.to_string_lossy().into_owned())
                    .or_else(|| self.entity_file.then(first).flatten())
                    .unwrap_or_else(|| "Level".to_string());
                let extension = if self.entity_file {
                    self.entity_ending()
                } else {
                    level_file::EXTENSION
                };
                // In a project, the editor's own window, into the Library's
                // open folder; without one, the computer's.
                if self.library.is_some() {
                    self.ask_save_as(&name);
                } else {
                    self.file_window.ask(Purpose::Save, &name, extension);
                }
            }
        }
    }

    /// In an entity file, puts `id`, just made at the top, under the
    /// file's one entity, keeping where it is in the world.
    fn put_under_the_top(&mut self, id: game::world::EntityId) {
        if self.entity_file {
            under_the_top(&mut self.world, id);
        }
    }

    /// Asks for a new entity: with a project open, the New entity window
    /// (its templates and its name, made in the entities' folder);
    /// without one, an empty entity on a new tab, not saved yet.
    pub(super) fn ask_new_entity(&mut self) {
        if self.library.is_some() {
            self.ask_name(new_files::NewFile::Entity);
        } else {
            self.leave(Leaving::NewEntity);
        }
    }

    /// Starts a new entity file, not saved yet: one empty entity, named
    /// Entity, at the world's middle.
    pub(super) fn new_entity(&mut self) {
        let mut world = game::World::default();
        world.spawn("Entity", Transform::default());
        self.show_level(world);
        self.path = None;
        self.entity_file = true;
        self.camera.centre = [0.0, 0.0];
        self.message = Some(
            "A new entity: build it here, then save it as a .centity file to place copies of it in levels"
                .to_string(),
        );
    }

    /// Why what's open can't be saved as an entity file, if it can't.
    fn not_one_entity(&self) -> Option<String> {
        not_one_entity(&self.world)
    }

    /// The ending a saved entity open is saved as under a new name: a
    /// sprite's stays a sprite's.
    pub(super) fn entity_ending(&self) -> &'static str {
        let sprite = self
            .path
            .as_ref()
            .and_then(|p| p.extension())
            .is_some_and(|e| e.eq_ignore_ascii_case(level_file::SPRITE_EXTENSION));
        if sprite {
            level_file::SPRITE_EXTENSION
        } else {
            level_file::ENTITY_EXTENSION
        }
    }

    /// Saves the level to `path`, saying how it went.
    /// Whether it was saved.
    fn save(&mut self, path: PathBuf) -> bool {
        let as_entity = level_file::is_entity_file(&path);
        if as_entity && let Some(why) = self.not_one_entity() {
            self.message = Some(format!("Couldn't save {}: {why}", file_name(&path)));
            return false;
        }
        if let Some(library) = &self.library {
            copies::own_parts(&mut self.world, library, &self.copy_files);
        }
        let saved = level_file::save(&path, &self.write_tile_maps());
        self.message = Some(match &saved {
            Ok(()) => {
                let said = format!("Saved {}", file_name(&path));
                self.history.mark_saved();
                self.follow_folder(&path);
                self.entity_file = as_entity;
                self.path = Some(path);
                said
            }
            Err(why) => format!("Couldn't save {}: {why}", file_name(&path)),
        });
        saved.is_ok()
    }

    /// Opens the level or entity file at `path` on a tab of its own, or
    /// brings its tab to the front if it's open already.
    fn open_in_tab(&mut self, path: PathBuf) {
        // A level opened comes in front of an effect's tab.
        self.front_effect = false;
        match self.tab_of(&path) {
            Some(tab) => {
                self.switch_to(tab);
                self.message = Some(format!("{} is open", file_name(&path)));
            }
            None => self.open(path, true),
        }
    }

    /// Opens the level at `path`, on a new tab or in the one in front,
    /// saying how it went. One that can't be read leaves the tabs alone.
    fn open(&mut self, path: PathBuf, new_tab: bool) {
        self.message = Some(match level_file::read(&path) {
            Ok(mut world) => {
                self.follow_folder(&path);
                self.read_tile_maps(&mut world);
                if let Some(library) = &self.library {
                    // An entity file being opened can't hold a copy of
                    // itself.
                    let mut visiting: Vec<String> = path
                        .strip_prefix(library.root())
                        .ok()
                        .and_then(|r| library.at(&r.to_string_lossy().replace('\\', "/")))
                        .and_then(|e| e.id.as_ref())
                        .map(|id| vec![id.as_str().to_string()])
                        .unwrap_or_default();
                    for why in copies::expand(&mut world, library, &mut visiting) {
                        self.console.add(console::Level::Warning, &why);
                    }
                }
                if new_tab {
                    self.add_tab();
                }
                self.show_level(world);
                self.remember_copy_files();
                let said = format!("Opened {}", file_name(&path));
                self.entity_file = level_file::is_entity_file(&path);
                self.path = Some(path);
                said
            }
            Err(why) => format!("Couldn't open {}: {why}", file_name(&path)),
        });
    }

    /// After a level at `path` is saved or opened: the Library keeps the
    /// project's folder while the level is inside it; a level outside
    /// leaves the project, and the Library shows its own folder.
    fn follow_folder(&mut self, path: &std::path::Path) {
        if self
            .project
            .as_ref()
            .is_some_and(|p| path.starts_with(&p.root))
        {
            return;
        }
        self.project = None;
        if let Some(folder) = path.parent() {
            self.show_folder(folder);
        }
    }

    /// Says `words` in the status bar.
    pub(crate) fn say(&mut self, words: String) {
        self.message = Some(words);
    }

    /// Opens the project at `path` (its folder or its project file): the
    /// Library shows its folder, its pixels are the game's, and its first
    /// level opens (an empty one if it's gone). Its name, or why it can't
    /// be opened.
    pub(crate) fn open_project(&mut self, path: &std::path::Path) -> Result<String, String> {
        // A project from before Cascade's own file endings is renamed to
        // them first.
        let root = crate::project::folder_of(path);
        let renamed = crate::old_endings::bring_up_to_date(&root)
            .map_err(|why| format!("its files couldn't be given Cascade's endings: {why}"))?;
        let path = match crate::old_endings::new_name(
            &path.file_name().unwrap_or_default().to_string_lossy(),
        ) {
            Some(new) if crate::project::is_project_file(path) => root.join(new),
            _ => path.to_path_buf(),
        };
        let project = crate::project::open(&path)?;
        if renamed > 0 {
            self.console.add(
                console::Level::Info,
                &format!("Gave {renamed} files Cascade's own endings (.clevel, .cge, .centity…)"),
            );
        }
        self.close_all_tabs();
        self.show_folder(&project.root);
        self.pixels = project.file.game.pixels();
        self.ticks_per_second = project.file.game.ticks();
        self.rules = project.file.game.rules();
        self.actions = crate::project::actions_from(project.file.actions.as_deref());
        self.snapping = snapping::Snapping::from_kept(&project.file.grid);
        self.input_page = input_page::InputPage::default();
        let main = project.main_level();
        let name = project.file.name.clone();
        self.project = Some(project);
        if main.is_file() {
            self.open(main, false);
        } else {
            self.show_level(World::default());
            self.entity_file = false;
            self.message = Some(format!(
                "{name}'s first level is missing: a new one will be saved there"
            ));
            self.path = Some(main);
        }
        Ok(name)
    }

    /// Opens the level or entity file at `path` as the only tab, as the
    /// editor starts on it.
    pub(crate) fn open_alone(&mut self, path: PathBuf) {
        self.close_all_tabs();
        self.open(path, false);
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

    /// Project settings › Debugging: what's shown while playing.
    pub(super) fn debugging(&self) -> crate::project::Debugging {
        self.project
            .as_ref()
            .map(|p| p.file.debug)
            .unwrap_or_default()
    }

    /// Whether game code's line traces are drawn while playing: Show ›
    /// Line traces, or Project settings › Debugging.
    pub(super) fn traces_shown(&self) -> bool {
        self.show_traces || self.debugging().traces
    }

    /// Whether the game stops while the editor's window isn't in front.
    pub(super) fn pauses_when_away(&self) -> bool {
        self.project
            .as_ref()
            .is_some_and(|p| p.file.game.pause_when_away)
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

    /// Create › Sprite: in a project, a sprite file named first and a copy
    /// of it placed; without one, a sprite kept in the level alone.
    fn create_sprite(&mut self, command: &mut Option<Command>) {
        if self.library.is_some() {
            self.ask_sprite_to_place();
        } else {
            *command = Some(Command::AddSprite);
        }
    }

    /// Adds a slime to the level with its feet at `place`.
    fn add_sprite(&mut self, place: [f32; 2]) {
        let name = free_name(&self.world, "Sprite");
        let sprite = self.world.spawn(&name, Transform::at(place));
        if let Some(entity) = self.world.get_mut(sprite) {
            entity.look = Some(game::world::Look::new(game::world::NO_PICTURE));
        }
        self.put_under_the_top(sprite);
        self.commit("Add a sprite");
        self.selection.only(sprite);
        self.level.rename(sprite, &name);
    }

    /// Adds a camera at `place`, picked: active if the level has no active
    /// camera yet, so the first one is the one the game looks through.
    fn add_camera(&mut self, place: [f32; 2]) {
        let name = free_name(&self.world, "Camera");
        let active = self.world.active_camera().is_none();
        let camera = self.world.spawn(&name, Transform::at(place));
        if let Some(entity) = self.world.get_mut(camera) {
            entity.camera = Some(Box::new(game::cameras::Camera {
                active,
                ..game::cameras::Camera::default()
            }));
        }
        self.put_under_the_top(camera);
        self.commit("Add a camera");
        self.selection.only(camera);
        self.level.rename(camera, &name);
    }

    /// Adds a path at `place`, with no points yet, picked so its points are
    /// drawn next in the view (`path_points.rs`); one undo step.
    fn add_path(&mut self, place: [f32; 2]) {
        let name = free_name(&self.world, "Path");
        let path = self.world.spawn(&name, Transform::at(place));
        if let Some(entity) = self.world.get_mut(path) {
            entity.path = Some(game::paths::Path::default());
        }
        self.put_under_the_top(path);
        self.commit("Add a path");
        self.selection.only(path);
        self.message = Some("Click in the view to place the path's points; Enter ends it, the first point closes it".into());
    }

    /// Adds an empty entity at `place`, with only a name and a place: to
    /// group things under, or to mark a spot. Picked; one undo step.
    fn add_entity(&mut self, place: [f32; 2]) {
        let name = free_name(&self.world, "Entity");
        let entity = self.world.spawn(&name, Transform::at(place));
        self.put_under_the_top(entity);
        self.commit("Add an entity");
        self.selection.only(entity);
        // Named as it's made: its row in the Level list waits for a name.
        self.level.rename(entity, &name);
    }

    /// Deletes what's picked, with its children: one undo step.
    fn delete_selection(&mut self) {
        // A copy's children from its file are the file's: not deleted here.
        let ids: Vec<_> = selection::tops(&self.world, self.selection.ids())
            .into_iter()
            .filter(|id| !self.world.get(*id).is_some_and(|e| e.in_copy))
            .collect();
        if ids.is_empty() {
            if !self.selection.ids().is_empty() {
                self.message = Some(
                    "That's from a copy's file: open the file to delete it (right-click › Open its file)"
                        .to_string(),
                );
            }
            return;
        }
        let name = selection::step_name(&self.world, "Delete", &ids);
        selection::delete(&mut self.world, &ids);
        self.commit(&name);
        self.selection.clear();
        self.message = Some(name);
    }

    /// Copies what's picked, with its children, and picks the copies:
    /// one undo step.
    fn duplicate_selection(&mut self) {
        let ids = selection::tops(&self.world, self.selection.ids());
        if ids.is_empty() {
            return;
        }
        let name = selection::step_name(&self.world, "Duplicate", &ids);
        let copies = selection::duplicate(&mut self.world, &ids);
        self.commit(&name);
        self.selection.set(copies);
        self.message = Some(name);
    }

    /// What's picked and what's in front, as words: when they change, the
    /// fields shown are others.
    fn shown_now(&self) -> String {
        format!(
            "{:?} {} {} {} {} {} {} {} {} {} {:?} {} {:?} {:?} {:?} {:?} {:?}",
            self.selection.ids(),
            self.tile_map_in_front(),
            self.front_clips,
            self.front_screen,
            self.front_skeleton,
            self.front_settings,
            self.front_conversation,
            self.front_translations,
            self.front_code,
            self.front_effect,
            self.front_table,
            self.tabs_front(),
            self.screen_page.as_ref().and_then(|p| p.picked()),
            self.skeleton_page.as_ref().and_then(|p| p.picked()),
            self.conversation_page
                .as_ref()
                .map(|p| (p.picked, p.speaker)),
            self.effect_front(),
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

    /// Saves the page in front, if a page's tab is, saying so; whether one
    /// was.
    fn save_page_in_front(&mut self) -> bool {
        let Some(saved) = self.save_front_page() else {
            return false;
        };
        if saved {
            let name = self
                .open_doc_tabs()
                .into_iter()
                .map(|t| self.doc_tab_look(t, &[]))
                .find(|(_, _, front)| *front)
                .map(|(_, name, _)| name);
            if let Some(name) = name {
                self.message = Some(format!("Saved {name}"));
            }
        }
        true
    }

    /// Centres the view on what's picked (a tile map's painted cells), at
    /// the closest zoom step that shows all of it.
    fn frame_selection(&mut self) {
        let mut points: Vec<[f32; 2]> = Vec::new();
        for id in self.selection.ids() {
            // A tile map: its painted cells, not where it stands.
            let painted = self
                .world
                .get(*id)
                .and_then(|e| e.tiles.as_deref())
                .and_then(|map| {
                    let placed = self.world.world_transform(*id)?;
                    game::tiles::painted_area(map, &placed, self.pixels.per_unit)
                });
            if let Some([[x0, y0], [x1, y1]]) = painted {
                points.extend([[x0, y0], [x1, y1]]);
                continue;
            }
            match self.shapes.iter().find(|(shape, _)| shape == id) {
                Some((_, quad)) => points.extend(quad),
                // Nothing drawn for it (no look): its place alone.
                None => points.extend(self.world.world_transform(*id).map(|t| t.position)),
            }
        }
        if let Some((centre, zoom)) = framing(&points, self.pixels.per_unit, self.pixels.resolution)
        {
            self.camera.centre = centre;
            self.camera.zoom = zoom;
        }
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
        self.drop_focus_on_change(ui.ctx());
        self.keep_screen_fonts(ui.ctx());
        self.keep_drawing();
        self.library_room = egui::Rect::NOTHING;
        // A click anywhere gives the Delete key back to the level, unless
        // it lands in a list that claims it as it's drawn.
        if ui.input(|i| i.pointer.any_pressed()) {
            self.keys_on = KeysOn::Level;
        }
        // The Game tab in front has the keys: the editor's are quiet, but
        // Shift + Esc, which lets go of them and brings the level forward.
        if self.front_game
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, egui::Key::Escape))
        {
            self.let_go_of_game();
        }
        // A field being typed in, or a menu open, has Esc to itself.
        let typing = ui.ctx().text_edit_focused()
            || self.typing_last
            || egui::Popup::is_any_open(ui.ctx())
            || self.front_game
            || self.front_settings
            || self.front_clips
            || self.front_screen
            || self.front_translations
            || self.front_conversation
            || self.front_skeleton
            || self.tile_map_in_front()
            || self.picture_in_front()
            || self.sheet_in_front()
            || self.effect_in_front()
            || self.front_table.is_some()
            || self.front_code;
        let painted = !typing
            && ui.input(|input| {
                self.path_keys(input)
                    || self.shape_keys(input)
                    || self.collider_keys(input)
                    || self.zone_keys(input)
                    || self.paint_keys(input)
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
        let open = ui.ctx().animate_bool_with_time(
            egui::Id::new("bottom panel open"),
            self.drawer_open,
            DRAWER_SECONDS,
        );
        let places = frame::place_folding(room, &self.sizes, open);
        self.ribbon(ui, places.ribbon, places.right.x_range(), &mut command);
        if self.tile_map_in_front() {
            self.tile_map_pictures(ui, places.left);
            self.slots(ui, &places);
            let view = self.document_strip(ui, places.centre);
            let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(view));
            inside.set_clip_rect(view);
            self.tile_map_centre(&mut inside, view);
            self.finish_frame(ui, &places, command);
            return;
        }
        if self.sheet_in_front() {
            self.sheet_list(ui, places.left);
            self.slots(ui, &places);
            let view = self.document_strip(ui, places.centre);
            let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(view));
            inside.set_clip_rect(view);
            self.sheet_centre(&mut inside, view);
            self.finish_frame(ui, &places, command);
            return;
        }
        if self.picture_in_front() {
            self.picture_list(ui, places.left);
            self.slots(ui, &places);
            let view = self.document_strip(ui, places.centre);
            let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(view));
            inside.set_clip_rect(view);
            self.picture_centre(&mut inside, view);
            self.finish_frame(ui, &places, command);
            return;
        }
        if self.effect_in_front() {
            self.effects_list(ui, places.left);
            self.slots(ui, &places);
            let view = self.document_strip(ui, places.centre);
            let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(view));
            inside.set_clip_rect(view);
            self.effects_centre(&mut inside, view);
            self.finish_frame(ui, &places, command);
            return;
        }
        // The Conversation page takes the left and right slots too.
        if self.front_settings && self.settings_open && self.project.is_some() {
            self.settings_list(ui, places.left);
        } else if !(self.front_conversation && self.conversation_page.is_some()) {
            self.level_panel(ui, places.left, &mut command);
        }
        self.slots(ui, &places);
        let view = self.document_strip(ui, places.centre);
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(view));
        inside.set_clip_rect(view);
        if self.front_settings && self.settings_open && self.project.is_some() {
            self.front_clips = false;
            self.front_game = false;
            self.front_skeleton = false;
            self.front_screen = false;
            self.front_translations = false;
            self.front_conversation = false;
            self.front_table = None;
            self.front_code = false;
            self.settings_page(&mut inside, view);
        } else if self.front_table.is_some_and(|at| at < self.tables.len()) {
            self.front_clips = false;
            self.front_game = false;
            self.front_skeleton = false;
            self.front_settings = false;
            self.front_screen = false;
            self.front_translations = false;
            self.front_conversation = false;
            self.table_page(&mut inside, view);
        } else if self.front_clips && self.clips_page.is_some() {
            self.front_table = None;
            self.front_code = false;
            self.front_screen = false;
            self.front_translations = false;
            self.front_conversation = false;
            self.clips_page(&mut inside, view);
        } else if self.front_screen && self.screen_page.is_some() {
            self.front_table = None;
            self.front_code = false;
            self.front_clips = false;
            self.front_game = false;
            self.front_skeleton = false;
            self.front_settings = false;
            self.screen_page(&mut inside, view);
        } else if self.front_translations && self.translations_page.is_some() {
            self.front_table = None;
            self.front_code = false;
            self.front_clips = false;
            self.front_game = false;
            self.front_skeleton = false;
            self.front_settings = false;
            self.front_screen = false;
            self.translations_view(&mut inside, view);
        } else if self.front_conversation && self.conversation_page.is_some() {
            self.front_table = None;
            self.front_code = false;
            self.front_clips = false;
            self.front_game = false;
            self.front_skeleton = false;
            self.front_settings = false;
            self.front_screen = false;
            self.front_translations = false;
            self.conversation_view(ui, places.left, view, places.right);
        } else if self.front_skeleton && self.skeleton_page.is_some() {
            self.front_table = None;
            self.front_code = false;
            self.front_screen = false;
            self.front_translations = false;
            self.front_conversation = false;
            self.front_settings = false;
            self.skeleton_page(&mut inside, view);
        } else if self.front_code && self.code_page.is_some() {
            self.code_page_view(&mut inside, view);
        } else if self.front_game && self.game_tab && self.running() {
            self.front_table = None;
            self.front_code = false;
            self.front_clips = false;
            self.front_screen = false;
            self.front_translations = false;
            self.front_conversation = false;
            self.front_skeleton = false;
            self.front_settings = false;
            self.game_view(&mut inside, gpu);
        } else {
            self.front_clips = false;
            self.front_game = false;
            self.front_skeleton = false;
            self.front_settings = false;
            self.front_table = None;
            self.front_code = false;
            self.front_screen = false;
            self.front_translations = false;
            self.front_conversation = false;
            self.viewport(&mut inside, gpu);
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
        self.speed_window(ui.ctx());
        if std::mem::take(&mut self.quit_now) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// The tab bar: the tabs, and the level's name at the right. No logo:
    /// the window's own title bar shows it just above (the project lead,
    /// 2 December 2026).
    /// The ribbon's right end, before the play strip: the project's and
    /// the level's names, each opening its menu, an amber dot after the
    /// level's while it has changes not saved, and the search in the room
    /// left between them and the tools (`tools_end`).
    fn ribbon_end(
        &mut self,
        ui: &mut egui::Ui,
        bar: Rect,
        tools_end: f32,
        command: &mut Option<Command>,
    ) {
        let inner = bar.shrink2(vec2(size::RIBBON_GROUP_PAD, 0.0));
        let mut right = inner.right();
        if self.has_unsaved() {
            let at = pos2(right - size::STATUS_DOT / 2.0, bar.center().y);
            ui.painter()
                .circle_filled(at, size::STATUS_DOT / 2.0, colour::WARNING);
            // A click on the dot saves, as Ctrl + S does.
            let spot = Rect::from_center_size(at, vec2(size::ICON_BUTTON, bar.height()));
            if ui
                .interact(spot, egui::Id::new("unsaved dot"), egui::Sense::click())
                .on_hover_text("Not saved: click to save (Ctrl + S)")
                .clicked()
            {
                *command = Some(Command::Save);
            }
            right -= size::STATUS_DOT + size::GAP;
        }
        // The level's name, then the project's, each opening its menu: the
        // project's levels to switch to, and the projects opened lately.
        let level = self.level_name();
        let level_w = widgets::width_of(ui, &level, text::tab());
        let level_spot =
            Rect::from_min_max(pos2(right - level_w, bar.top()), pos2(right, bar.bottom()));
        let level_click = ui
            .interact(
                level_spot,
                egui::Id::new("level name"),
                egui::Sense::click(),
            )
            .on_hover_text("Switch to another of the project's levels");
        let lit = |r: &egui::Response| {
            r.hovered() || egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(r))
        };
        let level_ink = if lit(&level_click) {
            colour::TEXT_EMPHASIS
        } else {
            colour::TEXT_PRIMARY
        };
        widgets::words(
            ui,
            level_spot,
            Align2::RIGHT_CENTER,
            &level,
            text::tab(),
            level_ink,
        );
        right -= level_w;
        self.levels_menu(&level_click);
        if let Some(project) = &self.project {
            let between = " / ";
            let room = Rect::from_min_max(inner.min, pos2(right, inner.bottom()));
            widgets::words(
                ui,
                room,
                Align2::RIGHT_CENTER,
                between,
                text::tab(),
                colour::TEXT_SEPARATOR,
            );
            right -= widgets::width_of(ui, between, text::tab());
            let name = project.file.name.clone();
            let name_w = widgets::width_of(ui, &name, text::tab());
            let spot =
                Rect::from_min_max(pos2(right - name_w, bar.top()), pos2(right, bar.bottom()));
            let click = ui
                .interact(spot, egui::Id::new("project name"), egui::Sense::click())
                .on_hover_text("Open a project opened lately");
            let ink = if lit(&click) {
                colour::TEXT_EMPHASIS
            } else {
                colour::TEXT_LABEL
            };
            widgets::words(ui, spot, Align2::RIGHT_CENTER, &name, text::tab(), ink);
            right -= name_w;
            self.projects_menu(&click);
        }

        // The search, at the right of the room left between the tools and
        // the names, as wide as it may be.
        right -= size::RIBBON_GAP;
        // Open, it widens over the tools to the left, for room to type.
        let left = if self.search.open {
            inner.left()
        } else {
            tools_end + size::RIBBON_GAP
        };
        let width = size::SEARCH_BOX_W.min((right - left).max(0.0));
        let search = Rect::from_min_size(
            pos2(right - width, bar.center().y - size::SEARCH_BOX_H / 2.0),
            vec2(width, size::SEARCH_BOX_H),
        );
        if width >= size::SEARCH_BOX_H * 1.5 {
            if self.search.open {
                let cover = Rect::from_min_max(
                    pos2(search.left() - size::RIBBON_GAP * 2.0, bar.top()),
                    pos2(search.right(), bar.bottom()),
                );
                ui.painter().rect_filled(cover, 0.0, colour::RIBBON);
            }
            self.search_box(ui, search);
        }
    }

    /// The level name's menu: the project's levels, the one open ticked, a
    /// click opening one on its tab.
    fn levels_menu(&mut self, clicked: &egui::Response) {
        let levels = self
            .library
            .as_ref()
            .map(code_cards::level_files)
            .unwrap_or_default();
        let open = self.path.clone();
        let mut chosen = None;
        egui::Popup::menu(clicked).show(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_width(size::FILE_MENU_W);
            widgets::menu_heading(ui, "Levels");
            if levels.is_empty() {
                widgets::sentence(ui, "This project has no levels yet.");
            }
            for (_, path) in &levels {
                let full = self.library.as_ref().map(|l| l.root().join(path));
                let mark = if full.is_some() && full == open {
                    "✓"
                } else {
                    ""
                };
                if widgets::menu_row(ui, path, mark).clicked() {
                    chosen = full;
                    ui.close();
                }
            }
        });
        if let Some(path) = chosen {
            self.leave(Leaving::Level(path));
        }
    }

    /// The project name's menu: the projects the launcher opened lately,
    /// this one ticked, a click opening another (asking first about
    /// changes not saved).
    fn projects_menu(&mut self, clicked: &egui::Response) {
        let here = self.project.as_ref().map(|p| p.root.clone());
        let mut chosen = None;
        egui::Popup::menu(clicked).show(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_width(size::FILE_MENU_W);
            widgets::menu_heading(ui, "Recent projects");
            let recent: Vec<PathBuf> = crate::project::recent_from_launcher()
                .into_iter()
                .filter(|p| p.is_dir())
                .collect();
            if recent.is_empty() {
                widgets::sentence(ui, "No other projects opened lately.");
            }
            for root in recent {
                let name = root.file_name().map_or_else(
                    || root.display().to_string(),
                    |n| n.to_string_lossy().into_owned(),
                );
                let mark = if Some(&root) == here.as_ref() {
                    "✓"
                } else {
                    ""
                };
                if widgets::menu_row(ui, &name, mark)
                    .on_hover_text(root.display().to_string())
                    .clicked()
                {
                    if Some(&root) != here.as_ref() {
                        chosen = Some(root);
                    }
                    ui.close();
                }
            }
        });
        if let Some(root) = chosen {
            self.leave(Leaving::Project(root));
        }
    }

    /// Home's ribbon, in one row: Undo and Redo, Create's buttons, and
    /// the play strip at the right end, over Properties.
    fn ribbon(
        &mut self,
        ui: &mut egui::Ui,
        band: Rect,
        over_properties: egui::Rangef,
        command: &mut Option<Command>,
    ) {
        if band.height() < 1.0 {
            return;
        }
        ui.painter().rect_filled(band, 0.0, colour::RIBBON);
        // The groups stop where the play strip, over Properties, starts.
        let groups = Rect::from_min_max(band.min, pos2(over_properties.min, band.bottom()));
        // One row: Undo and Redo, then Create's buttons.
        let mut row = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(groups.shrink2(vec2(size::RIBBON_GROUP_PAD, 0.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        row.set_clip_rect(groups);
        row.spacing_mut().item_spacing.x = size::RIBBON_GAP;
        // File first, opening its menu, as the one row of tools starts.
        // Lit while its menu is open, which egui names after the File row.
        let menu_open = egui::Popup::is_id_open(row.ctx(), row.next_auto_id().with("popup"));
        let file = ribbon::menu_row(&mut row, "File", menu_open);
        let mut settings = false;
        let mut speed = false;
        file_menu(
            &file,
            &mut settings,
            &mut speed,
            command,
            self.project.is_some(),
        );
        if settings {
            self.show_project_settings();
        }
        if speed {
            self.open_speed_test(row.ctx());
        }
        ribbon::divider(&mut row);
        let bring_back = self.review.can_bring_back(self.history.steps_made());
        // A file's own page in front undoes on that file.
        let page = self.page_steps();
        let undo = row
            .add_enabled_ui(
                page.map_or(
                    bring_back.is_some() || (self.history.next_undo().is_some() && !self.running()),
                    |[back, _]| back,
                ),
                |ui| ribbon::icon_row(ui, Icon::Undo, "Undo"),
            )
            .inner;
        if undo.clicked() {
            *command = Some(Command::Undo);
        }
        let undoes = bring_back.map(|name| format!("bringing back {name}"));
        undo.on_hover_text(hint(
            "Undo",
            undoes.as_deref().or(self.history.next_undo()),
            "Ctrl + Z",
        ));
        let redo = row
            .add_enabled_ui(
                page.map_or(
                    self.history.next_redo().is_some() && !self.running(),
                    |[_, on]| on,
                ),
                |ui| ribbon::icon_row(ui, Icon::Redo, "Redo"),
            )
            .inner;
        if redo.clicked() {
            *command = Some(Command::Redo);
        }
        redo.on_hover_text(hint("Redo", self.history.next_redo(), "Ctrl + Y"));
        ribbon::divider(&mut row);
        if self.effect_in_front() {
            self.effects_ribbon(&mut row);
        } else {
            self.home_ribbon(&mut row, command);
        }
        let tools_end = row.min_rect().right();
        self.ribbon_end(ui, groups, tools_end, command);
        self.play_strip(ui, band, over_properties, command);
    }

    /// Home's part of the ribbon's row: Create's buttons.
    fn home_ribbon(&mut self, row: &mut egui::Ui, command: &mut Option<Command>) {
        ribbon::part_name(row, "Create");
        // Entity: an empty one, or one of the Library's New entity
        // templates, made as its file and placed in the middle of the view.
        let entity = ribbon::row(row, Icon::Empty, "Entity");
        let mut asked = None;
        egui::Popup::menu(&entity).show(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_width(size::FILE_MENU_W);
            if widgets::menu_row(ui, "Empty entity", "").clicked() {
                *command = Some(Command::AddEntity);
                ui.close();
            }
            widgets::menu_line(ui);
            let can = self.library.is_some();
            for template in templates::Template::ALL
                .into_iter()
                .filter(|t| *t != templates::Template::Empty)
            {
                let row = ui.add_enabled_ui(can, |ui| {
                    widgets::menu_row_icon(
                        ui,
                        template.icon(),
                        colour::KIND_ENTITY,
                        template.label(),
                        "",
                    )
                });
                if row.inner.clicked() {
                    asked = Some(template);
                    ui.close();
                }
            }
        });
        if let Some(template) = asked {
            self.ask_entity_to_place(template);
        }
        entity.on_hover_text(
            "Add an entity in the middle of the view: an empty one (a place to group things under, or to mark a spot), or one made from a template, saved as its own file",
        );
        let sprite = ribbon::row(row, Icon::Sprite, "Sprite");
        if sprite.clicked() {
            self.create_sprite(command);
        }
        sprite.on_hover_text(
            "Add a sprite in the middle of the view: one picture, or a shape cut from it, saved as its own sprite file",
        );
        let camera = ribbon::row(row, Icon::Camera, "Camera");
        if camera.clicked() {
            *command = Some(Command::AddCamera);
        }
        camera.on_hover_text(
            "Add a camera in the middle of the view: what the game looks through, once ticked Active",
        );
        let path = ribbon::row(row, Icon::Route, "Path");
        if path.clicked() {
            *command = Some(Command::AddPath);
        }
        path.on_hover_text(
            "Add a path, then click its points in the view: a route for platforms and patrols to follow",
        );
        self.grid_ribbon(row);
    }

    /// The play strip at the ribbon's right end, over Properties.
    fn play_strip(
        &mut self,
        ui: &mut egui::Ui,
        band: Rect,
        over_properties: egui::Rangef,
        command: &mut Option<Command>,
    ) {
        let running = self.running();
        let paused = self.clock.paused;
        // The play strip, over the Properties column: Play (Stop while the
        // game runs), Pause and Step, always in the same places; Pause and
        // Step wait greyed until the game runs.
        // A bar sitting on Properties, its width in three equal cells:
        // Play (Stop while it runs), Pause and Step, greyed until the game
        // runs (Step until it's paused).
        let (icon, word, hint, then) = if running {
            (
                Icon::Stop,
                "Stop",
                "Stop, putting the level back as it was",
                Command::Stop,
            )
        } else {
            (
                Icon::Play,
                "Play",
                "Play the level; Stop puts it back",
                Command::Play,
            )
        };
        let cells = [
            ribbon::Cell {
                icon,
                word: Some(word),
                enabled: true,
                hint,
            },
            ribbon::Cell {
                icon: Icon::Pause,
                word: None,
                enabled: running,
                hint: if running && paused { "Go on" } else { "Pause" },
            },
            ribbon::Cell {
                icon: Icon::Step,
                word: None,
                enabled: running && paused,
                hint: "Step: run one tick",
            },
        ];
        match ribbon::cell_bar(ui, band, over_properties, &cells) {
            Some(0) => *command = Some(then),
            Some(1) => *command = Some(Command::Pause),
            Some(2) => *command = Some(Command::Step),
            _ => {}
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
        if tile_map {
            self.tile_map_properties(ui, places.right);
        } else if self.picture_in_front() {
            self.picture_properties(ui, places.right);
        } else if self.sheet_in_front() {
            self.sheet_properties(ui, places.right);
        } else if self.effect_in_front() {
            self.effects_properties(ui, places.right);
        } else if self.front_conversation && self.conversation_page.is_some() {
            // Drawn by the Conversation page.
        } else if self.front_screen
            && self.screen_page.is_some()
            && !(self.front_settings && self.settings_open && self.project.is_some())
            && !self.front_table.is_some_and(|at| at < self.tables.len())
            && !(self.front_clips && self.clips_page.is_some())
        {
            self.screen_properties(ui, places.right);
        } else if !(self.front_settings && self.settings_open && self.project.is_some())
            && self.front_table.is_some_and(|at| at < self.tables.len())
        {
            self.table_properties(ui, places.right);
        } else {
            self.properties(ui, places.right);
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
        for (tab, icon, name, count) in [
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
            (BottomTab::Console, Icon::Console, "Console", String::new()),
            (BottomTab::Problems, Icon::WarningOutline, "Problems", count),
            (BottomTab::Changes, Icon::Check, "Changes", waiting),
        ] {
            if frame::bottom_tab(&mut strip, icon, name, &count, self.bottom_tab == tab).clicked() {
                // A click on the tab in front folds the panel; any tab
                // opens it again.
                if self.bottom_tab == tab && self.drawer_open {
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
        match self.bottom_tab {
            BottomTab::Console => self.console_panel(ui, under),
            BottomTab::Library if sheet_tab => self.sheet_pieces_panel(ui, under),
            BottomTab::Library if tile_map => self.tile_map_tiles_panel(ui, under),
            BottomTab::Library => match picked_map {
                Some(id) => self.paint_drawer(ui, under, id),
                None => self.library_panel(ui, under),
            },
            BottomTab::Problems => self.problems_panel(ui, under),
            BottomTab::Changes => self.changes_panel(ui, under),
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

    /// The status bar: Ready with its dot and what the last step said; the
    /// game's resolution and Cascade's version at the right.
    fn status_bar(&mut self, ui: &egui::Ui, bar: Rect) {
        let painter = ui.painter();
        painter.rect_filled(bar, 0.0, colour::STATUS);
        painter.hline(
            bar.x_range(),
            bar.top() + 0.5,
            egui::Stroke::new(size::LINE, colour::LINE),
        );
        let inner = bar.shrink2(vec2(size::ROW_PAD, 0.0));
        let after_dot = frame::status_dot(ui, inner.left(), bar.center().y, colour::SUCCESS);
        let font = text::small();
        // At the right, as Solis's: snapping, the level and its kind, and
        // Cascade's version.
        let version = format!("v{}", env!("CARGO_PKG_VERSION"));
        widgets::words_cut(
            ui,
            inner,
            Align2::RIGHT_CENTER,
            &version,
            text::mono(),
            colour::TEXT_LABEL,
        );
        let mut right =
            inner.right() - widgets::width_of(ui, &version, text::mono()) - size::STATUS_GAP;
        // Worded as the tool bar's Snap is.
        let snap = match self.snapping.snap {
            snapping::Snap::Grid => format!("Snap: Grid · {} px", self.snapping.grid),
            other => format!("Snap: {}", other.name()),
        };
        for (n, words) in [format!("{} · 2D", self.level_name()), snap]
            .into_iter()
            .enumerate()
        {
            let room = Rect::from_min_max(inner.min, pos2(right, inner.bottom()));
            let width = widgets::width_of(ui, &words, font.clone());
            let mut ink = colour::TEXT_LABEL;
            // The snapping's words open the same menu as the tool bar's Snap.
            if n == 1 {
                let spot =
                    Rect::from_min_max(pos2(right - width, bar.top()), pos2(right, bar.bottom()));
                let click = ui
                    .interact(spot, egui::Id::new("status snap"), egui::Sense::click())
                    .on_hover_text("Where moved things land");
                if click.hovered() {
                    ink = colour::TEXT_EMPHASIS;
                }
                self.snap_menu(&click);
            }
            widgets::words_cut(ui, room, Align2::RIGHT_CENTER, &words, font.clone(), ink);
            right -= width + size::STATUS_GAP;
        }
        // The left's words stop short of the right's.
        let inner = Rect::from_min_max(inner.min, pos2(right, inner.bottom()));
        let ready = Rect::from_min_max(pos2(after_dot, bar.top()), inner.max);
        widgets::words_cut(
            ui,
            ready,
            Align2::LEFT_CENTER,
            "Ready",
            font.clone(),
            colour::TEXT_LABEL,
        );
        let mut left = after_dot + widgets::width_of(ui, "Ready", font.clone()) + size::STATUS_GAP;
        // Saved or not, as Solis's: quiet when saved, amber when not.
        let (saved, ink) = if self.has_unsaved() {
            ("Not saved", colour::WARNING)
        } else {
            ("Saved", colour::TEXT_LABEL)
        };
        let room = Rect::from_min_max(pos2(left, bar.top()), inner.max);
        widgets::words_cut(ui, room, Align2::LEFT_CENTER, saved, font.clone(), ink);
        let saved_w = widgets::width_of(ui, saved, font.clone());
        if self.has_unsaved() {
            // Not saved: a click saves, as Ctrl + S does.
            let spot = Rect::from_min_size(pos2(left, bar.top()), vec2(saved_w, bar.height()));
            if ui
                .interact(
                    spot,
                    egui::Id::new("status not saved"),
                    egui::Sense::click(),
                )
                .on_hover_text("Save (Ctrl + S)")
                .clicked()
            {
                self.asked_command = Some(Command::Save);
            }
        }
        left += saved_w + size::STATUS_GAP;
        if self.running() {
            let state = if self.clock.paused {
                "Paused"
            } else {
                "Playing"
            };
            let room = Rect::from_min_max(pos2(left, bar.top()), inner.max);
            widgets::words_cut(
                ui,
                room,
                Align2::LEFT_CENTER,
                state,
                font.clone(),
                colour::TEXT_PRIMARY,
            );
            left += widgets::width_of(ui, state, font.clone()) + size::STATUS_GAP;
        }
        let (errors, warnings) = self.problem_counts();
        let counts_start = left;
        for (n, ink) in [(errors, colour::ERROR), (warnings, colour::WARNING)] {
            if n == 0 {
                continue;
            }
            let words_at = frame::status_dot(ui, left, bar.center().y, ink);
            let count = n.to_string();
            let room = Rect::from_min_max(pos2(words_at, bar.top()), inner.max);
            widgets::words_cut(
                ui,
                room,
                Align2::LEFT_CENTER,
                &count,
                font.clone(),
                colour::TEXT_LABEL,
            );
            left = words_at + widgets::width_of(ui, &count, font.clone()) + size::GAP;
        }
        if errors + warnings > 0 {
            // Only the counts open Problems, the bottom panel opening with them.
            let counts =
                Rect::from_min_max(pos2(counts_start, bar.top()), pos2(left, bar.bottom()));
            if ui
                .interact(
                    counts,
                    egui::Id::new("problem counts"),
                    egui::Sense::click(),
                )
                .on_hover_text("Show the problems")
                .clicked()
            {
                self.bottom_tab = BottomTab::Problems;
                self.drawer_open = true;
            }
            left += size::STATUS_GAP - size::GAP;
        }
        if let Some(picked) = self.picked_words() {
            let room = Rect::from_min_max(pos2(left, bar.top()), inner.max);
            let width = widgets::width_of(ui, &picked, font.clone());
            // What's picked: a click brings it into view, as F does.
            let spot = Rect::from_min_size(pos2(left, bar.top()), vec2(width, bar.height()))
                .intersect(room);
            let click = ui
                .interact(spot, egui::Id::new("status picked"), egui::Sense::click())
                .on_hover_text("Bring it into view (F)");
            let ink = if click.hovered() {
                colour::TEXT_EMPHASIS
            } else {
                colour::TEXT_LABEL
            };
            if click.clicked() {
                self.asked_command = Some(Command::Frame);
            }
            widgets::words_cut(ui, room, Align2::LEFT_CENTER, &picked, font.clone(), ink);
            left += width + size::STATUS_GAP;
        }
        if let Some(message) = self.message.clone() {
            let room = Rect::from_min_max(pos2(left, bar.top()), inner.max);
            // The last thing said: a click opens the Console, where it's kept.
            let click = ui
                .interact(room, egui::Id::new("status message"), egui::Sense::click())
                .on_hover_text("Open the Console");
            let ink = if click.hovered() {
                colour::TEXT_EMPHASIS
            } else {
                colour::TEXT_LABEL
            };
            if click.clicked() {
                self.bottom_tab = BottomTab::Console;
                self.drawer_open = true;
            }
            widgets::words_cut(ui, room, Align2::LEFT_CENTER, &message, font.clone(), ink);
        }
    }
}

impl Editor {
    /// What the status bar says is picked: its name for one, a count for
    /// more, nothing for none.
    fn picked_words(&self) -> Option<String> {
        match self.selection.ids() {
            [] => None,
            [one] => self.world.get(*one).map(|e| format!("{} selected", e.name)),
            many => Some(format!("{} selected", many.len())),
        }
    }
}

impl Editor {
    /// The pictures an entity's look can show, as the key its look keeps
    /// and the name people see: none (the placeholder slime shows), then
    /// the Library's.
    fn picture_choices(&self) -> Vec<(String, String)> {
        let mut choices = vec![(NO_PICTURE.to_string(), "No picture".to_string())];
        if let Some(library) = &self.library {
            choices.extend(
                library.pictures().filter_map(|e| {
                    Some((e.id.as_ref()?.as_str().to_string(), e.stem().to_string()))
                }),
            );
        }
        choices
    }

    /// The clips files a look can play, as their ID and the name people
    /// see.
    fn clips_choices(&self) -> Vec<(String, String)> {
        self.library
            .iter()
            .flat_map(|library| library.clips_files())
            .filter_map(|e| Some((e.id.as_ref()?.as_str().to_string(), e.stem().to_string())))
            .collect()
    }

    /// Looks of `ids` that have just been given a clips file start on its
    /// first clip.
    fn first_clips(&mut self, ids: &[EntityId]) {
        self.load_clips();
        for id in ids {
            let file = match self
                .world
                .get(*id)
                .and_then(|e| e.look.as_ref()?.clips.as_ref())
            {
                Some(playing) if playing.clip.is_empty() => playing.file.clone(),
                _ => continue,
            };
            let Some(first) = self
                .clips_of(&file)
                .and_then(|c| c.clips.first())
                .map(|c| c.name.clone())
            else {
                continue;
            };
            if let Some(playing) = self
                .world
                .get_mut(*id)
                .and_then(|e| e.look.as_mut()?.clips.as_mut())
            {
                playing.clip = first;
            }
        }
    }

    /// The pieces the picture with look key `key` is cut into, by name and
    /// place; none for no picture or a picture that isn't cut.
    fn pieces_of(&self, key: &str) -> &[crate::library::Piece] {
        match (&self.library, crate::library::AssetId::parse(key)) {
            (Some(library), Some(id)) => library.pieces_of(&id),
            _ => &[],
        }
    }

    /// Reads the project's clips files that the level's looks play and
    /// that aren't read yet, or changed since. One that can't be read
    /// shows the placeholder; Problems says why.
    fn load_clips(&mut self) {
        // Only the files not read yet are copied out, so a frame with
        // nothing new costs a look at each entity, not a copy of its names.
        let wanted: std::collections::BTreeSet<String> = self
            .world
            .iter()
            .filter_map(|(_, e)| Some(e.look.as_ref()?.clips.as_ref()?.file.as_str()))
            .filter(|key| !self.clips_files.contains_key(*key))
            .map(str::to_string)
            .collect();
        self.read_clips(wanted.iter().map(String::as_str));
    }

    /// Reads the clips files with IDs `keys` that aren't read yet.
    fn read_clips<'a>(&mut self, keys: impl Iterator<Item = &'a str>) {
        let Some(library) = &self.library else {
            return;
        };
        for key in keys {
            if self.clips_files.contains_key(key) {
                continue;
            }
            let Some(entry) = crate::library::AssetId::parse(key).and_then(|id| library.get(&id))
            else {
                continue;
            };
            let read = crate::files::read_text(&library.full_path(entry), game::clips::MAX_BYTES)
                .ok()
                .and_then(|text| game::clips::read(&text).ok());
            self.clips_files
                .insert(key.to_string(), (read, entry.modified));
            self.sights_stamp += 1;
        }
    }

    /// Reads the skeleton files the level's entities use that aren't read
    /// yet, or changed since. One that can't be read isn't drawn; Problems
    /// says why.
    fn load_skeletons(&mut self) {
        let wanted: std::collections::BTreeSet<String> = self
            .world
            .iter()
            .filter_map(|(_, e)| Some(e.skeleton.as_deref()?.file.as_str()))
            .filter(|key| !self.skeleton_files.contains_key(*key))
            .map(str::to_string)
            .collect();
        let Some(library) = &self.library else {
            return;
        };
        for key in wanted {
            if self.skeleton_files.contains_key(&key) {
                continue;
            }
            let Some(entry) = crate::library::AssetId::parse(&key).and_then(|id| library.get(&id))
            else {
                continue;
            };
            let read =
                crate::files::read_text(&library.full_path(entry), game::skeletons::MAX_BYTES)
                    .ok()
                    .and_then(|text| game::skeletons::read(&text).ok());
            self.skeleton_files.insert(key, (read, entry.modified));
            self.sights_stamp += 1;
        }
    }

    /// The skeleton file with ID `key`, read, if an entity uses it.
    fn skeleton_of(&self, key: &str) -> Option<&game::skeletons::Skeleton> {
        self.skeleton_files.get(key)?.0.as_ref()
    }

    /// The effects an entity can play, as their ID and the name people
    /// see.
    fn effect_choices(&self) -> Vec<(String, String)> {
        self.library
            .iter()
            .flat_map(|library| library.entries())
            .filter(|e| e.kind == crate::library::Kind::Effect)
            .filter_map(|e| Some((e.id.as_ref()?.as_str().to_string(), e.stem().to_string())))
            .collect()
    }

    /// The skeleton files an entity can use, as their ID and the name
    /// people see.
    fn skeleton_choices(&self) -> Vec<(String, String)> {
        self.library
            .iter()
            .flat_map(|library| library.entries())
            .filter(|e| e.kind == crate::library::Kind::Skeleton)
            .filter_map(|e| Some((e.id.as_ref()?.as_str().to_string(), e.stem().to_string())))
            .collect()
    }

    /// Every clips file in the project that can be read, by ID: their
    /// names are game code's, and the looks playing them are heard. Each
    /// is read once, then again only when it changes.
    pub(super) fn project_clips(
        &mut self,
    ) -> std::collections::BTreeMap<String, game::clips::Clips> {
        let keys: Vec<String> = self
            .library
            .iter()
            .flat_map(|library| library.clips_files())
            .filter_map(|e| Some(e.id.as_ref()?.as_str().to_string()))
            .collect();
        self.read_clips(keys.iter().map(String::as_str));
        keys.into_iter()
            .filter_map(|key| {
                let clips = self.clips_of(&key)?.clone();
                Some((key, clips))
            })
            .collect()
    }

    /// Reads the project's tile map files again when the Library changed,
    /// for [`Editor::game_tiles`] and [`Editor::game_cell_values`].
    fn read_tile_names(&mut self) {
        let Some(library) = &self.library else {
            self.tile_maps_read = None;
            return;
        };
        let now = (library.root().to_path_buf(), library.revision());
        if self
            .tile_maps_read
            .as_ref()
            .is_some_and(|(at, _)| *at == now)
        {
            return;
        }
        let maps = library
            .entries()
            .iter()
            .filter(|e| e.kind == crate::library::Kind::TileMap)
            .filter_map(|e| tile_files::read_file(library, e.id.as_ref()?.as_str()))
            .collect();
        self.tile_maps_read = Some((now, maps));
    }

    /// The level's tile maps, then the project's tile map files, so game
    /// code knows every level's tiles whichever is open.
    fn game_tile_maps(&self) -> impl Iterator<Item = &game::tiles::TileMap> {
        self.world
            .iter()
            .filter_map(|(_, e)| e.tiles.as_deref())
            .chain(self.tile_maps_read.iter().flat_map(|(_, maps)| maps))
    }

    /// The game's tiles, each name once, sorted: every tile of its tile
    /// maps, and the pieces of the picture of each map without tiles of its
    /// own, so game code can paint any of them, not just those already
    /// painted.
    pub(super) fn game_tiles(&mut self) -> Vec<String> {
        self.read_tile_names();
        let maps: Vec<&game::tiles::TileMap> = self.game_tile_maps().collect();
        let mut names: std::collections::BTreeSet<String> = maps
            .iter()
            .flat_map(|map| {
                // An Asset's other cells are its; game code knows its name.
                map.tiles
                    .iter()
                    .filter(|t| t.asset.as_ref().is_none_or(|a| a.at == [0, 0]))
                    .map(|t| t.name.clone())
            })
            .collect();
        let pictures: std::collections::BTreeSet<&str> = maps
            .iter()
            .filter(|map| map.tiles.is_empty())
            .map(|map| map.picture.as_str())
            .collect();
        names.extend(
            pictures
                .into_iter()
                .flat_map(|picture| self.pieces_of(picture).iter().map(|p| p.name.clone())),
        );
        names.into_iter().collect()
    }

    /// The values the game's tile maps' cells keep, each name once, by
    /// kind.
    pub(super) fn game_cell_values(&self) -> Vec<(String, game::tiles::ValueKind)> {
        let mut found: Vec<(String, game::tiles::ValueKind)> = Vec::new();
        for value in self.game_tile_maps().flat_map(|m| m.values.iter()) {
            if !found.iter().any(|(n, _)| *n == value.name) {
                found.push((value.name.clone(), value.kind));
            }
        }
        found.sort();
        found
    }

    /// The clips file with ID `key`, read, if a look plays it.
    /// The size of the picture entity `id` shows (the part cut out by hand,
    /// its piece, or its clip's frame now), in units at its size 1, if it shows one: what a new
    /// collider or zone is made to fit.
    fn look_units(&self, id: EntityId) -> Option<[f32; 2]> {
        let look = self.world.get(id)?.look.as_ref()?;
        match (&look.clips, look.cut_part()) {
            (None, Some([_, _, w, h])) => {
                let per_unit = self.pixels.per_unit.max(f32::EPSILON);
                (w > 0 && h > 0).then(|| [w as f32 / per_unit, h as f32 / per_unit])
            }
            (None, None) => self.picture_units(&look.picture, look.piece.as_deref()),
            (Some(playing), _) => {
                let (picture, piece) = self
                    .clips_of(&playing.file)?
                    .shown(playing, self.clock.time())?;
                self.picture_units(picture, Some(piece))
            }
        }
    }

    /// The size of the picture `key` (its piece `piece`, if given), in
    /// units: from the picture drawn, or its file's header when it hasn't
    /// been loaded for drawing yet.
    fn picture_units(&self, key: &str, piece: Option<&str>) -> Option<[f32; 2]> {
        let [w, h] = match piece {
            Some(name) => {
                let [_, _, w, h] = self.pieces_of(key).iter().find(|p| p.name == name)?.rect();
                [w, h]
            }
            None => match self.pictures.get(key).and_then(|(p, _)| *p) {
                Some(picture) => self.renderer.as_ref()?.picture_size(picture)?,
                None => {
                    let library = self.library.as_ref()?;
                    let entry =
                        crate::library::AssetId::parse(key).and_then(|id| library.get(&id))?;
                    let (w, h) = image::image_dimensions(library.pixels_path(entry)).ok()?;
                    [w, h]
                }
            },
        };
        let per_unit = self.pixels.per_unit.max(f32::EPSILON);
        (w > 0 && h > 0).then(|| [w as f32 / per_unit, h as f32 / per_unit])
    }

    /// How far entity `id`'s picture reaches either side of its feet, in
    /// its parent's units; none without a picture.
    fn half_width(&self, id: EntityId) -> f32 {
        let scale = self.world.local(id).map_or(1.0, |l| l.scale.abs());
        self.look_units(id).map_or(0.0, |[w, _]| w / 2.0 * scale)
    }

    fn clips_of(&self, key: &str) -> Option<&game::clips::Clips> {
        self.clips_files.get(key)?.0.as_ref()
    }

    /// Uploads the project's pictures that the level's looks show (their
    /// own, or their clips' pictures and looks) and that aren't uploaded
    /// yet, or changed since. One that can't be read is said once in the
    /// status bar.
    fn load_pictures(&mut self, gpu: &egui_wgpu::RenderState) {
        self.load_clips();
        self.load_skeletons();
        let Some(library) = &self.library else {
            return;
        };
        // Each entity's pictures are looked at where they are, and only
        // those not shown yet are copied out: a frame with nothing new costs
        // a look at each entity, not a copy of every picture's name.
        // Many entities show the same picture one after another: a key the
        // same as the last is passed over without looking it up.
        let mut wanted: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut last = String::new();
        let mut want = |key: &str| {
            if key == last {
                return;
            }
            last.clear();
            last.push_str(key);
            if key != NO_PICTURE && !self.pictures.contains_key(key) && !wanted.contains(key) {
                wanted.insert(key.to_string());
            }
        };
        for (_, e) in self.world.iter() {
            if let Some(look) = &e.look {
                want(&look.picture);
                if let Some(clips) = look.clips.as_ref().and_then(|c| self.clips_of(&c.file)) {
                    want(&clips.picture);
                    for each in &clips.looks {
                        want(&each.picture);
                    }
                }
            }
            if let Some(tiles) = &e.tiles {
                want(&tiles.picture);
                for tile in tiles.tiles.iter() {
                    want(&tile.picture);
                }
            }
            if let Some(skeleton) = e
                .skeleton
                .as_ref()
                .and_then(|on| self.skeleton_of(&on.file))
            {
                for bone in skeleton.bones.iter().filter(|b| !b.picture.is_empty()) {
                    want(&bone.picture);
                }
            }
        }
        // The effects' particles drawn as a picture, while they play.
        for key in self.particles.pictures() {
            want(key);
        }
        for key in wanted {
            let Some(entry) = crate::library::AssetId::parse(&key).and_then(|id| library.get(&id))
            else {
                continue;
            };
            let full = library.pixels_path(entry);
            let uploaded = match library_panel::read_picture(&full) {
                Ok(picture) => self.renderer.as_mut().and_then(|r| {
                    r.add_picture(
                        &gpu.device,
                        &gpu.queue,
                        [picture.width(), picture.height()],
                        picture.as_raw(),
                    )
                }),
                Err(why) => {
                    self.message = Some(format!("Couldn't show {}: {why}", entry.name()));
                    None
                }
            };
            let when = library.pixels_modified(entry);
            self.pictures.insert(key, (uploaded, when));
            self.sights_stamp += 1;
        }
    }
}

/// A ribbon button's hint: what it does, what it would undo or redo, and
/// its key.
fn hint(what: &str, next: Option<&str>, key: &str) -> String {
    match next {
        Some(step) => format!("{what}: {step} ({key})"),
        None => format!("Nothing to {} ({key})", what.to_lowercase()),
    }
}

/// How much of the view what's framed may take, each way.
const FRAMED_SHARE: f32 = 0.6;

/// The middle of `points`, and the closest zoom step at which they fit in
/// [`FRAMED_SHARE`] of a picture `resolution` pixels at `per_unit` pixels
/// a unit; none for no points.
pub(super) fn framing(
    points: &[[f32; 2]],
    per_unit: f32,
    resolution: [u32; 2],
) -> Option<([f32; 2], f32)> {
    let first = *points.first()?;
    let (least, most) = points.iter().fold((first, first), |(l, m), p| {
        (
            [l[0].min(p[0]), l[1].min(p[1])],
            [m[0].max(p[0]), m[1].max(p[1])],
        )
    });
    let centre = [(least[0] + most[0]) / 2.0, (least[1] + most[1]) / 2.0];
    let size = [most[0] - least[0], most[1] - least[1]];
    let fits = |zoom: f32| {
        (0..2).all(|n| size[n] * per_unit * zoom <= resolution[n] as f32 * FRAMED_SHARE)
    };
    let zoom = render::ZOOMS
        .iter()
        .rev()
        .copied()
        .find(|zoom| fits(*zoom))
        .unwrap_or(render::ZOOMS[0]);
    Some((centre, zoom))
}

/// What the File menu, the ribbon or a key asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    Open,
    /// Starts a new entity file.
    NewEntity,
    /// Asks a new file's name, then makes it where its kind goes.
    New(new_files::NewFile),
    /// Saves the first picked entity as an entity file, making it a copy.
    SaveAsEntityFile,
    /// Opens the file of the copy the first picked entity is, or is in.
    OpenCopyFile,
    Save,
    SaveAs,
    Undo,
    Redo,
    /// Brings pictures, sounds and fonts into the project.
    Import,
    AddEntity,
    /// Adds a camera in the middle of the view.
    AddCamera,
    AddSprite,
    /// Adds a path in the middle of the view, to draw its points.
    AddPath,
    Play,
    Stop,
    Pause,
    Step,
    Delete,
    Duplicate,
    Frame,
    Deselect,
    Rename,
    /// Fold the bottom panel, or open it again.
    FoldDrawer,
}

/// The list the Delete key works on: the one clicked in last, so a file
/// picked in the Library is deleted and not the entity picked in the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum KeysOn {
    /// The level: its view and the Level list (the picked entities).
    #[default]
    Level,
    /// The Library's picked file or folder.
    Library,
    /// The effects list: the effect in front.
    Effects,
    /// Project settings › Input: the picked action.
    Input,
    /// The pictures list beside a picture's tab: the picture shown.
    Pictures,
    /// The sprite sheets list beside a sheet's page: the sheet open.
    Sheets,
    /// A sprite sheet's picture: the picked box.
    SheetBoard,
    /// The conversations list: the conversation open.
    Conversations,
    /// The speakers list: the picked speaker.
    Speakers,
    /// A conversation's graph: the picked node.
    Nodes,
    /// A tile map's page: the picked tile.
    Tiles,
}

impl Editor {
    /// Gives the Delete key to `on` when a mouse button is pressed in
    /// `area` this frame.
    pub(super) fn claim_keys(&mut self, ui: &egui::Ui, area: Rect, on: KeysOn) {
        if pressed_in(ui, area) {
            self.keys_on = on;
        }
    }

    /// Whether Delete (or Backspace) was pressed, nothing being typed, while
    /// `on` has the key.
    pub(super) fn delete_key_on(&self, ui: &egui::Ui, on: KeysOn) -> bool {
        self.keys_on == on && crate::ui::widgets::delete_pressed(ui)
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

/// Whether a mouse button was pressed in `area` this frame.
pub(super) fn pressed_in(ui: &egui::Ui, area: Rect) -> bool {
    ui.input(|i| {
        i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|at| area.contains(at))
    })
}

/// The editor's keys, taken from this frame's input: the longer keys
/// first, as Ctrl + Z would also take Ctrl + Shift + Z. While a field is
/// being typed in, the level's own keys (Delete, F, Esc) are the field's.
fn keys(input: &mut egui::InputState, typing: bool) -> Option<Command> {
    let plain = |input: &egui::InputState, key| {
        crate::ui::widgets::pressed_alone(input, key) && input.modifiers.is_none()
    };
    if !typing {
        if plain(input, egui::Key::Delete) {
            return Some(Command::Delete);
        }
        if plain(input, egui::Key::F) {
            return Some(Command::Frame);
        }
        if plain(input, egui::Key::Escape) {
            return Some(Command::Deselect);
        }
        if plain(input, egui::Key::F2) {
            return Some(Command::Rename);
        }
        if input.consume_shortcut(&DUPLICATE) {
            return Some(Command::Duplicate);
        }
    }
    if input.consume_shortcut(&FOLD_DRAWER) {
        return Some(Command::FoldDrawer);
    }
    if input.consume_shortcut(&REDO_SHIFT) || input.consume_shortcut(&REDO) {
        Some(Command::Redo)
    } else if input.consume_shortcut(&UNDO) {
        Some(Command::Undo)
    } else if input.consume_shortcut(&SAVE_AS) {
        Some(Command::SaveAs)
    } else if input.consume_shortcut(&SAVE) {
        Some(Command::Save)
    } else if input.consume_shortcut(&OPEN) {
        Some(Command::Open)
    } else {
        None
    }
}

/// `base`, then `base 2`, `base 3`…: the first name no entity in `world`
/// has.
fn free_name(world: &World, base: &str) -> String {
    let taken: std::collections::HashSet<&str> =
        world.iter().map(|(_, e)| e.name.as_str()).collect();
    if !taken.contains(base) {
        return base.to_string();
    }
    (2..)
        .map(|n| format!("{base} {n}"))
        .find(|name| !taken.contains(name.as_str()))
        .unwrap_or_else(|| base.to_string())
}

/// Folds the bottom panel, or opens it again.
const FOLD_DRAWER: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Space);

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

/// The keys for the File menu's rows.
const OPEN: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::O);
const SAVE: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::S);
const SAVE_AS: egui::KeyboardShortcut = egui::KeyboardShortcut::new(
    egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT),
    egui::Key::S,
);

const DUPLICATE: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::D);

const UNDO: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Z);
const REDO: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Y);
const REDO_SHIFT: egui::KeyboardShortcut = egui::KeyboardShortcut::new(
    egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT),
    egui::Key::Z,
);

/// The File menu, opened by its tab: opening and saving the level, the
/// project's settings (with a project open), and quitting.
fn file_menu(
    tab: &egui::Response,
    settings: &mut bool,
    speed: &mut bool,
    command: &mut Option<Command>,
    project: bool,
) {
    egui::Popup::menu(tab).show(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.set_width(size::FILE_MENU_W);
        // A new file of each kind, as the Library's right-click offers.
        for new in new_files::NewFile::ALL {
            if new == new_files::NewFile::Folder {
                continue;
            }
            let kind = new.kind();
            let label = format!("New {}…", new.word());
            let row = widgets::menu_row_icon(
                ui,
                library_panel::kind_icon(kind),
                library_panel::kind_colour(kind),
                &label,
                "",
            );
            if row.clicked() {
                *command = Some(if new == new_files::NewFile::Entity {
                    Command::NewEntity
                } else {
                    Command::New(new)
                });
                ui.close();
            }
        }
        widgets::menu_line(ui);
        for (row, keys, chosen) in [
            ("Open…", "Ctrl + O", Command::Open),
            ("Import…", "", Command::Import),
            ("Save", "Ctrl + S", Command::Save),
            ("Save as…", "Ctrl + Shift + S", Command::SaveAs),
        ] {
            if widgets::menu_row(ui, row, keys).clicked() {
                *command = Some(chosen);
                ui.close();
            }
        }
        widgets::menu_line(ui);
        if project && widgets::menu_row(ui, "Project settings…", "").clicked() {
            *settings = true;
            ui.close();
        }
        if widgets::menu_row(ui, "Speed test…", "").clicked() {
            *speed = true;
            ui.close();
        }
        widgets::menu_line(ui);
        if widgets::menu_row(ui, "Quit Cascade", "").clicked() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    });
}

/// A file's name, for messages.
fn file_name(path: &std::path::Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Reads a PNG and uploads it.
fn load_picture(
    renderer: &mut Renderer,
    gpu: &egui_wgpu::RenderState,
    png: &[u8],
) -> Result<PictureId, String> {
    let picture = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map_err(|e| format!("couldn't read the picture: {e}"))?
        .to_rgba8();
    let size = [picture.width(), picture.height()];
    renderer
        .add_picture(&gpu.device, &gpu.queue, size, picture.as_raw())
        .ok_or_else(|| "the picture couldn't be uploaded".to_string())
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

/// Why `world` can't be saved as an entity file, if it can't: it must have
/// exactly one entity at the top.
pub(super) fn not_one_entity(world: &game::World) -> Option<String> {
    let tops: Vec<&str> = world
        .iter()
        .filter(|(_, e)| e.parent().is_none())
        .map(|(_, e)| e.name.as_str())
        .collect();
    match tops.as_slice() {
        [_] => None,
        [] => Some(
            "An entity file holds one entity, and this has none: Create › Entity makes one"
                .to_string(),
        ),
        [first, rest @ ..] => Some(format!(
            "An entity file holds one entity at the top, and this has {}: drag {} under {first} in the Level list",
            tops.len(),
            rest.join(", ")
        )),
    }
}

/// Puts `id`, just made at the top of an entity file, under the file's one
/// entity, keeping where it is in the world.
pub(super) fn under_the_top(world: &mut game::World, id: game::world::EntityId) {
    let root = world
        .iter()
        .find(|(other, e)| *other != id && e.parent().is_none())
        .map(|(other, _)| other);
    let Some(root) = root else {
        return;
    };
    let at = world.world_transform(id).map(|t| t.position);
    if world.set_parent(id, Some(root)).is_ok()
        && let (Some(at), Some(parent)) = (at, world.world_transform(root))
        && let Some(place) = world.place_mut(id)
    {
        place.position = parent.into_local(at);
    }
}

/// Particles playing `effect` (as the file `torch`), for the scale check.
#[cfg(test)]
pub(crate) fn particles_for_scale(effect: game::effects::Effect) -> particles::Particles {
    let mut particles = particles::Particles::default();
    particles.start(vec![("Torch".to_string(), "torch".to_string(), effect)]);
    particles
}
