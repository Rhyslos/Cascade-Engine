use super::*;
use crate::ui::test_window::{Window, click};

fn page() -> OpenClips {
    let mut clips = Clips::new("0123456789abcdef");
    clips.clips.push(Clip::new("Walk", vec!["k 1".to_string()]));
    OpenClips::new(
        "art/k.cclips",
        AssetId::parse("fedcba9876543210").unwrap(),
        clips,
        String::new(),
    )
}

#[test]
fn a_frame_is_added_facing_the_way_shown() {
    let mut page = page();
    add_frame(&mut page, "k 2");
    assert_eq!(page.clips.clips[0].frames(Facing::Right), ["k 1", "k 2"]);
    page.clips.clips[0].set_ways(Ways::Four);
    page.facing = Facing::Left;
    add_frame(&mut page, "k 3");
    assert_eq!(
        page.clips.clips[0].frames(Facing::Left),
        ["k 1", "k 2", "k 3"]
    );
    assert_eq!(page.clips.clips[0].frames(Facing::Right), ["k 1", "k 2"]);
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
    assert_eq!(page().name(), "k.cclips");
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
fn make_clips_on_a_picture_not_cut_yet_makes_a_sprite_sheet_to_cut_and_no_clips() {
    let folder = std::env::temp_dir().join(format!("cas-make-clips-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    image::RgbaImage::new(32, 16)
        .save(folder.join("knight sheet.png"))
        .unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
    editor.make_clips("knight sheet.png");
    let made = std::fs::read_dir(&folder)
        .unwrap()
        .filter_map(Result::ok)
        .any(|e| {
            e.path()
                .extension()
                .is_some_and(|x| x == game::clips::EXTENSION)
        });
    assert!(!made, "no clips file of no frames");
    let said = editor.message.clone().unwrap_or_default();
    assert!(said.contains("cut it here"), "{said}");
    let sheet = std::fs::read_dir(&folder)
        .unwrap()
        .filter_map(Result::ok)
        .any(|e| {
            e.path()
                .extension()
                .is_some_and(|x| x == crate::sheet::EXTENSION)
        });
    assert!(sheet, "a sheet to cut");
    assert!(editor.sheet_in_front());
    let _ = std::fs::remove_dir_all(&folder);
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

#[test]
fn a_cut_sheet_becomes_animations() {
    let folder = std::env::temp_dir().join(format!("cas-sheet-clips-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    image::RgbaImage::new(32, 16)
        .save(folder.join("knight.png"))
        .unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
    editor.make_clips("knight.png");
    let path = editor.sheet_page.as_ref().unwrap().file().to_string();
    let text = std::fs::read_to_string(folder.join(&path)).unwrap();
    let mut sheet = crate::sheet::read(&text).unwrap();
    sheet.pieces.push(crate::library::Piece {
        name: "Knight1".into(),
        x: 8,
        y: 8,
        w: 8,
        h: 8,
    });
    std::fs::write(folder.join(&path), crate::sheet::write(&sheet)).unwrap();
    editor.library.as_mut().unwrap().rescan();
    editor.make_clips(&path);
    let page = editor.clips_page.as_ref().unwrap();
    assert_eq!(page.clips.clips[0].directions[0].frames, ["Knight1"]);
    let _ = std::fs::remove_dir_all(&folder);
}
