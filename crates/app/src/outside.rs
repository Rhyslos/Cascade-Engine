//! What an editor outside the engine (Ledger) needs to check a project's code as the engine
//! does: the library its code imports from `"game"`, left in a hidden folder of the project
//! where the `cas` command looks for it. The engine never reads it back.

use crate::code::Checked;
use cas::project::{HostFolder, HostThing};
use std::path::Path;

/// The file there that imports every file of the game, for finding a name everywhere.
const WHOLE: &str = "whole-game";

/// Leaves what `checked`'s code was checked with in the project's `folder`, touching only
/// files that changed.
pub(crate) fn leave_library(folder: &Path, checked: &Checked) -> std::io::Result<()> {
    let host = game::bridge::host();
    let names: Vec<String> = checked.others.iter().map(|(n, _)| n.clone()).collect();
    let mut files = vec![
        (host.library.clone(), checked.library.clone()),
        (WHOLE.to_string(), game::code::root(&names)),
    ];
    // Code kept inside a saved entity's file has no `.cas` file of its own to import,
    // and neither has a flow.
    files.extend(
        checked
            .others
            .iter()
            .filter(|(name, _)| {
                game::code::built_in_file(&format!("{name}.cas")).is_some()
                    || checked.flows.iter().any(|f| f.made.file == *name)
            })
            .cloned(),
    );
    let left = HostFolder {
        program: crate::branding::NAME.to_string(),
        library: host.library,
        fields: host.fields,
        whole: Some(WHOLE.to_string()),
        things: crate::code::LIBRARY_FIXES
            .iter()
            .map(|(state, add)| HostThing {
                state: (*state).to_string(),
                add: (*add).to_string(),
                none_yet: stands_in(&checked.library, state),
            })
            .collect(),
    };
    left.write(folder, &files).map(|_| ())
}

/// Whether the library's `state` has only the option standing in for none (`NoTagsYet`).
fn stands_in(library: &str, state: &str) -> bool {
    let start = format!("export state {state} = [");
    library
        .lines()
        .find_map(|line| line.strip_prefix(&start)?.strip_suffix("];"))
        .is_some_and(|options| {
            options.starts_with("No") && options.ends_with("Yet") && !options.contains(',')
        })
}
