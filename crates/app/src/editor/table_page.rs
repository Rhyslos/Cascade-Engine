//! The Table tab: a data table (`.ctable`) open in the centre on a tab of
//! its own, edited like a spreadsheet. A bar of + Row, + Column, the
//! search, what each row is, the row count and CSV in and out; then the
//! grid, its headings held at the top as it scrolls and only the rows in
//! view drawn; and under it how game code reads the table.
//!
//! Inside the grid the common spreadsheet keys work, and nowhere else:
//! the arrows move (Shift picks a block), Tab and Shift + Tab move across,
//! Enter or F2 types in the cell, a key typed starts typing over it, Enter
//! keeps what's typed and moves down, Tab keeps it and moves across, Esc
//! leaves it as it was, Delete empties the block, and Ctrl + C and
//! Ctrl + V copy and paste it as the tab-separated text spreadsheets use.
//! A click on a heading sorts by it and the search shows only some rows,
//! both for looking only: the file keeps its own order.
//!
//! Every change is one undo step (while the tab is in front, `Ctrl + Z`
//! and `Ctrl + Y`) and is saved at once; a change made to the file
//! outside the editor is taken in.

use super::Editor;
use super::console::Level;
use super::doc_tabs::Front;
use super::steps::Steps;
use super::table_things::{SEEN, TableThings};
use crate::ui::fields;
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{colour, mix, size, text};
use crate::ui::widgets;
use eframe::egui::{
    self, Align2, CornerRadius, Key, Modifiers, Pos2, Rect, Response, Sense, Stroke, StrokeKind,
    Ui, pos2, vec2,
};
use game::tables::{self, Cell, Column, Kind, Table};
use game::tables_text as sheet;
use std::sync::Arc;

/// A row's height in the grid.
const ROW_H: f32 = 30.0;
/// The headings' height: a column's name and what it holds.
const HEAD_H: f32 = 34.0;
/// The IDs' column's width.
const ID_W: f32 = 160.0;
/// How much of the list under a cell being picked shows at once.
const LIST_H: f32 = 280.0;
/// How much of a yes or no's cell its box takes clicks in, from the left.
const TICK_W: f32 = 36.0;
/// The note under the grid's height.
const NOTE_H: f32 = 30.0;

/// A cell's place: its row in the file and its place in the row (0 is
/// the ID, 1 the first column).
pub(super) type Place = (usize, usize);

/// A cell being typed in: where, and the text as typed so far.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Typing {
    pub(super) at: Place,
    pub(super) text: String,
    /// Whether the box has been given the keys yet.
    focused: bool,
    /// For a cell naming a thing: the first of the game's that fits what's
    /// typed, if any does, once the list has looked.
    fits: Option<Option<String>>,
}

/// The column the rows are shown sorted by, and which way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Sort {
    /// The place sorted by (0 is the IDs).
    pub(super) place: usize,
    /// Lowest first.
    pub(super) rising: bool,
}

impl Sort {
    /// The sort after a click on column `place`'s heading, the same in
    /// every table: lowest first, then highest first, then the own order.
    pub(super) fn clicked(sort: Option<Sort>, place: usize) -> Option<Sort> {
        match sort {
            Some(Sort { place: p, rising }) if p == place => rising.then_some(Sort {
                place,
                rising: false,
            }),
            _ => Some(Sort {
                place,
                rising: true,
            }),
        }
    }

    /// What column `place`'s heading shows after its name: an arrow while
    /// it's sorted by.
    pub(super) fn arrow(sort: Option<Sort>, place: usize) -> &'static str {
        match sort {
            Some(Sort { place: p, rising }) if p == place => {
                if rising {
                    " ↑"
                } else {
                    " ↓"
                }
            }
            _ => "",
        }
    }

    /// Puts `rows` in this order by the words `of` each gives for the
    /// column sorted by (any case), the same in every table.
    pub(super) fn order<T>(sort: Option<Sort>, rows: &mut [T], of: impl Fn(&T, usize) -> String) {
        let Some(Sort { place, rising }) = sort else {
            return;
        };
        rows.sort_by_cached_key(|row| of(row, place).to_lowercase());
        if !rising {
            rows.reverse();
        }
    }
}

/// A table open on its tab: the table, its undo steps, and the tab's view
/// (the cursor, the block picked, the cell typed in, the search and the
/// sort), which is never saved.
pub(super) struct OpenTable {
    /// Whether it has changes not saved yet (Ctrl + S saves them).
    pub(super) unsaved: bool,
    /// Its place in the Library.
    pub(super) path: String,
    /// The table as it is now.
    pub(super) table: Table,
    /// The text last written or read, to tell a change made outside.
    written: String,
    steps: Steps<Table>,
    /// The cursor: the cell the keys act on.
    pub(super) cursor: Option<Place>,
    /// The other corner of the block picked with the cursor (Shift).
    pub(super) anchor: Option<Place>,
    /// The cell being typed in.
    pub(super) typing: Option<Typing>,
    /// Shows only rows with a cell holding this (any capitals).
    pub(super) search: String,
    /// The column shown sorted by, for looking only.
    pub(super) sort: Option<Sort>,
    /// The rows shown, in the order shown, and what they were worked out
    /// from: the table's revision, the search and the sort.
    shown: Vec<usize>,
    shown_from: Option<(u64, String, Option<Sort>)>,
    revision: u64,
    /// What the last change had to say (a paste's or an import's fields
    /// that couldn't be taken), for the Console.
    pub(super) said: Vec<String>,
    /// The grid should bring the cursor into view.
    reveal: bool,
    /// Columns' widths dragged by their headings' edges, by place: for
    /// looking only, never saved.
    pub(super) widths: std::collections::HashMap<usize, f32>,
    /// A heading or a row being dragged.
    held: Option<Held>,
    /// Each row renamed, old ID and new, for the other tables to follow
    /// once it's saved.
    renamed: Vec<(String, String)>,
}

/// What's dragged in the grid by its heading or its ID.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Held {
    /// A column's edge, by its place, with its width as the drag began.
    Edge(usize, f32),
    /// A column, by its place, to move.
    Column(usize),
    /// A row, by its place in the file, to move.
    Row(usize),
}

/// The narrowest and widest a column is dragged to.
const DRAGGED_WIDTH: (f32, f32) = (50.0, 800.0);

impl OpenTable {
    /// The table at `path`, whose text is `written`.
    pub(super) fn new(path: &str, table: Table, written: String) -> Self {
        let cursor = (!table.rows.is_empty()).then_some((0, 0));
        Self {
            unsaved: false,
            path: path.to_string(),
            table,
            written,
            steps: Steps::default(),
            cursor,
            anchor: None,
            typing: None,
            search: String::new(),
            sort: None,
            shown: Vec::new(),
            shown_from: None,
            revision: 0,
            said: Vec::new(),
            reveal: false,
            widths: std::collections::HashMap::new(),
            held: None,
            renamed: Vec::new(),
        }
    }

    /// Takes a change made in another table's name in, as one undo step,
    /// without counting it as something to save.
    pub(super) fn follow(&mut self, change: &dyn Fn(&mut Table) -> bool) {
        self.change(change);
    }

    /// Its file's text is `text` now.
    pub(super) fn is_written(&mut self, text: String) {
        self.written = text;
    }

    /// What the other tables follow, now that it's saved: what each row was
    /// and is called, and each renamed row, old ID to new.
    fn renames(&self) -> (String, std::collections::BTreeMap<String, String>) {
        let Ok(was) = tables::read(&self.written) else {
            return (self.table.row_name.clone(), Default::default());
        };
        let ids = |table: &Table| table.rows.iter().map(|r| r.id.clone()).collect();
        let (old, now): (Vec<String>, Vec<String>) = (ids(&was), ids(&self.table));
        let set = |ids: &'_ [String]| -> std::collections::BTreeSet<String> {
            ids.iter().cloned().collect()
        };
        let (old, now) = (set(&old), set(&now));
        let renames = super::table_things::renames_since(&self.renamed, &old, &now);
        (was.row_name, renames)
    }

    /// Its file's name, for its tab.
    pub(super) fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }

    /// Follows its file moved or renamed from `from` to `to` (a folder's
    /// move carries it too).
    pub(super) fn moved(&mut self, from: &str, to: &str) {
        follow_path(&mut self.path, from, to);
    }

    /// How many places a row has: its ID and each column.
    pub(super) fn places(&self) -> usize {
        self.table.columns.len() + 1
    }

    /// The rows shown, in the order shown (the search and sort applied).
    pub(super) fn shown(&mut self) -> &[usize] {
        let now = (self.revision, self.search.clone(), self.sort);
        if self.shown_from.as_ref() != Some(&now) {
            self.shown = shown_rows(&self.table, &self.search, self.sort);
            self.shown_from = Some(now);
        }
        &self.shown
    }

    /// Changes the table as one undo step; whether it changed. What's
    /// picked is kept within the table afterwards.
    pub(super) fn change(&mut self, change: impl FnOnce(&mut Table) -> bool) -> bool {
        let before = self.table.clone();
        if !change(&mut self.table) || self.table == before {
            self.table = before;
            return false;
        }
        self.steps.note(before);
        self.keep_picks();
        true
    }

    /// Whether there's a change to undo (`back`) or redo.
    pub(super) fn can_step(&self, back: bool) -> bool {
        self.steps.can(back)
    }

    /// Undoes (`back`) or redoes the last change; whether there was one.
    pub(super) fn step_history(&mut self, back: bool) -> bool {
        if !self.steps.step(back, &mut self.table) {
            return false;
        }
        self.typing = None;
        self.keep_picks();
        true
    }

    /// Takes in the file as it is now (changed outside), as one undo step.
    fn taken_in(&mut self, table: Table, written: String) {
        let was = std::mem::replace(&mut self.table, table);
        self.steps.note(was);
        self.written = written;
        self.typing = None;
        self.keep_picks();
    }

    /// Keeps the cursor and the block inside the table, after a change.
    fn keep_picks(&mut self) {
        self.revision += 1;
        let (rows, places) = (self.table.rows.len(), self.places());
        let inside = |p: Option<Place>| {
            p.filter(|_| rows > 0)
                .map(|(r, c)| (r.min(rows - 1), c.min(places - 1)))
        };
        self.cursor = inside(self.cursor);
        self.anchor = inside(self.anchor);
        if self
            .typing
            .as_ref()
            .is_some_and(|t| t.at.0 >= rows || t.at.1 >= places)
        {
            self.typing = None;
        }
    }

    /// The block picked: its rows and places, each low to high (the
    /// cursor alone when nothing more is).
    pub(super) fn block(
        &self,
    ) -> Option<(
        std::ops::RangeInclusive<usize>,
        std::ops::RangeInclusive<usize>,
    )> {
        let (r, c) = self.cursor?;
        let (ar, ac) = self.anchor.unwrap_or((r, c));
        Some((r.min(ar)..=r.max(ar), c.min(ac)..=c.max(ac)))
    }

    /// Whether the cell at `at` is in the block picked.
    pub(super) fn picked(&self, at: Place) -> bool {
        self.block()
            .is_some_and(|(rows, places)| rows.contains(&at.0) && places.contains(&at.1))
    }

    /// Adds a row below the cursor's (or at the end), its ID a free one
    /// from what each row is, and puts the cursor on its ID.
    pub(super) fn add_row(&mut self) -> Result<(), String> {
        self.table.row_room()?;
        let at = self.cursor.map_or(self.table.rows.len(), |(r, _)| r + 1);
        let added = self.change(|table| {
            let id = table.free_id(&table.row_name.clone());
            let row = table.new_row(id);
            table.rows.insert(at.min(table.rows.len()), Arc::new(row));
            true
        });
        if added {
            self.pick((at.min(self.table.rows.len() - 1), 0));
        }
        Ok(())
    }

    /// Adds a column of `kind` after the cursor's column (at the end when
    /// the cursor is on the rows' names, or nowhere), named `name`, or a
    /// free name for its kind when `name` is empty; or why it can't be.
    /// `of` is whose rows, for a column of rows.
    pub(super) fn add_column(&mut self, kind: Kind, of: &str, name: &str) -> Result<(), String> {
        self.table.column_room()?;
        let name = name.trim();
        if !name.is_empty()
            && let Some(why) = self.table.column_problem(name, None)
        {
            return Err(why);
        }
        let end = self.table.columns.len();
        let at = match self.cursor {
            Some((_, c)) if c > 0 => c.min(end),
            _ => end,
        };
        let added = self.change(|table| {
            let base = match kind {
                Kind::Whole | Kind::Number => "amount",
                Kind::Words => "words",
                Kind::YesNo => "isOn",
                Kind::Row => &tables::field_suggestion(of),
                Kind::Clip => "animation",
                Kind::Tile => "tile",
                Kind::Piece => "picture",
                Kind::Sound => "sound",
                Kind::Entity => "makes",
                Kind::Tag => "tag",
            };
            let name = if name.is_empty() {
                table.free_column(base)
            } else {
                name.to_string()
            };
            let column = match kind {
                Kind::Row => Column::of_rows(name, of),
                _ => Column::new(name, kind),
            };
            table.columns.insert(at, column);
            for row in &mut table.rows {
                Arc::make_mut(row).cells.insert(at, kind.empty());
            }
            true
        });
        if added {
            let row = self.cursor.map_or(0, |(r, _)| r);
            self.cursor = Some((row, at + 1));
            self.anchor = None;
        }
        Ok(())
    }

    /// Renames the column at `column` (from 0); or why it can't be.
    pub(super) fn rename_column(&mut self, column: usize, name: &str) -> Result<(), String> {
        if let Some(why) = self.table.column_problem(name, Some(column)) {
            return Err(why);
        }
        self.change(|table| match table.columns.get_mut(column) {
            Some(c) => {
                name.clone_into(&mut c.name);
                true
            }
            None => false,
        });
        Ok(())
    }

    /// Takes the column at `column` out, with its cells.
    pub(super) fn delete_column(&mut self, column: usize) -> bool {
        self.change(|table| {
            if column >= table.columns.len() {
                return false;
            }
            table.columns.remove(column);
            for row in &mut table.rows {
                Arc::make_mut(row).cells.remove(column);
            }
            true
        })
    }

    /// Moves the column at `from` to `to` (both from 0), with its cells.
    pub(super) fn move_column(&mut self, from: usize, to: usize) -> bool {
        let moved = self.change(|table| {
            let n = table.columns.len();
            if from >= n || to >= n || from == to {
                return false;
            }
            let column = table.columns.remove(from);
            table.columns.insert(to, column);
            for row in &mut table.rows {
                let cells = &mut Arc::make_mut(row).cells;
                let cell = cells.remove(from);
                cells.insert(to, cell);
            }
            true
        });
        if moved
            && let Some((r, c)) = self.cursor
            && c == from + 1
        {
            self.cursor = Some((r, to + 1));
        }
        moved
    }

    /// Changes what a column holds, keeping the cells that fit.
    pub(super) fn set_kind(&mut self, column: usize, kind: Kind, of: &str) -> bool {
        self.change(|table| {
            table.change_kind(column, kind, of);
            true
        })
    }

    /// Sets what each row is (`Item`); or why it can't be.
    pub(super) fn set_row_name(&mut self, name: &str) -> Result<(), String> {
        let name = name.trim();
        if let Some(why) = tables::option_problem(name, "What each row is") {
            return Err(why);
        }
        self.change(|table| {
            let was = std::mem::replace(&mut table.row_name, name.to_string());
            table.rename_whose(&was, name);
            true
        });
        Ok(())
    }

    /// Takes rows `rows` (in the file's order) out.
    pub(super) fn delete_rows(&mut self, rows: std::ops::RangeInclusive<usize>) -> bool {
        let deleted = self.change(|table| {
            let end = (*rows.end() + 1).min(table.rows.len());
            if *rows.start() >= end {
                return false;
            }
            table.rows.drain(*rows.start()..end);
            true
        });
        if deleted {
            self.anchor = None;
        }
        deleted
    }

    /// Moves the row at `from` to `to` (in the file's order).
    pub(super) fn move_row(&mut self, from: usize, to: usize) -> bool {
        let moved = self.change(|table| {
            let n = table.rows.len();
            if from >= n || to >= n || from == to {
                return false;
            }
            let row = table.rows.remove(from);
            table.rows.insert(to, row);
            true
        });
        if moved
            && let Some((r, c)) = self.cursor
            && r == from
        {
            self.cursor = Some((to, c));
        }
        moved
    }

    /// Sets the cell at `at` from typed `text`; or why it can't be (the
    /// ID's place renames the row).
    pub(super) fn set_text(&mut self, at: Place, text: &str) -> Result<(), String> {
        let (row, place) = at;
        if row >= self.table.rows.len() {
            return Ok(());
        }
        if place == 0 {
            let id = text.trim();
            if let Some(why) = self.table.id_problem(id, Some(row)) {
                return Err(why);
            }
            let was = self.table.rows[row].id.clone();
            self.change(|table| {
                id.clone_into(&mut Arc::make_mut(&mut table.rows[row]).id);
                let of = table.row_name.clone();
                let renames = [(was.clone(), id.to_string())].into();
                table.rename_named(Kind::Row, &of, &renames);
                true
            });
            self.renamed.push((was, id.to_string()));
            return Ok(());
        }
        let Some(column) = self.table.columns.get(place - 1) else {
            return Ok(());
        };
        let cell = sheet::parse_cell(column.kind, text)
            .map_err(|why| format!("\"{}\" {why}.", text.chars().take(40).collect::<String>()))?;
        self.set_cell(at, cell);
        Ok(())
    }

    /// Sets the cell at `at` (a column's, not the ID's).
    pub(super) fn set_cell(&mut self, (row, place): Place, cell: Cell) -> bool {
        self.change(|table| {
            let Some(r) = table.rows.get_mut(row) else {
                return false;
            };
            if place == 0 || r.cells.get(place - 1) == Some(&cell) {
                return false;
            }
            Arc::make_mut(r).cells[place - 1] = cell;
            true
        })
    }

    /// Empties the cells in the block picked (IDs stay: a row needs one).
    pub(super) fn clear(&mut self) -> bool {
        let Some((rows, places)) = self.block() else {
            return false;
        };
        self.change(|table| {
            for r in rows.clone() {
                let Some(row) = table.rows.get_mut(r) else {
                    continue;
                };
                for p in places.clone().filter(|p| *p > 0) {
                    let Some(column) = table.columns.get(p - 1) else {
                        continue;
                    };
                    let empty = column.kind.empty();
                    if row.cells[p - 1] != empty {
                        Arc::make_mut(row).cells[p - 1] = empty;
                    }
                }
            }
            true
        })
    }

    /// The block picked as the text a spreadsheet pastes.
    pub(super) fn copy(&self) -> Option<String> {
        let (rows, places) = self.block()?;
        Some(sheet::copy(&self.table, rows, places))
    }

    /// Pastes a spreadsheet's `text` with its top left at the cursor, as
    /// one undo step; what couldn't be taken is in [`Self::said`].
    pub(super) fn paste(&mut self, text: &str) -> bool {
        let Some((row, place)) = self
            .cursor
            .or((self.table.rows.is_empty()).then_some((0, 0)))
        else {
            return false;
        };
        let mut said = Vec::new();
        let changed = self.change(|table| {
            let (notes, _) = sheet::paste(table, row, place, text);
            said = notes;
            true
        });
        self.said = said;
        changed
    }

    /// Takes CSV `text` in (rows matched by ID, columns by name), as one
    /// undo step; or why it can't be read.
    pub(super) fn import_csv(&mut self, text: &str) -> Result<sheet::Imported, String> {
        let mut done = Err(String::new());
        self.change(|table| {
            done = sheet::import_csv(table, text);
            done.is_ok()
        });
        if let Ok(done) = &done {
            self.said.clone_from(&done.notes);
        }
        done
    }

    /// Puts the cursor on `at` alone.
    pub(super) fn pick(&mut self, at: Place) {
        self.cursor = Some(at);
        self.anchor = None;
        self.reveal = true;
    }

    /// Moves the cursor `rows` down and `places` right among the rows
    /// shown, keeping within them; with `extend`, the block grows from
    /// where it was.
    pub(super) fn step(&mut self, rows: isize, places: isize, extend: bool) {
        let max_place = self.places() - 1;
        let shown = self.shown().to_vec();
        if shown.is_empty() {
            return;
        }
        let (row, place) = self.cursor.unwrap_or((shown[0], 0));
        let at = shown.iter().position(|r| *r == row).unwrap_or(0);
        let at = at.saturating_add_signed(rows).min(shown.len() - 1);
        let place = place.saturating_add_signed(places).min(max_place);
        if extend {
            self.anchor = self.anchor.or(self.cursor);
        } else {
            self.anchor = None;
        }
        self.cursor = Some((shown[at], place));
        self.reveal = true;
    }

    /// Starts typing in the cursor's cell: with its text, or with `first`
    /// (a key typed over it).
    pub(super) fn start_typing(&mut self, first: Option<String>) {
        let Some(at) = self.cursor else {
            return;
        };
        let text = first.unwrap_or_else(|| self.text_at(at));
        self.typing = Some(Typing {
            at,
            text,
            focused: false,
            fits: None,
        });
    }

    /// The text of the cell at `at`, as typed.
    pub(super) fn text_at(&self, (row, place): Place) -> String {
        let Some(r) = self.table.rows.get(row) else {
            return String::new();
        };
        match place {
            0 => r.id.clone(),
            p => r.cells.get(p - 1).map(sheet::cell_text).unwrap_or_default(),
        }
    }

    /// Keeps what's typed in the cell; or why it can't be (typing goes
    /// on).
    pub(super) fn confirm(&mut self) -> Result<(), String> {
        let Some(typing) = self.typing.clone() else {
            return Ok(());
        };
        let text = match &typing.fits {
            _ if typing.text.trim().is_empty() || typing.text == self.text_at(typing.at) => {
                typing.text.as_str()
            }
            Some(Some(name)) => name,
            Some(None) => {
                return Err(format!(
                    "Nothing there is called {}: choose from the list.",
                    typing.text.trim()
                ));
            }
            None => typing.text.as_str(),
        };
        self.set_text(typing.at, text)?;
        self.typing = None;
        Ok(())
    }
}

impl OpenTable {
    /// The kind of the cell at `at`; none for an ID.
    fn kind_at(&self, (_, place): Place) -> Option<Kind> {
        let column = place.checked_sub(1)?;
        self.table.columns.get(column).map(|c| c.kind)
    }

    fn is_yes_or_no(&self, at: Place) -> bool {
        self.kind_at(at) == Some(Kind::YesNo)
    }

    /// A click on the cell at `at`: a yes or no's box (`on_tick`) turns
    /// over, a sound's icon plays it, and a cell naming a thing opens what
    /// it can be.
    fn click_on(&mut self, at: Place, on_tick: bool, out: &mut Out) {
        match self.kind_at(at) {
            Some(Kind::YesNo) if on_tick => out.changed |= self.turn_over(),
            Some(Kind::Sound) if on_tick && !self.text_at(at).is_empty() => {
                out.hear = Some(self.text_at(at));
            }
            Some(kind) if kind.names_things() => self.start_typing(None),
            _ => {}
        }
    }

    /// Turns every yes or no in the block over, all as the cursor's becomes;
    /// whether any changed.
    fn turn_over(&mut self) -> bool {
        let Some((row, place)) = self.cursor else {
            return false;
        };
        let now = self
            .table
            .rows
            .get(row)
            .and_then(|r| r.cells.get(place.checked_sub(1)?));
        let Some(Cell::YesNo(now)) = now.cloned() else {
            return false;
        };
        let Some((rows, places)) = self.block() else {
            return false;
        };
        self.change(|table| {
            for row in table
                .rows
                .iter_mut()
                .skip(*rows.start())
                .take(rows.clone().count())
            {
                for cell in places.clone().filter_map(|p| p.checked_sub(1)) {
                    if let Some(Cell::YesNo(yes)) = Arc::make_mut(row).cells.get_mut(cell) {
                        *yes = !now;
                    }
                }
            }
            true
        })
    }
}

/// The rows of `table` holding `search` in any cell (any capitals), in
/// the file's order or sorted by `sort` (rows that are equal keep their
/// order).
fn shown_rows(table: &Table, search: &str, sort: Option<Sort>) -> Vec<usize> {
    let words = search.trim().to_lowercase();
    let mut shown: Vec<usize> = (0..table.rows.len())
        .filter(|&r| {
            words.is_empty() || {
                let row = &table.rows[r];
                row.id.to_lowercase().contains(&words)
                    || row
                        .cells
                        .iter()
                        .any(|c| sheet::cell_text(c).to_lowercase().contains(&words))
            }
        })
        .collect();
    if let Some(Sort { place, rising }) = sort {
        shown.sort_by(|&a, &b| {
            let (a, b) = (&table.rows[a], &table.rows[b]);
            let order = match place {
                0 => a.id.to_lowercase().cmp(&b.id.to_lowercase()),
                p => compare(&a.cells[p - 1], &b.cells[p - 1]),
            };
            if rising { order } else { order.reverse() }
        });
    }
    shown
}

/// How two cells of one column sort: numbers by size, the rest by text.
fn compare(a: &Cell, b: &Cell) -> std::cmp::Ordering {
    match (a, b) {
        (Cell::Whole(x), Cell::Whole(y)) => x.cmp(y),
        (Cell::Number(x), Cell::Number(y)) => x.total_cmp(y),
        (Cell::YesNo(x), Cell::YesNo(y)) => x.cmp(y),
        _ => sheet::cell_text(a)
            .to_lowercase()
            .cmp(&sheet::cell_text(b).to_lowercase()),
    }
}

/// What a frame of the tab asks for afterwards.
#[derive(Debug, Default)]
struct Out {
    /// The table changed: save it.
    changed: bool,
    /// Something to say in the Console (why a typed value wasn't kept).
    said: Option<String>,
    /// Import CSV was pressed.
    import: bool,
    /// Export CSV was pressed.
    export: bool,
    /// A sound's name to play.
    hear: Option<String>,
}

/// The grid's own name: holding the keyboard, the keys are the grid's.
pub(super) fn grid_id() -> egui::Id {
    egui::Id::new("table grid cells")
}

/// The CSV file beside a table: `items.csv` beside `items.ctable`.
pub(super) fn csv_path(path: &str) -> String {
    let stem = path
        .strip_suffix(&format!(".{}", tables::EXTENSION))
        .unwrap_or(path);
    format!("{stem}.csv")
}

impl Editor {
    /// The table in front, if a table's tab is.
    pub(super) fn front_table_mut(&mut self) -> Option<&mut OpenTable> {
        let at = self.front_table()?;
        self.tables.get_mut(at)
    }

    /// Opens the table at `path` on a tab of its own, in front, or brings
    /// its tab forward if it's open.
    pub(super) fn open_table(&mut self, path: &str) {
        if let Some(at) = self.tables.iter().position(|t| t.path == path) {
            self.in_front = Front::Table(at);
            return;
        }
        let Some(library) = &self.library else {
            return;
        };
        let Some(entry) = library.at(path) else {
            return;
        };
        let full = library.full_path(entry);
        let opened = crate::files::read_text(&full, tables::MAX_BYTES).and_then(|text| {
            tables::read(&text)
                .map(|t| (t, text))
                .map_err(|e| e.to_string())
        });
        match opened {
            Ok((table, text)) => {
                self.tables.push(OpenTable::new(path, table, text));
                self.in_front = Front::Table(self.tables.len() - 1);
            }
            Err(why) => self.message = Some(format!("Couldn't open {}: {why}", entry.name())),
        }
    }

    /// Makes a table file in the folder asked for (`Table.ctable`,
    /// or `Table 2.ctable` if that's taken), with one words column and one
    /// row, each row a Row, and opens it.
    pub(super) fn new_table_file(&mut self, stem: &str) {
        let folder = self.new_file_folder();
        let Some(library) = &mut self.library else {
            return;
        };
        let extension = tables::EXTENSION;
        let name = format!("{stem}.{extension}");
        let full = library.root().join(&folder).join(&name);
        let mut table = Table::starting("rows");
        table.row_name = "Row".to_string();
        Arc::make_mut(&mut table.rows[0]).id = "Row".to_string();
        if let Err(why) = crate::files::write_whole(&full, tables::write(&table)) {
            self.message = Some(format!("Couldn't make {name}: {why}"));
            return;
        }
        library.rescan();
        let path = if folder.is_empty() {
            name.clone()
        } else {
            format!("{folder}/{name}")
        };
        self.message = Some(format!("Made {name}"));
        self.open_table(&path);
    }

    /// Takes in changes made to open tables outside the editor; a table
    /// whose file is gone closes, saying so.
    pub(super) fn follow_table_files(&mut self) {
        let Some(library) = &self.library else {
            return;
        };
        let mut gone = Vec::new();
        for (at, open) in self.tables.iter_mut().enumerate() {
            // Asked of the disk, not the Library: a look at the folder that
            // started before a new table was made doesn't list it yet.
            let full = library.root().join(&open.path);
            if !full.is_file() {
                gone.push(at);
                continue;
            }
            let Ok(text) = crate::files::read_text(&full, tables::MAX_BYTES) else {
                continue;
            };
            if text != open.written
                && let Ok(table) = tables::read(&text)
            {
                open.taken_in(table, text);
                self.message = Some(format!("{} changed outside, taken in", open.name()));
            }
        }
        for at in gone.into_iter().rev() {
            let name = self.tables[at].name().to_string();
            self.message = Some(format!("{name} is gone"));
            self.close_table(at);
        }
    }

    /// Follows open tables whose file or folder moved from `from` to `to`
    /// (places in the Library).
    pub(super) fn follow_table_move(&mut self, from: &str, to: &str) {
        for table in &mut self.tables {
            table.moved(from, to);
        }
        // The pages open on a file follow it too, so they save where it is.
        if let Some(page) = &mut self.clips_page {
            follow_path(&mut page.path, from, to);
        }
        if let Some(page) = &mut self.skeleton_page {
            page.moved(from, to);
        }
        self.stops.moved(from, to);
        self.effects.moved(from, to);
        self.sound_page.moved(from, to);
        self.sounds.moved(from, to);
        self.moment_page.moved(from, to);
        self.material_page.files.moved(from, to);
        self.states_page.files.moved(from, to);
        self.model_page.files.moved(from, to);
        if let Some(page) = &mut self.conversation_page
            && follow_path(&mut page.path, from, to)
        {
            let file = page.path.rsplit('/').next().unwrap_or(&page.path);
            page.name = file.split('.').next().unwrap_or(file).to_string();
        }
        if let Some(page) = &mut self.screen_page {
            page.moved(from, to);
        }
        if let Some(page) = &mut self.tile_map_page
            && follow_path(&mut page.path, from, to)
        {
            let file = page.path.rsplit('/').next().unwrap_or(&page.path);
            page.name = file.split('.').next().unwrap_or(file).to_string();
        }
        for page in &mut self.screens_behind {
            page.moved(from, to);
        }
        for page in &mut self.conversations_behind {
            if follow_path(&mut page.path, from, to) {
                let file = page.path.rsplit('/').next().unwrap_or(&page.path);
                page.name = file.split('.').next().unwrap_or(file).to_string();
            }
        }
    }

    /// Closes the table on tab `at` (it's saved already).
    pub(super) fn close_table(&mut self, at: usize) {
        if at >= self.tables.len() {
            return;
        }
        self.tables.remove(at);
        match self.in_front {
            Front::Table(front) if front == at => self.in_front = Front::Level,
            Front::Table(front) if front > at => self.in_front = Front::Table(front - 1),
            _ => {}
        }
    }

    /// Undoes (`back`) or redoes a change to the table in front, saving
    /// it; what the status bar says.
    pub(super) fn step_table(&mut self, back: bool) -> String {
        let Some(open) = self.front_table_mut() else {
            return String::new();
        };
        let done = open.step_history(back);
        let name = open.name().to_string();
        if done {
            open.unsaved = true;
        }
        super::steps::said(done, back, &name)
    }

    /// Saves the table in front as it is now; whether it's saved.
    pub(super) fn save_front_table(&mut self) -> bool {
        let (Some(at), Some(library)) = (self.front_table(), &self.library) else {
            return false;
        };
        let Some(open) = self.tables.get_mut(at) else {
            return false;
        };
        let text = tables::write(&open.table);
        let full = library.root().join(&open.path);
        let saved = crate::files::write_whole(&full, &text);
        match saved {
            Ok(()) => {
                let (was, renames) = open.renames();
                let now = open.table.row_name.clone();
                open.written = text;
                open.unsaved = false;
                let path = open.path.clone();
                if was != now || !renames.is_empty() {
                    self.follow_in_tables(Some(&path), &|table| {
                        let whose = table.rename_whose(&was, &now);
                        table.rename_named(Kind::Row, &now, &renames) || whose
                    });
                }
                true
            }
            Err(why) => {
                self.message = Some(format!("Couldn't save {}: {why}", open.name()));
                false
            }
        }
    }

    /// Marks the table in front as having changes not saved.
    fn front_table_changed(&mut self) {
        if let Some(open) = self.front_table_mut() {
            open.unsaved = true;
        }
    }

    /// Draws the table in front over `area`, the centre under its tabs.
    pub(super) fn table_page(&mut self, ui: &mut Ui, area: Rect) {
        self.find_table_things(ui.ctx());
        let things = std::mem::take(&mut self.table_things);
        self.table_page_with(ui, area, &things);
        // Something changed in it may have it looked for again.
        if !self.table_things.looks_again() {
            self.table_things = things;
        }
    }

    /// [`Self::table_page`], its cells naming the game's `things`.
    fn table_page_with(&mut self, ui: &mut Ui, area: Rect, things: &TableThings) {
        let Some(open) = self.front_table_mut() else {
            return;
        };
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let inner = area.shrink(size::ROW_PAD);
        let mut out = Out::default();
        let bar_rect = Rect::from_min_size(inner.min, vec2(inner.width(), size::PAGE_BUTTON_H));
        let mut bar_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(bar_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        bar(&mut bar_ui, open, &things.tables, &mut out);
        let note = Rect::from_min_max(pos2(inner.left(), inner.bottom() - NOTE_H), inner.max);
        let grid_rect = Rect::from_min_max(
            pos2(inner.left(), bar_rect.bottom() + size::GAP + 4.0),
            pos2(inner.right(), note.top() - size::GAP - 4.0),
        );
        let mut grid_ui = ui.new_child(egui::UiBuilder::new().max_rect(grid_rect));
        grid_ui.set_clip_rect(grid_rect.intersect(ui.clip_rect()));
        grid(&mut grid_ui, open, things, &mut out);
        how_code_reads(ui, note, &open.table);
        let said = std::mem::take(&mut open.said);
        let path = open.path.clone();
        if let Some(why) = out.said {
            self.message = Some(why);
        }
        for words in said {
            self.console.add(Level::Warning, &words);
        }
        if out.changed {
            self.front_table_changed();
        }
        if let Some(file) = out.hear.and_then(|name| things.sounds.get(&name)) {
            self.play_sound_file(file);
        }
        if out.export {
            self.export_csv(&path);
        }
        if out.import {
            self.import_csv(&path);
        }
    }

    /// The table's settings in the Properties slot, where everything else is
    /// edited: what each row is (game code's name for a row), and the
    /// cursor's column, its name and what it holds.
    pub(super) fn table_properties(&mut self, ui: &mut Ui, area: Rect) {
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let tables = self.table_things.tables.clone();
        let Some(open) = self.front_table_mut() else {
            return;
        };
        let column = open
            .cursor
            .and_then(|(_, c)| c.checked_sub(1))
            .filter(|c| *c < open.table.columns.len());
        let quiet = column.map_or_else(
            || "The table".to_string(),
            |c| open.table.columns[c].name.clone(),
        );
        let head = crate::ui::frame::column_head(ui, area, "Properties", &quiet, "");
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(head.shrink(size::CARD_GAP)));
        let mut out = Out::default();
        egui::ScrollArea::vertical()
            .id_salt("table settings")
            .auto_shrink([false, false])
            .show(&mut side, |ui| {
                ui.spacing_mut().item_spacing.y = size::CARD_GAP;
                fields::card(ui, "Table", |ui| {
                    fields::row(ui, "Each row is a", |ui| {
                        row_name_box(ui, open, &mut out);
                    });
                });
                if let Some(c) = column {
                    fields::card(ui, "Column", |ui| {
                        fields::row(ui, "Name", |ui| column_name_box(ui, open, c, &mut out));
                        fields::row(ui, "Holds", |ui| {
                            let now = &open.table.columns[c];
                            let kinds = kinds_with_rows(&tables, now);
                            let holds: Vec<String> = kinds
                                .iter()
                                .map(|(kind, of)| match kind {
                                    Kind::Row => format!("Rows of {of}"),
                                    kind => capitalised(plural(*kind)),
                                })
                                .collect();
                            let holds: Vec<&str> = holds.iter().map(String::as_str).collect();
                            let mut chosen = kinds
                                .iter()
                                .position(|(k, of)| *k == now.kind && *of == now.of)
                                .unwrap_or(0);
                            if fields::dropdown(
                                ui,
                                "What it holds",
                                &mut chosen,
                                &holds,
                                f32::INFINITY,
                            ) && let Some((kind, of)) = kinds.get(chosen)
                            {
                                out.changed |= open.set_kind(c, *kind, of);
                            }
                        });
                    });
                }
            });
        if let Some(why) = out.said {
            self.message = Some(why);
        }
        if out.changed {
            self.front_table_changed();
        }
    }

    /// Writes the table in front as CSV beside it, saying where.
    fn export_csv(&mut self, path: &str) {
        let (Some(library), Some(at)) = (&self.library, self.front_table()) else {
            return;
        };
        let csv = csv_path(path);
        let text = sheet::to_csv(&self.tables[at].table);
        self.message = Some(
            match crate::files::write_whole(&library.root().join(&csv), text) {
                Ok(()) => format!("Exported {csv}"),
                Err(why) => format!("Couldn't export {csv}: {why}"),
            },
        );
    }

    /// Reads the CSV beside the table in front into it, as one undo step,
    /// saying what it did.
    fn import_csv(&mut self, path: &str) {
        let (Some(library), Some(at)) = (&self.library, self.front_table()) else {
            return;
        };
        let csv = csv_path(path);
        let text = match crate::files::read_text(&library.root().join(&csv), sheet::MAX_BYTES) {
            Ok(text) => text,
            Err(why) => {
                self.message = Some(format!(
                    "Couldn't import {csv}: {why}. Export first, or save a spreadsheet there as CSV."
                ));
                return;
            }
        };
        let open = &mut self.tables[at];
        match open.import_csv(&text) {
            Ok(done) => {
                let said = std::mem::take(&mut open.said);
                self.message = Some(format!(
                    "Imported {csv}: {} rows added, {} changed, {} columns added",
                    done.added, done.changed, done.columns
                ));
                for words in said {
                    self.console.add(Level::Warning, &words);
                }
                self.front_table_changed();
            }
            Err(why) => self.message = Some(format!("Couldn't import {csv}: {why}")),
        }
    }
}

/// The bar over the grid: + Row, + Column, the search, what each row is,
/// and at the right the row count and CSV in and out.
fn bar(ui: &mut Ui, open: &mut OpenTable, tables: &[String], out: &mut Out) {
    ui.spacing_mut().item_spacing.x = size::GAP + 2.0;
    if widgets::primary(ui, "+ Row").clicked() {
        match open.add_row() {
            Ok(()) => out.changed = true,
            Err(why) => out.said = Some(why),
        }
    }
    let column = widgets::menu_button(ui, "+ Column");
    // Its name first (a free one if left empty), then what it holds; a
    // click into the name box keeps the menu open.
    egui::Popup::menu(&column)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_width(size::FILE_MENU_W);
            let key = egui::Id::new(("new column name", open.path.clone()));
            let mut name: String = ui.memory(|m| m.data.get_temp(key)).unwrap_or_default();
            fields::text_box(ui, "The new column's name", &mut name, "Name: price", 180.0);
            let why = (!name.trim().is_empty())
                .then(|| open.table.column_problem(name.trim(), None))
                .flatten();
            if let Some(why) = &why {
                fields::tip_line_in(ui, why, colour::ERROR);
            }
            widgets::menu_line(ui);
            let picked = ui
                .add_enabled_ui(why.is_none(), |ui| {
                    kind_rows(ui, tables, None, |kind| match kind {
                        Kind::Whole | Kind::Number => capitalised(plural(kind)),
                        _ => capitalised(kind.label()),
                    })
                })
                .inner;
            if let Some((kind, of)) = picked {
                match open.add_column(kind, &of, &name) {
                    Ok(()) => out.changed = true,
                    Err(why) => out.said = Some(why),
                }
                name.clear();
                ui.close();
            }
            ui.memory_mut(|m| m.data.insert_temp(key, name));
        });
    fields::search_box(ui, "Search the table", &mut open.search, "Search", 200.0);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if widgets::plain(ui, "Export CSV").clicked() {
            out.export = true;
        }
        if widgets::plain(ui, "Import CSV").clicked() {
            out.import = true;
        }
        let count = open.shown().len();
        let all = open.table.rows.len();
        let words = match (count == all, all) {
            (true, 1) => "1 row".to_string(),
            (true, _) => format!("{all} rows"),
            (false, _) => format!("{count} of {all} rows"),
        };
        ui.add_space(size::GAP);
        widgets::label(ui, &words, text::row(), colour::TEXT_META);
    });
}

/// Every kind a column can hold, and for rows, each table's, `now` among
/// them even if its table is gone.
fn kinds_with_rows(tables: &[String], now: &Column) -> Vec<(Kind, String)> {
    let mut rows = tables.to_vec();
    if now.kind == Kind::Row && !rows.contains(&now.of) {
        rows.push(now.of.clone());
    }
    Kind::ALL
        .into_iter()
        .flat_map(|kind| match kind {
            Kind::Row => rows.iter().map(|of| (kind, of.clone())).collect(),
            kind => vec![(kind, String::new())],
        })
        .collect()
}

/// A menu's rows of what a column can hold, each as `label` says, the rows of
/// each of `tables` under one of their own; what `now` holds is greyed. The
/// kind clicked, and whose rows.
fn kind_rows(
    ui: &mut Ui,
    tables: &[String],
    now: Option<&Column>,
    label: impl Fn(Kind) -> String,
) -> Option<(Kind, String)> {
    let is_now = |kind: Kind, of: &str| now.is_some_and(|c| c.kind == kind && c.of == of);
    let mut picked = None;
    for kind in Kind::ALL {
        if kind == Kind::Row {
            widgets::menu_line(ui);
            let row = widgets::menu_row(ui, &label(kind), "›");
            egui::containers::menu::SubMenu::new().show(ui, &row, |ui| {
                ui.set_width(size::FILE_MENU_W * 0.7);
                for of in tables {
                    let row =
                        ui.add_enabled_ui(!is_now(kind, of), |ui| widgets::menu_row(ui, of, ""));
                    if row.inner.clicked() {
                        picked = Some((kind, of.clone()));
                    }
                }
            });
            continue;
        }
        let row = ui.add_enabled_ui(!is_now(kind, ""), |ui| {
            widgets::menu_row(ui, &label(kind), "")
        });
        if row.inner.clicked() {
            picked = Some((kind, String::new()));
        }
    }
    picked
}

/// The note under the grid: how game code reads the table, with its own
/// names.
fn how_code_reads(ui: &Ui, rect: Rect, table: &Table) {
    let row = table.rows.first().map_or("Apple", |r| r.id.as_str());
    let example = match table.columns.first() {
        Some(c) => format!("{}.{row}.{}", table.row_name, c.name),
        None => format!("{}.{row}", table.row_name),
    };
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        CornerRadius::same(size::radius::CONTROL),
        mix(colour::WARNING, colour::PANEL, 0.08),
    );
    painter.rect_filled(
        Rect::from_min_size(rect.min, vec2(3.0, rect.height())),
        CornerRadius::ZERO,
        colour::WARNING,
    );
    let galley = painter.layout_job({
        let mut job = egui::text::LayoutJob::default();
        let plain = egui::TextFormat::simple(text::row(), colour::TEXT_BODY);
        let code = egui::TextFormat::simple(text::mono(), colour::TEXT_PRIMARY);
        job.append("Game code reads it by name: ", 0.0, plain.clone());
        job.append(&example, 0.0, code);
        job.append(
            ". A misspelt row or column is a mistake before the game runs.",
            0.0,
            plain,
        );
        job
    });
    let clip = painter.with_clip_rect(rect);
    clip.galley(
        pos2(rect.min.x + 14.0, rect.center().y - galley.size().y / 2.0),
        galley,
        colour::TEXT_BODY,
    );
}

/// A column's width, by what it holds.
fn width_of(kind: Kind) -> f32 {
    match kind {
        Kind::Whole | Kind::Number => 130.0,
        Kind::YesNo => 150.0,
        Kind::Words => 260.0,
        _ => 180.0,
    }
}

/// Each place's left edge and width in the grid (0 is the IDs): its own
/// width, or as dragged (`widths`).
fn places_of(table: &Table, widths: &std::collections::HashMap<usize, f32>) -> Vec<(f32, f32)> {
    let mut x = 0.0;
    let mut out = Vec::with_capacity(table.columns.len() + 1);
    let own = std::iter::once(ID_W).chain(table.columns.iter().map(|c| width_of(c.kind)));
    for (place, w) in own.enumerate() {
        let w = widths.get(&place).copied().unwrap_or(w);
        out.push((x, w));
        x += w;
    }
    out
}

/// What a drag starting at grid point `at` (from the grid's corner) holds:
/// a heading's right edge resizes its column, a column's heading moves it,
/// a picked row's ID moves the row (only while the rows show in the
/// file's own order, all of them).
fn held_at(
    open: &OpenTable,
    places: &[(f32, f32)],
    shown: &[usize],
    at: egui::Vec2,
) -> Option<Held> {
    let place = places.iter().position(|(x, w)| at.x >= *x && at.x < x + w);
    if at.y < HEAD_H {
        if let Some(edge) = places
            .iter()
            .position(|(x, w)| (at.x - (x + w)).abs() <= EDGE_REACH)
        {
            return Some(Held::Edge(edge, places[edge].1));
        }
        return place.filter(|p| *p > 0).map(Held::Column);
    }
    let own_order = open.sort.is_none() && open.search.trim().is_empty();
    if place != Some(0) || !own_order {
        return None;
    }
    // Only a row whose ID is picked moves: a drag from another picks rows,
    // as a drag over cells does.
    let index = ((at.y - HEAD_H) / ROW_H).floor() as usize;
    shown
        .get(index)
        .filter(|row| open.cursor == Some((**row, 0)))
        .map(|row| Held::Row(*row))
}

/// How near a heading's edge a press must be to resize its column.
const EDGE_REACH: f32 = 4.0;

/// Drags by headings and IDs: an edge resizes its column, a heading
/// moves its column, an ID moves its row; a line shows where it would
/// land. Whether a drag is held, so the cells don't take it too.
fn head_drags(
    ui: &mut Ui,
    open: &mut OpenTable,
    shown: &[usize],
    places: &[(f32, f32)],
    origin: Pos2,
    response: &Response,
    out: &mut Out,
) -> bool {
    let top = ui.clip_rect().min.y;
    // Headings are held at the top of the view; rows scroll.
    let local = |p: Pos2| {
        let y = if p.y <= top + HEAD_H {
            p.y - top
        } else {
            p.y - origin.y
        };
        vec2(p.x - origin.x, y)
    };
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(at) = ui.input(|i| i.pointer.press_origin())
    {
        open.held = held_at(open, places, shown, local(at));
    }
    // The pointer's look over an edge, or while one's held.
    if let Some(at) = response.hover_pos()
        && open.held.is_none()
        && matches!(
            held_at(open, places, shown, local(at)),
            Some(Held::Edge(..))
        )
    {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    let Some(held) = open.held else {
        return false;
    };
    let pointer = ui.input(|i| i.pointer.latest_pos());
    let painter = ui.painter();
    let line = egui::Stroke::new(2.0, colour::ACCENT);
    match held {
        Held::Edge(place, from_w) => {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            if let (Some(now), Some(start)) = (pointer, ui.input(|i| i.pointer.press_origin())) {
                let w = (from_w + now.x - start.x).clamp(DRAGGED_WIDTH.0, DRAGGED_WIDTH.1);
                open.widths.insert(place, w.round());
            }
        }
        Held::Column(_) => {
            if let Some(now) = pointer {
                let to = column_drop(places, now.x - origin.x);
                let x = origin.x
                    + places
                        .get(to)
                        .map_or_else(|| places.last().map_or(0.0, |(x, w)| x + w), |(x, _)| *x);
                painter.vline(x, top..=top + HEAD_H, line);
            }
        }
        Held::Row(_) => {
            if let Some(now) = pointer {
                let to = row_drop(shown.len(), now.y - origin.y);
                let y = origin.y + HEAD_H + to as f32 * ROW_H;
                let right = origin.x + places.last().map_or(ID_W, |(x, w)| x + w);
                painter.hline(origin.x..=right, y, line);
            }
        }
    }
    if response.drag_stopped() {
        open.held = None;
        if let Some(now) = response.interact_pointer_pos().or(pointer) {
            match held {
                Held::Column(place) => {
                    let to = column_drop(places, now.x - origin.x);
                    // Places count the IDs first; columns from 0.
                    let (from, to) = (place - 1, to.max(1) - 1);
                    let to = if to > from { to - 1 } else { to };
                    out.changed |= open.move_column(from, to.min(open.table.columns.len() - 1));
                }
                Held::Row(row) => {
                    let to = row_drop(shown.len(), now.y - origin.y);
                    let to = if to > row { to - 1 } else { to };
                    out.changed |=
                        open.move_row(row, to.min(open.table.rows.len().saturating_sub(1)));
                }
                Held::Edge(..) => {}
            }
        }
    }
    true
}

/// The place a column dragged to `x` (from the grid's left) goes before:
/// the first whose middle is past it (1 at least: the IDs stay first).
fn column_drop(places: &[(f32, f32)], x: f32) -> usize {
    places
        .iter()
        .position(|(l, w)| x < l + w / 2.0)
        .unwrap_or(places.len())
        .max(1)
}

/// The row a row dragged to `y` (from the grid's top) goes before, among
/// `count`.
fn row_drop(count: usize, y: f32) -> usize {
    (((y - HEAD_H) / ROW_H).round().max(0.0) as usize).min(count)
}

/// The grid: headings held at the top, the rows in view drawn, the keys.
fn grid(ui: &mut Ui, open: &mut OpenTable, things: &TableThings, out: &mut Out) {
    let places = places_of(&open.table, &open.widths);
    let width = places.last().map_or(ID_W, |(x, w)| x + w);
    let shown = open.shown().to_vec();
    let height = HEAD_H + shown.len() as f32 * ROW_H;
    // The box typed in has the keyboard, so the keys are the grid's
    // while typing wherever the pointer is.
    // While a menu is open, its keys are its own (Esc closes it).
    let keys_here = ui.memory(|m| m.has_focus(grid_id())) && !egui::Popup::is_any_open(ui.ctx());
    if open.typing.is_some() {
        typing_keys(ui, open, out);
    } else if keys_here {
        keys(ui, open, &shown, out);
    }
    let reveal = std::mem::take(&mut open.reveal);
    egui::ScrollArea::both()
        .id_salt(("table grid", open.path.clone()))
        .auto_shrink(false)
        .show_viewport(ui, |ui, view| {
            let (full, _) =
                ui.allocate_exact_size(vec2(width.max(view.width()), height), Sense::hover());
            let response = ui.interact(full, grid_id(), Sense::click_and_drag());
            // The grid keeps the keys once clicked: Tab and the arrows move
            // its cursor rather than to another field.
            if response.clicked() || response.drag_started() || response.secondary_clicked() {
                response.request_focus();
            }
            if response.has_focus() {
                ui.memory_mut(|m| {
                    m.set_focus_lock_filter(
                        grid_id(),
                        egui::EventFilter {
                            tab: true,
                            horizontal_arrows: true,
                            vertical_arrows: true,
                            escape: true,
                        },
                    );
                });
            }
            let origin = full.min;
            let cell_rect = |at: usize, place: usize| {
                let (x, w) = places[place];
                Rect::from_min_size(origin + vec2(x, HEAD_H + at as f32 * ROW_H), vec2(w, ROW_H))
            };
            if reveal
                && let Some((row, place)) = open.cursor
                && let Some(at) = shown.iter().position(|r| *r == row)
            {
                let mut r = cell_rect(at, place);
                r.min.y -= HEAD_H;
                ui.scroll_to_rect(r, None);
            }
            let first = ((view.min.y - HEAD_H) / ROW_H).floor().max(0.0) as usize;
            let last =
                (((view.max.y - HEAD_H) / ROW_H).ceil().max(0.0) as usize + 1).min(shown.len());
            let painter = ui.painter().clone();
            for (at, &row) in shown.iter().enumerate().take(last).skip(first) {
                draw_row(&painter, open, things, row, at, &places, origin);
            }
            if shown.is_empty() {
                let words = if open.table.rows.is_empty() {
                    "No rows yet: + Row adds one."
                } else {
                    "No row holds what's searched for."
                };
                painter.text(
                    origin + vec2(12.0, HEAD_H + ROW_H / 2.0),
                    Align2::LEFT_CENTER,
                    words,
                    text::row(),
                    colour::TEXT_META,
                );
            }
            heads(
                ui,
                open,
                &things.tables,
                &places,
                origin,
                view,
                &response,
                out,
            );
            if !head_drags(ui, open, &shown, &places, origin, &response, out) {
                click(ui, open, &shown, &places, origin, &response, out);
            }
            typing_box(ui, open, &shown, &cell_rect, things, out);
        });
}

/// One row's cells at its place among those shown (`at`).
fn draw_row(
    painter: &egui::Painter,
    open: &OpenTable,
    things: &TableThings,
    row: usize,
    at: usize,
    places: &[(f32, f32)],
    origin: Pos2,
) {
    let Some(r) = open.table.rows.get(row) else {
        return;
    };
    let y = origin.y + HEAD_H + at as f32 * ROW_H;
    let cursor_row = open.cursor.is_some_and(|(c, _)| c == row);
    for (place, &(x, w)) in places.iter().enumerate() {
        let rect = Rect::from_min_size(pos2(origin.x + x, y), vec2(w, ROW_H));
        let fill = if open.picked((row, place)) && open.anchor.is_some() {
            colour::SELECT_ROW
        } else if place == 0 {
            colour::PANEL
        } else {
            colour::CARD
        };
        painter.rect_filled(rect, CornerRadius::ZERO, fill);
        painter.rect_stroke(
            rect,
            CornerRadius::ZERO,
            Stroke::new(size::LINE, colour::LINE),
            StrokeKind::Inside,
        );
        let inner = rect.shrink2(vec2(12.0, 0.0));
        let clip = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
        if place == 0 {
            clip.text(
                inner.left_center(),
                Align2::LEFT_CENTER,
                &r.id,
                text::tab(),
                colour::TEXT_PRIMARY,
            );
            continue;
        }
        if let (Some(cell), Some(column)) =
            (r.cells.get(place - 1), open.table.columns.get(place - 1))
        {
            draw_cell(&clip, inner, column, cell, things);
            // What a click opens, on the cell the keys are on.
            if column.kind.names_things() && open.cursor == Some((row, place)) {
                let spot = Rect::from_center_size(
                    pos2(inner.max.x - 4.0, inner.center().y),
                    vec2(size::ICON_SMALL, size::ICON_SMALL),
                );
                icons::icon(&clip, spot, Icon::ChevronDown, colour::TEXT_META);
            }
        }
    }
    if cursor_row {
        let full = Rect::from_min_size(
            pos2(origin.x, y),
            vec2(places.last().map_or(0.0, |(x, w)| x + w), ROW_H),
        );
        painter.rect_stroke(
            full,
            CornerRadius::same(2),
            Stroke::new(1.5, colour::ACCENT),
            StrokeKind::Inside,
        );
        if let Some((_, place)) = open.cursor
            && let Some(&(x, w)) = places.get(place)
        {
            let cell = Rect::from_min_size(pos2(origin.x + x, y), vec2(w, ROW_H));
            painter.rect_stroke(
                cell,
                CornerRadius::same(2),
                Stroke::new(2.0, colour::ACCENT),
                StrokeKind::Inside,
            );
        }
    }
}

/// A cell's value, drawn in `inner` as its kind shows it: a thing with its
/// picture (none, quietly, for an empty one; red for one that's gone), a yes
/// or no as a tick box, words on their first line.
fn draw_cell(
    painter: &egui::Painter,
    inner: Rect,
    column: &Column,
    cell: &Cell,
    things: &TableThings,
) {
    let words = |s: &str, ink, x: f32| {
        painter.text(
            pos2(x, inner.center().y),
            Align2::LEFT_CENTER,
            s,
            text::tab(),
            ink,
        );
    };
    match cell {
        Cell::Named(_, name) if name.is_empty() => {
            words("none", colour::TEXT_FAINT, inner.min.x + SEEN + 8.0);
        }
        Cell::Named(_, name) => {
            let spot = Rect::from_center_size(
                pos2(inner.min.x + SEEN / 2.0, inner.center().y),
                vec2(SEEN, SEEN),
            );
            things.draw(painter, spot, column, name);
            let ink = if things.is_gone(column, cell) {
                colour::ERROR_TEXT
            } else {
                colour::TEXT_PRIMARY
            };
            words(name, ink, spot.max.x + 8.0);
        }
        Cell::YesNo(yes) => {
            let side = size::CHECKBOX;
            let middle = pos2(inner.min.x + side / 2.0, inner.center().y);
            let spot = Rect::from_center_size(middle, vec2(side, side));
            fields::tick_box(painter, spot, *yes, false);
        }
        Cell::Words(t) => {
            let first = t.lines().next().unwrap_or("");
            let shown = if t.contains('\n') {
                format!("{first} …")
            } else {
                first.to_string()
            };
            words(&shown, colour::TEXT_PRIMARY, inner.min.x);
        }
        Cell::Whole(_) | Cell::Number(_) => {
            words(&sheet::cell_text(cell), colour::TEXT_PRIMARY, inner.min.x);
        }
    }
}

/// The headings, held at the top of the view: a column's name and what it
/// holds; a click sorts by it (lowest first, then highest, then the
/// file's order), a right-click offers its menu.
#[allow(clippy::too_many_arguments)]
fn heads(
    ui: &mut Ui,
    open: &mut OpenTable,
    tables: &[String],
    places: &[(f32, f32)],
    origin: Pos2,
    view: Rect,
    response: &Response,
    out: &mut Out,
) {
    let painter = ui.painter();
    let top = origin.y + view.min.y;
    for (place, &(x, w)) in places.iter().enumerate() {
        let rect = Rect::from_min_size(pos2(origin.x + x, top), vec2(w, HEAD_H));
        painter.rect_filled(rect, CornerRadius::ZERO, colour::RIBBON);
        painter.rect_stroke(
            rect,
            CornerRadius::ZERO,
            Stroke::new(size::LINE, colour::STRONG_LINE),
            StrokeKind::Inside,
        );
        let (name, what) = match place {
            0 => ("ID".to_string(), String::new()),
            p => {
                let c = &open.table.columns[p - 1];
                (c.label(), c.holds().to_string())
            }
        };
        let arrow = Sort::arrow(open.sort, place);
        let clip = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
        let at = pos2(rect.min.x + 12.0, rect.center().y);
        let head = clip.text(
            at,
            Align2::LEFT_CENTER,
            format!("{name}{arrow}"),
            text::column_title(),
            colour::TEXT_LABEL,
        );
        clip.text(
            pos2(head.max.x + 6.0, at.y + 1.0),
            Align2::LEFT_CENTER,
            what,
            text::mono(),
            colour::TEXT_META,
        );
    }
    // A right-click says whose menu opens: a heading's (its column's) or a
    // row's, decided here, before either menu is drawn.
    let menu_key = egui::Id::new("table column menu");
    let pointer = response.interact_pointer_pos().or(response.hover_pos());
    let in_heads = pointer.is_some_and(|p| p.y <= top + HEAD_H);
    let place_at = |p: Pos2| {
        let local = p.x - origin.x;
        places
            .iter()
            .position(|(x, w)| local >= *x && local < x + w)
    };
    if response.secondary_clicked() {
        let column = pointer
            .filter(|_| in_heads)
            .and_then(place_at)
            .and_then(|place| place.checked_sub(1));
        ui.memory_mut(|m| match column {
            Some(column) => {
                m.data.insert_temp(menu_key, column);
            }
            None => {
                m.data.remove::<usize>(menu_key);
            }
        });
    }
    if in_heads
        && response.clicked()
        && let Some(place) = pointer.and_then(place_at)
    {
        // Lowest first, then highest first, then the file's own order.
        open.sort = Sort::clicked(open.sort, place);
    }
    if let Some(column) = ui.memory(|m| m.data.get_temp::<usize>(menu_key)) {
        column_menu(response, open, tables, column, out);
    }
}

/// The box for what each row is: kept when it lets go (Enter or a click
/// elsewhere), said when it can't be.
fn row_name_box(ui: &mut Ui, open: &mut OpenTable, out: &mut Out) {
    let key = egui::Id::new(("table row name", open.path.clone()));
    let mut name: String = ui
        .memory(|m| m.data.get_temp(key))
        .unwrap_or_else(|| open.table.row_name.clone());
    let typed = fields::text_box(ui, "What each row is", &mut name, "Item", f32::INFINITY);
    if typed.has_focus() {
        ui.memory_mut(|m| m.data.insert_temp(key, name.clone()));
    } else {
        ui.memory_mut(|m| m.data.remove::<String>(key));
    }
    if typed.lost_focus()
        && !ui.input(|i| i.key_pressed(egui::Key::Escape))
        && name != open.table.row_name
    {
        match open.set_row_name(&name) {
            Ok(()) => out.changed = true,
            Err(why) => out.said = Some(why),
        }
    }
}

/// The box for column `column`'s name: kept when it lets go, left as it
/// was with Esc, said when it can't be.
fn column_name_box(ui: &mut Ui, open: &mut OpenTable, column: usize, out: &mut Out) {
    let Some(was) = open.table.columns.get(column).map(|c| c.name.clone()) else {
        return;
    };
    let key = egui::Id::new(("table column name box", open.path.clone(), column));
    let mut name: String = ui
        .memory(|m| m.data.get_temp(key))
        .unwrap_or_else(|| was.clone());
    let typed = fields::text_box(
        ui,
        "The column's name here",
        &mut name,
        "price",
        f32::INFINITY,
    );
    if typed.has_focus() {
        ui.memory_mut(|m| m.data.insert_temp(key, name.clone()));
    } else {
        ui.memory_mut(|m| m.data.remove::<String>(key));
    }
    if typed.lost_focus() && !ui.input(|i| i.key_pressed(egui::Key::Escape)) && name != was {
        match open.rename_column(column, name.trim()) {
            Ok(()) => out.changed = true,
            Err(why) => out.said = Some(why),
        }
    }
}

/// A column's right-click menu: its name, what it holds, moving it left
/// or right, and deleting it.
fn column_menu(
    response: &Response,
    open: &mut OpenTable,
    tables: &[String],
    column: usize,
    out: &mut Out,
) {
    // A click into the name box keeps the menu open.
    egui::Popup::context_menu(response)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_width(size::FILE_MENU_W);
            let Some(c) = open.table.columns.get(column).cloned() else {
                return;
            };
            let key = egui::Id::new(("table column name", column));
            let mut name: String = ui
                .memory(|m| m.data.get_temp(key))
                .unwrap_or_else(|| c.name.clone());
            let typed = fields::text_box(ui, "The column's name", &mut name, "price", 180.0);
            ui.memory_mut(|m| m.data.insert_temp(key, name.clone()));
            // Esc leaves the name as it was.
            if typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                name = c.name.clone();
            }
            if typed.lost_focus() && name != c.name {
                match open.rename_column(column, name.trim()) {
                    Ok(()) => out.changed = true,
                    Err(why) => out.said = Some(why),
                }
                ui.memory_mut(|m| m.data.remove::<String>(key));
            }
            widgets::menu_line(ui);
            let picked = kind_rows(ui, tables, Some(&c), |kind| {
                format!("Holds {}", plural(kind))
            });
            if let Some((kind, of)) = picked {
                out.changed |= open.set_kind(column, kind, &of);
                ui.close();
            }
            widgets::menu_line(ui);
            if column > 0 && widgets::menu_row(ui, "Move left", "").clicked() {
                out.changed |= open.move_column(column, column - 1);
                ui.close();
            }
            if column + 1 < open.table.columns.len()
                && widgets::menu_row(ui, "Move right", "").clicked()
            {
                out.changed |= open.move_column(column, column + 1);
                ui.close();
            }
            if widgets::menu_row(ui, "Delete the column", "").clicked() {
                out.changed |= open.delete_column(column);
                ui.close();
            }
        });
}

/// `words` with a capital first letter, as a menu row's.
fn capitalised(words: &str) -> String {
    let mut letters = words.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

/// What a column of `kind` holds, in the plural: "whole numbers".
fn plural(kind: Kind) -> &'static str {
    match kind {
        Kind::Whole => "whole numbers",
        Kind::Number => "numbers",
        Kind::Words => "words",
        Kind::YesNo => "yes or no",
        Kind::Row => "rows of a table",
        Kind::Clip => "animations",
        Kind::Tile => "tiles",
        Kind::Piece => "pictures",
        Kind::Sound => "sounds",
        Kind::Entity => "saved entities",
        Kind::Tag => "tags",
    }
}

/// Clicks and drags on the cells: a click picks a cell (Shift: a block
/// from the cursor), a drag picks a block, a double-click types in it, a
/// right-click offers the row's menu.
fn click(
    ui: &mut Ui,
    open: &mut OpenTable,
    shown: &[usize],
    places: &[(f32, f32)],
    origin: Pos2,
    response: &Response,
    out: &mut Out,
) {
    let at = |pointer: Pos2| -> Option<Place> {
        let index = ((pointer.y - origin.y - HEAD_H) / ROW_H).floor();
        if index < 0.0 {
            return None;
        }
        let row = *shown.get(index as usize)?;
        let x = pointer.x - origin.x;
        let place = places.iter().position(|(l, w)| x >= *l && x < l + w)?;
        Some((row, place))
    };
    let menu_key = egui::Id::new("table column menu");
    let top = ui.clip_rect().min.y;
    let pointer = response.interact_pointer_pos();
    let in_cells = pointer.is_some_and(|p| p.y > top + HEAD_H);
    if in_cells && let Some(spot) = pointer.and_then(at) {
        let shift = ui.input(|i| i.modifiers.shift);
        if response.drag_started() || (response.clicked() && !shift) {
            if open.typing.as_ref().is_some_and(|t| t.at != spot) {
                match open.confirm() {
                    Ok(()) => out.changed = true,
                    Err(why) => {
                        out.said = Some(why);
                        open.typing = None;
                    }
                }
            }
            open.cursor = Some(spot);
            open.anchor = None;
        } else if response.dragged() || (response.clicked() && shift) {
            open.anchor = open.anchor.or(open.cursor);
            open.cursor = Some(spot);
        }
        if response.clicked() && !shift {
            let left = places.get(spot.1).map_or(0.0, |(x, _)| origin.x + x);
            let on_tick = pointer.is_some_and(|p| p.x < left + TICK_W);
            open.click_on(spot, on_tick, out);
        }
        if response.double_clicked() && !open.is_yes_or_no(spot) {
            open.start_typing(None);
        }
        if response.secondary_clicked() && !open.picked(spot) {
            open.cursor = Some(spot);
            open.anchor = None;
        }
    }
    if ui.memory(|m| m.data.get_temp::<usize>(menu_key).is_none()) {
        row_menu(response, open, out);
    }
}

/// A row's right-click menu: a row below, move, copy, clear, delete.
fn row_menu(response: &Response, open: &mut OpenTable, out: &mut Out) {
    egui::Popup::context_menu(response).show(|ui| {
        ui.set_min_width(size::FILE_MENU_W);
        let Some((row, _)) = open.cursor else {
            return;
        };
        let rows = open.block().map_or(row..=row, |(r, _)| r);
        if widgets::menu_row(ui, "Add a row below", "").clicked() {
            match open.add_row() {
                Ok(()) => out.changed = true,
                Err(why) => out.said = Some(why),
            }
            ui.close();
        }
        if row > 0 && widgets::menu_row(ui, "Move up", "").clicked() {
            out.changed |= open.move_row(row, row - 1);
            ui.close();
        }
        if row + 1 < open.table.rows.len() && widgets::menu_row(ui, "Move down", "").clicked() {
            out.changed |= open.move_row(row, row + 1);
            ui.close();
        }
        widgets::menu_line(ui);
        if widgets::menu_row(ui, "Copy", "Ctrl + C").clicked() {
            if let Some(text) = open.copy() {
                ui.ctx().copy_text(text);
            }
            ui.close();
        }
        if widgets::menu_row(ui, "Clear", "Delete").clicked() {
            out.changed |= open.clear();
            ui.close();
        }
        let label = if rows.start() == rows.end() {
            "Delete the row".to_string()
        } else {
            format!("Delete {} rows", rows.end() - rows.start() + 1)
        };
        if widgets::menu_row(ui, &label, "").clicked() {
            out.changed |= open.delete_rows(rows);
            ui.close();
        }
    });
}

/// The box typed in over the cell being typed in; for a cell naming one of
/// the game's `things`, a list under it of those that fit what's typed.
fn typing_box(
    ui: &mut Ui,
    open: &mut OpenTable,
    shown: &[usize],
    cell_rect: &dyn Fn(usize, usize) -> Rect,
    things: &TableThings,
    out: &mut Out,
) {
    let Some(Typing { at, .. }) = open.typing.clone() else {
        return;
    };
    let Some(index) = shown.iter().position(|r| *r == at.0) else {
        open.typing = None;
        return;
    };
    let rect = cell_rect(index, at.1);
    let column =
        at.1.checked_sub(1)
            .and_then(|c| open.table.columns.get(c))
            .filter(|c| c.kind.names_things())
            .cloned();
    let kept = open.text_at(at);
    let Some(mut typing) = open.typing.take() else {
        return;
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(2), colour::FIELD);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(2),
        Stroke::new(2.0, colour::ACCENT),
        StrokeKind::Inside,
    );
    let edit_id = grid_id().with("typing");
    let edit = egui::TextEdit::singleline(&mut typing.text)
        .id(edit_id)
        .frame(egui::Frame::NONE)
        .font(text::tab())
        .text_color(colour::TEXT_PRIMARY)
        .margin(egui::Margin::ZERO)
        .desired_width(rect.width() - 24.0)
        .lock_focus(true);
    let line = Rect::from_center_size(rect.center(), vec2(rect.width() - 24.0, 16.0));
    let response = ui.put(line, edit);
    if !typing.focused {
        response.request_focus();
        typing.focused = true;
        // What's picked now, all of it marked: a key typed takes its place.
        if column.is_some() && typing.text == kept {
            let mut state = egui::text_edit::TextEditState::default();
            let all = egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(typing.text.chars().count()),
            );
            state.cursor.set_char_range(Some(all));
            state.store(ui.ctx(), edit_id);
        }
    }
    let Some(column) = column else {
        open.typing = Some(typing);
        return;
    };
    // As it opens, everything there is to pick; then what fits what's typed.
    let words = if typing.text == kept {
        String::new()
    } else {
        typing.text.trim().to_lowercase()
    };
    let names = things.names(&column);
    let exact = |name: &&String| name.to_lowercase() == words;
    let mut fits: Vec<&String> = names
        .iter()
        .filter(|o| o.to_lowercase().contains(&words))
        .collect();
    // Those that start so first, the shortest first of all.
    if !words.is_empty() {
        fits.sort_by_key(|name| (!name.to_lowercase().starts_with(&words), name.len()));
    }
    let first = names.iter().find(exact).or(fits.first().copied());
    typing.fits = Some(first.cloned());
    let mut picked: Option<String> = None;
    let list = egui::Area::new(egui::Id::new("table things list"))
        .fixed_pos(rect.left_bottom() + vec2(0.0, 2.0))
        .order(egui::Order::Foreground)
        .show(ui.ctx(), |ui| {
            widgets::dialog_frame().show(ui, |ui| {
                ui.set_width(rect.width().max(200.0) - 2.0 * size::DIALOG_PAD);
                ui.spacing_mut().item_spacing.y = 0.0;
                if fits.is_empty() {
                    let none = match names.is_empty() {
                        true => "There are none in the project yet.",
                        false => "Nothing there fits what's typed.",
                    };
                    widgets::label(ui, none, text::row(), colour::TEXT_META);
                }
                // None first, while everything shows.
                let lead = usize::from(words.is_empty());
                egui::ScrollArea::vertical().max_height(LIST_H).show_rows(
                    ui,
                    size::MENU_ROW_H,
                    fits.len() + lead,
                    |ui, rows| {
                        for n in rows {
                            let name = match n.checked_sub(lead) {
                                Some(n) => fits[n].as_str(),
                                None => "",
                            };
                            let label = if name.is_empty() { "None" } else { name };
                            let row = widgets::menu_row_picture(ui, None, label, "");
                            if !name.is_empty() {
                                let spot = Rect::from_center_size(
                                    pos2(
                                        row.rect.min.x + size::MENU_ROW_PAD + 7.0,
                                        row.rect.center().y,
                                    ),
                                    vec2(SEEN, SEEN),
                                );
                                things.draw(ui.painter(), spot, &column, name);
                            }
                            if row.clicked() {
                                picked = Some(name.to_string());
                            }
                        }
                    },
                );
            });
        });
    // A click anywhere else leaves the cell as it was.
    let clicked = ui
        .input(|i| i.pointer.any_click().then(|| i.pointer.interact_pos()))
        .flatten();
    if picked.is_none()
        && clicked.is_some_and(|p| !rect.contains(p) && !list.response.rect.contains(p))
    {
        return;
    }
    let done = picked.is_some();
    if let Some(name) = picked {
        typing.fits = Some(Some(name.clone()));
        typing.text = name;
    }
    open.typing = Some(typing);
    if done {
        match open.confirm() {
            Ok(()) => out.changed = true,
            Err(why) => out.said = Some(why),
        }
        ui.memory_mut(|m| m.request_focus(grid_id()));
    }
}

/// The grid's keys, while it has them.
fn keys(ui: &mut Ui, open: &mut OpenTable, shown: &[usize], out: &mut Out) {
    if shown.is_empty() {
        if ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Paste(_)))) {
            paste(ui, open, out);
        }
        return;
    }
    let pressed = |ui: &mut Ui, key: Key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
    let times = |ui: &mut Ui, m: Modifiers, key: Key| {
        ui.input_mut(|i| i.count_and_consume_key(m, key)) as isize
    };
    for (key, rows, places) in [
        (Key::ArrowUp, -1, 0),
        (Key::ArrowDown, 1, 0),
        (Key::ArrowLeft, 0, -1),
        (Key::ArrowRight, 0, 1),
        (Key::Tab, 0, 1),
    ] {
        let n = times(ui, Modifiers::NONE, key);
        if n > 0 {
            open.step(rows * n, places * n, false);
        }
        let n = times(ui, Modifiers::SHIFT, key);
        if n > 0 && key == Key::Tab {
            open.step(0, -n, false);
        } else if n > 0 {
            open.step(rows * n, places * n, true);
        }
    }
    if pressed(ui, Key::Enter) || pressed(ui, Key::F2) {
        // Yes or no has nothing to type: it turns over.
        if open.cursor.is_some_and(|at| open.is_yes_or_no(at)) {
            out.changed |= open.turn_over();
        } else {
            open.start_typing(None);
        }
    }
    if pressed(ui, Key::Delete) {
        out.changed |= open.clear();
    }
    if pressed(ui, Key::Escape) {
        open.anchor = None;
    }
    let (copy, paste_now, typed) = ui.input(|i| {
        let copy = i
            .events
            .iter()
            .any(|e| matches!(e, egui::Event::Copy | egui::Event::Cut));
        let paste = i.events.iter().any(|e| matches!(e, egui::Event::Paste(_)));
        let typed = i.events.iter().find_map(|e| match e {
            egui::Event::Text(t) if !t.is_empty() && !i.modifiers.command => Some(t.clone()),
            _ => None,
        });
        (copy, paste, typed)
    });
    if copy && let Some(text) = open.copy() {
        ui.ctx().copy_text(text);
    }
    if paste_now {
        paste(ui, open, out);
    }
    if let Some(first) = typed {
        if !open.cursor.is_some_and(|at| open.is_yes_or_no(at)) {
            open.start_typing(Some(first));
        } else if first == " " {
            out.changed |= open.turn_over();
        }
    }
}

/// Pastes what the computer's clipboard gave this frame.
fn paste(ui: &mut Ui, open: &mut OpenTable, out: &mut Out) {
    let text = ui.input(|i| {
        i.events.iter().find_map(|e| match e {
            egui::Event::Paste(t) => Some(t.clone()),
            _ => None,
        })
    });
    if let Some(text) = text {
        out.changed |= open.paste(&text);
    }
}

/// The keys while a cell is typed in: Enter keeps it and moves down, Tab
/// keeps it and moves across, Esc leaves the cell as it was.
fn typing_keys(ui: &mut Ui, open: &mut OpenTable, out: &mut Out) {
    let take = |ui: &mut Ui, m: Modifiers, key: Key| ui.input_mut(|i| i.consume_key(m, key));
    if take(ui, Modifiers::NONE, Key::Escape) {
        open.typing = None;
        ui.memory_mut(|m| m.request_focus(grid_id()));
        return;
    }
    let moves = if take(ui, Modifiers::NONE, Key::Enter) {
        Some((1, 0))
    } else if take(ui, Modifiers::NONE, Key::Tab) {
        Some((0, 1))
    } else if take(ui, Modifiers::SHIFT, Key::Tab) {
        Some((0, -1))
    } else {
        None
    };
    let Some((rows, places)) = moves else {
        return;
    };
    match open.confirm() {
        Ok(()) => {
            out.changed = true;
            open.step(rows, places, false);
            ui.memory_mut(|m| m.request_focus(grid_id()));
        }
        Err(why) => out.said = Some(why),
    }
}

/// Makes `path`, a file's place in the project, follow a move of `from`
/// to `to`: the file itself, or a folder it's in. Whether it followed.
pub(super) fn follow_path(path: &mut String, from: &str, to: &str) -> bool {
    if path == from {
        *path = to.to_string();
        true
    } else if let Some(rest) = path.strip_prefix(&format!("{from}/")) {
        *path = format!("{to}/{rest}");
        true
    } else {
        false
    }
}

#[cfg(test)]
#[path = "table_page_tests.rs"]
mod tests;
