use super::*;
use game::world::Look;
use std::path::PathBuf;

/// A folder of its own for one test, removed afterwards.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("veer-copies-{name}-{}", std::process::id()));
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

/// Saves `world` as `name.entity` in `folder`; its ID once the Library has
/// seen it.
fn saved(folder: &Folder, name: &str, world: &World) -> (Library, String) {
    crate::level_file::save(&folder.0.join(format!("{name}.entity")), world).unwrap();
    let library = Library::open(&folder.0);
    let id = library
        .at(&format!("{name}.entity"))
        .and_then(|e| e.id.as_ref())
        .map(|i| i.as_str().to_string())
        .unwrap();
    (library, id)
}

/// A slime: green, with a hat.
fn slime() -> World {
    let mut world = World::default();
    let slime = world.spawn("Slime", Transform::default());
    world.get_mut(slime).unwrap().look = Some(Look::new("green"));
    world.spawn_child(slime, "Hat", Transform::at([0.0, 1.0]));
    world
}

fn copy_of(level: &mut World, file: &str, own: Vec<Part>) -> EntityId {
    let copy = level.spawn("Slime", Transform::at([5.0, 0.0]));
    level.get_mut(copy).unwrap().link = Some(Link {
        file: file.to_string(),
        own,
    });
    copy
}

#[test]
fn a_level_s_copies_are_grafted_from_their_files_when_it_opens() {
    let folder = Folder::new("graft");
    let (library, file) = saved(&folder, "Slime", &slime());
    let mut level = World::default();
    let copy = copy_of(&mut level, &file, vec![]);
    assert!(expand(&mut level, &library, &mut Vec::new()).is_empty());
    let entity = level.get(copy).unwrap();
    assert_eq!(entity.look.as_ref().unwrap().picture, "green");
    assert_eq!(level.get(entity.children()[0]).unwrap().name, "Hat");
}

#[test]
fn what_a_copy_changed_is_its_own_and_kept_when_the_file_changes() {
    let folder = Folder::new("own");
    let (library, file) = saved(&folder, "Slime", &slime());
    let mut level = World::default();
    let copy = copy_of(&mut level, &file, vec![]);
    expand(&mut level, &library, &mut Vec::new());
    // Tinted red in the level: its look is its own.
    level.get_mut(copy).unwrap().look.as_mut().unwrap().tint = [1.0, 0.0, 0.0, 1.0];
    own_parts(&mut level, &library);
    assert_eq!(
        level.get(copy).unwrap().link.as_ref().unwrap().own,
        vec![Part::Look]
    );
    // The file's slime gets a collider: the copy takes it, keeping its red.
    let mut changed = slime();
    let top = changed.iter().next().unwrap().0;
    changed.get_mut(top).unwrap().collider =
        Some(game::colliders::Collider::solid(game::colliders::NEW_BOX));
    crate::level_file::save(&folder.0.join("Slime.entity"), &changed).unwrap();
    let text = game::level::write(&level);
    let mut opened = game::level::read(&text).unwrap();
    expand(&mut opened, &library, &mut Vec::new());
    let (_, again) = opened.iter().find(|(_, e)| e.link.is_some()).unwrap();
    assert_eq!(again.look.as_ref().unwrap().tint, [1.0, 0.0, 0.0, 1.0]);
    assert!(again.collider.is_some());
}

#[test]
fn a_file_can_never_hold_a_copy_of_itself_and_a_missing_file_says_so() {
    let folder = Folder::new("itself");
    let (library, file) = saved(&folder, "Slime", &slime());
    // The slime's file, holding a copy of the slime.
    let mut inside = slime();
    copy_of(&mut inside, &file, vec![]);
    let top = inside.iter().next().unwrap().0;
    let last = inside.iter().last().unwrap().0;
    inside.set_parent(last, Some(top)).unwrap();
    crate::level_file::save(&folder.0.join("Slime.entity"), &inside).unwrap();
    let mut level = World::default();
    copy_of(&mut level, &file, vec![]);
    let said = expand(&mut level, &library, &mut Vec::new());
    assert!(said[0].contains("would hold a copy of itself"), "{said:?}");
    let mut lost = World::default();
    copy_of(&mut lost, "0000000000000000", vec![]);
    let said = expand(&mut lost, &library, &mut Vec::new());
    assert!(said[0].contains("isn't in the Library"), "{said:?}");
}

#[test]
fn a_copy_s_changed_parts_are_found_and_its_place_never_counts() {
    let file = slime();
    let top = file.iter().next().unwrap().0;
    let theirs = file.get(top).unwrap();
    // Its place isn't in its record at all (the world keeps it apart),
    // so it can never count.
    let mut mine = theirs.clone();
    mine.name = "Slime 2".to_string();
    assert!(differing(&mine, theirs).is_empty());
    mine.look.as_mut().unwrap().tint = [1.0, 0.0, 0.0, 1.0];
    mine.parallax = Some(game::parallax::Parallax::default());
    assert_eq!(differing(&mine, theirs), vec![Part::Look, Part::Parallax]);
    // A text of its own, and a projectile whose layers differ, are its own.
    let mut bullet = theirs.clone();
    bullet.projectile = Some(Box::new(game::projectiles::Projectile::default()));
    let mut mine = bullet.clone();
    mine.projectile.as_deref_mut().unwrap().layers = 0b10;
    mine.text = Some(Box::new(game::texts::Text::default()));
    assert_eq!(
        differing(&mine, &bullet),
        vec![Part::Projectile, Part::Text]
    );
    // What a flying projectile has done so far never counts.
    let mut flown = bullet.clone();
    flown.projectile.as_deref_mut().unwrap().gone = 3.0;
    assert!(differing(&flown, &bullet).is_empty());
}

#[test]
fn a_copy_is_found_from_any_of_its_file_s_children() {
    let folder = Folder::new("copy-of");
    let (library, file) = saved(&folder, "Slime", &slime());
    let mut level = World::default();
    let copy = copy_of(&mut level, &file, vec![]);
    expand(&mut level, &library, &mut Vec::new());
    let hat = level.get(copy).unwrap().children()[0];
    assert_eq!(super::copy_of(&level, hat), Some(copy));
    assert_eq!(super::copy_of(&level, copy), Some(copy));
    let plain = level.spawn("Rock", Transform::default());
    assert_eq!(super::copy_of(&level, plain), None);
    // The Level list never moves a child from the file, nor anything into
    // a copy's children from its file.
    assert!(!super::super::level_panel::reparent(&mut level, hat, None));
    assert!(!super::super::level_panel::reparent(
        &mut level,
        plain,
        Some(hat)
    ));
}

#[test]
fn update_from_its_file_takes_the_file_now_keeping_what_the_copy_changed() {
    let folder = Folder::new("update");
    let (library, file) = saved(&folder, "Slime", &slime());
    let mut editor = Editor::headless();
    let mut level = World::default();
    let copy = copy_of(&mut level, &file, vec![]);
    expand(&mut level, &library, &mut Vec::new());
    editor.library = Some(library);
    editor.world = level;
    // The Copy card reads the file as it is when the copy is picked.
    assert!(editor.copy_file(&file).is_some());
    // Tinted red in the level, since it was grafted.
    editor
        .world
        .get_mut(copy)
        .unwrap()
        .look
        .as_mut()
        .unwrap()
        .tint = [1.0, 0.0, 0.0, 1.0];
    // The file changes on disk: a collider, and the hat becomes a crown.
    let mut changed = slime();
    let top = changed.iter().next().unwrap().0;
    changed.get_mut(top).unwrap().collider =
        Some(game::colliders::Collider::solid(game::colliders::NEW_BOX));
    let hat = changed.get(top).unwrap().children()[0];
    changed.get_mut(hat).unwrap().name = "Crown".into();
    crate::level_file::save(&folder.0.join("Slime.entity"), &changed).unwrap();
    editor.update_copy(copy);
    let entity = editor.world.get(copy).unwrap();
    assert_eq!(entity.look.as_ref().unwrap().tint, [1.0, 0.0, 0.0, 1.0]);
    assert!(entity.collider.is_some());
    let children: Vec<String> = entity
        .children()
        .iter()
        .map(|c| editor.world.get(*c).unwrap().name.clone())
        .collect();
    assert_eq!(children, ["Crown"]);
    assert_eq!(
        editor.message.as_deref(),
        Some("Update Slime from its file")
    );
}
