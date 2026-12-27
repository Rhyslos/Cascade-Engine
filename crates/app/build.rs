//! Builds the logo into the Windows program file, so Explorer and the
//! Start menu show it; and the sample games into every one, for the launcher.

use std::fmt::Write;
use std::path::{Path, PathBuf};

fn main() {
    let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples");
    println!("cargo:rerun-if-changed={}", samples.display());
    // With no such file the program doesn't build, and says so.
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default());
    if let Err(why) = std::fs::write(out.join("samples.rs"), samples_in(&samples)) {
        println!("cargo:warning=the samples weren't built in: {why}");
    }
    println!("cargo:rerun-if-changed=../../branding/logo.ico");
    #[cfg(windows)]
    {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("../../branding/logo.ico");
        if let Err(why) = resource.compile() {
            println!("cargo:warning=the program's icon wasn't built in: {why}");
        }
    }
}

/// Every sample's files as code: each folder's name, and each file's place in it
/// and what's in it.
fn samples_in(folder: &Path) -> String {
    let mut code = String::from("static FILES: &[(&str, Files)] = &[\n");
    for sample in inside(folder).into_iter().filter(|p| p.is_dir()) {
        let mut files = Vec::new();
        gather(&sample, &mut files);
        let _ = writeln!(code, "({:?}, &[", name(&sample));
        for file in files {
            let place = file.strip_prefix(&sample).unwrap_or(&file);
            let place: Vec<String> = place.iter().map(|p| p.to_string_lossy().into()).collect();
            let full = file.canonicalize().unwrap_or(file);
            let _ = writeln!(code, "({:?}, include_bytes!({:?})),", place.join("/"), full);
        }
        code.push_str("]),\n");
    }
    code.push_str("];\n");
    code
}

/// Adds the files a player of the sample in `folder` wants: not how it was made
/// or is tested, nor what the editor keeps beside it.
fn gather(folder: &Path, files: &mut Vec<PathBuf>) {
    for path in inside(folder) {
        let name = name(&path);
        let left_out = name == "tools" || name == "description.md" || name.ends_with(".txt");
        if left_out || name.starts_with('.') && name != ".gitignore" {
            continue;
        }
        if path.is_dir() {
            gather(&path, files);
        } else {
            files.push(path);
        }
    }
}

fn name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// What's in `folder`, always in the same order.
fn inside(folder: &Path) -> Vec<PathBuf> {
    let found = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut found: Vec<PathBuf> = found.map(|entry| entry.path()).collect();
    found.sort();
    found
}
