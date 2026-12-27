# app

Two programs. `cascade-player.exe` plays a game on its own, with none of the editor in it. The other is the Cascade Engine program, `cascade-engine.exe`. It opens the launcher, a small window which keeps it up to date and makes and opens projects; opening one starts the editor as a copy of the program of its own and closes the launcher; the editor is laid out as the project lead's design: one bar across the top, the Level and Properties slots either side of the middle, the bottom panel under it, and a status bar.

| File or folder | What it's for |
| --- | --- |
| `Cargo.toml` | The crate's settings; its programs are `cascade-engine` and `cascade-player`. Among its libraries, `jiff` reads the computer's clock in its own time zone, for the Console's times. |
| `build.rs` | Builds the logo into the Windows program files, and the sample games into every one. |
| `src/` | The code: see its `description.md`. |
| `assets/` | Files built into the program: see its `description.md`. |
