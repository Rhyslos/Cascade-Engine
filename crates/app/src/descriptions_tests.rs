//! Every folder's `description.md` checked against what's in the folder, so
//! whoever reads one can trust it (`CLAUDE.md`, section 2).

use std::collections::BTreeSet;
use std::path::Path;

/// The longest a row's words can be: one or two sentences.
const LONGEST: usize = 400;

/// What's in `folder` that has to be listed: its files and folders, but
/// hidden ones, the build's and a file's own tests.
fn to_list(folder: &Path) -> BTreeSet<String> {
    let names: BTreeSet<String> = std::fs::read_dir(folder)
        .expect("a folder")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| {
            !name.starts_with('.')
                && !name.ends_with(".cmeta")
                && name != "target"
                && name != "description.md"
        })
        .collect();
    names
        .iter()
        .filter(|name| {
            name.strip_suffix("_tests.rs")
                .is_none_or(|of| !names.contains(&format!("{of}.rs")) && !names.contains(of))
        })
        .cloned()
        .collect()
}

/// The names in the first column of `text`'s tables, and each row's words.
fn rows(text: &str) -> Vec<(Vec<String>, String)> {
    text.lines()
        .filter(|line| line.starts_with("| `"))
        .filter_map(|line| {
            let (names, words) = line.trim_matches('|').split_once(" | ")?;
            let names = names
                .split('`')
                .skip(1)
                .step_by(2)
                .map(|n| n.trim_end_matches('/').to_string())
                .collect();
            Some((names, words.trim().to_string()))
        })
        .collect()
}

/// The names of code in `text`'s "Already here" list.
fn parts_named(text: &str) -> BTreeSet<String> {
    let Some((_, list)) = text.split_once("## Already here, use it") else {
        return BTreeSet::new();
    };
    let list = list.split("\n## ").next().unwrap_or_default();
    let mut names = BTreeSet::new();
    for code in list.split('`').skip(1).step_by(2) {
        // Words in quotes are an example's, not code's.
        for piece in code.split('"').step_by(2) {
            names.extend(
                piece
                    .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                    .filter(|name| name.len() > 3)
                    .map(str::to_string),
            );
        }
    }
    names
}

/// The code of every file under `folder`, one after another.
fn code_under(folder: &Path, code: &mut String) {
    for entry in std::fs::read_dir(folder).expect("a folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            code_under(&path, code);
        } else if path.extension().is_some_and(|e| e == "rs") {
            code.push_str(&path.display().to_string());
            code.push_str(&std::fs::read_to_string(&path).unwrap_or_default());
        }
    }
}

fn check(folder: &Path, root: &Path, code: &str, wrong: &mut Vec<String>) {
    let shown = folder.strip_prefix(root).unwrap_or(folder).display();
    let here = to_list(folder);
    match std::fs::read_to_string(folder.join("description.md")) {
        Err(_) => wrong.push(format!("{shown}: it has no description.md")),
        Ok(text) => {
            let rows = rows(&text);
            let listed: BTreeSet<&String> = rows.iter().flat_map(|(names, _)| names).collect();
            for name in &here {
                if !listed.contains(name) {
                    wrong.push(format!("{shown}: {name} isn't listed"));
                }
            }
            for name in listed {
                if !folder.join(name).exists() {
                    wrong.push(format!("{shown}: {name} is listed, and isn't there"));
                }
            }
            for name in parts_named(&text) {
                if !code.contains(&name) {
                    wrong.push(format!("{shown}: there's no `{name}` in the code to use"));
                }
            }
            for (names, words) in &rows {
                let long = words.chars().count();
                if long > LONGEST {
                    wrong.push(format!(
                        "{shown}: {}'s row is {long} letters long, and can be {LONGEST}",
                        names.join(", ")
                    ));
                }
            }
        }
    }
    for name in here {
        let inside = folder.join(name);
        if inside.is_dir() {
            check(&inside, root, code, wrong);
        }
    }
}

#[test]
fn every_description_matches_its_folder() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = root.canonicalize().expect("the repository");
    let mut wrong = Vec::new();
    let mut code = String::new();
    code_under(&root.join("crates"), &mut code);
    check(&root, &root, &code, &mut wrong);
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
