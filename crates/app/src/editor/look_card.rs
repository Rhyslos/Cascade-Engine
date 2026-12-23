//! The Look card: the picture or clips an entity shows, its piece, cut, tint
//! and stretch, for one or several picked at once; and the choices its
//! dropdowns offer.

use super::component_menu::Adding;
use super::properties::{Pending, Picked, axis_name};
use crate::ui::fields::{self, Axis, Number};
use crate::ui::theme::{colour, text};
use crate::ui::widgets;
use eframe::egui::{self};
use game::world::Look;

/// How they look: the first's look, `shown`, with what differs among
/// `looks` (and in being `hidden`) said. The change made, and whether a
/// field is held.
#[allow(clippy::too_many_arguments)]
pub(super) fn look_card(
    ui: &mut egui::Ui,
    picked: &Picked,
    looks: &[Option<Look>],
    hidden: &[bool],
    shown: &mut Look,
    choices: &Choices<'_>,
    pending: &mut Pending,
    adding: &mut Adding,
) -> (LookChange, bool) {
    let many = picked.many();
    let differ = |same: &dyn Fn(&Look) -> bool| looks.iter().flatten().any(|l| !same(l));
    let mixed_picture = differ(&|l| l.picture == shown.picture);
    let mixed_piece = differ(&|l| l.piece == shown.piece);
    let mixed_clips =
        differ(&|l| l.clips.as_ref().map(|c| &c.file) == shown.clips.as_ref().map(|c| &c.file));
    let mixed_tint = differ(&|l| l.tint == shown.tint);
    let first_hidden = hidden.first().copied().unwrap_or(false);
    let mixed_visible = hidden.iter().any(|h| *h != first_hidden);
    let mut visible = !first_hidden;
    let mut look_change = LookChange::None;
    let mut holding = false;
    let remove_asked = std::cell::Cell::new(false);
    let remove_words = if many {
        "Remove their looks"
    } else {
        "Remove the look"
    };
    fields::card_folding(
        ui,
        "Look",
        |ui| {
            if widgets::menu_row(ui, remove_words, "").clicked() {
                remove_asked.set(true);
                ui.close();
            }
        },
        |ui| {
            fields::row(ui, "Animations", |ui| {
                let files = choices.clips_files;
                let now = shown.clips.as_ref().map(|c| c.file.as_str());
                let (names, at) = clips_names(files, now, mixed_clips);
                let mut chosen = at;
                if fields::dropdown(ui, "Animations", &mut chosen, &names, f32::INFINITY)
                    && chosen != at
                    && let Some(file) = chosen_clips(files, now, mixed_clips, chosen)
                {
                    shown.clips = file
                        .as_deref()
                        .map(|key| game::clips::Playing::new(key, ""));
                    look_change = LookChange::ClipsFile(file);
                    pending.step = Some(picked.change("animations"));
                }
            });
            if let (Some(playing), false, Some(clips)) =
                (shown.clips.as_mut(), mixed_clips, choices.clips)
            {
                clip_rows(ui, playing, clips, &mut look_change, &mut |what| {
                    pending.step = Some(picked.change(what));
                });
            }
            if shown.clips.is_none() {
                fields::row(ui, "Picture", |ui| {
                    let pictures = choices.pictures;
                    let chosen_key = if mixed_picture {
                        // Several pictures: the first row says so, and
                        // the rest are every picture.
                        let mut names: Vec<&str> = vec!["Several pictures"];
                        names.extend(pictures.iter().map(|(_, name)| name.as_str()));
                        let seen = thumbs_after(choices.thumbs, 1);
                        let mut chosen = 0;
                        fields::picture_dropdown(
                            ui,
                            "Picture",
                            &mut chosen,
                            &names,
                            &seen,
                            f32::INFINITY,
                        )
                        .then(|| chosen.checked_sub(1))
                        .flatten()
                        .and_then(|n| pictures.get(n))
                        .map(|(key, _)| key.clone())
                    } else {
                        let (names, known) = picture_names(pictures, &shown.picture);
                        let seen = thumbs_after(choices.thumbs, usize::from(known.is_none()));
                        let mut chosen = known.unwrap_or(0);
                        fields::picture_dropdown(
                            ui,
                            "Picture",
                            &mut chosen,
                            &names,
                            &seen,
                            f32::INFINITY,
                        )
                        .then(|| picture_key(pictures, known, chosen))
                        .flatten()
                    };
                    if let Some(key) = chosen_key {
                        shown.picture.clone_from(&key);
                        shown.piece = None;
                        look_change = LookChange::Picture(key);
                        pending.step = Some(picked.change("picture"));
                    }
                });
                if !mixed_picture && (!choices.pieces.is_empty() || shown.piece.is_some()) {
                    fields::row(ui, "Piece", |ui| {
                        let (mut names, now) = piece_names(choices.pieces, shown.piece.as_deref());
                        let now = if mixed_piece {
                            names.insert(0, "Several pieces");
                            0
                        } else {
                            now
                        };
                        let mut chosen = now;
                        if fields::dropdown(ui, "Piece", &mut chosen, &names, f32::INFINITY)
                            && let Some(piece) = chosen
                                .checked_sub(usize::from(mixed_piece))
                                .and_then(|row| {
                                    chosen_piece(choices.pieces, shown.piece.as_deref(), row)
                                })
                        {
                            shown.piece = piece.clone();
                            look_change = LookChange::Piece(piece);
                            pending.step = Some(picked.change("piece"));
                        }
                    });
                }
                // One shape cut from the picture by hand, for one
                // entity with a picture.
                if !many && !mixed_picture && shown.picture != game::world::NO_PICTURE {
                    fields::row(ui, "Cut", |ui| {
                        let said = match shown.cut_part() {
                            Some([x, y, w, h]) => format!("x {x}, y {y} · {w} × {h} px"),
                            None => "Whole picture".to_string(),
                        };
                        if widgets::dashed_button(ui, "Atlas…")
                            .on_hover_text(
                                "Cut out the one shape this sprite shows from its picture",
                            )
                            .clicked()
                        {
                            adding.atlas = true;
                        }
                        widgets::label(ui, &said, text::row(), colour::TEXT_BODY);
                    });
                }
            }
            fields::row(ui, "Visible", |ui| {
                let r = fields::checkbox_of(ui, "Visible", &mut visible, mixed_visible);
                if r.changed() {
                    look_change = LookChange::Visible(visible);
                    let who = if many {
                        format!("{} entities", picked.ids.len())
                    } else {
                        picked.name.clone()
                    };
                    pending.step = Some(if visible {
                        format!("Show {who} as the game starts")
                    } else {
                        format!("Hide {who} as the game starts")
                    });
                }
                if !visible && !mixed_visible {
                    widgets::label(ui, "Hidden as it starts", text::row(), colour::TEXT_META);
                }
            });
            fields::row(ui, "Tint", |ui| {
                let (changed, open) = fields::colour_box(ui, "Tint", &mut shown.tint, mixed_tint);
                if changed {
                    look_change = LookChange::Tint(shown.tint);
                    pending.step = Some(picked.change("tint"));
                }
                holding |= open;
            });
            if let Some(palettes) = choices.palettes {
                fields::row(ui, "Palette", |ui| {
                    let mixed = differ(&|l| l.palette == shown.palette);
                    let known = palette_row(ui, palettes, mixed, shown, &mut look_change);
                    if matches!(look_change, LookChange::Palette(_)) {
                        pending.step = Some(picked.change("palette"));
                    }
                    let (label, tip) = if known {
                        (
                            "Edit…",
                            "Change this palette's colours, everywhere it's used",
                        )
                    } else {
                        ("New…", "Make a palette from this picture's colours")
                    };
                    if widgets::dashed_button(ui, label)
                        .on_hover_text(tip)
                        .clicked()
                    {
                        adding.palette = true;
                    }
                });
            }
            // Stretched across and up: a bar, a stretched platform.
            fields::row(ui, "Stretch", |ui| {
                let width = fields::share_of(ui, 2);
                let mut stretch = shown.stretch;
                for (n, axis) in [(0, Axis::X), (1, Axis::Y)] {
                    let number = Number {
                        speed: 0.01,
                        decimals: 2,
                        range: 0.0..=f64::from(game::world::MOST_STRETCH),
                        ..Number::default()
                    }
                    .on(axis);
                    let r = fields::number_box(
                        ui,
                        &format!("Stretch {}", axis_name(axis)),
                        &mut stretch[n],
                        &number,
                        width,
                    );
                    holding |= pending.note(&r, || picked.change("stretch"));
                }
                if stretch != shown.stretch {
                    shown.stretch = stretch;
                    look_change = LookChange::Stretch(stretch);
                }
            });
        },
    );
    if remove_asked.get() {
        look_change = LookChange::Remove;
    }
    if look_change == LookChange::Remove {
        pending.step = Some(if many {
            format!("Remove {} entities' looks", picked.ids.len())
        } else {
            format!("Remove {}'s look", picked.name)
        });
    }
    (look_change, holding)
}

/// The Palette dropdown: the picture's own colours, then `palettes`.
/// Whether one the project has is chosen, for what's beside it.
fn palette_row(
    ui: &mut egui::Ui,
    palettes: &[String],
    mixed: bool,
    shown: &mut Look,
    change: &mut LookChange,
) -> bool {
    let mut names = vec!["Own colours"];
    names.extend(palettes.iter().map(String::as_str));
    let now = if mixed {
        None
    } else {
        Some(shown.palette.as_deref().unwrap_or("Own colours"))
    };
    let missing = if mixed {
        "Several palettes"
    } else {
        "A missing palette"
    };
    let (rows, at) = named_choice(&names, now, missing);
    let mut chosen = at;
    // Room for the wider button, so the dropdown keeps its size.
    let button = widgets::plain_width(ui, "New…") + ui.spacing().item_spacing.x;
    let width = (ui.available_width() - button).max(0.0);
    if fields::dropdown(ui, "Palette", &mut chosen, &rows, width)
        && chosen != at
        && let Some(Some(name)) = chosen_named(&names, now, chosen)
    {
        shown.palette = (name != "Own colours").then(|| name.into());
        *change = LookChange::Palette(shown.palette.clone());
    }
    !mixed
        && shown.palette.is_some()
        && palettes
            .iter()
            .any(|p| Some(&**p) == shown.palette.as_deref())
}

/// What was done to the looks of what's picked.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum LookChange {
    None,
    Picture(String),
    Piece(Option<String>),
    Tint([f32; 4]),
    /// Drawn in a palette, or in its own colours.
    Palette(Option<Box<str>>),
    Stretch([f32; 2]),
    /// Shown, or hidden, as the game starts.
    Visible(bool),
    /// Plays a clips file (by ID), or none.
    ClipsFile(Option<String>),
    Clip(String),
    /// Shown in one of the clips file's looks, or its own picture.
    ClipLook(Option<String>),
    Facing(game::clips::Facing),
    Remove,
    Add,
}

impl LookChange {
    /// Makes the change on `entity`; `first` is the look the card showed,
    /// before it.
    pub(super) fn make(&self, entity: &mut game::world::Entity, first: Option<&Look>) {
        match self {
            LookChange::None => {}
            LookChange::Picture(key) => {
                if let Some(look) = &mut entity.look {
                    look.picture.clone_from(key);
                    look.piece = None;
                    look.cut = None;
                }
            }
            LookChange::Piece(piece) => {
                // Pieces belong to one picture: only looks showing the
                // first's picture take the piece.
                if let Some(look) = entity
                    .look
                    .as_mut()
                    .filter(|l| first.is_some_and(|f| f.picture == l.picture))
                {
                    look.piece.clone_from(piece);
                    look.cut = None;
                }
            }
            LookChange::Tint(tint) => {
                if let Some(look) = &mut entity.look {
                    look.tint = *tint;
                }
            }
            LookChange::Palette(palette) => {
                if let Some(look) = &mut entity.look {
                    look.palette.clone_from(palette);
                }
            }
            LookChange::Stretch(stretch) => {
                if let Some(look) = &mut entity.look {
                    look.stretch = *stretch;
                }
            }
            LookChange::Visible(visible) => {
                entity.hidden = !*visible;
            }
            LookChange::ClipsFile(file) => {
                if let Some(look) = &mut entity.look {
                    look.clips = file
                        .as_deref()
                        .map(|key| game::clips::Playing::new(key, ""));
                }
            }
            LookChange::Clip(_) | LookChange::ClipLook(_) | LookChange::Facing(_) => {
                // A clip's choices belong to one clips file: only looks
                // playing the first's file take them.
                let file = first.and_then(|l| l.clips.as_ref()).map(|c| c.file.clone());
                if let Some(playing) = entity
                    .look
                    .as_mut()
                    .and_then(|l| l.clips.as_mut())
                    .filter(|c| Some(&c.file) == file.as_ref())
                {
                    match self {
                        LookChange::Clip(clip) => playing.clip.clone_from(clip),
                        LookChange::ClipLook(look) => playing.look.clone_from(look),
                        LookChange::Facing(facing) => playing.facing = *facing,
                        _ => {}
                    }
                }
            }
            LookChange::Remove => entity.look = None,
            LookChange::Add => {
                if entity.look.is_none() {
                    entity.look = Some(Look::new(game::world::NO_PICTURE));
                }
            }
        }
    }
}

/// What a look's dropdowns offer: the pictures, as their key and name, the
/// pieces the look's picture is cut into, by name, the clips files, as
/// their key and name, and the clips file the look plays, read.
pub(super) struct Choices<'a> {
    pub(super) pictures: &'a [(String, String)],
    /// Each of `pictures`' thumbnail, in their order.
    pub(super) thumbs: &'a [Option<(egui::TextureId, [u32; 2])>],
    pub(super) pieces: &'a [String],
    pub(super) clips_files: &'a [(String, String)],
    pub(super) clips: Option<&'a game::clips::Clips>,
    /// The project's palettes, by name; none with no project.
    pub(super) palettes: Option<&'a [String]>,
}

/// A look's rows for the clips it plays: which clip, the clips file's
/// look it's shown in, and for a clip of four or eight ways, the way it
/// faces. A choice changes `playing`, is noted in `change`, and `step`
/// is told what changed.
pub(super) fn clip_rows(
    ui: &mut egui::Ui,
    playing: &mut game::clips::Playing,
    clips: &game::clips::Clips,
    change: &mut LookChange,
    step: &mut dyn FnMut(&str),
) {
    let clip_names: Vec<&str> = clips.clips.iter().map(|c| c.name.as_str()).collect();
    fields::row(ui, "Plays", |ui| {
        let (names, at) = named_choice(&clip_names, Some(&playing.clip), "A missing animation");
        let mut chosen = at;
        if fields::dropdown(ui, "Plays", &mut chosen, &names, f32::INFINITY)
            && chosen != at
            && let Some(Some(clip)) = chosen_named(&clip_names, Some(&playing.clip), chosen)
        {
            playing.clip = clip.clone();
            *change = LookChange::Clip(clip);
            step("animation");
        }
    });
    let look_names: Vec<&str> = clips.looks.iter().map(|l| l.name.as_str()).collect();
    if !look_names.is_empty() || playing.look.is_some() {
        fields::row(ui, "Shown in", |ui| {
            let mut offered = vec!["Its own picture"];
            offered.extend(&look_names);
            let now = playing.look.as_deref().unwrap_or("Its own picture");
            let (names, at) = named_choice(&offered, Some(now), "A missing look");
            let mut chosen = at;
            if fields::dropdown(ui, "Shown in", &mut chosen, &names, f32::INFINITY)
                && chosen != at
                && let Some(Some(name)) = chosen_named(&offered, Some(now), chosen)
            {
                let look = (name != "Its own picture").then_some(name);
                playing.look.clone_from(&look);
                *change = LookChange::ClipLook(look);
                step("animations' look");
            }
        });
    }
    let ways = clips
        .clip(&playing.clip)
        .map_or(game::clips::Ways::One, |c| c.ways);
    if ways != game::clips::Ways::One {
        fields::row(ui, "Facing", |ui| {
            let facings = game::clips::Facing::of(ways);
            let names: Vec<&str> = facings.iter().map(|f| f.word()).collect();
            let (names, at) = named_choice(&names, Some(playing.facing.word()), "Between");
            let mut chosen = at;
            if fields::dropdown(ui, "Facing", &mut chosen, &names, f32::INFINITY)
                && chosen != at
                && let Some(facing) = facings.get(chosen - usize::from(names.len() > facings.len()))
            {
                playing.facing = *facing;
                *change = LookChange::Facing(*facing);
                step("facing");
            }
        });
    }
}

/// A dropdown's names for choosing one of `names`, and which is chosen
/// now: `missing` first when `now` is none of them.
pub(super) fn named_choice<'a>(
    names: &[&'a str],
    now: Option<&str>,
    missing: &'a str,
) -> (Vec<&'a str>, usize) {
    match names.iter().position(|n| Some(*n) == now) {
        Some(at) => (names.to_vec(), at),
        None => {
            let mut shown = vec![missing];
            shown.extend(names);
            (shown, 0)
        }
    }
}

/// The name chosen as row `chosen` of [`named_choice`]'s list: none for
/// the missing one.
pub(super) fn chosen_named(
    names: &[&str],
    now: Option<&str>,
    chosen: usize,
) -> Option<Option<String>> {
    let missing = !names.iter().any(|n| Some(*n) == now);
    let row = if missing {
        chosen.checked_sub(1)?
    } else {
        chosen
    };
    names.get(row).map(|n| Some((*n).to_string()))
}

/// The names the Clips dropdown shows, and which is chosen now: None
/// (the look shows a picture), then the clips files, after "Several
/// clips" when the picked differ, or "Missing clips" when the look plays
/// a file that's gone.
pub(super) fn clips_names<'a>(
    files: &'a [(String, String)],
    now: Option<&str>,
    mixed: bool,
) -> (Vec<&'a str>, usize) {
    let mut names = vec!["None"];
    names.extend(files.iter().map(|(_, name)| name.as_str()));
    let at = match now {
        None => Some(0),
        Some(key) => files.iter().position(|(k, _)| k == key).map(|n| n + 1),
    };
    match (mixed, at) {
        (false, Some(at)) => (names, at),
        (true, _) => {
            names.insert(0, "Several animations");
            (names, 0)
        }
        (false, None) => {
            names.insert(0, "Missing animations");
            (names, 0)
        }
    }
}

/// The clips file chosen as row `chosen` of [`clips_names`]'s list:
/// `Some(None)` for None, `Some(Some(key))` for a file, and none for the
/// first row when it says "Several" or "Missing".
pub(super) fn chosen_clips(
    files: &[(String, String)],
    now: Option<&str>,
    mixed: bool,
    chosen: usize,
) -> Option<Option<String>> {
    let known = now.is_none_or(|key| files.iter().any(|(k, _)| k == key));
    let row = if mixed || !known {
        chosen.checked_sub(1)?
    } else {
        chosen
    };
    match row {
        0 => Some(None),
        n => files.get(n - 1).map(|(key, _)| Some(key.clone())),
    }
}

/// The names a look's piece dropdown shows, and which is chosen now:
/// "Whole picture", then the pieces, after "A missing piece" when the look
/// names a piece that's gone.
pub(super) fn piece_names<'a>(pieces: &'a [String], now: Option<&str>) -> (Vec<&'a str>, usize) {
    let mut names: Vec<&str> = vec!["Whole picture"];
    names.extend(pieces.iter().map(String::as_str));
    match now {
        None => (names, 0),
        Some(name) => match pieces.iter().position(|p| p == name) {
            Some(n) => (names, n + 1),
            None => {
                names.insert(0, "A missing piece");
                (names, 0)
            }
        },
    }
}

/// The piece chosen as row `chosen` of [`piece_names`]'s list: `Some(None)`
/// for the whole picture, `Some(Some(name))` for a piece, and `None` for
/// the missing one (nothing to change to).
pub(super) fn chosen_piece(
    pieces: &[String],
    now: Option<&str>,
    chosen: usize,
) -> Option<Option<String>> {
    let missing = now.is_some_and(|name| !pieces.iter().any(|p| p == name));
    let row = if missing {
        chosen.checked_sub(1)?
    } else {
        chosen
    };
    match row {
        0 => Some(None),
        n => pieces.get(n - 1).map(|p| Some(p.clone())),
    }
}

/// The names a look's picture dropdown shows, and which is chosen now:
/// the pictures' names, after "A missing picture" when the look's key is
/// none of theirs.
/// `thumbs` with `first` rows of nothing to see before them, for a list
/// whose first rows aren't pictures ("Several pictures").
pub(super) fn thumbs_after(
    thumbs: &[Option<(egui::TextureId, [u32; 2])>],
    first: usize,
) -> Vec<Option<(egui::TextureId, [u32; 2])>> {
    std::iter::repeat_n(None, first)
        .chain(thumbs.iter().copied())
        .collect()
}

pub(super) fn picture_names<'a>(
    pictures: &'a [(String, String)],
    key: &str,
) -> (Vec<&'a str>, Option<usize>) {
    let mut names: Vec<&str> = pictures.iter().map(|(_, name)| name.as_str()).collect();
    match pictures.iter().position(|(k, _)| k == key) {
        Some(n) => (names, Some(n)),
        None => {
            names.insert(0, "A missing picture");
            (names, None)
        }
    }
}

/// The key of the picture chosen as row `chosen` of [`picture_names`]'s
/// list; none for the missing one.
pub(super) fn picture_key(
    pictures: &[(String, String)],
    known: Option<usize>,
    chosen: usize,
) -> Option<String> {
    let n = if known.is_some() {
        chosen
    } else {
        chosen.checked_sub(1)?
    };
    pictures.get(n).map(|(key, _)| key.clone())
}
