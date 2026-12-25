//! The Export page's settings: every row of one export, in its parts.

use super::tags::names_row;
use crate::export::{KeptAs, MOST_SPLIT, MadeAs, OwnAbout, Quality, Settings, Then};
use crate::shipped::Mistakes;
use crate::ui::fields::{self, Number};
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Ui};
use pack::Squeeze;
use std::collections::HashSet;
use std::rc::Rc;

/// A part of an export's settings: a heading on the page, and a row in the
/// list beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Part {
    #[default]
    Kind,
    Program,
    GoesIn,
    Code,
    Pictures,
    Sound,
    Packing,
    Protection,
    Signing,
    Graphics,
    Done,
}

impl Part {
    pub(super) const ALL: [Self; 11] = [
        Self::Kind,
        Self::Program,
        Self::GoesIn,
        Self::Code,
        Self::Pictures,
        Self::Sound,
        Self::Packing,
        Self::Protection,
        Self::Signing,
        Self::Graphics,
        Self::Done,
    ];

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Kind => "Kind and place",
            Self::Program => "The program",
            Self::GoesIn => "What goes in",
            Self::Code => "Code",
            Self::Pictures => "Pictures",
            Self::Sound => "Sound",
            Self::Packing => "Packing and updates",
            Self::Protection => "Protection",
            Self::Signing => "Signing",
            Self::Graphics => "Graphics",
            Self::Done => "When it's done",
        }
    }
}

/// The project's files, as the rows offer them.
#[derive(Debug, Default)]
pub(super) struct Files {
    /// The pictures, by their IDs, with their names.
    pub(super) pictures: Vec<(String, String)>,
    /// The levels, by their places.
    pub(super) levels: Vec<String>,
    pub(super) folders: Vec<String>,
    /// Every file's and folder's place.
    pub(super) places: HashSet<String>,
}

/// What the rows offer and say, of the project.
#[derive(Debug, Default)]
pub(super) struct Choices {
    /// The game's name, and what Windows is told of it.
    pub(super) about: OwnAbout,
    pub(super) files: Rc<Files>,
    /// The level the game starts in.
    pub(super) first: String,
    /// The languages, the main one first: their codes and names.
    pub(super) languages: Vec<(String, String)>,
    /// The words the project's other exports have.
    pub(super) features: Vec<String>,
    /// Where it goes, from the project's folder.
    pub(super) place: String,
    /// What it draws with, as the project says.
    pub(super) graphics: crate::graphics::Settings,
}

/// What a row asks the editor for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Asks {
    Folder,
    Certificate,
}

/// The rows as they're drawn: only those a search finds, each part's heading
/// over its first.
struct Rows<'a> {
    typed: &'a str,
    /// The part to bring to the top.
    go_to: Option<Part>,
    part: Part,
    /// Whether that part's heading is drawn.
    headed: bool,
    /// The last part whose heading is at the top or over it.
    seen: Part,
    found: bool,
}

impl Rows<'_> {
    fn part(&mut self, part: Part) {
        self.part = part;
        self.headed = false;
    }

    fn finds(&self, name: &str, about: &str) -> bool {
        let typed = self.typed.trim().to_lowercase();
        [name, about, self.part.name()]
            .iter()
            .any(|words| words.to_lowercase().contains(&typed))
    }

    /// Room for a row, its part's heading over it when it's the first.
    fn room(&mut self, ui: &mut Ui) {
        self.found = true;
        if self.headed {
            return;
        }
        self.headed = true;
        if self.go_to == Some(self.part) {
            ui.scroll_to_cursor(Some(egui::Align::Min));
        }
        if ui.cursor().top() <= ui.clip_rect().top() + size::PAGE_BUTTON_H {
            self.seen = self.part;
        }
        fields::section_caps(ui, self.part.name());
    }

    /// A setting's row; whether it's to be as in a new export.
    fn row(
        &mut self,
        ui: &mut Ui,
        name: &str,
        about: &str,
        changed: bool,
        control: impl FnOnce(&mut Ui),
    ) -> bool {
        if !self.finds(name, about) {
            return false;
        }
        self.room(ui);
        fields::setting_row(ui, name, about, changed, control)
    }

    fn check(&mut self, ui: &mut Ui, name: &str, about: &str, on: &mut bool, new: bool) {
        let changed = *on != new;
        if self.row(ui, name, about, changed, |ui| {
            fields::checkbox(ui, name, on);
        }) {
            *on = new;
        }
    }

    fn choose<T: Copy + PartialEq>(
        &mut self,
        ui: &mut Ui,
        (name, about): (&str, &str),
        chosen: &mut T,
        new: T,
        choices: &[(T, &str)],
    ) {
        let changed = *chosen != new;
        if self.row(ui, name, about, changed, |ui| {
            widgets::segmented(ui, name, chosen, choices);
        }) {
            *chosen = new;
        }
    }

    /// Words that aren't a setting, in a row's place.
    fn say(&mut self, ui: &mut Ui, name: &str, about: &str, words: &str) {
        self.row(ui, name, about, false, |ui| {
            widgets::shortened(ui, words, text::row(), colour::TEXT_META);
        });
    }

    /// A row of names as chips, `shown`, with a menu of the others in `all`:
    /// the one put in (true) or taken out, if one was; with no name, all are
    /// to be as in a new export.
    fn names(
        &mut self,
        ui: &mut Ui,
        (name, about, changed): (&str, &str, bool),
        shown: &[String],
        all: &[String],
        (add, none_left): (&str, &str),
        new: Option<&super::tags::NameTrouble<'_>>,
    ) -> Option<Change> {
        let mut change = None;
        let reset = self.row(ui, name, about, changed, |ui| {
            ui.push_id(name, |ui| {
                ui.vertical(|ui| change = names_row(ui, shown, all, add, none_left, new));
            });
        });
        match change {
            _ if reset => Some(Change::Reset),
            Some((name, true)) => Some(Change::In(name)),
            Some((name, false)) => Some(Change::Out(name)),
            None => None,
        }
    }
}

/// What was done to a row of names.
enum Change {
    In(String),
    Out(String),
    Reset,
}

/// Does `change` to the names `kept`.
fn follow(kept: &mut Vec<String>, change: Option<Change>) {
    match change {
        Some(Change::In(name)) if !kept.contains(&name) => kept.push(name),
        Some(Change::Out(name)) => kept.retain(|n| *n != name),
        Some(Change::Reset) => kept.clear(),
        _ => {}
    }
}

/// Every row of the export `now`: those a search for `typed` finds, the part
/// `go_to` brought to the top. What a row asks for, and the part at the top.
pub(super) fn rows(
    ui: &mut Ui,
    now: &mut Settings,
    choices: &Choices,
    typed: &str,
    go_to: Option<Part>,
) -> (Option<Asks>, Part) {
    let mut rows = Rows {
        typed,
        go_to,
        part: Part::default(),
        headed: false,
        seen: Part::default(),
        found: false,
    };
    let mut asks = None;
    kind(ui, &mut rows, now, choices, &mut asks);
    program(ui, &mut rows, now, choices);
    goes_in(ui, &mut rows, now, choices);
    code(ui, &mut rows, now);
    pictures(ui, &mut rows, now, choices);
    sound(ui, &mut rows, now);
    packing(ui, &mut rows, now);
    protection(ui, &mut rows, now);
    signing(ui, &mut rows, now, &mut asks);
    graphics(ui, &mut rows, now, choices);
    done(ui, &mut rows, now);
    if !rows.found {
        ui.add_space(size::SECTION_GAP);
        widgets::sentence(ui, "No setting is about that.");
    }
    (asks, rows.seen)
}

fn kind(
    ui: &mut Ui,
    rows: &mut Rows<'_>,
    now: &mut Settings,
    choices: &Choices,
    asks: &mut Option<Asks>,
) {
    rows.part(Part::Kind);
    rows.choose(
        ui,
        (
            "Kind",
            "Release is the finished game. Test has the Console in its corner, with mistakes in full, for people who help you test.",
        ),
        &mut now.test,
        false,
        &[(false, "Release"), (true, "Test")],
    );
    rows.choose(
        ui,
        (
            "Made as",
            "A folder starts fastest and updates smallest. One file is simplest to send. Zip is the folder, ready to upload.",
        ),
        &mut now.made_as,
        MadeAs::default(),
        &[
            (MadeAs::Folder, "Folder"),
            (MadeAs::OneFile, "One file"),
            (MadeAs::Zip, "Zip"),
        ],
    );
    if rows.row(
        ui,
        "Goes in",
        "What was there from the last export is replaced only once the new one is whole.",
        !now.into.is_empty(),
        |ui| {
            let wide = widgets::plain_width(ui, "Choose…");
            let room = ui.available_width() - wide - size::GAP;
            ui.allocate_ui(egui::vec2(room, size::FIELD_H), |ui| {
                ui.set_width(room);
                widgets::shortened(ui, &choices.place, text::row(), colour::TEXT_BODY)
                    .on_hover_text(&choices.place);
            });
            if widgets::plain(ui, "Choose…").clicked() {
                *asks = Some(Asks::Folder);
            }
        },
    ) {
        now.into.clear();
    }
}

fn program(ui: &mut Ui, rows: &mut Rows<'_>, now: &mut Settings, choices: &Choices) {
    rows.part(Part::Program);
    if rows.row(
        ui,
        "File name",
        "What players start.",
        !now.file_name.is_empty(),
        |ui| {
            fields::text_box(
                ui,
                "File name",
                &mut now.file_name,
                &format!("{}.exe", choices.about.name),
                f32::INFINITY,
            );
        },
    ) {
        now.file_name.clear();
    }
    if !now.file_name.is_empty() && !crate::library::valid_name(now.file_name.trim()) {
        fields::tip_line_in(
            ui,
            "A file can't be called that: leave out \\ / : * ? \" < > and |",
            colour::WARNING,
        );
    }
    let about = "Any picture in the project. Windows' sizes, 16 to 256, are made from it, whole steps for pixel art.";
    if rows.finds("Icon", about) {
        rows.room(ui);
        let changed = !now.icon.is_empty();
        if super::window_page::picture_row(
            ui,
            ("Icon", about, changed),
            &mut now.icon,
            &[("", "The game's own")],
            &choices.files.pictures,
        ) {
            now.icon.clear();
        }
    }
    let title = "Name, studio, copyright, version";
    let mut own = now.own_about.is_some();
    if rows.row(
        ui,
        title,
        "What Windows shows of the file. From Project settings › Identity, unless written here.",
        own,
        |ui| {
            let ways = [(false, "As the project"), (true, "Its own")];
            widgets::segmented(ui, title, &mut own, &ways);
        },
    ) {
        own = false;
    }
    if own != now.own_about.is_some() {
        now.own_about = own.then(|| choices.about.clone());
    }
    let theirs = &choices.about;
    if let Some(own) = now.own_about.as_mut().filter(|_| rows.finds(title, "")) {
        for (name, words, hint) in [
            ("Its name", &mut own.name, &theirs.name),
            ("Its version", &mut own.version, &theirs.version),
            ("Its studio", &mut own.studio, &theirs.studio),
            ("Its copyright", &mut own.copyright, &theirs.copyright),
            ("Its description", &mut own.description, &theirs.description),
        ] {
            fields::setting_row(ui, name, "", false, |ui| {
                fields::text_box(ui, name, words, hint, f32::INFINITY);
            });
        }
    }
}

fn goes_in(ui: &mut Ui, rows: &mut Rows<'_>, now: &mut Settings, choices: &Choices) {
    rows.part(Part::GoesIn);
    let mut own = !now.levels.is_empty();
    let all = format!("All {}", choices.files.levels.len());
    rows.choose(
        ui,
        ("Levels", "All of them, or only those a demo needs."),
        &mut own,
        false,
        &[(false, &all), (true, "Choose…")],
    );
    if !own {
        now.levels.clear();
    } else if !now.levels.contains(&choices.first) {
        // The game starts in it, so it's always there.
        now.levels.insert(0, choices.first.clone());
    }
    if own {
        let change = rows.names(
            ui,
            (
                "Which levels",
                "The one the game starts in is always there.",
                false,
            ),
            &now.levels,
            &choices.files.levels,
            ("+ Level", "All the levels are in it"),
            None,
        );
        follow(&mut now.levels, change);
    }
    rows.check(
        ui,
        "Leave out what nothing uses",
        "Files no level, code or other file names. They're listed before you export, and a file can be kept whatever happens.",
        &mut now.leave_out_unused,
        true,
    );
    let trouble = |typed: &str| {
        let typed = typed.trim_end_matches('/');
        (!choices.files.places.contains(typed))
            .then(|| format!("There's no file or folder {typed} in the project"))
    };
    for (name, about, kept) in [
        (
            "Always in",
            "Files and folders put in whatever uses them.",
            &mut now.always,
        ),
        (
            "Never in",
            "Files and folders left out whatever uses them.",
            &mut now.never,
        ),
    ] {
        let change = rows.names(
            ui,
            (name, about, !kept.is_empty()),
            kept,
            &choices.files.folders,
            ("+ Folder or file", "No other folders: type a file's place"),
            Some(&trouble),
        );
        follow(kept, change);
    }
    languages(ui, rows, now, choices);
    let trouble = |typed: &str| {
        (!super::piece_names::usable(typed))
            .then(|| "Use letters and digits, starting with a letter, like Demo".to_string())
    };
    let change = rows.names(
        ui,
        (
            "Words your code can ask for",
            "So one project makes both the game and its demo: is Build.has(Feature.Demo)? then …",
            !now.features.is_empty(),
        ),
        &now.features,
        &choices.features,
        ("+ Word", "No other export has another"),
        Some(&trouble),
    );
    follow(&mut now.features, change);
}

fn languages(ui: &mut Ui, rows: &mut Rows<'_>, now: &mut Settings, choices: &Choices) {
    let about = "Which translations go in. The main one always does.";
    if let [(_, only)] = choices.languages.as_slice() {
        rows.say(ui, "Languages", about, only);
        return;
    }
    let main = choices.languages.first().map(|(code, _)| code.as_str());
    let names: Vec<String> = choices.languages.iter().map(|(_, n)| n.clone()).collect();
    let shown: Vec<String> = choices
        .languages
        .iter()
        .filter(|(code, _)| now.has_language(code, main))
        .map(|(_, name)| name.clone())
        .collect();
    let change = rows.names(
        ui,
        ("Languages", about, !now.languages.is_empty()),
        &shown,
        &names,
        ("+ Language", "All of the game's are in it"),
        None,
    );
    let (name, on) = match change {
        None => return,
        Some(Change::Reset) => {
            now.languages.clear();
            return;
        }
        Some(Change::In(name)) => (name, true),
        Some(Change::Out(name)) => (name, false),
    };
    now.languages = choices
        .languages
        .iter()
        .filter(|(code, n)| {
            let is_in = if *n == name { on } else { shown.contains(n) };
            is_in || Some(code.as_str()) == main
        })
        .map(|(code, _)| code.clone())
        .collect();
    if now.languages.len() == choices.languages.len() {
        now.languages.clear();
    }
}

fn code(ui: &mut Ui, rows: &mut Rows<'_>, now: &mut Settings) {
    rows.part(Part::Code);
    rows.say(
        ui,
        "Your code goes in as",
        "Compiled Luau: it starts faster, and your source is never in the game. This isn't a choice.",
        "Compiled",
    );
    rows.choose(
        ui,
        (
            "Speed",
            "Machine code runs the busiest code fastest, made on the player's computer as the game loads.",
        ),
        &mut now.machine_code,
        true,
        &[(false, "Smaller"), (true, "Machine code")],
    );
    rows.check(
        ui,
        "Lines in mistakes",
        "A mistake a player sends you names the file and line. Off, only the method, and the game is a little smaller.",
        &mut now.lines,
        true,
    );
    rows.choose(
        ui,
        (
            "When code makes a mistake",
            "What the player sees. It's always written in the log.",
        ),
        &mut now.mistakes,
        Mistakes::default(),
        &[
            (Mistakes::PlaysOn, "Plays on"),
            (Mistakes::SaysSo, "Says so"),
            (Mistakes::Closes, "Closes"),
        ],
    );
}

fn pictures(ui: &mut Ui, rows: &mut Rows<'_>, now: &mut Settings, choices: &Choices) {
    rows.part(Part::Pictures);
    let new = Settings::default().pictures;
    let now = &mut now.pictures;
    rows.check(
        ui,
        "Packed together",
        "Small pictures go on shared sheets, so the game draws with fewer steps and loads faster.",
        &mut now.together,
        new.together,
    );
    rows.choose(
        ui,
        (
            "Biggest sheet",
            "Every graphics card since 2010 takes 8192. Choose 4096 for the oldest ones.",
        ),
        &mut now.sheet,
        new.sheet,
        &[(4096, "4096"), (8192, "8192"), (16_384, "16384")],
    );
    rows.choose(
        ui,
        (
            "Kept as",
            "Exact is for pixel art: every pixel as you drew it. Smaller uses a quarter of the picture memory, and may blur a little.",
        ),
        &mut now.kept_as,
        new.kept_as,
        &[
            (KeptAs::Exact, "Exact"),
            (KeptAs::Smaller, "Smaller"),
            (KeptAs::ByFolder, "By folder"),
        ],
    );
    if now.kept_as == KeptAs::ByFolder {
        let change = rows.names(
            ui,
            (
                "Smaller in",
                "The folders whose pictures are kept smaller.",
                !now.smaller_in.is_empty(),
            ),
            &now.smaller_in,
            &choices.files.folders,
            ("+ Folder", "No other folders in the project"),
            None,
        );
        follow(&mut now.smaller_in, change);
    }
    rows.check(
        ui,
        "Empty edges",
        "Cut off see-through edges, and drawn in the same place.",
        &mut now.trim,
        new.trim,
    );
}

fn sound(ui: &mut Ui, rows: &mut Rows<'_>, now: &mut Settings) {
    rows.part(Part::Sound);
    let new = Settings::default().sound;
    let now = &mut now.sound;
    let was = now.kbps();
    rows.choose(
        ui,
        (
            "Quality",
            "How many kilobits a second music and sounds are kept in. Higher is truer and bigger.",
        ),
        &mut now.quality,
        new.quality,
        &[
            (Quality::Small, "Small"),
            (Quality::Good, "Good"),
            (Quality::Best, "Best"),
            (Quality::Own, "Set…"),
        ],
    );
    if now.quality == Quality::Own {
        if was != now.kbps() {
            // Set from what was chosen before.
            (now.music, now.sounds) = was;
        }
        let (least, most) = sound::KBPS;
        let kbps = Number::whole(f64::from(least), f64::from(most)).unit(" kbps");
        rows.row(ui, "Music, sounds", "What each is kept in.", false, |ui| {
            let wide = fields::share_of(ui, 2);
            fields::number_box(ui, "Music", &mut now.music, &kbps, wide);
            fields::number_box(ui, "Sounds", &mut now.sounds, &kbps, wide);
        });
    } else {
        let (music, sounds) = now.kbps();
        let words = format!("{music} kbps, {sounds} kbps");
        rows.say(ui, "Music, sounds", "What that means here.", &words);
    }
    let seconds = Number {
        range: 0.0..=10.0,
        decimals: 1,
        speed: 0.05,
        ..Number::default()
    }
    .unit(" s");
    if rows.row(
        ui,
        "Short sounds kept whole",
        "Those under this aren't squeezed, so a footstep plays with no wait.",
        now.whole_under != new.whole_under,
        |ui| {
            fields::number_box(
                ui,
                "Short sounds kept whole",
                &mut now.whole_under,
                &seconds,
                f32::INFINITY,
            );
        },
    ) {
        now.whole_under = new.whole_under;
    }
}

/// The most in one file, offered: megabytes, and in words.
const SPLITS: [(u32, &str); 6] = [
    (0, "Never"),
    (100, "100 MB"),
    (500, "500 MB"),
    (1000, "1 GB"),
    (2000, "2 GB"),
    (4000, "4 GB"),
];

fn packing(ui: &mut Ui, rows: &mut Rows<'_>, now: &mut Settings) {
    rows.part(Part::Packing);
    rows.choose(
        ui,
        (
            "Squeezed",
            "Only how long exporting takes changes. Games open just as fast with any of them.",
        ),
        &mut now.squeeze,
        Squeeze::default(),
        &[
            (Squeeze::Fast, "Fast"),
            (Squeeze::Balanced, "Balanced"),
            (Squeeze::Smallest, "Smallest"),
        ],
    );
    rows.check(
        ui,
        "Small updates",
        "Files keep their places from one export to the next, so shops send players only what changed.",
        &mut now.small_updates,
        true,
    );
    if rows.row(
        ui,
        "Split at",
        "One pack file, or several, for places with a limit on how big a file may be. A game made as one file is never split.",
        now.split != 0,
        |ui| {
            let mut choices = SPLITS.map(|(at, words)| (at, words.to_string())).to_vec();
            let is_known = choices.iter().any(|(at, _)| *at == now.split);
            if !is_known {
                choices.push((now.split.min(MOST_SPLIT), format!("{} MB", now.split)));
            }
            let names: Vec<&str> = choices.iter().map(|(_, words)| words.as_str()).collect();
            let mut at = choices.iter().position(|(at, _)| *at == now.split).unwrap_or(0);
            if fields::dropdown(ui, "Split at", &mut at, &names, f32::INFINITY) {
                now.split = choices[at].0;
            }
        },
    ) {
        now.split = 0;
    }
    rows.check(
        ui,
        "Players may add files",
        "A mods folder beside the game is read over what's in it.",
        &mut now.players_add_files,
        false,
    );
}

fn protection(ui: &mut Ui, rows: &mut Rows<'_>, now: &mut Settings) {
    rows.part(Part::Protection);
    rows.check(
        ui,
        "Locked pack",
        "Pictures and sounds can't be opened with ordinary tools. It slows the curious, and stops nobody determined.",
        &mut now.locked,
        false,
    );
    rows.check(
        ui,
        "Check it's whole",
        "A damaged download says so in words, and what to do, rather than failing strangely.",
        &mut now.check_whole,
        true,
    );
}

fn signing(ui: &mut Ui, rows: &mut Rows<'_>, now: &mut Settings, asks: &mut Option<Asks>) {
    rows.part(Part::Signing);
    if rows.row(
        ui,
        "Signed with",
        "A certificate you buy, so Windows knows who made the game. The password is asked for, never saved.",
        !now.certificate.is_empty(),
        |ui| {
            let wide = widgets::plain_width(ui, "Choose…");
            let room = ui.available_width() - wide - size::GAP;
            let name = std::path::Path::new(&now.certificate).file_name();
            let name = name.map_or("Nothing".into(), |name| name.to_string_lossy());
            ui.allocate_ui(egui::vec2(room, size::FIELD_H), |ui| {
                ui.set_width(room);
                widgets::shortened(ui, &name, text::row(), colour::TEXT_BODY)
                    .on_hover_text(&now.certificate);
            });
            if widgets::plain(ui, "Choose…").clicked() {
                *asks = Some(Asks::Certificate);
            }
        },
    ) {
        now.certificate.clear();
    }
}

fn graphics(ui: &mut Ui, rows: &mut Rows<'_>, now: &mut Settings, choices: &Choices) {
    rows.part(Part::Graphics);
    let mut own = now.graphics.is_some();
    rows.choose(
        ui,
        (
            "Graphics settings",
            "Which graphics it uses, and what it falls back on: the same as the project's, or its own for this export.",
        ),
        &mut own,
        false,
        &[(false, "As the project"), (true, "Its own")],
    );
    if own != now.graphics.is_some() {
        now.graphics = own.then(|| choices.graphics.clone());
    }
    if let Some(own) = &mut now.graphics
        && rows.finds("Graphics settings", "")
    {
        super::graphics_page::every_row(ui, own);
    }
}

fn done(ui: &mut Ui, rows: &mut Rows<'_>, now: &mut Settings) {
    rows.part(Part::Done);
    rows.check(
        ui,
        "Try it",
        "Starts the finished game by itself in each graphics mode it may use, and says if one doesn't draw.",
        &mut now.try_it,
        true,
    );
    let all = [Then::Nothing, Then::OpenFolder, Then::PlayIt];
    let names = ["Nothing", "Open its folder", "Play it"];
    if rows.row(
        ui,
        "Then",
        "What happens after.",
        now.then != Then::default(),
        |ui| {
            let mut at = all.iter().position(|then| *then == now.then).unwrap_or(0);
            if fields::dropdown(ui, "Then", &mut at, &names, f32::INFINITY) {
                now.then = all[at];
            }
        },
    ) {
        now.then = Then::default();
    }
}
