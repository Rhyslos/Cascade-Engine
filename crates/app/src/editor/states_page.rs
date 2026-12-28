//! A page of states: what a 3D model plays in each, the arrows between them, and
//! trying it on the stage beside them. As the drawing the project lead approved
//! (`docs/design/animations/`).

use super::Editor;
use super::commands::KeysOn;
use super::doc_tabs::Front;
use super::materials::file_row_or;
use super::model_animation::{code_line, kept_name_row};
use super::open_files::OpenFiles;
use super::stage3d::{Set, Stage};
use super::states_cards::{arrow_words, page_cards};
use super::view3d::Drawn3;
use crate::library::{AssetId, Kind};
use crate::ui::arrows::{self, Arrow as Line, Arrows, Asked, Kept, Node};
use crate::ui::fields;
use crate::ui::frame;
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Rect, Ui, pos2, vec2};
use eframe::egui_wgpu;
use game::in3d::{In3d, Known3, Model3};
use game::mixes::Number;
use game::moves3::Pages;
use game::states3::{self, Arrow, Fact, Knows, Part, State, States, When};
use game::world::{EntityId, Transform, World};
use render::solid::{Solid, Stands};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::SystemTime;

/// How high the row over the states is, the strip over each part of some bones,
/// and the bar under them all.
const TOP: f32 = 36.0;
const STRIP: f32 = 30.0;
const FOOT: f32 = 36.0;
/// How much of the room the whole model's part has, with one more or several.
const WHOLE: [f32; 2] = [0.6, 0.45];
/// How high the stage is over the cards.
const STAGE: f32 = 214.0;
/// The most it's tried at: how fast it goes, and up.
const FASTEST: f64 = 10.0;

/// What's picked on the page: in which part, and which there.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Picked {
    #[default]
    Nothing,
    State(usize, usize),
    Arrow(usize, usize),
}

/// Someone moved by the page in front, in a world of his own.
struct Tried {
    world: World,
    id: EntityId,
    /// Which model he is.
    model: String,
}

/// The pages open, the one in front, and all of the project's as they're read.
#[derive(Default)]
pub(super) struct StatesPage {
    pub(super) files: OpenFiles<States>,
    kept: Vec<Kept>,
    pub(super) picked: Picked,
    stage: Stage,
    tried: Option<Tried>,
    /// What's tried on him.
    pub(super) knows: Option<Knows>,
    /// Trying it is paused.
    paused: bool,
    /// Which of what can be asked for is being renamed, what's typed, and whether
    /// it started now.
    renaming: Option<(usize, String, bool)>,
    /// What the stage is drawn with, once the page has been.
    gpu: Option<egui_wgpu::RenderState>,
    all: AllPages,
}

/// The project's pages of states as their files are, or as they are on their page.
#[derive(Default)]
struct AllPages {
    read: BTreeMap<String, (Option<SystemTime>, u64, Arc<States>)>,
    now: Arc<Pages>,
    /// The Library's revision they were read at.
    revision: Option<u64>,
}

impl StatesPage {
    /// The model the page in front is made with, to be there.
    pub(super) fn model(&self) -> Option<AssetId> {
        AssetId::parse(&self.files.front()?.file.model)
    }
}

/// A new part's states: over some bones, nothing first, so that what's under it
/// is seen.
fn first_states(plays: Option<&str>) -> Vec<State> {
    vec![State {
        name: plays.unwrap_or("Nothing").to_string(),
        plays: plays.unwrap_or_default().to_string(),
        at: [160.0, 80.0],
        ..State::default()
    }]
}

/// A new page for the model `known`, kept by `model`: in what's most like moving.
fn new_page(model: &str, known: Option<&Known3>) -> States {
    let first = known.and_then(|known| {
        let mixes = known.is.mixes.keys().map(String::as_str);
        mixes.chain(known.owns().map(|own| own.name)).next()
    });
    States {
        model: model.to_string(),
        parts: vec![Part {
            states: first_states(first),
            ..Part::default()
        }],
        ..States::default()
    }
}

/// What an arrow out of `state` asks first: that it's over, if it's played once;
/// else what's first of what can be asked for.
fn first_asked(states: &States, known: Option<&Known3>, state: &State) -> When {
    let own = known.and_then(|known| known.own(&state.plays));
    if own.is_some_and(|own| !own.round()) {
        return When::Ended;
    }
    match states.asks.first() {
        Some(ask) => When::Asked(ask.clone()),
        None => When::Over(Number::Speed, 1.0),
    }
}

/// Does what was `asked` of the part `n` of `states`.
fn change(
    states: &mut States,
    picked: &mut Picked,
    known: Option<&Known3>,
    n: usize,
    asked: Asked,
) {
    let join = |states: &States, from: usize, to: usize| -> Option<Arrow> {
        let part = states.parts.get(n)?;
        let (from, to) = (part.states.get(from)?, part.states.get(to)?);
        Some(Arrow {
            from: from.name.clone(),
            to: to.name.clone(),
            when: vec![first_asked(states, known, from)],
            ..Arrow::default()
        })
    };
    match asked {
        Asked::PicksNode(at) => *picked = Picked::State(n, at),
        Asked::PicksArrow(at) => *picked = Picked::Arrow(n, at),
        Asked::PicksNothing => *picked = Picked::Nothing,
        Asked::Moves(at, to) => {
            if let Some(state) = states.parts[n].states.get_mut(at) {
                state.at = [to.x, to.y];
            }
        }
        Asked::Joins(from, to) => {
            if let Some(arrow) = join(states, from, to)
                && states.parts[n].arrows.len() < states3::MOST_ARROWS
            {
                states.parts[n].arrows.push(arrow);
                *picked = Picked::Arrow(n, states.parts[n].arrows.len() - 1);
            }
        }
        Asked::Adds(from, at) => {
            let part = &mut states.parts[n];
            if part.states.len() >= states3::MOST_STATES {
                return;
            }
            // Something it plays that no state has yet.
            let has = |name: &str| part.states.iter().any(|s| s.plays == name);
            let names = known.into_iter().flat_map(Known3::all_names);
            let plays = names.into_iter().find(|name| !has(name)).unwrap_or("");
            let taken = |name: &str| part.states.iter().any(|s| s.name == name);
            let base = if plays.is_empty() { "State" } else { plays };
            part.states.push(State {
                name: game::names::free(base, taken),
                plays: plays.to_string(),
                at: [at.x, at.y],
                ..State::default()
            });
            let to = part.states.len() - 1;
            *picked = Picked::State(n, to);
            if let Some(arrow) = from.and_then(|from| join(states, from, to)) {
                states.parts[n].arrows.push(arrow);
            }
        }
        Asked::StartsAt(at) => {
            if let Some(state) = states.parts[n].states.get(at) {
                states.parts[n].starts = state.name.clone();
            }
        }
        Asked::CopiesNode(at) => {
            let part = &mut states.parts[n];
            if let Some(mut copy) = part.states.get(at).cloned() {
                let taken = |name: &str| part.states.iter().any(|s| s.name == name);
                copy.name = game::names::free(game::names::stem(&copy.name), taken);
                copy.at = copy.at.map(|v| v + 32.0);
                part.states.push(copy);
                *picked = Picked::State(n, part.states.len() - 1);
            }
        }
        Asked::DeletesNode(at) => {
            let part = &mut states.parts[n];
            if let Some(name) = part.states.get(at).map(|s| s.name.clone()) {
                part.take_away(&name);
            }
            *picked = Picked::Nothing;
        }
        Asked::Sooner(at) | Asked::Later(at) => {
            let arrows = &mut states.parts[n].arrows;
            let to = match asked {
                Asked::Sooner(_) => at.saturating_sub(1),
                _ => (at + 1).min(arrows.len().saturating_sub(1)),
            };
            if at < arrows.len() {
                arrows.swap(at, to);
                *picked = Picked::Arrow(n, to);
            }
        }
        Asked::DeletesArrow(at) => {
            let arrows = &mut states.parts[n].arrows;
            if at < arrows.len() {
                arrows.remove(at);
            }
            *picked = Picked::Nothing;
        }
    }
}

/// All a page goes by, itself or by the mixes it plays, each once: numbers first.
fn goes_by(states: &States, known: Option<&Known3>) -> (Vec<Number>, Vec<Fact>) {
    let mut numbers = vec![Number::Up];
    let mut facts = vec![Fact::Ground];
    let whens = states.parts.iter().flat_map(|part| &part.arrows);
    for when in whens.flat_map(|arrow| &arrow.when) {
        match when {
            When::Over(number, _) | When::Under(number, _) => numbers.push(number.clone()),
            When::Is(fact, _) => facts.push(fact.clone()),
            _ => {}
        }
    }
    let played = states.parts.iter().flat_map(|part| &part.states);
    let mixes = played.filter_map(|state| known?.is.mixes.get(&state.plays));
    numbers.extend(mixes.flat_map(|mix| mix.numbers().cloned()));
    // How fast it goes is how fast ahead and sideways are, where those are there.
    let is_way = |n: &Number| matches!(n, Number::Ahead | Number::Side);
    if numbers.iter().any(is_way) {
        numbers.extend([Number::Ahead, Number::Side]);
        numbers.retain(|n| *n != Number::Speed);
    } else {
        numbers.push(Number::Speed);
    }
    let order = |n: &Number| match n {
        Number::Speed => 0,
        Number::Ahead => 1,
        Number::Side => 2,
        Number::Up => 3,
        Number::Own(_) => 4,
    };
    numbers.sort_by_key(order);
    numbers.dedup();
    let mut seen: Vec<Fact> = Vec::new();
    for fact in facts {
        if !seen.contains(&fact) {
            seen.push(fact);
        }
    }
    (numbers, seen)
}

/// What a number's called, as a reader sees it.
pub(super) fn number_words(number: &Number) -> &str {
    match number {
        Number::Speed => "Speed",
        Number::Ahead => "Speed ahead",
        Number::Side => "Speed sideways",
        Number::Up => "Going up",
        Number::Own(name) => name,
    }
}

/// And a switch.
pub(super) fn fact_words(fact: &Fact) -> &str {
    match fact {
        Fact::Ground => "On ground",
        Fact::Swims => "Swims",
        Fact::Crouches => "Crouches",
        Fact::Own(name) => name,
    }
}

/// Sets `number` of what's known to `to`.
fn set_number(knows: &mut Knows, number: &Number, to: f32) {
    match number {
        Number::Speed => (knows.moving[0], knows.moving[2]) = (0.0, to),
        Number::Ahead => knows.moving[2] = to,
        Number::Side => knows.moving[0] = to,
        Number::Up => knows.moving[1] = to,
        Number::Own(name) => {
            knows.own.insert(name.clone(), to);
        }
    }
}

fn set_fact(knows: &mut Knows, fact: &Fact, to: bool) {
    match fact {
        Fact::Ground => knows.ground = to,
        Fact::Swims => knows.swims = to,
        Fact::Crouches => knows.crouches = to,
        Fact::Own(name) => {
            knows.own.insert(name.clone(), f32::from(u8::from(to)));
        }
    }
}

impl Editor {
    /// Opens the page of states at `path` in the project on its tab, in front.
    pub(super) fn open_states_file(&mut self, path: &str) {
        if let Some(at) = self.states_page.files.find(path) {
            self.bring_states_forward(at);
            return;
        }
        let Some((library, entry)) = self.library.as_ref().and_then(|l| Some((l, l.at(path)?)))
        else {
            return;
        };
        if !self.in_3d() {
            self.message = Some(format!(
                "{} moves a 3D model: it's for a project in 3D, which File › New project makes",
                entry.stem()
            ));
            return;
        }
        let read = crate::files::read_text(&library.full_path(entry), states3::MAX_BYTES)
            .and_then(|text| states3::read(&text));
        match read {
            Ok(file) => {
                let named = (path, entry.stem());
                let at = self.states_page.files.add(named, entry.id, file);
                self.bring_states_forward(at);
            }
            Err(why) => self.message = Some(format!("Couldn't open {}: {why}", entry.name())),
        }
    }

    /// Makes a new page of states called `stem` in the folder asked for: for the
    /// model picked in the level, or the first there is that has animations.
    pub(super) fn new_states_file(&mut self, stem: &str) {
        let folder = self.new_file_folder();
        let picked = self.selection.ids().iter().find_map(|id| {
            let model = self.world.in3d(*id)?.model.as_ref()?;
            AssetId::parse(&model.file)
        });
        let Some(library) = &mut self.library else {
            self.message = Some("Open a project first: its files are kept in it".to_string());
            return;
        };
        let first = picked.or_else(|| self.models.first_with_animations(library));
        let model = first.map(|id| id.as_str().to_string()).unwrap_or_default();
        let file = new_page(&model, first.and_then(|id| self.models.known3(id)));
        let name = format!("{stem}.{}", states3::EXTENSION);
        let path = if folder.is_empty() {
            name.clone()
        } else {
            format!("{folder}/{name}")
        };
        let full = library.root().join(&path);
        if let Err(why) = crate::files::write_whole(&full, states3::write(&file)) {
            self.message = Some(format!("Couldn't make {name}: {why}"));
            return;
        }
        library.rescan();
        self.message = Some(format!("Made {name}"));
        self.open_states_file(&path);
    }

    /// Undoes (`back`) or redoes a change to the page in front; what the status
    /// bar says.
    pub(super) fn step_states(&mut self, back: bool) -> String {
        let said = self.states_page.files.step(back);
        self.states_page.picked = Picked::Nothing;
        self.states_page.all.revision = None;
        said
    }

    /// Saves the page of states in front; whether it's saved.
    pub(super) fn save_states(&mut self) -> bool {
        let Some((library, open)) = self
            .library
            .as_mut()
            .zip(self.states_page.files.front_mut())
        else {
            return false;
        };
        let full = library.root().join(&open.path);
        match crate::files::write_whole(&full, states3::write(&open.file)) {
            Ok(()) => {
                open.unsaved = false;
                library.rescan();
                true
            }
            Err(why) => {
                self.message = Some(format!("Couldn't save {}: {why}", open.name));
                false
            }
        }
    }

    /// Brings the open page `at` to the front, on its tab.
    pub(super) fn bring_states_forward(&mut self, at: usize) {
        let page = &mut self.states_page;
        if page.files.front_at() != Some(at) {
            page.kept.clear();
            (page.picked, page.tried, page.knows) = (Picked::Nothing, None, None);
            page.stage.see_front();
        }
        page.files.bring(at);
        self.in_front = Front::States;
    }

    /// Closes the page of states open on `path`, if it is: models are moved by it
    /// as its file has it again.
    pub(super) fn close_states_at(&mut self, path: &str) {
        let page = &mut self.states_page;
        if page.files.close(path).is_none() {
            return;
        }
        page.kept.clear();
        (page.picked, page.tried) = (Picked::Nothing, None);
        page.all.revision = None;
        if page.files.front().is_none() {
            self.put_behind(Front::States);
        }
    }

    /// Has the level's models be moved by the project's pages of states as they
    /// are: those being worked on as they are on their page.
    pub(super) fn keep_pages(&mut self) {
        let Some(library) = self.library.as_ref().filter(|_| self.in_3d()) else {
            return;
        };
        let all = &mut self.states_page.all;
        if all.revision != Some(library.revision()) {
            all.revision = Some(library.revision());
            let mut read = BTreeMap::new();
            for entry in library.entries().iter().filter(|e| e.kind == Kind::States) {
                let Some(id) = entry.id else {
                    continue;
                };
                let key = id.as_str().to_string();
                let same = |(at, long, _): &&(Option<SystemTime>, u64, Arc<States>)| {
                    (*at, *long) == (entry.modified, entry.size)
                };
                if let Some(there) = all.read.get(&key).filter(same) {
                    read.insert(key, there.clone());
                    continue;
                }
                let full = library.full_path(entry);
                let text = crate::files::read_text(&full, states3::MAX_BYTES);
                if let Ok(states) = text.and_then(|text| states3::read(&text)) {
                    let states = Arc::new(states);
                    read.insert(key, (entry.modified, entry.size, states));
                }
            }
            all.read = read;
            let mut now: Pages = all
                .read
                .iter()
                .map(|(key, (.., states))| (key.clone(), states.clone()))
                .collect();
            for at in 0..self.states_page.files.count() {
                if let Some(open) = self.states_page.files.get(at).filter(|open| open.unsaved)
                    && let Some(id) = open.id
                {
                    now.insert(id.as_str().to_string(), Arc::new(open.file.clone()));
                }
            }
            all.now = Arc::new(now);
        }
        self.world.set_pages3(all.now.clone());
    }

    /// The project's pages of states, as what's kept and their names.
    pub(super) fn states_choices(&self) -> Vec<(String, String)> {
        let entries = self.library.iter().flat_map(|library| library.entries());
        let pages = entries.filter(|entry| entry.kind == Kind::States);
        pages
            .filter_map(|e| Some((e.id?.as_str().to_string(), e.stem().to_string())))
            .collect()
    }

    /// What the project's pages of states can be asked for, each once.
    pub(super) fn all_asks(&mut self) -> Vec<String> {
        self.keep_pages();
        let pages = self.states_page.all.now.values();
        let mut asks: Vec<String> = pages.flat_map(|page| page.asks.iter().cloned()).collect();
        asks.sort();
        asks.dedup();
        asks
    }

    /// What's wrong with the pages of states whose models have been read: each
    /// page's name and place, and what.
    pub(super) fn states_troubles(&self) -> Vec<(String, String, String)> {
        let Some(library) = &self.library else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for (key, page) in self.states_page.all.now.iter() {
            let Some(entry) = AssetId::parse(key).and_then(|id| library.get(&id)) else {
                continue;
            };
            let mut say = |what: String| {
                found.push((entry.name().to_string(), entry.path.clone(), what));
            };
            let model = AssetId::parse(&page.model);
            if model.is_none_or(|id| library.get(&id).is_none()) {
                say("It's made with a model that's gone: open it and choose another.".into());
                continue;
            }
            let Some(known) = model.and_then(|id| self.models.known3(id)) else {
                continue;
            };
            let bones = known.moves.as_deref();
            let plays = |name: &str| known.all_names().any(|own| own == name);
            let has = |bone: &str| bones.is_some_and(|moves| moves.bone(bone).is_some());
            page.troubles(&plays, &has).into_iter().for_each(&mut say);
        }
        found
    }

    /// Has the pages made with the model `file` play what `renames` names, old to
    /// new, still.
    pub(super) fn follow_in_pages(&mut self, file: &str, renames: &BTreeMap<String, String>) {
        let mut open = Vec::new();
        for at in 0..self.states_page.files.count() {
            if let Some(one) = self.states_page.files.get_mut(at) {
                open.push(one.path.clone());
                let was = one.file.clone();
                if one.file.model == file && one.file.rename_plays(renames) {
                    one.steps.note(was);
                    one.unsaved = true;
                }
            }
        }
        let Some(library) = &mut self.library else {
            return;
        };
        let entries = library.entries().iter();
        let entries = entries.filter(|e| e.kind == Kind::States && !open.contains(&e.path));
        for full in entries.map(|entry| library.full_path(entry)) {
            // One that can't be read is said in Problems.
            let _ = super::piece_names::rewrite(&full, states3::read, states3::write, |states| {
                states.model == file && states.rename_plays(renames)
            });
        }
        library.rescan();
        self.states_page.all.revision = None;
    }

    /// Has the page in front seen as it is now, wherever it moves something.
    fn see_states(&mut self) {
        self.states_page.all.revision = None;
        self.keep_pages();
    }

    /// Goes on with whoever's moved by the page in front, on his own.
    fn try_states(&mut self, seconds: f32) {
        let key = self.states_page.files.front().and_then(|open| open.id);
        let Some(key) = key else {
            return;
        };
        let page = &mut self.states_page;
        let model = page.files.front().map(|open| open.file.model.clone());
        let model = model.unwrap_or_default();
        if page.tried.as_ref().is_none_or(|tried| tried.model != model) {
            let mut world = World::default();
            let id = world.spawn("Tried", Transform::default());
            if let Some(entity) = world.get_mut(id) {
                entity.in3d = Some(Box::new(In3d {
                    model: Some(Model3 {
                        file: model.clone(),
                        states: key.as_str().to_string(),
                        ..Model3::default()
                    }),
                    ..In3d::default()
                }));
            }
            page.tried = Some(Tried { world, id, model });
        }
        let knows = page.knows.get_or_insert_with(|| Knows {
            ground: true,
            ..Knows::default()
        });
        let Some(tried) = &mut page.tried else {
            return;
        };
        tried.world.set_shells(self.models.shells());
        tried.world.set_pages3(page.all.now.clone());
        tried.world.try_page3(tried.id, knows);
        if !page.paused {
            tried.world.step_tried3(seconds);
        }
    }

    /// The left column on a page of states: what it knows, tried here, what can be
    /// asked for, and who's moved by it.
    pub(super) fn states_list(&mut self, ui: &mut Ui, area: Rect) {
        self.keep_pages();
        let known = self
            .states_page
            .model()
            .and_then(|id| self.models.known3(id));
        let known = known.cloned();
        let page = &mut self.states_page;
        let Some(open) = page.files.front_mut() else {
            return;
        };
        let before = open.file.clone();
        let (numbers, facts) = goes_by(&open.file, known.as_ref());
        let count = numbers.len() + facts.len();
        let head = frame::column_head(ui, area, "What it knows", "", &count.to_string());
        let knows = page.knows.get_or_insert_with(|| Knows {
            ground: true,
            ..Knows::default()
        });
        let mut asks = None;
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(head.shrink(size::GAP)));
        egui::ScrollArea::vertical()
            .id_salt("what a page knows")
            .auto_shrink([false, false])
            .show(&mut inside, |ui| {
                for number in &numbers {
                    number_row(ui, knows, number);
                }
                for fact in &facts {
                    let mut is = knows.is(fact);
                    let words = fact_words(fact);
                    if fields::checkbox_row(ui, words, &mut is).changed() {
                        set_fact(knows, fact, is);
                    }
                }
                let tip = "Pulled here to try it. In the game its character says these, and its code its own.";
                widgets::sentence(ui, tip);
                asks = asks_rows(ui, &mut open.file.asks, &mut page.renaming);
            });
        if let Some((was, name)) = asks.as_ref().and_then(|asked| asked.renamed.clone()) {
            let whens = open.file.parts.iter_mut().flat_map(|part| &mut part.arrows);
            for when in whens.flat_map(|arrow| &mut arrow.when) {
                if *when == When::Asked(was.clone()) {
                    *when = When::Asked(name.clone());
                }
            }
        }
        if let Some(ask) = asks.and_then(|asked| asked.tried)
            && let Some(tried) = &mut page.tried
        {
            // One that can't be yet is only not heard.
            let _ = tried.world.ask3(tried.id, &ask);
            page.paused = false;
        }
        if self.states_page.files.watch(ui, before) {
            self.see_states();
        }
    }

    /// The middle of a page of states: its parts, one under another.
    pub(super) fn states_centre(&mut self, ui: &mut Ui, area: Rect, gpu: &egui_wgpu::RenderState) {
        self.states_page.gpu.get_or_insert_with(|| gpu.clone());
        self.keep_models(ui.ctx());
        self.keep_pages();
        let seconds = ui.input(|i| i.stable_dt).min(0.1);
        self.try_states(seconds);
        if !self.states_page.paused {
            ui.ctx().request_repaint();
        }
        let known = self
            .states_page
            .model()
            .and_then(|id| self.models.known3(id));
        let known = known.cloned();
        let page = &mut self.states_page;
        let Some(open) = page.files.front_mut() else {
            return;
        };
        let before = open.file.clone();
        let foot = Rect::from_min_max(pos2(area.left(), area.bottom() - FOOT), area.max);
        let room = Rect::from_min_max(area.min + vec2(0.0, TOP), foot.right_top());
        let count = open.file.parts.len();
        page.kept.resize_with(count, Kept::default);
        let running = page.tried.as_ref().and_then(|t| t.world.running3(t.id));
        let running = running.cloned();
        let share = match count {
            1 => 1.0,
            2 => WHOLE[0],
            _ => WHOLE[1],
        };
        let mut top = room.top();
        let (mut asked, mut gone) = (None, None);
        for n in 0..count {
            let part_h = if n == 0 {
                room.height() * share
            } else {
                room.height() * (1.0 - share) / (count - 1) as f32
            };
            let mut own = Rect::from_x_y_ranges(area.x_range(), top..=top + part_h);
            top = own.bottom();
            if n > 0 {
                let (strip, under) = own.split_top_bottom_at_y(own.top() + STRIP);
                own = under;
                if part_strip(ui, strip, &mut open.file.parts[n], known.as_ref(), n) {
                    gone = Some(n);
                }
            }
            let part = &open.file.parts[n];
            let at = running.as_ref().map_or("", |running| running.state(n));
            let picked = page.picked;
            let nodes = nodes_of(part, known.as_ref(), at, |s| picked == Picked::State(n, s));
            let lines = lines_of(part, |a| picked == Picked::Arrow(n, a));
            let first = part.first().map(|state| &state.name);
            let all = Arrows {
                nodes: &nodes,
                arrows: &lines,
                starts: part.states.iter().position(|s| Some(&s.name) == first),
                id: PARTS[n.min(PARTS.len() - 1)],
            };
            if let Some(done) = arrows::arrows(ui, own, &all, &mut page.kept[n]) {
                asked = Some((n, done));
            }
        }
        if let Some((n, done)) = asked {
            change(&mut open.file, &mut page.picked, known.as_ref(), n, done);
        }
        if let Some(n) = gone {
            open.file.parts.remove(n);
            page.kept.remove(n);
            page.picked = Picked::Nothing;
        }
        let row = Rect::from_min_size(area.min, vec2(area.width(), TOP));
        ui.painter().rect_filled(row, 0.0, colour::PANEL);
        let mut at = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(row.shrink2(vec2(size::GAP, 6.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        if widgets::plain(&mut at, "State")
            .on_hover_text("Another state")
            .clicked()
        {
            let view = page.kept[0].view;
            let middle = view.in_graph(room, room.center());
            let add = Asked::Adds(None, middle);
            change(&mut open.file, &mut page.picked, known.as_ref(), 0, add);
        }
        let more = "States over some of its bones, such as the arms, while the rest goes on";
        if open.file.parts.len() < states3::MOST_PARTS
            && widgets::plain(&mut at, "Layer over some bones")
                .on_hover_text(more)
                .clicked()
        {
            open.file.parts.push(Part {
                name: format!("Layer {}", open.file.parts.len()),
                bone: known.as_ref().and_then(upper_bone).unwrap_or_default(),
                states: first_states(None),
                ..Part::default()
            });
        }
        let bar = ui.painter();
        bar.rect_filled(foot, 0.0, colour::PANEL);
        let mut at = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(foot.shrink2(vec2(size::GAP, 5.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let (icon, name) = if page.paused {
            (Icon::Play, "Go on trying it")
        } else {
            (Icon::Pause, "Stop trying it for now")
        };
        if fields::icon_button(&mut at, icon, name).clicked() {
            page.paused = !page.paused;
        }
        let now = running.as_ref().map(|running| running.state(0).to_string());
        let words = match now.filter(|now| !now.is_empty()) {
            Some(now) => format!("Trying it: {now}. Pull what it knows, on the left, and watch."),
            None => "Trying it: choose the model it's made with, in Properties.".to_string(),
        };
        widgets::shortened(&mut at, &words, text::row(), colour::TEXT_BODY);
        self.claim_keys(ui, area, KeysOn::Nodes);
        if self.delete_key_on(ui, KeysOn::Nodes)
            && let Some(open) = self.states_page.files.front_mut()
        {
            let done = match self.states_page.picked {
                Picked::State(n, at) => Some((n, Asked::DeletesNode(at))),
                Picked::Arrow(n, at) => Some((n, Asked::DeletesArrow(at))),
                Picked::Nothing => None,
            };
            if let Some((n, done)) = done {
                let picked = &mut self.states_page.picked;
                change(&mut open.file, picked, known.as_ref(), n, done);
            }
        }
        if self.states_page.files.watch(ui, before) {
            self.see_states();
        }
    }

    /// The right column on a page of states: whoever's moved by it, and the cards
    /// of what's picked.
    pub(super) fn states_properties(&mut self, ui: &mut Ui, area: Rect) {
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let Some(open) = self.states_page.files.front() else {
            return;
        };
        let (name, path, id) = (open.name.clone(), open.path.clone(), open.id);
        let head = frame::column_head(ui, area, "Properties", &name, "");
        let model = self.states_page.model();
        let known = model.and_then(|id| self.models.known3(id)).cloned();
        let models = self.model_choices();
        let own = self.own_fields();
        let stage = Rect::from_min_size(head.min, vec2(head.width(), STAGE));
        self.states_stage(ui, stage.shrink(size::CARD_GAP), known.as_ref());
        let under = Rect::from_min_max(stage.left_bottom(), head.max);
        let worn: Vec<String> = self
            .world
            .having(game::kinds::Kind::Model3)
            .into_iter()
            .filter(|one| {
                let is = self.world.in3d(*one).and_then(|is| is.model.as_ref());
                id.is_some_and(|id| is.is_some_and(|model| model.states == id.as_str()))
            })
            .filter_map(|one| Some(self.world.get(one)?.name.clone()))
            .collect();
        let page = &mut self.states_page;
        let Some(open) = page.files.front_mut() else {
            return;
        };
        if let Some(library) = &self.library {
            open.used.look(library, &path, &name, "States");
        }
        let before = open.file.clone();
        let mut opened = None;
        let side = Rect::from_min_max(
            under.min + vec2(size::CARD_GAP, 0.0),
            under.max - vec2(size::CARD_GAP, size::CARD_GAP),
        );
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(side));
        egui::ScrollArea::vertical()
            .id_salt("states settings")
            .auto_shrink([false, false])
            .show(&mut side, |ui| {
                page_cards(ui, &mut open.file, &mut page.picked, known.as_ref(), &own);
                fields::card(ui, "Page", |ui| {
                    file_row_or(ui, "Made with", &mut open.file.model, &models, "No model");
                    let who = match worn.as_slice() {
                        [] => "Nothing here is moved by it yet: choose it on a Model card, under Moved by.".to_string(),
                        some => format!("Moves {} here.", some.join(", ")),
                    };
                    widgets::sentence(ui, &who);
                    fields::tip_line(ui, "Code can play something itself, and the page lets go until that's over, or until it's handed back with nothing.");
                    code_line(ui, "entity.animation: nothing;");
                });
                ui.add_space(size::CARD_GAP);
                opened = open.used.card(ui);
            });
        if self.states_page.files.watch(ui, before) {
            self.see_states();
        }
        if let Some(path) = opened {
            let entry = self.library.as_ref().and_then(|l| l.at(&path)).cloned();
            if let Some(entry) = entry {
                self.open_entry(&entry);
            }
        }
    }

    /// Whoever's moved by the page in front, on the stage over `area`.
    fn states_stage(&mut self, ui: &mut Ui, area: Rect, known: Option<&Known3>) {
        let Some(gpu) = self.states_page.gpu.clone() else {
            return;
        };
        let (Some(id), Some(known)) = (self.states_page.model(), known) else {
            ui.painter()
                .rect_filled(area, size::radius::CARD, colour::CARD);
            frame::empty_note(ui, area, "Choose the model it's made with.");
            return;
        };
        let drawn = self.drawn3.get_or_insert_with(|| Drawn3::new(&gpu));
        if drawn.put_models_of(&mut self.models, (&self.world, Some(id)), &gpu) {
            drawn.changed = true;
        }
        let Some(about) = self.models.about(id.as_str()) else {
            return;
        };
        let page = &mut self.states_page;
        let mut set: Set = super::model_page::set_of(about, false);
        if let (Some(tried), Some(moves)) = (&page.tried, known.moves.as_deref()) {
            let pose = tried.world.pose3(tried.id, 0.0);
            let pose = pose.unwrap_or_else(|| moves.skeleton.rest());
            let places = moves.skeleton.places(&pose);
            set.hooks = moves.skeleton.hung(&places).collect();
        }
        let hangs = known.moves.as_ref().map(|_| 0);
        let parts = drawn.models_on_card().parts(id.as_str()).iter();
        let things = parts.map(|(mesh, own)| Solid {
            mesh: *mesh,
            wears: (known.is.materials.get(own)).and_then(|key| self.material_looks.skin(key)),
            stands: Stands {
                ways: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
                at: [0.0; 3],
            },
            tint: [1.0; 3],
            hooks: hangs,
            shades: true,
            picked: false,
            stays_out: false,
        });
        set.things = things.collect();
        page.stage.show(ui, area, &gpu, drawn, &set);
    }
}

/// What tells the parts of a page from each other in the window.
const PARTS: [&str; states3::MOST_PARTS] = [
    "States", "Layer 1", "Layer 2", "Layer 3", "Layer 4", "Layer 5", "Layer 6", "Layer 7",
];

/// The boxes of `part`: `at` is the state it's in as it's tried.
fn nodes_of(
    part: &Part,
    known: Option<&Known3>,
    at: &str,
    picked: impl Fn(usize) -> bool,
) -> Vec<Node> {
    let one = |(n, state): (usize, &State)| {
        let own = known.and_then(|known| known.own(&state.plays));
        let is_mix = known.is_some_and(|known| known.is.mixes.contains_key(&state.plays));
        let is_gone = known.is_some() && !state.plays.is_empty() && own.is_none() && !is_mix;
        let how = match own {
            _ if state.plays.is_empty() => "What's under it is seen".to_string(),
            _ if is_gone => format!("{} is gone", state.plays),
            _ if is_mix => "Mix".to_string(),
            Some(own) if own.round() => "Round and round".to_string(),
            _ => "Once".to_string(),
        };
        let under = if is_gone || state.plays.is_empty() || state.plays == state.name {
            how
        } else {
            format!("{} · {}", state.plays, how.to_lowercase())
        };
        let icon = match (is_mix, state.plays.is_empty()) {
            (true, _) => Icon::Sliders,
            (_, true) => Icon::Empty,
            _ => Icon::Play,
        };
        Node {
            at: pos2(state.at[0], state.at[1]),
            name: state.name.clone(),
            under,
            icon: (icon, colour::KIND_STATES),
            picked: picked(n),
            lit: state.name == at,
            wrong: is_gone,
        }
    };
    part.states.iter().enumerate().map(one).collect()
}

/// The arrows of `part` that go by states there are, in their places: one whose
/// state is gone goes nowhere.
fn lines_of(part: &Part, picked: impl Fn(usize) -> bool) -> Vec<Line> {
    let which = |name: &str| part.states.iter().position(|s| s.name == name);
    let one = |(n, arrow): (usize, &Arrow)| Line {
        from: which(&arrow.from),
        to: which(&arrow.to).unwrap_or(usize::MAX),
        words: arrow_words(arrow),
        picked: picked(n),
    };
    part.arrows.iter().enumerate().map(one).collect()
}

/// The strip over a part of some bones: its name, and the bone it's from. Whether
/// it's to be taken away.
fn part_strip(ui: &mut Ui, strip: Rect, part: &mut Part, known: Option<&Known3>, n: usize) -> bool {
    ui.painter().rect_filled(strip, 0.0, colour::PANEL);
    let mut at = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("part of a page", n))
            .max_rect(strip.shrink2(vec2(size::ROW_PAD, 3.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let name = format!("Layer {n}'s name");
    fields::text_box(&mut at, &name, &mut part.name, "Arms", 110.0);
    widgets::label(&mut at, "from the bone", text::small(), colour::TEXT_META);
    let bones: Vec<&str> = known
        .and_then(|known| known.moves.as_deref())
        .into_iter()
        .flat_map(|moves| moves.skeleton.bones.iter().map(|bone| bone.name.as_str()))
        .collect();
    let there = bones.iter().position(|bone| *bone == part.bone);
    let mut words = bones.clone();
    let gone = format!("{} is gone", part.bone);
    if there.is_none() {
        words.push(if part.bone.is_empty() {
            "Choose one"
        } else {
            &gone
        });
    }
    let mut chosen = there.unwrap_or(bones.len());
    let name = format!("Layer {n}'s bone");
    if fields::dropdown(&mut at, &name, &mut chosen, &words, 150.0)
        && let Some(bone) = bones.get(chosen)
    {
        part.bone = bone.to_string();
    }
    at.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        fields::icon_button(ui, Icon::Trash, "Take this layer away").clicked()
    })
    .inner
}

/// The bone a new layer's from: the chest, or what's named most like it.
fn upper_bone(known: &Known3) -> Option<String> {
    let bones = &known.moves.as_deref()?.skeleton.bones;
    let named = |word: &str| {
        let mut bones = bones.iter();
        bones.find(|b| b.name.to_ascii_lowercase().contains(word))
    };
    let words = ["chest", "spine2", "spine1", "spine", "torso"];
    let found = words.into_iter().find_map(named);
    found.map(|bone| bone.name.clone())
}

/// A number it knows, pulled to try it.
fn number_row(ui: &mut Ui, knows: &mut Knows, number: &Number) {
    let was = f64::from(knows.number(number));
    let low = match number {
        Number::Speed => 0.0,
        _ => -FASTEST,
    };
    ui.horizontal(|ui| {
        widgets::label(ui, number_words(number), text::row(), colour::TEXT_BODY);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let words = format!("{was:.1}");
            widgets::label(ui, &words, text::mono(), colour::TEXT_PRIMARY);
        });
    });
    let mut now = was;
    let slid = fields::slider(ui, number_words(number), &mut now, low, FASTEST);
    if slid.changed() || slid.dragged() {
        // Drawn to nothing, which is hard to hit.
        let now = if now.abs() < 0.15 { 0.0 } else { now };
        set_number(knows, number, now as f32);
    }
    ui.add_space(size::GAP);
}

/// What was done in the list of what can be asked for.
#[derive(Default)]
struct OfAsks {
    tried: Option<String>,
    renamed: Option<(String, String)>,
}

/// What a page can be asked for: a click asks for it as it's tried.
fn asks_rows(
    ui: &mut Ui,
    asks: &mut Vec<String>,
    renaming: &mut Option<(usize, String, bool)>,
) -> Option<OfAsks> {
    let mut done = OfAsks::default();
    let adds = Some("Something else that can be asked for");
    let add = super::model_page::section(ui, "Asked for", asks.len(), adds);
    if add.is_some_and(|add| add.clicked()) {
        let taken = |name: &str| asks.iter().any(|ask| ask == name);
        let name = game::names::free("Jump", taken);
        *renaming = Some((asks.len(), name.clone(), true));
        asks.push(name);
    }
    let mut gone = None;
    for n in 0..asks.len() {
        let name = asks[n].clone();
        let is_renamed = renaming.as_ref().is_some_and(|(at, ..)| *at == n);
        let (words, quiet) = if is_renamed {
            ("", "")
        } else {
            (name.as_str(), "try it")
        };
        let icon = Some((Icon::Send, colour::KIND_STATES));
        let (row, response) = frame::list_row(ui, icon, words, quiet, 0, false);
        if is_renamed && let Some((_, typed, first)) = renaming {
            let words = row.shrink2(vec2(size::ROW_PAD, 0.0));
            let field = Rect::from_min_max(
                words.min + vec2(size::ROW_ICON + size::GAP, 1.0),
                words.max - vec2(0.0, 1.0),
            );
            let id = ui.id().with(("rename ask", n));
            let answer = fields::rename_in(ui, field, id, &name, typed, *first);
            *first = false;
            match answer {
                fields::Renamed::Typing => {}
                fields::Renamed::Leave => *renaming = None,
                fields::Renamed::Keep(now) => {
                    *renaming = None;
                    let is_free = !asks.contains(&now);
                    if is_free && super::piece_names::usable(&now) {
                        asks[n].clone_from(&now);
                        done.renamed = Some((name.clone(), now));
                    }
                }
            }
        }
        if response.double_clicked() {
            *renaming = Some((n, name.clone(), true));
        } else if response.clicked() {
            done.tried = Some(name.clone());
        }
        response.context_menu(|ui| {
            ui.set_width(size::FILE_MENU_W);
            if widgets::menu_row(ui, "Rename", "").clicked() {
                *renaming = Some((n, name.clone(), true));
                ui.close();
            }
            widgets::menu_line(ui);
            if widgets::menu_row(ui, "Delete", "").clicked() {
                gone = Some(n);
                ui.close();
            }
        });
    }
    if let Some(n) = gone {
        asks.remove(n);
    }
    if let Some(first) = asks.first() {
        code_line(ui, &format!("entity.ask(Ask.{first});"));
    }
    widgets::sentence(
        ui,
        "Code or a flow asks. It waits a moment for an arrow it can take, so a press just before landing still counts.",
    );
    Some(done)
}

/// The card of a state: whether it's to be where its part starts.
pub(super) fn state_name(ui: &mut Ui, part: &mut Part, at: usize) {
    let Some(name) = part.states.get(at).map(|state| state.name.clone()) else {
        return;
    };
    if let Some(now) = kept_name_row(ui, &format!("state {at}"), &name)
        && part.state(&now).is_none()
    {
        part.rename(&name, &now);
    }
}

#[cfg(test)]
#[path = "states_page_tests.rs"]
mod tests;
