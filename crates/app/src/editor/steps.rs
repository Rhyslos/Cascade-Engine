//! Undo and redo for a file open on a page of its own (a clips file, a
//! table, a screen): earlier and undone versions of the whole file, kept
//! once. A change still going on (a drag, a field being typed in) can be
//! settled into one step when it ends (`watch`).

/// The most steps kept to undo.
const MOST: usize = 200;

/// A file's earlier and undone versions.
#[derive(Debug)]
pub(super) struct Steps<T> {
    undo: Vec<T>,
    redo: Vec<T>,
    /// The file as it was when a change still going on began.
    settling: Option<T>,
}

impl<T> Default for Steps<T> {
    fn default() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            settling: None,
        }
    }
}

impl<T: Clone + PartialEq> Steps<T> {
    /// Notes the file as it `was` before a change, as one step.
    pub(super) fn note(&mut self, was: T) {
        self.undo.push(was);
        if self.undo.len() > MOST {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Watches a change made this frame (`was` before it, `now` after),
    /// noting it as one step with the changes before it once the change
    /// has `settled` (nothing pressed, nothing being typed in).
    pub(super) fn watch(&mut self, was: T, now: &T, settled: bool) {
        if was != *now && self.settling.is_none() {
            self.settling = Some(was);
        }
        if settled {
            self.settle(now);
        }
    }

    /// Whether a change is still going on.
    pub(super) fn going_on(&self) -> bool {
        self.settling.is_some()
    }

    /// Notes the change still going on, if any, as one step: for a page
    /// that only watches when something changed.
    pub(super) fn settle_now(&mut self, now: &T) {
        if self.settling.is_some() {
            self.settle(now);
        }
    }

    /// Notes the change still going on, if it changed anything.
    fn settle(&mut self, now: &T) {
        if let Some(was) = self.settling.take()
            && was != *now
        {
            self.note(was);
        }
    }

    /// Undoes (`back`) or redoes the last step on `now`; whether there was
    /// one.
    pub(super) fn step(&mut self, back: bool, now: &mut T) -> bool {
        self.settle(now);
        let (from, to) = if back {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        let Some(earlier) = from.pop() else {
            return false;
        };
        to.push(std::mem::replace(now, earlier));
        true
    }

    /// Whether there's a step to undo, or to redo.
    pub(super) fn can(&self, back: bool) -> bool {
        if back {
            !self.undo.is_empty() || self.settling.is_some()
        } else {
            !self.redo.is_empty()
        }
    }
}

/// What the status bar says after undoing (`back`) or redoing on `name`.
pub(super) fn said(done: bool, back: bool, name: &str) -> String {
    match (done, back) {
        (true, true) => format!("Undid a change to {name}"),
        (true, false) => format!("Redid a change to {name}"),
        (false, true) => "Nothing to undo".to_string(),
        (false, false) => "Nothing to redo".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_and_redo_walk_the_steps() {
        let mut steps = Steps::default();
        let mut now = 1;
        steps.note(now);
        now = 2;
        steps.note(now);
        now = 3;
        assert!(steps.step(true, &mut now));
        assert_eq!(now, 2);
        assert!(steps.step(true, &mut now));
        assert_eq!(now, 1);
        assert!(!steps.step(true, &mut now));
        assert!(steps.step(false, &mut now));
        assert_eq!(now, 2);
        // A new change forgets what was undone.
        steps.note(now);
        now = 9;
        assert!(!steps.can(false));
        assert!(steps.step(true, &mut now));
        assert_eq!(now, 2);
    }

    #[test]
    fn a_drag_is_one_step() {
        let mut steps = Steps::default();
        let mut now = 0;
        for _ in 0..10 {
            let was = now;
            now += 1;
            steps.watch(was, &now, false);
        }
        steps.watch(now, &now, true);
        assert!(steps.step(true, &mut now));
        assert_eq!(now, 0);
        assert!(!steps.step(true, &mut now));
    }

    #[test]
    fn undo_mid_drag_takes_it_back_whole() {
        let mut steps = Steps::default();
        steps.watch(5, &6, false);
        let mut now = 6;
        assert!(steps.can(true));
        assert!(steps.step(true, &mut now));
        assert_eq!(now, 5);
    }

    #[test]
    fn a_change_back_to_the_start_is_no_step() {
        let mut steps = Steps::default();
        let mut now = 1;
        steps.watch(1, &2, false);
        steps.watch(2, &1, true);
        assert!(!steps.step(true, &mut now));
    }

    #[test]
    fn only_the_most_are_kept() {
        let mut steps = Steps::default();
        for n in 0..MOST + 50 {
            steps.note(n);
        }
        let mut now = 0;
        let mut undone = 0;
        while steps.step(true, &mut now) {
            undone += 1;
        }
        assert_eq!(undone, MOST);
    }
}
