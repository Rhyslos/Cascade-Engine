//! The game's clock: the game moves in fixed steps, ticks, the same number
//! every second however fast the screen draws. A fast screen draws between
//! ticks; a slow one runs several ticks before drawing. So the game plays
//! at the same speed on every computer, and the same way every time.

/// Ticks a second, unless the game's settings say otherwise.
pub const TICKS_PER_SECOND: u32 = 60;

/// The fewest and most ticks a second a game's settings can ask for.
pub const TICKS_A_SECOND_RANGE: (u32, u32) = (10, 240);

/// The most game time run before one drawing, in seconds: 5 ticks at 60
/// a second, 20 at 240. A game of many ticks a second still keeps up on a
/// screen drawing 12 times a second. After a long stall (the window
/// dragged, the computer asleep) the game drops the rest rather than
/// racing to catch up, which would make it stall again.
pub const MOST_CATCH_UP: f64 = 1.0 / 12.0;

/// The most ticks before one drawing that a game's settings can ask for.
pub const MOST_TICKS_A_FRAME: u32 = 60;

/// The game's clock.
#[derive(Debug, Clone, PartialEq)]
pub struct Clock {
    /// Ticks run since the game started.
    ticks: u64,
    /// Real seconds waiting to become ticks, times the speed.
    waiting: f64,
    /// How fast the game runs: 1 as usual, 0.5 half speed.
    pub speed: f64,
    /// Whether the game is paused: no ticks run.
    pub paused: bool,
    /// Ticks a second, from the game's settings.
    ticks_per_second: u32,
    /// The most ticks run before one drawing: 0 for [`MOST_CATCH_UP`] of
    /// game time.
    most: u32,
}

impl Default for Clock {
    fn default() -> Self {
        Self {
            ticks: 0,
            waiting: 0.0,
            speed: 1.0,
            paused: false,
            ticks_per_second: TICKS_PER_SECOND,
            most: 0,
        }
    }
}

impl Clock {
    /// A clock of `ticks_per_second` ticks a second, kept within
    /// [`TICKS_A_SECOND_RANGE`].
    pub fn new(ticks_per_second: u32) -> Self {
        Self {
            ticks_per_second: ticks_a_second(ticks_per_second),
            ..Self::default()
        }
    }

    /// It, running at most `most` ticks before one drawing: 0 for as many as
    /// it does by itself.
    pub fn catching_up(mut self, most: u32) -> Self {
        self.most = most.min(MOST_TICKS_A_FRAME);
        self
    }

    /// Ticks a second.
    pub fn ticks_per_second(&self) -> u32 {
        self.ticks_per_second
    }

    /// The most ticks run before one drawing: [`MOST_CATCH_UP`] of game
    /// time, at least one, or as many as it was told.
    pub fn most_ticks_a_frame(&self) -> u32 {
        if self.most > 0 {
            return self.most;
        }
        ((f64::from(self.ticks_per_second) * MOST_CATCH_UP).ceil() as u32).max(1)
    }

    /// One tick's length, in seconds of game time.
    pub fn delta(&self) -> f64 {
        1.0 / f64::from(self.ticks_per_second)
    }

    /// Game time since the start, in seconds: ticks run times a tick's
    /// length. It stands still while paused.
    pub fn time(&self) -> f64 {
        self.ticks as f64 * self.delta()
    }

    /// It held as it was after `ticks` ticks, for looking back.
    pub fn at(&self, ticks: u64) -> Self {
        Self {
            ticks,
            waiting: 0.0,
            paused: true,
            ..self.clone()
        }
    }

    /// Ticks run since the start.
    pub fn ticks(&self) -> u64 {
        self.ticks
    }

    /// How far into the next tick the clock is, from 0 to 1: drawing can
    /// place things that far between their last two ticks, for smoothness.
    pub fn between(&self) -> f64 {
        (self.waiting / self.delta()).clamp(0.0, 1.0)
    }

    /// Runs exactly one tick, paused or not, for stepping through a paused
    /// game a tick at a time. Gives the one tick to run.
    pub fn step(&mut self) -> u32 {
        self.ticks += 1;
        self.waiting = 0.0;
        1
    }

    /// Moves the clock on by `real` seconds of the computer's time, and
    /// gives how many ticks to run now: none while paused, at most
    /// [`Clock::most_ticks_a_frame`].
    pub fn advance(&mut self, real: f64) -> u32 {
        self.advance_drawn(real, 0)
    }

    /// As [`Clock::advance`], in a window drawn only `frames` times a second
    /// (0 for as often as can be): as many ticks run as that needs to keep
    /// the game's speed.
    pub fn advance_drawn(&mut self, real: f64, frames: u32) -> u32 {
        if self.paused || !real.is_finite() || real <= 0.0 {
            return 0;
        }
        self.waiting += real * self.speed.max(0.0);
        let needed = match frames {
            0 => 0,
            // One more, for a frame that comes a little late.
            frames => self.ticks_per_second.div_ceil(frames) + 1,
        };
        let most = self.most_ticks_a_frame().max(needed);
        let mut due = 0;
        while self.waiting >= self.delta() && due < most {
            self.waiting -= self.delta();
            due += 1;
        }
        if due == most {
            // Behind: drop the rest rather than race to catch up.
            self.waiting = self.waiting.min(self.delta());
        }
        self.ticks += u64::from(due);
        due
    }
}

/// `wanted` ticks a second, kept within [`TICKS_A_SECOND_RANGE`].
pub fn ticks_a_second(wanted: u32) -> u32 {
    wanted.clamp(TICKS_A_SECOND_RANGE.0, TICKS_A_SECOND_RANGE.1)
}
