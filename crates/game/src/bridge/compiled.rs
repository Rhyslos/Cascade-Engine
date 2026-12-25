//! A finished game's code: made ready by the export, with no Cas and no Luau
//! source in it, and run by the player with nothing to translate.

use super::{Bridge, Clips, Names, ScriptError};
use cas::host::{Compiled, Hosted};
use std::collections::BTreeMap;

/// A game's code, whole and as it was written: what [`Bridge::cas_with_tables`]
/// takes.
#[derive(Debug, Clone, Copy)]
pub struct Source<'a> {
    /// The first file's text, and its name as shown.
    pub first: (&'a str, &'a str),
    /// The others, each named as Cas imports it.
    pub others: &'a [(String, String)],
    /// The game's actions, by name.
    pub actions: &'a [String],
    /// The names of its tile maps' pictures' pieces.
    pub tiles: &'a [String],
    /// The names of its clips files' clips, looks and events.
    pub clips: &'a super::ClipNames,
    /// Everything else of its that code can name.
    pub names: &'a Names,
    /// Its data tables, each with its file's name: they go in with the code.
    pub tables: &'a [(String, crate::tables::Table)],
}

impl Source<'_> {
    /// The code made ready to run, as bytes for [`Bridge::ready_made`]. With
    /// `lines`, a mistake while it runs says its line.
    pub fn compile(&self, lines: bool) -> Result<Vec<u8>, ScriptError> {
        let (text, name) = self.first;
        let (mut files, _, _) = super::program_files(
            self.actions,
            self.clips,
            self.tiles,
            self.names,
            self.tables,
            self.others,
        );
        let built = cas::project::translate_hosted(
            name,
            crate::code::cas_main_name(name),
            text,
            &mut files,
            false,
            &super::host(),
        );
        let program = built
            .result
            .map_err(|mistakes| super::mistakes_of(&mistakes, &built.names, name))?;
        let compiled = Compiled::new(&program, &built.names, lines)
            .map_err(|stop| ScriptError(super::stopped(&stop, &built.names, name)))?;
        Ok(compiled.to_bytes())
    }
}

impl Bridge {
    /// Runs the game code [`Source::compile`] made ready, as
    /// [`Bridge::cas_with_tables`] runs it from its source; `names` need only
    /// what's asked for while it runs (its clips files, its saves and its
    /// window). `native` has the code that runs often made machine code as it
    /// loads: quicker once it runs, for a slower start.
    pub fn ready_made(
        code: &[u8],
        seed: u64,
        clips: BTreeMap<String, Clips>,
        names: &Names,
        native: bool,
    ) -> Result<Self, ScriptError> {
        let code = Compiled::from_bytes(code).map_err(ScriptError)?;
        let mut bridge = Self::ready(seed)?;
        bridge.begin(
            crate::code::ROOT,
            code.names(),
            clips,
            names,
            |lua, options| {
                let options = cas::host::Options { native, ..options };
                Hosted::from_compiled(lua, &code, options)
            },
        )?;
        Ok(bridge)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Frame;
    use crate::world::{Transform, World};

    const HEN: &str = r#"import Farm from "farm";

export module Hen {
    int laid: 0;
    update {
        laid +: 1;
        Farm.eggs +: 1;
        is laid == 3? then { print("eggs {Farm.eggs}, all of it {entity.visible}"); }
        is laid == 4? then { Array(int) none: []; print(none[Farm.eggs]); }
    }
}
end
"#;
    const FARM: &str = "export single module Farm {\n    int eggs: 0;\n}\nend\n";

    fn others() -> Vec<(String, String)> {
        vec![("hen".into(), HEN.into()), ("farm".into(), FARM.into())]
    }

    fn play(mut bridge: Bridge) -> String {
        let mut world = World::default();
        let hen = world.spawn("Hen", Transform::at([0.0, 0.0]));
        bridge.put_on(hen, "Hen");
        let mut said = String::new();
        for tick in 1..=6 {
            bridge.tick(&mut world, &Frame::default(), tick).unwrap();
            said.push_str(&bridge.take_printed().join("\n"));
        }
        said
    }

    #[test]
    fn a_game_made_ready_plays_as_its_source_does() {
        let others = others();
        let files: Vec<String> = others.iter().map(|(name, _)| name.clone()).collect();
        let root = crate::code::root(&files);
        let names = Names::default();
        let source = Source {
            first: (&root, crate::code::ROOT),
            others: &others,
            actions: &[],
            tiles: &[],
            clips: &Default::default(),
            names: &names,
            tables: &[],
        };
        let plain = Bridge::cas_with_tables(
            &root,
            crate::code::ROOT,
            1,
            &[],
            BTreeMap::new(),
            &[],
            &names,
            &[],
            &others,
        );
        let plain = play(plain.unwrap());
        assert!(plain.contains("eggs 3, all of it true"), "{plain}");
        let lines = source.compile(true).unwrap();
        let without = source.compile(false).unwrap();
        for native in [true, false] {
            let ready =
                |code: &[u8]| Bridge::ready_made(code, 1, BTreeMap::new(), &names, native).unwrap();
            assert_eq!(play(ready(&lines)), plain);
            let said = play(ready(&without));
            assert!(said.contains("eggs 3, all of it true"), "{said}");
            assert!(said.contains("no item") || said.contains("none"), "{said}");
        }
        assert!(without.len() < lines.len());
        let has = |words: &str| lines.windows(words.len()).any(|w| w == words.as_bytes());
        assert!(!has("laid +: 1"), "no source");
        assert!(Bridge::ready_made(b"something", 1, BTreeMap::new(), &names, true).is_err());
    }

    #[test]
    fn a_mistake_keeps_it_from_being_made_ready() {
        let source = Source {
            first: ("print(egs);\nend\n", "hen.cas"),
            others: &[],
            actions: &[],
            tiles: &[],
            clips: &Default::default(),
            names: &Names::default(),
            tables: &[],
        };
        let why = source.compile(true).unwrap_err();
        assert!(why.0.contains("hen.cas"), "{}", why.0);
    }
}
