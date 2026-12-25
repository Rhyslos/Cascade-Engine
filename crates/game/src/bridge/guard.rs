//! The guard against game code that never ends: a tick of game code may
//! run for at most [`super::TIME_LIMIT`], then it's stopped with a plain
//! problem.
//!
//! Luau can stop running code at any call or loop round, through a hook.
//! The hook used to be in place all the time, asked at every call whether
//! time was up: a quarter of game code's whole cost (the scale study,
//! 2026-12-10). Now a watchdog thread waits beside the game, and only when
//! a tick runs past its time does it put the hook in (mlua's one-shot
//! interrupt), so code that finishes in time pays nothing. Once a tick is
//! late, the hook puts itself back in after each stop until the tick ends,
//! so game code that catches the problem, as Cas does, can't carry on.

use cas::mlua::{self, InterruptHandle, Lua};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

/// What the watchdog waits on: the tick's deadline, if one runs, numbered
/// so a deadline from a tick that ended is never taken for a later one's.
#[derive(Default)]
struct Waiting {
    deadline: Option<(u64, Instant)>,
    quit: bool,
}

/// The guard on one bridge's Luau.
pub(super) struct Guard {
    shared: Arc<(Mutex<Waiting>, Condvar)>,
    handle: InterruptHandle,
    tick: Cell<u64>,
}

impl Guard {
    /// Puts the guard on `lua`, with its watchdog.
    pub(super) fn on(lua: &Lua) -> Self {
        // The hook is only ever in place once the watchdog found the tick
        // late, so each time it's asked, it stops the code.
        let again: Rc<Cell<Option<InterruptHandle>>> = Rc::new(Cell::new(None));
        let armed = Rc::clone(&again);
        let handle = lua.set_interrupt_oneshot(move |_| {
            // Asked again at the next chance, until the tick ends.
            if let Some(handle) = armed.take() {
                handle.arm();
                armed.set(Some(handle));
            }
            Err(mlua::Error::runtime(
                "game code took longer than a second in one tick: does a loop never end?",
            ))
        });
        again.set(Some(handle.clone()));
        let shared: Arc<(Mutex<Waiting>, Condvar)> = Arc::default();
        let (watched, arm) = (Arc::clone(&shared), handle.clone());
        // The watchdog has nothing of the game's but the hook's handle.
        let _ = std::thread::Builder::new()
            .name("game code's watchdog".to_string())
            .spawn(move || watch(&watched, &arm));
        Self {
            shared,
            handle,
            tick: Cell::new(0),
        }
    }

    /// A tick of game code starts: it has until the time limit.
    pub(super) fn start(&self) {
        self.start_with(super::TIME_LIMIT);
    }

    fn start_with(&self, time: std::time::Duration) {
        self.tick.set(self.tick.get() + 1);
        let (lock, wake) = &*self.shared;
        let mut waiting = lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        waiting.deadline = Some((self.tick.get(), Instant::now() + time));
        wake.notify_one();
    }

    /// The tick stands still while its code isn't running: how long it had
    /// left, for [`Guard::go_on`].
    pub(super) fn hold(&self) -> std::time::Duration {
        let left = {
            let waiting = self.shared.0.lock();
            let waiting = waiting.unwrap_or_else(std::sync::PoisonError::into_inner);
            waiting.deadline.map(|(_, at)| at)
        };
        self.end();
        // With no deadline, it was late already.
        left.map_or(std::time::Duration::ZERO, |at| {
            at.saturating_duration_since(Instant::now())
        })
    }

    /// The tick goes on with the time it had `left`.
    pub(super) fn go_on(&self, left: std::time::Duration) {
        self.start_with(left);
    }

    /// The tick's code ended, in time or not.
    pub(super) fn end(&self) {
        let (lock, wake) = &*self.shared;
        let mut waiting = lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        waiting.deadline = None;
        wake.notify_one();
        drop(waiting);
        self.handle.disarm();
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        let (lock, wake) = &*self.shared;
        let mut waiting = lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        waiting.quit = true;
        wake.notify_one();
    }
}

/// The watchdog: waits for each tick's deadline, and arms the hook if the
/// tick is still running when it comes.
fn watch(shared: &(Mutex<Waiting>, Condvar), arm: &InterruptHandle) {
    let (lock, wake) = shared;
    let mut waiting = lock
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    loop {
        if waiting.quit {
            return;
        }
        match waiting.deadline {
            None => {
                waiting = wake
                    .wait(waiting)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
            Some((_, at)) => {
                let now = Instant::now();
                if now >= at {
                    // Armed while the deadline is held, so a tick ending
                    // now disarms it after.
                    waiting.deadline = None;
                    arm.arm();
                    continue;
                }
                waiting = wake
                    .wait_timeout(waiting, at - now)
                    .map(|(w, _)| w)
                    .unwrap_or_else(|e| e.into_inner().0);
            }
        }
    }
}
