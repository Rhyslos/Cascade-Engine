//! Undo and redo. The history keeps a copy of the world as it was at the
//! last step, and each step is what changed since: the entities' slots,
//! with their places, before and after. Any change to the world can be undone, however it
//! was made, and a step costs only what it changed.

use crate::code::Component;
use crate::look_files::LevelLook;
use crate::world::{LevelMusic, Slot, Transform, World};

/// The most steps kept: older ones are forgotten.
pub const MOST_STEPS: usize = 500;

/// The world's undo and redo.
#[derive(Debug, Clone)]
pub struct History {
    /// The world as it was at the last step.
    baseline: World,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// Each step's own number, counting up, so the step the world was
    /// saved at is known again after undoing and redoing.
    count: u64,
    /// The number of the last step when the world was saved (0: none).
    saved: u64,
    /// The last step let go for being past the most kept.
    trimmed: u64,
}

/// A slot as it was or is: its entity, if any, and its place.
type Kept = Option<(Slot, Transform)>;

/// One slot changed: its number, and what was in it before and after.
type Changed = (usize, Kept, Kept);

/// What's in `world`'s slot `index`, with its place.
fn kept(world: &World, index: usize) -> Kept {
    Some((world.slots.get(index)?.clone(), *world.places.get(index)?))
}

/// One undoable change.
#[derive(Debug, Clone)]
struct Step {
    /// Its number: a step changed by folding gets a new one.
    id: u64,
    /// What it was, as people say it: "Add a slime".
    name: String,
    /// Each slot changed: its number, and what was in it before and
    /// after, with its place. `None` is a slot that didn't exist yet.
    slots: Vec<Changed>,
    /// The emptied slots' list before and after.
    free: (Vec<u32>, Vec<u32>),
    /// The level's categories before and after.
    categories: (Vec<String>, Vec<String>),
    /// The screens it shows as it starts, before and after.
    screens: (Vec<String>, Vec<String>),
    /// Its music, before and after.
    music: (Option<LevelMusic>, Option<LevelMusic>),
    /// How its picture is finished, before and after.
    look: (Option<LevelLook>, Option<LevelLook>),
    /// The level's own code, before and after.
    level_code: (Vec<Component>, Vec<Component>),
}

impl History {
    /// A history starting from `world`, with nothing to undo.
    pub fn new(world: &World) -> Self {
        Self {
            baseline: world.clone(),
            undo: Vec::new(),
            redo: Vec::new(),
            count: 0,
            saved: 0,
            trimmed: 0,
        }
    }

    /// Takes the level's look, as `world` has it, as how it was at the last step.
    pub fn follow_look(&mut self, world: &World) {
        self.baseline.look.clone_from(&world.look);
    }

    /// Notes that the world, as it is at the last step, has been saved.
    pub fn mark_saved(&mut self) {
        self.saved = self.top();
    }

    /// How many steps have been made, ever: a number that changes with
    /// each new step, so others can tell whether one was made since.
    pub fn steps_made(&self) -> u64 {
        self.count
    }

    /// Whether the world is as it was when last saved (or made, if it never
    /// was): no step done since, or every one undone again.
    pub fn is_saved(&self) -> bool {
        self.top() == self.saved
    }

    /// The last step's number: 0 if there's none.
    fn top(&self) -> u64 {
        self.undo.last().map_or(self.trimmed, |s| s.id)
    }

    /// Records what changed in `world` since the last step as one step
    /// called `name`. Nothing is recorded if nothing changed. Redo is
    /// forgotten once something new is done.
    pub fn commit(&mut self, world: &World, name: &str) {
        let all: Vec<usize> = (0..world.slots.len().max(self.baseline.slots.len())).collect();
        self.record(world, name, &all, false);
    }

    /// Like [`History::commit`], looking only at the slots of the entities
    /// numbered `slots` (cheap for a big world), and folded into the last
    /// step if it has the same name: a walk of many ticks is one step.
    pub fn commit_slots(&mut self, world: &World, name: &str, slots: &[usize]) {
        self.record(world, name, slots, true);
    }

    fn record(&mut self, world: &World, name: &str, slots: &[usize], fold: bool) {
        let mut changed = Vec::new();
        for &index in slots {
            let before = self.baseline.slots.get(index);
            let after = world.slots.get(index);
            let moved = || self.baseline.places.get(index) != world.places.get(index);
            if before != after || moved() {
                changed.push((index, kept(&self.baseline, index), kept(world, index)));
            }
        }
        let free_changed = self.baseline.free != world.free;
        let categories_changed = self.baseline.categories != world.categories;
        let screens_changed = self.baseline.screens != world.screens;
        let music_changed = self.baseline.music != world.music;
        let look_changed = self.baseline.look != world.look;
        let code_changed = self.baseline.level_code != world.level_code;
        if changed.is_empty()
            && !free_changed
            && !categories_changed
            && !screens_changed
            && !music_changed
            && !look_changed
            && !code_changed
        {
            return;
        }
        let free = (self.baseline.free.clone(), world.free.clone());
        let categories = (self.baseline.categories.clone(), world.categories.clone());
        let screens = (self.baseline.screens.clone(), world.screens.clone());
        let music = (self.baseline.music.clone(), world.music.clone());
        let look = (self.baseline.look.clone(), world.look.clone());
        let level_code = (self.baseline.level_code.clone(), world.level_code.clone());
        apply(&mut self.baseline, &changed, &free.1, Way::Forward);
        self.baseline.categories = categories.1.clone();
        self.baseline.screens = screens.1.clone();
        self.baseline.music = music.1.clone();
        self.baseline.look = look.1.clone();
        self.baseline.level_code = level_code.1.clone();
        self.redo.clear();
        self.count += 1;
        if fold
            && let Some(last) = self.undo.last_mut()
            && last.name == name
        {
            for (index, before, after) in changed {
                match last.slots.iter_mut().find(|(i, _, _)| *i == index) {
                    Some(slot) => slot.2 = after,
                    None => last.slots.push((index, before, after)),
                }
            }
            last.free.1 = free.1;
            last.categories.1 = categories.1;
            last.screens.1 = screens.1;
            last.music.1 = music.1;
            last.look.1 = look.1;
            last.level_code.1 = level_code.1;
            last.id = self.count;
            return;
        }
        self.undo.push(Step {
            id: self.count,
            name: name.to_string(),
            slots: changed,
            free,
            categories,
            screens,
            music,
            look,
            level_code,
        });
        if self.undo.len() > MOST_STEPS {
            self.trimmed = self.undo.remove(0).id;
        }
    }

    /// Undoes the last step in `world`, giving its name; nothing if
    /// there's none. Changes made since the last step are kept as they
    /// are: commit them first.
    pub fn undo(&mut self, world: &mut World) -> Option<String> {
        let step = self.undo.pop()?;
        apply(world, &step.slots, &step.free.0, Way::Back);
        apply(&mut self.baseline, &step.slots, &step.free.0, Way::Back);
        world.categories = step.categories.0.clone();
        self.baseline.categories = step.categories.0.clone();
        world.screens = step.screens.0.clone();
        self.baseline.screens = step.screens.0.clone();
        world.music = step.music.0.clone();
        self.baseline.music = step.music.0.clone();
        world.look = step.look.0.clone();
        self.baseline.look = step.look.0.clone();
        world.level_code = step.level_code.0.clone();
        self.baseline.level_code = step.level_code.0.clone();
        let name = step.name.clone();
        self.redo.push(step);
        Some(name)
    }

    /// Does again the last step undone, giving its name.
    pub fn redo(&mut self, world: &mut World) -> Option<String> {
        let step = self.redo.pop()?;
        apply(world, &step.slots, &step.free.1, Way::Forward);
        apply(&mut self.baseline, &step.slots, &step.free.1, Way::Forward);
        world.categories = step.categories.1.clone();
        self.baseline.categories = step.categories.1.clone();
        world.screens = step.screens.1.clone();
        self.baseline.screens = step.screens.1.clone();
        world.music = step.music.1.clone();
        self.baseline.music = step.music.1.clone();
        world.look = step.look.1.clone();
        self.baseline.look = step.look.1.clone();
        world.level_code = step.level_code.1.clone();
        self.baseline.level_code = step.level_code.1.clone();
        let name = step.name.clone();
        self.undo.push(step);
        Some(name)
    }

    /// The name of the step undo would undo.
    pub fn next_undo(&self) -> Option<&str> {
        self.undo.last().map(|s| s.name.as_str())
    }

    /// The name of the step redo would do again.
    pub fn next_redo(&self) -> Option<&str> {
        self.redo.last().map(|s| s.name.as_str())
    }
}

#[derive(Clone, Copy)]
enum Way {
    Forward,
    Back,
}

/// Puts each slot as it was before (`Back`) or after (`Forward`), and the
/// emptied slots' list as `free`.
fn apply(world: &mut World, slots: &[Changed], free: &[u32], way: Way) {
    let mut ordered: Vec<_> = slots.iter().collect();
    // Slots grow from the end: fill them in order, trim from the end.
    ordered.sort_by_key(|(index, _, _)| *index);
    for (index, before, after) in &ordered {
        let wanted = match way {
            Way::Forward => after,
            Way::Back => before,
        };
        world.mark(*index);
        if let Some((slot, place)) = wanted {
            if *index < world.slots.len() {
                world.slots[*index] = slot.clone();
                world.places[*index] = *place;
                world.links[*index] = crate::world::Link::of(slot);
            } else if *index == world.slots.len() {
                world.slots.push(slot.clone());
                world.places.push(*place);
                world.links.push(crate::world::Link::of(slot));
            }
        }
    }
    for (index, before, after) in ordered.iter().rev() {
        let wanted = match way {
            Way::Forward => after,
            Way::Back => before,
        };
        if wanted.is_none() && *index + 1 == world.slots.len() {
            world.slots.pop();
            world.places.pop();
            world.links.pop();
        }
    }
    world.free = free.to_vec();
}
