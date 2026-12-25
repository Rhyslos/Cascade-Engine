use super::*;

#[test]
fn words_drawn_in_the_frame_a_font_is_given_in_don_t_stop_the_program() {
    let folder = std::env::temp_dir().join(format!("cas-screen-fonts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let font = include_bytes!("../../assets/fonts/Inter-Bold.ttf");
    std::fs::write(folder.join("Storybook.ttf"), font).unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
    let ctx = egui::Context::default();
    crate::ui::theme::apply(&ctx);
    let mut families = Vec::new();
    for _ in 0..2 {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            editor.keep_screen_fonts(ui.ctx());
            let (family, _) = editor.screen_fonts.families("Storybook");
            let font = egui::FontId::new(16.0, family.clone());
            let _ = ui
                .painter()
                .layout_no_wrap("Hello".into(), font, egui::Color32::WHITE);
            families.push(family);
        });
        out.textures_delta.clear();
    }
    assert_eq!(families.first(), Some(&egui::FontFamily::Proportional));
    let own = crate::ui::theme::project_family("Storybook");
    assert_eq!(families.last(), Some(&own));
    let _ = std::fs::remove_dir_all(&folder);
}
