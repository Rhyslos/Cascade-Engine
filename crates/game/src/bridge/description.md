# game/src/bridge

Between game code and the engine. Game code reaches the engine only through the calls listed in `CALLS` (`mod.rs`). Each area is one file holding its three sides together: its part of the library (`game.cas`), its Luau, and its Rust calls.

## Already here, use it

- **A new call for game code:** its area's file, `CALLS` in `mod.rs`, and a node for it in `flow/nodes.toml` (a test asks for one). `docs/game-code.md` follows in batches
- **A call for 3D games:** `space3.rs`, its words in `OF_ENTITY`, `OF_WORLD` or `OWN` there; what's kept of the flat library is in its lists
- **An entity from game code's number:** `context::on_entity` to read, `change_entity` to change, `move_entity` to place
- **Numbers that must be real:** `context::real`
- **An event told at the start of a tick:** `Told` on `Context::told` (`context.rs`)
- **A list of names as a state:** `library::options`
- **Running game code with its time limit:** `guard.start()` and `guard.end()` round every call that may run some
- **A plain problem from Luau:** `V.stop`; `E.named` for a state's option that mustn't be nothing

## The files

| File | What it's for |
| --- | --- |
| `mod.rs` | `Bridge`: loading, reloading and ticking game code, and what the editor asks of it. |
| `areas.rs` | Areas switched on, off and up, what's felt in them, and blasts. |
| `joints.rs` | Joints: joining, letting go, motors, limits, and how one is. |
| `bodies.rs` | Bodies: speed, knocks, pushes, what they touch, what never meets, gravity, and the events of the physics, which it steps once a tick. |
| `asking.rs` | Asking the world: sweeps, what's in a shape, the nearest place, a throw's path, and an entity's Trace. |
| `context.rs` | What game code works on during a tick, and the helpers every area's calls share. |
| `library.rs` | Game code's library, `game.cas`, put together from each area's part. |
| `host.rs` | The `engine` table and the Luau behind `entity`, put together from each area's part; which modules are on which entity. |
| `guard.rs` | Stopping game code that never ends. |
| `stops.rs` | A tick stopped half way, at a line or a mistake: its values, stepping, going on. |
| `clock.rs` | The game's time, and seeded random numbers. |
| `input.rs` | `Input` and the state `Action`, the mouse on game things, and rumble. |
| `entity.rs` | An entity's place, turn, size, mirroring and family. |
| `space3.rs` | Game code in a 3D level: the library made from the flat one (what's kept is listed at its top), and an entity's place, turn, body and character there. |
| `trails.rs` | A trail, turned on or off: `entity.trailOn`. |
| `lights.rs` | A light, lit or put out: `entity.lightOn`, `lightReach`, `lightColour`. |
| `looks.rs` | Looks and clips: tint, piece, clip, facing, frame events, and what hitboxes strike. |
| `drawing.rs` | Draw layers and order. |
| `tiles.rs` | A tile map's cells: tiles, tags and values. |
| `compiled.rs` | Game code compiled for a finished game, and run with no source. |
| `colliders.rs` | What blocks, moving against it, layers and line traces. |
| `zones.rs` | Trigger zones: who came in and went out. |
| `character.rs` | The ready-made character. |
| `projectiles.rs` | Projectiles: what they hit. |
| `paths.rs` | Following a path. |
| `camera.rs` | What the player sees and feels: shaking, panning, zooming, flashing, fading, slow motion, and hearing a camera change area. |
| `bones.rs` | A skeleton's bones, turned and read. |
| `build.rs` | What this build of the game has, as its export gives it: `Build.has(Feature.Demo)`. |
| `texts.rs` | Text in the world. |
| `tags.rs` | Tags, and finding entities by them. |
| `things.rs` | `World`: making and removing entities, components on them, changing level and saving games. |
| `moments.rs` | Moments, played at a place or on an entity. |
| `menus.rs` | The button of a menu the keys or gamepad are on, moved and pressed. |
| `typing.rs` | The text box a player is typing in, and its words once they're kept. |
| `holding.rs` | Holding the game still. |
| `routes.rs` | Walking to a place: `entity.walkTo`, `Arrived`. |
| `screens.rs` | Showing screens and setting what's on them. |
| `dialogue.rs` | Conversations. |
| `language.rs` | The game's words in the player's language. |
| `settings.rs` | The player's settings, kept between runs. |
| `flows.rs` | Which of a flow's lines run, for its page to light up. |
| `sounds.rs` | Sounds and music, asked for. |
| `particles.rs` | Effects, asked for. |
