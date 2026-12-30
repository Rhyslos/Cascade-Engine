# models/src

## Already here, use it

- **How a model stands in an animation:** `Animation::put` (`animation.rs`), `Skeleton::hung` (`skeleton.rs`)
- **Reading a model:** `read` (`lib.rs`), with `Folder` for the files beside it
- **Writing a model the engine made:** `write_glb` (`writing.rs`)
- **What a line through a model meets:** `Shell` (`shell.rs`)
- **A small picture of a model:** `portrait` (`portrait.rs`)
- **Which other files a model needs, to bring along:** `needs` and `library_needs` (`lib.rs`)

## The files

| File | What it's for |
| --- | --- |
| `lib.rs` | What the crate offers, and which endings are models. |
| `model.rs` | A model as it comes out, the limits it's held to, and why one can't be read. |
| `skeleton.rs` | A model's bones, how each stands on the one it's on, what hangs on them, and where that all is in a pose. |
| `animation.rs` | How a model's bones move over time, and how they stand at any moment of it. |
| `gltf_file.rs` | glTF: `.glb`, and `.gltf` with its files. Shapes put where the scene has them, hung on their bones as they stand. |
| `obj_file.rs` | OBJ, and the materials in its `.mtl`. |
| `writing.rs` | Writing a model as a `.glb` file. |
| `pictures.rs` | A model's pictures: PNG and JPEG, made smaller if they're too big. |
| `shell.rs` | A model's triangles in a tree of boxes, for asking what a line meets. |
| `portrait.rs` | A small picture of a model for a list of files, with no graphics card. |
| `beside.rs` | Which files beside a model may be read. |
| `tests.rs` | Small models of each kind, and thousands of damaged ones. |
