//! The game's languages and their lines in the editor, as Solis's design
//! draws them: Project settings › Languages (each language with how much
//! is translated, + Language, Make main, Remove, the spreadsheet out and
//! in, and how game code reads a line), and the Translations page, a tab
//! beside the levels: every key, the main language and one more beside it,
//! a missing line marked, typed in place. Every change is written to the
//! language's lines file at once (`text/<code>.ctext`).

use super::Editor;
use super::translations::{KNOWN, Row, Working, language_name};
use crate::ui::fields::{self, Renamed};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align, Align2, Layout, Rect, Sense, Ui, vec2};
use game::lines::Translations;

/// The Translations page's state: the lines, which language is beside the
/// main one, the search, Missing only, and the cell being typed in.
#[derive(Default)]
pub(crate) struct TranslationsPage {
    pub(super) working: Working,
    /// The place of the language shown beside the main one (1 and on; 0
    /// when the game has only its main language).
    pub(super) beside: usize,
    pub(super) search: String,
    pub(super) missing_only: bool,
    /// The cell being typed in: its key, its column (0 the key, 1 the main
    /// language, 2 the one beside), what's typed, and whether it's the
    /// first frame.
    pub(super) typing: Option<(String, usize, String, bool)>,
    /// The column the rows are sorted by, by a click on its heading.
    pub(super) sort: Option<super::table_page::Sort>,
}

/// Project settings › Languages' own state: the + Language menu's typed
/// code.
#[derive(Default)]
pub(crate) struct LanguagesTab {
    pub(super) code: String,
}

/// The name of the spreadsheet Export writes and Import reads, in the
/// project's folder.
const SPREADSHEET: &str = "translations.csv";

impl Editor {
    /// The game's languages' codes, the main one first.
    pub(super) fn language_codes(&self) -> Vec<String> {
        self.project
            .as_ref()
            .map(|p| p.file.languages())
            .unwrap_or_else(|| vec![game::lines::FIRST_LANGUAGE.to_string()])
    }

    /// Every language's lines as their files have them (a language without
    /// a file has none).
    fn read_lines(&self) -> Working {
        let mut all = Translations::default();
        for code in self.language_codes() {
            let lines = self
                .lines_path(&code)
                .and_then(|path| std::fs::read_to_string(path).ok())
                .and_then(|text| game::lines::read(&text).ok())
                .unwrap_or_default();
            all.languages.push((code, lines));
        }
        let mut spoken = std::collections::BTreeMap::new();
        if let Some(library) = &self.library {
            for (name, path) in super::code_cards::conversation_files(library) {
                let read = std::fs::read_to_string(library.root().join(&path))
                    .ok()
                    .and_then(|text| game::conversations::read(&text).ok());
                if let Some(conversation) = read {
                    spoken.extend(game::conversations::spoken(&name, &conversation));
                }
            }
        }
        Working { all, spoken }
    }

    /// Where `code`'s lines file is, in the project.
    fn lines_path(&self, code: &str) -> Option<std::path::PathBuf> {
        let library = self.library.as_ref()?;
        Some(
            library
                .root()
                .join(game::lines::FOLDER)
                .join(format!("{code}.{}", game::lines::EXTENSION)),
        )
    }

    /// Writes the language at `at`'s lines to its file.
    fn write_language(&mut self, working: &Working, at: usize) {
        let Some((code, lines)) = working.all.languages.get(at) else {
            return;
        };
        let Some(path) = self.lines_path(code) else {
            return;
        };
        let written = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| {
                crate::files::write_whole(&path, super::translations::write_lines(lines))
            });
        if let Err(why) = written {
            self.message = Some(format!(
                "Couldn't keep the {} lines: {why}",
                language_name(code)
            ));
        }
    }

    /// Sets the game's languages, the main one first, and keeps them.
    fn set_languages(&mut self, codes: Vec<String>) {
        let Some(project) = &mut self.project else {
            return;
        };
        project.file.languages = codes;
        if let Err(why) = project.save() {
            self.message = Some(format!("Couldn't keep the game's languages: {why}"));
        }
        let working = self.read_lines();
        if let Some(page) = &mut self.translations_page {
            let beside = page.beside;
            page.working = working;
            page.beside = beside.min(page.working.all.languages.len().saturating_sub(1));
            if page.beside == 0 && page.working.all.languages.len() > 1 {
                page.beside = 1;
            }
        }
    }

    /// Opens the Translations page, `code` beside the main language if
    /// given, and brings it in front.
    pub(super) fn open_translations(&mut self, code: Option<&str>) {
        let working = self.read_lines();
        let count = working.all.languages.len();
        let beside = code
            .and_then(|c| working.all.languages.iter().position(|(l, _)| l == c))
            .filter(|at| *at > 0)
            .unwrap_or(usize::from(count > 1));
        match &mut self.translations_page {
            Some(page) => {
                page.working = working;
                page.beside = beside;
            }
            None => {
                self.translations_page = Some(TranslationsPage {
                    working,
                    beside,
                    ..TranslationsPage::default()
                });
            }
        }
        self.front_translations = true;
        self.front_settings = false;
        self.front_clips = false;
        self.front_game = false;
        self.front_skeleton = false;
        self.front_screen = false;
        self.front_table = None;
        self.front_code = false;
        self.front_effect = false;
    }

    /// Project settings › Languages.
    pub(super) fn languages_tab(&mut self, ui: &mut Ui) {
        let working = self.read_lines();
        let codes = self.language_codes();
        {
            let left = vec2(
                size::SETTINGS_W.min(ui.available_width()),
                ui.available_height(),
            );
            ui.allocate_ui_with_layout(left, Layout::top_down(Align::Min), |ui| {
                widgets::sentence(
                    ui,
                    "The languages your game's words are in. The main language is the one you write in: its line is shown wherever another language has none yet, so the game works before it's translated. Each language's lines are in text/<code>.ctext.",
                );
                ui.add_space(size::CARD_GAP);
                widgets::table_card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (at, (code, _)) in working.all.languages.iter().enumerate() {
                        self.language_row(ui, &working, at, code);
                    }
                });
                ui.add_space(size::CARD_GAP);
                ui.horizontal(|ui| {
                    self.add_language_menu(ui, &codes);
                    if widgets::primary(ui, "Open the Translations tab").clicked() {
                        self.open_translations(None);
                    }
                    if widgets::plain(ui, "Export spreadsheet").clicked() {
                        self.export_spreadsheet();
                    }
                    if widgets::plain(ui, "Import").clicked() {
                        self.import_spreadsheet();
                    }
                });
                widgets::sentence(
                    ui,
                    &format!(
                        "Export writes {SPREADSHEET} in the project's folder: a key, the main language and a column for each other. Import reads it back."
                    ),
                );
                ui.add_space(size::CARD_GAP * 2.0);
                fields::card(ui, "In game code", |ui| {
                    for (code_line, said) in [
                        ("Language.text(Text.Shop.Welcome)", "a line in the player's language"),
                        (
                            "Language.text(Text.Shop.Welcome, [\"name\": who])",
                            "a line with values for its {name}s",
                        ),
                        ("Language.use(Lang.Nb)", "the player's language"),
                    ] {
                        ui.horizontal_wrapped(|ui| {
                            widgets::label(ui, code_line, text::mono(), colour::TEXT_PRIMARY);
                            widgets::label(ui, said, text::row(), colour::TEXT_META);
                        });
                    }
                    widgets::sentence(ui, "A misspelt key is a mistake before the game runs.");
                });
            });
        }
    }

    /// One language's row: its name and code, the main one's chip and its
    /// count of lines, or how much is translated; and its ⋯ menu.
    fn language_row(&mut self, ui: &mut Ui, working: &Working, at: usize, code: &str) {
        let (row, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), size::INPUT_ROW_H),
            Sense::hover(),
        );
        let painter = ui.painter();
        painter.hline(
            row.x_range(),
            row.top(),
            egui::Stroke::new(size::LINE, colour::LINE),
        );
        let inside = row.shrink2(vec2(size::ROW_PAD, 0.0));
        let name = language_name(code);
        let name_w = widgets::width_of(ui, &name, text::card_title());
        widgets::words(
            ui,
            inside,
            Align2::LEFT_CENTER,
            &name,
            text::card_title(),
            colour::TEXT_PRIMARY,
        );
        let code_room = inside.with_min_x(inside.left() + name_w + size::GAP);
        widgets::words(
            ui,
            code_room,
            Align2::LEFT_CENTER,
            code,
            text::small(),
            colour::TEXT_META,
        );
        let total = working.all.languages.first().map_or(0, |(_, l)| l.0.len());
        let bar = Rect::from_min_size(
            egui::pos2(inside.left() + inside.width() * 0.35, row.center().y - 2.0),
            vec2(inside.width() * 0.3, 4.0),
        );
        let said_room = inside.with_min_x(bar.right() + size::GAP);
        if at == 0 {
            widgets::badge(
                ui,
                code_room.left() + widgets::width_of(ui, code, text::small()) + size::GAP,
                row.center().y,
                "main",
            );
            widgets::progress_bar(ui, bar, 1.0, colour::ACCENT);
            let lines = if total == 1 {
                "1 line".to_string()
            } else {
                format!("{total} lines")
            };
            widgets::words(
                ui,
                said_room,
                Align2::LEFT_CENTER,
                &lines,
                text::row(),
                colour::TEXT_META,
            );
        } else {
            let missing = working.all.missing(code);
            let done = if total == 0 {
                1.0
            } else {
                (total - missing) as f32 / total as f32
            };
            let ink = if done >= 0.9 {
                colour::SUCCESS
            } else if done >= 0.5 {
                colour::WARNING
            } else {
                colour::ERROR_TEXT
            };
            widgets::progress_bar(ui, bar, done, ink);
            let said = if missing == 0 {
                "all translated".to_string()
            } else {
                format!("{}% · {missing} missing", (done * 100.0).floor())
            };
            widgets::words(ui, said_room, Align2::LEFT_CENTER, &said, text::row(), ink);
        }
        let menu = Rect::from_center_size(
            egui::pos2(inside.right() - size::ICON_BUTTON / 2.0, row.center().y),
            vec2(size::ICON_BUTTON, size::ICON_BUTTON),
        );
        let mut spot = ui.new_child(egui::UiBuilder::new().max_rect(menu));
        let code = code.to_string();
        let more = fields::icon_button(&mut spot, Icon::More, &format!("{name}'s menu"));
        egui::Popup::menu(&more).show(|ui| {
            if at > 0 && widgets::menu_row(ui, "Make main", "").clicked() {
                let mut codes = self.language_codes();
                codes.retain(|c| *c != code);
                codes.insert(0, code.clone());
                self.set_languages(codes);
                ui.close();
            }
            if at > 0 && widgets::menu_row(ui, "Show in Translations", "").clicked() {
                self.open_translations(Some(&code));
                ui.close();
            }
            if at > 0 && widgets::menu_row(ui, "Remove", "keeps its file").clicked() {
                let mut codes = self.language_codes();
                codes.retain(|c| *c != code);
                self.set_languages(codes);
                ui.close();
            }
            if at == 0 {
                widgets::sentence(ui, "The main language. Make another main to change it.");
            }
        });
    }

    /// The + Language ▾ menu: the languages the editor knows that the
    /// game hasn't, and a box to type any code.
    fn add_language_menu(&mut self, ui: &mut Ui, codes: &[String]) {
        let mut add = None;
        let button = widgets::menu_button(ui, "+ Language");
        egui::Popup::menu(&button)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                widgets::sentence(ui, "Add a language");
                for (code, name) in KNOWN {
                    if codes.iter().any(|c| c.eq_ignore_ascii_case(code)) {
                        continue;
                    }
                    if widgets::menu_row(ui, name, code).clicked() {
                        add = Some(code.to_string());
                        ui.close();
                    }
                }
                widgets::menu_line(ui);
                let typed = fields::text_box(ui, "A language's code", &mut self.languages_tab.code, "or type a code: pt-BR", 200.0);
                let wanted = self.languages_tab.code.trim().to_string();
                if typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    if game::lines::usable_code(&wanted) && !codes.iter().any(|c| c.eq_ignore_ascii_case(&wanted)) {
                        add = Some(wanted);
                        ui.close();
                    } else if !wanted.is_empty() {
                        self.message = Some(format!("{wanted} can't be a language's code: letters, then perhaps a - and more, like pt-BR."));
                    }
                }
            });
        if let Some(code) = add {
            let mut codes = codes.to_vec();
            codes.push(code);
            self.languages_tab.code.clear();
            self.set_languages(codes);
        }
    }

    /// Writes every line to the spreadsheet in the project's folder.
    fn export_spreadsheet(&mut self) {
        let Some(library) = &self.library else {
            return;
        };
        let path = library.root().join(SPREADSHEET);
        let csv = self.read_lines().to_csv();
        self.message = Some(match crate::files::write_whole(&path, csv) {
            Ok(()) => format!("Wrote every line to {SPREADSHEET}."),
            Err(why) => format!("Couldn't write {SPREADSHEET}: {why}"),
        });
    }

    /// Reads the spreadsheet in the project's folder back in, writing each
    /// language's lines.
    fn import_spreadsheet(&mut self) {
        let Some(library) = &self.library else {
            return;
        };
        let path = library.root().join(SPREADSHEET);
        let text = match crate::files::read_text(&path, game::lines::MAX_BYTES * 4) {
            Ok(text) => text,
            Err(why) => {
                self.message = Some(format!("Couldn't read {SPREADSHEET}: {why}"));
                return;
            }
        };
        let mut working = self.read_lines();
        match working.import_csv(&text) {
            Ok(changed) => {
                for at in 0..working.all.languages.len() {
                    self.write_language(&working, at);
                }
                self.message = Some(match changed {
                    1 => format!("Read {SPREADSHEET}: 1 line changed."),
                    n => format!("Read {SPREADSHEET}: {n} lines changed."),
                });
                if let Some(page) = &mut self.translations_page {
                    page.working = working;
                }
            }
            Err(why) => self.message = Some(format!("Couldn't read {SPREADSHEET}: {why}.")),
        }
    }

    /// The Translations page over `area`: its bar, then the grid.
    pub(super) fn translations_view(&mut self, ui: &mut Ui, area: Rect) {
        let Some(mut page) = self.translations_page.take() else {
            return;
        };
        let (changed, said) = grid(ui, area, &mut page);
        for at in changed {
            self.write_language(&page.working, at);
        }
        if said.is_some() {
            self.message = said;
        }
        self.translations_page = Some(page);
    }
}

/// The Translations page's bar and grid over `area`: which languages'
/// lines changed (to write), in order, and anything to say.
pub(super) fn grid(
    ui: &mut Ui,
    area: Rect,
    page: &mut TranslationsPage,
) -> (Vec<usize>, Option<String>) {
    let mut said = None;
    {
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let room = area.shrink(size::CARD_GAP);
        let mut inside = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(room)
                .layout(Layout::top_down(Align::Min)),
        );
        let main = page
            .working
            .all
            .languages
            .first()
            .map(|(c, _)| c.clone())
            .unwrap_or_default();
        let mut changed: Vec<usize> = Vec::new();
        inside.horizontal(|ui| {
            widgets::label(
                ui,
                &format!("Beside {}:", language_name(&main)),
                text::row(),
                colour::TEXT_META,
            );
            let others: Vec<String> = page
                .working
                .all
                .languages
                .iter()
                .skip(1)
                .map(|(c, _)| language_name(c))
                .collect();
            if others.is_empty() {
                widgets::label(ui, "no other language yet", text::row(), colour::TEXT_META);
            } else {
                let mut chosen = page.beside.saturating_sub(1);
                let words: Vec<&str> = others.iter().map(String::as_str).collect();
                if fields::dropdown(ui, "Language beside", &mut chosen, &words, 110.0) {
                    page.beside = chosen + 1;
                }
                let code = page
                    .working
                    .all
                    .languages
                    .get(page.beside)
                    .map(|(c, _)| c.clone())
                    .unwrap_or_default();
                let missing = page.working.all.missing(&code);
                if missing > 0 {
                    widgets::label(
                        ui,
                        &format!("{missing} missing"),
                        text::row(),
                        colour::ERROR_TEXT,
                    );
                }
            }
            fields::search_box(
                ui,
                "Search",
                &mut page.search,
                "Search keys and words",
                200.0,
            );
            fields::checkbox_words(ui, "Missing only", "Missing only", &mut page.missing_only);
            if widgets::plain(ui, "+ Key").clicked()
                && let Some(key) = page.working.add_key()
            {
                changed.push(0);
                page.typing = Some((key.clone(), 0, key, true));
            }
        });
        inside.add_space(size::CARD_GAP);
        let mut rows = page
            .working
            .rows(&page.search, page.missing_only, page.beside);
        {
            let languages = &page.working.all.languages;
            let words = |code: usize, key: &str| {
                languages
                    .get(code)
                    .and_then(|(_, lines)| lines.0.get(key).cloned())
                    .unwrap_or_default()
            };
            super::table_page::Sort::order(page.sort, &mut rows, |row, place| match place {
                0 => row.key.clone(),
                1 => words(0, &row.key),
                _ => words(page.beside, &row.key),
            });
        }
        let columns = if page.beside > 0 { 3 } else { 2 };
        let width = inside.available_width();
        let column_w = width / columns as f32;
        egui::ScrollArea::vertical()
            .id_salt("translations grid")
            .auto_shrink([false, false])
            .max_height(inside.available_height() - 40.0)
            .show(&mut inside, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let (head, _) =
                    ui.allocate_exact_size(vec2(width, size::INPUT_ROW_H), Sense::hover());
                let beside_code = page
                    .working
                    .all
                    .languages
                    .get(page.beside)
                    .map(|(c, _)| c.clone())
                    .unwrap_or_default();
                let heads = [
                    ("Key".to_string(), String::new()),
                    (language_name(&main), "main".to_string()),
                    (
                        language_name(&beside_code),
                        format!("text/{beside_code}.ctext"),
                    ),
                ];
                for (n, (name, note)) in heads.iter().take(columns).enumerate() {
                    let whole = Rect::from_min_size(
                        head.min + vec2(column_w * n as f32, 0.0),
                        vec2(column_w, head.height()),
                    );
                    // A click on a heading sorts by it, as in data tables.
                    let heading = ui
                        .interact(
                            whole,
                            ui.id().with(("translations head", n)),
                            Sense::click(),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if heading.clicked() {
                        page.sort = super::table_page::Sort::clicked(page.sort, n);
                    }
                    let cell = whole.shrink2(vec2(size::ROW_PAD, 0.0));
                    let name = &format!("{name}{}", super::table_page::Sort::arrow(page.sort, n));
                    let name_w = widgets::width_of(ui, name, text::card_title());
                    widgets::words(
                        ui,
                        cell,
                        Align2::LEFT_CENTER,
                        name,
                        text::card_title(),
                        colour::TEXT_PRIMARY,
                    );
                    widgets::words(
                        ui,
                        cell.with_min_x(cell.left() + name_w + size::GAP),
                        Align2::LEFT_CENTER,
                        note,
                        text::small(),
                        colour::TEXT_META,
                    );
                }
                if rows.is_empty() {
                    widgets::sentence(ui, "No lines yet: + Key makes one.");
                }
                for row in &rows {
                    translation_row(ui, page, row, column_w, columns, &mut changed, &mut said);
                }
            });
        widgets::sentence(
            &mut inside,
            "Click a cell to type in it: Enter keeps it, Esc leaves it. Typing in a language's cell writes its lines file; clearing a translated line's words takes it out.",
        );
        changed.sort_unstable();
        changed.dedup();
        (changed, said)
    }
}

/// One row of the grid: its key, the main language's line and the one
/// beside it, each typed in place with a click.
fn translation_row(
    ui: &mut Ui,
    page: &mut TranslationsPage,
    row: &Row,
    column_w: f32,
    columns: usize,
    changed: &mut Vec<usize>,
    said: &mut Option<String>,
) {
    let (line, response) = ui.allocate_exact_size(
        vec2(column_w * columns as f32, size::INPUT_ROW_H),
        Sense::hover(),
    );
    ui.painter().hline(
        line.x_range(),
        line.top(),
        egui::Stroke::new(size::LINE, colour::LINE),
    );
    if response.hovered() {
        ui.painter().rect_filled(line, 0.0, colour::ROW_HOVER);
    }
    for column in 0..columns {
        let cell = Rect::from_min_size(
            line.min + vec2(column_w * column as f32, 0.0),
            vec2(column_w, line.height()),
        );
        let at = if column == 2 { page.beside } else { 0 };
        let shown = match column {
            0 => Some(row.key.clone()),
            _ => page.working.line(at, &row.key).map(str::to_string),
        };
        let typing = page
            .typing
            .clone()
            .filter(|(key, c, _, _)| *key == row.key && *c == column);
        if let Some((key, c, mut typed, first)) = typing {
            let field = cell.shrink2(vec2(
                size::ROW_PAD / 2.0,
                (cell.height() - size::FIELD_H) / 2.0,
            ));
            let id = egui::Id::new(("translation", &key, c));
            let was = shown.clone().unwrap_or_default();
            match fields::rename_in(ui, field, id, &was, &mut typed, first) {
                Renamed::Typing => page.typing = Some((key, c, typed, false)),
                Renamed::Keep(now) => {
                    page.typing = None;
                    if c == 0 {
                        match page.working.rename_key(&key, &now) {
                            Ok(()) => changed.extend(0..page.working.all.languages.len()),
                            Err(why) => *said = Some(why),
                        }
                    } else if page.working.set_line(at, &key, &now) {
                        changed.push(at);
                    }
                }
                Renamed::Leave => page.typing = None,
            }
            continue;
        }
        let room = cell.shrink2(vec2(size::ROW_PAD, 0.0));
        // A conversation's own words, in the main language, are changed on
        // its page: said when pointed at, not typed in here.
        let theirs = column == 0 && page.working.is_spoken(&row.key);
        let response = ui.interact(
            cell,
            ui.id().with(("cell", &row.key, column)),
            if theirs {
                Sense::hover()
            } else {
                Sense::click()
            },
        );
        let response = if theirs {
            response
                .on_hover_text("A conversation's line: change its words on the conversation's page")
        } else {
            response
        };
        let clicked = response.clicked();
        match &shown {
            Some(words) => {
                let font = if column == 0 {
                    text::mono()
                } else {
                    text::row()
                };
                let ink = if column == 0 && row.not_in_main {
                    colour::WARNING
                } else {
                    colour::TEXT_BODY
                };
                widgets::words_cut(ui, room, Align2::LEFT_CENTER, words, font, ink);
            }
            None => {
                widgets::words(
                    ui,
                    room,
                    Align2::LEFT_CENTER,
                    "missing",
                    egui::FontId::new(text::row().size, egui::FontFamily::Proportional),
                    colour::ERROR_TEXT,
                );
            }
        }
        if clicked {
            page.typing = Some((row.key.clone(), column, shown.unwrap_or_default(), true));
        }
    }
    // A row's bin, while it's pointed at: the key out of every language.
    if response.hovered() || ui.rect_contains_pointer(line) {
        let bin = Rect::from_center_size(
            egui::pos2(
                line.right() - size::ICON_BUTTON / 2.0 - 2.0,
                line.center().y,
            ),
            vec2(size::ICON_BUTTON, size::ICON_BUTTON),
        );
        let mut spot = ui.new_child(egui::UiBuilder::new().max_rect(bin));
        if fields::icon_button(
            &mut spot,
            Icon::Trash,
            &format!("Delete {} in every language", row.key),
        )
        .clicked()
        {
            page.working.delete_key(&row.key);
            changed.extend(0..page.working.all.languages.len());
        }
    }
}
