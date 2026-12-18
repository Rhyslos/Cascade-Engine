use super::*;
use crate::ui::test_window::{Window, click};

#[test]
fn clicking_a_button_on_the_bar_picks_it() {
    let mut window = Window::new();
    let mut picked = None;
    let mut draw = |ui: &mut egui::Ui| {
        let buttons = [
            ToolButton {
                icon: Icon::Select,
                name: "Select",
                key: Some(egui::Key::Q),
                on: true,
            },
            ToolButton {
                icon: Icon::Move,
                name: "Move",
                key: Some(egui::Key::W),
                on: false,
            },
        ];
        let area = ui.max_rect();
        let (_, clicked, _) = tool_bar(ui, area, area.bottom() - 10.0, "test bar", &buttons);
        if clicked.is_some() {
            picked = clicked;
        }
    };
    window.frame(vec![], &mut draw);
    let spot = window.find("Move");
    assert!(spot.width() > 0.0);
    click(&mut window, spot.center(), &mut draw);
    assert_eq!(picked, Some(1));
}
