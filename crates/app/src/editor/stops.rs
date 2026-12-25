//! Stopping the game's code at a line, or at a mistake: the lines set to stop
//! at, the tick set aside while it's stopped (the editor working on
//! meanwhile), and going on. What's shown is in `stops_page.rs`.

use super::Editor;
use super::console::Level;
use game::bridge::{Answer, Ask, Bridge, CallFrame, Finished, Go, Place, Ran, Stop, Stopped};

/// A line set to stop at.
#[derive(Debug, Clone)]
pub(super) struct Line {
    /// Whether it stops now, or waits to be ticked again.
    pub(super) on: bool,
    pub(super) stop: Stop,
    /// Whether its condition counts, kept as typed when it doesn't.
    pub(super) only_when: bool,
    /// The line's code, to know it by.
    pub(super) code: String,
}

/// What the game stops at, and the tick it has stopped in.
#[derive(Default)]
pub(super) struct Stops {
    pub(super) lines: Vec<Line>,
    /// Whether it stops at a mistake.
    pub(super) mistakes: bool,
    pub(super) now: Option<Now>,
    /// The call looked at, 0 the one running now.
    pub(super) call: usize,
    /// Names to look at each time it stops, and what each is there.
    pub(super) looked: Vec<(String, Result<String, String>)>,
    /// The name being typed, to look at.
    pub(super) looking: String,
    /// The values opened, by their numbers, and what's in each.
    pub(super) inside: std::collections::BTreeMap<usize, Vec<game::bridge::Shown>>,
    /// The line to bring into view on the code page.
    pub(super) show: Option<usize>,
    /// Whether they were changed while the game stood stopped, so it's told
    /// as its tick ends.
    late: bool,
    /// Ticks run since what follows them was done: those before one that
    /// stopped half way.
    pub(super) ran: u32,
}

/// A tick stopped half way.
pub(super) struct Now {
    tick: Stopped,
    /// The tick's number, and the last one due when it stopped.
    number: u64,
    last: u64,
    /// Whether the game was paused already.
    was_paused: bool,
}

impl Now {
    /// Where it stopped, and what's there.
    pub(super) fn place(&self) -> &Place {
        &self.tick.at
    }
}

impl Stops {
    /// Whether the game must be made able to stop.
    pub(super) fn wanted(&self) -> bool {
        self.mistakes || self.lines.iter().any(|l| l.on)
    }

    /// The lines that stop now, for game code.
    fn active(&self) -> Vec<Stop> {
        self.lines
            .iter()
            .filter(|l| l.on)
            .map(|l| Stop {
                when: match l.only_when {
                    true => l.stop.when.clone(),
                    false => String::new(),
                },
                ..l.stop.clone()
            })
            .collect()
    }

    /// Whether the game waits to be told of changed stops.
    pub(super) fn waiting_to_tell(&self) -> bool {
        self.late
    }

    /// Follows a file or folder moved or renamed from `from` to `to`.
    pub(super) fn moved(&mut self, from: &str, to: &str) {
        let shown = super::code_page::shown_name;
        let renamed = shown(from).zip(shown(to));
        for line in &mut self.lines {
            let file = &mut line.stop.file;
            match &renamed {
                Some((from, to)) if file == from => file.clone_from(to),
                _ => {
                    super::table_page::follow_path(file, from, to);
                }
            }
        }
    }

    /// Moves the stops in `file` with their lines as its text goes from
    /// `before` to `after`: those under what changed go down or up with it.
    pub(super) fn follow(&mut self, file: &str, before: &str, after: &str) {
        let (old, new): (Vec<&str>, Vec<&str>) =
            (before.lines().collect(), after.lines().collect());
        let same = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
        let left = old.len().min(new.len()) - same;
        let ends = old.iter().rev().zip(new.iter().rev());
        let end = ends.take(left).take_while(|(a, b)| a == b).count();
        let (first, last) = (same, old.len() - end);
        for line in self.lines.iter_mut().filter(|l| l.stop.file == file) {
            let at = line.stop.line - 1;
            if at >= last {
                line.stop.line = at + 1 + new.len() - old.len();
            } else if at >= first {
                line.stop.line = (at + 1).min(new.len().max(1));
            }
            if let Some(code) = new.get(line.stop.line - 1) {
                line.code = code.trim().to_string();
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        self.lines
            .retain(|l| seen.insert((l.stop.file.clone(), l.stop.line)));
    }
}

impl Editor {
    /// Sets a stop on line `line` of `file` (as its mistakes name it), whose
    /// code is `code`, or takes away the one there.
    pub(super) fn toggle_stop(&mut self, file: &str, line: usize, code: &str) {
        let there = |l: &Line| l.stop.file == file && l.stop.line == line;
        if self.stops.lines.iter().any(there) {
            self.stops.lines.retain(|l| !there(l));
        } else {
            self.stops.lines.push(Line {
                on: true,
                stop: Stop {
                    file: file.to_string(),
                    line,
                    when: String::new(),
                },
                only_when: false,
                code: code.trim().to_string(),
            });
            self.stops
                .lines
                .sort_by(|a, b| (&a.stop.file, a.stop.line).cmp(&(&b.stop.file, b.stop.line)));
        }
        self.give_stops();
    }

    /// Tells the running game what to stop at: at once, or as the tick it's
    /// stopped in ends.
    pub(super) fn give_stops(&mut self) {
        if self.stops.now.is_some() {
            self.stops.late = true;
            return;
        }
        self.stops.late = false;
        let Some(bridge) = &mut self.game else {
            return;
        };
        if !bridge.can_stop() {
            if self.stops.wanted() {
                self.message = Some(
                    "It stops there from the next Play: this one began with nothing to stop at"
                        .to_string(),
                );
            }
            return;
        }
        let active = self.stops.active();
        let went = bridge.stop_at(&active, self.stops.mistakes);
        // One on a line with no code goes to the next that has some.
        for (asked, on) in active.iter().zip(went) {
            let same = |l: &&mut Line| l.stop.file == asked.file && l.stop.line == asked.line;
            if let (Some(on), Some(line)) = (on, self.stops.lines.iter_mut().find(same)) {
                line.stop.line = on;
            }
        }
    }

    /// Runs tick `number` of a game that can stop, `last` the last one due;
    /// what it gave, unless it stopped half way.
    pub(super) fn run_stoppable(
        &mut self,
        number: u64,
        last: u64,
        frame: &game::input::Frame,
    ) -> Option<Finished> {
        let bridge = Box::new(self.game.take()?);
        let meanwhile = bridge.stand_in();
        let world = std::mem::take(&mut self.world);
        let was_paused = self.clock.paused;
        match bridge.tick_or_stop(world, frame.clone(), number) {
            Ok(ran) => self.ran(ran, meanwhile, number, last, was_paused),
            Err(why) => {
                self.console.add(
                    Level::Error,
                    &format!("The game couldn't be run so it can stop: {why}"),
                );
                None
            }
        }
    }

    /// Takes what a tick came to: its end, given back, or a stop, shown.
    fn ran(
        &mut self,
        ran: Ran,
        meanwhile: Bridge,
        number: u64,
        last: u64,
        was_paused: bool,
    ) -> Option<Finished> {
        let mut ran = ran;
        let tick = loop {
            match ran {
                Ran::Done(end) => return Some(*end),
                Ran::Stopped(tick) => {
                    let at = tick.at.pause.frames.first();
                    if at.is_some_and(|at| self.stopped_file(at).is_some()) {
                        break *tick;
                    }
                    // In a flow, there's no line to show: it's said and
                    // marked on its node instead.
                    ran = tick.go(Go::Continue)?;
                }
            }
        };
        // The level as it is half way, to look at and change.
        meanwhile.swap_world(&mut self.world);
        self.game = Some(meanwhile);
        self.clock.paused = true;
        if !was_paused {
            self.pause_game_sounds(true);
        }
        self.stops.now = Some(Now {
            tick,
            number,
            last,
            was_paused,
        });
        self.stops.call = 0;
        self.stops.inside.clear();
        self.say_the_stop();
        self.look_again();
        None
    }

    /// Says where the game stopped, and opens its code there.
    fn say_the_stop(&mut self) {
        let Some(now) = &self.stops.now else {
            return;
        };
        let place = now.place();
        let Some(at) = place.pause.frames.first().cloned() else {
            return;
        };
        let mut said = format!("Stopped at {}, line {}", at.file_name, at.line);
        if let Some(why) = &place.pause.message {
            said = format!("{said}: {why}");
        }
        if let Some(why) = &place.trouble {
            let words = format!("{said}, as its condition can't be asked: {why}");
            self.console.add(Level::Warning, &words);
            said = words;
        }
        self.message = Some(said);
        self.open_stopped_code(&at);
    }

    /// The file of the project that the code of `at` is in, as the Library
    /// has it.
    fn stopped_file(&self, at: &CallFrame) -> Option<String> {
        let paths = self.library.as_ref()?.entries().iter().map(|e| &e.path);
        let mut named =
            paths.filter(|p| super::code_page::shown_name(p).as_ref() == Some(&at.file_name));
        named.next().cloned()
    }

    /// Opens the code of `at` on the code page, its line in view.
    pub(super) fn open_stopped_code(&mut self, at: &CallFrame) {
        let Some(file) = self.stopped_file(at) else {
            return;
        };
        let open = self.code_page.as_ref().is_some_and(|p| p.file == file);
        if open {
            self.bring_code_forward();
        } else if file.ends_with(".centity") {
            self.open_built_in(&file);
        } else {
            self.open_code_file(&file);
        }
        self.stops.show = Some(at.line);
    }

    /// Asks the stopped code something: nothing if it isn't stopped.
    pub(super) fn ask_stopped(&mut self, ask: Ask) -> Option<Answer> {
        let (Some(now), Some(meanwhile)) = (&mut self.stops.now, &self.game) else {
            return None;
        };
        // Game code works on the level only while it's asked.
        meanwhile.swap_world(&mut self.world);
        let answer = now.tick.ask(ask);
        meanwhile.swap_world(&mut self.world);
        Some(answer)
    }

    /// Works out again what each name looked at is.
    pub(super) fn look_again(&mut self) {
        let mut looked = std::mem::take(&mut self.stops.looked);
        for (name, is) in &mut looked {
            *is = match self.ask_stopped(Ask::Look(self.stops.call, name.clone())) {
                Some(Answer::Is(text)) => Ok(text),
                Some(Answer::Cannot(why)) => Err(why),
                _ => continue,
            };
        }
        self.stops.looked = looked;
    }

    /// Goes on from where the game stopped, as `how` says, with the ticks
    /// that were due after it.
    pub(super) fn go_on(&mut self, how: Go) {
        let (Some(now), Some(meanwhile)) = (self.stops.now.take(), self.game.take()) else {
            return;
        };
        meanwhile.swap_world(&mut self.world);
        self.world = game::world::World::default();
        self.clock.paused = now.was_paused;
        self.message = None;
        let Some(ran) = now.tick.go(how) else {
            return;
        };
        let end = self.ran(ran, meanwhile, now.number, now.last, now.was_paused);
        let Some(end) = end else {
            return;
        };
        if !now.was_paused {
            self.pause_game_sounds(false);
        }
        self.stops.ran += 1;
        if self.tick_ended(end) {
            self.run_from(now.number + 1, now.last);
        }
    }

    /// Lets the tick the game has stopped in go, as the game stops for good.
    pub(super) fn forget_the_stop(&mut self) {
        if let Some(now) = self.stops.now.take() {
            if let Some(meanwhile) = &self.game {
                meanwhile.swap_world(&mut self.world);
            }
            drop(now);
        }
    }
}

#[cfg(test)]
#[path = "stops_tests.rs"]
mod tests;
