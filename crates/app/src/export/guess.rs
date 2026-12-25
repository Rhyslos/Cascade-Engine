//! About how big a finished game will be and what's left out of it, without
//! making it: worked out again as its settings change.

use super::contents;
use super::making::Room;
use super::pictures;
use super::{Ready, Settings};
use crate::library::{Entry, Kind};
use pack::{Squeeze, Stored};
use std::collections::HashMap;
use std::sync::Mutex;

/// What's known of a game before it's made.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Guess {
    /// What takes room in it, in bytes.
    pub(crate) room: Vec<Room<&'static str>>,
    /// The files left out as nothing uses them.
    pub(crate) unused: Vec<String>,
    /// Why it can't be made, if it can't.
    pub(crate) trouble: Option<String>,
}

/// How much room each file takes, by what it depends on, kept from one guess
/// to the next.
#[derive(Debug, Default)]
pub(crate) struct Sizes(Mutex<HashMap<String, u64>>);

impl Sizes {
    /// What `size` says of the file `entry` kept as `how` says, asked only
    /// once until the file changes.
    fn of(&self, ready: &Ready, entry: &Entry, how: &str, size: impl FnOnce() -> u64) -> u64 {
        let about = std::fs::metadata(ready.library.full_path(entry)).ok();
        let when = about.as_ref().and_then(|a| a.modified().ok());
        let long = about.as_ref().map(std::fs::Metadata::len);
        let key = format!("{} {when:?} {long:?} {how}", entry.path);
        if let Some(known) = self
            .0
            .lock()
            .ok()
            .and_then(|sizes| sizes.get(&key).copied())
        {
            return known;
        }
        let found = size();
        if let Ok(mut sizes) = self.0.lock() {
            sizes.insert(key, found);
        }
        found
    }
}

impl Ready {
    /// About what a game made as `settings` say will be, the player's program
    /// taking `engine` bytes.
    pub(crate) fn guess(&self, settings: &Settings, sizes: &Sizes, engine: u64) -> Guess {
        let mut guess = Guess {
            trouble: self.mistake(),
            ..Guess::default()
        };
        let chosen = match self.chosen(settings) {
            Ok(chosen) => chosen,
            Err(why) => {
                guess.trouble = guess.trouble.or(Some(why));
                return guess;
            }
        };
        let size = |entry: &&Entry| (entry.kind, self.size_in(entry, settings, sizes));
        let (mut pictures, mut sounds, mut rest) = (0, 0, 0);
        for (kind, bytes) in super::in_order(&chosen.files, size) {
            match kind {
                Kind::Picture => pictures += bytes,
                Kind::Sound | Kind::MadeSound => sounds += bytes,
                _ => rest += bytes,
            }
        }
        if guess.trouble.is_none() {
            match self.beside(&chosen, settings) {
                Ok(beside) => rest += beside.iter().map(Stored::long).sum::<u64>(),
                Err(why) => guess.trouble = Some(why),
            }
        }
        guess.room = vec![
            ("Pictures", pictures),
            ("Sounds and music", sounds),
            ("The engine itself", engine),
            ("Levels, code, the rest", rest),
        ];
        guess.unused = chosen.unused;
        guess
    }

    /// About how much room the file `entry` takes in the pack.
    fn size_in(&self, entry: &Entry, settings: &Settings, sizes: &Sizes) -> u64 {
        // The most squeezed takes long to find out, and differs little.
        let squeeze = match settings.squeeze {
            Squeeze::Smallest => Squeeze::Balanced,
            other => other,
        };
        let path = self.library.full_path(entry);
        match entry.kind {
            Kind::Picture => {
                let (trim, smaller) = (
                    settings.pictures.trim,
                    settings.pictures.is_smaller(&entry.path),
                );
                let how = format!("{trim} {smaller} {squeeze:?}");
                sizes.of(self, entry, &how, || {
                    pictures::room_of(&path, trim, smaller, squeeze).unwrap_or(0)
                })
            }
            Kind::Sound => {
                let how = format!("{:?}", settings.sound);
                sizes.of(self, entry, &how, || {
                    contents::sound_room(&path, &settings.sound)
                })
            }
            _ => sizes.of(self, entry, &format!("{squeeze:?}"), || {
                crate::files::read_bytes(&path, 1 << 28)
                    .map_or(0, |bytes| Stored::new("", bytes, Some(squeeze)).long())
            }),
        }
    }
}
