use super::*;

#[test]
fn the_guide_is_found_beside_the_program_and_beside_its_build() {
    let root = std::env::temp_dir().join(format!("cascade-guide-{}", std::process::id()));
    let program = root.join("target/debug/cascade-engine");
    std::fs::create_dir_all(root.join("target/debug/user-guide")).unwrap();
    std::fs::create_dir_all(root.join("target/user-guide")).unwrap();
    assert_eq!(page_of(&program), None);
    let built = root.join("target/user-guide/index.html");
    std::fs::write(&built, "guide").unwrap();
    assert_eq!(page_of(&program), Some(built));
    let beside = root.join("target/debug/user-guide/index.html");
    std::fs::write(&beside, "guide").unwrap();
    assert_eq!(page_of(&program), Some(beside));
    std::fs::remove_dir_all(&root).unwrap();
}
