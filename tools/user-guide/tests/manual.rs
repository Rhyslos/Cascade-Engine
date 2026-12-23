//! The manual builds into the guide: every page is in its contents, every
//! link and picture is there, and the page needs no network. Its Cas is
//! checked against the engine by the app's `manual_tests.rs`.

#![allow(clippy::panic, reason = "a test stops loudly")]

use std::path::Path;

fn manual() -> user_guide::Manual {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    user_guide::read(&root).unwrap_or_else(|why| panic!("{why}"))
}

#[test]
fn every_page_of_the_manual_is_in_its_contents() {
    let missing = user_guide::unlisted(&manual()).unwrap_or_else(|p| panic!("{p:?}"));
    assert!(
        missing.is_empty(),
        "These pages of docs/manual aren't in docs/manual/SUMMARY.md, so the guide has no \
         chapter for them: add each to a group there.\n  {}",
        missing.join("\n  ")
    );
}

#[test]
fn the_manual_builds_and_needs_no_network() {
    let built = user_guide::build(&manual()).unwrap_or_else(|problems| {
        panic!(
            "The user guide can't be built from the manual:\n  {}",
            problems.join("\n  ")
        )
    });
    for loads in ["<link ", "src=\"http", "url(\"http", "url(http", "@import"] {
        assert!(
            !built.contains(loads),
            "the guide loads something from outside: {loads}"
        );
    }
}
