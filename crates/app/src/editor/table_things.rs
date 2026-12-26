//! What a table's cells can name: another table's rows, animations, tiles,
//! pieces, sounds, saved entities and tags, each with its picture, and following them when
//! they're renamed.

use super::Editor;
use super::piece_names::rewrite;
use crate::library::AssetId;
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{colour, size};
use eframe::egui::{self, Rect, pos2, vec2};
use game::tables::{Cell, Column, Kind, Table, Things};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::{Duration, Instant};

/// How long what's known of the game's things is good for.
const GOOD_FOR: Duration = Duration::from_millis(500);
/// A cell's or a list row's picture's side.
pub(super) const SEEN: f32 = 18.0;

/// A piece of a picture: the picture's ID, and its box.
type PieceOf = (AssetId, [u32; 4]);

/// The game's things a table's cells can name.
#[derive(Default)]
pub(super) struct TableThings {
    found_at: Option<Instant>,
    /// Something was renamed since.
    stale: bool,
    /// Each table's rows' names, by what each is, in the tables' order.
    pub(super) tables: Vec<String>,
    /// The names a cell of each kind can have; for rows, by what each is.
    names: HashMap<(Kind, String), Vec<String>>,
    known: Things,
    /// Where each piece is, by its name.
    pieces: HashMap<String, PieceOf>,
    /// The piece showing each row, by what the row is and its ID.
    of_rows: HashMap<(String, String), String>,
    /// Each sound's file, by its name in game code.
    pub(super) sounds: HashMap<String, String>,
    /// The cell typed in when pictures were last looked for.
    typing: Option<(usize, usize)>,
    /// The pictures shown lately, by the piece's name.
    textures: HashMap<String, Option<Seen>>,
}

/// A piece ready to draw: its picture's texture, its part of it, and its
/// size in pixels.
#[derive(Debug, Clone, Copy)]
pub(super) struct Seen {
    texture: egui::TextureId,
    part: Rect,
    size: [f32; 2],
}

impl Seen {
    /// Draws it fitted into `room`.
    pub(super) fn draw(&self, painter: &egui::Painter, room: Rect) {
        let [w, h] = self.size;
        let fit = room.width() / w.max(h).max(1.0);
        let at = Rect::from_center_size(room.center(), vec2(w, h) * fit);
        painter.image(self.texture, at, self.part, egui::Color32::WHITE);
    }
}

impl TableThings {
    /// Knowing only `names`, those a cell of `kind` (rows of `of`) can have.
    #[cfg(test)]
    pub(super) fn with_names(kind: Kind, of: &str, names: &[&str]) -> Self {
        let names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
        Self {
            names: [((kind, of.to_string()), names)].into(),
            ..Self::default()
        }
    }

    /// Whether it's to be looked for again, now that a name changed.
    pub(super) fn looks_again(&self) -> bool {
        self.stale
    }

    /// The names a cell of `column` can have.
    pub(super) fn names(&self, column: &Column) -> &[String] {
        let key = (column.kind, column.of.clone());
        self.names.get(&key).map_or(&[], Vec::as_slice)
    }

    /// Whether what `cell` of `column` names is gone.
    pub(super) fn is_gone(&self, column: &Column, cell: &Cell) -> bool {
        // Until it's looked, nothing is known to be gone.
        self.found_at.is_some()
            && matches!(cell, Cell::Named(_, name) if !name.is_empty() && !self.known.has(column, name))
    }

    /// The piece showing what's called `name` in `column`, if there's one.
    fn piece<'a>(&'a self, column: &Column, name: &'a str) -> Option<&'a str> {
        match column.kind {
            Kind::Piece | Kind::Tile => Some(name),
            Kind::Row => {
                let row = (column.of.clone(), name.to_string());
                self.of_rows.get(&row).map(String::as_str)
            }
            _ => None,
        }
    }

    /// Draws what shows `name` in `column` in `room`: its picture, or its
    /// kind's icon.
    pub(super) fn draw(&self, painter: &egui::Painter, room: Rect, column: &Column, name: &str) {
        let seen = self.piece(column, name).and_then(|p| self.textures.get(p));
        if let Some(Some(seen)) = seen {
            seen.draw(painter, room);
            return;
        }
        let (icon, ink) = match column.kind {
            Kind::Clip => (Icon::Clips, colour::KIND_CLIPS),
            Kind::Sound => (Icon::Play, colour::TEXT_META),
            Kind::Entity => (Icon::EntityFile, colour::KIND_ENTITY),
            Kind::Tag => (Icon::Tag, colour::TEXT_META),
            _ => return,
        };
        let side = size::ICON_SMALL;
        let spot = Rect::from_center_size(room.center(), vec2(side, side));
        icons::icon(painter, spot, icon, ink);
    }
}

/// The names in `was` that `renamed` (each a rename or its undoing, in
/// order) leads to one only in `now`: old to new.
pub(super) fn renames_since(
    renamed: &[(String, String)],
    was: &BTreeSet<String>,
    now: &BTreeSet<String>,
) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    for old in was.difference(now) {
        let mut reached: Vec<&str> = vec![old.as_str()];
        let mut at = 0;
        while let Some(name) = reached.get(at).copied() {
            if at > 0 && now.contains(name) && !was.contains(name) {
                found.insert(old.clone(), name.to_string());
                break;
            }
            for (a, b) in renamed {
                let next = match name {
                    n if n == a => b,
                    n if n == b => a,
                    _ => continue,
                };
                if !reached.contains(&next.as_str()) {
                    reached.push(next);
                }
            }
            at += 1;
        }
    }
    found
}

impl Editor {
    /// Finds again what the table in front can name, when it has a column
    /// for it and what's known has got old.
    pub(super) fn find_table_things(&mut self, ctx: &egui::Context) {
        let names_things = self.front_table_mut().is_some_and(|open| {
            let mut columns = open.table.columns.iter();
            columns.any(|c| c.kind.names_things())
        });
        let typing = self
            .front_table()
            .and_then(|at| self.tables.get(at)?.typing.as_ref())
            .map(|t| t.at);
        let old = |at: Instant| at.elapsed() >= GOOD_FOR;
        let look = self.table_things.found_at.is_none_or(old);
        if look {
            self.look_for_table_things(names_things);
        }
        if !names_things || !(look || typing != self.table_things.typing) {
            return;
        }
        self.table_things.typing = typing;
        // The pictures of what's named, or could be while typing.
        let mut wanted: Vec<String> = Vec::new();
        let things = &self.table_things;
        if let Some(open) = self.front_table().and_then(|at| self.tables.get(at)) {
            let typing = typing.and_then(|(_, place)| place.checked_sub(1));
            for (at, column) in open.table.columns.iter().enumerate() {
                let mut want = |name: &str| {
                    let piece = things.piece(column, name);
                    if let Some(piece) = piece.filter(|p| !things.textures.contains_key(*p)) {
                        wanted.push(piece.to_string());
                    }
                };
                if typing == Some(at) {
                    things.names(column).iter().for_each(|n| want(n));
                }
                for row in &open.table.rows {
                    if let Some(Cell::Named(_, name)) = row.cells.get(at) {
                        want(name);
                    }
                }
            }
        }
        for name in wanted {
            let of = self.table_things.pieces.get(&name).cloned();
            let seen = of.and_then(|(id, [x, y, w, h])| {
                let (texture, [across, down]) = self.full_texture(ctx, &id)?;
                let [across, down] = [across, down].map(|v| v.max(1) as f32);
                let [x, y, w, h] = [x, y, w, h].map(|v| v as f32);
                Some(Seen {
                    texture,
                    part: Rect::from_min_size(
                        pos2(x / across, y / down),
                        vec2(w / across, h / down),
                    ),
                    size: [w, h],
                })
            });
            self.table_things.textures.insert(name, seen);
        }
    }

    /// Looks for the game's things a table's cells can name; only the
    /// tables' names unless `all`.
    fn look_for_table_things(&mut self, all: bool) {
        let input = all.then(|| self.code_input());
        let Some(library) = &self.library else {
            return;
        };
        let checked = self.code.last.as_ref().map_or(&[][..], |c| &c.tables);
        let open = |file: &str| {
            let mut open = self.tables.iter();
            open.find(|t| t.name() == file).map(|t| &t.table)
        };
        let tables: Vec<&Table> = library
            .table_files()
            .filter_map(|e| {
                let kept = || checked.iter().find(|(name, _)| name == e.name());
                open(e.name()).or_else(|| kept().map(|(_, table)| table))
            })
            .collect();
        let mut things = TableThings {
            found_at: Some(Instant::now()),
            tables: tables.iter().map(|t| t.row_name.clone()).collect(),
            ..TableThings::default()
        };
        if let Some(input) = input {
            for entry in library.pictures() {
                let Some(id) = &entry.id else {
                    continue;
                };
                for piece in &entry.pieces {
                    let at = || (*id, piece.rect());
                    things.pieces.entry(piece.name.clone()).or_insert_with(at);
                }
            }
            things.sounds = super::code_cards::sound_files(library)
                .into_iter()
                .collect();
            things.known = Things::default()
                .with(Kind::Clip, &input.clips.clips)
                .with(Kind::Tile, &input.tiles)
                .with(Kind::Piece, &input.names.pieces)
                .with(Kind::Sound, &input.names.sounds)
                .with(Kind::Entity, &input.names.things)
                .with(Kind::Tag, &input.names.tags)
                .with_rows(tables.iter().copied());
            for table in &tables {
                let shown_by = |c: &Column| matches!(c.kind, Kind::Piece | Kind::Tile);
                if let Some(at) = table.columns.iter().position(shown_by) {
                    for row in &table.rows {
                        if let Some(Cell::Named(_, piece)) = row.cells.get(at) {
                            let row = (table.row_name.clone(), row.id.clone());
                            things.of_rows.insert(row, piece.clone());
                        }
                    }
                }
                let ids = table.rows.iter().map(|r| r.id.clone()).collect();
                things
                    .names
                    .insert((Kind::Row, table.row_name.clone()), ids);
            }
            let sorted = |mut names: Vec<String>| {
                names.sort_by_key(|n| n.to_lowercase());
                names
            };
            for (kind, names) in [
                (Kind::Clip, input.clips.clips),
                (Kind::Tile, input.tiles),
                (Kind::Piece, input.names.pieces),
                (Kind::Sound, input.names.sounds),
                (Kind::Entity, input.names.things),
                (Kind::Tag, input.names.tags),
            ] {
                things.names.insert((kind, String::new()), sorted(names));
            }
        }
        self.table_things = things;
    }

    /// Changes every table in the project as `change` does, but for the one
    /// at `but`, open or not: a rename followed where it's named.
    pub(super) fn follow_in_tables(
        &mut self,
        but: Option<&str>,
        change: &dyn Fn(&mut Table) -> bool,
    ) {
        let Some(library) = &self.library else {
            return;
        };
        let files: Vec<(String, std::path::PathBuf)> = library
            .table_files()
            .filter(|e| but != Some(e.path.as_str()))
            .map(|e| (e.path.clone(), library.full_path(e)))
            .collect();
        let mut trouble = Vec::new();
        for (path, full) in files {
            let done = rewrite(&full, game::tables::read, game::tables::write, change);
            if let Err(why) = &done {
                trouble.push(format!("{path}: {why}"));
            }
            let Some(open) = self.tables.iter_mut().find(|t| t.path == path) else {
                continue;
            };
            open.follow(change);
            if done == Ok(true)
                && let Ok(text) = crate::files::read_text(&full, game::tables::MAX_BYTES)
            {
                open.is_written(text);
            }
        }
        self.table_things = TableThings {
            stale: true,
            ..TableThings::default()
        };
        if !trouble.is_empty() {
            self.message = Some(format!("Couldn't follow it in {}", trouble.join("; ")));
        }
    }

    /// Has every table's cells of `kind` follow `renames` (old name to new).
    pub(super) fn rename_in_tables(&mut self, kind: Kind, renames: &BTreeMap<String, String>) {
        if !renames.is_empty() {
            self.follow_in_tables(None, &|table| table.rename_named(kind, "", renames));
        }
    }

    /// Has every table's cells follow pieces renamed (old name to new), and
    /// the tiles they are; a name another picture still has stays.
    pub(super) fn follow_pieces_in_tables(&mut self, renames: &BTreeMap<String, String>) {
        let Some(library) = &self.library else {
            return;
        };
        let there = super::code_cards::picture_pieces(library);
        let mut renames = renames.clone();
        renames.retain(|was, _| there.binary_search(was).is_err());
        self.rename_in_tables(Kind::Piece, &renames);
        self.rename_in_tables(Kind::Tile, &renames);
    }

    /// Has every table's cells follow the animations renamed in a file just
    /// saved: `renamed` as they were, `was` and `now` its animations' names.
    pub(super) fn follow_clips_in_tables(
        &mut self,
        renamed: &[(String, String)],
        was: &BTreeSet<String>,
        now: &BTreeSet<String>,
    ) {
        let mut renames = renames_since(renamed, was, now);
        if renames.is_empty() {
            return;
        }
        // One another file still has stays.
        let there = self.project_clip_names().clips;
        renames.retain(|was, _| !there.contains(was));
        self.rename_in_tables(Kind::Clip, &renames);
    }

    /// Has every table's cells follow a sound's or saved entity's file, `from`
    /// renamed to `to`.
    pub(super) fn follow_file_in_tables(&mut self, from: &str, to: &str) {
        let name = |path: &str| {
            let file = path.rsplit('/').next().unwrap_or(path);
            super::code_cards::game_name(file.split('.').next().unwrap_or(file))
        };
        let (Some(was), Some(now), Some(library)) = (name(from), name(to), &self.library) else {
            return;
        };
        if was == now {
            return;
        }
        let kind = |path: &str| library.at(path).map(|e| e.kind);
        let (kind, files) = match kind(to) {
            Some(kind) if kind.is_entity() => {
                (Kind::Entity, super::code_cards::thing_files(library))
            }
            _ => (Kind::Sound, super::code_cards::sound_files(library)),
        };
        // Another file may still be called so, or this may be neither.
        let has = |name: &str| files.iter().any(|(n, _)| n == name);
        if has(&now) && !has(&was) {
            self.rename_in_tables(kind, &[(was, now)].into());
        }
    }
}

#[cfg(test)]
#[path = "table_things_tests.rs"]
mod tests;
