use super::*;
use game::world::Transform;

/// A folder of its own for one test, removed afterwards.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("cas-level-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_saved_level_opens_again() {
    let folder = Folder::new("round");
    let mut world = World::default();
    world.spawn("Tree", Transform::at([1.0, 2.0]));
    let path = folder.0.join("forest.clevel");
    save(&path, &world).unwrap();
    let opened = read(&path).unwrap();
    assert_eq!(opened.iter().next().unwrap().1.name, "Tree");
    assert!(!folder.0.join("forest.clevel.saving").exists());
}

#[test]
fn saving_again_replaces_the_file() {
    let folder = Folder::new("again");
    let path = folder.0.join("level.clevel");
    let mut world = World::default();
    save(&path, &world).unwrap();
    world.spawn("Rock", Transform::default());
    save(&path, &world).unwrap();
    assert_eq!(read(&path).unwrap().len(), 1);
}

#[test]
fn files_that_arent_levels_are_refused_saying_why() {
    let folder = Folder::new("bad");
    let missing = folder.0.join("missing.clevel");
    assert!(read(&missing).is_err());
    let binary = folder.0.join("binary.clevel");
    std::fs::write(&binary, [0xff, 0xfe, 0x00]).unwrap();
    assert_eq!(read(&binary).unwrap_err(), "it isn't text");
    let big = folder.0.join("big.clevel");
    std::fs::write(&big, vec![b' '; game::level::MAX_BYTES + 10]).unwrap();
    assert!(read(&big).unwrap_err().contains("bigger"));
}

#[test]
fn a_saved_name_gets_the_extension_once() {
    assert_eq!(
        with_extension(Path::new("a/forest")),
        Path::new("a/forest.clevel")
    );
    assert_eq!(
        with_extension(Path::new("forest.clevel")),
        Path::new("forest.clevel")
    );
    assert_eq!(
        with_extension(Path::new("forest.CLEVEL")),
        Path::new("forest.CLEVEL")
    );
    assert_eq!(
        with_extension(Path::new("my.forest")),
        Path::new("my.forest.clevel")
    );
}
