//! A picture's `.rip` file: a small JSON file beside it, written by a pixel
//! art app, saying how to show the picture pulled apart in named parts. Only
//! the sprite sheet's page reads it (`editor/sheet_board.rs`); the picture
//! and everything kept about it stay in the picture's own pixels.

use serde::Deserialize;

/// The file's ending, in place of the picture's.
pub(crate) const EXTENSION: &str = "rip";

const KIND: &str = "ripped sheet";
const VERSION: u64 = 2;
const MAX_BYTES: usize = 4 << 20;
const MOST_PARTS: usize = 4096;
/// The furthest a part is shown from the view's corner, in pixels.
const FURTHEST: u32 = 1 << 17;

/// One named part: its box in the picture, and where its top left corner
/// is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Part {
    pub(crate) name: String,
    /// Left, top, width, height, in the picture's pixels.
    pub(crate) area: [u32; 4],
    pub(crate) at: [u32; 2],
}

/// How a picture is shown pulled apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Rip {
    /// The whole view's size, in pixels.
    pub(crate) size: [u32; 2],
    /// The room above each part for its name.
    pub(crate) label: u32,
    pub(crate) parts: Vec<Part>,
}

#[derive(Deserialize)]
struct Head {
    kind: String,
    version: u64,
}

#[derive(Deserialize)]
struct Body {
    width: u32,
    height: u32,
    view: View,
    parts: Vec<Written>,
}

#[derive(Deserialize)]
struct View {
    width: u32,
    height: u32,
    label: u32,
}

#[derive(Deserialize)]
struct Written {
    name: String,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    view_x: u32,
    view_y: u32,
}

/// The file beside the picture at `picture`, for a picture `size` pixels.
pub(crate) fn beside(picture: &std::path::Path, size: [u32; 2]) -> Result<Rip, String> {
    let path = picture.with_extension(EXTENSION);
    let text = crate::files::read_text(&path, MAX_BYTES).map_err(|e| e.to_string())?;
    read(&text, size)
}

/// The view in `text`, for a picture `size` pixels, or why it can't be used.
pub(crate) fn read(text: &str, size: [u32; 2]) -> Result<Rip, String> {
    let broken = |e: serde_json::Error| format!("it isn't written as it should be ({e})");
    let head: Head = serde_json::from_str(text).map_err(broken)?;
    if head.kind != KIND {
        return Err(format!("it's a \"{}\", not a \"{KIND}\"", head.kind));
    }
    if head.version != VERSION {
        return Err(format!(
            "it's version {}, and Cascade reads version {VERSION}",
            head.version
        ));
    }
    let body: Body = serde_json::from_str(text).map_err(broken)?;
    if [body.width, body.height] != size {
        return Err(format!(
            "it's for a picture of {} × {} pixels, and this one is {} × {}: export them together again",
            body.width, body.height, size[0], size[1]
        ));
    }
    if body.parts.is_empty() {
        return Err("it has no parts".to_string());
    }
    if body.parts.len() > MOST_PARTS {
        return Err(format!("it has more than {MOST_PARTS} parts"));
    }
    let inside = |at: u32, long: u32, most: u32| {
        long > 0 && at.checked_add(long).is_some_and(|end| end <= most)
    };
    // Room for every part, even where the file's own size falls short.
    let mut view = [body.view.width, body.view.height].map(|v| v.clamp(1, 2 * FURTHEST));
    let mut parts = Vec::with_capacity(body.parts.len());
    for part in body.parts {
        if !inside(part.x, part.w, size[0]) || !inside(part.y, part.h, size[1]) {
            return Err(format!(
                "its part {} has no size, or reaches outside the picture",
                part.name
            ));
        }
        if part.view_x > FURTHEST || part.view_y > FURTHEST {
            return Err(format!("its part {} is shown too far away", part.name));
        }
        view[0] = view[0].max(part.view_x + part.w);
        view[1] = view[1].max(part.view_y + part.h);
        parts.push(Part {
            name: part.name,
            area: [part.x, part.y, part.w, part.h],
            at: [part.view_x, part.view_y],
        });
    }
    Ok(Rip {
        size: view,
        label: body.view.label.min(FURTHEST),
        parts,
    })
}

#[cfg(test)]
#[path = "rip_tests.rs"]
mod tests;
