//! Stopping game code half way through a tick, with the editor still
//! working. A tick that may stop runs on a stack of its own: stopped, that
//! stack is set aside as it is, and picked up again to go on. Cas's own
//! debugger says when to stop, reads the values and steps; this puts its
//! stops where the editor can answer them.
//!
//! While stopped, everything that touches the code's own values is asked of
//! the stack set aside ([`Stopped::ask`]), never done from outside it.

use super::{Bridge, ScriptError};
use crate::input::Frame;
use crate::world::{EntityId, World};
use cas::debug::{Debugger, Steer};
pub use cas::debug::{Go, Page, Pause, Reason, Scope, Shown};
use corosensei::stack::DefaultStack;
use corosensei::{Coroutine, CoroutineResult, Yielder};
use std::cell::Cell;
use std::rc::Rc;

/// The size of the stack a tick runs on: as big as a program's own.
const STACK: usize = 8 * 1024 * 1024;

/// What's asked of code that has stopped.
#[derive(Debug, Clone)]
pub enum Ask {
    /// To go on.
    Go(Go),
    /// The values seen from a call, the one running now being 0.
    Values(usize),
    /// What's inside a value, by its number: from an item, so many.
    Inside(usize, usize, usize),
}

/// What stopped code answers.
#[derive(Debug, Clone)]
pub enum Answer {
    /// It has stopped: where and why.
    Stopped(Pause),
    /// The values asked for.
    Values(Vec<Scope>),
    /// What's inside the value asked for.
    Inside(Page),
    /// It can't say, and why.
    Cannot(String),
}

/// What a tick that's done gives back.
pub struct Finished {
    /// Game code.
    pub bridge: Box<Bridge>,
    /// The world, as the tick left it.
    pub world: World,
    /// What the tick gave, as [`Bridge::tick`] does.
    pub ran: Result<Vec<EntityId>, ScriptError>,
}

scoped_tls::scoped_thread_local!(static OUT: Yielder<Ask, Box<Answer>>);

thread_local! {
    /// Whether the code running now is on a tick's own stack: only there can
    /// it stop.
    static INSIDE: Cell<bool> = const { Cell::new(false) };
}

/// What Cas's debugger tells of a stop.
pub(super) struct Stops {
    pub(super) guard: Rc<super::guard::Guard>,
}

impl Steer for Stops {
    fn paused(&mut self, debugger: &mut Debugger<'_>) -> Go {
        if !INSIDE.get() || !OUT.is_set() {
            return Go::Continue;
        }
        let Some(pause) = debugger.pause_info().cloned() else {
            return Go::Continue;
        };
        // Standing still isn't taking too long.
        self.guard.end();
        let mut answer = Answer::Stopped(pause);
        let go = loop {
            let asked = OUT.with(|out| {
                INSIDE.set(false);
                let asked = out.suspend(Box::new(answer));
                INSIDE.set(true);
                asked
            });
            answer = match asked {
                Ask::Go(go) => break go,
                Ask::Values(call) => match debugger.values(Some(call)) {
                    Ok(scopes) => Answer::Values(scopes),
                    Err(why) => Answer::Cannot(why),
                },
                Ask::Inside(value, from, count) => match debugger.expand(value, from, count) {
                    Ok(page) => Answer::Inside(page),
                    Err(why) => Answer::Cannot(why),
                },
            };
        };
        self.guard.start();
        go
    }
}

/// How a tick that may stop went.
pub enum Ran {
    /// To its end.
    Done(Box<Finished>),
    /// Stopped half way.
    Stopped(Box<Stopped>),
}

/// A tick stopped half way.
pub struct Stopped {
    /// The tick, set aside. None once it's done.
    run: Option<Coroutine<Ask, Box<Answer>, Box<Finished>, DefaultStack>>,
    /// Where and why it stopped.
    pub at: Pause,
}

impl Bridge {
    /// Runs a tick as [`Bridge::tick`] does, on a stack of its own, so it can
    /// stop half way.
    pub fn tick_or_stop(
        self: Box<Self>,
        world: World,
        frame: Frame,
        tick: u64,
    ) -> Result<Ran, std::io::Error> {
        let stack = DefaultStack::new(STACK)?;
        // Boxed, as only small things cross from stack to stack.
        let given = Box::new((self, world, frame));
        let run = Coroutine::with_stack(stack, move |out: &Yielder<Ask, Box<Answer>>, _| {
            let (mut bridge, mut world, frame) = *given;
            OUT.set(out, || {
                INSIDE.set(true);
                let ran = bridge.tick(&mut world, &frame, tick);
                INSIDE.set(false);
                Box::new(Finished { bridge, world, ran })
            })
        });
        Ok(go_on(run, Ask::Go(Go::Continue)))
    }
}

/// Takes `run` up again until it's done or stops.
fn go_on(mut run: Coroutine<Ask, Box<Answer>, Box<Finished>, DefaultStack>, ask: Ask) -> Ran {
    loop {
        match run.resume(ask.clone()) {
            CoroutineResult::Return(finished) => {
                return Ran::Done(finished);
            }
            CoroutineResult::Yield(answer) => {
                let Answer::Stopped(at) = *answer else {
                    continue;
                };
                return Ran::Stopped(Box::new(Stopped { run: Some(run), at }));
            }
        }
    }
}

impl Stopped {
    /// Asks stopped code for its values.
    pub fn ask(&mut self, ask: Ask) -> Answer {
        match self.run.as_mut().map(|run| run.resume(ask)) {
            Some(CoroutineResult::Yield(answer)) => *answer,
            _ => Answer::Cannot("the code isn't stopped any more".to_string()),
        }
    }

    /// Goes on as `how` says, until the tick is done or it stops again.
    pub fn go(mut self, how: Go) -> Option<Ran> {
        Some(go_on(self.run.take()?, Ask::Go(how)))
    }
}

impl Drop for Stopped {
    /// A tick is never left half way: stopped for good, it's run to its end.
    fn drop(&mut self) {
        if let Some(mut run) = self.run.take() {
            while let CoroutineResult::Yield(_) = run.resume(Ask::Go(Go::Stop)) {}
        }
    }
}

impl Bridge {
    /// Sets the lines game code stops at in the file shown as `file`, in
    /// place of those it had: for each asked for, the line it went on, the
    /// next with code on it.
    pub fn stop_at(&mut self, file: &str, lines: &[usize]) -> Vec<(usize, Option<usize>)> {
        self.cas
            .as_mut()
            .and_then(|cas| cas.game.debugger(|d| d.set_breakpoints(file, lines).lines))
            .unwrap_or_default()
    }
}
