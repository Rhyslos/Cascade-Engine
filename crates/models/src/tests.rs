use super::*;
use crate::model::{V3, cross, dot, less};
use std::collections::HashMap;

/// Files by name, for tests.
#[derive(Default)]
struct Some_(HashMap<String, Vec<u8>>);

impl Files for Some_ {
    fn read(&self, name: &str, most: u64) -> Option<Vec<u8>> {
        let mut bytes = self.0.get(name)?.clone();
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
    ];
    let limits = Limits {
        corners: 10_000,
        triangles: 10_000,
        ..Limits::default()
    };
    for turn in 0..20_000 {
        let (start, extension) = &starts[turn % 2];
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
