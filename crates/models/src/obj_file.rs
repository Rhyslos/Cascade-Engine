//! Reading OBJ: a plain list of corners and sides, with its materials in an
//! `.mtl` beside it. The file says nothing of its size or which way is up: a
//! unit is taken as a metre and up as y, as most programs save it.

use crate::beside::{Files, is_beside, plain};
use crate::gltf_file::{ours, smooth};
use crate::model::{Limits, MOST_PIECES, Material, Model, Part, Piece, Trouble, V3, cross, less};
use crate::pictures;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

/// The words of each line that says something, with lines carried on by a `\`
/// joined.
fn lines(text: &str) -> impl Iterator<Item = (usize, &str, &str)> {
    let mut joined = 0;
    text.lines().enumerate().filter_map(move |(n, whole)| {
        let number = n + 1 + joined;
        joined += whole.matches(JOINED).count();
        let line = whole.split('#').next().unwrap_or("").trim();
        let line = line.trim_end_matches('\\').trim();
        let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        (!word.is_empty()).then_some((number, word, rest.trim()))
    })
}

/// A space where a line went on on the next.
const JOINED: char = '\u{b}';

/// `bytes` as text, whatever isn't left as a mark, with lines carried on by a
/// `\` joined.
fn text_of(bytes: &[u8]) -> Cow<'_, str> {
    let text = String::from_utf8_lossy(bytes);
    if !text.contains("\\\n") && !text.contains("\\\r\n") {
        return text;
    }
    let mut whole = String::with_capacity(text.len());
    for line in text.lines() {
        // What's only said to people never goes on.
        match line.strip_suffix('\\').filter(|line| !line.contains('#')) {
            Some(line) => {
                whole.push_str(line);
                whole.push(JOINED);
            }
            None => {
                whole.push_str(line);
                whole.push('\n');
            }
        }
    }
    Cow::Owned(whole)
}

/// The names of the files `bytes` needs beside it: its material files.
pub(crate) fn needs(bytes: &[u8]) -> Vec<String> {
    lines(&text_of(bytes))
        .filter(|(_, word, _)| *word == "mtllib")
        .map(|(_, _, name)| plain(name))
        .collect()
}

/// The pictures a material file needs.
pub(crate) fn library_needs(bytes: &[u8]) -> Vec<String> {
    let text = text_of(bytes);
    let mut found: Vec<String> = lines(&text)
        .filter(|(_, word, _)| matches!(*word, "map_Kd" | "map_Ke" | "norm"))
        .map(|(_, _, rest)| picture_name(rest))
        .collect();
    found.sort();
    found.dedup();
    found
}

/// A picture's name in a material: the last on its line, after any settings.
fn picture_name(rest: &str) -> String {
    let mut left = rest;
    // Each setting is a word with a `-` before it and a few numbers or a word.
    while let Some(setting) = left.strip_prefix('-') {
        let mut words = setting.split_whitespace();
        let name = words.next().unwrap_or("");
        let most = match name {
            "o" | "s" | "t" => 3,
            "mm" => 2,
            _ => 1,
        };
        let mut after = setting[name.len()..].trim_start();
        for _ in 0..most {
            let word = after.split_whitespace().next().unwrap_or("");
            let is_number = word.parse::<f32>().is_ok();
            if most > 1 && !is_number {
                break;
            }
            after = after[word.len()..].trim_start();
        }
        if after.len() >= left.len() {
            break;
        }
        left = after;
    }
    plain(left)
}

/// Up to `N` numbers of a line: how many there were, and them.
fn numbers<const N: usize>(rest: &str) -> ([f32; N], usize) {
    let mut found = [0.0; N];
    let mut count = 0;
    for (at, word) in found.iter_mut().zip(rest.split_whitespace()) {
        let Ok(value) = word.parse::<f32>() else {
            break;
        };
        *at = value;
        count += 1;
    }
    (found, count)
}

/// The materials a file names, as they're read.
#[derive(Default)]
struct Materials {
    /// The model's, by name.
    known: HashMap<String, usize>,
    /// The files they're from, each read once.
    read: HashSet<String>,
    pictures: HashMap<String, Option<usize>>,
    /// Room left for pictures.
    left: u64,
}

/// Adds the materials of the file called `name`.
fn read_library(
    name: &str,
    files: &dyn Files,
    limits: &Limits,
    model: &mut Model,
    materials: &mut Materials,
) {
    let name = plain(name);
    if !materials.read.insert(name.clone()) {
        return;
    }
    let Materials {
        known,
        pictures,
        left,
        ..
    } = materials;
    let bytes = is_beside(&name)
        .then(|| files.read(&name, 16 << 20))
        .flatten();
    let Some(bytes) = bytes else {
        model
            .missing
            .push(format!("Its materials: the file {name} isn't beside it."));
        return;
    };
    let text = text_of(&bytes);
    let mut now: Option<usize> = None;
    for (_, word, rest) in lines(&text) {
        if word == "newmtl" {
            if model.materials.len() >= limits.materials {
                break;
            }
            now = Some(model.materials.len());
            known.insert(rest.to_string(), model.materials.len());
            model.materials.push(Material {
                name: rest.to_string(),
                ..Material::default()
            });
            continue;
        }
        let Some(now) = now else {
            continue;
        };
        let share = |v: f32| {
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        match word {
            "Kd" => {
                let ([r, g, b], _) = numbers::<3>(rest);
                let solid = model.materials[now].colour[3];
                model.materials[now].colour = [share(r), share(g), share(b), solid];
            }
            "Ke" => model.materials[now].glow = numbers::<3>(rest).0.map(share),
            "d" | "Tr" => {
                let ([v], count) = numbers::<1>(rest);
                if count == 1 {
                    let solid = share(if word == "d" { v } else { 1.0 - v });
                    model.materials[now].colour[3] = solid;
                    model.materials[now].is_clear = solid < 1.0;
                }
            }
            // How sharp its shine is, up to a thousand.
            "Ns" => {
                let ([sharp], count) = numbers::<1>(rest);
                if count == 1 && sharp >= 0.0 {
                    model.materials[now].rough = share((2.0 / (sharp + 2.0)).sqrt());
                }
            }
            "Pr" => model.materials[now].rough = share(numbers::<1>(rest).0[0]),
            "Pm" => model.materials[now].metal = share(numbers::<1>(rest).0[0]),
            "map_Kd" | "map_Ke" | "norm" => {
                let name = picture_name(rest);
                let which = *pictures.entry(name.clone()).or_insert_with(|| {
                    let read = is_beside(&name)
                        .then(|| files.read(&name, limits.file_bytes))
                        .flatten()
                        .ok_or_else(|| "it isn't beside it".to_string())
                        .and_then(|bytes| pictures::read(&bytes, limits, left));
                    match read {
                        Ok(picture) => {
                            model.pictures.push(picture);
                            Some(model.pictures.len() - 1)
                        }
                        Err(why) => {
                            model.missing.push(format!("The picture {name}: {why}."));
                            None
                        }
                    }
                });
                let material = &mut model.materials[now];
                if word == "map_Kd" {
                    // Programs often write black beside a picture.
                    if which.is_some() && material.colour[..3].iter().all(|v| *v < 0.01) {
                        material.colour[..3].fill(1.0);
                    }
                    material.picture = which;
                } else if word == "norm" {
                    material.bump_picture = which;
                } else {
                    material.glow_picture = which;
                }
            }
            _ => {}
        }
    }
}

/// A corner of a side as the file names it: its place, and where on the picture
/// it is and which way it faces if it says.
type Named = (u32, Option<u32>, Option<u32>);

/// One side's corner names.
fn named(word: &str, counts: [usize; 3]) -> Option<Named> {
    let mut parts = word.split('/');
    let mut one = |count: usize| -> Option<Option<u32>> {
        let Some(text) = parts.next().filter(|t| !t.is_empty()) else {
            return Some(None);
        };
        // From 1; under 0 it's from the last one there is so far.
        let n: i64 = text.parse().ok()?;
        let at = if n < 0 {
            i64::try_from(count).ok()? + n
        } else {
            n - 1
        };
        let is_there = usize::try_from(at).is_ok_and(|at| at < count);
        is_there.then(|| u32::try_from(at).ok())
    };
    let at = one(counts[0])??;
    Some((at, one(counts[1])?, one(counts[2])?))
}

/// The triangles of one material as they're gathered.
#[derive(Default)]
struct Gathered {
    corners: Vec<Named>,
    /// For each triangle, whether it's part of something smooth.
    smooth: Vec<bool>,
    /// Each of the file's pieces in it, by name, and its first triangle.
    pieces: Vec<(String, usize)>,
}

/// Reads the model in `bytes`.
pub(crate) fn read(bytes: &[u8], files: &dyn Files, limits: &Limits) -> Result<Model, Trouble> {
    let text = text_of(bytes);
    let mut model = Model::default();
    let mut own = Materials {
        left: limits.picture_bytes,
        ..Materials::default()
    };
    let mut parts: Vec<(usize, Gathered)> = Vec::new();
    // Which of those each material has.
    let mut part_of: HashMap<usize, usize> = HashMap::new();
    let (mut places, mut colours): (Vec<V3>, Vec<[u8; 4]>) = (Vec::new(), Vec::new());
    let (mut on, mut outs): (Vec<[f32; 2]>, Vec<V3>) = (Vec::new(), Vec::new());
    let mut part: Option<usize> = None;
    let mut piece = String::new();
    let mut plain_one: Option<usize> = None;
    let (mut is_smooth, mut triangles, mut has_lines) = (false, 0, false);
    for (line, word, rest) in lines(&text) {
        match word {
            "v" => {
                let (v, count) = numbers::<6>(rest);
                if count < 3 {
                    return Err(Trouble::new(format!(
                        "It's damaged: line {line} should have a corner's three numbers."
                    )));
                }
                places.push([v[0], v[1], v[2]]);
                let own = [v[3], v[4], v[5], 1.0];
                colours.push(if count == 6 {
                    own.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
                } else {
                    [255; 4]
                });
            }
            "vt" => {
                let ([u, v], _) = numbers::<2>(rest);
                let tidy = |n: f32| if n.is_finite() { n } else { 0.0 };
                // Counted up from the picture's foot.
                on.push([tidy(u), 1.0 - tidy(v)]);
            }
            "vn" => outs.push(numbers::<3>(rest).0),
            "s" => is_smooth = !matches!(rest, "off" | "0" | ""),
            "mtllib" => read_library(rest, files, limits, &mut model, &mut own),
            "usemtl" => {
                let material = *own.known.entry(rest.to_string()).or_insert_with(|| {
                    model.materials.push(Material {
                        name: rest.to_string(),
                        ..Material::default()
                    });
                    model.materials.len() - 1
                });
                part = Some(find_part(&mut parts, &mut part_of, material));
            }
            "f" => {
                let counts = [places.len(), on.len(), outs.len()];
                let side: Option<Vec<Named>> = rest
                    .split_whitespace()
                    .map(|word| named(word, counts))
                    .collect();
                let side = side.ok_or_else(|| {
                    Trouble::new(format!(
                        "It's damaged: line {line} speaks of a corner that isn't there."
                    ))
                })?;
                if side.len() < 3 {
                    continue;
                }
                triangles += side.len() - 2;
                if triangles > limits.triangles || 3 * triangles > 3 * limits.corners {
                    return Err(Trouble::too_many(limits));
                }
                let which = match part {
                    Some(part) => part,
                    None => {
                        let material = *plain_one.get_or_insert_with(|| {
                            model.materials.push(Material::default());
                            model.materials.len() - 1
                        });
                        let found = find_part(&mut parts, &mut part_of, material);
                        part = Some(found);
                        found
                    }
                };
                let gathered = &mut parts[which].1;
                if gathered
                    .pieces
                    .last()
                    .is_none_or(|(name, _)| *name != piece)
                {
                    let from = gathered.smooth.len();
                    gathered.pieces.push((piece.clone(), from));
                }
                for n in 1..side.len() - 1 {
                    gathered.corners.extend([side[0], side[n], side[n + 1]]);
                    gathered.smooth.push(is_smooth);
                }
            }
            "o" | "g" => piece = rest.to_string(),
            "l" | "p" => has_lines = true,
            _ => {}
        }
        if places.len() > limits.corners {
            return Err(Trouble::too_many(limits));
        }
    }
    if has_lines {
        model.left_out.push("Its points and lines.".into());
    }
    // The way each place faces, for what's smooth and doesn't say.
    let all: Vec<[u32; 3]> = parts
        .iter()
        .flat_map(|(_, g)| g.corners.chunks_exact(3))
        .map(|t| [t[0].0, t[1].0, t[2].0])
        .collect();
    let needs_smooth = parts.iter().any(|(_, g)| g.smooth.contains(&true));
    let round = if needs_smooth {
        smooth(&places, &all)
    } else {
        Vec::new()
    };
    for (material, gathered) in parts {
        let mut part = Part {
            material,
            ..Part::default()
        };
        // Corners alike are kept once, but for flat sides', each with its own
        // way.
        let mut made: HashMap<Named, u32> = HashMap::new();
        for (three, is_smooth) in gathered.corners.chunks_exact(3).zip(&gathered.smooth) {
            let at = |n: usize| places[three[n].0 as usize];
            let flat = cross(less(at(1), at(0)), less(at(2), at(0)));
            let mut corner = |named: Named| {
                let (at, where_on, out) = named;
                let own = out.map(|n| outs[n as usize]);
                let shared = own.is_some() || *is_smooth;
                if shared && let Some(n) = made.get(&named) {
                    return *n;
                }
                let out = own
                    .or_else(|| is_smooth.then(|| round.get(at as usize).copied())?)
                    .unwrap_or(flat);
                let on = where_on.map_or([0.0; 2], |n| on[n as usize]);
                let n = part.corners.len() as u32;
                part.corners
                    .push(ours(places[at as usize], out, on, colours[at as usize]));
                if shared {
                    made.insert(named, n);
                }
                n
            };
            let [a, b, c] = [corner(three[0]), corner(three[1]), corner(three[2])];
            // Turned over, as right and left change places.
            part.triangles.push([a, c, b]);
        }
        let all = part.triangles.len();
        model.parts.push(part);
        let ends = gathered.pieces.iter().skip(1).map(|(_, from)| *from);
        let ends = ends.chain([all]).collect::<Vec<_>>();
        for ((name, from), to) in gathered.pieces.into_iter().zip(ends) {
            model.pieces.push(Piece {
                name,
                part: model.parts.len() - 1,
                triangles: [from as u32, to as u32],
            });
        }
    }
    model.pieces.truncate(MOST_PIECES);
    model.finished()
}

/// Which of `parts` has `material`: a new one if none has.
fn find_part(
    parts: &mut Vec<(usize, Gathered)>,
    part_of: &mut HashMap<usize, usize>,
    material: usize,
) -> usize {
    *part_of.entry(material).or_insert_with(|| {
        parts.push((material, Gathered::default()));
        parts.len() - 1
    })
}
