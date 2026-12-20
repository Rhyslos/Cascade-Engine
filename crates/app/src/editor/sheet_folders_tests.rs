use super::*;

fn cutting() -> Cutting {
    let picture = image::RgbaImage::from_pixel(64, 16, image::Rgba([9, 9, 9, 255]));
    let texture = eframe::egui::Context::default().load_texture(
        "test",
        eframe::egui::ColorImage::filled([1, 1], eframe::egui::Color32::WHITE),
        eframe::egui::TextureOptions::NEAREST,
    );
    let mut cutting = Cutting::new("town", picture, texture, "Town".into());
    cutting.grid.cell = [16, 16];
    cutting
}

#[test]
fn folders_are_made_with_free_names_inside_each_other() {
    let mut c = cutting();
    assert_eq!(new_folder(&mut c, "").as_deref(), Some("Folder"));
    assert_eq!(new_folder(&mut c, "").as_deref(), Some("Folder2"));
    assert_eq!(
        new_folder(&mut c, "Folder").as_deref(),
        Some("Folder/Folder")
    );
    let top: Vec<&str> = subfolders(&c, "").iter().map(|f| f.path.as_str()).collect();
    assert_eq!(top, ["Folder", "Folder2"]);
    assert_eq!(subfolders(&c, "Folder").len(), 1);
}

#[test]
fn a_piece_is_in_one_folder_at_most() {
    let mut c = cutting();
    new_folder(&mut c, "");
    new_folder(&mut c, "");
    let rect = [0, 0, 16, 16];
    assert_eq!(folder_of(&c, rect), "");
    put_in_folder(&mut c, rect, "Folder");
    put_in_folder(&mut c, rect, "Folder2");
    assert_eq!(folder_of(&c, rect), "Folder2");
    assert!(c.folders[0].pieces.is_empty());
    put_in_folder(&mut c, rect, "");
    assert_eq!(folder_of(&c, rect), "", "back at the top");
}

#[test]
fn renaming_a_folder_takes_the_folders_inside_it_along_and_bad_names_say_why() {
    let mut c = cutting();
    new_folder(&mut c, "");
    new_folder(&mut c, "");
    new_folder(&mut c, "Folder");
    assert_eq!(
        rename_folder(&mut c, "Folder", "Town").as_deref(),
        Ok("Town")
    );
    assert!(c.folders.iter().any(|f| f.path == "Town/Folder"));
    for bad in ["", "Two words", "9Lives", "Folder2"] {
        let why = rename_folder(&mut c, "Town", bad).unwrap_err();
        assert!(!why.is_empty(), "{bad}");
    }
    assert!(c.folders.iter().any(|f| f.path == "Town"), "kept as it was");
}

#[test]
fn deleting_a_folder_moves_its_pieces_and_folders_up() {
    let mut c = cutting();
    new_folder(&mut c, "");
    new_folder(&mut c, "Folder");
    new_folder(&mut c, "Folder/Folder");
    let rect = [16, 0, 16, 16];
    put_in_folder(&mut c, rect, "Folder/Folder");
    delete_folder(&mut c, "Folder/Folder");
    assert_eq!(folder_of(&c, rect), "Folder", "its piece moved up");
    assert!(
        c.folders.iter().any(|f| f.path == "Folder/Folder"),
        "its folder moved up"
    );
    delete_folder(&mut c, "Folder");
    assert_eq!(folder_of(&c, rect), "", "at the top now");
    assert_eq!(c.folders.len(), 1);
    assert_eq!(c.folders[0].path, "Folder");
}
