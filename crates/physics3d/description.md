# physics3d

Cascade's own 3D physics: bodies that fall, stack, roll and tumble. It knows nothing of entities, levels or Cas, and goes the same way on every computer. What's likely to grow is made of parts with one way in ([the plan](../../docs/physics-3d-plan.md)).

| File | What it's for |
| --- | --- |
| `src/` | The code (`src/description.md`). |
| `Cargo.toml` | The crate's own settings and what it uses. |
| `clippy.toml` | What its code may not use: whatever differs from one computer to the next, such as the computer's own sines and unordered maps. |
