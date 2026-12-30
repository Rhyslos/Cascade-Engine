use super::*;
use game::world::Look;
use std::path::PathBuf;

/// A folder of its own for one test, removed afterwards.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("cas-copies-{name}-{}", std::process::id()));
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

/// Saves `world` as `name.centity` in `folder`; its ID once the Library has
/// seen it.
fn saved(folder: &Folder, name: &str, world: &World) -> (Library, String) {
    crate::level_file::save(&folder.0.join(format!("{name}.centity")), world).unwrap();
    let library = Library::open(&folder.0);
    let id = library
        .at(&format!("{name}.centity"))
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
    own_parts(&mut level, &library, &std::collections::HashMap::new());
    assert_eq!(
        level.get(copy).unwrap().link.as_ref().unwrap().own,
        vec![Part::Look]
    );
    // The file's slime gets a collider: the copy takes it, keeping its red.
    let mut changed = slime();
    let top = changed.iter().next().unwrap().0;
    changed.get_mut(top).unwrap().collider =
        Some(game::colliders::Collider::solid(game::colliders::NEW_BOX));
    crate::level_file::save(&folder.0.join("Slime.centity"), &changed).unwrap();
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
    crate::level_file::save(&folder.0.join("Slime.centity"), &inside).unwrap();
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
    crate::level_file::save(&folder.0.join("Slime.centity"), &changed).unwrap();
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

#[test]
fn saving_as_an_entity_file_keeps_every_part() {
    let inside = std::env::temp_dir().join(format!("cas-save-entity-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&inside);
    std::fs::create_dir_all(&inside).unwrap();
    let project = crate::project::create(&inside, "Game").unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&project.root));
    let root = project.root.clone();
    editor.project = Some(project);
    let bullet = editor
        .world
        .spawn("Bullet", game::world::Transform::default());
    let other = editor
        .world
        .spawn("Target", game::world::Transform::default());
    {
        let entity = editor.world.get_mut(bullet).unwrap();
        entity.projectile = Some(Box::default());
        entity.text = Some(Box::default());
        entity.tags = vec!["Shot".into()];
        entity.code = vec![game::code::Component::new("Bullet")];
        entity.category = Some("Things".into());
        entity.links = vec![game::links::Link {
            from: "Entity".into(),
            event: "Entered".into(),
            to: other,
            module: "Health".into(),
            method: "hurt".into(),
        }];
    }
    editor.save_as_entity_file(bullet);
    let text = std::fs::read_to_string(root.join("Bullet.centity")).unwrap();
    let saved = game::level::read(&text).unwrap();
    let (_, entity) = saved.iter().next().unwrap();
    assert!(entity.projectile.is_some() && entity.text.is_some());
    assert_eq!(entity.tags, ["Shot"]);
    assert_eq!(entity.code[0].module, "Bullet");
    assert_eq!(
        entity.category, None,
        "the level's own grouping stays there"
    );
    assert!(
        entity.links.is_empty(),
        "a link out of the file can't be kept"
    );
    // Where it stands it's a copy, and nothing of it is its own.
    let copy = editor.world.get(bullet).unwrap();
    assert!(copy.link.as_ref().is_some_and(|l| l.own.is_empty()));
    let _ = std::fs::remove_dir_all(&inside);
}

#[test]
fn a_copy_follows_its_file_changing_and_a_save_never_takes_the_old_values_as_its_own() {
    let folder = Folder::new("follow");
    let (library, file) = saved(&folder, "Slime", &slime());
    let mut editor = Editor::headless();
    let mut level = World::default();
    let copy = copy_of(&mut level, &file, vec![]);
    expand(&mut level, &library, &mut Vec::new());
    editor.library = Some(library);
    editor.world = level;
    editor.remember_copy_files();
    // Tinted red in the level: its own.
    editor
        .world
        .get_mut(copy)
        .unwrap()
        .look
        .as_mut()
        .unwrap()
        .tint = [1.0, 0.0, 0.0, 1.0];
    // The file is changed (in its own tab): its look's picture and a
    // collider.
    let mut changed = slime();
    let top = changed.iter().next().unwrap().0;
    changed.get_mut(top).unwrap().collider =
        Some(game::colliders::Collider::solid(game::colliders::NEW_BOX));
    crate::level_file::save(&folder.0.join("Slime.centity"), &changed).unwrap();
    // Saved before the level follows: the collider it lacks isn't its own.
    let mut saving = editor.world.clone();
    super::own_parts(
        &mut saving,
        editor.library.as_ref().unwrap(),
        &editor.copy_files,
    );
    let own = &saving.get(copy).unwrap().link.as_ref().unwrap().own;
    assert!(!own.contains(&Part::Collider), "{own:?}");
    assert!(own.contains(&Part::Look));
    // The level follows the file: the collider comes, the tint stays.
    let id = crate::library::AssetId::parse(&file).unwrap();
    editor.follow_copy_files(&[id]);
    let entity = editor.world.get(copy).unwrap();
    assert!(entity.collider.is_some());
    assert_eq!(entity.look.as_ref().unwrap().tint, [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(editor.history.next_undo(), Some("Follow Slime's changes"));
}

#[test]
fn a_copy_follows_a_change_to_one_of_its_file_s_children() {
    let hero = |inside: bool| {
        let mut world = World::default();
        let top = world.spawn("Hero", Transform::default());
        let camera = world.spawn("Camera", Transform::default());
        world.set_parent(camera, Some(top)).unwrap();
        world.get_mut(camera).unwrap().camera = Some(Box::new(game::cameras::Camera {
            areas: inside,
            ..Default::default()
        }));
        world
    };
    let folder = Folder::new("follow child");
    let (library, file) = saved(&folder, "Hero", &hero(false));
    let mut editor = Editor::headless();
    let mut level = World::default();
    copy_of(&mut level, &file, vec![]);
    expand(&mut level, &library, &mut Vec::new());
    editor.library = Some(library);
    editor.world = level;
    editor.remember_copy_files();
    crate::level_file::save(&folder.0.join("Hero.centity"), &hero(true)).unwrap();
    editor.follow_copy_files(&[crate::library::AssetId::parse(&file).unwrap()]);
    let camera = editor.world.iter().find_map(|(_, e)| e.camera.as_ref());
    assert!(camera.unwrap().areas);
}

#[test]
fn a_copy_s_own_camera_and_skeleton_clip_are_kept() {
    let mut theirs = World::default();
    let top = theirs.spawn("Hero", Transform::default());
    let entity = theirs.get_mut(top).unwrap();
    entity.camera = Some(Box::default());
    entity.skeleton = Some(Box::default());
    entity.follows = Some(Box::new(game::paths::Follows {
        path: Some(top),
        ..Default::default()
    }));
    let mut mine = theirs.clone();
    let other = mine.spawn("Path", Transform::default());
    let own = |mine: &World| differing(mine.get(top).unwrap(), theirs.get(top).unwrap());
    // The path is the copy's own entity, not a change.
    mine.get_mut(top).unwrap().follows.as_mut().unwrap().path = Some(other);
    assert_eq!(own(&mine), []);
    let entity = mine.get_mut(top).unwrap();
    entity.camera.as_mut().unwrap().offset = [3.0, 0.0];
    entity.skeleton.as_mut().unwrap().clip = Some("Walk".into());
    assert_eq!(own(&mine), [Part::Camera, Part::Skeleton]);
}

#[test]
fn a_copy_s_joint_is_its_file_s_until_it_s_joined_or_hung_elsewhere() {
    use game::joints::{Is, Joint};
    let mut file = World::default();
    let top = file.spawn("Lamp", Transform::default());
    file.get_mut(top).unwrap().joint = Some(Box::new(Joint {
        there: Some([0.0, 3.0]),
        ..Joint::new(Is::Rope)
    }));
    let mut world = World::default();
    let post = world.spawn("Post", Transform::default());
    let lamp = world.spawn("Lamp", Transform::at([20.0, 7.0]));
    world.graft(&file, top, lamp);
    let own = |world: &World| differing_at(world, lamp, &file, top).unwrap();
    assert_eq!(
        own(&world),
        [],
        "it hangs three units up, as its file's does"
    );
    fn joint(world: &mut World, id: EntityId) -> &mut Joint {
        world.get_mut(id).unwrap().joint.as_mut().unwrap()
    }
    joint(&mut world, lamp).there = Some([20.0, 11.0]);
    assert_eq!(own(&world), [Part::Joint]);
    joint(&mut world, lamp).there = Some([20.0, 10.0]);
    joint(&mut world, lamp).to = Some(post);
    assert_eq!(own(&world), [Part::Joint]);
}

#[test]
fn a_copy_in_3d_held_by_a_place_as_its_file_is_isn_t_changed() {
    use game::in3d::In3d;
    use game::joints::{Is, Joint};
    let lamp = |world: &mut World, at: [f32; 3], there: [f32; 3]| {
        let id = world.spawn("Lamp", Transform::default());
        let entity = world.get_mut(id).unwrap();
        entity.in3d = Some(Box::new(In3d::at(at)));
        let solid = game::joints3::Solid {
            there: Some(there),
            ..Default::default()
        };
        entity.joint = Some(Box::new(Joint {
            solid: Some(Box::new(solid)),
            ..Joint::new(Is::Rope)
        }));
        id
    };
    let (mut file, mut world) = (World::default(), World::default());
    let top = lamp(&mut file, [0.0; 3], [0.0, 2.0, 0.0]);
    let same = lamp(&mut world, [4.0, 1.0, 9.0], [4.0, 3.0, 9.0]);
    let other = lamp(&mut world, [4.0, 1.0, 9.0], [4.0, 5.0, 9.0]);
    assert_eq!(differing_at(&world, same, &file, top), Some(vec![]));
    let own = differing_at(&world, other, &file, top);
    assert_eq!(own, Some(vec![Part::Joint]));
}
