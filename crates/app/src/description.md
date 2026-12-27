# app/src

The program: the launcher, the editor's window, and what both stand on.

## Already here, use it

- **Reading a file:** `files::read_text`, `read_bytes`: always with a limit
- **Writing a file:** `files::write_whole`: beside the old one, then swapped in
- **The project's files and their IDs:** `library::Library`; `Library::valid_name` rules for names
- **The project's settings:** `project::ProjectFile`
- **Checking game code:** `code::check`; `code::Checker` on a thread of its own
- **A game with no editor round it:** `Editor::alone` and `alone_frame`
- **What a level draws:** `level_sprites::sprites`
- **Whether a file is there, in a pack too:** `files::is_file`
- **A graphics card that works:** `graphics::find`; its settings in `graphics::Settings`
- **Making a finished game:** `export::Ready::open`, then `export::make`
- **A finished game's files and code:** `shipped::Shipped`
- **Where a game's saves go:** `about::saves_home` and `About::saves_under`
- **Writing in a game's log:** `log::say`

## The files

| File | What it's for |
| --- | --- |
| `lib.rs` | What the two programs share, and starting each: the launcher, the editor or the command line; or the player. |
| `main.rs`, `player_main.rs` | The two programs, a line each: the engine, and the player. |
| `player.rs` | What the player was asked to play, starting it, and where its program is. |
| `player_window.rs` | The player's window: a game and nothing else, its frames and their pace, and a lost graphics card taken up again. |
| `window_settings.rs` | What a project says of its game's window (how it opens, what it does when another is in front, what's shown as it starts), and where the player left it. |
| `input_settings.rs` | What a project says of its gamepad and its mouse, but for the actions. |
| `about.rs` | Who made a game, and the folder its players' saves are in. |
| `log.rs` | What a game writes down as it's played: its latest logs, and a report when it crashes. |
| `export/` | Making a finished game of a project. |
| `shipped.rs` | A finished game as the player has it: its pack open, its code, and what it knows of itself. |
| `pictures.rs` | Pictures as a finished game keeps them: alone without their see-through edges, or many on a sheet. |
| `one_copy.rs` | One copy of a game at a time: a second brings the first to the front. |
| `loading_picture.rs` | What a game's window shows while the game loads. |
| `graphics.rs` | The ways a game can be drawn (DirectX 12, Vulkan, OpenGL, no card at all): the project's settings for them, finding one that works, and remembering what didn't. |
| `branding.rs` | The program's name and everything spelled from it: the only place it's written. |
| `command_line.rs` | Checking and playing a project with no window (`--check-project`, `--play`), and exporting it (`--export`). |
| `launcher.rs` | The launcher's window: its column of pages and the page in front. |
| `launcher_samples.rs` | The launcher's Samples page: the games that come with Cascade; a click opens your own copy of one. |
| `samples.rs` | The sample games that come inside the program (built in by `build.rs`), each told of in a sentence, and copying one to a folder. |
| `launcher_projects.rs` | The launcher's Projects page: recent projects, New project and Open. |
| `updates.rs` | Offering a newer build and installing it, on the launcher. |
| `editor_window.rs` | The editor's window: what it opens on, and asking before it closes. |
| `editor` | The editor itself. |
| `ui` | The look and the shared interface parts. |
| `code.rs` | The game's code read and checked, the modules it offers as components, and putting them on entities as a game starts. |
| `outside.rs` | Leaves the engine's library in a project's hidden `.cas-host` folder, so Ledger checks its code as the engine does. |
| `project.rs` | The project file (`.cge`): its settings, making, opening, renaming and deleting a project, and the recent ones. |
| `library.rs` | A project's folder: every file with its kind and an ID that survives renames, and what changed since the last look. |
| `model_needs.rs` | Which files a 3D model needs beside it, for importing and exporting. |
| `level_file.rs` | Level and saved entity files on disk, and the computer's Open and Save windows. |
| `level_sprites.rs` | Turning a level into the sprites that draw it, and the box each entity is seen in. |
| `rip.rs` | A picture's `.rip` file: its named parts and where to show them. |
| `sheet.rs` | The sprite sheet file (`.csheet`): pieces, folders and animations. Its page is in `editor/`. |
| `files.rs` | Reading files with a limit, and writing them safely. |
| `gamepad.rs` | The first connected gamepad: read, and made to rumble. |
| `guide.rs` | Opens the user guide in the browser. |
| `old_endings.rs` | Renames an old project's files to today's endings as it opens. |
| `scene.rs` | The test scene the editor shows with no project. |
| `scene.cas` | The test scene's game code. |
| `walkers.ctable` | The test scene's data table. |
| `scale_tests.rs` | The scale check: timed tests at the sizes Cascade is built towards. Run by hand (`docs/scale.md`). |
| `descriptions_tests.rs` | Checks every `description.md` against its folder. |

A file ending `_tests.rs` holds the tests of the file it's named after, and isn't listed.
