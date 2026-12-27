use super::*;
use models::Material;

/// A box with a box shaped hole through it from back to front, as a model that's
/// closed.
fn frame() -> Model {
    let mut triangles = Triangles::default();
    let ring = |r: f32, z: f32| [[-r, -r, z], [r, -r, z], [r, r, z], [-r, r, z]];
    let (o0, o1, i0, i1) = (
        ring(1.0, 0.0),
        ring(1.0, 1.0),
        ring(0.5, 0.0),
        ring(0.5, 1.0),
    );
    for n in 0..4 {
        let m = (n + 1) % 4;
        triangles.side(&[o0[n], o0[m], o1[m], o1[n]]);
        triangles.side(&[i0[m], i0[n], i1[n], i1[m]]);
        triangles.side(&[o0[m], o0[n], i0[n], i0[m]]);
        triangles.side(&[o1[n], o1[m], i1[m], i1[n]]);
    }
    let corners = triangles.corners.iter().map(|(at, out)| Corner {
        at: *at,
        out: *out,
        on: [at[0], at[1]],
        colour: [255; 4],
    });
    Model {
        parts: vec![Part {
            material: 0,
            corners: corners.collect(),
            triangles: triangles.each.clone(),
            ..Part::default()
        }],
        materials: vec![Material::default()],
        ..Model::default()
    }
}

/// How much room the closed skin of `parts` takes.
fn room(parts: &[Part]) -> f32 {
    let of = |part: &Part| -> f32 {
        let each = part.triangles.iter();
        each.map(|t| {
            let [a, b, c] = t.map(|n| part.corners[n as usize].at);
            dot(a, cross(b, c)) / 6.0
        })
        .sum()
    };
    parts.iter().map(of).sum()
}

#[test]
fn a_model_cut_down_is_closed_where_it_broke_holes_and_all() {
    let model = frame();
    assert!(
        (room(&model.parts) - 3.0).abs() < 1e-4,
        "{}",
        room(&model.parts)
    );
    let way = |v: V3| {
        let long = length(v);
        v.map(|n| n / long)
    };
    let cuts: [&[(V3, f32)]; 4] = [
        &[([0.0, 0.0, 1.0], 0.4)],
        &[([1.0, 0.0, 0.0], 0.2)],
        &[(way([1.0, 0.3, 0.2]), 0.1), (way([-0.2, 1.0, 0.4]), 0.3)],
        &[
            (way([0.1, 0.1, 1.0]), 0.6),
            (way([1.0, 1.0, 0.0]), 0.9),
            (way([-1.0, 0.5, -0.3]), 0.4),
        ],
    ];
    for cuts in cuts {
        // What's left and what's cut off are all of it, one cut after another.
        let mut whole = 0.0;
        for n in 0..=cuts.len() {
            let mut own: Vec<(V3, f32)> = cuts[..n].to_vec();
            if let Some((out, far)) = cuts.get(n) {
                own.push((out.map(|v| -v), -far));
            }
            let cell = Cell3 {
                solids: Vec::new(),
                cuts: own.clone(),
            };
            let bit = Broken3::new(vec![cell], None);
            let (mut parts, inside) = bit.of_model(&model, [9; 4]);
            assert!(inside.is_some(), "{own:?}");
            parts.extend(inside);
            whole += room(&parts);
            for part in &parts {
                for t in &part.triangles {
                    let [a, b, c] = t.map(|n| part.corners[n as usize]);
                    let faces = cross(along(b.at, a.at, -1.0), along(c.at, a.at, -1.0));
                    assert!(dot(faces, a.out) > -1e-5);
                }
            }
        }
        assert!((whole - 3.0).abs() < 0.01, "{cuts:?}: {whole}");
    }
}

#[test]
fn a_bit_knows_its_sides_and_which_are_where_it_broke() {
    let corners = vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [1.0, 0.0, 1.0],
        [1.0, 1.0, 1.0],
        [0.0, 1.0, 1.0],
    ];
    let cell = Cell3 {
        solids: vec![corners],
        cuts: vec![([1.0, 0.0, 0.0], 1.0)],
    };
    let bit = Broken3::new(vec![cell], None);
    let inside = bit.is_inside().iter().filter(|is| **is).count();
    assert_eq!((bit.triangles().each.len(), inside), (12, 6));
    assert_eq!(bit.bounds(), Some([[0.0; 3], [1.0; 3]]));
    assert!(bit_problem(&bit).is_none());
}

/// How long a big model takes to cut down to 32 bits. Run with
/// `cargo test --release -p game --lib how_long_a_model -- --ignored --nocapture`.
#[test]
#[ignore = "a measure"]
fn how_long_a_model_takes_to_break() {
    let ball = crate::in3d::Is3::Ball.known();
    let mut corners = Vec::new();
    let mut triangles = Vec::new();
    // Fifty balls of a thousand triangles, in a row.
    for n in 0..50 {
        let first = corners.len() as u32;
        corners.extend(ball.corners.iter().map(|(at, out)| Corner {
            at: along(*at, [n as f32 * 0.9, 0.0, 0.0], 1.0),
            out: *out,
            on: [0.0; 2],
            colour: [255; 4],
        }));
        triangles.extend(ball.each.iter().map(|t| t.map(|v| v + first)));
    }
    let model = Model {
        parts: vec![Part {
            material: 0,
            corners,
            triangles,
            ..Part::default()
        }],
        materials: vec![Material::default()],
        ..Model::default()
    };
    let started = std::time::Instant::now();
    for n in 0..32 {
        let at = n as f32 * 45.0 / 32.0;
        let cuts = (0..12).map(|m| {
            let (s, c) = physics::maths::sine_and_cosine(f64::from(m) * 0.5);
            let out = [c as f32, 0.0, s as f32];
            (out, at * out[0] + 0.7)
        });
        let cell = Cell3 {
            solids: Vec::new(),
            cuts: cuts.collect(),
        };
        let bit = Broken3::new(vec![cell], None);
        std::hint::black_box(bit.of_model(&model, [0; 4]));
    }
    println!(
        "{} triangles, 32 bits: {:?}",
        model.triangles(),
        started.elapsed()
    );
}
