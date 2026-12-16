# installer

| File | What it's for |
| --- | --- |
| `setup.iss` | The Windows installer's script, built with Inno Setup by the build workflow on every merge into main. It installs for the current user only (no administrator needed), adds a Start menu entry and an uninstall entry, and leaves `installed.txt` beside the program so it knows it may update itself. It also removes the program and shortcuts left by a copy installed before the program was renamed from Cas to Cascade Engine. The program's name isn't written here: the workflow passes it in from `crates/app/src/branding.rs`. |
