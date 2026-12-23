//! Palettes: named sets of colours a look is drawn in, in place of its
//! picture's own (a red slime, a frozen knight). The project keeps them;
//! a look names one.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The most palettes a project has.
pub const MOST_PALETTES: usize = 200;
/// The most colours one palette changes.
pub const MOST_SWAPS: usize = 256;

/// A colour without see-through: red, green, blue.
pub type Rgb = [u8; 3];

/// A palette.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Palette {
    /// Its name, one game code can use.
    pub name: String,
    /// What it changes, each colour once; a colour not here stays as the picture has it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub swaps: Vec<Swap>,
}

/// One colour changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "[Hex; 2]", into = "[Hex; 2]")]
pub struct Swap {
    /// As the picture has it.
    pub from: Rgb,
    /// As it's drawn.
    pub to: Rgb,
}

/// A colour as written: `#RRGGBB`.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
struct Hex(Rgb);

impl From<Hex> for String {
    fn from(Hex([r, g, b]): Hex) -> Self {
        format!("#{r:02X}{g:02X}{b:02X}")
    }
}

impl TryFrom<String> for Hex {
    type Error = String;
    fn try_from(text: String) -> Result<Self, String> {
        text.strip_prefix('#')
            .filter(|digits| digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|digits| u32::from_str_radix(digits, 16).ok())
            .map(|n| {
                let [_, r, g, b] = n.to_be_bytes();
                Self([r, g, b])
            })
            .ok_or_else(|| format!("{text} isn't a colour: write it like #59A1E0"))
    }
}

impl From<[Hex; 2]> for Swap {
    fn from([from, to]: [Hex; 2]) -> Self {
        Self {
            from: from.0,
            to: to.0,
        }
    }
}

impl From<Swap> for [Hex; 2] {
    fn from(swap: Swap) -> Self {
        [Hex(swap.from), Hex(swap.to)]
    }
}

impl Palette {
    /// What `from` becomes, itself when the palette doesn't change it.
    pub fn becomes(&self, from: Rgb) -> Rgb {
        self.swaps
            .iter()
            .find(|s| s.from == from)
            .map_or(from, |s| s.to)
    }

    /// Makes `from` become `to`; the same colour takes it off the list.
    pub fn set(&mut self, from: Rgb, to: Rgb) {
        if from == to {
            self.swaps.retain(|s| s.from != from);
        } else if let Some(swap) = self.swaps.iter_mut().find(|s| s.from == from) {
            swap.to = to;
        } else if self.swaps.len() < MOST_SWAPS {
            self.swaps.push(Swap { from, to });
        }
    }

    /// Recolours a picture's `pixels` (red, green, blue, see-through
    /// bytes): each colour it changes, exactly that colour, its
    /// see-through kept.
    pub fn recolour(&self, pixels: &mut [u8]) {
        let to: HashMap<Rgb, Rgb> = self.swaps.iter().map(|s| (s.from, s.to)).collect();
        if to.is_empty() {
            return;
        }
        for pixel in pixels.chunks_exact_mut(4) {
            if let Some(now) = to.get(&[pixel[0], pixel[1], pixel[2]]) {
                pixel[..3].copy_from_slice(now);
            }
        }
    }
}

/// The colours a picture's `pixels` are drawn in, the most used first, those
/// as much used in order of the colour; wholly see-through ones left out.
pub fn colours_of(pixels: &[u8]) -> Vec<Rgb> {
    let mut used: HashMap<Rgb, usize> = HashMap::new();
    for pixel in pixels.chunks_exact(4).filter(|p| p[3] > 0) {
        *used.entry([pixel[0], pixel[1], pixel[2]]).or_default() += 1;
    }
    let mut found: Vec<(Rgb, usize)> = used.into_iter().collect();
    found.sort_unstable_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    found.into_iter().map(|(colour, _)| colour).collect()
}

#[cfg(test)]
#[path = "palettes_tests.rs"]
mod tests;
