use super::*;

#[test]
fn old_endings_become_cascade_s_and_others_stay() {
    assert_eq!(new_name("level.vlevel").as_deref(), Some("level.clevel"));
    assert_eq!(
        new_name("hero.png.vmeta").as_deref(),
        Some("hero.png.cmeta")
    );
    assert_eq!(
        new_name("level.vlevel.vmeta").as_deref(),
        Some("level.clevel.cmeta")
    );
    assert_eq!(new_name("Slime.entity").as_deref(), Some("Slime.centity"));
    assert_eq!(new_name("Town.VGE").as_deref(), Some("Town.cge"));
    assert_eq!(new_name("hero.png"), None);
    assert_eq!(new_name("crops.cas"), None);
    // A file called after an ending keeps its own name.
    assert_eq!(new_name("entity.png"), None);
}

#[test]
fn an_old_project_is_renamed_as_it_opens_and_its_first_level_followed() {
    let root = std::env::temp_dir().join(format!("cas-old-endings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("art")).unwrap();
    std::fs::create_dir_all(root.join(".saves")).unwrap();
    std::fs::write(
        root.join("Farm.vge"),
        "format = 1\nname = \"Farm\"\nmain = \"level.vlevel\"\n",
    )
    .unwrap();
    for file in [
        "level.vlevel",
        "level.vlevel.vmeta",
        "art/hero.png.vmeta",
        "Slime.entity",
        ".saves/one.vsave",
    ] {
        std::fs::write(root.join(file), "").unwrap();
    }
    // A file whose new name is taken is left alone.
    std::fs::write(root.join("art/Walk.vclips"), "old").unwrap();
    std::fs::write(root.join("art/Walk.canim"), "new").unwrap();
    std::fs::write(root.join("art/Run.cclips"), "").unwrap();
    assert_eq!(bring_up_to_date(&root), Ok(7));
    for file in [
        "Farm.cge",
        "level.clevel",
        "level.clevel.cmeta",
        "art/hero.png.cmeta",
        "Slime.centity",
        ".saves/one.csave",
        "art/Run.canim",
    ] {
        assert!(root.join(file).exists(), "{file}");
    }
    assert!(root.join("art/Walk.vclips").exists());
    let project = std::fs::read_to_string(root.join("Farm.cge")).unwrap();
    assert!(project.contains("main = \"level.clevel\""), "{project}");
    // Done once: nothing more the next time.
    assert_eq!(bring_up_to_date(&root), Ok(0));
    let _ = std::fs::remove_dir_all(&root);
}
