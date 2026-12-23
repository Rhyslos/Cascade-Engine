//! Opening the user guide, one page built from `docs/manual`, in the
//! computer's browser.

use std::path::{Path, PathBuf};

/// The guide's place beside the program, or beside the build it's part of.
const PAGE: &str = "user-guide/index.html";

/// The guide for the program at `program`: installed beside it, or built in
/// the folder over it (`target/user-guide`, for a copy built from the code).
fn page_of(program: &Path) -> Option<PathBuf> {
    program
        .ancestors()
        .skip(1)
        .take(2)
        .map(|folder| folder.join(PAGE))
        .find(|page| page.is_file())
}

/// Opens the guide; says why not, if it can't.
pub(crate) fn open() -> Result<(), String> {
    let program = std::env::current_exe().map_err(|e| format!("Couldn't find the guide: {e}"))?;
    let page = page_of(&program).ok_or_else(|| {
        "The guide isn't beside this copy: install Cascade again, or build it with `cargo run -p user-guide`"
            .to_string()
    })?;
    crate::code::open_outside(&page).map_err(|why| format!("Couldn't open the guide: {why}"))
}

#[cfg(test)]
#[path = "guide_tests.rs"]
mod tests;
