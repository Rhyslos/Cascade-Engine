//! What a flow made for the editor says as it runs: which of its white
//! lines ran, on which entity, for the page to light them up. Nothing is
//! kept unless the editor is watching. Game code never needs it.

use super::context::{context, from_number};
use cas::mlua::{self, Lua};
use std::collections::BTreeSet;

/// A white line that ran.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct FlowRun {
    /// The entity its flow is on.
    pub entity: crate::world::EntityId,
    /// The flow.
    pub flow: String,
    /// The flow's own node the line is inside, or empty.
    pub inside: String,
    /// The line, by its place in the page's list.
    pub wire: usize,
}

/// The most kept between two looks.
const MOST: usize = 4_096;

/// Its module in game code's library.
pub(super) const LIBRARY: &str = "
-- The editor's: how a flow says which of its lines run. Game code never needs it.
export single module Flow {
    -- A line of a flow ran.
    method ran(Entity who, string flow, string inside, int wire) { }
}
";

/// Its side of game code's library in Luau.
pub(super) const LUAU: &str = r#"
local V, E = ...
return {
	hosted = {
		Flow = {
			ran = function(_, who, flow, inside, wire)
				if who ~= nil then
					engine.flow_ran(E.ids[who], flow, inside, wire)
				end
			end,
		},
	},
}
"#;

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(lua, engine, "flow_ran", |lua,
                                    (who, flow, inside, wire): (
        f64,
        String,
        String,
        f64
    )| {
        context(lua, |c| {
            let entity = from_number(&c.world, who);
            if let (Some(runs), Some(entity)) = (c.flow_runs.as_mut(), entity)
                && runs.len() < MOST
            {
                runs.insert(FlowRun {
                    entity,
                    flow,
                    inside,
                    wire: wire as usize,
                });
            }
        })
    });
    Ok(())
}

impl super::Bridge {
    /// Starts (`on`) or stops noting which of the flows' white lines run,
    /// for a flow's page to light them up. Off, nothing is kept.
    pub fn watch_flows(&mut self, on: bool) {
        if let Some(mut c) = self.lua.app_data_mut::<super::context::Context>() {
            match (on, c.flow_runs.is_some()) {
                (true, false) => c.flow_runs = Some(BTreeSet::new()),
                (false, true) => c.flow_runs = None,
                _ => {}
            }
        }
    }

    /// The flows' white lines that ran since this was last taken, each
    /// once, while they're being noted.
    pub fn take_flow_runs(&mut self) -> BTreeSet<FlowRun> {
        self.lua
            .app_data_mut::<super::context::Context>()
            .and_then(|mut c| c.flow_runs.as_mut().map(std::mem::take))
            .unwrap_or_default()
    }
}
