# installer

| File | What it's for |
| --- | --- |
| `setup.iss` | The Windows installer's script, built with Inno Setup on every merge into main. It installs for the current user only, and leaves `installed.txt` beside the program so it knows it may update itself. The program's name comes from `crates/app/src/branding.rs`. |
