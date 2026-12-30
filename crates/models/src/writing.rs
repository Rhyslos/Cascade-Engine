//! Writing a model as a `.glb` file: what the engine has made itself, for its Library or
//! for anywhere else that reads them.

use crate::model::V3;
use std::fmt::Write;

/// The triangles of a model to write that share a material.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sent {
    /// What its material's called.
    pub material: String,
    /// Red, green and blue, from 0 to 1, as they're seen.
    pub colour: [f32; 3],
    /// Where each corner is, which way it faces, and where on the picture it is, right and
    /// down.
    pub corners: Vec<(V3, V3, [f32; 2])>,
    /// The three corners of each, clockwise seen from outside.
    pub triangles: Vec<[u32; 3]>,
}

/// `value`, as it's seen, in the light a file has.
fn in_light(value: f32) -> f32 {
    if value <= 0.040_45 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

/// `words` in quotes, as a file has them.
fn quoted(words: &str) -> String {
    let mut made = String::from("\"");
    for c in words.chars() {
        match c {
            '"' | '\\' => made.extend(['\\', c]),
            c if c.is_control() => made.push(' '),
            c => made.push(c),
        }
    }
    made.push('"');
    made
}

/// The model called `name` that `parts` make, as a `.glb` file has it: those with nothing
/// to them left out.
pub fn write_glb(name: &str, parts: &[Sent]) -> Vec<u8> {
    let parts = parts.iter().filter(|part| !part.triangles.is_empty());
    let mut bytes: Vec<u8> = Vec::new();
    let [mut views, mut lists, mut materials, mut pieces] = [const { String::new() }; 4];
    let mut count = 0;
    // A run of numbers, and how it's read.
    let mut list = |all: &[u8], of: &str, ends: &str, lists: &mut String| {
        let comma = if count > 0 { "," } else { "" };
        let from = bytes.len();
        let _ = write!(
            views,
            "{comma}{{\"buffer\":0,\"byteOffset\":{from},\"byteLength\":{}}}",
            all.len()
        );
        let _ = write!(lists, "{comma}{{\"bufferView\":{count},{of}{ends}}}");
        bytes.extend_from_slice(all);
        count += 1;
        count - 1
    };
    for (n, part) in parts.enumerate() {
        let mut each: [Vec<u8>; 3] = Default::default();
        let mut room = [[f32::MAX; 3], [f32::MIN; 3]];
        for (at, out, on) in &part.corners {
            // A file's right is the engine's left.
            let at = [-at[0], at[1], at[2]];
            for k in 0..3 {
                room[0][k] = room[0][k].min(at[k]);
                room[1][k] = room[1][k].max(at[k]);
            }
            let numbers = |all: &[f32]| {
                all.iter()
                    .flat_map(|v| v.to_le_bytes())
                    .collect::<Vec<u8>>()
            };
            each[0].extend(numbers(&at));
            each[1].extend(numbers(&[-out[0], out[1], out[2]]));
            each[2].extend(numbers(on));
        }
        let corners = part.corners.len();
        let float =
            |kind: &str| format!("\"componentType\":5126,\"count\":{corners},\"type\":\"{kind}\"");
        let [low, high] = room.map(|[x, y, z]| format!("[{x},{y},{z}]"));
        let ends = format!(",\"min\":{low},\"max\":{high}");
        let at = list(&each[0], &float("VEC3"), &ends, &mut lists);
        let out = list(&each[1], &float("VEC3"), "", &mut lists);
        let on = list(&each[2], &float("VEC2"), "", &mut lists);
        let order: Vec<u8> = part
            .triangles
            .iter()
            .flat_map(|[a, b, c]| [*a, *c, *b])
            .flat_map(u32::to_le_bytes)
            .collect();
        let kind = format!(
            "\"componentType\":5125,\"count\":{},\"type\":\"SCALAR\"",
            3 * part.triangles.len()
        );
        let order = list(&order, &kind, "", &mut lists);
        let comma = if n > 0 { "," } else { "" };
        let _ = write!(
            pieces,
            "{comma}{{\"attributes\":{{\"POSITION\":{at},\"NORMAL\":{out},\"TEXCOORD_0\":{on}}},\"indices\":{order},\"material\":{n}}}"
        );
        let [r, g, b] = part.colour.map(in_light);
        let _ = write!(
            materials,
            "{comma}{{\"name\":{},\"pbrMetallicRoughness\":{{\"baseColorFactor\":[{r},{g},{b},1],\"metallicFactor\":0,\"roughnessFactor\":0.9}}}}",
            quoted(&part.material)
        );
    }
    let name = quoted(name);
    let mut says = format!(
        "{{\"asset\":{{\"version\":\"2.0\"}},\"scene\":0,\"scenes\":[{{\"nodes\":[0]}}],\"nodes\":[{{\"name\":{name},\"mesh\":0}}],\"meshes\":[{{\"name\":{name},\"primitives\":[{pieces}]}}],\"materials\":[{materials}],\"accessors\":[{lists}],\"bufferViews\":[{views}],\"buffers\":[{{\"byteLength\":{}}}]}}",
        bytes.len()
    )
    .into_bytes();
    // Each half's as long as so many fours.
    says.resize(says.len().next_multiple_of(4), b' ');
    bytes.resize(bytes.len().next_multiple_of(4), 0);
    let whole = 12 + 8 + says.len() + 8 + bytes.len();
    let mut made = Vec::with_capacity(whole);
    made.extend(b"glTF");
    for v in [2, whole as u32, says.len() as u32] {
        made.extend(v.to_le_bytes());
    }
    made.extend(b"JSON");
    made.extend(says);
    made.extend((bytes.len() as u32).to_le_bytes());
    made.extend(b"BIN\0");
    made.extend(bytes);
    made
}
