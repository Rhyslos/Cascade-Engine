use super::*;
use crate::model::{V3, cross, dot, less};
use std::collections::HashMap;

/// The longest something quick may take on the slowest computer the tests run on,
/// in seconds: what's slow takes minutes there.
const QUICK: f32 = 15.0;

/// Files by name, for tests, and how many times each was read.
#[derive(Default)]
struct Some_(
    HashMap<String, Vec<u8>>,
    std::cell::RefCell<HashMap<String, usize>>,
);

impl Files for Some_ {
    fn read(&self, name: &str, most: u64) -> Option<Vec<u8>> {
        let mut bytes = self.0.get(name)?.clone();
        *self.1.borrow_mut().entry(name.into()).or_default() += 1;
        bytes.truncate(most as usize);
        Some(bytes)
    }
}

fn png(size: u32, colour: [u8; 4]) -> Vec<u8> {
    let picture = image::RgbaImage::from_pixel(size, size, image::Rgba(colour));
    let mut bytes = std::io::Cursor::new(Vec::new());
    picture
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    bytes.into_inner()
}

/// A glTF file with one triangle, whose corners are the file's 0, right (+x)
/// and up; `more` goes in the shape, `rest` in the file and `node` in the piece.
fn triangle(node: &str, more: &str, rest: &str) -> Vec<u8> {
    let mut data = Vec::new();
    for v in [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0] {
        data.extend(v.to_le_bytes());
    }
    for v in [0.0f32, 0.0, 1.0, 0.0, 0.0, 1.0] {
        data.extend(v.to_le_bytes());
    }
    use base64::Engine as _;
    let data = base64::engine::general_purpose::STANDARD.encode(&data);
    format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],
        "nodes":[{{"mesh":0{node}}}],
        "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"TEXCOORD_0":1}}{more}}}]}}],
        "buffers":[{{"byteLength":60,"uri":"data:application/octet-stream;base64,{data}"}}],
        "bufferViews":[{{"buffer":0,"byteLength":36}},{{"buffer":0,"byteOffset":36,"byteLength":24}}],
        "accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}},
        {{"bufferView":1,"componentType":5126,"count":3,"type":"VEC2"}}]{rest}}}"#
    )
    .into_bytes()
}

fn gltf(bytes: &[u8]) -> Result<Model, Trouble> {
    read(bytes, "gltf", &NoFiles, &Limits::default())
}

/// The way each triangle faces by how its corners go round.
fn facings(model: &Model) -> Vec<V3> {
    let all = model.parts.iter().flat_map(|p| {
        p.triangles.iter().map(|t| {
            let [a, b, c] = t.map(|n| p.corners[n as usize].at);
            cross(less(b, a), less(c, a))
        })
    });
    all.collect()
}

#[test]
fn a_triangle_comes_in_with_right_and_left_as_the_engine_has_them() {
    let model = gltf(&triangle("", "", "")).unwrap();
    assert_eq!(model.triangles(), 1);
    assert_eq!(model.bounds, [[-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    // It faces forward in the file, and here.
    let out = facings(&model)[0];
    assert!(out[2] > 0.9, "{out:?}");
    for corner in &model.parts[0].corners {
        assert!(dot(corner.out, out) > 0.9);
    }
}

#[test]
fn pieces_are_put_where_the_scene_has_them_and_a_mirrored_one_faces_out() {
    let node = r#","translation":[0,0,5],"scale":[2,2,2]"#;
    let model = gltf(&triangle(node, "", "")).unwrap();
    assert_eq!(model.bounds, [[-2.0, 0.0, 5.0], [0.0, 2.0, 5.0]]);
    let mirrored = gltf(&triangle(r#","scale":[-1,1,1]"#, "", "")).unwrap();
    assert_eq!(mirrored.bounds, [[0.0, 0.0, 0.0], [1.0, 1.0, 0.0]]);
    for model in [model, mirrored] {
        let out = facings(&model)[0];
        assert!(out[2] > 0.0 && model.parts[0].corners[0].out[2] > 0.9);
    }
}

#[test]
fn colours_and_pictures_come_with_it() {
    use base64::Engine as _;
    let picture = base64::engine::general_purpose::STANDARD.encode(png(4, [255, 0, 0, 255]));
    let rest = format!(
        r#","materials":[{{"name":"Paint","pbrMetallicRoughness":{{"baseColorFactor":[0.214,1,0,1],
        "baseColorTexture":{{"index":0}},"metallicFactor":0.5,"roughnessFactor":0.25,
        "metallicRoughnessTexture":{{"index":0}}}},"occlusionTexture":{{"index":0}},
        "normalTexture":{{"index":0,"scale":0.7}},"alphaMode":"MASK","alphaCutoff":0.4,"doubleSided":true}}],
        "textures":[{{"source":0}}],"images":[{{"uri":"data:image/png;base64,{picture}"}}]"#
    );
    let model = gltf(&triangle("", r#","material":0"#, &rest)).unwrap();
    let paint = &model.materials[model.parts[0].material];
    assert_eq!((paint.name.as_str(), paint.picture), ("Paint", Some(0)));
    assert!(
        (paint.colour[0] - 0.5).abs() < 0.01,
        "half light is written half"
    );
    assert_eq!((paint.cut, paint.both_sides), (Some(0.4), true));
    assert_eq!((paint.rough, paint.metal), (0.25, 0.5));
    assert_eq!((paint.feel_picture, paint.has_dark), (Some(0), true));
    assert_eq!((paint.bump_picture, paint.bumps), (Some(0), 0.7));
    assert_eq!(model.pictures[0].size, [4, 4]);
    assert_eq!(model.pictures[0].pixels[..4], [255, 0, 0, 255]);
    assert_eq!(model.parts[0].corners[1].on, [1.0, 0.0]);
}

#[test]
fn a_picture_that_isnt_there_is_left_out_and_said() {
    let rest = r#","materials":[{"pbrMetallicRoughness":{"baseColorTexture":{"index":0}}}],
        "textures":[{"source":0}],"images":[{"name":"Bark","uri":"bark%20old.png"}]"#;
    let bytes = triangle("", r#","material":0"#, rest);
    let model = gltf(&bytes).unwrap();
    assert_eq!(model.materials[0].picture, None);
    assert!(model.missing[0].contains("Bark") && model.missing[0].contains("bark old.png"));
    assert_eq!(needs(&bytes, "gltf"), ["bark old.png"]);
    let mut files = Some_::default();
    files.0.insert("bark old.png".into(), png(2, [9; 4]));
    let model = read(&bytes, "gltf", &files, &Limits::default()).unwrap();
    assert!(model.missing.is_empty() && model.pictures.len() == 1);
}

#[test]
fn files_elsewhere_are_never_read() {
    for name in [
        "../secret.png",
        "/etc/passwd",
        "C:/x.png",
        "https://x/y.png",
        "a/../../b",
        "NUL",
        "com1.png",
        "a//b",
        "x.png.",
        "",
    ] {
        assert!(!beside::is_beside(name), "{name}");
    }
    for name in ["a.png", "tex/a b.png", "komma,å.jpg", "console.png"] {
        assert!(beside::is_beside(name), "{name}");
    }
}

#[test]
fn what_cant_be_read_says_why() {
    let says = |bytes: &[u8], words: &str| {
        let why = gltf(bytes).unwrap_err().0;
        assert!(why.contains(words), "{why}");
    };
    says(b"", "glTF");
    says(b"hello", "glTF");
    says(br#"{"asset":{"version":"2.0"}}"#, "no shape");
    let squeezed = triangle(
        "",
        "",
        r#","extensionsRequired":["KHR_draco_mesh_compression"],"extensionsUsed":["KHR_draco_mesh_compression"]"#,
    );
    says(&squeezed, "KHR_draco_mesh_compression");
    let few = Limits {
        triangles: 0,
        ..Limits::default()
    };
    let bytes = triangle("", "", "");
    let why = read(&bytes, "gltf", &NoFiles, &few).unwrap_err().0;
    assert!(why.contains("too many triangles"), "{why}");
}

const HOUSE: &str = "
mtllib house.mtl
v 0 0 0
v 1 0 0
v 1 1 0 1 0 0
v 0 1 0
vt 0 0
vt 1 0
vt 1 1
vt 0 1
usemtl Wall
f 1/1 2/2 3/3 4/4
usemtl Glass
f -4 -3 -2
";

#[test]
fn an_obj_file_comes_with_its_materials() {
    assert_eq!(needs(HOUSE.as_bytes(), "obj"), ["house.mtl"]);
    let library = "newmtl Wall\nKd 0 0 0\nmap_Kd -s 1 1 1 brick wall.png\nnewmtl Glass\nKd 0.2 0.4 0.6\nd 0.5\nNs 998\nPm 1\n";
    assert_eq!(library_needs(library.as_bytes()), ["brick wall.png"]);
    let mut files = Some_::default();
    files.0.insert("house.mtl".into(), library.into());
    files.0.insert("brick wall.png".into(), png(2, [7; 4]));
    let model = read(HOUSE.as_bytes(), "OBJ", &files, &Limits::default()).unwrap();
    assert!(model.missing.is_empty(), "{:?}", model.missing);
    assert_eq!(model.triangles(), 3);
    assert_eq!(model.bounds, [[-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    let [wall, glass] = [0, 1].map(|n| &model.materials[model.parts[n].material]);
    assert_eq!((wall.picture, wall.colour), (Some(0), [1.0; 4]));
    assert_eq!((glass.is_clear, glass.colour[3]), (true, 0.5));
    assert!(glass.rough < 0.05 && glass.metal == 1.0 && wall.metal == 0.0);
    // Its picture's foot is the last row.
    assert_eq!(model.parts[0].corners[0].on, [0.0, 1.0]);
    assert!(facings(&model).iter().all(|out| out[2] > 0.0));
    assert!(
        model.parts[0]
            .corners
            .iter()
            .any(|c| c.colour == [255, 0, 0, 255])
    );
    let alone = read(HOUSE.as_bytes(), "obj", &NoFiles, &Limits::default()).unwrap();
    assert!(alone.missing[0].contains("house.mtl"));
    let why = read(b"v 0 0 0\nf 1 2 3", "obj", &NoFiles, &Limits::default());
    assert!(why.unwrap_err().0.contains("line 2"));
}

#[test]
fn an_obj_files_lines_go_on_past_a_backslash() {
    let text = b"v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf 1 2 \\\n3 4\nf 1 2 \\\r\n3\nf 1 2 9";
    let why = read(text, "obj", &NoFiles, &Limits::default()).unwrap_err();
    assert!(why.0.contains("line 9"), "{why}");
    let whole = &text[..text.len() - 8];
    let model = read(whole, "obj", &NoFiles, &Limits::default()).unwrap();
    assert_eq!(model.triangles(), 3);
}

#[test]
fn a_file_here_is_found_however_its_place_is_written() {
    let model = b"mtllib ./looks/./house.mtl\nv 0 0 0\nv 1 0 0\nv 0 1 0\nusemtl Wall\nf 1 2 3";
    assert_eq!(needs(model, "obj"), ["looks/house.mtl"]);
    let library = b"newmtl Wall\nmap_Kd .\\wall.png\n";
    assert_eq!(library_needs(library), ["wall.png"]);
    let mut files = Some_::default();
    files.0.insert("looks/house.mtl".into(), library.to_vec());
    files.0.insert("wall.png".into(), png(2, [7; 4]));
    let model = read(model, "obj", &files, &Limits::default()).unwrap();
    assert_eq!((model.missing.len(), model.pictures.len()), (0, 1));
}

#[test]
fn materials_named_over_and_over_are_read_once_and_quickly() {
    let mut text = "mtllib house.mtl\n".repeat(300);
    text.push_str("v 0 0 0\nv 1 0 0\nv 0 1 0\n");
    for n in 0..60_000 {
        text.push_str(&format!("usemtl M{n}\nf 1 2 3\n"));
    }
    let mut files = Some_::default();
    let library = b"newmtl M7\nmap_Kd wall.png\n";
    files.0.insert("house.mtl".into(), library.to_vec());
    files.0.insert("wall.png".into(), png(2, [7; 4]));
    let start = std::time::Instant::now();
    let model = read(text.as_bytes(), "obj", &files, &Limits::default()).unwrap();
    assert_eq!((model.pictures.len(), model.materials.len()), (1, 60_000));
    assert!(files.1.borrow().values().all(|times| *times == 1));
    assert!(
        start.elapsed().as_secs_f32() < QUICK,
        "{:?}",
        start.elapsed()
    );
}

/// The file `triangle` makes with these `nodes`, and `rest` in it.
fn with_nodes(nodes: &[String], more: &str, rest: &str) -> Vec<u8> {
    let text = String::from_utf8(triangle("", more, rest)).unwrap();
    let nodes = format!("\"nodes\":[{}],", nodes.join(","));
    text.replacen("\"nodes\":[{\"mesh\":0}],", &nodes, 1)
        .into_bytes()
}

#[test]
fn a_file_of_very_many_pieces_is_read_quickly() {
    // Each piece in the one before it, and a bone beside them.
    let count = 40_000;
    let mut nodes: Vec<String> = (1..count)
        .map(|n| format!(r#"{{"mesh":0,"children":[{n}]}}"#))
        .collect();
    nodes.push(r#"{"mesh":0}"#.into());
    nodes.push(r#"{"name":"Bone"}"#.into());
    let scenes = format!(r#""scenes":[{{"nodes":[0,{count}]}}]"#);
    let skin = format!(r#","skins":[{{"joints":[{count}]}}]"#);
    let file = String::from_utf8(with_nodes(&nodes, "", &skin)).unwrap();
    let file = file.replacen(r#""scenes":[{"nodes":[0]}]"#, &scenes, 1);
    let start = std::time::Instant::now();
    let model = gltf(file.as_bytes()).unwrap();
    assert_eq!(model.triangles(), count);
    assert!(
        start.elapsed().as_secs_f32() < QUICK,
        "{:?}",
        start.elapsed()
    );
}

#[test]
fn very_many_pieces_on_very_many_bones_are_read_quickly() {
    let (count, bones) = (4_000, 20_000);
    let mut nodes: Vec<String> = vec![r#"{"mesh":0,"skin":0}"#.into(); count];
    nodes.extend((0..bones).map(|n| format!(r#"{{"name":"Bone{n}"}}"#)));
    let all = |from: usize, to: usize| {
        let all: Vec<String> = (from..to).map(|n| n.to_string()).collect();
        all.join(",")
    };
    let scenes = format!(r#""scenes":[{{"nodes":[{}]}}]"#, all(0, count + bones));
    let joints = all(count, count + bones);
    let skin = format!(r#","skins":[{{"joints":[{joints}]}}]"#);
    let file = String::from_utf8(with_nodes(&nodes, "", &skin)).unwrap();
    // Its first corner says both which bones it's on, and how much.
    let file = file.replacen(
        r#""TEXCOORD_0":1"#,
        r#""TEXCOORD_0":1,"JOINTS_0":2,"WEIGHTS_0":3"#,
        1,
    );
    let file = file.replacen(
        r#""type":"VEC2"}]"#,
        r#""type":"VEC2"},{"bufferView":0,"componentType":5121,"count":3,"type":"VEC4"},{"bufferView":0,"componentType":5121,"normalized":true,"count":3,"type":"VEC4"}]"#,
        1,
    );
    let file = file.replacen(r#""scenes":[{"nodes":[0]}]"#, &scenes, 1);
    let start = std::time::Instant::now();
    let model = gltf(file.as_bytes()).unwrap();
    assert_eq!(model.triangles(), count);
    assert!(model.skeleton.is_some());
    assert!(
        start.elapsed().as_secs_f32() < QUICK,
        "{:?}",
        start.elapsed()
    );
}

#[test]
fn bones_that_are_nowhere_are_left_out() {
    let mut data = Vec::new();
    data.extend([f32::NAN; 16].iter().flat_map(|v| v.to_le_bytes()));
    use base64::Engine as _;
    let data = base64::engine::general_purpose::STANDARD.encode(&data);
    let file = String::from_utf8(with_nodes(
        &[
            r#"{"mesh":0,"children":[1]}"#.into(),
            r#"{"name":"Bone","translation":[1e39,0,0]}"#.into(),
        ],
        "",
        r#","skins":[{"joints":[1],"inverseBindMatrices":2}]"#,
    ))
    .unwrap();
    let file = file.replacen(
        "\"buffers\":[",
        &format!(
            r#""buffers":[{{"byteLength":64,"uri":"data:application/octet-stream;base64,{data}"}},"#
        ),
        1,
    );
    let file = file.replace(
        r#""bufferViews":[{"buffer":0"#,
        r#""bufferViews":[{"buffer":1"#,
    );
    let file = file.replace(
        r#"{"buffer":0,"byteOffset":36"#,
        r#"{"buffer":1,"byteOffset":36"#,
    );
    let file = file.replacen(
        r#""byteLength":24}]"#,
        r#""byteLength":24},{"buffer":0,"byteLength":64}]"#,
        1,
    );
    let file = file.replacen(
        r#""type":"VEC2"}]"#,
        r#""type":"VEC2"},{"bufferView":2,"componentType":5126,"count":1,"type":"MAT4"}]"#,
        1,
    );
    let model = gltf(file.as_bytes()).unwrap();
    let fine = model.skeleton.as_ref().is_none_or(|skeleton| {
        let places = skeleton.places(&skeleton.rest());
        let hooks = skeleton.hooks.iter().map(|hook| hook.own);
        let mut all = places.into_iter().chain(hooks);
        all.all(|rows| rows.iter().flatten().all(|v| v.is_finite()))
    });
    assert!(fine, "{:?}", model.skeleton);
    assert_eq!(model.triangles(), 1);
}

#[test]
fn damaged_files_never_crash_it_or_ask_for_the_earth() {
    let mut n = 77u64;
    let mut next = |most: usize| {
        n ^= n << 13;
        n ^= n >> 7;
        n ^= n << 17;
        (n >> 20) as usize % most.max(1)
    };
    let starts = [
        (triangle(r#","scale":[1,2,3]"#, r#","mode":5"#, ""), "gltf"),
        (HOUSE.as_bytes().to_vec(), "obj"),
        (strip(), "gltf"),
    ];
    let limits = Limits {
        corners: 10_000,
        triangles: 10_000,
        ..Limits::default()
    };
    for turn in 0..30_000 {
        let (start, extension) = &starts[turn % starts.len()];
        let mut bytes = start.clone();
        for _ in 0..1 + next(4) {
            let at = next(bytes.len());
            match next(3) {
                0 => bytes[at] = b"0123456789-,e[]{} \"/"[next(20)],
                1 => {
                    bytes.remove(at);
                }
                _ => bytes.insert(at, b"0123456789"[next(10)]),
            }
        }
        if let Ok(model) = read(&bytes, extension, &NoFiles, &limits) {
            for part in &model.parts {
                let count = part.corners.len() as u32;
                assert!(part.triangles.iter().flatten().all(|n| *n < count));
                assert!(part.material < model.materials.len());
                let whole = |c: &Corner| {
                    c.at.iter()
                        .chain(&c.out)
                        .chain(&c.on)
                        .all(|v| v.is_finite())
                };
                assert!(part.corners.iter().all(whole));
            }
            let Some(skeleton) = &model.skeleton else {
                continue;
            };
            let goes_up = |(n, bone): (usize, &Bone)| bone.on.is_none_or(|on| on < n);
            assert!(skeleton.bones.iter().enumerate().all(goes_up));
            let all = model.parts.iter().flat_map(|p| &p.hung);
            let hooks = skeleton.hooks.len();
            assert!(all.flat_map(|h| h.hooks).all(|n| usize::from(n) < hooks));
            for animation in &model.animations {
                let mut pose = skeleton.rest();
                animation.put(0.4, &mut pose);
                assert_eq!(
                    posed(&model, &pose).len(),
                    model.parts.iter().map(|p| p.corners.len()).sum::<usize>()
                );
            }
        }
    }
}

#[test]
fn a_line_meets_what_looking_at_every_triangle_says() {
    let mut n = 5u64;
    let mut next = |most: f32| {
        n ^= n << 13;
        n ^= n >> 7;
        n ^= n << 17;
        (n >> 40) as f32 / 16_777_216.0 * 2.0 * most - most
    };
    let mut three = |most: f32| [next(most), next(most), next(most)];
    let all: Vec<[V3; 3]> = (0..3_000)
        .map(|_| {
            let at = three(20.0);
            [at, three(1.5), three(1.5)].map(|v| {
                if v == at {
                    at
                } else {
                    [at[0] + v[0], at[1] + v[1], at[2] + v[2]]
                }
            })
        })
        .collect();
    let shell = Shell::new(all.clone());
    assert_eq!(shell.triangles().len(), 3_000);
    let mut met = 0;
    for turn in 0..2_000 {
        let (from, mut way) = (three(30.0), three(1.0));
        if turn % 5 == 0 {
            way[1] = 0.0;
        }
        let slow = (0..)
            .zip(&all)
            .filter_map(|(n, t)| Some((n, Shell::new(vec![*t]).meets(from, way)?)))
            .min_by(|a, b| a.1.far.total_cmp(&b.1.far));
        let quick = shell.meets(from, way);
        assert_eq!(
            quick.map(|q| (q.which, q.far)),
            slow.map(|(n, s)| (n, s.far))
        );
        met += usize::from(quick.is_some());
    }
    assert!(met > 100, "{met}");
    assert_eq!(Shell::default().meets([0.0; 3], [0.0, 0.0, 1.0]), None);
}

#[test]
fn a_models_picture_shows_it_whole_with_nothing_round_it() {
    let mut files = Some_::default();
    let library = "newmtl Wall\nKd 1 0 0\nnewmtl Glass\nKd 0 1 0\n";
    files.0.insert("house.mtl".into(), library.into());
    let model = read(HOUSE.as_bytes(), "obj", &files, &Limits::default()).unwrap();
    let picture = portrait(&model, &Shell::of(&model), 32);
    assert_eq!(picture.len(), 32 * 32 * 4);
    let dot = |x: usize, y: usize| &picture[4 * (y * 32 + x)..][..4];
    assert_eq!(dot(0, 0)[3], 0, "nothing in the corner");
    let middle = dot(16, 16);
    assert!(middle[3] == 255 && middle[0] > 60, "{middle:?}");
}

/// A flat strip two units high of four corners, on two bones one above the
/// other: the lower pair on the first, the upper on the second, which bends.
fn strip() -> Vec<u8> {
    let mut data = Vec::new();
    let mut lists = Vec::new();
    let mut add = |bytes: Vec<u8>, count: usize, kind: &str, of: u32| {
        let more = if lists.is_empty() {
            r#","min":[-1,0,0],"max":[1,2,0]"#
        } else {
            ""
        };
        lists.push((data.len(), bytes.len(), count, kind.to_string(), of, more));
        data.extend(bytes);
        while data.len() % 4 != 0 {
            data.push(0);
        }
    };
    let floats = |all: &[f32]| {
        all.iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<u8>>()
    };
    let places = [-1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 2.0, 0.0, -1.0, 2.0, 0.0];
    add(floats(&places), 4, "VEC3", 5126);
    let which: [[u8; 4]; 4] = [[0; 4], [0; 4], [1, 0, 0, 0], [1, 0, 0, 0]];
    add(which.concat(), 4, "VEC4", 5121);
    add(floats(&[1.0, 0.0, 0.0, 0.0].repeat(4)), 4, "VEC4", 5126);
    add(
        [0u16, 1, 2, 0, 2, 3]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect(),
        6,
        "SCALAR",
        5123,
    );
    // The second bone's a unit up.
    let undone = |down: f32| {
        [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, down, 0.0, 1.0,
        ]
    };
    add(
        floats(&[undone(0.0), undone(-1.0)].concat()),
        2,
        "MAT4",
        5126,
    );
    add(floats(&[0.0, 1.0]), 2, "SCALAR", 5126);
    // A quarter turn to the file's left: about its forward.
    let half = std::f32::consts::FRAC_1_SQRT_2;
    add(
        floats(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, half, half]),
        2,
        "VEC4",
        5126,
    );
    use base64::Engine as _;
    let long = data.len();
    let data = base64::engine::general_purpose::STANDARD.encode(&data);
    let views: Vec<String> = (lists.iter())
        .map(|(at, long, ..)| format!(r#"{{"buffer":0,"byteOffset":{at},"byteLength":{long}}}"#))
        .collect();
    let lists: Vec<String> = (lists.iter().enumerate())
        .map(|(n, (_, _, count, kind, of, more))| {
            format!(
                r#"{{"bufferView":{n},"componentType":{of},"count":{count},"type":"{kind}"{more}}}"#
            )
        })
        .collect();
    format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],
        "nodes":[{{"name":"Whole","translation":[0,0,3],"children":[1,3]}},
        {{"name":"Low","children":[2]}},{{"name":"High","translation":[0,1,0]}},
        {{"name":"Strip","mesh":0,"skin":0}}],
        "skins":[{{"joints":[1,2],"inverseBindMatrices":4}}],
        "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"JOINTS_0":1,"WEIGHTS_0":2}},"indices":3}}]}}],
        "animations":[{{"name":"Rig|Bend","channels":[{{"sampler":0,"target":{{"node":2,"path":"rotation"}}}}],
        "samplers":[{{"input":5,"output":6}}]}}],
        "buffers":[{{"byteLength":{long},"uri":"data:application/octet-stream;base64,{data}"}}],
        "bufferViews":[{}],"accessors":[{}]}}"#,
        views.join(","),
        lists.join(",")
    )
    .into_bytes()
}

/// Where the corners of `model` are in `pose`, all its parts' together.
fn posed(model: &Model, pose: &[Stand]) -> Vec<V3> {
    let skeleton = model.skeleton.as_ref().unwrap();
    let hooks: Vec<Rows> = skeleton.hung(&skeleton.places(pose)).collect();
    let all = model.parts.iter().flat_map(|p| &p.hung);
    all.map(|corner| {
        let mut at = [0.0; 3];
        for (hook, share) in corner.hooks.iter().zip(corner.shares) {
            let there = put(&hooks[usize::from(*hook)], corner.at);
            for (at, v) in at.iter_mut().zip(there) {
                *at += v * f32::from(share) / 255.0;
            }
        }
        at
    })
    .collect()
}

fn is_near(a: V3, b: V3) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1.0e-4)
}

#[test]
fn a_skeleton_bends_what_hangs_on_it_as_its_animation_says() {
    let model = gltf(&strip()).unwrap();
    let skeleton = model.skeleton.as_ref().unwrap();
    let named: Vec<(&str, Option<usize>)> = skeleton
        .bones
        .iter()
        .map(|b| (b.name.as_str(), b.on))
        .collect();
    assert_eq!(
        named,
        [("Whole", None), ("Low", Some(0)), ("High", Some(1))]
    );
    // At rest it's as the still one is.
    let still: Vec<V3> = model.parts[0].corners.iter().map(|c| c.at).collect();
    let rest = posed(&model, &skeleton.rest());
    assert!(
        rest.iter().zip(&still).all(|(a, b)| is_near(*a, *b)),
        "{rest:?}"
    );
    let bend = &model.animations[0];
    assert_eq!((bend.name.as_str(), bend.long), ("Bend", 1.0));
    let mut pose = skeleton.rest();
    bend.put(1.0, &mut pose);
    let bent = posed(&model, &pose);
    // The lower pair stays. The upper turns a quarter about the middle: the
    // file's left is the engine's right.
    assert!(
        is_near(bent[0], still[0]) && is_near(bent[1], still[1]),
        "{bent:?}"
    );
    assert!(
        is_near(bent[2], [1.0, 2.0, 3.0]) && is_near(bent[3], [1.0, 0.0, 3.0]),
        "{bent:?}"
    );
    let named = names(&mut strip().as_slice(), "gltf");
    let bones: Vec<String> = skeleton.bones.iter().map(|b| b.name.clone()).collect();
    assert_eq!(named, (bones, vec!["Bend".to_string()]));
    // Halfway, an eighth.
    bend.put(0.5, &mut pose);
    let eighth = (std::f32::consts::FRAC_PI_4 / 2.0).sin();
    assert!((pose[2].turn[2] + eighth).abs() < 1.0e-5, "{pose:?}");
}

#[test]
fn keys_step_go_straight_or_curve() {
    let track = |between, keys: Vec<V3>| Animation {
        tracks: vec![Track {
            bone: 0,
            times: vec![1.0, 3.0],
            between,
            moves: Moves::At(keys),
        }],
        ..Animation::default()
    };
    let at = |animation: &Animation, time: f32| {
        let mut pose = [Stand::default()];
        animation.put(time, &mut pose);
        pose[0].at[0]
    };
    let x = |v: f32| [v, 0.0, 0.0];
    let line = track(Between::Line, vec![x(2.0), x(6.0)]);
    assert_eq!(
        [0.0, 1.0, 2.0, 9.0].map(|t| at(&line, t)),
        [2.0, 2.0, 4.0, 6.0]
    );
    let step = track(Between::Step, vec![x(2.0), x(6.0)]);
    assert_eq!([2.9, 3.0].map(|t| at(&step, t)), [2.0, 6.0]);
    // Out of the first at two a second, and still at the end.
    let keys = vec![x(0.0), x(2.0), x(2.0), x(0.0), x(6.0), x(0.0)];
    let curve = track(Between::Curve, keys);
    assert_eq!([1.0, 3.0].map(|t| at(&curve, t)), [2.0, 6.0]);
    assert!((at(&curve, 2.0) - 4.5).abs() < 1.0e-5);
    assert!((at(&curve, 1.01) - 2.02).abs() < 1.0e-3);
}

/// Reads the models in the folder `MODELS`, and says what they have.
#[test]
#[ignore = "reads files of your own"]
fn models_of_your_own() {
    for file in std::fs::read_dir(std::env::var("MODELS").unwrap()).unwrap() {
        let path = file.unwrap().path();
        let bytes = std::fs::read(&path).unwrap();
        let start = std::time::Instant::now();
        let model = read(&bytes, "glb", &NoFiles, &Limits::default()).unwrap();
        let took = start.elapsed();
        let named = names(&mut std::fs::File::open(&path).unwrap(), "glb");
        let own = model
            .animations
            .iter()
            .map(|a| a.name.clone())
            .collect::<Vec<_>>();
        assert_eq!(named.1, own);
        assert_eq!(
            named.0.len(),
            model.skeleton.as_ref().map_or(0, |s| s.bones.len())
        );
        let (mut far, mut moved) = (0.0f32, 0.0f32);
        let still: Vec<V3> = model
            .parts
            .iter()
            .flat_map(|p| &p.corners)
            .map(|c| c.at)
            .collect();
        if let Some(skeleton) = &model.skeleton {
            let apart = |pose: &[Stand]| {
                let there = posed(&model, pose);
                let by = there.iter().zip(&still).map(|(a, b)| {
                    let by = less(*a, *b);
                    dot(by, by).sqrt()
                });
                by.fold(0.0, f32::max)
            };
            far = apart(&skeleton.rest());
            let mut pose = skeleton.rest();
            if let Some(first) = model.animations.first() {
                first.put(first.long * 0.4, &mut pose);
            }
            moved = apart(&pose);
        }
        let bones = model
            .skeleton
            .as_ref()
            .map_or((0, 0), |s| (s.bones.len(), s.hooks.len()));
        let named: Vec<_> = model
            .animations
            .iter()
            .map(|a| (&a.name, a.long, a.tracks.len()))
            .collect();
        println!(
            "{}: {} triangles, {bones:?} bones and hooks, {:?} at rest {far} off, moving {moved}, {named:?}, {:?} {took:?}",
            path.display(),
            model.triangles(),
            model.bounds,
            model.left_out
        );
    }
}

#[test]
fn a_model_that_is_written_reads_back_as_it_was() {
    let part = |material: &str, by: f32| Sent {
        material: material.into(),
        colour: [0.2, 0.5, 1.0],
        corners: vec![
            ([by, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.25]),
            ([by + 1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [3.0, 0.25]),
            ([by, 2.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.5]),
        ],
        triangles: vec![[0, 1, 2]],
    };
    let parts = [
        part("Brick \"red\"", 1.0),
        Sent::default(),
        part("Plain", -4.0),
    ];
    let bytes = write_glb("Wall", &parts);
    assert_eq!(bytes.len() % 4, 0);
    let model = read(&bytes, "glb", &NoFiles, &Limits::default()).unwrap();
    assert_eq!(model.bounds, [[-4.0, 0.0, 0.0], [2.0, 2.0, 0.0]]);
    let names: Vec<&str> = model.materials.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names[..2], ["Brick \"red\"", "Plain"]);
    assert!((model.materials[0].colour[1] - 0.5).abs() < 0.01);
    for (made, sent) in model.parts.iter().zip([&parts[0], &parts[2]]) {
        let read: Vec<_> = made.corners.iter().map(|c| (c.at, c.out, c.on)).collect();
        assert_eq!(read, sent.corners);
        assert_eq!(made.triangles.len(), 1);
    }
    assert!(facings(&model).iter().all(|out| out[2] > 0.9));
}
