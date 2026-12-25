//! A flow's page, on a tab of its own: its variables, events, states and
//! own nodes down the left, its nodes and lines in the middle on the shared
//! graph, and what's picked in Properties on the right (`flow_cards.rs`).
//! The bar across the top has its tools. Every change is one undo step,
//! saved with Ctrl + S as every page is.

use super::Editor;
use super::commands::KeysOn;
use super::doc_tabs::Front;
use super::flow_nodes::{self as nodes, Made, Port, Shown};
use super::steps::Steps;
use crate::ui::graph::{self, Dragging, FrameAct, GraphView, Side};
use crate::ui::graph_menu::{self, Offer};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, node as head, size};
use crate::ui::{fields, frame, ribbon, widgets};
use eframe::egui::{self, Color32, Pos2, Rect, Ui, pos2, vec2};
use game::flow::naming::Thing;
use game::flow::shape::{Known, View};
use game::flow::to_cas::FlowMistake;
use game::flow::{Event, Flow, Frame, Own, Page, Variable};
use std::sync::Arc;

/// A flow open on its page.
#[derive(Debug)]
pub(super) struct OpenFlow {
    /// Whether it has changes not saved yet.
    pub(super) unsaved: bool,
    /// Its path in the project.
    pub(super) path: String,
    /// Its name, which is its module's.
    pub(super) name: String,
    pub(super) flow: Flow,
    /// The own node whose inside is shown, if one is.
    pub(super) inside: Option<String>,
    /// The nodes picked, by their IDs, the one whose settings show last.
    pub(super) picked: Vec<String>,
    /// The note picked.
    pub(super) frame: Option<usize>,
    /// What's picked in the lists on the left.
    pub(super) thing: Option<Thing>,
    pub(super) view: GraphView,
    pub(super) dragging: Dragging,
    pub(super) steps: Steps<Flow>,
    /// The flow as it's in its file, and what was renamed since.
    saved: Flow,
    renamed: Vec<(Thing, String)>,
    /// Whether the view has been fitted to the nodes yet.
    fitted: bool,
    /// Something renamed in its list: what, what's typed, and whether it
    /// started this frame.
    renaming: Option<(Thing, String, bool)>,
    /// Something dropped on the page from a list, its menu open there.
    dropped: Option<(Thing, Pos2)>,
    /// What's wrong with it now, and the graph as last worked out, with
    /// what they were worked out from.
    pub(super) mistakes: Vec<FlowMistake>,
    shown: Shown,
    seen: Option<(Flow, Option<String>, Arc<Known>)>,
}

impl OpenFlow {
    pub(super) fn new(path: &str, flow: Flow) -> Self {
        let file = path.rsplit('/').next().unwrap_or(path);
        Self {
            unsaved: false,
            path: path.to_string(),
            name: file.split('.').next().unwrap_or(file).to_string(),
            saved: flow.clone(),
            renamed: Vec::new(),
            flow,
            inside: None,
            picked: Vec::new(),
            frame: None,
            thing: None,
            view: GraphView::default(),
            dragging: Dragging::default(),
            steps: Steps::default(),
            fitted: false,
            renaming: None,
            dropped: None,
            mistakes: Vec::new(),
            shown: Shown::default(),
            seen: None,
        }
    }

    /// Its file is at `path` now, which may be another name.
    pub(super) fn moved_to(&mut self, path: &str) {
        let file = path.rsplit('/').next().unwrap_or(path);
        self.name = file.split('.').next().unwrap_or(file).to_string();
        self.path = path.to_string();
        self.seen = None;
    }

    /// Its tab's name: the own node shown after it.
    pub(super) fn title(&self) -> String {
        match &self.inside {
            Some(own) => format!("{} › {own}", self.name),
            None => self.name.clone(),
        }
    }

    /// The page shown.
    pub(super) fn page(&self) -> &Page {
        self.flow.page_in(self.inside.as_deref())
    }

    /// The page shown, to change.
    pub(super) fn page_mut(&mut self) -> &mut Page {
        self.flow.page_in_mut(self.inside.as_deref())
    }

    /// Undoes (`back`) or redoes the last change; whether there was one.
    fn step(&mut self, back: bool) -> bool {
        let done = self.steps.step(back, &mut self.flow);
        self.tidy();
        done
    }

    /// Lets go of what's picked or shown and no longer there.
    fn tidy(&mut self) {
        if let Some(own) = &self.inside
            && self.flow.own_node(own).is_none()
        {
            self.go_inside(None);
        }
        let page = self.flow.page_in(self.inside.as_deref());
        self.picked.retain(|id| page.node(id).is_some());
        if self.frame.is_some_and(|f| f >= page.frames.len()) {
            self.frame = None;
        }
    }

    /// Shows the inside of the own node `own`, or the flow's own page.
    pub(super) fn go_inside(&mut self, own: Option<&str>) {
        self.inside = own.map(ToString::to_string);
        self.picked.clear();
        self.frame = None;
        self.thing = None;
        self.dragging = Dragging::default();
        self.fitted = false;
    }

    /// Picks one node alone, or nothing.
    pub(super) fn pick(&mut self, id: Option<String>) {
        self.picked = id.into_iter().collect();
        self.frame = None;
        self.thing = None;
    }

    /// Works the graph and the mistakes out again when the flow or the game
    /// changed.
    fn keep_shown(&mut self, known: &Arc<Known>) {
        let same = self.seen.as_ref().is_some_and(|(flow, inside, k)| {
            *flow == self.flow && *inside == self.inside && Arc::ptr_eq(k, known)
        });
        if same {
            return;
        }
        // While something's in hand only places change: its mistakes are
        // looked for once it's let go.
        let held = self.dragging.holding();
        if !held {
            self.mistakes =
                game::flow::to_cas::to_cas(&self.flow, &self.name, known, false).mistakes;
        }
        let view = View::inside(&self.flow, self.inside.as_deref(), known);
        self.shown = nodes::shown(&view, &self.mistakes);
        self.seen = (!held).then(|| (self.flow.clone(), self.inside.clone(), known.clone()));
    }
}

/// Something dragged out of a flow's lists.
#[derive(Debug, Clone, PartialEq)]
struct DraggedThing(Thing);

/// What a list on the left asked for.
enum Asked {
    Pick(Thing),
    Rename(Thing),
    Renamed(Thing, String),
    Duplicate(Thing),
    Delete(Thing),
    Move(Thing, Option<String>),
    Open(String),
    StartIn(String),
    New(NewThing),
    Back,
}

/// A list's + clicked.
#[derive(Clone, Copy, PartialEq, Eq)]
enum NewThing {
    Variable,
    Event,
    State,
    Own,
    Takes,
    Gives,
}

/// What a node's right-click menu does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum NodeAct {
    Cut,
    Copy,
    Duplicate,
    IntoOne,
    Note,
    TurnOff,
    Open,
    Delete,
}

impl Editor {
    /// The flow whose page is in front, if one is.
    pub(super) fn front_flow(&self) -> Option<&OpenFlow> {
        (self.front() == Front::Flow)
            .then(|| self.flows.get(self.flow_front))
            .flatten()
    }

    /// Opens the flow at `path` in the project on its page.
    pub(super) fn open_flow(&mut self, path: &str) {
        if let Some(at) = self.flows.iter().position(|f| f.path == path) {
            self.bring_flow_forward(at);
            return;
        }
        let Some(library) = &self.library else {
            return;
        };
        let read = crate::files::read_text(&library.root().join(path), game::flow::MAX_BYTES)
            .and_then(|text| game::flow::read(&text).map_err(|e| e.0));
        match read {
            Ok(flow) => {
                self.flows.push(OpenFlow::new(path, flow));
                self.bring_flow_forward(self.flows.len() - 1);
            }
            Err(why) => self.message = Some(format!("{path} can't be opened: {why}")),
        }
    }

    /// Brings the flow at this place among those open forward.
    pub(super) fn bring_flow_forward(&mut self, at: usize) {
        if at < self.flows.len() {
            self.flow_front = at;
            self.in_front = Front::Flow;
        }
    }

    /// Opens the flow at `path` at the node a mistake is on.
    pub(super) fn show_flow_node(&mut self, path: &str, inside: Option<&str>, node: &str) {
        self.open_flow(path);
        let Some(page) = self.flows.get_mut(self.flow_front) else {
            return;
        };
        if page.inside.as_deref() != inside {
            page.go_inside(inside);
        }
        if let Some(n) = page.page().node(node) {
            let at = vec2(n.x, n.y);
            page.view.offset = at - vec2(200.0, 160.0) / page.view.zoom;
            page.fitted = true;
            page.pick(Some(node.to_string()));
        }
    }

    /// Closes the flow at this place among those open.
    pub(super) fn close_flow(&mut self, at: usize) {
        if at >= self.flows.len() {
            return;
        }
        self.flows.remove(at);
        if self.flow_front == at {
            self.put_behind(Front::Flow);
        } else if self.flow_front > at {
            self.flow_front -= 1;
        }
    }

    /// Saves the flow in front; whether it's saved.
    pub(super) fn save_flow(&mut self) -> bool {
        let (Some(page), Some(library)) = (self.flows.get_mut(self.flow_front), &self.library)
        else {
            return false;
        };
        let full = library.root().join(&page.path);
        match crate::files::write_whole(&full, game::flow::write(&page.flow)) {
            Ok(()) => {
                page.unsaved = false;
                let made = std::mem::take(&mut page.renamed);
                let before = std::mem::replace(&mut page.saved, page.flow.clone());
                let renamed = page.flow.renamed_since(&before, &made);
                let path = page.path.clone();
                self.follow_renamed_in_flow(&path, &renamed);
                true
            }
            Err(why) => {
                self.message = Some(format!("Couldn't save {}: {why}", page.name));
                false
            }
        }
    }

    /// Undoes (`back`) or redoes a change to the flow in front; what the
    /// status bar says.
    pub(super) fn step_flow(&mut self, back: bool) -> String {
        let Some(page) = self.flows.get_mut(self.flow_front) else {
            return String::new();
        };
        let done = page.step(back);
        page.unsaved |= done;
        super::steps::said(done, back, &page.name)
    }

    /// What flows know of the game, as last read.
    pub(super) fn flow_known(&self) -> Arc<Known> {
        // One and the same while nothing's been read, so a page isn't worked
        // out again each frame.
        static NOTHING: std::sync::OnceLock<Arc<Known>> = std::sync::OnceLock::new();
        self.code.last.as_ref().map_or_else(
            || NOTHING.get_or_init(Arc::default).clone(),
            |c| c.known.clone(),
        )
    }

    /// The flow page's part of the bar across the top.
    pub(super) fn flow_ribbon(&mut self, row: &mut Ui) {
        let Some(page) = self.flows.get_mut(self.flow_front) else {
            return;
        };
        ribbon::part_name(row, "Add");
        let middle = page.view.in_graph(self.flow_area, self.flow_area.center());
        let node = ribbon::row(row, Icon::Plus, "Node");
        if node.clicked() {
            page.dragging.searching = Some(graph_menu::Searching::new(None, middle));
        }
        node.on_hover_text("Every node there is (or right-click the page)");
        let note = ribbon::row(row, Icon::ColliderBox, "Note");
        if note.clicked() {
            add_note(page, middle);
        }
        note.on_hover_text("A titled box round what's picked");
        ribbon::divider(row);
        ribbon::part_name(row, "View");
        if ribbon::row(row, Icon::Fit, "Fit")
            .on_hover_text("Everything in view (F)")
            .clicked()
        {
            page.fitted = false;
        }
        let zoom = format!("{}%", (page.view.zoom * 100.0).round());
        if ribbon::row(row, Icon::Search, &zoom)
            .on_hover_text("Back to 100%")
            .clicked()
        {
            let at = self.flow_area.center();
            page.view.zoom_at(self.flow_area, at, 1.0);
        }
        self.watching_ribbon(row);
    }

    /// Draws the flow in front: its lists in the `list` slot, its nodes in
    /// the `middle`, and what's picked in the `settings` slot.
    pub(super) fn flow_view(&mut self, ui: &mut Ui, list: Rect, middle: Rect, settings: Rect) {
        self.flow_area = middle;
        let known = self.flow_known();
        let holders = self.flow_holders();
        let live = self.live_flow();
        let keys_on = self.keys_on;
        let mut claimed = None;
        let mut said = None;
        let Some(page) = self.flows.get_mut(self.flow_front) else {
            return;
        };
        let before = page.flow.clone();
        if super::commands::pressed_in(ui, list) {
            claimed = Some(KeysOn::FlowLists);
        }
        if super::commands::pressed_in(ui, middle) {
            claimed = Some(KeysOn::Nodes);
        }
        // The lists.
        let asked = lists(ui, list, page);
        let delete = widgets::delete_pressed(ui)
            && claimed.unwrap_or(keys_on) == KeysOn::FlowLists
            && page.renaming.is_none();
        let asked = asked.or(page.thing.clone().filter(|_| delete).map(Asked::Delete));
        if let Some(asked) = asked {
            answer_list(page, asked, &mut said);
        }
        // The nodes.
        page.keep_shown(&known);
        // Watched, its lines and its state are lit; and a node that stopped
        // it while playing stays marked until the next Play.
        let clean = page.shown.clone();
        let mut lit = clean.clone();
        if let Some(live) = &live {
            super::flow_watch::light(page, &mut lit, live);
        }
        super::flow_watch::mark_stopped(page, &mut lit, &self.watching.stopped);
        page.shown = lit;
        let keys = claimed.unwrap_or(keys_on) == KeysOn::Nodes;
        if let Some(words) = self::middle(ui, middle, page, &known, keys) {
            said = Some(words);
        }
        page.shown = clean;
        if let Some(words) = dropped_in(ui, middle, page, &known, self.code.last.as_ref()) {
            said = Some(words);
        }
        // Properties.
        let open = super::flow_cards::cards(ui, settings, page, &known, &holders);
        // A drag or a field being typed in is one step, noted as it ends.
        let settled = !ui.input(|i| i.pointer.any_down())
            && !ui.ctx().text_edit_focused()
            && !page.dragging.holding();
        if page.flow != before {
            page.unsaved = true;
        }
        page.steps.watch(before, &page.flow, settled);
        page.tidy();
        if let Some(on) = claimed {
            self.keys_on = on;
        }
        if said.is_some() {
            self.message = said;
        }
        if let Some(asked) = open {
            self.flow_asked(asked);
        }
    }

    /// Whether the flow at this place among those open has changes not
    /// saved.
    pub(super) fn flow_unsaved(&self, at: usize) -> bool {
        self.flows.get(at).is_some_and(|f| f.unsaved)
    }
}

/// The lists down the left: the flow's, or what an own node takes and gives
/// while its inside is shown.
fn lists(ui: &mut Ui, area: Rect, page: &mut OpenFlow) -> Option<Asked> {
    ui.painter().rect_filled(area, 0.0, colour::PANEL);
    let mut side = ui.new_child(egui::UiBuilder::new().max_rect(area));
    side.set_clip_rect(area);
    side.spacing_mut().item_spacing.y = 0.0;
    let mut asked = None;
    egui::ScrollArea::vertical()
        .id_salt("flow lists")
        .auto_shrink([false, false])
        .show(&mut side, |ui| {
            if let Some(own) = page.inside.clone() {
                let (_, back) = frame::list_row(
                    ui,
                    Some((Icon::ChevronLeft, colour::TEXT_META)),
                    &page.name,
                    "",
                    0,
                    false,
                );
                if back.on_hover_text("Back to the flow").clicked() {
                    asked = Some(Asked::Back);
                }
                let (takes, gives) = page
                    .flow
                    .own_node(&own)
                    .map(|o| (o.takes.clone(), o.gives.clone()))
                    .unwrap_or_default();
                let rows = |list: &[Variable], thing: fn(String, String) -> Thing| {
                    list.iter()
                        .map(|v| variable_row(v, thing(own.clone(), v.name.clone())))
                        .collect::<Vec<_>>()
                };
                section(
                    ui,
                    page,
                    "Takes in",
                    NewThing::Takes,
                    "Take something more in",
                    &rows(&takes, Thing::Takes),
                    &mut asked,
                );
                section(
                    ui,
                    page,
                    "Gives back",
                    NewThing::Gives,
                    "Give something more back",
                    &rows(&gives, Thing::Gives),
                    &mut asked,
                );
            }
            let flow = &page.flow;
            let variables: Vec<ListRow> = flow
                .variables
                .iter()
                .map(|v| variable_row(v, Thing::Variable(v.name.clone())))
                .collect();
            let events: Vec<ListRow> = flow
                .events
                .iter()
                .map(|e| ListRow {
                    thing: Thing::Event(e.name.clone()),
                    tint: Color32::from_rgb(0x8a, 0x7b, 0xc0),
                    quiet: String::new(),
                })
                .collect();
            let first = flow.first_state().map(ToString::to_string);
            let states: Vec<ListRow> = flow
                .states
                .iter()
                .map(|s| ListRow {
                    thing: Thing::State(s.clone()),
                    tint: head::STATE,
                    quiet: if first.as_ref() == Some(s) {
                        "starts here".to_string()
                    } else {
                        String::new()
                    },
                })
                .collect();
            let own: Vec<ListRow> = flow
                .own
                .iter()
                .map(|o| ListRow {
                    thing: Thing::Own(o.name.clone()),
                    tint: Color32::from_rgb(0xc9, 0x9d, 0x3a),
                    quiet: String::new(),
                })
                .collect();
            section(
                ui,
                page,
                "Variables",
                NewThing::Variable,
                "New variable",
                &variables,
                &mut asked,
            );
            section(
                ui,
                page,
                "Events",
                NewThing::Event,
                "New event",
                &events,
                &mut asked,
            );
            section(
                ui,
                page,
                "States",
                NewThing::State,
                "New state",
                &states,
                &mut asked,
            );
            section(
                ui,
                page,
                "Your nodes",
                NewThing::Own,
                "New node of your own",
                &own,
                &mut asked,
            );
            ui.add_space(size::GAP * 2.0);
        });
    asked
}

/// A row of a list on the left.
struct ListRow {
    thing: Thing,
    tint: Color32,
    quiet: String,
}

fn variable_row(variable: &Variable, thing: Thing) -> ListRow {
    let ty = variable.typed();
    let start = variable
        .start
        .clone()
        .unwrap_or_else(|| game::flow::shape::start_of(&ty));
    let words = match nodes::words_of(&start).as_str() {
        "nothing" => "Nothing".to_string(),
        words => words.to_string(),
    };
    ListRow {
        thing,
        tint: nodes::type_ink(&ty),
        quiet: if ty.many { "a list".to_string() } else { words },
    }
}

/// One list: its head with a +, and its rows, each picked by a click,
/// renamed by a double-click, dragged to another place or onto the page.
fn section(
    ui: &mut Ui,
    page: &mut OpenFlow,
    title: &str,
    new: NewThing,
    add: &str,
    rows: &[ListRow],
    asked: &mut Option<Asked>,
) {
    let room = Rect::from_min_size(
        ui.cursor().min,
        vec2(ui.available_width(), size::COLUMN_HEADER_H),
    );
    ui.allocate_rect(room, egui::Sense::hover());
    let (_, added) = frame::column_head_add(ui, room, title, "", add);
    if added {
        *asked = Some(Asked::New(new));
    }
    let mut spots = Vec::new();
    ui.indent_rows(|ui| {
        for row in rows {
            let name = row.thing.name();
            let renaming = matches!(&page.renaming, Some((t, ..)) if *t == row.thing);
            let shown = if renaming {
                String::new()
            } else {
                format!("     {name}")
            };
            let (rect, response) = frame::list_row_sensing(
                ui,
                None,
                &shown,
                &row.quiet,
                0,
                page.thing.as_ref() == Some(&row.thing),
                egui::Sense::click_and_drag(),
            );
            #[cfg(test)]
            crate::ui::test_window::note(&response, &format!("list {name}"));
            spots.push((rect, name.to_string()));
            let dot = pos2(rect.left() + size::ROW_PAD + 4.0, rect.center().y);
            ui.painter().circle_filled(dot, 4.0, row.tint);
            if renaming {
                if let Some(kept) = rename_row(ui, rect, name, &mut page.renaming) {
                    *asked = Some(Asked::Renamed(row.thing.clone(), kept));
                }
                continue;
            }
            if response.drag_started() {
                egui::DragAndDrop::set_payload(ui.ctx(), DraggedThing(row.thing.clone()));
            }
            if response.clicked() || response.secondary_clicked() {
                *asked = Some(Asked::Pick(row.thing.clone()));
            }
            if response.double_clicked() {
                *asked = Some(Asked::Rename(row.thing.clone()));
            }
            response.context_menu(|ui| {
                if let Some(act) = thing_menu(ui, &row.thing) {
                    *asked = Some(act);
                    ui.close();
                }
            });
        }
    });
    // One dragged over its own list goes to where the line is.
    let held = egui::DragAndDrop::payload::<DraggedThing>(ui.ctx());
    let pointer = ui.input(|i| i.pointer.latest_pos());
    if let (Some(held), Some(at)) = (held, pointer)
        && rows.iter().any(|r| r.thing == held.0)
        && let (Some(first), Some(last)) = (spots.first(), spots.last())
        && Rect::from_min_max(first.0.min, last.0.max)
            .expand(4.0)
            .contains(at)
    {
        let before = spots.iter().find(|(r, _)| at.y < r.center().y);
        let y = before.map_or(last.0.bottom(), |(r, _)| r.top());
        ui.painter()
            .hline(first.0.x_range(), y, egui::Stroke::new(2.0, colour::ACCENT));
        if ui.input(|i| i.pointer.any_released()) {
            egui::DragAndDrop::clear_payload(ui.ctx());
            *asked = Some(Asked::Move(held.0.clone(), before.map(|(_, n)| n.clone())));
        }
    }
    ui.add_space(size::GAP);
}

/// Rows set in a little from the slot's edges.
trait IndentRows {
    fn indent_rows(&mut self, add: impl FnOnce(&mut Ui));
}

impl IndentRows for Ui {
    fn indent_rows(&mut self, add: impl FnOnce(&mut Ui)) {
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(size::GAP as i8, 0))
            .show(self, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                add(ui);
            });
    }
}

/// The field renaming a row in place over `row`.
fn rename_row(
    ui: &mut Ui,
    row: Rect,
    was: &str,
    renaming: &mut Option<(Thing, String, bool)>,
) -> Option<String> {
    let (which, typed, first) = renaming.as_mut()?;
    let field = Rect::from_min_max(
        pos2(row.left() + size::ROW_PAD + 11.0, row.top() + 1.0),
        pos2(row.right() - size::GAP, row.bottom() - 1.0),
    );
    let id = egui::Id::new(("rename in flow", format!("{which:?}")));
    let answer = fields::rename_in(ui, field, id, was, typed, *first);
    *first = false;
    match answer {
        fields::Renamed::Typing => None,
        fields::Renamed::Leave => {
            *renaming = None;
            None
        }
        fields::Renamed::Keep(name) => {
            *renaming = None;
            Some(name)
        }
    }
}

/// A list row's right-click menu.
fn thing_menu(ui: &mut Ui, thing: &Thing) -> Option<Asked> {
    ui.set_width(size::FILE_MENU_W);
    let mut act = None;
    if let Thing::Own(name) = thing
        && widgets::menu_row(ui, "Open it", "").clicked()
    {
        act = Some(Asked::Open(name.clone()));
    }
    if let Thing::State(name) = thing
        && widgets::menu_row(ui, "Start here", "").clicked()
    {
        act = Some(Asked::StartIn(name.clone()));
    }
    if widgets::menu_row(ui, "Rename", "").clicked() {
        act = Some(Asked::Rename(thing.clone()));
    }
    if widgets::menu_row(ui, "Duplicate", "").clicked() {
        act = Some(Asked::Duplicate(thing.clone()));
    }
    widgets::menu_line(ui);
    if widgets::menu_row(ui, "Delete", "Delete").clicked() {
        act = Some(Asked::Delete(thing.clone()));
    }
    act
}

/// Makes what a list asked for so.
fn answer_list(page: &mut OpenFlow, asked: Asked, said: &mut Option<String>) {
    match asked {
        Asked::Pick(thing) => {
            page.pick(None);
            page.thing = Some(thing);
        }
        Asked::Rename(thing) => {
            page.renaming = Some((thing.clone(), thing.name().to_string(), true));
            page.pick(None);
            page.thing = Some(thing);
        }
        Asked::Renamed(thing, now) => {
            if let Some(why) = rename(page, &thing, &now) {
                *said = Some(why);
            }
        }
        Asked::Duplicate(thing) => {
            let copy = page.flow.duplicate(&thing);
            page.pick(None);
            page.thing = Some(copy);
        }
        Asked::Delete(thing) => {
            let used = uses(&page.flow, &thing);
            page.flow.take_away(&thing);
            page.thing = None;
            if used > 0 {
                let nodes = if used == 1 {
                    "1 node"
                } else {
                    &format!("{used} nodes")
                };
                *said = Some(format!(
                    "Deleted {}. {nodes} about it are still here, marked.",
                    thing.name()
                ));
            }
        }
        Asked::Move(thing, before) => page.flow.reorder(&thing, before.as_deref()),
        Asked::Open(own) => page.go_inside(Some(&own)),
        Asked::StartIn(state) => page.flow.start = state,
        Asked::Back => page.go_inside(None),
        Asked::New(new) => {
            let thing = make(page, new);
            page.renaming = Some((thing.clone(), thing.name().to_string(), true));
            page.pick(None);
            page.thing = Some(thing);
        }
    }
}

/// Calls `thing` `now`, or says why it can't be.
pub(super) fn rename(page: &mut OpenFlow, thing: &Thing, now: &str) -> Option<String> {
    if let Some(why) = page.flow.name_trouble(thing, now) {
        return Some(why);
    }
    page.flow.rename(thing, now);
    page.renamed.push((thing.clone(), now.to_string()));
    if let Thing::Own(was) = thing
        && page.inside.as_ref() == Some(was)
    {
        page.inside = Some(now.to_string());
    }
    if page.thing.as_ref() == Some(thing) {
        page.thing = Some(thing.called(now));
    }
    None
}

/// How many nodes are about `thing`.
fn uses(flow: &Flow, thing: &Thing) -> usize {
    let kinds: &[&str] = match thing {
        Thing::Variable(_) | Thing::Takes(..) => &["get", "set"],
        Thing::Event(_) => &["send", "hear"],
        Thing::State(_) => &["state"],
        Thing::Own(_) => &["own"],
        Thing::Gives(..) => &[],
    };
    std::iter::once(&flow.page)
        .chain(flow.own.iter().map(|o| &o.page))
        .flat_map(|p| &p.nodes)
        .filter(|n| n.module.is_empty() && kinds.contains(&n.kind.as_str()) && n.of == thing.name())
        .count()
}

/// A new thing at the end of its list, under a name none there has.
fn make(page: &mut OpenFlow, new: NewThing) -> Thing {
    let own = page.inside.clone().unwrap_or_default();
    let base = |thing: Thing| {
        let name = page.flow.free_name(&thing, thing.name());
        thing.called(&name)
    };
    let thing = base(match new {
        NewThing::Variable => Thing::Variable("number".into()),
        NewThing::Event => Thing::Event("Happened".into()),
        NewThing::State => Thing::State(
            if page.flow.states.is_empty() {
                "Calm"
            } else {
                "State"
            }
            .into(),
        ),
        NewThing::Own => Thing::Own("MyNode".into()),
        NewThing::Takes => Thing::Takes(own.clone(), "value".into()),
        NewThing::Gives => Thing::Gives(own.clone(), "answer".into()),
    });
    let name = thing.name().to_string();
    match new {
        NewThing::Variable => page.flow.variables.push(Variable::new(&name, "whole")),
        NewThing::Event => page.flow.events.push(Event { name }),
        NewThing::State => page.flow.states.push(name),
        NewThing::Own => page.flow.own.push(new_own(&name)),
        NewThing::Takes | NewThing::Gives => {
            if let Some(own) = page.flow.own.iter_mut().find(|o| o.name == own) {
                let list = if new == NewThing::Takes {
                    &mut own.takes
                } else {
                    &mut own.gives
                };
                list.push(Variable::new(&name, "whole"));
            }
        }
    }
    thing
}

/// An own node with its start and its end, joined, nothing between.
fn new_own(name: &str) -> Own {
    let mut own = Own {
        name: name.to_string(),
        ..Own::default()
    };
    let start = nodes::add(&mut own.page, nodes::plain("ownStart"), pos2(0.0, 0.0));
    let end = nodes::add(&mut own.page, nodes::plain("end"), pos2(480.0, 0.0));
    own.page.join(&format!("{start}.next"), &end);
    own
}

/// The page's nodes, and everything done to them; what to say, if anything.
fn middle(
    ui: &mut Ui,
    area: Rect,
    page: &mut OpenFlow,
    known: &Arc<Known>,
    keys: bool,
) -> Option<String> {
    let shown = std::mem::take(&mut page.shown);
    if !page.fitted {
        let mut boxes: Vec<Rect> = shown
            .nodes
            .iter()
            .map(|n| graph::lay(ui.ctx(), n).rect)
            .collect();
        boxes.extend(shown.frames.iter().map(|f| f.rect));
        page.view.fit(area, &boxes);
        page.fitted = true;
    }
    let place = |id: &String| page.page().nodes.iter().position(|n| n.id == *id);
    let picked = page.picked.last().and_then(place);
    let also: Vec<usize> = page.picked.iter().filter_map(place).collect();
    let (view, mut dragging) = (page.view, std::mem::take(&mut page.dragging));
    let mut looking = view;
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(area));
    inside.set_clip_rect(area);
    let (done, response) = {
        let looks = View::inside(&page.flow, page.inside.as_deref(), known);
        let choices = |end: graph::End| {
            let slot = match shown.port(end) {
                Some(Port::Value(key)) => key,
                _ => return Vec::new(),
            };
            let Some(node) = looks.page().nodes.get(end.node) else {
                return Vec::new();
            };
            looks.slot(node, slot).map_or(Vec::new(), |slot| {
                nodes::choices(&looks, node, &slot)
                    .into_iter()
                    .map(|(c, _)| c)
                    .collect()
            })
        };
        graph::graph(
            &mut inside,
            area,
            &graph::Graph {
                nodes: &shown.nodes,
                wires: &shown.wires,
                frames: &shown.frames,
                picked,
                also: &also,
                frame: page.frame,
                fits: &|from, to| nodes::fits(&looks, &shown, from, to),
                choices: &choices,
            },
            &mut looking,
            &mut dragging,
        )
    };
    page.view = looking;
    page.dragging = dragging;
    let said = make_so(page, &shown, &done, known, keys);
    let said = node_menu(page, &shown, &done, &response, known).or(said);
    add_from_menu(ui, area, page, &shown, known);
    if keys {
        clipboard(ui, area, page);
    }
    if shown.nodes.is_empty() && page.dragging.searching.is_none() {
        widgets::words(
            ui,
            area,
            egui::Align2::CENTER_CENTER,
            "Right-click to add a node",
            crate::ui::theme::text::row(),
            colour::TEXT_META,
        );
    }
    page.shown = shown;
    said
}

/// Makes what was done in the graph so; what to say, if anything.
fn make_so(
    page: &mut OpenFlow,
    shown: &Shown,
    done: &graph::Done,
    known: &Known,
    keys: bool,
) -> Option<String> {
    let mut said = None;
    let id = |page: &OpenFlow, n: usize| page.page().nodes.get(n).map(|n| n.id.clone());
    if let Some(picked) = done.picked {
        let id = picked.and_then(|n| id(page, n));
        page.pick(id);
    }
    if let Some(id) = done.toggled.and_then(|n| id(page, n)) {
        if page.picked.contains(&id) {
            page.picked.retain(|p| *p != id);
        } else {
            page.picked.push(id);
        }
        page.thing = None;
    }
    if let Some(boxed) = &done.boxed {
        let ids: Vec<String> = boxed.iter().filter_map(|n| id(page, *n)).collect();
        page.pick(None);
        page.picked = ids;
    }
    if let Some((n, by)) = done.moved
        && let Some(id) = id(page, n)
    {
        let mut ids = page.picked.clone();
        if !ids.contains(&id) {
            ids = vec![id];
        }
        for node in page
            .page_mut()
            .nodes
            .iter_mut()
            .filter(|n| ids.contains(&n.id))
        {
            node.x += by.x;
            node.y += by.y;
        }
    }
    if let Some(w) = done.unjoined.and_then(|w| shown.wire_of.get(w)).copied()
        && w < page.page().wires.len()
    {
        page.page_mut().wires.remove(w);
    }
    if let Some((from, to)) = done.joined {
        nodes::join(page.page_mut(), shown, from, to);
    }
    if let Some((end, n)) = done.onto
        && let Some(id) = id(page, n)
    {
        let inside = page.inside.clone();
        if !nodes::join_onto(&mut page.flow, inside.as_deref(), known, shown, end, &id) {
            let title = shown.nodes.get(n).map_or("", |n| n.title.as_str());
            said = Some(format!("Nothing on {title} fits that line."));
        }
    }
    if let Some((end, given)) = &done.given
        && let Some(Port::Value(key)) = shown.port(*end)
        && let Some(id) = id(page, end.node)
    {
        let value = {
            let view = View::inside(&page.flow, page.inside.as_deref(), known);
            let node = view.page().node(&id);
            node.and_then(|node| {
                let slot = view.slot(node, key)?;
                nodes::value_given(&view, node, &slot, given)
            })
        };
        if let (Some(value), Some(node)) = (value, page.page_mut().node_mut(&id)) {
            node.values.insert(key.clone(), value);
        }
    }
    if let Some(id) = done.plus.and_then(|n| id(page, n))
        && let Some(node) = page.page_mut().node_mut(&id)
    {
        node.more = (node.more + 1).min(20);
    }
    if let Some((w, b, bend)) = done.bend
        && let Some(wire) = shown
            .wire_of
            .get(w)
            .and_then(|w| page.page_mut().wires.get_mut(*w))
    {
        match bend {
            graph::Bend::Add(at) => wire
                .bends
                .insert(b.min(wire.bends.len()), [at.x.round(), at.y.round()]),
            graph::Bend::Move(at) => {
                if let Some(bend) = wire.bends.get_mut(b) {
                    *bend = [at.x.round(), at.y.round()];
                }
            }
            graph::Bend::Remove => {
                if b < wire.bends.len() {
                    wire.bends.remove(b);
                }
            }
        }
    }
    if let Some((f, act)) = &done.frame {
        frame_act(page, shown, *f, act);
    }
    if done.delete && keys {
        delete_picked(page);
    }
    // A double-click opens an own node, and asks for a note's words.
    if let Some(id) = done.edit.and_then(|n| id(page, n))
        && let Some(node) = page.page().node(&id)
        && node.kind == "own"
        && page.flow.own_node(&node.of).is_some()
    {
        let own = node.of.clone();
        page.go_inside(Some(&own));
    }
    said
}

/// Takes the nodes picked, or the note picked, away.
fn delete_picked(page: &mut OpenFlow) {
    if let Some(f) = page.frame.take() {
        if f < page.page().frames.len() {
            page.page_mut().frames.remove(f);
        }
        return;
    }
    let ids = std::mem::take(&mut page.picked);
    // An own node always keeps its start.
    let keep = |n: &game::flow::Node| n.kind == "ownStart";
    let gone: Vec<String> = ids
        .into_iter()
        .filter(|id| page.page().node(id).is_some_and(|n| !keep(n)))
        .collect();
    page.page_mut().remove(&gone);
}

/// What was done to a note.
fn frame_act(page: &mut OpenFlow, shown: &Shown, f: usize, act: &FrameAct) {
    match act {
        FrameAct::Pick => {
            page.pick(None);
            page.frame = Some(f);
        }
        FrameAct::Menu => {
            page.pick(None);
            page.frame = Some(f);
            page.dragging.frame_menu = Some(f);
        }
        FrameAct::Name(name) => {
            if let Some(frame) = page.page_mut().frames.get_mut(f) {
                frame.title.clone_from(name);
            }
        }
        FrameAct::Size(at) => {
            if let Some(frame) = page.page_mut().frames.get_mut(f) {
                let grid = graph::GRID;
                frame.w = ((at.x - frame.x) / grid).round().max(6.0) * grid;
                frame.h = ((at.y - frame.y) / grid).round().max(4.0) * grid;
            }
        }
        FrameAct::Move(by) => {
            // Everything wholly in it goes along, the notes in it too.
            let Some(held) = shown.frames.get(f).map(|f| f.rect) else {
                return;
            };
            let page = page.page_mut();
            for node in &mut page.nodes {
                if held.contains(pos2(node.x + 8.0, node.y + 8.0)) {
                    node.x += by.x;
                    node.y += by.y;
                }
            }
            for (n, frame) in page.frames.iter_mut().enumerate() {
                let inner = Rect::from_min_size(pos2(frame.x, frame.y), vec2(frame.w, frame.h));
                if n == f || (held.contains_rect(inner) && held != inner) {
                    frame.x += by.x;
                    frame.y += by.y;
                }
            }
        }
    }
}

/// Adds a note round the nodes picked, or an empty one at `at`, picked and
/// its title ready to type.
fn add_note(page: &mut OpenFlow, at: Pos2) {
    let place = |id: &String| page.page().nodes.iter().position(|n| n.id == *id);
    let boxes: Vec<Rect> = page
        .picked
        .iter()
        .filter_map(place)
        .filter_map(|n| page.shown.nodes.get(n))
        .map(|n| Rect::from_min_size(n.at, vec2(208.0, graph::height(n))))
        .collect();
    let round = boxes.into_iter().reduce(|a, b| a.union(b)).map_or(
        Rect::from_center_size(at, vec2(320.0, 192.0)),
        |all| {
            let grid = graph::GRID;
            let all = all.expand(grid * 1.5);
            Rect::from_min_max(
                pos2(
                    (all.left() / grid).floor() * grid,
                    ((all.top() - graph::FRAME_HEAD) / grid).floor() * grid,
                ),
                pos2(
                    (all.right() / grid).ceil() * grid,
                    (all.bottom() / grid).ceil() * grid,
                ),
            )
        },
    );
    page.page_mut().frames.push(Frame {
        title: "Note".to_string(),
        x: round.left(),
        y: round.top(),
        w: round.width(),
        h: round.height(),
    });
    let f = page.page().frames.len() - 1;
    page.pick(None);
    page.frame = Some(f);
    page.dragging.editing = Some(graph_menu::Editing::name(f, "Note"));
}

/// The right-click menu of a node, or of a note; what to say, if anything.
fn node_menu(
    page: &mut OpenFlow,
    shown: &Shown,
    done: &graph::Done,
    response: &egui::Response,
    known: &Known,
) -> Option<String> {
    if done.menu.is_some() {
        page.dragging.menu = done.menu;
        page.dragging.frame_menu = None;
    }
    if let Some(f) = page.dragging.frame_menu {
        let mut act = None;
        let open = response.context_menu(|ui| {
            ui.set_width(size::FILE_MENU_W);
            if widgets::menu_row(ui, "Rename", "").clicked() {
                act = Some(true);
            }
            if widgets::menu_row(ui, "Delete", "Delete").clicked() {
                act = Some(false);
            }
            if act.is_some() {
                ui.close();
            }
        });
        if open.is_none() {
            page.dragging.frame_menu = None;
        }
        match act {
            Some(true) => {
                let title = shown.frames.get(f).map_or("", |f| f.title.as_str());
                page.dragging.editing = Some(graph_menu::Editing::name(f, title));
            }
            Some(false) => delete_picked(page),
            None => {}
        }
        return None;
    }
    let n = page.dragging.menu?;
    let Some(node) = page.page().nodes.get(n) else {
        page.dragging.menu = None;
        return None;
    };
    let (off, own) = (node.off, node.kind == "own");
    let several = page.picked.len() > 1;
    let mut act = None;
    let open = response.context_menu(|ui| {
        ui.set_width(size::FILE_MENU_W);
        let mut row = |ui: &mut Ui, words: &str, key: &str, what: NodeAct| {
            let row = widgets::menu_row(ui, words, key);
            #[cfg(test)]
            crate::ui::test_window::note(&row, &format!("node menu {words}"));
            if row.clicked() {
                act = Some(what);
            }
        };
        if own {
            row(ui, "Open it", "", NodeAct::Open);
            widgets::menu_line(ui);
        }
        row(ui, "Cut", "Ctrl + X", NodeAct::Cut);
        row(ui, "Copy", "Ctrl + C", NodeAct::Copy);
        row(ui, "Duplicate", "Ctrl + D", NodeAct::Duplicate);
        widgets::menu_line(ui);
        // Always there, greyed with one node, so nothing moves.
        ui.add_enabled_ui(several, |ui| {
            row(ui, "Make into one node", "", NodeAct::IntoOne);
        });
        row(ui, "Put a note round it", "", NodeAct::Note);
        row(
            ui,
            if off { "Turn on" } else { "Turn off" },
            "",
            NodeAct::TurnOff,
        );
        widgets::menu_line(ui);
        row(ui, "Delete", "Delete", NodeAct::Delete);
        if act.is_some() {
            ui.close();
        }
    });
    if open.is_none() {
        page.dragging.menu = None;
    }
    match act {
        Some(NodeAct::Cut) => {
            response.ctx.copy_text(copied(page));
            delete_picked(page);
        }
        Some(NodeAct::Copy) => response.ctx.copy_text(copied(page)),
        Some(NodeAct::Duplicate) => duplicate(page),
        Some(NodeAct::IntoOne) => return into_one(page, known),
        Some(NodeAct::Note) => add_note(page, pos2(0.0, 0.0)),
        Some(NodeAct::TurnOff) => {
            let ids = page.picked.clone();
            for node in page
                .page_mut()
                .nodes
                .iter_mut()
                .filter(|n| ids.contains(&n.id))
            {
                node.off = !off;
            }
        }
        Some(NodeAct::Open) => {
            let of = page.page().nodes.get(n).map(|n| n.of.clone());
            if let Some(of) = of.filter(|of| page.flow.own_node(of).is_some()) {
                page.go_inside(Some(&of));
            }
        }
        Some(NodeAct::Delete) => delete_picked(page),
        None => {}
    }
    None
}

/// Makes the nodes picked into one of the flow's own, its name ready to
/// type in the list; or says why they can't be.
fn into_one(page: &mut OpenFlow, known: &Known) -> Option<String> {
    let (ids, inside) = (page.picked.clone(), page.inside.clone());
    match game::flow::gather::into_one(&mut page.flow, inside.as_deref(), &ids, known) {
        Ok((id, name)) => {
            page.pick(Some(id));
            page.renaming = Some((Thing::Own(name.clone()), name, true));
            None
        }
        Err(why) => Some(why),
    }
}

/// The nodes picked, and the lines between them, as text: a small flow.
fn copied(page: &OpenFlow) -> String {
    let from = page.page();
    let has = |id: &str| page.picked.iter().any(|p| p == id);
    let copy = Flow {
        page: Page {
            nodes: from
                .nodes
                .iter()
                .filter(|n| has(&n.id) && n.kind != "ownStart")
                .cloned()
                .collect(),
            wires: from
                .wires
                .iter()
                .filter(|w| has(w.leaves().0) && has(w.goes().0))
                .cloned()
                .collect(),
            frames: Vec::new(),
        },
        ..Flow::default()
    };
    game::flow::write(&copy)
}

/// Puts copied nodes on the page, each under a new ID, moved by `by`, and
/// picks them.
fn paste(page: &mut OpenFlow, copy: &Page, by: egui::Vec2) {
    let mut ids = std::collections::BTreeMap::new();
    for node in &copy.nodes {
        let to = page.page_mut();
        let id = to.free_id();
        let mut node = node.clone();
        ids.insert(node.id.clone(), id.clone());
        node.id = id;
        node.x += by.x;
        node.y += by.y;
        to.nodes.push(node);
    }
    for wire in &copy.wires {
        let mut wire = wire.clone();
        let (from, way) = wire.leaves();
        let (to, slot) = wire.goes();
        let (Some(from), Some(to)) = (ids.get(from), ids.get(to)) else {
            continue;
        };
        let to = slot.map_or(to.clone(), |s| format!("{to}.{s}"));
        (wire.from, wire.to) = (format!("{from}.{way}"), to);
        for bend in &mut wire.bends {
            bend[0] += by.x;
            bend[1] += by.y;
        }
        page.page_mut().wires.push(wire);
    }
    page.pick(None);
    page.picked = ids.into_values().collect();
}

fn duplicate(page: &mut OpenFlow) {
    if let Ok(copy) = game::flow::read(&copied(page)) {
        paste(page, &copy.page, vec2(graph::GRID * 2.0, graph::GRID * 2.0));
    }
}

/// Copy, cut, paste and duplicate by key.
fn clipboard(ui: &Ui, area: Rect, page: &mut OpenFlow) {
    if ui.ctx().text_edit_focused() || page.dragging.searching.is_some() {
        return;
    }
    let (mut copy, mut cut, mut pasted) = (false, false, None);
    let again = ui.input_mut(|i| {
        for event in &i.events {
            match event {
                egui::Event::Copy => copy = true,
                egui::Event::Cut => cut = true,
                egui::Event::Paste(text) => pasted = Some(text.clone()),
                _ => {}
            }
        }
        i.consume_shortcut(&super::commands::DUPLICATE)
    });
    if (copy || cut) && !page.picked.is_empty() {
        ui.ctx().copy_text(copied(page));
        if cut {
            delete_picked(page);
        }
    }
    if again && !page.picked.is_empty() {
        duplicate(page);
    }
    if let Some(copy) = pasted.and_then(|t| game::flow::read(&t).ok())
        && let Some(first) = copy.page.nodes.first()
    {
        // Where the pointer is, or a step from where it was copied.
        let grid = graph::GRID;
        let mut by = ui
            .input(|i| i.pointer.latest_pos())
            .filter(|p| area.contains(*p))
            .map_or(vec2(grid * 2.0, grid * 2.0), |p| {
                let by = page.view.in_graph(area, p) - pos2(first.x, first.y);
                vec2((by.x / grid).round() * grid, (by.y / grid).round() * grid)
            });
        while page
            .page()
            .nodes
            .iter()
            .any(|n| n.x == first.x + by.x && n.y == first.y + by.y)
        {
            by += vec2(grid * 2.0, grid * 2.0);
        }
        paste(page, &copy.page, by);
    }
}

/// The menu of nodes, while it's open, and what's picked in it made.
fn add_from_menu(ui: &mut Ui, area: Rect, page: &mut OpenFlow, shown: &Shown, known: &Known) {
    let Some(loose) = page.dragging.searching.as_ref().map(|s| s.loose) else {
        return;
    };
    let (offers, says) = {
        let view = View::inside(&page.flow, page.inside.as_deref(), known);
        (
            nodes::offers(&view, shown, loose),
            nodes::offers_say(&view, shown, loose),
        )
    };
    let rows: Vec<Offer> = offers.iter().map(|(_, o)| o.clone()).collect();
    let view = page.view;
    let taken = graph_menu::menu(ui, area, &view, &mut page.dragging, &says, &rows);
    let Some((loose, at, n)) = taken else { return };
    let node = match offers.into_iter().nth(n) {
        Some((Made::Node(node), _)) => *node,
        Some((Made::NewState, _)) => {
            let thing = make(page, NewThing::State);
            page.renaming = Some((thing.clone(), thing.name().to_string(), true));
            nodes::about("state", thing.name())
        }
        Some((Made::Note, _)) => {
            add_note(page, at);
            return;
        }
        None => return,
    };
    // Where the line was let go is where its slot goes, near enough: its
    // head beside the pointer.
    let back = loose.is_some_and(|end| end.side == Side::In);
    let at = at - vec2(if back { 176.0 } else { 0.0 }, graph::HEAD_H / 2.0);
    let id = nodes::add(page.page_mut(), node, at);
    if let Some(end) = loose {
        let inside = page.inside.clone();
        nodes::join_onto(&mut page.flow, inside.as_deref(), known, shown, end, &id);
    }
    page.pick(Some(id));
}

/// What's dropped on the page: something from the lists on the left, or a
/// flow or a code file from the Library. A variable asks Get or Set, and an
/// event Send or Hear. What to say, if anything.
fn dropped_in(
    ui: &mut Ui,
    area: Rect,
    page: &mut OpenFlow,
    known: &Known,
    checked: Option<&crate::code::Checked>,
) -> Option<String> {
    let mut said = None;
    let over = ui
        .input(|i| i.pointer.latest_pos())
        .filter(|at| area.contains(*at));
    let let_go = ui.input(|i| i.pointer.any_released());
    if let Some(at) = over.filter(|_| let_go) {
        let at = page.view.in_graph(area, at);
        if let Some(held) = egui::DragAndDrop::take_payload::<DraggedThing>(ui.ctx()) {
            match &held.0 {
                Thing::Variable(_) | Thing::Takes(..) | Thing::Event(_) => {
                    page.dropped = Some((held.0.clone(), at));
                }
                Thing::State(name) => add_here(page, nodes::about("state", name), at),
                Thing::Own(name) if page.inside.as_ref() != Some(name) => {
                    add_here(page, nodes::about("own", name), at);
                }
                Thing::Own(_) => {
                    said = Some("A node can't be used inside itself.".to_string());
                }
                Thing::Gives(..) => {
                    said = Some("What it gives back is on its End.".to_string());
                }
            }
        } else if egui::DragAndDrop::payload::<super::library_panel::Dragged>(ui.ctx())
            .is_some_and(|d| d.kind.is_code())
            && let Some(held) =
                egui::DragAndDrop::take_payload::<super::library_panel::Dragged>(ui.ctx())
        {
            let module = checked
                .and_then(|c| c.modules.iter().find(|m| m.file == held.path))
                .and_then(|m| known.module(&m.name));
            match module {
                Some(module) => {
                    let fields = module.fields.iter();
                    let node = game::flow::Node {
                        module: module.name.clone(),
                        file: module.file.clone(),
                        fields: fields
                            .map(|(n, ty)| format!("{n}|{}", ty.write()))
                            .collect(),
                        ..nodes::plain("module")
                    };
                    add_here(page, node, at);
                }
                None => {
                    said = Some(format!(
                        "{} has no module for a flow to use, or hasn't been read yet.",
                        held.path
                    ));
                }
            }
        }
    }
    if let Some((thing, at)) = page.dropped.clone() {
        let (first, second, kinds) = if matches!(thing, Thing::Event(_)) {
            ("Send", "Hear", ["send", "hear"])
        } else {
            ("Get", "Set", ["get", "set"])
        };
        // What's taken in is only read, and nothing inside a node of the
        // flow's own starts by itself.
        let can_set = !matches!(thing, Thing::Takes(..))
            && (page.inside.is_none() || !matches!(thing, Thing::Event(_)));
        let mut chosen = None;
        let popup = egui::Area::new(ui.id().with("dropped on flow"))
            .order(egui::Order::Foreground)
            .fixed_pos(page.view.on_screen(area, at))
            .show(ui.ctx(), |ui| {
                egui::Frame::menu(ui.style()).show(ui, |ui| {
                    ui.set_width(150.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (n, word) in [first, second].into_iter().enumerate() {
                        let words = format!("{word} {}", thing.name());
                        let row = ui
                            .add_enabled_ui(n == 0 || can_set, |ui| {
                                widgets::menu_row(ui, &words, "")
                            })
                            .inner;
                        #[cfg(test)]
                        crate::ui::test_window::note(&row, &format!("drop {word}"));
                        if row.clicked() {
                            chosen = Some(n);
                        }
                    }
                });
            });
        let away = ui.input(|i| i.pointer.any_pressed()) && !popup.response.contains_pointer();
        let escape = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if let Some(n) = chosen {
            add_here(page, nodes::about(kinds[n], thing.name()), at);
        }
        if chosen.is_some() || away || escape {
            page.dropped = None;
        }
    }
    said
}

/// Adds a node at a place on the page, and picks it.
fn add_here(page: &mut OpenFlow, node: game::flow::Node, at: Pos2) {
    let id = nodes::add(page.page_mut(), node, at - vec2(0.0, graph::HEAD_H / 2.0));
    page.pick(Some(id));
}

#[cfg(test)]
#[path = "flow_page_tests.rs"]
mod tests;
