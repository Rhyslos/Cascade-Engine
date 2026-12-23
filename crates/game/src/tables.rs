//! Data tables: a game's data as rows and typed columns, kept in a table
//! file (`.ctable`, TOML: what each row is, its columns, then a row a
//! line), edited in the Table tab and read by game code with its names
//! checked.
//!
//! A table's rows each have an ID (`IronSword`), and its columns hold
//! whole numbers, numbers, words or clips. Game code reads a table
//! through Cas's own `attach` (its rulebook's section 13): the rows'
//! IDs are a state named after what each row is (`Item`), and the
//! columns a data block attached to it (`ItemRow`), so
//! `Item.IronSword.price` is checked before the game runs, and a table is
//! fixed while it plays ([`code`]).
//!
//! Spreadsheet text, CSV and the tab-separated text copied between
//! spreadsheets, is [`crate::tables_text`]'s.

use std::sync::Arc;

/// A table file's extension.
pub const EXTENSION: &str = "ctable";
/// The file's format: a file newer than this is refused.
pub const FORMAT: u32 = 1;
/// The most bytes a table file may have.
pub const MAX_BYTES: usize = 16 << 20;
/// The most rows a table may have.
pub const MAX_ROWS: usize = 10_000;
/// The most columns a table may have, besides its IDs.
pub const MAX_COLUMNS: usize = 64;
/// The most cells a table may have in all (rows × columns).
pub const MAX_CELLS: usize = 200_000;
/// The longest a cell's words may be, in characters.
pub const MAX_WORDS_CHARS: usize = 10_000;
/// The longest an ID, a column's name or what a row is may be.
pub const MAX_NAME_CHARS: usize = 60;
/// The biggest whole number a cell may hold either way: the biggest
/// Cas's `int` holds.
pub const MOST_WHOLE: i64 = 9_007_199_254_740_991;

/// Whether a cell may hold the whole number `n`: within [`MOST_WHOLE`]
/// either way.
pub fn whole_fits(n: i64) -> bool {
    (-MOST_WHOLE..=MOST_WHOLE).contains(&n)
}

/// Why a table file can't be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableError(pub String);

impl std::fmt::Display for TableError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for TableError {}

/// What a column holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Whole numbers (Cas's `int`).
    Whole,
    /// Numbers with a point (Cas's `float`).
    Number,
    /// Words (Cas's `string`).
    Words,
    /// One of the game's clips, by name (game code's `Animation`), or none.
    Clip,
}

impl Kind {
    /// Every kind, in the order + Column lists them.
    pub const ALL: [Kind; 4] = [Kind::Words, Kind::Whole, Kind::Number, Kind::Clip];

    /// Its word in the file.
    pub fn word(self) -> &'static str {
        match self {
            Self::Whole => "whole",
            Self::Number => "number",
            Self::Words => "words",
            Self::Clip => "clip",
        }
    }

    /// The kind a file's word names.
    pub fn of_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.word() == word)
    }

    /// What it's called in the Table tab.
    pub fn label(self) -> &'static str {
        match self {
            Self::Whole => "whole number",
            Self::Number => "number",
            Self::Words => "words",
            Self::Clip => "animation",
        }
    }

    /// Its type in game code.
    pub fn cas_type(self) -> &'static str {
        match self {
            Self::Whole => "int",
            Self::Number => "float",
            Self::Words => "string",
            Self::Clip => "Animation",
        }
    }

    /// The cell a new row has in a column of this kind.
    pub fn empty(self) -> Cell {
        match self {
            Self::Whole => Cell::Whole(0),
            Self::Number => Cell::Number(0.0),
            Self::Words => Cell::Words(String::new()),
            Self::Clip => Cell::Clip(String::new()),
        }
    }
}

/// One column: its name, as game code reads it (`price`), and what it
/// holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Column {
    /// Its name, as game code reads it.
    pub name: String,
    /// What it holds.
    pub kind: Kind,
}

impl Column {
    /// A column called `name` holding `kind`.
    pub fn new(name: impl Into<String>, kind: Kind) -> Self {
        Self {
            name: name.into(),
            kind,
        }
    }

    /// Its name as the Table tab heads it: `Days to grow`.
    pub fn label(&self) -> String {
        label_of(&self.name)
    }
}

/// `daysToGrow` as `Days to grow`.
pub fn label_of(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for (i, c) in name.chars().enumerate() {
        if i == 0 {
            out.push(c.to_ascii_uppercase());
        } else if c.is_ascii_uppercase() {
            out.push(' ');
            out.push(c.to_ascii_lowercase());
        } else if c == '_' {
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out
}

/// One cell's value.
#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    /// A whole number, within [`MOST_WHOLE`] either way.
    Whole(i64),
    /// A number with a point (always real).
    Number(f64),
    /// Words.
    Words(String),
    /// A clip's name, empty for none.
    Clip(String),
}

impl Cell {
    /// The kind of column it fits.
    pub fn kind(&self) -> Kind {
        match self {
            Self::Whole(_) => Kind::Whole,
            Self::Number(_) => Kind::Number,
            Self::Words(_) => Kind::Words,
            Self::Clip(_) => Kind::Clip,
        }
    }
}

/// One row: its ID and its cells, one a column, in order.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// Its ID, as game code names it (`Item.IronSword`).
    pub id: String,
    /// Its cells, one a column.
    pub cells: Vec<Cell>,
}

/// A data table. Rows are shared ([`Arc`]), so keeping a whole table as
/// an undo step costs a pointer a row, and a change copies only the rows
/// it changes.
#[derive(Debug, Clone, Default)]
pub struct Table {
    /// What each row is, as game code names the rows' state (`Item`); its
    /// columns are the data block `ItemRow`.
    pub row_name: String,
    /// Its columns, in order.
    pub columns: Vec<Column>,
    /// Its rows, in order: the order game code goes through them in.
    pub rows: Vec<Arc<Row>>,
}

impl PartialEq for Table {
    fn eq(&self, other: &Self) -> bool {
        self.row_name == other.row_name
            && self.columns == other.columns
            && self.rows.len() == other.rows.len()
            && self
                .rows
                .iter()
                .zip(&other.rows)
                .all(|(a, b)| Arc::ptr_eq(a, b) || a == b)
    }
}

impl Table {
    /// An empty table whose rows are each a `row_name`.
    pub fn new(row_name: impl Into<String>) -> Self {
        Self {
            row_name: row_name.into(),
            ..Self::default()
        }
    }

    /// A new table file's table, for a file called `stem`: what a row is
    /// named from it, one words column, `name`, and one row.
    pub fn starting(stem: &str) -> Self {
        let mut table = Self::new(row_name_for(stem));
        table.columns.push(Column::new("name", Kind::Words));
        let id = table.free_id(&table.row_name.clone());
        let row = table.new_row(id);
        table.rows.push(Arc::new(row));
        table
    }

    /// The data block game code reads a row's columns through: `ItemRow`.
    pub fn block_name(&self) -> String {
        format!("{}Row", self.row_name)
    }

    /// The row with this ID, and where it is.
    pub fn find(&self, id: &str) -> Option<(usize, &Row)> {
        self.rows
            .iter()
            .enumerate()
            .find(|(_, r)| r.id == id)
            .map(|(at, r)| (at, &**r))
    }

    /// The column called `name`, and where it is.
    pub fn column(&self, name: &str) -> Option<(usize, &Column)> {
        self.columns
            .iter()
            .enumerate()
            .find(|(_, c)| c.name == name)
    }

    /// Why a row can't be added: the table is full.
    pub fn row_room(&self) -> Result<(), String> {
        if self.rows.len() >= MAX_ROWS {
            return Err(format!(
                "A table can have at most {MAX_ROWS} rows: split it into two tables."
            ));
        }
        if (self.rows.len() + 1) * self.columns.len() > MAX_CELLS {
            return Err(format!(
                "A table can have at most {MAX_CELLS} cells in all: with {} columns, that's {} \
                 rows. Take out a column or split the table.",
                self.columns.len(),
                MAX_CELLS / self.columns.len().max(1)
            ));
        }
        Ok(())
    }

    /// Why a column can't be added: the table is full.
    pub fn column_room(&self) -> Result<(), String> {
        if self.columns.len() >= MAX_COLUMNS {
            return Err(format!(
                "A table can have at most {MAX_COLUMNS} columns: split it into two tables."
            ));
        }
        if self.rows.len() * (self.columns.len() + 1) > MAX_CELLS {
            return Err(format!(
                "A table can have at most {MAX_CELLS} cells in all, so with {} rows it can't \
                 have another column. Split the table.",
                self.rows.len()
            ));
        }
        Ok(())
    }

    /// Why `id` can't be a row's ID (the row at `renaming` keeps its own),
    /// in plain words; `None` when it can.
    pub fn id_problem(&self, id: &str, renaming: Option<usize>) -> Option<String> {
        if let Some(why) = option_problem(id, "A row's ID") {
            return Some(why);
        }
        let (_, same) = self
            .rows
            .iter()
            .enumerate()
            .find(|(at, r)| Some(*at) != renaming && r.id.eq_ignore_ascii_case(id))?;
        Some(if same.id == id {
            format!("There's already a row called {id}.")
        } else {
            format!(
                "There's already a row called {}: game code can't tell IDs apart by capitals \
                 alone.",
                same.id
            )
        })
    }

    /// Why `name` can't be a column's name (the column at `renaming` keeps
    /// its own), in plain words; `None` when it can.
    pub fn column_problem(&self, name: &str, renaming: Option<usize>) -> Option<String> {
        if let Some(why) = field_problem(name) {
            return Some(why);
        }
        let (_, same) = self
            .columns
            .iter()
            .enumerate()
            .find(|(at, c)| Some(*at) != renaming && c.name.eq_ignore_ascii_case(name))?;
        Some(format!(
            "There's already a column called {}{}.",
            same.name,
            if same.name == name {
                ""
            } else {
                ": game code can't tell names apart by capitals alone"
            }
        ))
    }

    /// An ID no row has, from `base` (`Item`, `Item2`, `Item3`…).
    pub fn free_id(&self, base: &str) -> String {
        let base = if option_problem(base, "").is_some() {
            "Row".to_string()
        } else {
            base.to_string()
        };
        std::iter::once(base.clone())
            .chain((2..).map(|n| format!("{base}{n}")))
            .find(|id| self.id_problem(id, None).is_none())
            .unwrap_or(base)
    }

    /// A column name no column has, from `base` (`column`, `column2`…).
    pub fn free_column(&self, base: &str) -> String {
        let base = if field_problem(base).is_some() {
            "column".to_string()
        } else {
            base.to_string()
        };
        std::iter::once(base.clone())
            .chain((2..).map(|n| format!("{base}{n}")))
            .find(|name| self.column_problem(name, None).is_none())
            .unwrap_or(base)
    }

    /// A new row with this ID, each cell its column's empty one.
    pub fn new_row(&self, id: String) -> Row {
        Row {
            id,
            cells: self.columns.iter().map(|c| c.kind.empty()).collect(),
        }
    }

    /// Changes what column `at` holds, keeping each cell whose text fits
    /// the new kind and emptying the rest.
    pub fn change_kind(&mut self, at: usize, kind: Kind) {
        let Some(column) = self.columns.get_mut(at) else {
            return;
        };
        if column.kind == kind {
            return;
        }
        column.kind = kind;
        for row in &mut self.rows {
            let row = Arc::make_mut(row);
            if let Some(cell) = row.cells.get_mut(at) {
                let text = crate::tables_text::cell_text(cell);
                *cell = crate::tables_text::parse_cell(kind, &text).unwrap_or(kind.empty());
            }
        }
    }
}

/// Why `name` can't be one of a state's options in game code (a row's ID,
/// what a row is), with `what` naming it ("A row's ID"); `None` when it
/// can.
pub fn option_problem(name: &str, what: &str) -> Option<String> {
    let Some(first) = name.chars().next() else {
        return Some(format!("{what} can't be empty."));
    };
    if name.chars().count() > MAX_NAME_CHARS {
        return Some(format!(
            "{what} can be at most {MAX_NAME_CHARS} characters."
        ));
    }
    if !first.is_ascii_uppercase() {
        return Some(format!(
            "{what} starts with a capital letter, as IronSword does: game code names it so. Try \
             {}.",
            suggestion(name)
        ));
    }
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Some(format!(
            "{what} holds only letters, digits and _, with no spaces: game code names it so. \
             Try {}.",
            suggestion(name)
        ));
    }
    if cas::words::CAS_WORDS.contains(&name) {
        return Some(format!("{name} is one of Cas's own words: choose another."));
    }
    None
}

/// Why `name` can't be a column's (a value of each row's data block), in
/// plain words; `None` when it can.
pub fn field_problem(name: &str) -> Option<String> {
    let Some(first) = name.chars().next() else {
        return Some("A column needs a name.".into());
    };
    if name.chars().count() > MAX_NAME_CHARS {
        return Some(format!(
            "A column's name can be at most {MAX_NAME_CHARS} characters."
        ));
    }
    if !first.is_ascii_lowercase() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Some(format!(
            "A column's name starts with a small letter and holds only letters, digits and _, \
             as daysToGrow does: game code reads it as Crop.Wheat.daysToGrow. Try {}.",
            field_suggestion(name)
        ));
    }
    if cas::words::CAS_WORDS.contains(&name) {
        return Some(format!(
            "{name} is one of Cas's own words: choose another name."
        ));
    }
    None
}

/// A name like `name` an option can have: its words joined, each starting
/// with a capital (`iron sword` is `IronSword`).
pub fn suggestion(name: &str) -> String {
    let out = joined(name);
    if cas::words::CAS_WORDS.contains(&out.as_str()) {
        format!("{out}Row")
    } else {
        out
    }
}

/// `name`'s words joined, each starting with a capital, `Row` in front
/// when it doesn't start with a letter.
fn joined(name: &str) -> String {
    let words = name
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .filter(|w| !w.is_empty());
    let mut out = String::new();
    for word in words {
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            out.push(first.to_ascii_uppercase());
            let rest: String = chars.collect();
            if word
                .chars()
                .filter(char::is_ascii_alphabetic)
                .all(|c| c.is_ascii_uppercase())
            {
                out.push_str(&rest.to_ascii_lowercase());
            } else {
                out.push_str(&rest);
            }
        }
    }
    if !out.starts_with(|c: char| c.is_ascii_uppercase()) {
        out.insert_str(0, "Row");
    }
    out.chars().take(MAX_NAME_CHARS).collect()
}

/// A name like `name` a column can have: `Days to grow` is `daysToGrow`.
pub fn field_suggestion(name: &str) -> String {
    let joined = self::joined(name);
    let joined = joined
        .strip_prefix("Row")
        .filter(|r| !r.is_empty())
        .unwrap_or(&joined);
    let mut chars = joined.chars();
    let out = match chars.next() {
        Some(first) if first.is_ascii_alphabetic() => {
            first.to_ascii_lowercase().to_string() + chars.as_str()
        }
        _ => format!("column{joined}"),
    };
    if field_problem(&out).is_some() {
        format!("{out}Value")
    } else {
        out
    }
}

/// What each row is, from the table's file name: `items` gives `Item` (a
/// last s dropped, ies made y), `weather` gives `WeatherRow`.
pub fn row_name_for(stem: &str) -> String {
    let base = suggestion(stem);
    let base = base
        .strip_prefix("Row")
        .filter(|r| !r.is_empty())
        .map_or(base.clone(), str::to_string);
    let single = if let Some(stem) = base.strip_suffix("ies").filter(|s| !s.is_empty()) {
        format!("{stem}y")
    } else if base.ends_with('s') && !base.ends_with("ss") && base.len() > 1 {
        base[..base.len() - 1].to_string()
    } else {
        format!("{base}Row")
    };
    if option_problem(&single, "").is_some() {
        "Row".into()
    } else {
        single
    }
}

/// A TOML string, quoted and escaped.
fn quoted(text: &str) -> String {
    toml::Value::String(text.to_string()).to_string()
}

/// A table as its file's text: its format and what each row is, its
/// columns, then its rows, one a line, each its ID and its cells.
pub fn write(table: &Table) -> String {
    let mut out = format!(
        "format = {FORMAT}\nrow = {}\ncolumns = [\n",
        quoted(&table.row_name)
    );
    for column in &table.columns {
        out.push_str(&format!(
            "    {{ name = {}, kind = \"{}\" }},\n",
            quoted(&column.name),
            column.kind.word()
        ));
    }
    out.push_str("]\nrows = [\n");
    for row in &table.rows {
        out.push_str("    [");
        out.push_str(&quoted(&row.id));
        for cell in &row.cells {
            out.push_str(", ");
            out.push_str(&match cell {
                Cell::Whole(n) => n.to_string(),
                Cell::Number(x) => toml::Value::Float(*x).to_string(),
                Cell::Words(t) | Cell::Clip(t) => quoted(t),
            });
        }
        out.push_str("],\n");
    }
    out.push_str("]\n");
    out
}

/// The table in a table file's text, or why it can't be read: too big,
/// newer, damaged, past a limit, a name game code can't use, two rows or
/// columns of one name, or a cell that isn't its column's kind (each
/// named, with its row and column).
pub fn read(text: &str) -> Result<Table, TableError> {
    let fail = |why: String| Err(TableError(why));
    if text.len() > MAX_BYTES {
        return fail(format!("it's bigger than {} MB", MAX_BYTES >> 20));
    }
    let value: toml::Table =
        toml::from_str(text).map_err(|e| TableError(format!("it's damaged: {}", e.message())))?;
    let format = value
        .get("format")
        .and_then(toml::Value::as_integer)
        .unwrap_or(1);
    if format > i64::from(FORMAT) {
        return fail("it was made by a newer Cascade Engine".into());
    }
    let row_name = value
        .get("row")
        .and_then(toml::Value::as_str)
        .unwrap_or("Row")
        .to_string();
    if let Some(why) = option_problem(&row_name, "What each row is") {
        return fail(why);
    }
    let mut table = Table::new(row_name);
    let empty = Vec::new();
    let columns = match value.get("columns") {
        Some(toml::Value::Array(columns)) => columns,
        None => &empty,
        Some(_) => return fail("its columns aren't a list".into()),
    };
    if columns.len() > MAX_COLUMNS {
        return fail(format!("it has more than {MAX_COLUMNS} columns"));
    }
    for (at, column) in columns.iter().enumerate() {
        let name = column.get("name").and_then(toml::Value::as_str);
        let kind = column
            .get("kind")
            .and_then(toml::Value::as_str)
            .and_then(Kind::of_word);
        let (Some(name), Some(kind)) = (name, kind) else {
            return fail(format!(
                "its column {} has no name, or no kind Cascade knows (whole, number, words or \
                 clip)",
                at + 1
            ));
        };
        if let Some(why) = table.column_problem(name, None) {
            return fail(format!("its column {name}: {why}"));
        }
        table.columns.push(Column::new(name, kind));
    }
    let rows = match value.get("rows") {
        Some(toml::Value::Array(rows)) => rows,
        None => &empty,
        Some(_) => return fail("its rows aren't a list".into()),
    };
    if rows.len() > MAX_ROWS || rows.len() * table.columns.len() > MAX_CELLS {
        return fail(format!(
            "it has more than {MAX_ROWS} rows or {MAX_CELLS} cells"
        ));
    }
    // The IDs so far, in small letters, so each is checked at once and not
    // against every other.
    let mut seen = std::collections::HashSet::with_capacity(rows.len());
    for (at, row) in rows.iter().enumerate() {
        let Some(fields) = row.as_array() else {
            return fail(format!("its row {} isn't a list", at + 1));
        };
        let Some(id) = fields.first().and_then(toml::Value::as_str) else {
            return fail(format!("its row {} has no ID", at + 1));
        };
        let problem = if seen.insert(id.to_ascii_lowercase()) {
            option_problem(id, "A row's ID")
        } else {
            table.id_problem(id, None)
        };
        if let Some(why) = problem {
            return fail(format!("its row {id}: {why}"));
        }
        if fields.len() != table.columns.len() + 1 {
            return fail(format!(
                "its row {id} has {} cells, where it has {} columns",
                fields.len() - 1,
                table.columns.len()
            ));
        }
        let mut cells = Vec::with_capacity(table.columns.len());
        for (field, column) in fields[1..].iter().zip(&table.columns) {
            let cell = match (column.kind, field) {
                (Kind::Whole, toml::Value::Integer(n)) if whole_fits(*n) => Some(Cell::Whole(*n)),
                (Kind::Number, toml::Value::Float(x)) if x.is_finite() => Some(Cell::Number(*x)),
                (Kind::Number, toml::Value::Integer(n)) if whole_fits(*n) => {
                    Some(Cell::Number(*n as f64))
                }
                (Kind::Words, toml::Value::String(t)) => {
                    crate::tables_text::parse_cell(Kind::Words, t).ok()
                }
                (Kind::Clip, toml::Value::String(t)) => {
                    crate::tables_text::parse_cell(Kind::Clip, t).ok()
                }
                _ => None,
            };
            let Some(cell) = cell else {
                return fail(format!(
                    "its row {id}'s {} isn't {}",
                    column.name,
                    match column.kind {
                        Kind::Whole => "a whole number Cas can hold",
                        Kind::Number => "a number",
                        Kind::Words => "words, within the most letters a cell may have",
                        Kind::Clip => "an animation's name",
                    }
                ));
            };
            cells.push(cell);
        }
        table.rows.push(Arc::new(Row {
            id: id.to_string(),
            cells,
        }));
    }
    Ok(table)
}

/// What a table gives game code: its rows' IDs as a state named after
/// what each row is, and its columns as a data block attached to it
/// (`state Item = [Apple, IronSword];`, `data ItemRow { int price; }`,
/// `attach ItemRow: Item { … }`), all exported, so `Item.IronSword.price`
/// and `loop (Item i in Item)` read it, checked before the game runs and
/// fixed while it plays. A table with no rows has one option standing in
/// (`NoItemsYet`). `clips` are the clips game code's `Animation` holds: a clip
/// cell naming any other is `nothing` in game code, with a note saying so.
/// Gives the code and its notes.
pub fn code(file: &str, table: &Table, clips: &[String]) -> (String, Vec<String>) {
    let mut notes = Vec::new();
    let name = &table.row_name;
    let block = table.block_name();
    let none = format!("No{name}sYet");
    let ids: Vec<&str> = if table.rows.is_empty() {
        vec![none.as_str()]
    } else {
        table.rows.iter().map(|r| r.id.as_str()).collect()
    };
    let mut out = format!(
        "-- The table {file}: each row a{} {name}.\nexport state {name} = [{}];\n",
        if name.starts_with(['A', 'E', 'I', 'O', 'U']) {
            "n"
        } else {
            ""
        },
        ids.join(", ")
    );
    if table.columns.is_empty() {
        return (out, notes);
    }
    out.push_str(&format!("export data {block} {{\n"));
    for column in &table.columns {
        out.push_str(&format!(
            "    {} {};\n",
            column.kind.cas_type(),
            column.name
        ));
    }
    out.push_str(&format!("}}\nattach {block}: {name} {{\n"));
    let empty_row = table.new_row(none.clone());
    let rows: Vec<&Row> = if table.rows.is_empty() {
        vec![&empty_row]
    } else {
        table.rows.iter().map(|r| &**r).collect()
    };
    for row in rows {
        let values: Vec<String> = table
            .columns
            .iter()
            .zip(&row.cells)
            .map(|(column, cell)| {
                let value = match cell {
                    Cell::Whole(n) => n.to_string(),
                    Cell::Number(x) => float_text(*x),
                    Cell::Words(t) => cas_text(t),
                    Cell::Clip(c) if c.is_empty() => "nothing".to_string(),
                    Cell::Clip(c) if clips.iter().any(|known| known == c) => {
                        format!("Animation.{c}")
                    }
                    Cell::Clip(c) => {
                        notes.push(format!(
                            "{file}: {}; game code reads it as nothing.",
                            missing_clip_words(&row.id, &column.name, c)
                        ));
                        "nothing".to_string()
                    }
                };
                format!("{}: {value}", column.name)
            })
            .collect();
        out.push_str(&format!("    {}: {{ {} }};\n", row.id, values.join(", ")));
    }
    out.push_str("}\n");
    (out, notes)
}

/// Each clip cell naming a clip that isn't in `clips`, as words saying
/// which row, column and clip, in the table's order.
pub fn missing_clips(table: &Table, clips: &[String]) -> Vec<String> {
    let mut found = Vec::new();
    for row in &table.rows {
        for (column, cell) in table.columns.iter().zip(&row.cells) {
            if let Cell::Clip(c) = cell
                && !c.is_empty()
                && !clips.iter().any(|known| known == c)
            {
                found.push(missing_clip_words(&row.id, &column.name, c));
            }
        }
    }
    found
}

fn missing_clip_words(row: &str, column: &str, clip: &str) -> String {
    format!("row {row}'s {column} names the animation {clip}, which no animations file has")
}

/// A number as Cas writes it: always with a point, never with `e`.
fn float_text(x: f64) -> String {
    let mut text = format!("{x}");
    if !text.contains('.') {
        text.push_str(".0");
    }
    text
}

/// Words as a Cas text: in double quotes, with `"`, `\`, `{` and `}`
/// taken as they are, and line breaks as `\n`.
fn cas_text(words: &str) -> String {
    let mut out = String::with_capacity(words.len() + 2);
    out.push('"');
    for c in words.chars() {
        match c {
            '"' | '\\' | '{' | '}' => {
                out.push('\\');
                out.push(c);
            }
            '\n' => out.push_str("\\n"),
            '\r' => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
