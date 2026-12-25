# sound

Sound for Cascade: Kira plays and mixes, and this crate wraps it so nothing else sees Kira's types. It reads WAV (through `hound`) and Ogg Vorbis (through `lewton`) itself, within limits, so every file is read as if it were damaged or hostile, and the editor never crashes on one. Remade from the earlier engine's sound crate, keeping only what Cascade needs: sounds made from recordings or a few numbers, two groups (Music and Sounds), and no buses or reverb.

Sound never changes the game: nothing here reads or writes game state.

| File or folder | What it's for |
| --- | --- |
| `Cargo.toml` | The crate's settings and the libraries it uses: Kira for the sound card, without its own file readers; `hound`, `lewton` and `ogg` to read files; `vorbis_rs` to write smaller ones. Kira's one copyleft library is stood in for (`patches/`). |
| `src/` | The code: see its `description.md`. |
| `tests/` | Small sound files the tests read (`tests/data/`): good Ogg Vorbis tones and silence at several rates and channel counts, one of four pages for moving about in, and damaged ones fuzzing found in the earlier engine (headers claiming far more than they hold, a chained Ogg, a second stream behind a stray byte), each refused. |
