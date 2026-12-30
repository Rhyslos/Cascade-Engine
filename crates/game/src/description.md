# game/src

The running game, apart from the editor and from drawing: everything a game needs to run, so the same game plays the same way every time.

## Already here, use it

- **Everything in a level:** `World` (`world.rs`): `get`, `get_mut`, `spawn`, `despawn`, `set_parent`. Move things with `place_mut`; change running state with `state_mut`
- **Entities with a kind of part, or a tag:** `World::having(Kind::…)` and `World::tagged`, never a walk of the whole level; whether there are any, `World::has_any`
- **What's changed since last asked:** `World::take_changed`
- **What blocks, or is near:** `World::blocks_in`, `World::ray`; the grid behind them is `grid.rs`
- **What a line, a circle, a box or a whole entity meets, what's in a shape, the nearest place, room to stand:** `World::sweep_all`, `sweep_entity`, `within_shape`, `nearest_on`, `free_place` (`asking.rs`); in 3D `sweep3`, `line_all3`, `within_shape3`, `nearest3`, `free_place3`, `blast3` (`asking3.rs`)
- **A body's speed, knocks and what it touches:** `World::set_speed`, `knock`, `touching`, `contacts` (`body_calls.rs`)
- **Moving against what blocks:** `World::move_by`, by the project's movement (`mover.rs` or `moving.rs`)
- **A way round what blocks:** `World::find_way`
- **Boxes and points as something stands:** `Transform::then` and `into_local`; `grid::around`, `grid::meet`, `colliders::box_area`
- **Places, turns and what a line meets in a 3D level:** `World::place3`, `put3`, `met3`, `below3`, `box3`, and `Turn3` (`in3d.rs`)
- **A model as solids:** `Shell3::cut`, or `cut_soon` where nothing may wait for it (`in3d.rs`); a whole level's before it begins, `World::ready_solids3` (`bodies3.rs`)
- **A line that bends smoothly, and a place so far along it:** `Line3::stops`, `place_at` (`lines3.rs`); what lies along it, made once, `Line3::laid`
- **Whether something in 3D is just as it was, without working it out:** `World::stamp3` (`in3d.rs`)
- **Where a 3D model's bones are, to be drawn or asked:** `World::bones_of3`, `bone_place3` (`moves3.rs`)
- **How full a tank or a ship's hold is, and what runs through a hole:** `World::tank3`, `runs3`, `joins3` (`tanks3.rs`)
- **How high the water is, waves and all:** `World::water3` over a place, `World::sea3` for all of one's surface (`areas3.rs`)
- **Starting a level:** `World::start_level`, `World::start_saved`
- **The games saved in a folder:** `saves::saved_in`, `saves::saved_on`, `saves::delete`
- **Undo:** `History`
- **A number written short in a file:** `#[serde(with = "crate::short")]`, and layers `crate::short::layers`
- **What something is like to touch, its material counted:** `World::felt_at`, `Materials::felt` (`materials.rs`); what's under someone's feet, `World::ground_material`
- **Writing a file:** `files::write_whole`
- **A name not taken:** `names::free` and its kin
- **Random numbers:** `Random`: seeded, never the computer's
- **What a moment does at each time:** `Moment::feel` (`moments.rs`); given to the view with `World::feel` (`cameras.rs`)
- **An effect's particles:** `Playing::step_with` (`effects.rs`), which meets the ground it's given
- **Which placed sounds are heard:** `World::sounds_heard` (`placed_sounds.rs`)

## The files

| File | What it's for |
| --- | --- |
| `lib.rs` | What the crate offers. |
| `visiting.rs` | Someone going from one level to another, taking the place that's kept for them there. |
| `world.rs` | Entities, their places and families. Open it to give entities a new part. |
| `starting.rs` | What a level is given as the game begins in it. |
| `grid.rs` | The grid of what's where, kept current as things move. |
| `kinds.rs` | Lists of the entities with each kind of part, each tag, and those changed. Open it for a new kind. |
| `clock.rs` | Ticks: fixed steps, whatever the screen does. |
| `random.rs` | Seeded random numbers. |
| `history.rs` | Undo and redo of a level. |
| `level.rs` | Levels as text: writing and reading every part of an entity. |
| `routes.rs` | Someone walking to a place, by a way found round what blocks. |
| `saves.rs` | Saved games as text, and the saves folder: which are there, when each was saved, deleting one. |
| `files.rs` | Writing a file so it's never left half written. |
| `code.rs` | Components written in code: a project's modules and the values chosen for their fields. |
| `flow` | Cascade Flow: game code made by joining nodes, turned into Cas. Open it for a new node. |
| `links.rs` | Events linked to methods in the editor. |
| `copies.rs` | Entities that are copies of a saved entity's file. |
| `bridge` | What game code calls the engine through. |
| `in3d.rs` | An entity in a 3D level: its place, turn and size, its shape or model, the sun and sky, a camera, and what a line through the level meets. |
| `input.rs` | Named actions, and the keys, mouse and gamepad behind them. |
| `input_script.rs` | Playing a game with a script of input. |
| `pointing.rs` | What the mouse points at in the world. |
| `colliders.rs` | What blocks: boxes, circles, pills, freeform shapes, tiles and lines, their outlines for showing them, and what they're like to touch. |
| `body.rs` | The Body part: what makes an entity fall, stack, roll and be knocked about, and what's wrong with its settings. |
| `blocks3.rs` | Blocks in a 3D level: how a cut and pulled shape is kept, what each face wears, and it as solids. |
| `bodies.rs` | The game's side of the physics (`crates/physics`): tells it about bodies, colliders and ground, steps it, and writes back where everything went and what happened. |
| `shown3.rs` | What the 3D physics is up to, for showing: the lines of everything solid, where things touch, and in words why a character does what it does. |
| `solid3.rs` | The Collider and Body parts in a 3D level, and what's wrong with their settings. |
| `areas3.rs` | An area in a 3D level: a room with water, wind, a gravity of its own, a pull or thick air in it, and who is inside it. |
| `bodies3.rs` | The level's side of the 3D physics (`crates/physics3d`): tells it about bodies, colliders and what's in them, steps it, and writes back where everything went. |
| `body_calls3.rs` | What game code asks of bodies and characters in a 3D level: speed, knocks, rest, what they touch and stand on. |
| `body_ground.rs` | A tile map's edges traced as ground for bodies, so nothing trips where two tiles meet. |
| `moving.rs` | Legacy movement: moving against upright boxes, tiles and lines, as before there were bodies. Kept to the last bit. |
| `sways3.rs` | Bones of a 3D model that sway: hair, tails, a lantern. Each a spring that hangs and keeps out of its own body, without the physics. |
| `tanks3.rs` | Water in a 3D level that's only so much: tanks, baths and ships' holds, and how it runs between them and the sea through what's open. |
| `areas.rs` | Zones that move what's in them, for bodies and characters; gusts; and blasts. |
| `breaking.rs` | Things broken into bits that wear their part of the picture; tiles broken out of their map, and what's left hanging coming down. |
| `breaking3.rs` | Breaking in 3D: shapes and models shattered or sliced into bodies of their own, or only what's near a hit knocked out, the rest standing while it's held. |
| `broken3.rs` | What a broken bit is in 3D, its solids and the cuts that made it, and how it looks: a model cut down to it, closed where it broke. |
| `carrying.rs` | Carrying, dropping and tossing things, and pulling a body to the mouse. |
| `states3.rs` | Pages of states as files (`.cstates`): what a 3D model plays in each, the arrows between them, and going by them. |
| `strikes3.rs` | What a 3D model's animation strikes: a blade from a bone, swept from tick to tick. |
| `strands.rs` | Ropes, grass and capes for looks alone, bent by the wind and by what passes. |
| `ripples.rs` | The surface of water, rippling, for looks alone. |
| `limbs3.rs` | Which bones of a 3D model go limp as one, how big each part is from its skin, and how it bends: elbows, knees, shoulders, necks. |
| `look_files.rs` | Look files (`.clook`): how a 3D level's picture is finished, the ready-made ones, and going from one to another. |
| `limp.rs` | Bones gone limp, all of a skeleton's or some, each a body; staggering and getting up. |
| `limp3.rs` | The same in 3D: a model's limbs given over to the physics, all or some, staggering, and getting up on its back or front once there's room. |
| `trying3.rs` | A 3D model tried in a small level of its own, for its page: let fall and pulled by a limb, or going round while what sways on it does. |
| `jiggle.rs` | Bones that jiggle by themselves: tails and hair. |
| `carrying3.rs` | Holding things in a 3D level: carried, tossed and pulled to a place, and who goes through whom. |
| `fastened3.rs` | Things fastened to a 3D model's bones: a sword in a hand, a camera at the eyes. |
| `felt3.rs` | What a 3D level's things are made of, and where things are heard from the game's camera. |
| `lines3.rs` | A line through a 3D level: its points, how it bends between them, and where along it something is. |
| `laid3.rs` | What lies along such a line: roads, walls and pipes, as triangles that bend with it. |
| `mine3.rs` | The project's models along a line in a 3D level: one after another, or bent with it, cut finer where it bends. |
| `hills.rs` | Ground of hills in a 3D level: its heights in pieces, what it's made of, its brushes, and it as drawn and as stood on. |
| `joints3.rs` | The Joint part in a 3D level: what it has of its own there, and the game's side of the 3D physics' joints. |
| `joints.rs` | The Joint part: what holds a body to another or to a place, its limits, motor, spring and breaking, and the game's side of the physics' joints. |
| `mover.rs` | Full movement: the same rules against real shapes, among bodies: slopes, steps, being carried, getting out of what moves into it. |
| `walkers.rs` | How what walks presses on bodies and is pressed: pushing, weighing, being shoved; and characters that are bodies all through. |
| `names.rs` | A name not taken yet: `Coin`, then `Coin2`. |
| `body_calls.rs` | What game code does with bodies: speed, knocks, pushes, rest, what they touch, what never meets, and why two don't touch. |
| `asking.rs` | Asking the world: everything along a line, a shape swept, what's in a shape, the nearest place, room to stand, a throw's way. |
| `asking3.rs` | The same in a 3D level, and a blast, from which walls shelter. |
| `reaching3.rs` | What a 3D model's limbs reach for, last of all in how it stands: feet on slopes and steps, a head that watches, hands that hold or reach. Finds the limbs by their bones' names. |
| `recorder.rs` | The last seconds of play kept, and any tick of them made again to the last bit. |
| `short.rs` | Numbers and layers in files, written as short as they read back. |
| `drawn_tests.rs` | Drawn shapes with holes, and tiles solid in several places or only from above, met every way. |
| `feel_tests.rs` | How the physics feels, held by numbers: falls, bounces, slopes, slides, loads, at every tick rate. Run it with `--nocapture` to see them. |
| `physics_scale_tests.rs` | How long the physics takes, a tick at a time: piles, chains, water, limp people, breaking, crowds, areas, digging, asking. Ignored; run with `docs/scale.md`'s command. |
| `scale3_tests.rs` | How long a 3D level's part of a tick takes: crates, crowds, models with bones, limp people, a big model breaking. Ignored; run with `docs/scale.md`'s command. |
| `material_files.rs` | A 3D game's materials as files (`.cmaterial`): how each looks, is laid, feels, sounds and is inside; reading, writing and the ready-made ones. |
| `mixes.rs` | Mixes of a model's animations by a number or two: how much is seen of each, feet in step, and how fast it's played. |
| `model_is.rs` | How a model is for every one of it, kept beside its file: its size, front and footing, what it wears in place of its file's materials, and how it's solid. |
| `animation_is.rs` | How one of a model's animations is, for every one of it: its part, speed, moments and what code hears; and what it says by itself, its feet and how fast it goes. |
| `borrowed.rs` | Animations from other models' files, fitted to a model whose bones have the same names. |
| `moves3.rs` | How models with bones stand and move in a 3D level: what each plays, eased from one to the next, what's played over some bones, and the bones code turns. |
| `materials.rs` | The project's materials: how what's made of them grips, bounces and weighs, which hits are felt, and what's heard sliding. |
| `traces.rs` | The Trace part: a line from an entity that says what's first in its way. |
| `rays.rs` | The first thing along a line. |
| `pointing3.rs` | What the mouse points at in a 3D level, and what an entity's Trace meets there. |
| `zones.rs` | Trigger zones: who's inside. |
| `character.rs` | The ready-made character, side-on and from above. |
| `character3.rs` | The ready-made character of a 3D level (running, jumping, stairs, crouching, pushing, swimming, flying, standing any way up) and the camera that goes round what it's in. How it's moved is `physics3d`'s `walker.rs`. |
| `projectiles.rs` | Things that fly and hit. |
| `hitboxes.rs` | What a clip's hitboxes strike. |
| `paths.rs` | Paths, and following one. |
| `cameras.rs` | Cameras: following, areas and shaking. |
| `palettes.rs` | Palettes: the colours a look is drawn in instead of its picture's own. |
| `parallax.rs` | Layers that move at their own speed. |
| `drawing.rs` | Draw layers and order. |
| `clips.rs` | Clips files: frames, facings, events and hitboxes. |
| `shots3.rs` | What a line meets in a 3D level, down to which limb of someone, by where their bones are now: what line traces, Trace parts and the pointer use. |
| `skeletons.rs` | Skeleton files: bones, their pictures, reaching and clips. |
| `moments.rs` | Moment files, and what's felt of one at each time. |
| `effects.rs` | Effect files and their particles. |
| `tiles.rs` | Tile maps: tiles, painted cells, joining and collision outlines. |
| `patterns.rs` | A painted area of a tile map copied: turned, stamped elsewhere, or filled with. |
| `turns.rs` | How a painted tile is turned: mirrored, or by quarters, with its cells and collision outline. |
| `tables.rs` | Data tables. |
| `tables_text.rs` | Data tables as files and as CSV. |
| `texts.rs` | Text in the world. |
| `screens.rs` | Screens: their parts, and where each goes. |
| `shaped.rs` | The real shape of what blocks (circles, pills, freeform and turned boxes), for rays, zones, hitboxes, projectiles, the mouse and routes. |
| `shapes.rs` | Drawn shapes: points and bends, their outline, filling it with triangles, and whether a place is on one. |
| `conversations.rs` | Conversations: their nodes, and the way through. |
| `dialogue_box.rs` | The dialogue box, as a screen. |
| `keyboard.rs` | The keyboard on the screen a gamepad types on, and each language's letters. |
| `typing.rs` | A line of words being typed, and which keys do what to it. |
| `placed_sounds.rs` | Sounds placed in a level, on an entity or all over its zone: which are heard from somewhere, and how. |
| `trails.rs` | An entity's trail: copies or a ribbon, how long and which colour. |
| `lamps3.rs` | Lights in 3D besides the sun: lamps that shine all round and cones, as an entity has them and as they are now. |
| `lights.rs` | Lights: what each shines on, past what throws shadows. |
| `lines.rs` | The game's words in each language. |
| `speed_test.rs` | The levels and timings behind the editor's speed test. |
| `tests.rs` | Tests of the clock. |
| `dialogue_tests.rs` | Tests of `bridge/dialogue.rs`. |
| `stops_tests.rs` | Tests of `bridge/stops.rs`. |
| `menus_tests.rs` | Tests of `bridge/menus.rs`. |
| `settings_tests.rs` | Tests of `bridge/settings.rs`. |
| `manual_tests.rs` | The Cas in the manual and in `docs/game-code.md`: every example loaded. |
| `recipes_tests.rs` | The recipes in `docs/recipes.md`, played. |

A file ending `_tests.rs` holds the tests of the file it's named after, and isn't listed.
