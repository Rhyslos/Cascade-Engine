//! Everything shown in one look at once: a season's. Each sprite sheet and
//! clips file with a look by the name asked for has that look's picture
//! stand in for its own, wherever the level draws it. Game code asks with
//! `World.setLook`; while a level's edited, its Show menu does.

use super::Editor;
use render::{PictureId, Sprite};
use std::collections::{BTreeSet, HashMap};

/// The pictures standing in for others as they're drawn.
#[derive(Debug, Default)]
pub(crate) struct Worn(HashMap<PictureId, PictureId>);

impl Worn {
    /// Draws `sprites` with what stands in for their pictures.
    pub(super) fn put_on(&self, sprites: &mut [Sprite]) {
        if self.0.is_empty() {
            return;
        }
        for sprite in sprites {
            if let Some(other) = self.0.get(&sprite.picture) {
                sprite.picture = *other;
            }
        }
    }
}

impl Editor {
    /// The looks the project's sprite sheets and clips files have, by name.
    pub(super) fn look_names(&self) -> BTreeSet<String> {
        let sheets = self.library.iter().flat_map(|l| l.entries());
        let clips = self.clips_files.values().filter_map(|(c, _)| c.as_ref());
        sheets
            .flat_map(|e| &e.looks)
            .chain(clips.flat_map(|c| &c.looks))
            .map(|l| l.name.clone())
            .collect()
    }

    /// Each picture, by its key, with the one standing in for it in the
    /// look asked for now: none when there's no look.
    pub(super) fn stand_ins(&self) -> Vec<(String, String)> {
        let asked = match &self.game {
            Some(game) => game.look(),
            None => self.look_shown.clone(),
        };
        let (Some(asked), Some(library)) = (asked, &self.library) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for sheet in library.entries() {
            let Some(look) = sheet.looks.iter().find(|l| l.name == asked) else {
                continue;
            };
            // Drawn by the sheet's own ID, or by its picture's.
            for own in [&sheet.id, &sheet.sheet_of].into_iter().flatten() {
                found.push((own.as_str().to_string(), look.picture.clone()));
            }
        }
        for clips in self.clips_files.values().filter_map(|(c, _)| c.as_ref()) {
            if let Some(look) = clips.looks.iter().find(|l| l.name == asked) {
                found.push((clips.picture.clone(), look.picture.clone()));
            }
        }
        found
    }

    /// Puts `stand_ins` on, once they're loaded.
    pub(super) fn wear(&mut self, stand_ins: &[(String, String)]) {
        let picture = |key: &str| self.pictures.get(key).and_then(|(picture, _)| *picture);
        self.worn = Worn(
            stand_ins
                .iter()
                .filter_map(|(own, other)| Some((picture(own)?, picture(other)?)))
                .collect(),
        );
    }
}
