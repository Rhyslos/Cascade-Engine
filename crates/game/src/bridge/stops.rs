//! Stopping game code half way through a tick, with the editor still
//! working. A tick that may stop runs on a stack of its own: stopped, that
//! stack is set aside as it is, and picked up again to go on. Cas's own
//! debugger says when to stop, reads the values and steps; this puts its
//! stops where the editor can answer them.
//!
//! While stopped, everything that touches the code's own values is asked of
//! the stack set aside ([`Stopped::ask`]), never done from outside it.

use super::context::{Context, from_number};
use super::{Bridge, LiveModule, ScriptError};
use crate::input::Frame;
use crate::world::{EntityId, World};
pub use cas::debug::{CallFrame, Go, Page, Pause, Reason, Shown};
use cas::debug::{Debugger, Steer};
use cas::host::{Fields, Module};
use cas::mlua::{Function, Lua, Table, Value};
use corosensei::stack::DefaultStack;
use corosensei::{Coroutine, CoroutineResult, Yielder};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

/// The size of the stack a tick runs on: as big as a program's own.
const STACK: usize = 8 * 1024 * 1024;

/// What's asked of code that has stopped.
#[derive(Debug, Clone)]
pub enum Ask {
    /// To go on.
    Go(Go),
    /// What's inside a value, by its number: from an item, so many.
    Inside(usize, usize, usize),
    /// To give a field of the module a call runs on (0 the one running now) a
    /// value, to try it.
    Set(usize, String, cas::host::Value),
    /// What a name is where a call has got to: `hp`, or
    /// `entity.position.x`.
    Look(usize, String),
}

/// What stopped code answers.
#[derive(Debug, Clone)]
pub enum Answer {
    /// It has stopped, or its values changed: where and why, and what's
    /// there.
    Stopped(Box<Place>),
    /// What's inside the value asked for.
    Inside(Page),
    /// What a name is, as text.
    Is(String),
    /// It can't say, and why.
    Cannot(String),
}

/// Where code has stopped, and everything to be seen there.
#[derive(Debug, Clone)]
pub struct Place {
    /// Why it stopped, and the calls it's in, the one running now first.
    pub pause: Pause,
    /// What each of those calls sees.
    pub calls: Vec<Call>,
    /// Why a stop's condition couldn't be asked, if it couldn't.
    pub trouble: Option<String>,
}

/// What a call sees.
#[derive(Debug, Clone, Default)]
pub struct Call {
    /// The entity its module is on, if it's on one.
    pub entity: Option<EntityId>,
    /// Its own variables.
    pub variables: Vec<Shown>,
    /// Its module's fields and state.
    pub module: Option<LiveModule>,
}

/// A line to stop at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stop {
    /// The file, as its mistakes name it.
    pub file: String,
    /// The line, from 1.
    pub line: usize,
    /// Stops only when this is so (`hp < 0`): always, when empty.
    pub when: String,
}

/// The most calls whose values are read at a stop.
const MOST_CALLS: usize = 24;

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
    pub(super) set: Rc<RefCell<Set>>,
    pub(super) lua: cas::mlua::WeakLua,
}

/// What's set for stopping, kept by the bridge.
#[derive(Default)]
pub(super) struct Set {
    /// The conditions of the lines to stop at, by the line each went on.
    when: HashMap<(String, usize), String>,
    /// Whether to stop on a mistake.
    mistakes: bool,
    /// Cas's helpers, and every entity's modules (`host.rs`), once loaded.
    pub(super) loaded: Option<(Table, Function)>,
    /// The entity Cas code sees for an entity's number (`host.rs`).
    pub(super) entity: Option<Function>,
}

impl Stops {
    /// The number of the entity `module` is on.
    fn on(&self, module: &Module) -> Option<f64> {
        let everyone = self.set.borrow().loaded.as_ref()?.1.clone();
        let all = everyone.call::<Vec<Table>>(()).ok()?;
        all.into_iter().find_map(|one| {
            let on: Vec<Table> = one.get(2).ok()?;
            let here = on.into_iter().any(|t| Module(t) == *module);
            here.then(|| one.get(1).ok()).flatten()
        })
    }

    /// Everything to be seen where code has stopped.
    fn place(
        &self,
        debugger: &mut Debugger<'_>,
        lua: &Lua,
        trouble: Option<String>,
    ) -> Option<Place> {
        let pause = debugger.pause_info()?.clone();
        let helpers = self.set.borrow().loaded.as_ref().map(|(h, _)| h.clone());
        let mut calls = Vec::new();
        for n in 0..pause.frames.len().min(MOST_CALLS) {
            let variables = debugger
                .values(Some(n))
                .ok()
                .and_then(|all| all.into_iter().find(|s| s.name == "variables"))
                .map(|s| s.values)
                .unwrap_or_default();
            let module = debugger.module(n);
            let entity = module.as_ref().and_then(|m| self.on(m)).and_then(|number| {
                let context = lua.app_data_ref::<Context>()?;
                from_number(&context.world, number)
            });
            let module = module
                .zip(helpers.as_ref())
                .and_then(|(m, helpers)| super::live(&Fields::new(lua, helpers), m));
            calls.push(Call {
                entity,
                variables,
                module,
            });
        }
        Some(Place {
            pause,
            calls,
            trouble,
        })
    }

    /// Whether to go straight past a stop (its condition isn't so, or it's a
    /// mistake and those don't stop), and what's wrong with a condition that
    /// can't be asked.
    fn passes(
        &self,
        debugger: &mut Debugger<'_>,
        lua: &Lua,
        pause: &Pause,
    ) -> (bool, Option<String>) {
        match pause.reason {
            Reason::Problem => return (!self.set.borrow().mistakes, None),
            Reason::Breakpoint => {}
            _ => return (false, None),
        }
        let when = pause.frames.first().and_then(|at| {
            let line = (at.file_name.clone(), at.line);
            self.set.borrow().when.get(&line).cloned()
        });
        match when.map(|when| self.is_so(debugger, lua, &when)) {
            None | Some(Ok(true)) => (false, None),
            Some(Ok(false)) => (true, None),
            Some(Err(why)) => (false, Some(why)),
        }
    }

    /// Whether `when` is so where the code running now has got to.
    fn is_so(&self, debugger: &mut Debugger<'_>, lua: &Lua, when: &str) -> Result<bool, String> {
        let Some((left, sign, right)) = parted(when) else {
            let when = when.trim();
            let (not, name) = when
                .strip_prefix("not ")
                .map_or((false, when), |name| (true, name.trim()));
            return match self.look(debugger, lua, 0, name)?.as_str() {
                "true" => Ok(!not),
                "false" => Ok(not),
                other => Err(format!(
                    "`{name}` is {other}, not true or false: compare it, like `{name} > 0`"
                )),
            };
        };
        let left = self.look(debugger, lua, 0, left)?;
        // The right side is a value, or a name for one.
        let written = right.trim();
        let is_number = written.parse::<f64>().is_ok();
        let named = if is_number {
            None
        } else {
            self.look(debugger, lua, 0, written).ok()
        };
        let right = named.unwrap_or_else(|| written.to_string());
        let (left, right) = (left.trim_matches('"'), right.trim_matches('"'));
        if let (Ok(a), Ok(b)) = (left.parse::<f64>(), right.parse::<f64>()) {
            return Ok(match sign {
                "==" => a == b,
                "!=" => a != b,
                "<=" => a <= b,
                ">=" => a >= b,
                "<" => a < b,
                _ => a > b,
            });
        }
        match sign {
            "==" => Ok(left == right),
            "!=" => Ok(left != right),
            _ => Err(format!(
                "`{when}` compares {left} with {right}, and only numbers are more or less"
            )),
        }
    }

    /// What `path` is, as text, where call `n` has got to: a variable, a
    /// field of its module or a name at the top of its file, and what's in
    /// it after each dot; or something of its `entity`.
    fn look(
        &self,
        debugger: &mut Debugger<'_>,
        lua: &Lua,
        n: usize,
        path: &str,
    ) -> Result<String, String> {
        let mut parts = path.split('.').map(str::trim);
        let first = parts.next().unwrap_or_default();
        let parts: Vec<&str> = parts.collect();
        let scopes = debugger.values(Some(n))?;
        let mut seen = scopes.iter().flat_map(|s| &s.values);
        let Some(mut value) = seen.find(|v| v.name == first).cloned() else {
            if first == "entity" {
                return self.of_entity(debugger, lua, n, &parts);
            }
            return Err(format!(
                "`{first}` isn't known here: give a variable or a field, like `hp`, or something of `entity`'s, like `entity.position.x`"
            ));
        };
        for part in parts {
            let inside = match value.reference {
                Some(reference) => {
                    debugger
                        .expand(reference, 0, cas::debug::MOST_ITEMS)?
                        .values
                }
                None => Vec::new(),
            };
            let missing = format!("`{}` has no `{part}` here", value.name);
            value = inside.into_iter().find(|v| v.name == part).ok_or(missing)?;
        }
        Ok(value.text)
    }

    /// What `parts` of the entity that call `n`'s module is on is, as text:
    /// its name, for none.
    fn of_entity(
        &self,
        debugger: &Debugger<'_>,
        lua: &Lua,
        n: usize,
        parts: &[&str],
    ) -> Result<String, String> {
        let gone = || "there's no `entity` here: this code isn't on one".to_string();
        let module = debugger.module(n).ok_or_else(gone)?;
        let number = self.on(&module).ok_or_else(gone)?;
        if parts.is_empty() {
            let context = lua.app_data_ref::<Context>().ok_or_else(gone)?;
            let id = from_number(&context.world, number).ok_or_else(gone)?;
            return Ok(context.world.get(id).ok_or_else(gone)?.name.clone());
        }
        let entity = self.set.borrow().entity.clone().ok_or_else(gone)?;
        let mut value: Value = entity.call(number).map_err(|e| e.to_string())?;
        let mut name = "entity".to_string();
        for part in parts {
            let inside = match &value {
                // Cas keeps names it was given apart from its own.
                Value::Table(t) => [format!("v_{part}"), (*part).to_string()]
                    .into_iter()
                    .filter_map(|key| t.get::<Value>(key).ok())
                    .find(|v| !v.is_nil()),
                _ => None,
            };
            value = inside
                .filter(|v| !matches!(v, Value::Nil | Value::Function(_)))
                .ok_or_else(|| format!("`{name}` has no `{part}` here"))?;
            name = format!("{name}.{part}");
        }
        let Value::Table(table) = &value else {
            return value.to_string().map_err(|e| e.to_string());
        };
        let parts: Vec<String> = ["x", "y", "z"]
            .into_iter()
            .filter_map(|n| table.get::<Option<f64>>(n).ok().flatten())
            .map(|v| v.to_string())
            .collect();
        match parts.is_empty() {
            true => Err(format!(
                "`{name}` has more inside: say which part, after a dot"
            )),
            false => Ok(format!("[{}]", parts.join(", "))),
        }
    }

    /// Answers `ask`, but for going on.
    fn answer(&self, debugger: &mut Debugger<'_>, lua: &Lua, ask: Ask) -> Answer {
        let answered = match ask {
            Ask::Go(_) => Err("it's going on".to_string()),
            Ask::Inside(value, from, count) => {
                debugger.expand(value, from, count).map(Answer::Inside)
            }
            Ask::Look(n, path) => self.look(debugger, lua, n, &path).map(Answer::Is),
            Ask::Set(n, field, value) => self.try_value(debugger, lua, n, &field, &value),
        };
        answered.unwrap_or_else(Answer::Cannot)
    }

    /// Gives a field a value to try, and says everything there again.
    fn try_value(
        &self,
        debugger: &mut Debugger<'_>,
        lua: &Lua,
        n: usize,
        field: &str,
        value: &cas::host::Value,
    ) -> Result<Answer, String> {
        let module = debugger.module(n).ok_or("this code isn't a module's")?;
        let helpers = self.set.borrow().loaded.as_ref().map(|(h, _)| h.clone());
        Fields::new(lua, &helpers.ok_or("the game isn't ready")?)
            .set(&module, field, value)
            .map_err(|refused| refused.0)?;
        self.place(debugger, lua, None)
            .map(|place| Answer::Stopped(Box::new(place)))
            .ok_or_else(|| "the code isn't stopped any more".to_string())
    }
}

/// `when` as its left side, its sign and its right side, if it compares.
fn parted(when: &str) -> Option<(&str, &str, &str)> {
    ["==", "!=", "<=", ">=", "<", ">"]
        .into_iter()
        .find_map(|sign| {
            let (left, right) = when.split_once(sign)?;
            Some((left, sign, right))
        })
}

/// What's wrong with a stop's condition as it's written, if anything.
pub fn when_trouble(when: &str) -> Option<&'static str> {
    let when = when.trim();
    match parted(when) {
        _ if when.is_empty() => None,
        Some((left, _, right)) if left.trim().is_empty() || right.trim().is_empty() => {
            Some("It needs something on both sides, like `hp < 0`.")
        }
        None if when.contains(['=', ':']) => {
            Some("To ask whether two things are the same, write `==`, like `hp == 0`.")
        }
        None if when.trim_start_matches("not ").trim().contains(' ') => {
            Some("Compare one thing with another, like `hp < 0`.")
        }
        _ => None,
    }
}

impl Steer for Stops {
    fn paused(&mut self, debugger: &mut Debugger<'_>) -> Go {
        if !INSIDE.get() || !OUT.is_set() {
            return Go::Continue;
        }
        let (Some(pause), Some(lua)) = (debugger.pause_info().cloned(), self.lua.try_upgrade())
        else {
            return Go::Continue;
        };
        // Standing still isn't taking too long; a line only passed is, in a
        // loop that never ends.
        let left = self.guard.hold();
        let (passes, trouble) = self.passes(debugger, &lua, &pause);
        if passes {
            self.guard.go_on(left);
            return Go::Continue;
        }
        let place = self.place(debugger, &lua, trouble);
        let go = place.map_or(Go::Continue, |place| {
            let mut answer = Answer::Stopped(Box::new(place));
            loop {
                let asked = OUT.with(|out| {
                    INSIDE.set(false);
                    let asked = out.suspend(Box::new(answer));
                    INSIDE.set(true);
                    asked
                });
                match asked {
                    Ask::Go(go) => break go,
                    ask => answer = self.answer(debugger, &lua, ask),
                }
            }
        });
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
    /// Where and why it stopped, and what's there.
    pub at: Box<Place>,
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
            Some(CoroutineResult::Yield(answer)) => {
                if let Answer::Stopped(place) = &*answer {
                    self.at.clone_from(place);
                }
                *answer
            }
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
    /// Whether game code can stop half way: it was made ready for it.
    pub fn can_stop(&self) -> bool {
        self.stops.is_some()
    }

    /// Sets what game code stops at, in place of what it had: `stops`, and,
    /// if `mistakes`, every mistake. Gives the line each stop went on, the
    /// next with code on it, or none.
    pub fn stop_at(&mut self, stops: &[Stop], mistakes: bool) -> Vec<Option<usize>> {
        let (Some(set), Some(cas)) = (&self.stops, &mut self.cas) else {
            return vec![None; stops.len()];
        };
        // Every file's, so one with no stops left has none.
        let mut lines: BTreeMap<String, Vec<usize>> =
            cas.names.iter().map(|n| (n.clone(), Vec::new())).collect();
        for stop in stops {
            lines.entry(stop.file.clone()).or_default().push(stop.line);
        }
        let mut went: HashMap<(String, usize), usize> = HashMap::new();
        for (file, lines) in lines {
            let placed = cas
                .game
                .debugger(|d| d.set_breakpoints(&file, &lines).lines);
            for (asked, on) in placed.unwrap_or_default() {
                if let Some(on) = on {
                    went.insert((file.clone(), asked), on);
                }
            }
        }
        let mut set = set.borrow_mut();
        set.mistakes = mistakes;
        set.when.clear();
        stops
            .iter()
            .map(|stop| {
                let on = *went.get(&(stop.file.clone(), stop.line))?;
                if !stop.when.trim().is_empty() {
                    set.when.insert((stop.file.clone(), on), stop.when.clone());
                }
                Some(on)
            })
            .collect()
    }

    /// What stands in for this while it's in a tick set aside: it says what
    /// the game shows (its screens, its light), and runs no code.
    pub fn stand_in(&self) -> Bridge {
        Bridge {
            lua: self.lua.clone(),
            started: true,
            guard: Rc::clone(&self.guard),
            cas: None,
            stops: self.stops.clone(),
            printed: Rc::clone(&self.printed),
        }
    }

    /// Swaps `world` with the one game code works on: the editor's while a
    /// tick is set aside, given back before it's asked anything.
    pub fn swap_world(&self, world: &mut World) {
        self.lend(world);
    }
}
