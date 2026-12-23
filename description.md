# The top of the repo

| File | What it's for |
| --- | --- |
| `README.md` | The front page: what Cascade is, in a few lines. |
| `PLAN.md` | The plan: the games Cascade is for, how work is done, the order of features, and the Cas language. |
| `CLAUDE.md` | The rules for working on Cascade, read before every change. |
| `description.md` | This file: what's in this folder. Every folder has one, kept up to date. |
| `LICENSE` | The MIT licence: anyone may use, change and share Cascade, keeping the copyright line. |
| `Cargo.toml`, `Cargo.lock` | The workspace: its crates, the libraries they use (one version of each, written in the lock file), and the rules every crate's code is checked against. |
| `.gitignore` | What Git leaves out: the build output in `target/`. |
| `.cargo/` | Cargo's settings for building the engine (`config.toml`): Luau, which runs game code, built without its internal self-checks (`LUAU_CXXFLAGS = "-DNDEBUG"`), which would make game code about 1.4 to 1.5 times slower. Cargo reads only the settings of the program it builds, so the engine keeps its own copy of Cas's. |
| `rust-toolchain.toml` | The version of Rust everyone builds with. |
| `clippy.toml` | Lets tests stop loudly on a failure, which the code itself may not. |
| `about.toml` | Which licences Cascade's libraries may have, for the notices the build writes. |
| `branding/` | Cascade's logo, and the picture and icon made from it. |
| `crates/` | Cascade's code, one crate for each job. |
| `patches/` | Small permissive stand-ins for libraries Cascade's libraries need but whose licence isn't allowed: see its `description.md`. |
| `installer/` | The Windows installer's script. |
| `licenses/` | Licences of what Cascade ships besides its own code. |
| `.github/` | GitHub's automatic checks and builds. |
| `samples/` | Small games made with Cascade's own tools, each played through by a test: the proof of a roadmap milestone, and examples to learn from. |
| `tools/` | Programs used while making Cascade: the user guide's builder, and the script that takes its pictures. |
| `docs/` | The manual, and notes about building Cascade: the roadmap, game code's library, choices to review, tools without a UI yet, where parts come from in the earlier engine, and the scale numbers. |
