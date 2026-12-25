use super::*;
use crate::ui::test_window::{Window, click};

fn page() -> OpenClips {
    let mut clips = Clips::new("0123456789abcdef");
    clips.clips.push(Clip::new("Walk", vec!["k 1".to_string()]));
    OpenClips::new(
        "art/k.canim",
        AssetId::parse("fedcba9876543210").unwrap(),
        clips,
        String::new(),
    )
}

/// Adds the piece `name` after the picked clip's frames, facing the way
/// shown.
fn add_frame(page: &mut OpenClips, name: &str) {
    let facing = page.drawn_facing();
    if let Some(clip) = page.clips.clips.get_mut(page.picked) {
        clip.add_frames(clip.ways, vec![(facing, vec![name.to_string()])], false);
    }
}

#[test]
fn a_frame_is_added_facing_the_way_shown() {
    let mut page = page();
    add_frame(&mut page, "k 2");
    assert_eq!(page.clips.clips[0].frames(Facing::Right), ["k 1", "k 2"]);
    page.clips.clips[0].set_ways(Ways::Four);
    page.facing = Facing::Left;
    add_frame(&mut page, "k 3");
    assert_eq!(page.clips.clips[0].frames(Facing::Left), ["k 3"]);
    assert_eq!(page.clips.clips[0].frames(Facing::Right), ["k 1", "k 2"]);
    // Mirrored, left's strip is right's.
    page.clips.clips[0].mirrors = true;
    add_frame(&mut page, "k 5");
    assert_eq!(page.clips.clips[0].own_frames(Facing::Right).len(), 3);
    page.picked = 9;
    add_frame(&mut page, "k 4");
}

#[test]
fn changes_undo_and_redo_in_order_and_a_new_change_clears_redo() {
    let mut page = page();
    assert!(!page.step(true), "nothing yet");
    let was = page.clips.clone();
    page.clips.clips[0].fps = 12.0;
    page.before_change(was);
    let was = page.clips.clone();
    page.clips.clips.push(Clip::new("Jump", Vec::new()));
    page.picked = 1;
    page.before_change(was);
    assert!(page.step(true));
    assert_eq!(page.clips.clips.len(), 1);
    assert_eq!(page.picked, 0, "the picked clip stays in the list");
    assert!(page.step(true));
    assert_eq!(page.clips.clips[0].fps, 8.0);
    assert!(page.step(false));
    assert_eq!(page.clips.clips[0].fps, 12.0);
    let was = page.clips.clone();
    page.clips.clips[0].looping = false;
    page.before_change(was);
    assert!(
        !page.step(false),
        "a new change clears what could be redone"
    );
}

#[test]
fn its_tab_is_named_after_its_file() {
    assert_eq!(page().name(), "k.canim");
}

#[test]
fn the_columns_give_way_so_the_frames_always_show() {
    let wide = column_widths(1200.0);
    assert_eq!(wide, (size::CLIPS_LIST_W, size::CLIPS_SETTINGS_W));
    // The editor's first size leaves the centre about 530 points wide.
    let (list, settings) = column_widths(530.0);
    assert!(530.0 - list - settings >= 189.0, "{list} {settings}");
    assert!(list >= size::CLIPS_LIST_MIN_W && settings >= size::CLIPS_SETTINGS_MIN_W);
    // Narrower still, the columns stop at their narrowest.
    assert_eq!(
        column_widths(100.0),
        (size::CLIPS_LIST_MIN_W, size::CLIPS_SETTINGS_MIN_W)
    );
    // In between, they shrink smoothly.
    let mut last = column_widths(400.0);
    for width in (401..1200).step_by(10) {
        let now = column_widths(width as f32);
        assert!(now.0 >= last.0 && now.1 >= last.1);
        last = now;
    }
}

#[test]
fn a_frame_dragged_along_the_strip_lands_where_it_was_dropped() {
    let mut page = page();
    add_frame(&mut page, "k 2");
    add_frame(&mut page, "k 3");
    // The first to the end, after the third.
    assert!(move_frame(&mut page, 0, 3));
    assert_eq!(
        page.clips.clips[0].frames(Facing::Right),
        ["k 2", "k 3", "k 1"]
    );
    assert_eq!(page.paused_at, Some(2), "the moved frame is shown");
    // The last to the front.
    assert!(move_frame(&mut page, 2, 0));
    assert_eq!(
        page.clips.clips[0].frames(Facing::Right),
        ["k 1", "k 2", "k 3"]
    );
    // Dropped where it was: nothing moves.
    assert!(!move_frame(&mut page, 1, 1));
    assert!(!move_frame(&mut page, 1, 2));
    assert!(!move_frame(&mut page, 7, 0));
}

#[test]
fn a_drop_goes_before_the_first_tile_whose_middle_is_past_it() {
    let tiles: Vec<Rect> = (0..3)
        .map(|n| Rect::from_min_size(pos2(n as f32 * 50.0, 0.0), vec2(40.0, 40.0)))
        .collect();
    assert_eq!(drop_place(&tiles, -10.0), 0);
    assert_eq!(drop_place(&tiles, 30.0), 1);
    assert_eq!(drop_place(&tiles, 75.0), 2);
    assert_eq!(drop_place(&tiles, 500.0), 3);
}

#[test]
fn stepping_goes_round_the_frames() {
    assert_eq!(stepped(0, 1, 3), 1);
    assert_eq!(stepped(2, 1, 3), 0);
    assert_eq!(stepped(0, -1, 3), 2);
    assert_eq!(stepped(0, 1, 0), 0);
}

#[test]
fn a_picture_not_cut_yet_is_cut_as_its_frames_are_picked() {
    let folder = std::env::temp_dir().join(format!("cas-make-clips-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    image::RgbaImage::from_pixel(32, 16, image::Rgba([9, 9, 9, 255]))
        .save(folder.join("knight.png"))
        .unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
    editor.make_clips("knight.png");
    let page = editor.clips_page.as_ref().unwrap();
    assert!(page.pick_frames, "it opens at picking frames");
    assert!(page.clips.clips[0].own_frames(Facing::Right).is_empty());
    editor.open_picker();
    let page = editor.clips_page.as_mut().unwrap();
    let picker = page.picker.as_mut().unwrap();
    let cut = picker.cut.as_mut().unwrap();
    (cut.columns, cut.rows) = (2, 1);
    let rects: Vec<_> = cut.pieces().iter().map(Piece::rect).collect();
    picker.pick_all(rects);
    editor.picker_asked(Asked::Add { replace: false });
    let page = editor.clips_page.as_ref().unwrap();
    assert!(page.picker.is_none() && page.unsaved && page.can_step(true));
    let frames = page.clips.clips[0].own_frames(Facing::Right);
    assert_eq!(frames, ["Knight1", "Knight2"]);
    // The sheet is cut and saved, and the next animations use it as it is.
    let sheet = page.clips.picture.clone();
    assert_eq!(editor.pieces_of(&sheet).len(), 2);
    assert!(editor.save_clips());
    editor.make_clips("knight.png");
    let page = editor.clips_page.as_ref().unwrap();
    assert_eq!(page.clips.picture, sheet);
    editor.open_picker();
    let picker = editor.clips_page.as_ref().unwrap().picker.as_ref();
    assert!(picker.unwrap().cut.is_none());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_sheet_cut_on_its_own_page_meanwhile_is_left_as_it_is() {
    let folder = std::env::temp_dir().join(format!("cas-cut-twice-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    image::RgbaImage::from_pixel(32, 16, image::Rgba([9, 9, 9, 255]))
        .save(folder.join("knight.png"))
        .unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
    editor.make_clips("knight.png");
    editor.open_picker();
    let page = editor.clips_page.as_mut().unwrap();
    let id = page.clips.picture.clone();
    let mut cut = page.picker.as_mut().unwrap().cut.take().unwrap();
    (cut.columns, cut.rows) = (4, 1);
    let own = cut.pieces().to_vec();
    editor.cut_sheet(&id, cut.grid(), "Sir", &own).unwrap();
    let page = editor.clips_page.as_mut().unwrap();
    (cut.columns, cut.rows) = (2, 1);
    let rects: Vec<_> = cut.pieces().iter().map(Piece::rect).collect();
    let picker = page.picker.as_mut().unwrap();
    picker.cut = Some(cut);
    picker.pick_all(rects);
    editor.picker_asked(Asked::Add { replace: false });
    assert_eq!(editor.pieces_of(&id), own.as_slice());
    let page = editor.clips_page.as_mut().unwrap();
    let picker = page.picker.as_mut().expect("it stays open");
    picker.cut_elsewhere();
    assert!(picker.cut.is_none());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_mirrored_frame_s_hitbox_is_shown_and_dragged_mirrored() {
    let on = |flipped| crate::editor::clip_hitboxes::OnFrame {
        feet: pos2(100.0, 100.0),
        per_unit: 10.0,
        flipped,
    };
    let (size, offset) = ([1.0, 1.0], [2.0, 0.5]);
    assert_eq!(on(false).rect(size, offset).center().x, 120.0);
    assert_eq!(on(true).rect(size, offset).center().x, 80.0);
    assert_eq!(on(true).units(pos2(80.0, 100.0))[0], 2.0);
}

#[test]
fn picked_frames_follow_ctrl_and_shift_and_come_out_together() {
    assert_eq!(picked_frames(&[1], 3, false, false), [3]);
    assert_eq!(picked_frames(&[1], 3, true, false), [1, 3]);
    assert_eq!(picked_frames(&[1, 3], 3, true, false), [1]);
    assert_eq!(picked_frames(&[1], 4, false, true), [1, 2, 3, 4]);
    assert_eq!(picked_frames(&[], 2, false, true), [2]);
    let mut page = page();
    for name in ["a", "b", "c", "d", "e"] {
        add_frame(&mut page, name);
    }
    // k 1, a, b, c, d, e: a and c out together.
    page.paused_at = Some(5);
    page.frames_picked = vec![1, 3];
    take_frames_out(&mut page, &[1, 3]);
    assert_eq!(
        page.clips.clips[0].frames(Facing::Right),
        ["k 1", "b", "d", "e"]
    );
    assert!(page.frames_picked.is_empty());
    assert_eq!(page.paused_at, Some(3));
}

#[test]
fn a_new_clip_starts_with_no_frames() {
    let mut page = page();
    add_frame(&mut page, "a");
    let mut window = Window::new();
    let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 300.0));
    window.frame(vec![], |ui| clip_list(ui, rect, &mut page));
    let add = window.find("Add an animation");
    click(&mut window, add.center(), &mut |ui: &mut egui::Ui| {
        clip_list(ui, rect, &mut page)
    });
    assert_eq!(page.clips.clips.len(), 2);
    assert!(page.clips.clips[1].frames(Facing::Right).is_empty());
}

#[test]
fn a_frame_s_hold_goes_with_it_when_moved_or_others_are_taken_out() {
    let mut page = page();
    for name in ["a", "b", "c"] {
        add_frame(&mut page, name);
    }
    // k 1, a, b, c: b held for 3.
    page.clips.clips[0].set_hold(2, 3);
    move_frame(&mut page, 2, 0);
    assert_eq!(
        page.clips.clips[0].frames(Facing::Right),
        ["b", "k 1", "a", "c"]
    );
    assert_eq!(page.clips.clips[0].hold(0), 3);
    assert_eq!(page.clips.clips[0].hold(1), 1);
    take_frames_out(&mut page, &[1]);
    assert_eq!(page.clips.clips[0].frames(Facing::Right), ["b", "a", "c"]);
    assert_eq!(page.clips.clips[0].holds, [3]);
    take_frames_out(&mut page, &[0]);
    assert!(page.clips.clips[0].holds.is_empty());
}
