//! 3D models read from files: glTF (`.glb`, `.gltf`) and OBJ (`.obj` with its
//! `.mtl`), made into triangles, materials and pictures ready to draw.
//!
//! A file may be damaged or made to do harm, so every count and size is
//! checked against [`Limits`] before anything big is made, only ordinary files
//! beside the model are read, and what can't be read is said in words.
//!
//! What comes out is in the engine's own ways: right is x, up is y and forward
//! is z, a unit a metre, and a triangle's corners go clockwise seen from
//! outside.

mod animation;
mod beside;
mod gltf_file;
mod model;
mod obj_file;
mod pictures;
mod portrait;
mod shell;
mod skeleton;

pub use animation::{Animation, Between, Moves, Track};
pub use beside::{Files, Folder, NoFiles};
pub use model::{Corner, Limits, Material, Model, Part, Picture, Piece, Trouble};
pub use portrait::portrait;
pub use shell::{Met, Shell};
pub use skeleton::{
    Bone, Hook, Hung, Pose, Rows, STRAIGHT, Skeleton, Spin, Stand, after, put, turned,
};

/// The endings of the files that are models.
pub const EXTENSIONS: [&str; 3] = ["glb", "gltf", "obj"];

/// Whether a file with this ending is a model.
pub fn is_model(extension: &str) -> bool {
    EXTENSIONS.iter().any(|e| extension.eq_ignore_ascii_case(e))
}

/// Reads the model in `bytes`, whose file ends in `extension`. `files` finds
/// what it needs beside it.
pub fn read(
    bytes: &[u8],
    extension: &str,
    files: &dyn Files,
    limits: &Limits,
) -> Result<Model, Trouble> {
    if bytes.len() as u64 > limits.file_bytes {
        return Err(Trouble::too_big(bytes.len() as u64, limits));
    }
    // Whatever a damaged file makes a reader do, the program goes on.
    let reading = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if extension.eq_ignore_ascii_case("obj") {
            obj_file::read(bytes, files, limits)
        } else {
            gltf_file::read(bytes, files, limits)
        }
    }));
    reading.unwrap_or_else(|_| Err(Trouble::new("It's damaged: part of it couldn't be read.")))
}

/// The files beside it that the model in `bytes` needs, as it names them: what
/// to bring along with it.
pub fn needs(bytes: &[u8], extension: &str) -> Vec<String> {
    let found = std::panic::catch_unwind(|| {
        if extension.eq_ignore_ascii_case("obj") {
            obj_file::needs(bytes)
        } else {
            gltf_file::needs(bytes)
        }
    });
    let mut found = found.unwrap_or_default();
    found.retain(|name| beside::is_beside(name));
    found.sort();
    found.dedup();
    found
}

/// The files a material library (`.mtl`) needs.
pub fn library_needs(bytes: &[u8]) -> Vec<String> {
    let mut found = obj_file::library_needs(bytes);
    found.retain(|name| beside::is_beside(name));
    found
}

#[cfg(test)]
mod tests;
