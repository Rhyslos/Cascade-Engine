//! The launcher: the small window Cascade opens on, laid out as the earlier
//! engine's launcher (the design's File page). A column down the left with
//! the logo and the pages, and the page in front beside it. Opening,
//! making or picking a project starts the editor as a copy of this program
//! of its own, and the launcher closes: it shows again only when Cascade is
//! started again.

use crate::branding;
use crate::editor_window::{self, Opening};
use crate::ui::icons::Icon;
use crate::ui::theme::{self, colour, size, text};
use crate::ui::widgets;
use crate::updates::{State, Updates};
use eframe::egui::{self, Align, Layout, Ui, pos2, vec2};

#[path = "launcher_projects.rs"]
mod projects;
#[path = "launcher_samples.rs"]
mod samples;

/// The settings key the skipped build is kept under.
const SKIPPED_BUILD_KEY: &str = "skipped_build";
/// Set once the launcher has had its own small window: until then, the
/// window kept is the editor's, from when they shared one.
const OWN_WINDOW_KEY: &str = "launcher_window";

/// The launcher's pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Projects,
    Samples,
    Updates,
}

/// The launcher window.
pub(crate) struct Launcher {
    updates: Updates,
    page: Page,
    /// The logo, for the column's top. Kept here:
    /// the picture is freed when this goes.
    logo: Option<egui::TextureHandle>,
    /// Why the project or the editor couldn't open, if it couldn't.
    problem: Option<String>,
    /// The Projects page: recent projects and making new ones.
    projects: projects::ProjectsPage,
    /// Whether the window has been given its own size yet.
    own_window: bool,
}

impl Launcher {
    /// Opens the launcher, starting a quiet check for updates.
    pub(crate) fn new(
        cc: &eframe::CreationContext<'_>,
        pending: crate::updates::PendingSlot,
    ) -> Self {
        theme::apply(&cc.egui_ctx);
        let skipped = cc
            .storage
            .and_then(|s| eframe::get_value::<Option<u64>>(s, SKIPPED_BUILD_KEY))
            .flatten();
        let recent = cc
            .storage
            .and_then(|s| eframe::get_value::<crate::project::Recent>(s, projects::RECENT_KEY))
            .unwrap_or_default();
        let folder = cc
            .storage
            .and_then(|s| eframe::get_value::<std::path::PathBuf>(s, projects::FOLDER_KEY));
        let own_window = cc
            .storage
            .and_then(|s| eframe::get_value::<bool>(s, OWN_WINDOW_KEY))
            .unwrap_or(false);
        let mut updates = Updates::new(crate::updates::this_copy(), skipped, pending);
        updates.check(&cc.egui_ctx, false);
        Self {
            updates,
            page: Page::Projects,
            logo: load_logo(&cc.egui_ctx),
            problem: None,
            projects: projects::ProjectsPage::new(recent, folder),
            own_window,
        }
    }
}

/// The logo as a picture the window can draw.
fn load_logo(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let icon = eframe::icon_data::from_png_bytes(branding::LOGO_PNG).ok()?;
    let size = [icon.width as usize, icon.height as usize];
    let picture = egui::ColorImage::from_rgba_unmultiplied(size, &icon.rgba);
    Some(ctx.load_texture("logo", picture, egui::TextureOptions::LINEAR))
}

impl eframe::App for Launcher {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.updates.frame();
        // A few frames in: the window must be showing to be resized.
        if !self.own_window && ui.ctx().cumulative_frame_nr() > 2 {
            self.take_own_window(ui.ctx(), frame);
        }
        if let Some(skipped) = self.updates.take_unsaved_skip()
            && let Some(storage) = frame.storage_mut()
        {
            eframe::set_value(storage, SKIPPED_BUILD_KEY, &skipped);
            storage.flush();
        }
        self.keep_projects(frame);
        self.side(ui);
        let [pad_y, pad_x] = size::PAGE_PAD;
        let mut opening = None;
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(colour::APP)
                    .inner_margin(egui::Margin::symmetric(pad_x as i8, pad_y as i8)),
            )
            .show(ui, |ui| match self.page {
                Page::Projects => opening = self.projects_page(ui),
                Page::Samples => opening = self.samples_page(ui),
                Page::Updates => self.updates_page(ui),
            });
        if let Some(opening) = opening {
            self.open(opening, ui.ctx(), frame);
        }
    }
}

impl Launcher {
    /// Gives the window its own small size, in the middle of the screen,
    /// the first time: before, it kept the editor's.
    fn take_own_window(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let [w, h] = size::launcher::WINDOW;
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(w, h)));
        if let Some(screen) = ctx.input(|i| i.viewport().monitor_size) {
            let corner = ((screen - vec2(w, h)) / 2.0).max(egui::Vec2::ZERO);
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(corner.to_pos2()));
        }
        self.own_window = true;
        if let Some(storage) = frame.storage_mut() {
            eframe::set_value(storage, OWN_WINDOW_KEY, &true);
            storage.flush();
        }
    }

    /// Keeps the recent projects and the folder for new ones when they
    /// change.
    fn keep_projects(&mut self, frame: &mut eframe::Frame) {
        if self.projects.changed
            && let Some(storage) = frame.storage_mut()
        {
            eframe::set_value(storage, projects::RECENT_KEY, &self.projects.recent);
            eframe::set_value(storage, projects::FOLDER_KEY, &self.projects.folder);
            storage.flush();
            self.projects.changed = false;
        }
    }

    /// The column down the left: the logo and name, and the pages.
    fn side(&mut self, ui: &mut Ui) {
        let [pad_y, pad_x] = size::launcher::SIDE_PAD;
        egui::Panel::left("launcher side")
            .exact_size(size::launcher::SIDE_W)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(colour::RIBBON)
                    .inner_margin(egui::Margin::symmetric(pad_x as i8, pad_y as i8)),
            )
            .show(ui, |ui| {
                let whole = ui.max_rect().expand2(vec2(pad_x, pad_y));
                ui.painter().vline(
                    whole.right() - size::LINE / 2.0,
                    whole.y_range(),
                    egui::Stroke::new(size::LINE, colour::LINE),
                );
                self.brand(ui);
                ui.add_space(size::launcher::BRAND_GAP);
                ui.spacing_mut().item_spacing = vec2(0.0, size::MENU_GAP);
                let pages = [
                    (Icon::FourSquares, "Projects", Page::Projects),
                    (Icon::Play, "Samples", Page::Samples),
                    (Icon::Import, "Updates", Page::Updates),
                ];
                for (icon, label, page) in pages {
                    if widgets::menu_item(ui, icon, label, self.page == page).clicked() {
                        self.page = page;
                        self.problem = None;
                    }
                }
                if widgets::menu_item(ui, Icon::Book, "Documentation", false).clicked()
                    || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F1))
                {
                    self.problem = crate::guide::open().err();
                }
            });
    }

    /// The logo, the program's name, and which build this is.
    fn brand(&self, ui: &mut Ui) {
        let side = size::launcher::LOGO;
        let (row, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), side), egui::Sense::hover());
        let corner = pos2(row.left() + size::GAP, row.top());
        widgets::logo_tile(
            ui,
            corner,
            side,
            self.logo.as_ref().map(egui::TextureHandle::id),
        );
        let left = corner.x + side + size::launcher::LOGO_GAP;
        let name =
            egui::Rect::from_min_max(pos2(left, row.top()), pos2(row.right(), row.center().y));
        widgets::words(
            ui,
            name,
            egui::Align2::LEFT_BOTTOM,
            branding::NAME,
            text::card_name(),
            colour::TEXT_EMPHASIS,
        );
        let build = match self.updates.copy.build {
            Some(build) => format!("build {build}"),
            None => "built from the code".to_string(),
        };
        let below = egui::Rect::from_min_max(pos2(left, row.center().y), row.max);
        widgets::words(
            ui,
            below,
            egui::Align2::LEFT_TOP,
            &build,
            text::small(),
            colour::TEXT_META,
        );
    }

    /// Starts the editor on `opening` as a copy of its own and closes the
    /// launcher. A project is checked first: one that can't be opened is
    /// said on the page, and one that can is remembered first among the
    /// recent ones. A downloaded build goes along, to install once the
    /// editor closes.
    fn open(&mut self, opening: Opening, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let opening = match opening {
            Opening::Project(path) => match crate::project::open(&path) {
                Ok(project) => {
                    self.projects.recent.opened(&project.root);
                    self.projects.changed = true;
                    self.keep_projects(frame);
                    Opening::Project(project.root)
                }
                Err(why) => {
                    self.problem = Some(format!("That project can't be opened: {why}."));
                    return;
                }
            },
            other => other,
        };
        let update = self.updates.hand_on();
        match editor_window::start(&opening, update.as_ref()) {
            Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Err(why) => {
                if let Some(installer) = update {
                    self.updates.put_back(installer);
                }
                self.problem = Some(format!("The editor couldn't start: {why}."));
            }
        }
    }

    /// Updates: a newer build's offer, this copy and the newest build.
    fn updates_page(&mut self, ui: &mut Ui) {
        let busy = matches!(self.updates.state, State::Checking | State::Downloading(_));
        let mut check = false;
        widgets::page_head(
            ui,
            "Updates",
            &format!(
                "New builds of {} come from GitHub. Your projects are kept through every update.",
                branding::NAME
            ),
            |ui| {
                check = ui
                    .add_enabled_ui(!busy, |ui| widgets::plain(ui, "Check now"))
                    .inner
                    .clicked();
            },
        );
        if check {
            let ctx = ui.ctx().clone();
            self.updates.check(&ctx, true);
        }
        ui.add_space(size::PAGE_BLOCK_GAP);
        ui.set_max_width(640.0);
        self.offer(ui);
        widgets::card(ui, |ui| self.rows(ui));
    }

    /// The card offering a newer build, when there is one.
    fn offer(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let may_update = self.updates.copy.may_update().is_ok();
        let (title, sentence) = match &self.updates.state {
            State::Available(r) if may_update => (
                format!("Build {} is out", r.build),
                "Download it now. It installs when you close Cascade, or straight away with Restart to update.",
            ),
            State::Available(r) => (
                format!("Build {} is out", r.build),
                "This copy wasn't installed with the installer, so it can't update itself. Get the new build from the releases page.",
            ),
            State::Downloading(b) => (format!("Build {b}"), "Downloading…"),
            State::Ready { build, .. } => (
                format!("Build {build} is ready"),
                "Downloaded and checked. It installs when you close Cascade, or now with Restart to update.",
            ),
            _ => return,
        };
        widgets::card(ui, |ui| {
            widgets::label(ui, &title, text::card_name(), colour::TEXT_EMPHASIS);
            ui.add_space(4.0);
            widgets::sentence(ui, sentence);
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0 * size::GAP;
                match &self.updates.state {
                    State::Available(_) if may_update => {
                        if widgets::primary(ui, "Update now").clicked() {
                            self.updates.update_now(&ctx);
                        }
                        if widgets::plain(ui, "Skip this version").clicked() {
                            self.updates.skip();
                        }
                    }
                    State::Available(_) => {
                        if widgets::plain(ui, "Open the releases page").clicked() {
                            ctx.open_url(egui::OpenUrl::new_tab(crate::updates::releases_page()));
                        }
                    }
                    State::Ready { .. } if widgets::primary(ui, "Restart to update").clicked() => {
                        self.updates.restart_to_update(&ctx);
                    }
                    _ => {}
                }
            });
        });
        ui.add_space(size::PAGE_BLOCK_GAP / 2.0);
    }

    /// This copy and the newest build.
    fn rows(&mut self, ui: &mut Ui) {
        let this = match self.updates.copy.build {
            Some(build) => format!("Build {build}"),
            None => "Built from the code".to_string(),
        };
        let (newest, ink) = match &self.updates.state {
            State::NotChecked => ("Not checked yet.".to_string(), colour::TEXT_META),
            State::Checking => ("Checking…".to_string(), colour::TEXT_META),
            State::UpToDate(b) => (format!("Build {b}: you have it."), colour::SUCCESS_TEXT),
            State::Available(r) => (
                format!("Build {}: newer than this copy.", r.build),
                colour::TEXT_BODY,
            ),
            State::Skipped(b) => (
                format!("Build {b}: skipped. Check now offers it again."),
                colour::TEXT_META,
            ),
            State::Downloading(b) | State::Ready { build: b, .. } => {
                (format!("Build {b}"), colour::TEXT_BODY)
            }
            State::FromSource => (
                "Copies built from the code don't update themselves; installed copies do."
                    .to_string(),
                colour::TEXT_META,
            ),
            State::Failed(why) => (format!("Couldn't check: {why}"), colour::ERROR_TEXT),
        };
        egui::Grid::new("builds")
            .num_columns(2)
            .spacing([32.0, 12.0])
            .show(ui, |ui| {
                row(ui, "This copy", &this, colour::TEXT_BODY);
                row(ui, "Newest build", &newest, ink);
            });
    }
}

/// A setting's name and its value, as one row of a two-column grid.
fn row(ui: &mut Ui, name: &str, value: &str, ink: egui::Color32) {
    widgets::label(ui, name, text::setting_name(), colour::TEXT_BODY);
    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
        widgets::label(ui, value, text::setting_hint(), ink);
    });
    ui.end_row();
}
