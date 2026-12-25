//! What this build of the game has: words an export gives it, that code asks
//! for (`Build.has(Feature.Demo)`), so one project makes a game and its demo.

use super::context::context;
use super::library::options;
use cas::mlua::{self, Lua};

/// The option standing in when no export has words.
const NO_FEATURES: &str = "NoFeaturesYet";

/// Its state and module in game code's library: `features` are the words of
/// all the project's exports.
pub(super) fn library(features: &[String]) -> String {
    format!(
        "-- What an export of the game can have, as written in File › Export.
export state Feature = [{}];

-- This build of the game.
export single module Build {{
    -- Whether it has the feature: none do while playing in the editor.
    method bool has(Feature feature) {{ return false; }}
}}
",
        options(features, NO_FEATURES)
    )
}

/// Its side of game code's library in Luau.
pub(super) const LUAU: &str = r#"
local _, E = ...

return {
	hosted = {
		Build = {
			has = function(_, feature)
				return engine.build_has(E.named(feature, "Build.has( … )", "features, like `Feature.Demo`"))
			end,
		},
	},
}
"#;

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(lua, engine, "build_has", |lua, feature: String| {
        context(lua, |c| c.features.contains(&feature))
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::bridge::{Bridge, Names};
    use crate::input::Frame;
    use crate::world::World;
    use std::collections::BTreeMap;

    #[test]
    fn a_build_has_what_its_export_gave_it() {
        let code = "import Build, Feature from \"game\";\nprint(\"{Build.has(Feature.Demo)} {Build.has(Feature.Festival)}\");\nend\n";
        let said = |on: &[&str]| {
            let names = Names {
                features: vec!["Demo".into(), "Festival".into()],
                features_on: on.iter().map(|f| f.to_string()).collect(),
                ..Names::default()
            };
            let mut bridge = Bridge::cas_with_tables(
                code,
                "test.cas",
                1,
                &[],
                BTreeMap::new(),
                &[],
                &names,
                &[],
                &[],
            )
            .unwrap();
            bridge
                .tick(&mut World::default(), &Frame::default(), 1)
                .unwrap();
            bridge.take_printed().join("")
        };
        assert_eq!(said(&[]).trim(), "false false");
        assert_eq!(said(&["Festival"]).trim(), "false true");
    }
}
