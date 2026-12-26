use super::*;
use crate::editor::collider_card::fitted_box;
use crate::editor::component_menu::{CodeAsk, Lacking, code_menu};
use crate::editor::look_card::{chosen_piece, picture_key, picture_names, piece_names};
use crate::ui::test_window::{Window, click, key, press, release};
use eframe::egui::{Event, vec2};
use game::history::History;
use game::world::Transform;

/// The pictures to choose from: the slime alone.
fn pictures() -> Vec<(String, String)> {
    vec![(
        game::world::NO_PICTURE.to_string(),
        "No picture".to_string(),
    )]
}

/// A level of one slime, its history, and nothing pending.
fn level() -> (World, History, Pending, EntityId) {
    let mut world = World::default();
    let id = world.spawn("Slime", Transform::at([1.0, 2.0]));
    if let Some(e) = world.get_mut(id) {
        e.look = Some(Look::new(game::world::NO_PICTURE));
    }
    let history = History::new(&world);
    (world, history, Pending::default(), id)
}

/// The cards as the editor shows them: a step handed back is kept in the
/// history.
fn cards(
    ui: &mut egui::Ui,
    world: &mut World,
    history: &mut History,
    pending: &mut Pending,
    id: EntityId,
    choices: &Choices<'_>,
) -> Option<String> {
    let step = entity_cards(ui, world, pending, &[id], choices, &mut Adding::default())?;
    history.commit(world, &step);
    Some(step)
}

#[test]
fn a_drag_across_a_number_is_one_undo_step_kept_when_let_go() {
    let (mut world, mut history, mut pending, id) = level();
    let mut window = Window::new();
    let mut kept = Vec::new();
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        if let Some(step) = cards(
            ui,
            &mut world,
            &mut history,
            &mut pending,
            id,
            &Choices {
                pictures: &pictures(),
                thumbs: &[],
                pieces: &[],
                clips_files: &[],
                clips: None,
                palettes: None,
            },
        ) {
            kept.push(step);
        }
    };
    window.frame(vec![], &mut draw);
    let across = window.find("Across").center();
    window.frame(press(across), &mut draw);
    for n in 1..=10 {
        window.frame(
            vec![Event::PointerMoved(across + vec2(n as f32 * 4.0, 0.0))],
            &mut draw,
        );
    }
    window.frame(release(across + vec2(40.0, 0.0)), &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(kept, vec!["Change Slime's position".to_string()]);
    let x = world.local(id).unwrap().position[0];
    assert!(x > 1.0, "moved right: {x}");
    assert_eq!(
        history.undo(&mut world).as_deref(),
        Some("Change Slime's position")
    );
    assert_eq!(world.local(id).unwrap().position, [1.0, 2.0]);
}

#[test]
fn a_typed_rotation_is_in_degrees_and_a_checkbox_is_a_step_at_once() {
    let (mut world, mut history, mut pending, id) = level();
    let mut window = Window::new();
    let mut kept = Vec::new();
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        if let Some(step) = cards(
            ui,
            &mut world,
            &mut history,
            &mut pending,
            id,
            &Choices {
                pictures: &pictures(),
                thumbs: &[],
                pieces: &[],
                clips_files: &[],
                clips: None,
                palettes: None,
            },
        ) {
            kept.push(step);
        }
    };
    window.frame(vec![], &mut draw);
    let rotation = window.find("Rotation").center();
    click(&mut window, rotation, &mut draw);
    window.frame(vec![Event::Text("90".into())], &mut draw);
    window.frame(key(egui::Key::Enter), &mut draw);
    window.frame(vec![], &mut draw);
    let mirrored = window.find("Mirrored").center();
    click(&mut window, mirrored, &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(
        kept,
        vec![
            "Change Slime's rotation".to_string(),
            "Change Slime's mirroring".to_string()
        ]
    );
    let local = world.local(id).unwrap();
    assert!((local.rotation - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
    assert!(local.flip_x);
}

#[test]
fn removing_a_look_and_adding_one_back_are_steps() {
    let (mut world, mut history, mut pending, id) = level();
    let mut window = Window::new();
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        cards(
            ui,
            &mut world,
            &mut history,
            &mut pending,
            id,
            &Choices {
                pictures: &pictures(),
                thumbs: &[],
                pieces: &[],
                clips_files: &[],
                clips: None,
                palettes: None,
            },
        );
    };
    window.frame(vec![], &mut draw);
    // Remove is in the Look card's ⋯ menu.
    let menu = window.find("Look's menu").center();
    click(&mut window, menu, &mut draw);
    window.frame(vec![], &mut draw);
    let remove = window.find("Remove the look").center();
    click(&mut window, remove, &mut draw);
    window.frame(vec![], &mut draw);
    // Adding one back is in + Component's menu.
    window.frame(vec![], &mut draw);
    let component = window.find("+ Component").center();
    click(&mut window, component, &mut draw);
    window.frame(vec![], &mut draw);
    let look = window.find("Look").center();
    click(&mut window, look, &mut draw);
    window.frame(vec![], &mut draw);
    window.frame(vec![], &mut draw);
    assert!(world.get(id).unwrap().look.is_some());
    assert_eq!(history.next_undo(), Some("Give Slime a look"));
    history.undo(&mut world);
    assert!(world.get(id).unwrap().look.is_none());
    assert_eq!(history.next_undo(), Some("Remove Slime's look"));
}

#[test]
fn the_component_menu_lists_the_same_rows_in_the_same_order_greying_what_it_has() {
    let rows = |with_collider: bool| {
        let (mut world, _history, mut pending, id) = level();
        if with_collider {
            world.get_mut(id).unwrap().collider =
                Some(game::colliders::Collider::solid(game::colliders::NEW_BOX));
        }
        let mut window = Window::new();
        let asked = std::cell::Cell::new(false);
        let mut draw = |ui: &mut egui::Ui| {
            pending.start_frame();
            let mut adding = Adding::default();
            entity_cards(
                ui,
                &mut world,
                &mut pending,
                &[id],
                &Choices {
                    pictures: &pictures(),
                    thumbs: &[],
                    pieces: &[],
                    clips_files: &[],
                    clips: None,
                    palettes: None,
                },
                &mut adding,
            );
            asked.set(asked.get() || adding.collider);
        };
        window.frame(vec![], &mut draw);
        let at = window.find("+ Component").center();
        click(&mut window, at, &mut draw);
        window.frame(vec![], &mut draw);
        let found: Vec<f32> = ["Collider", "Zone", "Character", "Camera"]
            .iter()
            .map(|r| window.find(&format!("+ Component › {r}")).top())
            .collect();
        // A greyed row does nothing when clicked.
        let at = window.find("+ Component › Collider").center();
        click(&mut window, at, &mut draw);
        window.frame(vec![], &mut draw);
        (found, asked.get())
    };
    let (without, added) = rows(false);
    let (with, again) = rows(true);
    assert!(without.iter().all(|y| y.is_finite()), "{without:?}");
    assert_eq!(without, with);
    assert!(added);
    assert!(!again);
}

#[test]
fn nothing_is_kept_for_an_entity_that_isn_t_there() {
    let (mut world, mut history, mut pending, id) = level();
    world.despawn(id);
    let mut window = Window::new();
    window.frame(vec![], |ui| {
        assert!(
            cards(
                ui,
                &mut world,
                &mut history,
                &mut pending,
                id,
                &Choices {
                    pictures: &pictures(),
                    thumbs: &[],
                    pieces: &[],
                    clips_files: &[],
                    clips: None,
                    palettes: None,
                }
            )
            .is_none()
        );
    });
}

#[test]
fn a_missing_picture_is_named_and_can_t_be_chosen_again() {
    let pictures = vec![
        ("slime".to_string(), "slime".to_string()),
        ("0123456789abcdef".to_string(), "hero".to_string()),
    ];
    let (names, known) = picture_names(&pictures, "0123456789abcdef");
    assert_eq!((names, known), (vec!["slime", "hero"], Some(1)));
    assert_eq!(picture_key(&pictures, Some(1), 0).as_deref(), Some("slime"));
    let (names, known) = picture_names(&pictures, "ffffffffffffffff");
    assert_eq!(names, vec!["A missing picture", "slime", "hero"]);
    assert_eq!(known, None);
    assert_eq!(picture_key(&pictures, None, 0), None);
    assert_eq!(
        picture_key(&pictures, None, 2).as_deref(),
        Some("0123456789abcdef")
    );
    assert_eq!(picture_key(&pictures, None, 9), None);
}

#[test]
fn a_look_s_piece_is_whole_a_piece_or_missing() {
    let pieces = vec!["knight 1".to_string(), "knight 2".to_string()];
    assert_eq!(
        piece_names(&pieces, None),
        (vec!["Whole picture", "knight 1", "knight 2"], 0)
    );
    assert_eq!(piece_names(&pieces, Some("knight 2")).1, 2);
    assert_eq!(
        chosen_piece(&pieces, None, 2),
        Some(Some("knight 2".to_string()))
    );
    assert_eq!(chosen_piece(&pieces, Some("knight 2"), 0), Some(None));
    let (names, now) = piece_names(&pieces, Some("knight 9"));
    assert_eq!((names[0], now), ("A missing piece", 0));
    assert_eq!(chosen_piece(&pieces, Some("knight 9"), 0), None);
    assert_eq!(chosen_piece(&pieces, Some("knight 9"), 1), Some(None));
    assert_eq!(
        chosen_piece(&pieces, Some("knight 9"), 2),
        Some(Some("knight 1".to_string()))
    );
    assert_eq!(chosen_piece(&pieces, None, 7), None);
}

/// Three slimes in a row, picked together, with their history.
fn crowd() -> (World, History, Vec<EntityId>) {
    let mut world = World::default();
    let ids: Vec<EntityId> = (0..3)
        .map(|n| {
            let id = world.spawn(&format!("Slime {}", n + 1), Transform::at([n as f32, 5.0]));
            if let Some(e) = world.get_mut(id) {
                e.look = Some(Look::new(game::world::NO_PICTURE));
            }
            id
        })
        .collect();
    let history = History::new(&world);
    (world, history, ids)
}

#[test]
fn with_several_picked_a_typed_number_and_a_tick_go_to_them_all_as_one_step() {
    let (mut world, mut history, ids) = crowd();
    let mut pending = Pending::default();
    let mut window = Window::new();
    let mut kept = Vec::new();
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        let choices = Choices {
            pictures: &pictures(),
            thumbs: &[],
            pieces: &[],
            clips_files: &[],
            clips: None,
            palettes: None,
        };
        if let Some(step) = entity_cards(
            ui,
            &mut world,
            &mut pending,
            &ids,
            &choices,
            &mut Adding::default(),
        ) {
            history.commit(&world, &step);
            kept.push(step);
        }
    };
    window.frame(vec![], &mut draw);
    // Their places across differ (a dash); up is the same for all.
    let across = window.find("Across").center();
    click(&mut window, across, &mut draw);
    window.frame(vec![Event::Text("7".into())], &mut draw);
    window.frame(key(egui::Key::Enter), &mut draw);
    window.frame(vec![], &mut draw);
    let mirrored = window.find("Mirrored").center();
    click(&mut window, mirrored, &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(
        kept,
        vec![
            "Change 3 entities' position".to_string(),
            "Change 3 entities' mirroring".to_string()
        ]
    );
    for id in &ids {
        let local = world.local(*id).unwrap();
        assert_eq!(local.position, [7.0, 5.0]);
        assert!(local.flip_x);
    }
    history.undo(&mut world);
    history.undo(&mut world);
    for (n, id) in ids.iter().enumerate() {
        assert_eq!(world.local(*id).unwrap().position, [n as f32, 5.0]);
    }
}

#[test]
fn with_several_picked_a_drag_moves_each_by_the_same_amount() {
    let (mut world, mut history, ids) = crowd();
    let mut pending = Pending::default();
    let mut window = Window::new();
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        let choices = Choices {
            pictures: &pictures(),
            thumbs: &[],
            pieces: &[],
            clips_files: &[],
            clips: None,
            palettes: None,
        };
        if let Some(step) = entity_cards(
            ui,
            &mut world,
            &mut pending,
            &ids,
            &choices,
            &mut Adding::default(),
        ) {
            history.commit(&world, &step);
        }
    };
    window.frame(vec![], &mut draw);
    let up = window.find("Up").center();
    window.frame(press(up), &mut draw);
    for n in 1..=10 {
        window.frame(
            vec![Event::PointerMoved(up + vec2(n as f32 * 4.0, 0.0))],
            &mut draw,
        );
    }
    window.frame(release(up + vec2(40.0, 0.0)), &mut draw);
    window.frame(vec![], &mut draw);
    let ups: Vec<f32> = ids
        .iter()
        .map(|id| world.local(*id).unwrap().position[1])
        .collect();
    assert!(ups[0] > 5.0, "moved up: {ups:?}");
    assert!(ups.iter().all(|u| *u == ups[0]), "all by the same: {ups:?}");
    for (n, id) in ids.iter().enumerate() {
        assert_eq!(
            world.local(*id).unwrap().position[0],
            n as f32,
            "across untouched"
        );
    }
    assert_eq!(history.next_undo(), Some("Change 3 entities' position"));
}

#[test]
fn a_transform_carried_to_others_sets_what_was_typed_and_moves_what_was_dragged() {
    let before = Transform {
        scale: 2.0,
        ..Transform::at([1.0, 1.0])
    };
    let own = Transform {
        scale: 3.0,
        rotation: 0.5,
        ..Transform::at([4.0, -2.0])
    };
    let typed = Transform {
        position: [9.0, 1.0],
        ..before
    };
    let set = carried(&own, &before, &typed, false);
    assert_eq!(set.position, [9.0, -2.0], "only the field changed is set");
    assert_eq!((set.rotation, set.scale), (0.5, 3.0));
    let dragged = Transform {
        position: [1.5, 1.0],
        scale: 4.0,
        ..before
    };
    let moved = carried(&own, &before, &dragged, true);
    assert_eq!(moved.position, [4.5, -2.0]);
    assert_eq!(moved.scale, 6.0, "grown by the same share");
    let huge = Transform {
        scale: 100.0,
        ..before
    };
    assert_eq!(
        carried(&own, &before, &huge, true).scale,
        100.0,
        "kept within its range"
    );
}

#[test]
fn with_several_picked_their_looks_are_removed_together_and_only_theirs() {
    let (mut world, mut history, ids) = crowd();
    world.get_mut(ids[2]).unwrap().look = Some(Look::new("0123456789abcdef"));
    let mut pending = Pending::default();
    let mut window = Window::new();
    let pieces = vec!["slime 1".to_string()];
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        let choices = Choices {
            pictures: &pictures(),
            thumbs: &[],
            pieces: &pieces,
            clips_files: &[],
            clips: None,
            palettes: None,
        };
        if let Some(step) = entity_cards(
            ui,
            &mut world,
            &mut pending,
            &ids[..2],
            &choices,
            &mut Adding::default(),
        ) {
            history.commit(&world, &step);
        }
    };
    window.frame(vec![], &mut draw);
    let menu = window.find("Look's menu").center();
    click(&mut window, menu, &mut draw);
    window.frame(vec![], &mut draw);
    let remove = window.find("Remove their looks").center();
    click(&mut window, remove, &mut draw);
    window.frame(vec![], &mut draw);
    assert!(world.get(ids[0]).unwrap().look.is_none());
    assert!(world.get(ids[1]).unwrap().look.is_none());
    assert!(world.get(ids[2]).unwrap().look.is_some(), "not picked");
    assert_eq!(history.next_undo(), Some("Remove 2 entities' looks"));
}

#[test]
fn a_collider_s_card_picks_the_tags_it_never_meets() {
    let (mut world, mut history, mut pending, id) = level();
    world.get_mut(id).unwrap().collider =
        Some(game::colliders::Collider::solid(game::colliders::NEW_BOX));
    history.commit(&world, "Give Slime a collider");
    let mut window = Window::new();
    let tags = ["Ghost".to_string(), "Player".to_string()];
    let names = Named {
        tags: &tags,
        ..Named::default()
    };
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        if let Some(step) = collider_card(ui, &mut world, &mut pending, id, false, None, names) {
            history.commit(&world, &step);
        }
    };
    window.frame(vec![], &mut draw);
    let add = window.find("+ Never meets").center();
    click(&mut window, add, &mut draw);
    window.frame(vec![], &mut draw);
    let ghost = window.find("Ghost").center();
    click(&mut window, ghost, &mut draw);
    window.frame(vec![], &mut draw);
    let collider = world.get(id).unwrap().collider.clone().unwrap();
    assert_eq!(collider.never, ["Ghost"]);
    assert_eq!(
        history.next_undo(),
        Some("Change Slime's collider's Never meets")
    );
}

#[test]
fn a_trace_is_added_changed_and_removed_in_its_card() {
    let (mut world, mut history, mut pending, id) = level();
    let mut window = Window::new();
    let mut adding = true;
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        let add = std::mem::take(&mut adding);
        if let Some(step) = trace_card(ui, &mut world, &mut pending, id, &[], add) {
            history.commit(&world, &step);
        }
    };
    window.frame(vec![], &mut draw);
    window.frame(vec![], &mut draw);
    let zones = window.find("Meets zones too").center();
    click(&mut window, zones, &mut draw);
    window.frame(vec![], &mut draw);
    let trace = world.get(id).unwrap().trace.clone().unwrap();
    assert!(trace.zones && !trace.off);
    assert_eq!(history.next_undo(), Some("Change Slime's Trace"));
}

#[test]
fn a_line_collider_gets_and_loses_points_in_its_card() {
    let (mut world, mut history, mut pending, id) = level();
    world.get_mut(id).unwrap().collider =
        Some(game::colliders::Collider::solid(game::colliders::new_line()));
    history.commit(&world, "Give Slime a collider");
    let mut window = Window::new();
    let mut kept = Vec::new();
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        if let Some(step) = collider_card(
            ui,
            &mut world,
            &mut pending,
            id,
            false,
            None,
            Named::default(),
        ) {
            history.commit(&world, &step);
            kept.push(step);
        }
    };
    window.frame(vec![], &mut draw);
    // A line has no One-way: it's always stood on from above.
    assert_eq!(window.find("One-way"), egui::Rect::NOTHING);
    let add = window.find("Add a point").center();
    click(&mut window, add, &mut draw);
    window.frame(vec![], &mut draw);
    assert_ne!(window.find("Point 3 across"), egui::Rect::NOTHING);
    let remove = window.find("Remove the last").center();
    click(&mut window, remove, &mut draw);
    window.frame(vec![], &mut draw);
    // Not below two: Remove the last does nothing now.
    let remove = window.find("Remove the last").center();
    click(&mut window, remove, &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(
        kept,
        vec![
            "Change Slime's collider's points".to_string(),
            "Change Slime's collider's points".to_string()
        ]
    );
    let game::colliders::Shape::Line { points } =
        world.get(id).unwrap().collider.clone().unwrap().shape
    else {
        panic!("still a line");
    };
    assert_eq!(points, vec![[-1.0, 0.0], [1.0, 0.0]]);
}

#[test]
fn a_collider_is_changed_in_its_card_one_step_at_a_time() {
    let (mut world, mut history, mut pending, id) = level();
    world.get_mut(id).unwrap().collider =
        Some(game::colliders::Collider::solid(game::colliders::NEW_BOX));
    history.commit(&world, "Give Slime a collider");
    let mut window = Window::new();
    let mut kept = Vec::new();
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        if let Some(step) = collider_card(
            ui,
            &mut world,
            &mut pending,
            id,
            false,
            None,
            Named::default(),
        ) {
            history.commit(&world, &step);
            kept.push(step);
        }
    };
    window.frame(vec![], &mut draw);
    let width = window.find("Width").center();
    window.frame(press(width), &mut draw);
    for n in 1..=10 {
        window.frame(
            vec![Event::PointerMoved(width + vec2(n as f32 * 4.0, 0.0))],
            &mut draw,
        );
    }
    window.frame(release(width + vec2(40.0, 0.0)), &mut draw);
    let one_way = window.find("One-way").center();
    click(&mut window, one_way, &mut draw);
    window.frame(vec![], &mut draw);
    let carries = window.find("Carries what stands on it").center();
    click(&mut window, carries, &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(
        kept,
        vec![
            "Change Slime's collider's size".to_string(),
            "Change Slime's collider".to_string(),
            "Change Slime's collider".to_string()
        ]
    );
    let collider = world.get(id).unwrap().collider.clone().unwrap();
    assert!(collider.one_way && collider.carries);
    let game::colliders::Shape::Box { size, .. } = collider.shape else {
        panic!("still a box");
    };
    assert!(size[0] > 1.0, "wider: {size:?}");
    history.undo(&mut world);
    history.undo(&mut world);
    history.undo(&mut world);
    assert_eq!(
        world.get(id).unwrap().collider,
        Some(game::colliders::Collider::solid(game::colliders::NEW_BOX))
    );
}

#[test]
fn ticking_a_camera_active_unticks_the_others_in_one_step() {
    let (mut world, mut history, mut pending, id) = level();
    let other = world.spawn("Other camera", game::world::Transform::default());
    world.get_mut(other).unwrap().camera = Some(Box::new(game::cameras::Camera::default()));
    world.get_mut(id).unwrap().camera = Some(Box::new(game::cameras::Camera {
        active: false,
        ..game::cameras::Camera::default()
    }));
    history.commit(&world, "Cameras");
    let mut window = Window::new();
    let mut kept = Vec::new();
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        if let Some(step) = camera_card(ui, &mut world, &mut pending, id, false, None) {
            history.commit(&world, &step);
            kept.push(step);
        }
    };
    window.frame(vec![], &mut draw);
    let active = window.find("Active").center();
    click(&mut window, active, &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(kept, vec!["Make Slime the active camera".to_string()]);
    assert!(world.get(id).unwrap().camera.as_deref().unwrap().active);
    assert!(!world.get(other).unwrap().camera.as_deref().unwrap().active);
    assert_eq!(world.active_camera(), Some(id));
}

#[test]
fn a_zone_is_added_changed_and_removed_in_its_card() {
    let (mut world, mut history, mut pending, id) = level();
    let mut window = Window::new();
    let mut kept = Vec::new();
    let mut add = true;
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        if let Some(step) = zone_card(ui, &mut world, &mut pending, id, add, None, &[], None) {
            history.commit(&world, &step);
            kept.push(step);
        }
        add = false;
    };
    window.frame(vec![], &mut draw);
    window.frame(vec![], &mut draw);
    let width = window.find("Zone width").center();
    window.frame(press(width), &mut draw);
    for n in 1..=10 {
        window.frame(
            vec![Event::PointerMoved(width + vec2(n as f32 * 4.0, 0.0))],
            &mut draw,
        );
    }
    window.frame(release(width + vec2(40.0, 0.0)), &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(
        kept,
        vec![
            "Make Slime a zone".to_string(),
            "Change Slime's zone's size".to_string()
        ]
    );
    let zone = world.get(id).unwrap().zone.clone().unwrap();
    let game::zones::ZoneShape::Box { size, .. } = zone.shape else {
        panic!("a box");
    };
    assert!(size[0] > 2.0, "wider: {size:?}");
    assert_eq!(zone.layers, 1);
    history.undo(&mut world);
    assert_eq!(
        world.get(id).unwrap().zone,
        Some(game::zones::Zone::default())
    );
    history.undo(&mut world);
    assert_eq!(world.get(id).unwrap().zone, None);
}

#[test]
fn a_new_collider_and_zone_fit_the_picture_standing_on_its_feet() {
    let (mut world, _history, mut pending, id) = level();
    let mut window = Window::new();
    let mut add = true;
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        let fit = Some([3.0, 1.5]);
        collider_card(ui, &mut world, &mut pending, id, add, fit, Named::default());
        zone_card(ui, &mut world, &mut pending, id, add, fit, &[], None);
        add = false;
    };
    window.frame(vec![], &mut draw);
    let entity = world.get(id).unwrap();
    assert_eq!(
        entity.collider.as_ref().unwrap().shape,
        game::colliders::Shape::Box {
            size: [3.0, 1.5],
            offset: [0.0, 0.75]
        }
    );
    assert_eq!(
        entity.zone.as_ref().unwrap().shape,
        game::zones::ZoneShape::Box {
            size: [3.0, 1.5],
            offset: [0.0, 0.75]
        }
    );
    // With no picture to fit, the old sizes.
    assert_eq!(fitted_box(None, [1.0, 1.0]), ([1.0, 1.0], [0.0, 0.5]));
}

#[test]
fn a_collider_s_shape_is_chosen_on_a_switch_as_a_zone_s_is_its_tiles_greyed_without_a_map() {
    let (mut world, _history, mut pending, id) = level();
    world.get_mut(id).unwrap().collider =
        Some(game::colliders::Collider::solid(game::colliders::NEW_BOX));
    let mut window = Window::new();
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        collider_card(
            ui,
            &mut world,
            &mut pending,
            id,
            false,
            None,
            Named::default(),
        );
    };
    window.frame(vec![], &mut draw);
    let tiles = window.find("Collider shape: Tiles").center();
    click(&mut window, tiles, &mut draw);
    let line = window.find("Collider shape: Line").center();
    click(&mut window, line, &mut draw);
    window.frame(vec![], &mut draw);
    assert!(matches!(
        world.get(id).unwrap().collider.as_ref().unwrap().shape,
        game::colliders::Shape::Line { .. }
    ));
}

#[test]
fn a_zone_s_shape_is_chosen_on_its_card_a_circle_with_a_radius() {
    let (mut world, mut history, mut pending, id) = level();
    world.get_mut(id).unwrap().zone = Some(game::zones::Zone::default());
    history.commit(&world, "Make Slime a zone");
    let mut window = Window::new();
    let mut kept = Vec::new();
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        if let Some(step) = zone_card(ui, &mut world, &mut pending, id, false, None, &[], None) {
            history.commit(&world, &step);
            kept.push(step);
        }
    };
    window.frame(vec![], &mut draw);
    let circle = window.find("Zone shape: Circle").center();
    click(&mut window, circle, &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(kept, vec!["Change Slime's zone's shape".to_string()]);
    assert_eq!(
        world.get(id).unwrap().zone.as_ref().unwrap().shape,
        game::zones::NEW_CIRCLE
    );
    assert_ne!(window.find("Zone radius"), egui::Rect::NOTHING);
    history.undo(&mut world);
    assert_eq!(
        world.get(id).unwrap().zone,
        Some(game::zones::Zone::default())
    );
}

#[test]
fn a_drag_is_one_step_with_the_cards_after_it_drawn_too() {
    let (mut world, mut history, mut pending, id) = level();
    let mut window = Window::new();
    let mut kept = Vec::new();
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        let choices = Choices {
            pictures: &pictures(),
            thumbs: &[],
            pieces: &[],
            clips_files: &[],
            clips: None,
            palettes: None,
        };
        let first = entity_cards(
            ui,
            &mut world,
            &mut pending,
            &[id],
            &choices,
            &mut Adding::default(),
        );
        // A card further down, of something the entity hasn't got.
        let later = text_card(ui, &mut world, &mut pending, id, false);
        for step in [first, later].into_iter().flatten() {
            history.commit(&world, &step);
            kept.push(step);
        }
    };
    window.frame(vec![], &mut draw);
    let across = window.find("Across").center();
    window.frame(press(across), &mut draw);
    for n in 1..=10 {
        window.frame(
            vec![Event::PointerMoved(across + vec2(n as f32 * 4.0, 0.0))],
            &mut draw,
        );
    }
    window.frame(release(across + vec2(40.0, 0.0)), &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(kept, vec!["Change Slime's position".to_string()]);
}

#[test]
fn a_drag_on_a_card_further_down_is_one_step_too() {
    let (mut world, mut history, mut pending, id) = level();
    world.get_mut(id).unwrap().projectile =
        Some(Box::new(game::projectiles::Projectile::default()));
    let mut window = Window::high(1400.0);
    let mut kept = Vec::new();
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        let choices = Choices {
            pictures: &pictures(),
            thumbs: &[],
            pieces: &[],
            clips_files: &[],
            clips: None,
            palettes: None,
        };
        // The first cards, drawn before the one dragged, as the editor does.
        let first = entity_cards(
            ui,
            &mut world,
            &mut pending,
            &[id],
            &choices,
            &mut Adding::default(),
        );
        let later = projectile_card(ui, &mut world, &mut pending, id, false, &[]);
        for step in [first, later].into_iter().flatten() {
            history.commit(&world, &step);
            kept.push(step);
        }
    };
    window.frame(vec![], &mut draw);
    let speed = window.find("Projectile speed").center();
    window.frame(press(speed), &mut draw);
    for n in 1..=10 {
        window.frame(
            vec![Event::PointerMoved(speed + vec2(n as f32 * 4.0, 0.0))],
            &mut draw,
        );
    }
    window.frame(release(speed + vec2(40.0, 0.0)), &mut draw);
    window.frame(vec![], &mut draw);
    window.frame(vec![], &mut draw);
    let speed_now = world.get(id).unwrap().projectile.as_deref().unwrap().speed;
    assert_eq!(
        kept,
        vec!["Change Slime's projectile's speed".to_string()],
        "speed {speed_now} pending {:?}",
        pending.step
    );
}

#[test]
fn the_code_menu_puts_on_code_not_there_yet_and_offers_a_new_file() {
    use super::super::code_cards::CodeOffer;
    let offers = vec![
        CodeOffer {
            module: "Chase".to_string(),
            file: "code/Chase.cas".to_string(),
            on: false,
        },
        CodeOffer {
            module: "Patrol".to_string(),
            file: "code/Patrol.cas".to_string(),
            on: true,
        },
    ];
    let ask_after = |name: &str| {
        let mut window = Window::new();
        let mut asked = None;
        let mut draw = |ui: &mut egui::Ui| match code_menu(ui, &offers, None) {
            CodeAsk::Nothing => {}
            CodeAsk::Put(module) => asked = Some(module),
            CodeAsk::New | CodeAsk::NewFlow => asked = Some("new".to_string()),
            CodeAsk::BuiltIn => asked = Some("built in".to_string()),
        };
        window.frame(vec![], &mut draw);
        let spot = window.find(name);
        assert!(spot.width() > 0.0, "{name} is in the menu");
        click(&mut window, spot.center(), &mut draw);
        asked
    };
    assert_eq!(ask_after("Chase"), Some("Chase".to_string()));
    assert_eq!(ask_after("Patrol"), None, "code already on it is greyed");
    assert_eq!(ask_after("New code file…"), Some("new".to_string()));
}

#[test]
fn a_saved_entity_s_tab_with_nothing_picked_shows_its_own_card_not_the_level_s() {
    let mut editor = Editor::headless();
    editor.world = World::default();
    let slime = editor.world.spawn("Slime", Transform::default());
    editor.entity_file = true;
    editor.selection.clear();
    let mut window = Window::high(800.0);
    let slot = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(320.0, 780.0));
    let mut draw = |ui: &mut egui::Ui| editor.properties(ui, slot);
    window.frame(vec![], &mut draw);
    window.frame(vec![], &mut draw);
    let pick = window.find("Pick Slime");
    assert!(
        pick.is_positive(),
        "the Entity file card offers its top entity"
    );
    click(&mut window, pick.center(), &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(editor.selection.ids(), [slime]);
}

#[test]
fn a_hex_typed_in_the_tint_s_picker_is_kept_with_enter() {
    let (mut world, mut history, mut pending, id) = level();
    let mut window = Window::high(700.0);
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        cards(
            ui,
            &mut world,
            &mut history,
            &mut pending,
            id,
            &Choices {
                pictures: &pictures(),
                thumbs: &[],
                pieces: &[],
                clips_files: &[],
                clips: None,
                palettes: None,
            },
        );
    };
    window.frame(vec![], &mut draw);
    let tint = window.find("Tint").center();
    click(&mut window, tint, &mut draw);
    window.frame(vec![], &mut draw);
    window.frame(vec![], &mut draw);
    let hex = window.find("Hex").center();
    click(&mut window, hex, &mut draw);
    window.frame(
        vec![Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        }],
        &mut draw,
    );
    window.frame(vec![Event::Text("#204060".into())], &mut draw);
    window.frame(key(egui::Key::Enter), &mut draw);
    for _ in 0..3 {
        window.frame(vec![], &mut draw);
    }
    // Clicking away closes the picker; the colour stays, as one step.
    click(&mut window, egui::pos2(590.0, 690.0), &mut draw);
    window.frame(vec![], &mut draw);
    let tint = world.get(id).unwrap().look.as_ref().unwrap().tint;
    assert_eq!(
        [tint[0], tint[1], tint[2]].map(|v| (v * 255.0).round() as u8),
        [0x20, 0x40, 0x60]
    );
    assert_eq!(history.next_undo(), Some("Change Slime's tint"));
}

#[test]
fn ticking_one_way_never_moves_the_rows_under_it() {
    let (mut world, _history, mut pending, id) = level();
    world.get_mut(id).unwrap().collider =
        Some(game::colliders::Collider::solid(game::colliders::NEW_BOX));
    let mut window = Window::high(700.0);
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        collider_card(
            ui,
            &mut world,
            &mut pending,
            id,
            false,
            None,
            Named::default(),
        );
    };
    window.frame(vec![], &mut draw);
    let layers = window.find("Layer 1").top();
    let one_way = window.find("One-way").center();
    click(&mut window, one_way, &mut draw);
    window.frame(vec![], &mut draw);
    assert!(world.get(id).unwrap().collider.as_ref().unwrap().one_way);
    assert_eq!(window.find("Layer 1").top(), layers);
}

#[test]
fn a_picture_clicked_in_the_library_shows_in_properties_and_places_from_there() {
    let folder = std::env::temp_dir().join(format!("cas-picture-card-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    image::RgbaImage::new(32, 16)
        .save(folder.join("crate.png"))
        .unwrap();
    let mut editor = Editor::headless();
    editor.world = World::default();
    editor.library = Some(crate::library::Library::open(&folder));
    editor.library_panel.shown = Some("crate.png".to_string());
    let mut window = Window::high(800.0);
    let slot = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(320.0, 780.0));
    let mut draw = |ui: &mut egui::Ui| editor.properties(ui, slot);
    window.frame(vec![], &mut draw);
    window.frame(vec![], &mut draw);
    let place = window.find("Place in the view");
    assert!(place.is_positive(), "the Picture card shows");
    click(&mut window, place.center(), &mut draw);
    window.frame(vec![], &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(editor.world.len(), 1, "placed");
    assert_eq!(editor.selection.ids().len(), 1, "and picked");
    assert_eq!(editor.library_panel.shown, None, "Properties shows it now");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_collider_of_tiles_takes_floor_tiles_from_those_painted() {
    let (mut world, _history, mut pending, id) = level();
    let mut map = game::tiles::TileMap::new("tiles", [16, 16]);
    map.set((0, 0), Some("Grass"));
    map.set((1, 0), Some("Stone"));
    let entity = world.get_mut(id).unwrap();
    entity.tiles = Some(Box::new(map));
    entity.collider = Some(game::colliders::Collider::solid(
        game::colliders::Shape::Tiles,
    ));
    let mut window = Window::high(700.0);
    let mut steps = Vec::new();
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        if let Some(step) = collider_card(
            ui,
            &mut world,
            &mut pending,
            id,
            false,
            None,
            Named::default(),
        ) {
            steps.push(step);
        }
    };
    window.frame(vec![], &mut draw);
    let add = window.find("+ Floor tile").center();
    click(&mut window, add, &mut draw);
    window.frame(vec![], &mut draw);
    let grass = window.find("Grass").center();
    click(&mut window, grass, &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(
        world
            .get(id)
            .unwrap()
            .collider
            .as_ref()
            .unwrap()
            .walked_over,
        ["Grass"]
    );
    assert_eq!(steps, ["Change Slime's floor tiles"]);
}

#[test]
fn several_picked_are_given_a_part_at_once_those_that_lack_it() {
    let mut editor = Editor::headless();
    editor.world = World::default();
    let a = editor.world.spawn("A", Transform::default());
    let b = editor.world.spawn("B", Transform::at([3.0, 0.0]));
    let c = editor.world.spawn("C", Transform::at([6.0, 0.0]));
    let already = game::colliders::Collider::solid(game::colliders::NEW_BOX);
    let mut kept = already.clone();
    kept.one_way = true;
    editor.world.get_mut(b).unwrap().collider = Some(kept.clone());
    editor.history = History::new(&editor.world);
    // + Component's Collider row is there to click for several.
    assert!(Lacking::of(&editor.world, &[a, b, c]).collider);
    assert!(!Lacking::of(&editor.world, &[b]).collider);
    let adding = Adding {
        collider: true,
        ..Adding::default()
    };
    let mut window = Window::new();
    window.frame(vec![], |ui| editor.add_to_many(ui, &[a, b, c], &adding));
    for id in [a, c] {
        assert!(editor.world.get(id).unwrap().collider.is_some());
    }
    // One that had one keeps its own.
    assert_eq!(editor.world.get(b).unwrap().collider, Some(kept));
    assert_eq!(
        editor.history.next_undo(),
        Some("Give 2 entities a collider")
    );
}

#[test]
fn shift_click_in_the_level_list_picks_the_rows_between() {
    let mut world = World::default();
    let rows: Vec<EntityId> = ["A", "B", "C", "D"]
        .iter()
        .map(|n| world.spawn(n, Transform::default()))
        .collect();
    let range = |from, to| super::super::level_panel::range_of(&rows, from, to);
    assert_eq!(range(Some(rows[1]), rows[3]), rows[1..=3].to_vec());
    assert_eq!(range(Some(rows[3]), rows[0]), rows[0..=3].to_vec());
    // Nothing clicked before: just the row.
    assert_eq!(range(None, rows[2]), vec![rows[2]]);
}

#[test]
fn a_body_is_given_with_a_collider_round_the_picture_that_turns_with_it() {
    use game::colliders::Shape;
    let (mut world, mut history, mut pending, id) = level();
    let mut window = Window::new();
    let mut add = true;
    let mut kept = Vec::new();
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        let fit = Some([3.0, 1.5]);
        let step =
            crate::editor::body_card::body_card(ui, &mut world, &mut pending, id, add, fit, false);
        if let Some(step) = step {
            history.commit(&world, &step);
            kept.push(step);
        }
        add = false;
    };
    window.frame(vec![], &mut draw);
    window.frame(vec![], &mut draw);
    let by_hand = window.find("Body moves: By hand").center();
    click(&mut window, by_hand, &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(kept, ["Give Slime a body", "Change Slime's body"]);
    let entity = world.get(id).unwrap();
    assert_eq!(
        entity.body.as_ref().unwrap().moves,
        game::body::Moves::ByHand
    );
    let collider = entity.collider.as_ref().unwrap();
    assert!(collider.turns, "it turns as the body does");
    let size = [3.0, 1.5];
    let offset = [0.0, 0.75];
    assert_eq!(collider.shape, Shape::Box { size, offset });
    history.undo(&mut world);
    history.undo(&mut world);
    let entity = world.get(id).unwrap();
    assert!(
        entity.body.is_none() && entity.collider.is_none(),
        "one step gave both"
    );
}

#[test]
fn a_collider_can_be_round_and_say_what_it_s_like_to_touch() {
    use game::colliders::Shape;
    let (mut world, _history, mut pending, id) = level();
    world.get_mut(id).unwrap().collider =
        Some(game::colliders::Collider::solid(game::colliders::NEW_BOX));
    let mut window = Window::high(1_400.0);
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        collider_card(
            ui,
            &mut world,
            &mut pending,
            id,
            false,
            None,
            Named::default(),
        );
    };
    window.frame(vec![], &mut draw);
    assert_ne!(window.find("Bounce"), egui::Rect::NOTHING);
    let circle = window.find("Collider shape: Circle").center();
    click(&mut window, circle, &mut draw);
    window.frame(vec![], &mut draw);
    let wins = window.find("Its own grip and bounce always count").center();
    click(&mut window, wins, &mut draw);
    window.frame(vec![], &mut draw);
    let collider = world.get(id).unwrap().collider.clone().unwrap();
    let round = Shape::Circle {
        radius: 0.5,
        offset: [0.0, 0.5],
    };
    assert_eq!(collider.shape, round);
    assert!(collider.surface.unwrap().wins);
}
