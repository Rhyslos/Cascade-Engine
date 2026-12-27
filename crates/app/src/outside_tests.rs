use cas::info::gather_hosted;
use cas::project::{Disk, HOST_FOLDER, HostFolder, check_hosted, project_folder};
use std::path::{Path, PathBuf};

/// A sample's own copy for `test`, checked as opening it in the editor does.
fn opened(sample: &str, test: &str) -> PathBuf {
    let from = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../samples")
        .join(sample);
    let to = std::env::temp_dir().join(format!(
        "cascade-outside-{test}-{sample}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&to);
    copy(&from, &to);
    crate::editor::Editor::check_project(&to).unwrap();
    to
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let (path, to) = (entry.path(), to.join(entry.file_name()));
        if path.is_dir() {
            copy(&path, &to);
        } else {
            std::fs::copy(&path, &to).unwrap();
        }
    }
}

/// Every Cas file under `folder`, the engine's own among them.
fn code(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            code(&path, found);
        } else if path.extension().is_some_and(|e| e == "cas") {
            found.push(path);
        }
    }
}

#[test]
fn the_samples_code_has_no_false_mistakes_outside_the_engine() {
    for sample in ["first-level", "platformer", "town", "playground"] {
        let folder = opened(sample, "clean");
        let host = HostFolder::read(&folder)
            .unwrap()
            .expect("the library is left");
        assert_eq!(host.program, crate::branding::NAME);
        let mut files = Vec::new();
        code(&folder, &mut files);
        assert!(files.len() > 1, "{sample}: {files:?}");
        for file in files {
            let (root, name) = project_folder(&file);
            assert_eq!(root, folder, "{}", file.display());
            let text = std::fs::read_to_string(&file).unwrap();
            let shown = file.to_string_lossy();
            let mut disk = Disk { folder: root };
            let given = host.host_for(&file);
            let built = check_hosted(&shown, &name, &text, &mut disk, &given);
            assert!(built.result.is_ok(), "{shown}: {:?}", built.result.err());
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
}

#[test]
fn every_name_in_the_library_says_what_its_for() {
    let folder = opened("first-level", "words");
    let file = folder.join(HOST_FOLDER).join("game.cas");
    let text = std::fs::read_to_string(&file).unwrap();
    let info = gather_hosted(
        "game.cas",
        "game",
        &text,
        &mut Disk {
            folder: folder.clone(),
        },
        &cas::project::Host::default(),
    );
    assert!(info.mistakes.is_empty(), "{:?}", info.mistakes);
    let silent: Vec<&str> = info
        .definitions
        .iter()
        .filter(|d| {
            matches!(d.kind, "module" | "state" | "method" | "event" | "field")
                && d.about.is_none()
                // The game's own names, and the editor's two that game code never needs.
                && !d.inside.is_some_and(|i| info.definitions[i].name == "Layer")
                && !matches!(d.name.as_str(), "when" | "does")
        })
        .map(|d| d.name.as_str())
        .collect();
    assert!(
        silent.is_empty(),
        "these have no comment above them: {silent:?}"
    );
    std::fs::remove_dir_all(folder).unwrap();
}
