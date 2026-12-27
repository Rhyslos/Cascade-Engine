//! Numbers in files written short: the shortest decimal that reads back as
//! the same `f32`, so a file shows `0.1`, not `0.10000000149011612`. For a
//! field: `#[serde(with = "crate::short")]`; and layers as a list of their
//! numbers: `#[serde(with = "crate::short::layers")]`.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// What can be written short: a number, or a few in a row.
pub trait Short: Sized {
    /// As it's written.
    type Written: Serialize + for<'a> Deserialize<'a>;
    /// It as it's written.
    fn written(&self) -> Self::Written;
    /// It back from how it's written.
    fn read(written: Self::Written) -> Self;
}

impl Short for f32 {
    type Written = f64;
    fn written(&self) -> f64 {
        format!("{self}").parse().unwrap_or(0.0)
    }
    fn read(written: f64) -> Self {
        written as f32
    }
}

impl Short for [f32; 2] {
    type Written = [f64; 2];
    fn written(&self) -> [f64; 2] {
        [self[0].written(), self[1].written()]
    }
    fn read(written: [f64; 2]) -> Self {
        written.map(|v| v as f32)
    }
}

impl Short for [f32; 3] {
    type Written = [f64; 3];
    fn written(&self) -> [f64; 3] {
        [0, 1, 2].map(|n: usize| self[n].written())
    }
    fn read(written: [f64; 3]) -> Self {
        written.map(|v| v as f32)
    }
}

impl Short for [f32; 4] {
    type Written = [f64; 4];
    fn written(&self) -> [f64; 4] {
        [0, 1, 2, 3].map(|n: usize| self[n].written())
    }
    fn read(written: [f64; 4]) -> Self {
        written.map(|v| v as f32)
    }
}

impl<T: Short> Short for Option<T> {
    type Written = Option<T::Written>;
    fn written(&self) -> Self::Written {
        self.as_ref().map(Short::written)
    }
    fn read(written: Self::Written) -> Self {
        written.map(T::read)
    }
}

impl<T: Short> Short for Vec<T> {
    type Written = Vec<T::Written>;
    fn written(&self) -> Self::Written {
        self.iter().map(Short::written).collect()
    }
    fn read(written: Self::Written) -> Self {
        written.into_iter().map(T::read).collect()
    }
}

/// Writes `value` short.
pub fn serialize<T: Short, S: Serializer>(value: &T, to: S) -> Result<S::Ok, S::Error> {
    value.written().serialize(to)
}

/// Reads a value written short.
pub fn deserialize<'a, T: Short, D: Deserializer<'a>>(from: D) -> Result<T, D::Error> {
    T::Written::deserialize(from).map(T::read)
}

/// Layers, one bit each, as a list of their numbers from 1.
pub mod layers {
    use super::{Deserialize, Deserializer, Serialize, Serializer};
    use crate::colliders::LAYERS;

    /// Writes `layers` as their numbers.
    pub fn serialize<S: Serializer>(layers: &u16, to: S) -> Result<S::Ok, S::Error> {
        let on = (0..LAYERS).filter(|bit| layers & (1 << bit) != 0);
        let numbers: Vec<i64> = on.map(|bit| i64::from(bit) + 1).collect();
        numbers.serialize(to)
    }

    /// Reads layers written as their numbers.
    pub fn deserialize<'a, D: Deserializer<'a>>(from: D) -> Result<u16, D::Error> {
        let mut layers = 0;
        for number in Vec::<i64>::deserialize(from)? {
            if !(1..=i64::from(LAYERS)).contains(&number) {
                return Err(serde::de::Error::custom(format!(
                    "there's no layer {number}: they go from 1 to {LAYERS}"
                )));
            }
            layers |= 1 << (number - 1);
        }
        Ok(layers)
    }
}
