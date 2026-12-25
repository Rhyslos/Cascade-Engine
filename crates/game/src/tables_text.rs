//! A table's cells as text: how each kind is typed in the Table tab and
//! taken by a spreadsheet ([`cell_text`], [`parse_cell`]), and a table as
//! spreadsheet text: CSV for importing and exporting, and the
//! tab-separated text spreadsheets copy and paste ([`parse`], [`write`]).
//!
//! Both are read as RFC 4180 has them: a field in double quotes may hold
//! the separator, line breaks and `""` for a quote; `\r\n` and `\n` both
//! end a line. Reading is within limits (rows, columns, a field's length),
//! so a hostile file is refused in plain words, never read without end.

use crate::tables::{
    Cell, Column, Kind, MAX_CELLS, MAX_COLUMNS, MAX_ROWS, MAX_WORDS_CHARS, MOST_WHOLE, Table,
    field_suggestion, option_problem, suggestion, whole_fits,
};
use std::sync::Arc;

/// The most bytes of spreadsheet text read at once.
pub const MAX_BYTES: usize = 16 << 20;

/// A cell as text: as the Table tab shows it to type over, and a
/// spreadsheet takes it.
pub fn cell_text(cell: &Cell) -> String {
    match cell {
        Cell::Whole(n) => n.to_string(),
        Cell::Number(x) => format!("{x}"),
        Cell::YesNo(true) => "yes".to_string(),
        Cell::YesNo(false) => "no".to_string(),
        Cell::Words(t) | Cell::Named(_, t) => t.clone(),
    }
}

/// The cell `text` gives in a column of `kind`, or why it can't be one
/// (in words that follow "which": "isn't a whole number").
pub fn parse_cell(kind: Kind, text: &str) -> Result<Cell, String> {
    let trimmed = text.trim();
    match kind {
        Kind::Whole => trimmed
            .parse::<i64>()
            .ok()
            .or_else(|| {
                // A spreadsheet's 5.0 for 5.
                trimmed
                    .parse::<f64>()
                    .ok()
                    .filter(|x| x.fract() == 0.0 && x.abs() <= MOST_WHOLE as f64)
                    .map(|x| x as i64)
            })
            .filter(|n| whole_fits(*n))
            .map(Cell::Whole)
            .ok_or_else(|| "isn't a whole number".into()),
        Kind::Number => match trimmed.parse::<f64>() {
            Ok(x) if x.is_finite() => Ok(Cell::Number(x)),
            // `12,5`, but not `1,234`, which is as likely to be 1234.
            _ => match trimmed.split_once(',') {
                Some((_, after)) if after.len() != 3 => with_comma(trimmed),
                _ => None,
            }
            .map(Cell::Number)
            .ok_or_else(|| "isn't a number".into()),
        },
        Kind::Words => {
            if text.chars().count() > MAX_WORDS_CHARS {
                Err(format!("is longer than {MAX_WORDS_CHARS} characters"))
            } else {
                Ok(Cell::Words(text.replace("\r\n", "\n").replace('\r', "\n")))
            }
        }
        Kind::YesNo => match trimmed.to_lowercase().as_str() {
            "yes" | "true" | "y" | "1" | "x" => Ok(Cell::YesNo(true)),
            "no" | "false" | "n" | "0" | "" => Ok(Cell::YesNo(false)),
            _ => Err("isn't yes or no".into()),
        },
        Kind::Row | Kind::Clip | Kind::Tile | Kind::Piece | Kind::Sound => {
            // `Animation.Walk` as written in game code, or the name after it.
            let name = trimmed.rsplit('.').next().unwrap_or(trimmed);
            let fits = name.starts_with(|c: char| c.is_ascii_alphabetic())
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && name.len() <= 100;
            if name.is_empty() || fits {
                Ok(Cell::Named(kind, name.to_string()))
            } else {
                Err(match kind {
                    Kind::Row => "isn't a row's ID".into(),
                    _ => format!("isn't a name game code has for {}", with_a(kind.label())),
                })
            }
        }
    }
}

/// The number `text` is with a comma for its point (`12,5`).
fn with_a(thing: &str) -> String {
    let an = thing.starts_with(['a', 'e', 'i', 'o', 'u']);
    format!("{} {thing}", if an { "an" } else { "a" })
}

fn with_comma(text: &str) -> Option<f64> {
    let digits = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_ascii_digit());
    let (before, after) = text.trim().split_once(',')?;
    let whole = before.strip_prefix(['-', '+']).unwrap_or(before);
    if !digits(whole) || !digits(after) {
        return None;
    }
    format!("{before}.{after}").parse().ok()
}

/// What separates the fields of the CSV `text`: a comma, or the semicolon
/// spreadsheets write where numbers have a comma for their point; whichever
/// its first line has more of, outside quotes.
fn separator_of(text: &str) -> char {
    let mut quoted = false;
    let (mut commas, mut semicolons) = (0usize, 0usize);
    for c in text.chars() {
        match c {
            '"' => quoted = !quoted,
            '\n' | '\r' if !quoted => break,
            ',' if !quoted => commas += 1,
            ';' if !quoted => semicolons += 1,
            _ => {}
        }
    }
    if semicolons > commas { ';' } else { ',' }
}

/// Spreadsheet text read into rows of fields, split by `separator`
/// (`,` for CSV, `\t` for what a spreadsheet copies). A line break inside
/// quotes stays in its field; a last empty line is no row. Refused, in
/// plain words, past [`MAX_BYTES`], [`MAX_ROWS`] (and a header) rows,
/// more fields than a table has columns (and its IDs), or a field longer
/// than a cell's words.
pub fn parse(text: &str, separator: char) -> Result<Vec<Vec<String>>, String> {
    if text.len() > MAX_BYTES {
        return Err(format!("it's bigger than {} MB", MAX_BYTES >> 20));
    }
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    let mut cells = 0usize;
    let mut started = false;
    let end_field = |row: &mut Vec<String>, field: &mut String, cells: &mut usize| {
        if row.len() > MAX_COLUMNS {
            return Err(format!(
                "a line has more than {} fields, more than a table's IDs and {MAX_COLUMNS} columns",
                MAX_COLUMNS + 1
            ));
        }
        *cells += 1;
        if *cells > MAX_CELLS + MAX_ROWS + MAX_COLUMNS + 1 {
            return Err(format!("it has more than {MAX_CELLS} cells"));
        }
        row.push(std::mem::take(field));
        Ok(())
    };
    while let Some(c) = chars.next() {
        started = true;
        if field.len() > MAX_WORDS_CHARS * 4 {
            return Err(format!(
                "a field is longer than {MAX_WORDS_CHARS} characters"
            ));
        }
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    quoted = false;
                }
            } else {
                field.push(c);
            }
            continue;
        }
        match c {
            '"' if field.is_empty() => quoted = true,
            c if c == separator => end_field(&mut row, &mut field, &mut cells)?,
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' | '\r' => {
                end_field(&mut row, &mut field, &mut cells)?;
                rows.push(std::mem::take(&mut row));
                started = false;
                if rows.len() > MAX_ROWS + 1 {
                    return Err(format!("it has more than {MAX_ROWS} rows"));
                }
            }
            c => field.push(c),
        }
    }
    if started {
        end_field(&mut row, &mut field, &mut cells)?;
        rows.push(row);
    }
    Ok(rows)
}

/// One field written for spreadsheet text, in quotes when it holds the
/// separator, a quote or a line break (or starts or ends with a space).
pub fn field(text: &str, separator: char) -> String {
    let needs =
        text.contains([separator, '"', '\n', '\r']) || text.starts_with(' ') || text.ends_with(' ');
    if needs {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_string()
    }
}

/// Rows of fields as spreadsheet text, each line ended with `\r\n` as
/// RFC 4180 has it.
pub fn write(rows: &[Vec<String>], separator: char) -> String {
    let mut out = String::new();
    for row in rows {
        let line: Vec<String> = row.iter().map(|f| field(f, separator)).collect();
        out.push_str(&line.join(&separator.to_string()));
        out.push_str("\r\n");
    }
    out
}

/// The heading of the IDs' column in CSV.
pub const ID_HEADING: &str = "id";

/// `table` as CSV: a header (`id` and each column's name), then a line a
/// row.
pub fn to_csv(table: &Table) -> String {
    let mut rows = Vec::with_capacity(table.rows.len() + 1);
    rows.push(
        std::iter::once(ID_HEADING.to_string())
            .chain(table.columns.iter().map(|c| c.name.clone()))
            .collect(),
    );
    for row in &table.rows {
        rows.push(
            std::iter::once(row.id.clone())
                .chain(row.cells.iter().map(cell_text))
                .collect(),
        );
    }
    write(&rows, ',')
}

/// What a column of fields most likely holds, for a CSV's column the
/// table doesn't have: whole numbers, numbers, yes or no, or words.
pub fn guess_kind<'a>(fields: impl Iterator<Item = &'a str> + Clone) -> Kind {
    let filled = || fields.clone().map(str::trim).filter(|f| !f.is_empty());
    if filled().next().is_none() {
        Kind::Words
    } else if filled().all(|f| f.parse::<i64>().is_ok_and(whole_fits)) {
        Kind::Whole
    } else if filled().all(|f| f.parse::<f64>().is_ok_and(f64::is_finite)) {
        Kind::Number
    } else if filled().all(|f| {
        ["yes", "no", "true", "false"]
            .iter()
            .any(|w| f.eq_ignore_ascii_case(w))
    }) {
        Kind::YesNo
    } else {
        Kind::Words
    }
}

/// What [`import_csv`] did, in counts and notes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Imported {
    /// Rows added at the end.
    pub added: usize,
    /// Rows already there whose cells were set.
    pub changed: usize,
    /// Columns added for a heading the table didn't have.
    pub columns: usize,
    /// What couldn't be taken in, and why.
    pub notes: Vec<String>,
}

/// The most notes an import or a paste keeps; the rest are counted.
const MAX_NOTES: usize = 20;

fn note(notes: &mut Vec<String>, said: &mut usize, text: impl FnOnce() -> String) {
    *said += 1;
    if notes.len() < MAX_NOTES {
        notes.push(text());
    }
}

/// Takes CSV `text` into `table`: its first line names the columns (the
/// first is the rows' IDs), matched to the table's by name or heading; a
/// column the table lacks is added, its kind guessed from its fields. A
/// row whose ID the table has gets its cells set; any other is added at
/// the end. Fields split by semicolons are read as such, their numbers with
/// a comma for their point. An ID that can't be one is made one (`iron sword` is
/// `IronSword`), and a heading a column's name (`max hp` is `maxHp`, with
/// a note); a field that can't be its column's kind is left as it was,
/// with a note. A table still as made is replaced by what's imported.
pub fn import_csv(table: &mut Table, text: &str) -> Result<Imported, String> {
    let separator = separator_of(text);
    let mut lines = parse(text, separator)?;
    if lines.is_empty() {
        return Err("it's empty".into());
    }
    let header = lines.remove(0);
    if separator == ';' {
        points_for_commas(table, &header, &mut lines);
    }
    let mut done = Imported::default();
    let mut said = 0usize;
    // A table still as made (its one empty row and its name column) is
    // only a place to start: what's imported takes its place.
    if as_made(table) {
        table.columns.clear();
        table.rows.clear();
    }
    let mut targets: Vec<Option<usize>> = Vec::with_capacity(header.len());
    for (at, name) in header.iter().enumerate().skip(1) {
        let wanted = name.trim();
        let found = table.columns.iter().position(|c| {
            c.name.eq_ignore_ascii_case(wanted) || c.label().eq_ignore_ascii_case(wanted)
        });
        let column = match found {
            Some(c) => Some(c),
            None => match table.column_room() {
                Ok(()) => {
                    let fields = lines.iter().map(|l| l.get(at).map_or("", String::as_str));
                    let kind = guess_kind(fields);
                    let name = table.free_column(&field_suggestion(wanted));
                    if name != wanted {
                        note(&mut done.notes, &mut said, || {
                            format!(
                                "The column \"{wanted}\" is called {name}, a name game code can use; rename it in the table for another"
                            )
                        });
                    }
                    table.columns.push(Column::new(name, kind));
                    for row in &mut table.rows {
                        Arc::make_mut(row).cells.push(kind.empty());
                    }
                    done.columns += 1;
                    Some(table.columns.len() - 1)
                }
                Err(why) => {
                    note(&mut done.notes, &mut said, || {
                        format!("The column \"{wanted}\" is left out: {why}")
                    });
                    None
                }
            },
        };
        targets.push(column);
    }
    let mut index: std::collections::HashMap<String, usize> = table
        .rows
        .iter()
        .enumerate()
        .map(|(at, r)| (r.id.to_ascii_lowercase(), at))
        .collect();
    for line in lines {
        let Some(raw) = line.first() else { continue };
        let raw = raw.trim();
        if raw.is_empty() && line.iter().all(|f| f.trim().is_empty()) {
            continue;
        }
        let id = if option_problem(raw, "").is_none() {
            raw.to_string()
        } else {
            suggestion(raw)
        };
        let at = match index.get(&id.to_ascii_lowercase()) {
            Some(&at) => {
                done.changed += 1;
                at
            }
            None => {
                if let Err(why) = table.row_room() {
                    note(&mut done.notes, &mut said, || why.clone());
                    break;
                }
                // Not one the table has, so free unless it can't be an ID.
                let id = match option_problem(&id, "") {
                    None => id,
                    Some(_) => table.free_id(&id),
                };
                index.insert(id.to_ascii_lowercase(), table.rows.len());
                table.rows.push(Arc::new(table.new_row(id)));
                done.added += 1;
                table.rows.len() - 1
            }
        };
        set_fields(
            table,
            at,
            &targets,
            line.iter().skip(1),
            &mut done.notes,
            &mut said,
        );
    }
    if said > done.notes.len() {
        done.notes
            .push(format!("…and {} more like these.", said - done.notes.len()));
    }
    Ok(done)
}

/// Gives numbers with a comma for their point (`12,5`) a point, in each of
/// `lines`' columns that holds only numbers, unless `table` keeps it as
/// words.
fn points_for_commas(table: &Table, header: &[String], lines: &mut [Vec<String>]) {
    for (at, name) in header.iter().enumerate().skip(1) {
        let words = |c: &Column| {
            let same = c.name.eq_ignore_ascii_case(name.trim())
                || c.label().eq_ignore_ascii_case(name.trim());
            same && (c.kind == Kind::Words || c.kind.names_things())
        };
        if !as_made(table) && table.columns.iter().any(words) {
            continue;
        }
        let number = |f: &str| with_comma(f).or_else(|| f.trim().parse().ok());
        let mut fields = lines.iter().filter_map(|l| l.get(at));
        if !fields.all(|f| f.trim().is_empty() || number(f).is_some()) {
            continue;
        }
        for field in lines.iter_mut().filter_map(|l| l.get_mut(at)) {
            *field = field.replace(',', ".");
        }
    }
}

/// Whether `table` is as [`Table::starting`] makes it: one words column
/// called `name`, and at most one row, with nothing in it.
fn as_made(table: &Table) -> bool {
    matches!(table.columns.as_slice(), [only] if only.name == "name" && only.kind == Kind::Words)
        && table.rows.len() <= 1
        && table
            .rows
            .iter()
            .all(|r| r.cells.iter().all(|c| *c == Kind::Words.empty()))
}

/// Sets row `at`'s cells from `fields`, each to the column `targets` says
/// (none: left out), leaving a cell whose field can't be its kind.
fn set_fields<'a>(
    table: &mut Table,
    at: usize,
    targets: &[Option<usize>],
    fields: impl Iterator<Item = &'a String>,
    notes: &mut Vec<String>,
    said: &mut usize,
) {
    let columns = &table.columns;
    let row = Arc::make_mut(&mut table.rows[at]);
    for (field, target) in fields.zip(targets) {
        let Some(c) = *target else { continue };
        // An empty field leaves a number, or a yes or no, as it is.
        let kept = matches!(columns[c].kind, Kind::Whole | Kind::Number | Kind::YesNo);
        if field.trim().is_empty() && kept {
            continue;
        }
        match parse_cell(columns[c].kind, field) {
            Ok(cell) => row.cells[c] = cell,
            Err(why) => note(notes, said, || {
                format!(
                    "Row {}'s {} was \"{}\", which {why}; it's left as it was.",
                    row.id,
                    columns[c].name,
                    field.chars().take(40).collect::<String>()
                )
            }),
        }
    }
}

/// The cells in rows `rows` and places `places` (0 is the IDs, 1 the
/// first column) as the tab-separated text a spreadsheet pastes; one cell
/// alone is its text alone, as spreadsheets give it.
pub fn copy(
    table: &Table,
    rows: std::ops::RangeInclusive<usize>,
    places: std::ops::RangeInclusive<usize>,
) -> String {
    let lines: Vec<Vec<String>> = table
        .rows
        .get(rows)
        .unwrap_or_default()
        .iter()
        .map(|row| {
            places
                .clone()
                .filter_map(|p| match p {
                    0 => Some(row.id.clone()),
                    p => row.cells.get(p - 1).map(cell_text),
                })
                .collect()
        })
        .collect();
    if lines.len() == 1 && lines[0].len() == 1 {
        return lines[0][0].clone();
    }
    write(&lines, '\t')
}

/// Pastes tab-separated `text` into `table` with its top left at row
/// `row` and place `place` (0 is the IDs): rows past the end are added
/// with IDs of their own, fields past the last column are left out, an
/// ID pasted is a rename, and a field that can't be its column's kind
/// leaves its cell, with a note. Gives back the notes and how many rows
/// were added.
pub fn paste(table: &mut Table, row: usize, place: usize, text: &str) -> (Vec<String>, usize) {
    let mut notes = Vec::new();
    let mut said = 0usize;
    let text = text.strip_suffix('\n').unwrap_or(text);
    let text = text.strip_suffix('\r').unwrap_or(text);
    let block = match parse(text, '\t') {
        Ok(block) => block,
        Err(why) => return (vec![format!("Couldn't paste: {why}.")], 0),
    };
    let mut added = 0;
    // The IDs there are, in small letters, and the last number tried for a
    // new one, so each new row's isn't looked for from the start.
    let small = |id: &str| id.to_ascii_lowercase();
    let mut taken: std::collections::HashSet<String> =
        table.rows.iter().map(|r| small(&r.id)).collect();
    let mut tried = 1u32;
    for (n, line) in block.iter().enumerate() {
        let at = row + n;
        if at >= table.rows.len() {
            if let Err(why) = table.row_room() {
                notes.push(why);
                break;
            }
            let mut id = table.row_name.clone();
            while option_problem(&id, "").is_some() || !taken.insert(small(&id)) {
                tried += 1;
                id = format!("{}{tried}", table.row_name);
            }
            table.rows.push(Arc::new(table.new_row(id)));
            added += 1;
        }
        let mut fields = line.iter();
        if place == 0
            && let Some(id) = fields.next().map(|id| id.trim())
            && table.rows[at].id != id
        {
            match table.id_problem(id, Some(at)) {
                None => {
                    taken.insert(small(id));
                    Arc::make_mut(&mut table.rows[at]).id = id.to_string();
                }
                Some(why) => note(&mut notes, &mut said, || why),
            }
        }
        let first = place.max(1) - 1;
        let targets: Vec<Option<usize>> = (first..table.columns.len()).map(Some).collect();
        set_fields(table, at, &targets, fields, &mut notes, &mut said);
    }
    if said > notes.len() {
        notes.push(format!("…and {} more like these.", said - notes.len()));
    }
    (notes, added)
}
