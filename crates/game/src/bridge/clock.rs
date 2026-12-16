//! The game's clock (its time, a tick's length, the tick's number) and
//! seeded random numbers, for the engine's calls and for Cas's `Random`
//! (`Chance`).

use super::context::context;
use crate::random::Random;
use cas::mlua::{self, Lua};

/// The engine's seeded random numbers, for Cas's `Random`.
pub(super) struct Chance(pub(super) mlua::WeakLua);

impl cas::host::Chance for Chance {
    fn float(&mut self) -> f64 {
        self.0
            .try_upgrade()
            .and_then(|lua| context(&lua, |c| c.random.float()).ok())
            .unwrap_or(0.0)
    }

    fn seed(&mut self, seed: f64) {
        if let Some(lua) = self.0.try_upgrade() {
            let _ = context(&lua, |c| c.random = Random::new(seed as u64));
        }
    }
}

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    // The game's clock.
    call!(lua, engine, "time", |lua, ()| context(lua, |c| c.time()));
    call!(lua, engine, "delta", |lua, ()| context(lua, |c| c.delta()));
    call!(lua, engine, "tick", |lua, ()| context(lua, |c| c.tick
        as f64));

    // Random numbers.
    call!(lua, engine, "random", |lua, ()| context(lua, |c| c
        .random
        .float()));
    call!(lua, engine, "random_int", |lua, (low, high): (f64, f64)| {
        if !low.is_finite() || !high.is_finite() {
            return Err(mlua::Error::runtime("random_int needs two whole numbers"));
        }
        context(lua, |c| c.random.int(low as i64, high as i64) as f64)
    });
    Ok(())
}
