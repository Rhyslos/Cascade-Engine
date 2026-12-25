//! One copy of a game at a time: a second one started brings the first to the
//! front, and closes.

use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Held by the copy that's running, for as long as it is: the system lets go
/// of it however that ends.
const LOCK: &str = "running.lock";
/// Left by a second copy, for the first to find.
const NOTE: &str = "come-forward";
/// How often the first looks for it.
const LOOKS_EVERY: Duration = Duration::from_millis(250);

/// The one copy of a game that's running.
#[derive(Debug)]
pub(crate) struct OneCopy {
    /// Kept open, and so locked.
    _lock: File,
    note: PathBuf,
    looked: Instant,
}

/// What came of starting a copy.
#[derive(Debug)]
pub(crate) enum Started {
    /// It's the only one: or can't tell, in a folder that can't be written.
    Only(Option<OneCopy>),
    /// Another is running, and was told to come forward.
    Another,
}

/// Starts a copy of the game whose saves are in `folder`.
pub(crate) fn start(folder: &Path) -> Started {
    let _ = std::fs::create_dir_all(folder);
    let note = folder.join(NOTE);
    let Ok(lock) = File::create(folder.join(LOCK)) else {
        return Started::Only(None);
    };
    match lock.try_lock() {
        Ok(()) => {
            // One left for a copy that closed just then.
            let _ = std::fs::remove_file(&note);
            Started::Only(Some(OneCopy {
                _lock: lock,
                note,
                looked: Instant::now(),
            }))
        }
        Err(TryLockError::WouldBlock) => {
            let _ = std::fs::write(&note, "");
            Started::Another
        }
        Err(TryLockError::Error(_)) => Started::Only(None),
    }
}

impl OneCopy {
    /// Whether another was started since last asked. Looks a few times a
    /// second, however often it's asked.
    pub(crate) fn asked_forward(&mut self) -> bool {
        if self.looked.elapsed() < LOOKS_EVERY {
            return false;
        }
        self.looked = Instant::now();
        self.note.is_file() && std::fs::remove_file(&self.note).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_copy_calls_the_first_forward_until_it_closes() {
        let folder = std::env::temp_dir().join(format!("cas-one-copy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let Started::Only(Some(mut first)) = start(&folder) else {
            panic!("the first is the only one");
        };
        first.looked -= LOOKS_EVERY;
        assert!(!first.asked_forward(), "nobody asked");
        assert!(matches!(start(&folder), Started::Another));
        assert!(!first.asked_forward(), "it looked just now");
        first.looked -= LOOKS_EVERY;
        assert!(first.asked_forward());
        first.looked -= LOOKS_EVERY;
        assert!(!first.asked_forward(), "once for each");
        // One left as the first closes says nothing to the next.
        assert!(matches!(start(&folder), Started::Another));
        drop(first);
        let Started::Only(Some(mut next)) = start(&folder) else {
            panic!("the first has closed");
        };
        next.looked -= LOOKS_EVERY;
        assert!(!next.asked_forward());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_folder_that_can_t_be_written_stops_nobody() {
        let file = std::env::temp_dir().join(format!("cas-no-folder-{}", std::process::id()));
        std::fs::write(&file, "").unwrap();
        assert!(matches!(start(&file.join("saves")), Started::Only(None)));
        let _ = std::fs::remove_file(file);
    }
}
