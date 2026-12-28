# Tools without a UI yet

Everything the engine can already do that has no way to be done, set or seen in the editor, or only part of one. When one of these gets its UI, **build the UI on the tool that's here; don't make the tool again.** Each entry says where the tool lives.

Keep this list current: a change that adds a tool with no UI adds it here, and a change that gives one a UI takes it off (CLAUDE.md, section 2).

## 1. Set nowhere at all

| Tool | Kept in | Where it lives | UI it could get |
|---|---|---|---|
| How a 3D model's limbs are when it goes limp, where they aren't as they're found: which bones are limbs, how each bends, how thick, how stiff all of it is | A model's settings, `limp` | `crates/game/src/limbs3.rs` `LimpIs`, `LimbIs` | A model's page, under Limbs: drawn and agreed ([design](design/limbs/description.md)). |
| Which of its bones sway, as hair and tails do, and how | A model's settings, `sways` | `crates/game/src/sways3.rs` `SwayIs` | The same page, on a bone. |

## 2. Only game code can do it

There's no button or field for these in the editor. That's often right (they happen while playing), but each is a tool a visual way could use later.

| Tool | Game code | Where it lives | UI it could get |
|---|---|---|---|
| Moving against colliders, and what it touched | `entity.move`, `isOnGround`, `hitWall`, `hitCeiling` | `World::move_by` (`crates/game/src/moving.rs`) | Nothing needed: the Character card does this without code. |
| A 3D game's own calls: places, turns, knocks and speeds of three numbers | `entity.position`, `turn`, `knock`, `World.make( … )` in a 3D game | `bridge/space3.rs` | Flow nodes with three-number places. A flow in a 3D game works with what isn't about a place only. |
| Dropping through one-way platforms | `entity.dropDown()` | `World::drop_down` | Nothing needed: a ready-made character drops through with down and jump. |
| Changing collider layers while playing | `entity.layers` | `bridge/colliders.rs` `layers`/`set_layers` | Layers are set in the Collider card already; while playing, only code changes them. Layer names are in Project settings › Layers; game code uses them as `Layer.Enemies` or the numbers. |
| What blocks at a point | `Colliders.at(point)` | `World::blocks_in` | A debug readout under the mouse while playing. |
| Switching the active camera while playing | (none yet: Active is ticked in the editor) | `World::active_camera` | A game-code call when a game needs it. |
| Painting tiles while playing | `entity.setTile`, `tileAt`, `cellAt` | `bridge/tiles.rs` `tile`/`set_tile`/`cell_at` | Painting is in the editor already; nothing more needed. |
| Hearing the engine's events | `link entity.Frame`, `AnimationEnded`, `Landed`, `HitWall`, and a zone's `Entered`, `Exited`, `EnteredZone`, `LeftZone` | `bridge/looks.rs` `Context::hear` (a clip's), `bridge/colliders.rs` `move` (a move's), `bridge/zones.rs` `Context::notice` (a zone's), sent by `bridge/host.rs` `tell` and `send` | Frame events are made on the Animations page; a "fired" flash there while playing could show them, and an events list in the Console while playing could show them all. |
| The game's own events | Cas's `event`, `send`, `link` | Cas itself | An events list while playing, as above. |
| Cas libraries | `import Button from "cas-kit";`, a library kept as a folder in the project's `libraries` folder | `game::code::root` leaves `libraries/` out; Cas finds the library by name | Copying a library's folder in is all it takes; a "New library" or "Add a library" in the Library panel when a game asks. |
| Changing animations, looks and facing while playing | `entity.animation`, `entity.look`, `entity.facing` | `bridge/looks.rs` | Set in Properties' Look card already; nothing more needed. |
| Reading input | `Input.isPressed`, `isHeld`, `isReleased`, `axis` | `game::input` | An input monitor while playing (what's held); Project settings › Actions' test box shows one action outside play. |
| A component's fields the editor doesn't set: arrays, grids, data blocks, other modules, entities, `Vector3`s, `Rotation`s, `bigInt`s | Their starting values in code; Properties shows them as "set in code" | `game::code::Type::Other`; `code_cards.rs` `field_row` | While playing, a list, grid or data block opens in Properties to show what it holds (`live_cards.rs`). Still to come: an entity picker for an `Entity` field (as the Camera card's Follows), and rows to set a list's starting items, when a game needs them. |
| Changing the music while playing | `Sound.playMusic`, `setMusicVolume`, `stopMusic` | `bridge/sounds.rs`; `editor/sounds.rs` plays it | A level's own music is on its Level card; changing it mid-level is the game's own choice. |
| Turning a placed sound on and off while playing | `entity.soundOn` | `bridge/sounds.rs` | Plays from the start is on the Sound card; while playing, only code changes it. |
| Panning, zooming, flashing and fading what's seen; slow motion | `Camera.pan`, `panBack`, `zoom`, `flash`, `fadeOut`, `fadeIn`; `World.slow`, `freeze`, and `changeLevel`'s fade | `cameras.rs` (`pan`, `zoom_to`), `bridge/camera.rs` | A moment (its page) does most of these together. Try buttons on the Camera card, as Try a shake has. |
| Flashing a look | `entity.flash` | `bridge/looks.rs` | Nothing needed: a flash is a moment while playing. |
| Changing levels | `World.changeLevel(LevelFile.Cave)` | `bridge/things.rs`; `Bridge::take_level_wanted` | A zone's "Goes to level" option, when a game asks. |
| Walking into a room and back, the level outside kept as it was | `World.visit` | `visiting.rs`, `editor/play.rs` | Nothing needed: a door is a zone with a line of code. |
| Someone walking to a place round what blocks | `entity.walkTo`, `stopWalking`, `isWalking`, `Arrived` | `routes.rs`, `bridge/routes.rs` | The way drawn in the view while playing. |
| Saving and loading a game | `World.saveGame`, `loadGame`, `hasSave`, `savedGames`, `savedOn`, `savedAbout`, `deleteSave`; `Screens.setSavePicture`, `setSavePictures` | `bridge/things.rs`, `bridge/screens.rs`, `editor/save_pictures.rs`; `Bridge::saved_modules`, `load_game` | Nothing needed: when to save, and the load screen, are the game's own. |
| States and timers | Cas's states, `after` and `every` | Cas itself, on the game's ticks | Nothing needed: a component's state shows among its live values while playing. |
| Making and removing entities, and reaching their components | `World.make`, `entity.remove`, `get`, `has`, `all`, `parent`, `children` | `bridge/things.rs`, `bridge/entity.rs` | Nothing needed: these happen while playing. |
| Where the mouse points in the world | `Input.pointer()` | `bridge/input.rs` | Nothing needed. |
| The light of the day | `World.setLight`, `World.light` | `bridge/mod.rs` `light` | A level's own light on its Level card. |
| Holding the game still | `World.hold`, `release`, `isHeld` | `bridge/holding.rs` | Nothing needed: when to hold is the game's own. |
| Rumble | `Input.rumble` | `bridge/input.rs`, `gamepad.rs` | A moment's Rumble part does this without code. |
| The player's text speed and language | `Settings.setTextSpeed`, `Language.use` | `bridge/settings.rs`, `bridge/language.rs` | Rows on the ready-made options screen, which has neither. |
| Turning bones while playing | `entity.turnBone`, `aimBone`, `boneAt`, `boneEnd`; `Input.pointer()` | `bridge/bones.rs`; `OnEntity::turns` | Nothing needed for aiming; poses that repeat are animations, made on the Skeleton page. |
| Knocking, pushing and moving bodies, and asking what they touch | `entity.knock`, `pushOn`, `twist`, `glideTo`, `rest`, `wake`, `touching`, `contacts`, `standsOn`, `whyApart` | `body_calls.rs`, `bridge/bodies.rs` | Nothing needed: these happen while playing. |
| Asking the world: what's in a circle or a box, what a shape meets, a throw's way | `Colliders.inCircle`, `inBox`, `sweepCircle`, `nearest`, `freePlace`; `World.throwPath` | `asking.rs`, `bridge/asking.rs` | A throw's way drawn from an entity in the view. |
| Carrying, tossing and dragging | `entity.carry`, `drop`, `toss`, `pullTo` | `carrying.rs`, `bridge/joints.rs` | A ready-made pick-up on the Character card, when a game asks. |
| Blasts, breaking and slicing | `World.blast`, `breakTiles`; `entity.breakApart`, `slice` | `areas.rs`, `breaking.rs` | A blast as a part of a moment. |
| Falling limp, staggering and getting up | `entity.goLimp`, `loosen`, `stagger`, `getUp`, `limb` | `limp.rs`, `bridge/bones.rs` | A Try it on the Skeleton page: the figure dropped there. |
| Changing a skeleton's animation while playing | `entity.boneAnimation` | `bridge/bones.rs`; `OnEntity::clip` | Nothing needed: the Skeleton card sets the one it starts with. |

## 3. Set in the editor, but only as numbers (not seen or dragged in the view)

| Tool | Set today | Where it lives | Visual way it could get |
|---|---|---|---|
| A camera's dead zone | Typed on the Camera card | `Camera::dead_zone`; `camera_card` | The dead zone drawn inside the camera's frame, its edges dragged. |
| A camera's Stays inside | Picked on the Camera card | `Camera::stay_inside` | The map's edges drawn when the camera is picked. |
| Parallax scroll | Typed on the Parallax card | `game::parallax::Parallax`; `parallax_card`; `level_sprites::layer_sprites` | A slider on the view that pans a pretend camera so layers can be seen drifting while stopped. |
| A collider's layers | Sixteen numbered squares | `Collider::layers`; `fields::layers` | "Shows only layer N" in Show; names are in Project settings › Layers. |

## 4. In the editor, but only by key, search or Console

| Tool | How it's reached | Where it lives | Button it could get |
|---|---|---|---|
| Pick nothing | `Esc`, or Search | `Command::Deselect` | None needed: clicking on nothing does it. |
| Everything Search can run | `Space`, or typed on the Console's command line (`help` lists them) | `search::COMMANDS` (`crates/app/src/editor/search.rs`) | Most have buttons; this is the place to check which don't. |

## 5. Happens, but only at a moment you can't choose

| Tool | When it happens | Where it lives | Way it could be shown or run |
|---|---|---|---|
| A copy's own parts being worked out | When the level saves (Properties' Copy card shows them live, though) | `copies::own_parts` | Nothing needed. |
