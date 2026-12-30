//! Problems: mistakes in the level and the project's files, each saying
//! what's wrong in plain words and pointing at its cause, an entity or a
//! file. They're found again twice a second (`find`); the Problems tab
//! lists them, a click on one going to its cause, and the status bar
//! counts them.

use super::doc_tabs::Front;
use crate::library::{AssetId, Kind, Library, Piece};
use game::clips::Clips;
use game::world::{EntityId, World};
use std::collections::{HashMap, HashSet};
use std::time::SystemTime;

/// How bad a problem is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Weight {
    /// Something won't work: a missing picture, a damaged file.
    Error,
    /// Something works but likely not as meant: a clip with no frames.
    Warning,
}

/// What a problem points at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Cause {
    /// An entity in the level.
    Entity(EntityId),
    /// A file, by its place in the Library.
    File(String),
    /// A node of a flow: the flow's place in the Library, the own node it's
    /// inside, if it is, and its ID.
    Flow(String, Option<String>, String),
    /// The level itself: its own code, shown with nothing picked.
    Level,
}

/// One mistake.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Problem {
    pub(crate) weight: Weight,
    /// What's wrong, in plain words.
    pub(crate) words: String,
    /// Where: the entity's or file's name, shown quietly after the words.
    pub(crate) place: String,
    pub(crate) cause: Cause,
}

/// Every problem as text to paste elsewhere, a line each: whether it's
/// an error or a warning, what's wrong, and where.
pub(super) fn problems_text(problems: &[Problem]) -> String {
    problems
        .iter()
        .map(|p| {
            let weight = match p.weight {
                Weight::Error => "Error",
                Weight::Warning => "Warning",
            };
            format!("{weight}: {} ({})\n", p.words, p.place)
        })
        .collect()
}

/// The pieces of the picture with look key `key` in `library`, if it's a
/// picture there.
fn picture_in<'a>(library: Option<&'a Library>, key: &str) -> Option<&'a crate::library::Entry> {
    let id = AssetId::parse(key)?;
    library?.get(&id).filter(|e| e.kind.is_picture())
}

/// On legacy movement, characters among bodies: a body they may fall through.
fn legacy_among_bodies(world: &World) -> Option<Problem> {
    let (id, body) = world
        .iter()
        .find(|(_, e)| e.body.as_deref().is_some_and(game::body::Body::is_loose))?;
    world.iter().find(|(_, e)| e.character.is_some())?;
    Some(Problem {
        weight: Weight::Warning,
        words: format!(
            "Characters may fall through bodies such as {}, as this game moves by legacy movement: choose Full in File › Project settings › Physics",
            body.name
        ),
        place: body.name.clone(),
        cause: Cause::Entity(id),
    })
}

/// Joints that hold nothing, and those between a body and one more than a
/// hundred times as heavy, which it can't hold well.
fn joint_problems(world: &World) -> Vec<Problem> {
    let is_solid = |entity: &game::world::Entity| {
        let is = entity.in3d.as_deref();
        entity.collider.is_some() || is.is_some_and(|is| is.collider.is_some())
    };
    let weighs = |id: EntityId| {
        let entity = world.get(id)?;
        if let Some(is) = entity.in3d.as_deref() {
            let weight = is.body.as_ref()?.weight;
            return weight.or_else(|| world.weight3(id));
        }
        let body = entity.body.as_deref()?;
        body.weight.filter(|_| body.is_loose())
    };
    let mut found = Vec::new();
    for (id, entity) in world.iter() {
        let Some(joint) = entity.joint.as_deref().filter(|j| !j.off) else {
            continue;
        };
        // Whose body it is: its own, or its nearest parent's.
        let body_of = |id: EntityId| {
            let mut at = Some(id);
            while let Some(here) = at {
                let entity = world.get(here)?;
                let is = entity.in3d.as_deref();
                if entity.body.is_some() || is.is_some_and(|is| is.body.is_some()) {
                    return Some(here);
                }
                at = entity.parent();
            }
            None
        };
        let other = joint.to.filter(|to| world.get(*to).is_some());
        let other = other.and_then(body_of);
        // What has only a collider can hold something that has a body.
        let own = body_of(id).or(other.filter(|_| is_solid(entity)));
        let uneven = own
            .and_then(weighs)
            .zip(other.and_then(weighs))
            .map(|(a, b)| a.max(b) / a.min(b).max(f32::EPSILON));
        let gone = joint.to.is_some_and(|to| world.get(to).is_none());
        let words = match (own, uneven) {
            _ if gone => format!(
                "What {} was joined to is gone, so its joint holds nothing: choose another under Joined to on its Joint card, or remove the joint",
                entity.name
            ),
            (None, _) => format!(
                "{}'s joint holds nothing, as neither it nor a parent has a Body: give it one with + Component › Body",
                entity.name
            ),
            (_, Some(uneven)) if uneven > 100.0 => format!(
                "{} is joined to something {uneven:.0} times heavier or lighter, which its joint can't hold well: bring their weights nearer, on their Body cards",
                entity.name
            ),
            _ => continue,
        };
        found.push(Problem {
            weight: Weight::Warning,
            words,
            place: entity.name.clone(),
            cause: Cause::Entity(id),
        });
    }
    found
}

/// The level's problems: looks and tile maps whose pictures are missing,
/// can't be read (`unreadable`, by look key), or whose pieces are gone,
/// and looks whose clips file is missing, or whose clip or look isn't in
/// it (as `clips_of` reads it, by ID; not checked when it gives none).
pub(crate) fn in_level<'c>(
    world: &World,
    library: Option<&Library>,
    unreadable: &HashSet<String>,
    clips_of: &dyn Fn(&str) -> Option<&'c game::clips::Clips>,
) -> Vec<Problem> {
    let mut found = Vec::new();
    for (id, entity) in world.iter() {
        let mut problem = |weight, words: String| {
            found.push(Problem {
                weight,
                words,
                place: entity.name.clone(),
                cause: Cause::Entity(id),
            });
        };
        if entity
            .collider
            .as_ref()
            .is_some_and(|c| c.shape == game::colliders::Shape::Tiles)
            && entity.tiles.is_none()
        {
            problem(
                Weight::Warning,
                format!(
                    "{}'s collider is its tiles, but it has no tile map",
                    entity.name
                ),
            );
        }
        if let Some(why) = entity
            .collider
            .as_ref()
            .and_then(game::bodies::shape_problem)
        {
            problem(
                Weight::Warning,
                format!("{}'s collider can't be used as it is. {why}", entity.name),
            );
        }
        if entity
            .body
            .as_deref()
            .is_some_and(game::body::Body::is_loose)
            && !game::bodies::has_shape(world, id)
        {
            problem(
                Weight::Warning,
                format!(
                    "{} has a body but no shape, so nothing touches it: give it a collider with + Component",
                    entity.name
                ),
            );
        }
        if let Some(sound) = entity.sound.as_deref()
            && library
                .and_then(|l| l.get(&AssetId::parse(&sound.sound)?))
                .is_none()
        {
            problem(
                Weight::Warning,
                format!(
                    "{}'s sound is gone from the project, or none is chosen: choose one on its Sound card",
                    entity.name
                ),
            );
        }
        if let Some(model) = entity.in3d.as_deref().and_then(|is| is.model.as_ref())
            && library
                .and_then(|l| l.get(&AssetId::parse(&model.file)?))
                .is_none()
        {
            problem(
                Weight::Error,
                format!(
                    "{}'s model is missing: choose another on its Model card, or bring the file back",
                    entity.name
                ),
            );
        }
        let along = entity.in3d.iter().filter_map(|is| is.line.as_deref());
        for own in along.flat_map(|line| &line.along) {
            let is_gone = !own.file.is_empty()
                && library
                    .and_then(|l| l.get(&AssetId::parse(&own.file)?))
                    .is_none();
            if is_gone {
                problem(
                    Weight::Error,
                    format!(
                        "{} along {} is a model that's missing: delete it on the line's card, or bring the file back",
                        own.name, entity.name
                    ),
                );
            }
        }
        if let Some(playing) = entity.look.as_ref().and_then(|l| l.clips.as_ref()) {
            let file = library.and_then(|l| l.get(&AssetId::parse(&playing.file)?));
            match (file, clips_of(&playing.file)) {
                (None, _) => problem(
                    Weight::Error,
                    format!("{}'s animations are missing", entity.name),
                ),
                (Some(file), Some(clips)) if clips.clip(&playing.clip).is_none() => problem(
                    Weight::Error,
                    format!(
                        "{}'s animation, {}, isn't in {}",
                        entity.name,
                        playing.clip,
                        file.name()
                    ),
                ),
                (Some(file), Some(clips))
                    if playing
                        .look
                        .as_ref()
                        .is_some_and(|name| !clips.looks.iter().any(|l| l.name == *name)) =>
                {
                    problem(
                        Weight::Error,
                        format!(
                            "{}'s look, {}, isn't in {}",
                            entity.name,
                            playing.look.as_deref().unwrap_or_default(),
                            file.name()
                        ),
                    );
                }
                (Some(file), Some(clips)) => {
                    if let Some(c) = entity.character.as_deref().filter(|c| c.top_down) {
                        for (clip, does) in [(&c.walk_clip, "walking"), (&c.stand_clip, "standing")]
                        {
                            if !clip.is_empty() && clips.clip(clip).is_none() {
                                problem(
                                    Weight::Error,
                                    format!(
                                        "{}'s {does} animation, {clip}, isn't in {}: choose another on its Character card",
                                        entity.name,
                                        file.name()
                                    ),
                                );
                            }
                        }
                    }
                }
                _ => {}
            }
        } else if let Some(look) = &entity.look
            && look.picture != game::world::NO_PICTURE
        {
            match picture_in(library, &look.picture) {
                None => problem(
                    Weight::Error,
                    format!("{}'s picture is missing", entity.name),
                ),
                Some(picture) if unreadable.contains(&look.picture) => {
                    problem(
                        Weight::Error,
                        format!(
                            "{}'s picture, {}, can't be read",
                            entity.name,
                            picture.name()
                        ),
                    );
                }
                Some(picture) => {
                    if let Some(piece) = &look.piece
                        && !picture.pieces.iter().any(|p| p.name == *piece)
                    {
                        problem(
                            Weight::Error,
                            format!(
                                "{}'s piece, {piece}, isn't in {} any more",
                                entity.name,
                                picture.name()
                            ),
                        );
                    }
                }
            }
        }
        if let Some(shows) = entity.strand.as_deref().and_then(|s| s.shows.as_ref())
            && !shows.picture.is_empty()
        {
            let on_card = "choose another on its Strands card";
            match picture_in(library, &shows.picture) {
                None => problem(
                    Weight::Error,
                    format!("{}'s strands' picture is missing: {on_card}", entity.name),
                ),
                Some(picture) => {
                    let has = |piece: &String| picture.pieces.iter().any(|p| p.name == *piece);
                    if let Some(piece) = shows.piece.as_ref().filter(|p| !has(p)) {
                        problem(
                            Weight::Error,
                            format!(
                                "{}'s strands' piece, {piece}, isn't in {} any more: {on_card}",
                                entity.name,
                                picture.name()
                            ),
                        );
                    }
                }
            }
        }
        let lost_file = entity.tiles.as_deref().is_some_and(|map| {
            !map.file.is_empty()
                && library.is_some_and(|l| {
                    AssetId::parse(&map.file)
                        .and_then(|id| l.get(&id))
                        .is_none()
                })
        });
        if lost_file {
            problem(
                Weight::Error,
                format!(
                    "{}'s tile map file is missing: saving keeps its tiles in the level",
                    entity.name
                ),
            );
        } else if let Some(map) = entity.tiles.as_ref().filter(|map| !map.tiles.is_empty()) {
            // Tiles of its file: each painted one is one of them, and each
            // of their pictures is there.
            let mut gone: Vec<&str> = map
                .cells()
                .map(|(_, t)| t)
                .filter(|t| map.tile(t).is_none())
                .collect::<HashSet<&str>>()
                .into_iter()
                .collect();
            gone.sort_unstable();
            if !gone.is_empty() {
                problem(
                    Weight::Error,
                    format!(
                        "{} paints tiles its tile map doesn't have any more: {}. Paint over them, or add them again on its page",
                        entity.name,
                        gone.join(", ")
                    ),
                );
            }
            let pictures: HashSet<&str> = map.tiles.iter().map(|t| t.picture.as_str()).collect();
            let mut missing: Vec<&str> = pictures
                .into_iter()
                .filter(|p| picture_in(library, p).is_none())
                .collect();
            missing.sort_unstable();
            if !missing.is_empty() {
                problem(
                    Weight::Error,
                    format!(
                        "{}'s tile map shows {} picture(s) that are missing from the project: add them back, or take their tiles off its page",
                        entity.name,
                        missing.len()
                    ),
                );
            }
        } else if let Some(map) = entity
            .tiles
            .as_ref()
            .filter(|map| map.picture != game::world::NO_PICTURE)
        {
            // A map with no picture yet shows the placeholder, as a look
            // does: not a problem.
            match picture_in(library, &map.picture) {
                None => problem(
                    Weight::Error,
                    format!("{}'s tiles' picture is missing", entity.name),
                ),
                Some(picture) if picture.pieces.is_empty() => {
                    problem(
                        Weight::Error,
                        format!(
                            "{}'s tiles' picture, {}, isn't cut into pieces: cut it in a sprite sheet",
                            entity.name,
                            picture.name()
                        ),
                    );
                }
                Some(picture) => {
                    let names: HashSet<&str> =
                        picture.pieces.iter().map(|p| p.name.as_str()).collect();
                    let gone: HashSet<&str> = map
                        .cells()
                        .map(|(_, t)| t)
                        .filter(|t| !names.contains(t))
                        .collect();
                    if !gone.is_empty() {
                        let mut gone: Vec<&str> = gone.into_iter().collect();
                        gone.sort_unstable();
                        problem(
                            Weight::Error,
                            format!(
                                "{} paints tiles that aren't in {} any more: {}",
                                entity.name,
                                picture.name(),
                                gone.join(", ")
                            ),
                        );
                    }
                }
            }
        }
    }
    found
}

/// One file's problems: a levels or clips file that can't be read, the
/// mistakes in a level other than the open one (`open_level`, by its
/// place in the Library, which is checked live instead), and clips whose
/// pictures or pieces are missing, or that have no frames. `read` gives a
/// file's text by its entry, so tests needn't touch the disk.
pub(crate) fn file_problems(
    entry: &crate::library::Entry,
    library: &Library,
    open_level: Option<&str>,
    read: &mut impl FnMut(&crate::library::Entry) -> Result<String, String>,
) -> Vec<Problem> {
    let mut found = Vec::new();
    {
        let mut problem = |weight, words: String| {
            found.push(Problem {
                weight,
                words,
                place: entry.name().to_string(),
                cause: Cause::File(entry.path.clone()),
            });
        };
        match entry.kind {
            Kind::Level | Kind::Entity | Kind::Sprite => {
                match read(entry)
                    .and_then(|text| game::level::read(&text).map_err(|e| e.to_string()))
                {
                    Err(why) => problem(
                        Weight::Error,
                        format!("{} can't be opened: {why}", entry.name()),
                    ),
                    // Another level's mistakes, found as the open level's
                    // are, each pointing at the level's file.
                    Ok(world) if open_level != Some(entry.path.as_str()) => {
                        for found in in_level(&world, Some(library), &HashSet::new(), &|_| None) {
                            problem(
                                found.weight,
                                format!("{}, in {}", found.words, entry.name()),
                            );
                        }
                    }
                    Ok(_) => {}
                }
            }
            Kind::Clips => match read(entry)
                .and_then(|text| game::clips::read(&text).map_err(|e| e.to_string()))
            {
                Err(why) => problem(
                    Weight::Error,
                    format!("{} can't be read: {why}", entry.name()),
                ),
                Ok(clips) => {
                    for (weight, words) in clip_problems(&clips, library) {
                        problem(weight, words);
                    }
                }
            },
            Kind::Table => {
                if let Err(why) = read(entry)
                    .and_then(|text| game::tables::read(&text).map_err(|e| e.to_string()))
                {
                    problem(
                        Weight::Error,
                        format!("{} can't be read: {why}", entry.name()),
                    );
                }
            }
            Kind::Screen => {
                if let Err(why) = read(entry)
                    .and_then(|text| game::screens::read(&text).map_err(|e| e.to_string()))
                {
                    problem(
                        Weight::Error,
                        format!("{} can't be read: {why}", entry.name()),
                    );
                }
            }
            Kind::Skeleton => match read(entry)
                .and_then(|text| game::skeletons::read(&text).map_err(|e| e.to_string()))
            {
                Err(why) => problem(
                    Weight::Error,
                    format!("{} can't be read: {why}", entry.name()),
                ),
                Ok(skeleton) => {
                    for words in skeleton_problems(&skeleton, library) {
                        problem(Weight::Error, words);
                    }
                }
            },
            // A flow's mistakes come with the game's code, which it's part of.
            Kind::Flow => {}
            Kind::Conversation => match read(entry)
                .and_then(|text| game::conversations::read(&text).map_err(|e| e.to_string()))
            {
                Err(why) => problem(
                    Weight::Error,
                    format!("{} can't be read: {why}", entry.name()),
                ),
                // Its page's problems, as warnings; the speakers are
                // checked on the page, which knows the project's.
                Ok(conversation) => {
                    let said: Vec<String> = conversation
                        .nodes
                        .iter()
                        .filter_map(|n| match &n.kind {
                            game::conversations::Kind::Line { speaker, .. } => {
                                Some(speaker.clone())
                            }
                            _ => None,
                        })
                        .collect();
                    for (_, words) in super::conversation_page::problems(&conversation, &said) {
                        problem(Weight::Warning, format!("In {}, {words}", entry.name()));
                    }
                }
            },
            Kind::Effect => match read(entry)
                .and_then(|text| game::effects::read(&text).map_err(|e| e.to_string()))
            {
                Err(why) => problem(
                    Weight::Error,
                    format!("{} can't be read: {why}", entry.name()),
                ),
                Ok(effect) => {
                    for emitter in &effect.emitters {
                        let started =
                            super::effect_preview::read_effect(library, &emitter.another.effect);
                        let trouble =
                            super::effect_cards::another_trouble(emitter, started.as_ref());
                        if let Some(words) = trouble {
                            problem(Weight::Warning, format!("In {}, {words}", entry.name()));
                        }
                    }
                }
            },
            Kind::Moment => match read(entry).and_then(|text| game::moments::read(&text)) {
                Err(why) => problem(
                    Weight::Error,
                    format!("{} can't be read: {why}", entry.name()),
                ),
                Ok(moment) => {
                    use game::moments::Does;
                    for part in &moment.parts {
                        let (what, file) = match &part.does {
                            Does::Effect { effect } => ("an effect", effect),
                            Does::Sound { sound, .. } => ("a sound", sound),
                            _ => continue,
                        };
                        let there = crate::library::AssetId::parse(file)
                            .is_some_and(|id| library.get(&id).is_some());
                        if !there {
                            problem(
                                Weight::Warning,
                                format!(
                                    "{} plays {what} {}: open it and choose another, or take it out.",
                                    entry.name(),
                                    if file.is_empty() {
                                        "that isn't chosen yet"
                                    } else {
                                        "that's gone from the project"
                                    }
                                ),
                            );
                        }
                    }
                }
            },
            Kind::Look => {
                if let Err(why) = read(entry).and_then(|text| game::look_files::read(&text)) {
                    problem(
                        Weight::Error,
                        format!("{} can't be read: {why}", entry.name()),
                    );
                }
            }
            Kind::States => {
                if let Err(why) = read(entry).and_then(|text| game::states3::read(&text)) {
                    problem(
                        Weight::Error,
                        format!("{} can't be read: {why}", entry.name()),
                    );
                }
            }
            Kind::Material => {
                match read(entry).and_then(|text| game::material_files::read(&text)) {
                    Err(why) => problem(
                        Weight::Error,
                        format!("{} can't be read: {why}", entry.name()),
                    ),
                    Ok(material) => {
                        let is_gone = |file: &&str| {
                            crate::library::AssetId::parse(file)
                                .is_none_or(|id| library.get(&id).is_none())
                        };
                        let like = material.look.inside_like.as_str();
                        if !like.is_empty() && is_gone(&like) {
                            problem(
                                Weight::Warning,
                                format!(
                                    "{} is like a material inside that's gone from the project: open it and choose another, or none.",
                                    entry.name()
                                ),
                            );
                        }
                        if material.look.pictures().any(|file| is_gone(&file)) {
                            problem(
                                Weight::Warning,
                                format!(
                                    "{} has a picture that's gone from the project: open it and choose another, or none.",
                                    entry.name()
                                ),
                            );
                        }
                    }
                }
            }
            Kind::MadeSound => match read(entry).and_then(|text| sound::recipe::read(&text)) {
                Err(why) => problem(
                    Weight::Error,
                    format!("{} can't be read: {why}", entry.name()),
                ),
                Ok(recipe) if recipe.made.is_none() => {
                    let there = |file: &str| {
                        crate::library::AssetId::parse(file).and_then(|id| library.get(&id))
                    };
                    let gone = recipe
                        .recordings
                        .iter()
                        .filter(|r| there(&r.file).is_none())
                        .count();
                    if gone > 0 {
                        problem(
                            Weight::Warning,
                            format!(
                                "{gone} of {}'s recordings {} gone from the project: open it and remove {}.",
                                entry.name(),
                                if gone == 1 { "is" } else { "are" },
                                if gone == 1 { "it" } else { "them" }
                            ),
                        );
                    } else if recipe.picked().next().is_none() {
                        problem(
                            Weight::Warning,
                            format!(
                                "{} has no recording to play: open it and add one, or tick one.",
                                entry.name()
                            ),
                        );
                    }
                }
                Ok(_) => {}
            },
            Kind::Sheet => match read(entry).and_then(|text| crate::sheet::read(&text)) {
                Err(why) => problem(
                    Weight::Error,
                    format!("{} can't be read: {why}", entry.name()),
                ),
                Ok(sheet) => {
                    let found = crate::library::AssetId::parse(&sheet.picture)
                        .and_then(|id| library.get(&id))
                        .is_some_and(|e| e.kind == Kind::Picture);
                    if !found {
                        problem(
                            Weight::Error,
                            format!(
                                "{}'s picture is gone: open it and choose another, or delete it",
                                entry.name()
                            ),
                        );
                    }
                    let size_of = |key: &str| {
                        let picture = library.get(&crate::library::AssetId::parse(key)?)?;
                        image::image_dimensions(library.full_path(picture)).ok()
                    };
                    let own = size_of(&sheet.picture);
                    for look in &sheet.looks {
                        let name = &look.name;
                        match size_of(&look.picture) {
                            None => problem(
                                Weight::Error,
                                format!(
                                    "{}'s look {name} has no picture: choose one in its Looks card",
                                    entry.name()
                                ),
                            ),
                            Some(size) if own.is_some_and(|own| own != size) => problem(
                                Weight::Warning,
                                format!(
                                    "{}'s look {name} isn't the size of its own picture, so its pieces won't line up: choose one that is",
                                    entry.name()
                                ),
                            ),
                            Some(_) => {}
                        }
                    }
                }
            },
            // A map painting with sprite sheets: each sheet there, and no
            // piece name two of them share.
            Kind::TileMap => {
                let map = read(entry).and_then(|text| game::tiles::read(&text));
                let Ok(map) = map else {
                    return found;
                };
                let mut first: Vec<(String, String)> = Vec::new();
                for id in &map.sheets {
                    let sheet = crate::library::AssetId::parse(id).and_then(|k| library.get(&k));
                    let Some(sheet) = sheet else {
                        problem(
                            Weight::Error,
                            format!(
                                "{} paints with a sprite sheet that's gone: open it and take it off, or bring the sheet back",
                                entry.name()
                            ),
                        );
                        continue;
                    };
                    let Ok(pieces) = read(sheet).and_then(|t| crate::sheet::read(&t)) else {
                        continue;
                    };
                    for piece in pieces.pieces {
                        match first.iter().find(|(n, _)| *n == piece.name) {
                            Some((_, other)) if *other != sheet.stem() => problem(
                                Weight::Warning,
                                format!(
                                    "{} paints with {other} and {}, which both have a piece called {}: it uses {other}'s. Rename one of them on its sheet.",
                                    entry.name(),
                                    sheet.stem(),
                                    piece.name
                                ),
                            ),
                            Some(_) => {}
                            None => first.push((piece.name, sheet.stem().to_string())),
                        }
                    }
                }
            }
            // Models are read apart (`model_files.rs`), and say there what's wrong
            // with them: this is what's kept beside one.
            Kind::Model => {
                let is_gone = |key: &str| {
                    crate::library::AssetId::parse(key).is_none_or(|id| library.get(&id).is_none())
                };
                let is = entry.model.as_deref();
                let marks = is.into_iter().flat_map(|is| &is.animations);
                for (key, own) in marks {
                    let mut moments = own.moments.iter().filter(|m| !m.moment.is_empty());
                    if moments.any(|moment| is_gone(&moment.moment)) {
                        problem(
                            Weight::Warning,
                            format!(
                                "{}'s animation {} plays a moment that's gone from the project: open the model, click the animation and choose another.",
                                entry.name(),
                                own.called(key)
                            ),
                        );
                    }
                }
                if is.is_some_and(|is| is.others.iter().any(|key| is_gone(key))) {
                    problem(
                        Weight::Warning,
                        format!(
                            "{} has animations from a file that's gone from the project: open it and take that away, under From other files.",
                            entry.name()
                        ),
                    );
                }
            }
            // Game code's mistakes are found with the whole program
            // (`code_cards.rs`), not file by file.
            Kind::Code
            | Kind::Folder
            | Kind::Picture
            | Kind::Sound
            | Kind::Project
            | Kind::Font
            | Kind::Lines
            | Kind::ModelPart
            | Kind::Other => {}
        }
    }
    found
}

/// Each file's problems as last found, with when the file last changed,
/// its size then, and what it depends on then: a file is checked again only
/// when it or that changed, so a big project isn't read and checked whole
/// twice a second, nor each time something in it is saved.
#[derive(Debug, Default)]
pub(crate) struct CheckedFiles {
    found: HashMap<String, (Option<SystemTime>, u64, u64, Vec<Problem>)>,
    /// What's there, as [`what_s_there`] has it, at a Library's revision.
    looked: Option<(u64, u64)>,
}

/// A number for all a file can name in `library`: its files, their IDs, and
/// the pieces and looks of its pictures. Not what's written in them.
fn what_s_there(library: &Library) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut sum = rustc_hash::FxHasher::default();
    for entry in library.entries() {
        (&entry.path, entry.id.as_ref().map(AssetId::as_str)).hash(&mut sum);
        for piece in &entry.pieces {
            (&piece.name, piece.rect()).hash(&mut sum);
        }
        for look in &entry.looks {
            look.name.hash(&mut sum);
        }
    }
    sum.finish()
}

impl CheckedFiles {
    /// Every file's problems, from what's kept where nothing changed.
    pub(crate) fn find(
        &mut self,
        library: &Library,
        open_level: Option<&str>,
        read: &mut impl FnMut(&crate::library::Entry) -> Result<String, String>,
    ) -> Vec<Problem> {
        let revision = library.revision();
        if self.looked.is_none_or(|(at, _)| at != revision) {
            self.looked = Some((revision, what_s_there(library)));
        }
        let there = self.looked.map_or(0, |(_, there)| there);
        let mut all = Vec::new();
        let mut seen = HashSet::new();
        for entry in library.entries() {
            seen.insert(entry.path.as_str());
            // Most files only name others and their pieces; what's in the
            // others counts for the rest.
            let on = match entry.kind {
                Kind::Level | Kind::Entity | Kind::Sprite => {
                    there ^ u64::from(open_level == Some(entry.path.as_str()))
                }
                Kind::Clips | Kind::Skeleton | Kind::Screen => there,
                _ => revision,
            };
            let stamp = (entry.modified, entry.size, on);
            match self.found.get(&entry.path) {
                Some((when, size, rev, problems)) if (*when, *size, *rev) == stamp => {
                    all.extend(problems.iter().cloned());
                }
                _ => {
                    let problems = file_problems(entry, library, open_level, read);
                    all.extend(problems.iter().cloned());
                    self.found
                        .insert(entry.path.clone(), (stamp.0, stamp.1, stamp.2, problems));
                }
            }
        }
        self.found.retain(|path, _| seen.contains(path.as_str()));
        all
    }
}

/// The mistakes inside one clips file.
/// A skeleton's bones whose pictures, or pieces, aren't in the Library.
fn skeleton_problems(skeleton: &game::skeletons::Skeleton, library: &Library) -> Vec<String> {
    let mut found = Vec::new();
    for bone in skeleton.bones.iter().filter(|b| !b.picture.is_empty()) {
        match picture_in(Some(library), &bone.picture) {
            None => found.push(format!("The bone {}'s picture is missing", bone.name)),
            Some(picture) => {
                if let Some(piece) = &bone.piece
                    && !picture.pieces.iter().any(|p| &p.name == piece)
                {
                    found.push(format!(
                        "The bone {} shows the piece {piece}, which isn't in {}",
                        bone.name,
                        picture.name()
                    ));
                }
            }
        }
    }
    found
}

fn clip_problems(clips: &Clips, library: &Library) -> Vec<(Weight, String)> {
    let mut found = Vec::new();
    let Some(picture) = picture_in(Some(library), &clips.picture) else {
        found.push((Weight::Error, "Its picture is missing".to_string()));
        return found;
    };
    let has = |pieces: &[Piece], name: &str| pieces.iter().any(|p| p.name == name);
    for clip in &clips.clips {
        let frames: Vec<&String> = clip.directions.iter().flat_map(|d| &d.frames).collect();
        if frames.is_empty() {
            found.push((
                Weight::Warning,
                format!("The animation {} has no frames", clip.name),
            ));
        }
        let sounds = clip.sounds.iter().map(|s| ("sound", s.frame, &s.sound));
        let moments = clip.moments.iter().map(|m| ("moment", m.frame, &m.moment));
        for (what, frame, key) in sounds.chain(moments) {
            let there = crate::library::AssetId::parse(key)
                .and_then(|id| library.get(&id))
                .is_some();
            if !there {
                found.push((
                    Weight::Warning,
                    format!(
                        "The {what} on frame {frame} of the animation {} is gone: choose another under the frame, or No {what}",
                        clip.name
                    ),
                ));
            }
        }
        let mut gone: Vec<&str> = frames
            .iter()
            .filter(|f| !has(&picture.pieces, f))
            .map(|f| f.as_str())
            .collect();
        gone.sort_unstable();
        gone.dedup();
        if !gone.is_empty() {
            found.push((
                Weight::Error,
                format!(
                    "The animation {} shows pieces that aren't in {}: {}",
                    clip.name,
                    picture.name(),
                    gone.join(", ")
                ),
            ));
        }
    }
    for look in &clips.looks {
        match picture_in(Some(library), &look.picture) {
            None => found.push((
                Weight::Error,
                format!("The look {}'s picture is missing", look.name),
            )),
            Some(other) => {
                let lacks = picture.pieces.iter().any(|p| !has(&other.pieces, &p.name));
                if lacks {
                    found.push((
                        Weight::Warning,
                        format!(
                            "The look {}'s picture, {}, doesn't have the same pieces",
                            look.name,
                            other.name()
                        ),
                    ));
                }
            }
        }
    }
    found
}

/// Files' texts read for checking, kept until the file changes, so a
/// file is read again only when it's new or changed.
#[derive(Debug, Default)]
pub(crate) struct ReadFiles {
    texts: HashMap<String, Read>,
}

/// A file's text as read, or why it couldn't be, with when the file last
/// changed and its size then.
type Read = (Option<SystemTime>, u64, Result<String, String>);

impl ReadFiles {
    /// `entry`'s text, read from `library`'s folder unless it's known
    /// already and unchanged.
    pub(crate) fn text(
        &mut self,
        library: &Library,
        entry: &crate::library::Entry,
    ) -> Result<String, String> {
        if let Some((when, size, text)) = self.texts.get(&entry.path)
            && *when == entry.modified
            && *size == entry.size
        {
            return text.clone();
        }
        let read = if entry.size as usize > game::clips::MAX_BYTES.max(game::level::MAX_BYTES) {
            Err("it's too big".to_string())
        } else {
            crate::files::read_text(
                &library.full_path(entry),
                game::clips::MAX_BYTES.max(game::level::MAX_BYTES),
            )
        };
        self.texts.insert(
            entry.path.clone(),
            (entry.modified, entry.size, read.clone()),
        );
        read
    }
}

#[cfg(test)]
#[path = "problems_tests.rs"]
mod tests;

/// The game's code's problems: its mistakes, each pointing at its file
/// (and at the Library for the hidden file importing them), the files and
/// tables left out, and each component in `world` whose module is gone or
/// keeps a value its field can't take.
pub(crate) fn code_problems(checked: &crate::code::Checked, world: &World) -> Vec<Problem> {
    let mut found = Vec::new();
    for mistake in &checked.mistakes {
        let (words, place) = if mistake.file.is_empty() {
            (mistake.words.clone(), "Game code".to_string())
        } else {
            (
                format!("{}: {}", crate::code::mistake_place(mistake), mistake.words),
                mistake.file.clone(),
            )
        };
        found.push(Problem {
            weight: Weight::Error,
            words,
            place,
            cause: Cause::File(mistake.file.clone()),
        });
    }
    for flow in &checked.flows {
        for mistake in &flow.mistakes {
            found.push(Problem {
                weight: if mistake.warning {
                    Weight::Warning
                } else {
                    Weight::Error
                },
                words: format!("{}: {}", flow.place(mistake), mistake.words),
                place: flow.path.clone(),
                cause: Cause::Flow(
                    flow.path.clone(),
                    mistake.inside.clone(),
                    mistake.node.clone(),
                ),
            });
        }
    }
    let on_a_table = |note: &&String| note.ends_with(game::tables::READ_AS_NOTHING);
    for note in checked.notes.iter().filter(|n| !on_a_table(n)) {
        found.push(Problem {
            weight: Weight::Warning,
            words: note.clone(),
            place: "Game code".to_string(),
            cause: Cause::File(String::new()),
        });
    }
    // With mistakes, the modules Cas could read may be fewer than there
    // are: a missing module isn't called out until the code reads.
    let whole = checked.mistakes.is_empty();
    for component in &world.level_code {
        for trouble in game::code::troubles(component, &checked.modules) {
            if trouble == game::code::Trouble::NoModule && !whole {
                continue;
            }
            found.push(Problem {
                weight: if trouble == game::code::Trouble::NoModule {
                    Weight::Error
                } else {
                    Weight::Warning
                },
                words: trouble.words("The level", &component.module),
                place: "The level".to_string(),
                cause: Cause::Level,
            });
        }
    }
    for (id, entity) in world.iter() {
        if entity.in_copy {
            continue;
        }
        for component in &entity.code {
            for trouble in game::code::troubles(component, &checked.modules) {
                if trouble == game::code::Trouble::NoModule && !whole {
                    continue;
                }
                found.push(Problem {
                    weight: if trouble == game::code::Trouble::NoModule {
                        Weight::Error
                    } else {
                        Weight::Warning
                    },
                    words: trouble.words(&entity.name, &component.module),
                    place: entity.name.clone(),
                    cause: Cause::Entity(id),
                });
            }
        }
        // Links made in the editor, checked once the code reads whole: a
        // broken one is never dropped, only said, until it's fixed.
        if !whole {
            continue;
        }
        for link in &entity.links {
            if let Some(words) =
                game::links::trouble(world, id, link, &checked.modules, &checked.entity_events)
            {
                found.push(Problem {
                    weight: Weight::Error,
                    words,
                    place: entity.name.clone(),
                    cause: Cause::Entity(id),
                });
            }
        }
    }
    found
}

/// The cells of the game's tables naming something that's gone, as `checked`
/// found them, each on its table.
fn table_problems(checked: &crate::code::Checked, library: &Library) -> Vec<Problem> {
    let mut found = Vec::new();
    for note in &checked.notes {
        let Some(words) = note.strip_suffix(game::tables::READ_AS_NOTHING) else {
            continue;
        };
        let table = library
            .table_files()
            .find_map(|e| Some((e, words.strip_prefix(e.name())?.strip_prefix(": ")?)));
        if let Some((entry, words)) = table {
            found.push(Problem {
                weight: Weight::Error,
                words: format!("In {}, {words}. Choose another there.", entry.name()),
                place: entry.name().to_string(),
                cause: Cause::File(entry.path.clone()),
            });
        }
    }
    found
}

/// How often problems are looked for again.
const LOOK_EVERY: std::time::Duration = std::time::Duration::from_millis(500);

impl super::Editor {
    /// Looks for problems again, twice a second (while the game plays,
    /// only the code is looked at, and the rest when it changes).
    pub(super) fn find_problems(&mut self) {
        let code_changed = self.code.take();
        if code_changed && self.running() {
            self.reload_while_playing();
        }
        if !code_changed
            && self
                .problems_found
                .is_some_and(|at| at.elapsed() < LOOK_EVERY)
        {
            return;
        }
        self.problems_found = Some(std::time::Instant::now());
        self.look_at_code();
        // While the game plays, the level being made waits in Stop's copy
        // and doesn't change: its problems are as they were at Play, so
        // they're looked for again only when code changes (rarely), not
        // twice a second through every entity the game moves.
        if self.running() && !code_changed {
            return;
        }
        let unreadable: HashSet<String> = self
            .pictures
            .iter()
            .filter(|(_, (picture, _))| picture.is_none())
            .map(|(key, _)| key.clone())
            .collect();
        let clips = &self.clips_files;
        let mut found = in_level(&self.world, self.library.as_ref(), &unreadable, &|key| {
            clips.get(key)?.0.as_ref()
        });
        if let Some(library) = &self.library {
            let open_level = self
                .path
                .as_ref()
                .and_then(|p| p.strip_prefix(library.root()).ok())
                .map(|p| p.to_string_lossy().replace('\\', "/"));
            let read_files = &mut self.read_files;
            found.extend(
                self.checked_files
                    .find(library, open_level.as_deref(), &mut |entry| {
                        read_files.text(library, entry)
                    }),
            );
        }
        found.extend(self.model_problems());
        if !self.rules.full_movement {
            found.extend(legacy_among_bodies(&self.world));
        }
        found.extend(joint_problems(&self.world));
        if let Some(library) = &self.library {
            found.extend(super::code_cards::name_clashes(library));
        }
        if let Some(checked) = &self.code.last {
            found.extend(code_problems(checked, &self.world));
            if let Some(library) = &self.library {
                found.extend(table_problems(checked, library));
            }
        }
        if self.project.is_some() {
            found.extend(super::tags::tag_problems(&self.world, &self.project_tags()));
            found.extend(super::palettes::palette_problems(
                &self.world,
                self.project_palettes(),
            ));
            if self.in_3d() {
                let choices = self.made_of_choices();
                found.extend(super::materials::made_of_problems(&self.world, &choices));
                found.extend(super::materials::animation_problems(&self.world));
                found.extend(super::materials::bone_problems(&self.world));
                found.extend(super::materials::held_problems(&self.world));
                let troubles = self.states_troubles().into_iter();
                found.extend(troubles.map(|(place, path, words)| Problem {
                    weight: Weight::Warning,
                    words,
                    place,
                    cause: Cause::File(path),
                }));
            } else {
                found.extend(super::materials::material_problems(
                    &self.world,
                    self.project_materials(),
                ));
            }
            found.extend(super::draw_layers::draw_layer_problems(&self.world));
        }
        found.sort_by_key(|p| p.weight);
        self.problems = found;
        self.watch_links();
    }

    /// The models that can't be read, and those shown without a part of them.
    pub(super) fn model_problems(&self) -> Vec<Problem> {
        let Some(library) = &self.library else {
            return Vec::new();
        };
        use super::model_files::ModelTrouble;
        let troubles = self.models.troubles();
        let mut found: Vec<Problem> = troubles
            .filter_map(|(id, trouble)| {
                let entry = library.get(&id)?;
                let (weight, what) = match trouble {
                    ModelTrouble::Wrong(why) => (Weight::Error, format!("can't be shown. {why}")),
                    ModelTrouble::Missing(parts) => (
                        Weight::Warning,
                        format!("is shown without some of it. {}", parts.join(" ")),
                    ),
                };
                Some(Problem {
                    weight,
                    words: format!("{} {what}", entry.name()),
                    place: entry.name().to_string(),
                    cause: Cause::File(entry.path.clone()),
                })
            })
            .collect();
        found.sort_by(|a, b| a.place.cmp(&b.place));
        found
    }

    /// How many errors and warnings there are.
    pub(super) fn problem_counts(&self) -> (usize, usize) {
        let errors = self
            .problems
            .iter()
            .filter(|p| p.weight == Weight::Error)
            .count();
        (errors, self.problems.len() - errors)
    }

    /// The Problems tab over `area`: a row a problem, worst first; a click
    /// goes to its cause.
    pub(super) fn problems_panel(&mut self, ui: &mut eframe::egui::Ui, area: eframe::egui::Rect) {
        use crate::ui::icons::Icon;
        use crate::ui::theme::{colour, size, text};
        use crate::ui::widgets;
        use eframe::egui::{self, Sense, vec2};
        if self.problems.is_empty() {
            let mut room =
                ui.new_child(egui::UiBuilder::new().max_rect(area.shrink(size::ROW_PAD)));
            room.horizontal(|ui| {
                let (dot, _) = ui
                    .allocate_exact_size(vec2(size::STATUS_DOT, size::STATUS_DOT), Sense::hover());
                ui.painter()
                    .circle_filled(dot.center(), size::STATUS_DOT / 2.0, colour::SUCCESS);
                widgets::label(
                    ui,
                    "No problems: everything the project names is there.",
                    text::row(),
                    colour::TEXT_BODY,
                );
            });
            return;
        }
        let mut chosen = None;
        let mut copy_all = false;
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(area));
        inside.set_clip_rect(area);
        egui::ScrollArea::vertical()
            .id_salt("problems")
            .auto_shrink([false, false])
            .show(&mut inside, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for problem in &self.problems {
                    let (icon, ink) = match problem.weight {
                        Weight::Error => (Icon::Error, colour::ERROR),
                        Weight::Warning => (Icon::Warning, colour::WARNING),
                    };
                    let place = match problem.cause {
                        Cause::Entity(_) => format!("in the level · {}", problem.place),
                        Cause::File(_) => problem.place.clone(),
                        Cause::Flow(..) => problem.place.clone(),
                        Cause::Level => "in the level · its own code".to_string(),
                    };
                    let (_, response) = crate::ui::frame::wrapped_message_row(
                        ui,
                        size::PROBLEM_ROW_H,
                        Some((icon, ink)),
                        &problem.words,
                        &place,
                    );
                    let response = response.on_hover_text("Go to its cause");
                    if response.clicked() {
                        chosen = Some(problem.cause.clone());
                    }
                    response.context_menu(|ui| {
                        ui.set_width(size::FILE_MENU_W);
                        if widgets::menu_row(ui, "Copy", "").clicked() {
                            ui.ctx().copy_text(format!("{} ({place})", problem.words));
                            ui.close();
                        }
                        if widgets::menu_row(ui, "Copy all", "").clicked() {
                            copy_all = true;
                            ui.close();
                        }
                        widgets::menu_line(ui);
                        if widgets::menu_row(ui, "Go to its cause", "").clicked() {
                            chosen = Some(problem.cause.clone());
                            ui.close();
                        }
                    });
                }
            });
        if copy_all {
            ui.ctx().copy_text(problems_text(&self.problems));
        }
        if let Some(cause) = chosen {
            self.go_to(&cause);
        }
    }

    /// Goes to a problem's cause: picks its entity and shows it in the
    /// view, or shows its file (opening a clips file on its page).
    pub(super) fn go_to(&mut self, cause: &Cause) {
        match cause {
            Cause::Entity(id) => {
                if self.world.get(*id).is_some() {
                    self.in_front = Front::Level;
                    self.selection.only(*id);
                    self.frame_selection();
                }
            }
            Cause::File(path) if game::code::built_in_file(path).is_some() => {
                self.open_code_of(path);
            }
            Cause::File(path) => {
                let kind = self
                    .library
                    .as_ref()
                    .and_then(|l| l.at(path))
                    .map(|e| e.kind);
                if kind == Some(Kind::Clips) {
                    self.open_clips(path);
                } else if kind == Some(Kind::Table) {
                    self.open_table(path);
                } else if kind == Some(Kind::Code) {
                    self.open_code(path);
                } else if kind == Some(Kind::Flow) {
                    self.open_flow(path);
                } else {
                    self.show_in_library(path);
                }
            }
            Cause::Flow(path, inside, node) => {
                self.show_flow_node(path, inside.as_deref(), node);
            }
            Cause::Level => {
                self.in_front = Front::Level;
                self.selection.clear();
            }
        }
    }
}
