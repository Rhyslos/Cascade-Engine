use super::*;

#[test]
fn a_dragged_tab_lands_before_the_one_it_was_dropped_on_and_keeps_its_place() {
    let mut editor = Editor::headless();
    let shown = vec![DocTab::Level(0), DocTab::Clips, DocTab::Screen];
    let key = |e: &Editor, t| e.doc_tab_key(t);
    let screen = key(&editor, DocTab::Screen);
    editor.move_doc_tab(&shown, &screen, 0);
    assert_eq!(editor.tab_order[0], screen);
    assert_eq!(editor.tab_order.len(), 3);
    // To the end.
    let level = key(&editor, DocTab::Level(0));
    editor.move_doc_tab(&shown, &level, 3);
    assert_eq!(editor.tab_order.last(), Some(&level));
    // Shown in that order: the level's tab is the only one open here.
    assert_eq!(editor.open_doc_tabs(), vec![DocTab::Level(0)]);
}

#[test]
fn closing_others_keeps_the_one_asked_for() {
    let mut editor = Editor::headless();
    let tabs = editor.open_doc_tabs();
    assert_eq!(tabs, vec![DocTab::Level(0)]);
    editor.close_other_tabs(DocTab::Level(0));
    assert_eq!(editor.open_doc_tabs(), vec![DocTab::Level(0)]);
}
