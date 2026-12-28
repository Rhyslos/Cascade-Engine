//! The centre's document tabs, all alike: each level, entity, page and
//! table open on its tab, in the order they were dragged into; a click
//! brings one forward, its × closes it, and a right-click offers Close,
//! Close others, Show in Library and, for a level or entity, Save.

use super::Editor;
use super::commands::Command;
use crate::ui::frame;
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size};
use crate::ui::widgets;
use eframe::egui::{self, Rect, Response, Ui};

/// One document tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DocTab {
    /// A level or saved entity, by its place among the tabs.
    Level(usize),
    Clips,
    Screen,
    /// Another screen open behind, by its place among them.
    ScreenBehind(usize),
    Conversation,
    /// Another conversation open behind, by its place among them.
    ConversationBehind(usize),
    /// A flow, by its place among those open.
    Flow(usize),
    Translations,
    Game,
    Skeleton,
    /// The tile map open on its page.
    TileMap,
    /// A picture shown large.
    Picture,
    /// The sprite sheet open on its page.
    Sheet,
    Code,
    /// A table, by its place among those open.
    Table(usize),
    Settings,
    /// The Export page.
    Export,
    /// An effect, by its place among those open.
    Effect(usize),
    /// A sound, by its place among those open.
    Sound(usize),
    /// A moment open on its page.
    Moment(usize),
    /// A material open on its page.
    Material(usize),
    /// A page of states open.
    States(usize),
    /// A model open on its page.
    Model(usize),
}

/// What's in front in the centre. An effect and a table are one of those
/// open: `effects.front` says which effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Front {
    /// The level or saved entity of the tab in front.
    Level,
    Game,
    Clips,
    Screen,
    Translations,
    Conversation,
    Skeleton,
    TileMap,
    Picture,
    Sheet,
    Code,
    Table(usize),
    Settings,
    /// The Export page.
    Export,
    Effect,
    /// A sound: one of those open.
    Sound,
    /// A moment's page.
    Moment,
    /// A material's page.
    Material,
    /// A page of states.
    States,
    /// A model's page.
    Model,
    /// A flow: one of those open, `flow_front` says which.
    Flow,
}

impl Front {
    /// Whether there's a list for the left slot: the level's for a level and its
    /// game, or the page's own.
    pub(super) fn has_a_list(self) -> bool {
        !matches!(
            self,
            Self::Clips
                | Self::Translations
                | Self::Skeleton
                | Self::Code
                | Self::Table(_)
                | Self::Material
        )
    }
}

/// What a tab's menu asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TabAct {
    Close,
    CloseOthers,
    ShowInLibrary,
    Save,
}

impl Editor {
    /// The tabs open, in the order they're shown: as they're first put
    /// down (levels, then the pages, tables and effects), then as dragged.
    pub(super) fn open_doc_tabs(&self) -> Vec<DocTab> {
        let mut tabs: Vec<DocTab> = (0..self.tab_looks().len()).map(DocTab::Level).collect();
        if self.clips_page.is_some() {
            tabs.push(DocTab::Clips);
        }
        if self.screen_page.is_some() {
            tabs.push(DocTab::Screen);
        }
        tabs.extend((0..self.screens_behind.len()).map(DocTab::ScreenBehind));
        if self.conversation_page.is_some() {
            tabs.push(DocTab::Conversation);
        }
        tabs.extend((0..self.conversations_behind.len()).map(DocTab::ConversationBehind));
        tabs.extend((0..self.flows.len()).map(DocTab::Flow));
        if self.translations_page.is_some() {
            tabs.push(DocTab::Translations);
        }
        if self.game_tab && self.running() {
            tabs.push(DocTab::Game);
        }
        if self.tile_map_page.is_some() {
            tabs.push(DocTab::TileMap);
        }
        if self.picture_view.is_some() {
            tabs.push(DocTab::Picture);
        }
        if self.sheet_page.is_some() {
            tabs.push(DocTab::Sheet);
        }
        if self.skeleton_page.is_some() {
            tabs.push(DocTab::Skeleton);
        }
        if self.code_page.is_some() {
            tabs.push(DocTab::Code);
        }
        tabs.extend((0..self.tables.len()).map(DocTab::Table));
        if self.settings_open && self.project.is_some() {
            tabs.push(DocTab::Settings);
        }
        if self.export_page.is_open && self.project.is_some() {
            tabs.push(DocTab::Export);
        }
        tabs.extend((0..self.effects_open()).map(DocTab::Effect));
        tabs.extend((0..self.sounds_open()).map(DocTab::Sound));
        tabs.extend((0..self.moments_open()).map(DocTab::Moment));
        tabs.extend((0..self.material_page.files.count()).map(DocTab::Material));
        tabs.extend((0..self.states_page.files.count()).map(DocTab::States));
        tabs.extend((0..self.model_page.files.count()).map(DocTab::Model));
        // Those dragged into place keep it; new ones go at the end.
        let place = |tab: &DocTab| {
            let key = self.doc_tab_key(*tab);
            self.tab_order
                .iter()
                .position(|k| *k == key)
                .unwrap_or(usize::MAX)
        };
        tabs.sort_by_cached_key(place);
        tabs
    }

    /// What a tab is known by while it moves among the others: its file's
    /// place where it has one.
    pub(super) fn doc_tab_key(&self, tab: DocTab) -> String {
        match tab {
            DocTab::Level(at) => self.tab_path(at).map_or_else(
                || format!("level #{at}"),
                |p| format!("level {}", p.display()),
            ),
            DocTab::Table(at) => format!("table {}", self.tables[at].path),
            // A screen or conversation by its file, in front or behind, so
            // its tab stays put as it comes forward.
            DocTab::Screen
            | DocTab::ScreenBehind(_)
            | DocTab::Conversation
            | DocTab::ConversationBehind(_)
            | DocTab::Flow(_) => {
                format!("page {}", self.doc_tab_file(tab).unwrap_or_default())
            }
            DocTab::Effect(at) => format!("effect {}", self.effect_path(at).unwrap_or_default()),
            DocTab::Sound(_) => format!("sound {}", self.doc_tab_file(tab).unwrap_or_default()),
            DocTab::Moment(_) => format!("moment {}", self.doc_tab_file(tab).unwrap_or_default()),
            DocTab::Material(_) => {
                format!("material {}", self.doc_tab_file(tab).unwrap_or_default())
            }
            DocTab::States(_) => {
                format!("states {}", self.doc_tab_file(tab).unwrap_or_default())
            }
            DocTab::Model(_) => {
                format!("model {}", self.doc_tab_file(tab).unwrap_or_default())
            }
            other => format!("{other:?}"),
        }
    }

    /// A tab's file, as its place in the Library, if it has one there.
    fn doc_tab_file(&self, tab: DocTab) -> Option<String> {
        match tab {
            DocTab::Level(at) => {
                let full = self.tab_path(at)?;
                let root = self.library.as_ref()?.root();
                let inside = full.strip_prefix(root).ok()?;
                Some(inside.to_string_lossy().replace('\\', "/"))
            }
            DocTab::Clips => self.clips_page.as_ref().map(|p| p.path.clone()),
            DocTab::Screen => self.screen_page.as_ref().map(|p| p.file().to_string()),
            DocTab::Conversation => self.conversation_page.as_ref().map(|p| p.path.clone()),
            DocTab::ScreenBehind(at) => self.screens_behind.get(at).map(|p| p.file().to_string()),
            DocTab::ConversationBehind(at) => {
                self.conversations_behind.get(at).map(|p| p.path.clone())
            }
            DocTab::Skeleton => self.skeleton_page.as_ref().map(|p| p.file().to_string()),
            DocTab::TileMap => self.tile_map_page.as_ref().map(|p| p.file().to_string()),
            DocTab::Picture => self.picture_view.as_ref().map(|p| p.file().to_string()),
            DocTab::Sheet => self.sheet_page.as_ref().map(|p| p.file().to_string()),
            DocTab::Code => self.code_page.as_ref().map(|p| p.file.clone()),
            DocTab::Table(at) => self.tables.get(at).map(|t| t.path.clone()),
            DocTab::Effect(at) => self.effect_path(at),
            DocTab::Sound(at) => self.sound_open(at).map(|(path, ..)| path.to_string()),
            DocTab::Moment(at) => self.moment_open(at).map(|(path, ..)| path.to_string()),
            DocTab::Material(at) => self
                .material_page
                .files
                .tab(at)
                .map(|(path, ..)| path.to_string()),
            DocTab::States(at) => self
                .states_page
                .files
                .tab(at)
                .map(|(path, ..)| path.to_string()),
            DocTab::Model(at) => self
                .model_page
                .files
                .tab(at)
                .map(|(path, ..)| path.to_string()),
            DocTab::Flow(at) => self.flows.get(at).map(|f| f.path.clone()),
            DocTab::Translations | DocTab::Game | DocTab::Settings | DocTab::Export => None,
        }
    }

    /// A tab's icon, name and whether it's in front; `looks` are the level
    /// tabs' (worked out once a frame, not once a tab).
    pub(super) fn doc_tab_look(
        &self,
        tab: DocTab,
        looks: &[super::documents::TabLook],
    ) -> (Icon, String, bool) {
        let level_front = self.front() == Front::Level;
        match tab {
            DocTab::Level(at) => {
                let Some(look) = looks.get(at) else {
                    return (Icon::LevelFile, String::new(), false);
                };
                let mut name = look.name.clone();
                if look.unsaved {
                    name.push_str(" •");
                }
                let icon = if look.entity_file {
                    Icon::EntityFile
                } else {
                    Icon::LevelFile
                };
                (icon, name, look.front && level_front)
            }
            DocTab::Clips => (
                Icon::Clips,
                self.clips_page
                    .as_ref()
                    .map(|p| p.name().to_string())
                    .unwrap_or_default(),
                self.front() == Front::Clips,
            ),
            DocTab::Screen => (
                Icon::Rectangle,
                self.screen_page
                    .as_ref()
                    .map(|p| p.name().to_string())
                    .unwrap_or_default(),
                self.front() == Front::Screen,
            ),
            DocTab::ScreenBehind(at) => (
                Icon::Rectangle,
                self.screens_behind
                    .get(at)
                    .map(|p| p.name().to_string())
                    .unwrap_or_default(),
                false,
            ),
            DocTab::ConversationBehind(at) => (
                Icon::Talk,
                self.conversations_behind
                    .get(at)
                    .map(|p| p.name.clone())
                    .unwrap_or_default(),
                false,
            ),
            DocTab::Conversation => (
                Icon::Talk,
                self.conversation_page
                    .as_ref()
                    .map(|p| p.name().to_string())
                    .unwrap_or_default(),
                self.front() == Front::Conversation,
            ),
            DocTab::Translations => (
                Icon::Table,
                "Translations".to_string(),
                self.front() == Front::Translations,
            ),
            DocTab::Game => (Icon::Play, "Game".to_string(), self.front() == Front::Game),
            DocTab::TileMap => (
                Icon::TileMap,
                self.tile_map_page
                    .as_ref()
                    .map(|p| p.name.clone())
                    .unwrap_or_default(),
                self.tile_map_in_front(),
            ),
            DocTab::Picture => (
                Icon::Sprite,
                self.picture_view_name(),
                self.picture_in_front(),
            ),
            DocTab::Sheet => (
                Icon::TileMap,
                self.sheet_page
                    .as_ref()
                    .map(|p| p.name.clone())
                    .unwrap_or_default(),
                self.sheet_in_front(),
            ),
            DocTab::Skeleton => (
                Icon::Bones,
                self.skeleton_page
                    .as_ref()
                    .map(|p| p.name().to_string())
                    .unwrap_or_default(),
                self.front() == Front::Skeleton,
            ),
            DocTab::Code => (
                Icon::CodeFile,
                self.code_page
                    .as_ref()
                    .map(|p| p.name())
                    .unwrap_or_default(),
                self.front() == Front::Code,
            ),
            DocTab::Table(at) => (
                Icon::Table,
                self.tables[at].name().to_string(),
                self.front_table() == Some(at),
            ),
            DocTab::Settings => (
                Icon::Gear,
                "Project settings".to_string(),
                self.front() == Front::Settings,
            ),
            DocTab::Export => (
                Icon::Export,
                "Export".to_string(),
                self.front() == Front::Export,
            ),
            DocTab::Flow(at) => (
                Icon::Flow,
                self.flows.get(at).map(|f| f.title()).unwrap_or_default(),
                self.front() == Front::Flow && self.flow_front == at,
            ),
            DocTab::Sound(at) => (
                Icon::Sound,
                self.sound_open(at)
                    .map(|(_, name, _)| name.to_string())
                    .unwrap_or_default(),
                self.front() == Front::Sound && self.sound_front() == Some(at),
            ),
            DocTab::Moment(at) => (
                Icon::Moment,
                self.moment_open(at)
                    .map(|(_, name, _)| name.to_string())
                    .unwrap_or_default(),
                self.front() == Front::Moment && self.moment_front() == Some(at),
            ),
            DocTab::Material(at) => (
                Icon::Ball,
                self.material_page
                    .files
                    .tab(at)
                    .map(|(_, name, _)| name.to_string())
                    .unwrap_or_default(),
                self.front() == Front::Material && self.material_page.files.front_at() == Some(at),
            ),
            DocTab::States(at) => (
                Icon::State,
                self.states_page
                    .files
                    .tab(at)
                    .map(|(_, name, _)| name.to_string())
                    .unwrap_or_default(),
                self.front() == Front::States && self.states_page.files.front_at() == Some(at),
            ),
            DocTab::Model(at) => (
                Icon::Cube,
                self.model_page
                    .files
                    .tab(at)
                    .map(|(_, name, _)| name.to_string())
                    .unwrap_or_default(),
                self.front() == Front::Model && self.model_page.files.front_at() == Some(at),
            ),
            DocTab::Effect(at) => (
                Icon::Sparkle,
                self.effect_name(at).unwrap_or_default(),
                self.front() == Front::Effect && self.effect_front() == Some(at),
            ),
        }
    }

    /// What's in front: what was last brought forward, or the level once
    /// that's closed.
    pub(super) fn front(&self) -> Front {
        let open = match self.in_front {
            Front::Level => true,
            Front::Game => self.game_tab && self.running(),
            Front::Clips => self.clips_page.is_some(),
            Front::Screen => self.screen_page.is_some(),
            Front::Translations => self.translations_page.is_some(),
            Front::Conversation => self.conversation_page.is_some(),
            Front::Skeleton => self.skeleton_page.is_some(),
            Front::TileMap => self.tile_map_page.is_some(),
            Front::Picture => self.picture_view.is_some(),
            Front::Sheet => self.sheet_page.is_some(),
            Front::Code => self.code_page.is_some(),
            Front::Table(at) => at < self.tables.len(),
            Front::Flow => self.flow_front < self.flows.len(),
            Front::Settings => self.settings_open && self.project.is_some(),
            Front::Export => self.export_page.is_open && self.project.is_some(),
            Front::Sound => self.sound_front().is_some(),
            Front::Moment => self.moment_front().is_some(),
            Front::Material => self.material_page.files.front_at().is_some(),
            Front::States => self.states_page.files.front_at().is_some(),
            Front::Model => self.model_page.files.front_at().is_some(),
            Front::Effect => self
                .effect_front()
                .is_some_and(|at| at < self.effects_open()),
        };
        if open { self.in_front } else { Front::Level }
    }

    /// The table in front, by its place among those open.
    pub(super) fn front_table(&self) -> Option<usize> {
        match self.front() {
            Front::Table(at) => Some(at),
            _ => None,
        }
    }

    /// Brings the level forward if `page` was in front, as `page` closes.
    pub(super) fn put_behind(&mut self, page: Front) {
        if self.in_front == page {
            self.in_front = Front::Level;
        }
    }

    /// Brings a tab forward, as a click on it does.
    pub(super) fn doc_tab_forward(&mut self, tab: DocTab) {
        match tab {
            DocTab::Level(at) => {
                self.switch_to(at);
                self.in_front = Front::Level;
            }
            DocTab::Clips => {
                self.in_front = Front::Clips;
            }
            DocTab::Screen => {
                self.in_front = Front::Screen;
            }
            DocTab::Conversation => self.bring_conversation_forward(),
            DocTab::TileMap => self.bring_tile_map_forward(),
            DocTab::Picture => self.bring_picture_forward(),
            DocTab::Sheet => self.bring_sheet_forward(),
            DocTab::ScreenBehind(at) => {
                if let Some(path) = self.screens_behind.get(at).map(|p| p.file().to_string()) {
                    self.open_screen(&path);
                }
            }
            DocTab::ConversationBehind(at) => {
                if let Some(path) = self.conversations_behind.get(at).map(|p| p.path.clone()) {
                    self.open_conversation(&path);
                }
            }
            DocTab::Translations => {
                self.in_front = Front::Translations;
            }
            DocTab::Game => self.show_game(),
            DocTab::Skeleton => {
                self.in_front = Front::Skeleton;
            }
            DocTab::Code => self.bring_code_forward(),
            DocTab::Table(at) => {
                self.in_front = Front::Table(at);
            }
            DocTab::Settings => self.show_project_settings(),
            DocTab::Export => self.show_exports(),
            DocTab::Effect(at) => self.bring_effect_forward(at),
            DocTab::Sound(at) => self.bring_sound_forward(at),
            DocTab::Moment(at) => self.bring_moment_forward(at),
            DocTab::Material(at) => self.bring_material_forward(at),
            DocTab::States(at) => self.bring_states_forward(at),
            DocTab::Model(at) => self.bring_model_forward(at),
            DocTab::Flow(at) => self.bring_flow_forward(at),
        }
    }

    /// Closes a tab at once, as its × does once its changes are dealt
    /// with: a page's changes not saved are lost (`close_page_asking`
    /// asks first).
    pub(super) fn doc_tab_close(&mut self, tab: DocTab) {
        match tab {
            DocTab::Level(at) => self.close_tab(at),
            DocTab::Clips => {
                self.clips_page = None;
                self.put_behind(Front::Clips);
            }
            DocTab::Screen => {
                self.screen_page = None;
                self.put_behind(Front::Screen);
            }
            DocTab::ScreenBehind(at) => {
                if at < self.screens_behind.len() {
                    self.screens_behind.remove(at);
                }
            }
            DocTab::Conversation => {
                self.conversation_page = None;
                self.put_behind(Front::Conversation);
            }
            DocTab::ConversationBehind(at) => {
                if at < self.conversations_behind.len() {
                    self.conversations_behind.remove(at);
                }
            }
            DocTab::Flow(at) => self.close_flow(at),
            DocTab::Translations => {
                self.translations_page = None;
                self.put_behind(Front::Translations);
            }
            DocTab::Game => self.stop(),
            DocTab::TileMap => {
                self.tile_map_page = None;
                self.put_behind(Front::TileMap);
            }
            DocTab::Picture => {
                self.picture_view = None;
                self.put_behind(Front::Picture);
            }
            DocTab::Sheet => {
                self.sheet_page = None;
                self.put_behind(Front::Sheet);
            }
            DocTab::Skeleton => {
                self.skeleton_page = None;
                self.put_behind(Front::Skeleton);
            }
            DocTab::Code => {
                self.code_page = None;
                self.put_behind(Front::Code);
            }
            DocTab::Table(at) => self.close_table(at),
            DocTab::Settings => {
                self.settings_open = false;
                self.put_behind(Front::Settings);
            }
            DocTab::Export => {
                self.export_page.is_open = false;
                self.put_behind(Front::Export);
            }
            DocTab::Moment(at) => {
                if let Some(path) = self.moment_open(at).map(|(path, ..)| path.to_string()) {
                    self.close_moment_at(&path);
                }
            }
            DocTab::Material(at) => {
                if let Some(path) = self
                    .material_page
                    .files
                    .tab(at)
                    .map(|(path, ..)| path.to_string())
                {
                    self.close_material_at(&path);
                }
            }
            DocTab::States(at) => {
                if let Some(path) = self
                    .states_page
                    .files
                    .tab(at)
                    .map(|(path, ..)| path.to_string())
                {
                    self.close_states_at(&path);
                }
            }
            DocTab::Model(at) => {
                if let Some(path) = self
                    .model_page
                    .files
                    .tab(at)
                    .map(|(path, ..)| path.to_string())
                {
                    self.close_model_at(&path);
                }
            }
            DocTab::Sound(at) => {
                if let Some(path) = self.sound_open(at).map(|(path, ..)| path.to_string()) {
                    self.close_sound_at(&path);
                }
            }
            DocTab::Effect(at) => {
                if let Some(path) = self.effect_path(at) {
                    self.close_effect_at(&path);
                }
            }
        }
    }

    /// Closes every tab but `keep`: the game keeps playing, and a level or
    /// entity with changes not saved stays open (said so).
    fn close_other_tabs(&mut self, keep: DocTab) {
        let keep_key = self.doc_tab_key(keep);
        let looks = self.tab_looks();
        let mut kept_unsaved = 0;
        // From the end, so the places of those still to close hold.
        for tab in self.open_doc_tabs().into_iter().rev() {
            if self.doc_tab_key(tab) == keep_key || tab == DocTab::Game {
                continue;
            }
            let level_unsaved = matches!(tab, DocTab::Level(at)
                if looks.get(at).is_some_and(|l| l.unsaved));
            if level_unsaved || self.page_unsaved(tab) {
                kept_unsaved += 1;
                continue;
            }
            self.doc_tab_close(tab);
        }
        // The kept tab, wherever it is now, in front.
        if let Some(tab) = self
            .open_doc_tabs()
            .into_iter()
            .find(|t| self.doc_tab_key(*t) == keep_key)
        {
            self.doc_tab_forward(tab);
        }
        if kept_unsaved > 0 {
            self.message = Some(format!(
                "Kept {kept_unsaved} open with changes not saved: save or close them"
            ));
        }
    }

    /// Moves the tab known by `key` to before the tab at `place` among
    /// `shown` (or to the end).
    fn move_doc_tab(&mut self, shown: &[DocTab], key: &str, place: usize) {
        let mut order: Vec<String> = shown.iter().map(|t| self.doc_tab_key(*t)).collect();
        let Some(from) = order.iter().position(|k| k == key) else {
            return;
        };
        let moved = order.remove(from);
        let to = if place > from { place - 1 } else { place };
        order.insert(to.min(order.len()), moved);
        self.tab_order = order;
    }

    /// The button listing every tab open, the one in front ticked, so a
    /// tab run off the strip is still a click away: picking one brings it
    /// forward.
    pub(super) fn all_tabs_menu(&mut self, ui: &mut Ui) {
        let button = crate::ui::fields::icon_button(ui, Icon::ChevronDown, "Every tab open");
        let mut picked = None;
        let looks = self.tab_looks();
        let shown = self.open_doc_tabs();
        egui::Popup::menu(&button).show(|ui| {
            ui.set_width(size::FILE_MENU_W);
            for (place, tab) in shown.iter().enumerate() {
                let (icon, name, front) = self.doc_tab_look(*tab, &looks);
                let after = if front { "✓" } else { "" };
                let row = widgets::menu_row_icon(ui, icon, colour::TEXT_LABEL, &name, after);
                #[cfg(test)]
                crate::ui::test_window::note(&row, &format!("Tab {}", place + 1));
                #[cfg(not(test))]
                let _ = place;
                if row.clicked() {
                    picked = Some(*tab);
                    ui.close();
                }
            }
        });
        if let Some(tab) = picked {
            self.doc_tab_forward(tab);
        }
    }

    /// Draws the document tabs along the strip.
    pub(super) fn doc_tabs(&mut self, tabs: &mut Ui) {
        let shown = self.open_doc_tabs();
        let mut rects: Vec<Rect> = Vec::with_capacity(shown.len());
        let mut clicked = None;
        let mut closed = None;
        let mut asked: Option<(DocTab, TabAct)> = None;
        let mut dropped = None;
        let held_id = egui::Id::new("dragged doc tab");
        let held: Option<String> = tabs.data(|d| d.get_temp(held_id));
        let looks = self.tab_looks();
        for tab in &shown {
            let (icon, mut name, front) = self.doc_tab_look(*tab, &looks);
            if self.page_unsaved(*tab) {
                name.push_str(" •");
            }
            let (response, close): (Response, bool) =
                frame::closable_doc_tab(tabs, icon, &name, front);
            rects.push(response.rect);
            if close {
                closed = Some(*tab);
            } else if response.clicked() {
                clicked = Some(*tab);
            }
            if response.drag_started_by(egui::PointerButton::Primary) {
                let key = self.doc_tab_key(*tab);
                tabs.data_mut(|d| d.insert_temp(held_id, key));
            }
            if response.drag_stopped() {
                dropped = response.interact_pointer_pos().map(|p| p.x);
            }
            let file = self.doc_tab_file(*tab);
            let level = matches!(tab, DocTab::Level(_));
            response.context_menu(|ui| {
                ui.set_width(size::FILE_MENU_W);
                if widgets::menu_row(ui, "Close", "").clicked() {
                    asked = Some((*tab, TabAct::Close));
                }
                if widgets::menu_row(ui, "Close others", "").clicked() {
                    asked = Some((*tab, TabAct::CloseOthers));
                }
                if file.is_some() && widgets::menu_row(ui, "Show in Library", "").clicked() {
                    asked = Some((*tab, TabAct::ShowInLibrary));
                }
                if level || file.is_some() {
                    widgets::menu_line(ui);
                    if widgets::menu_row(ui, "Save", "Ctrl + S").clicked() {
                        asked = Some((*tab, TabAct::Save));
                    }
                }
                if asked.is_some() {
                    ui.close();
                }
            });
        }
        let place_at = |x: f32| {
            rects
                .iter()
                .position(|r| x < r.center().x)
                .unwrap_or(rects.len())
        };
        // While one is dragged, a line where it would land.
        if let Some(x) = held
            .as_ref()
            .and(tabs.input(|i| i.pointer.latest_pos()))
            .map(|p| p.x)
        {
            let place = place_at(x);
            let line_x = rects
                .get(place)
                .map_or_else(|| rects.last().map_or(x, |r| r.right()), |r| r.left());
            let strip = tabs.max_rect();
            tabs.painter().vline(
                line_x,
                strip.y_range(),
                egui::Stroke::new(2.0, colour::ACCENT),
            );
        }
        if let (Some(key), Some(x)) = (held, dropped) {
            tabs.data_mut(|d| d.remove::<String>(held_id));
            self.move_doc_tab(&shown, &key, place_at(x));
        }
        if let Some(tab) = clicked {
            self.doc_tab_forward(tab);
        }
        match asked {
            Some((tab, TabAct::Close)) => closed = Some(tab),
            Some((tab, TabAct::CloseOthers)) => self.close_other_tabs(tab),
            Some((tab, TabAct::ShowInLibrary)) => {
                if let Some(file) = self.doc_tab_file(tab) {
                    self.show_in_library(&file);
                }
            }
            Some((tab, TabAct::Save)) => {
                self.doc_tab_forward(tab);
                self.asked_command = Some(Command::Save);
            }
            None => {}
        }
        if let Some(tab) = closed {
            self.close_page_asking(tab);
        }
    }
}

#[cfg(test)]
#[path = "doc_tabs_tests.rs"]
mod tests;
