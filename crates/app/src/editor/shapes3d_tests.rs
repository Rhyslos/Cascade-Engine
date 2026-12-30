use super::*;
use game::world::Transform;

fn numbers() -> impl FnMut(u32) -> u32 {
    let mut at = 7u32;
    move |most| {
        at = at.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (at >> 8) % most
    }
}

/// All of them as `on_card` has them drawn, but for which triangles each has.
fn drawn(
    on_card: &mut ShapesOnCard,
    (gpu, solids): (&egui_wgpu::RenderState, &mut Solids),
    world: &World,
    how: &How<'_>,
) -> Vec<String> {
    let mut all = Vec::new();
    on_card.follow((gpu, solids), world, how, &mut all);
    let any = on_card.known(Is3::Box).unwrap();
    let shown = |mut solid: Solid| {
        solid.mesh = any;
        format!("{solid:?}")
            .split_once("wears")
            .unwrap()
            .1
            .to_string()
    };
    all.into_iter().map(shown).collect()
}

#[test]
fn shapes_kept_are_drawn_as_they_would_be_worked_out_anew() {
    let Some(gpu) = crate::scale_tests::hidden_gpu() else {
        return;
    };
    let mut solids = Solids::new(&gpu.device, &gpu.queue, true);
    let mut kept = ShapesOnCard::new(&gpu, &mut solids);
    let looks = MaterialLooks::default();
    let mut chance = numbers();
    let mut world = World::default();
    let mut all: Vec<EntityId> = Vec::new();
    let mut between = Between::default();
    let mut picked = Selection::default();
    for round in 0..300 {
        // The first is always there and seen.
        for _ in 0..if round == 0 { 30 } else { chance(4) } {
            let id = world.spawn("Thing", Transform::default());
            let shape = Shape3 {
                is: Is3::ALL[chance(7) as usize],
                rounded: 0.1 * chance(2) as f32,
                ..Shape3::default()
            };
            world.get_mut(id).unwrap().in3d = Some(Box::new(In3d {
                shape: Some(shape),
                ..In3d::at([chance(9) as f32, 0.0, chance(9) as f32])
            }));
            if chance(3) == 0 && !all.is_empty() {
                let up = all[chance(all.len() as u32) as usize];
                world.set_parent(id, Some(up)).unwrap();
            }
            all.push(id);
        }
        between.note(&world, &[], [0.0; 2]);
        for _ in 0..chance(5) {
            let id = all[1 + chance(all.len() as u32 - 1) as usize];
            match chance(8) {
                0 => world.despawn(id),
                1 => world = world.clone(),
                2 => picked.only(id),
                n => {
                    let up = all[chance(all.len() as u32) as usize];
                    let Some(entity) = world.get_mut(id) else {
                        continue;
                    };
                    let hidden = entity.hidden;
                    let is = entity.in3d.as_mut().unwrap();
                    match n {
                        3 => is.position[1] += 0.5,
                        4 => is.turn[1] += 20.0,
                        5 => is.shape.as_mut().unwrap().size[0] += 0.1,
                        6 => entity.hidden = !hidden,
                        _ => {
                            let _ = world.set_parent(id, Some(up));
                        }
                    }
                }
            }
        }
        all.retain(|id| world.get(*id).is_some());
        between.draw_at(f64::from(chance(3)) * 0.5, [0.0; 2]);
        let how = How {
            looks: &looks,
            looks_changed: u64::from(chance(50) == 0),
            plain: chance(50) == 0,
            picked: &picked,
            between: (chance(3) > 0).then_some(&between),
        };
        let mut anew = ShapesOnCard::new(&gpu, &mut solids);
        let had = drawn(&mut kept, (&gpu, &mut solids), &world, &how);
        let anew_drawn = drawn(&mut anew, (&gpu, &mut solids), &world, &how);
        assert_eq!(had, anew_drawn, "{round}");
        let shares = |on_card: &ShapesOnCard| {
            let all = on_card.own.iter();
            all.map(|(own, (mesh, count))| (own.clone(), mesh.is_some(), *count))
                .collect::<Vec<_>>()
        };
        assert_eq!(shares(&kept), shares(&anew), "{round}");
        assert_eq!(kept.count, anew.count, "{round}");
    }
}
