use super::*;

#[test]
fn values_are_shown_short_and_as_cas_writes_them() {
    assert_eq!(shown(&Value::Nothing), "nothing");
    assert_eq!(shown(&Value::Float(2.5)), "2.5");
    assert_eq!(shown(&Value::Float(3.0)), "3");
    assert_eq!(shown(&Value::Vector2([1.0, -0.25])), "[1, -0.25]");
    assert_eq!(shown(&Value::Text("Hi".into())), "\"Hi\"");
    assert_eq!(
        shown(&Value::Option {
            state: "Mood".into(),
            option: "Calm".into()
        }),
        "Mood.Calm"
    );
    assert_eq!(shown(&Value::Array(Vec::new())), "0 items");
    assert_eq!(
        shown(&Value::Array(vec![(Value::Int(0), Value::Int(4))])),
        "1 item"
    );
}

#[test]
fn lists_grids_and_data_open_to_show_what_they_hold() {
    use crate::ui::test_window::{Window, click};
    let list = Value::Array(vec![
        (Value::Int(0), Value::Text("Sword".into())),
        (
            Value::Int(1),
            Value::Array(vec![(Value::Int(0), Value::Int(7))]),
        ),
    ]);
    assert!(openable(&list));
    assert!(!openable(&Value::Array(Vec::new())));
    assert!(!openable(&Value::Int(3)));
    assert!(openable(&Value::Grid {
        width: 2,
        height: 1,
        squares: vec![Value::Int(1), Value::Int(2)],
    }));
    // Drawn open: each item has its row, named by its key.
    let open = std::cell::Cell::new(false);
    let mut window = Window::high(300.0);
    let at = std::cell::Cell::new(egui::Rect::NOTHING);
    let mut draw = |ui: &mut egui::Ui| {
        let row = opener(ui, &list, open.get());
        at.set(row.rect);
        if row.clicked() {
            open.set(!open.get());
        }
        if open.get() {
            inside(ui, &list, 0);
        }
    };
    window.frame(vec![], &mut draw);
    click(&mut window, at.get().center(), &mut draw);
    window.frame(vec![], &mut draw);
    assert!(open.get(), "a click opens it");
    assert_eq!(key_words(&Value::Int(1)), "1");
    assert_eq!(key_words(&Value::Text("gold".into())), "\"gold\"");
}
