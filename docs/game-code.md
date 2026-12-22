# Game code's library

What Cas code can use in Cascade Engine. The Cas language itself stays apart from the engine (its rulebook's section 18, "Running inside a host"): everything here is the engine's own library, added like an API, never new words in the language.

Ready-made game code for what every platformer writes (health, hazards, checkpoints, things to collect, doors and keys) is in [recipes.md](recipes.md).

Decided by the project lead (2026-12-02). Only what a game's first character needs so far; more is added as games ask for it, each call through the bridge's one fixed list (`crates/game/src/bridge/`).

## A module's entity

A module put on an entity reaches it through `entity`, a field the engine fills:

```
module Walker {
    update {
        entity.position +: [1, 0] * delta;
    }
}
```

- **Its parts are fields, changed with `:`** like any other value: `entity.position` (a `Vector2`), `entity.turn` (degrees, anticlockwise), `entity.size` (1 as made) and `entity.mirrored` (`true` or `false`). A child's are relative to its parent.
- **Its family:** `entity.parent` is the entity it's a child of (`nothing` for none), and `entity.children()` an `Array(Entity)` of its children, in the order they were given it. A soldier reaches its own gun and health bar through them, rather than looking across the whole level:

```
import Entity, Tag from "game";

module Soldier {
    update {
        loop (Entity child in entity.children()) {
            is child.hasTag(Tag.Gun)? then { child.turn: 45; }
        }
    }
}
```

  Setting `entity.parent` moves it to another parent, or to none with `nothing`. It keeps its place, turn and size relative to its parent, so it jumps along with it: set its `position` after to place it in the new parent's hand. A parent can't be the entity itself or one of its own children; the code stops saying so. What the game changes is put back when it stops.
- **Turns are in degrees,** as every rotation in Cas is; the engine keeps its own measure underneath.
- **A module put on entities is a plain `module`,** a template: the engine makes one for each entity it's on. Code that lives on its own, with no entity (a score keeper, a shop), is a `single module`, made once as the game starts and used by its name. Others use it once it's exported (`export single module Score`): screens and conversations then use it by its name, and another `.cas` file brings it in first (`import Score from "score";`, the file's path without `.cas`); importing one that isn't exported is a mistake naming the file to add `export` to. Putting a single module on an entity stops the game with a message saying so.
- **Written for Cas 0.40.0** (the language was called Veer until 0.35; game code is in `.cas` files), whose host tools the engine uses to give Cas code its values, its entities (Cas's stand-ins, with the engine's fields and methods) and the engine's events. A game file can't be named `game.cas`, the library's own name: Cas says so, with the fix. Since 0.21, a module names itself `self` (`send Died(self);`, `destroy self;`), so `self` can't be a name; since 0.22, `check` goes by a value or questions, a module can be a key (`loot[goblin]`), and a module can be saved and read back (`Save.write("hero", hero);`); since 0.23, `new` makes a module from a blueprint kept in a variable or an array (`Card c: new pool[n];`), and a module built on another gives its fields new starting values without their types (`cost: 7;`); since 0.24, a module's name as a value is a `Blueprint` (it was `Kind`); since 0.25, modules can take a type (`module Pool(T)`), text can show numbers in a pattern (`"{gold:000}"`), and a game can keep Cas libraries in a `libraries` folder in its project, each a folder with its own `main.cas`, used by name (`import Button from "cas-kit";`). Since 0.27, a state's option can be written without the state's name where Cascade knows the state (`mood: Busy;`); since 0.28, a module's fields are written straight in it, with no `has { }` around them (`int hp: 10;`); since 0.29, comments can run over several lines (`--[[ … ]]`) and text can be in single quotes; 0.30 to 0.32 run game code faster, and 0.33 starts and reloads big programs quicker, each doing exactly the same; 0.34 lets the engine hold some modules still (see "Holding the game still"). Since 0.36, `Json.write(value)` and `Json.read(text)` turn values into JSON text and back; `Json.read` given text that doesn't fit gives `nothing` and a **warning**: it shows in the Console as a warning, naming the file and line, and stops no code. Since 0.37, a method can be `async` and answered later (`await`); the engine has none yet. Since 0.38, game code has more everyday tools: rotations put together (`tilt * spin`), a direction turned (`facing * dir`), `rotateTowards`, `lerp`, `Rotation.around` and `Rotation.between`; vectors' `distanceSquared`, `lengthSquared`, `limitLength` and `signedAngleTo`; text's `replace`, `startsWith`, `endsWith`, `indexOf`, `slice` and `repeat`; lists' `convert`, `reverse`, `keyOf`, `slice` and `join`, and `sum`, `min` and `max` taking a rule (`enemies.min(Entity e => e.position.distanceSquared(me))` gives the nearest); and more maths (`Maths.tan`, `asin`, `acos`, `atan`, `log`, `exp`, `snap`, `infinity`). A rotation may print as another way of writing the same turn, so compare rotations with `==`, never by their printed words. Since 0.39, `slice(start, stop)` takes where to stop, the stop included (`"blåbær".slice(2, 3)` is `åb`), for text and lists; in 0.38 the second number was how many, so a `slice` written then gives something else now, with no mistake shown: `x.slice(start, count)` becomes `x.slice(start, start + count - 1)`. Since 0.40, the lower-case spellings of Cas's own words work as names (`timer`, `task`, `json`), and a method can't be called one of Cas's words (`end`), saying so on its line. While the game plays, Properties shows an entity a field holds by its name, and the Level card's Code for the whole game shows each single module's values live, to watch and to try (`Game.money`).

## Components: settings in Properties

A plain `module` in any of the game's `.cas` files is a **component**: + Code in Properties puts it on the entity picked, as does dragging its file from the Library onto an entity or onto Properties. + Code's New code file… asks a name, makes the file with a module of that name and puts it on the entity at once. Its fields are its settings there, chosen for each entity and saved with it, in the level or the `.centity` file: The file is named after the entity (`Knight.cas`, or `Game.cas` for the whole game's code) and goes in the project's `code` folder if it has one, otherwise its top folder; the window says where. Code opens on the editor's own code page, on a tab of its own: every change is kept as you type, the code is checked as it changes, and its mistakes are listed under it (a click goes to the line). Open elsewhere, at its top, opens the file in the computer's own program for `.cas` files instead.

```
import Clip from "game";

module Walker {
    group "Moving";
    float speed: 5 (0..10, "How fast it walks, in units a second");
    int lives: 3;
    group "Looks";
    Colour tint: "#59A1E0";
    Clip idle: Clip.Idle;
    private float rising: 0;          -- not a setting: the walker's own
    init {
        print("{speed}");                 -- the value chosen for this entity
    }
}
end
```

- **Every `.cas` file in the project's folder is the game's code,** loaded together, so a component needn't be exported. Two files exporting the same name can't be loaded together: Problems says so, and taking `export` off one is the fix.
- **The values chosen are given before `init` runs,** so `init` sees them. A field no value was chosen for starts as its code says.
- **What Properties shows:** a whole number or a number as a box (with a slider for a range), `bool` as a check box, `string` as words, `Vector2` as X and Y, `Colour` as a colour, and one of a state's options (the game's own, or `Clip`, `Look`, `Action` and the rest) as a dropdown. Other types (arrays, modules, entities…) are set in code, and Properties says so.
- **Hints** (Cas's own, its rulebook's section 13): a range keeps the slider (and what's typed) inside it, though code may set any value; a tip is written under the field, with the range; `group "…";` puts the fields after it under a heading. Private fields aren't settings.
- **A field renamed, removed or changed in code keeps the value saved for it,** unused, until it comes back or is forgotten on the card (Forget it); Problems says which. A component whose module is gone from the code is kept too, and isn't put on its entity while playing.
- **An entity has one of each module.** The game's mistakes show in Problems before Play, and Play doesn't start while there are any.
- **A `single module`** isn't a component: it's made once as the game starts.
- **A mistake found while the game runs** (asking a bone of an entity with no skeleton, a cell of one with no tile map) stops that module's code there, and the game goes on: the Console says it in red, with the file and line, and so does the status bar. A player that stops moving has its reason there.
- **While the game plays,** picking an entity shows each component on it as a live card (marked ● Live): every field, private ones too, with its value now, changing as the game runs. A number, a tickbox, words or a `Vector2` can be typed in to try it, as game code would set it; a value that doesn't fit changes nothing and the status bar says why. Like everything the game does, it's put back on Stop. Other values (lists, modules, timers…) are shown as words.
- **A `.cas` file saved while playing goes into the running game** within a second or so, between two ticks: every module keeps its values, new fields get their starting values, and the top of the file doesn't run again. The Console says what changed. New code with mistakes changes nothing, and the game goes on with the code it had.

## Events

Game code hears what happened through Cas's own events (its rulebook's section 14, "Events"), never by asking every tick. A module links an event to one of its methods with `link`, and the method runs when the event is sent:

```
import Camera, Clip, FrameEvent from "game";

module Fighter {
    link entity.Landed: landed;           -- its own entity's events
    link entity.Frame: onFrame;
    method landed() {
        Camera.shake(0.1, 0.2);
    }
    method onFrame(FrameEvent which) {
        is which == FrameEvent.Hit? then {
            print("the swing lands");
        }
    }
}
end
```

**The engine's events,** sent by each entity (each described where it belongs):

| Event | Sent when | Where |
| --- | --- | --- |
| `entity.Frame(FrameEvent frameEvent)` | a frame with a frame event comes to show | Clips |
| `entity.ClipEnded(Clip clip)` | a clip played once comes to its end | Clips |
| `entity.Struck(Entity what, Hitbox with)` | one of its hitboxes strikes something | Clips |
| `entity.StruckBy(Entity attacker, Hitbox with)` | another's hitbox strikes it | Clips |
| `entity.Landed()` | a `move` comes down onto the ground after one in the air | Moving against colliders |
| `entity.HitWall()` | a `move` starts touching a wall going across | Moving against colliders |
| `entity.Jumped()` | its ready-made character jumps | The ready-made character |
| `entity.Entered(Entity who)` | something comes into its zone | Trigger zones |
| `entity.Exited(Entity who)` | something goes out of its zone | Trigger zones |
| `entity.EnteredZone(Entity zone)` | it comes into a zone | Trigger zones |
| `entity.LeftZone(Entity zone)` | it goes out of a zone | Trigger zones |
| `entity.PointerEntered()`, `PointerLeft()` | the mouse comes onto it, or goes off it | The mouse on game things |
| `entity.Clicked()` | the left button goes down and comes up on it | The mouse on game things |
| `entity.DragStarted()`, `DragEnded()` | the left button goes down on it and the mouse moves, and then it's let go | The mouse on game things |
| `entity.CameraAreaChanged(Entity area)` | sent by a camera as it comes into another camera area | The camera |
| `entity.PathEnded()` | a follower going once comes to the end | Paths |
| `entity.Hit(Entity what)`, `HitBy(Entity projectile)` | a projectile hits something, and what it hit | Projectiles |

A clip's events, the zones' and the mouse's are heard at the start of a tick, before `update` (the clips' first, entity by entity, then the zones', then the mouse's); a move's are heard when the code that moved ends.

**The game's own events** are Cas's, as its rulebook has them:
- **A game-wide event** (`event Scored(int points);` at the top of a file, `export`ed to share it) is sent by anyone (`send Scored(5);`) and heard by every link to it, whichever entity the module is on: a coin sends it, the score and the crowd hear it.
- **A module's own event** (`event Opened();` inside it) is sent only by that module, and heard by links to that very module.
- **Another entity's events** are linked through an `Entity` that names it, such as a line trace's `hit.entity`: `link watched.Landed: sawLanding;`, and `unlink` to stop.

```
event Scored(int points);                 -- game-wide

module Coin {
    int worth: 5;
    method take() {
        send Scored(worth);
    }
}

module Crowd {
    link Scored: cheer;                   -- every Crowd, on any entity
    method cheer(int points) {
        print("cheer for {points}");
    }
}
end
```

- A `link` written in a module is made for every one of it as it's put on its entity, after its `init`.
- Reaching another entity's modules by their kind (`other.get(Door)`, to link its own events) comes with roadmap step 44.

### Links made in the editor

A link can also be kept with the level instead of written in code: one entity's event (its own, such as a zone's `Entered`, or one of its components', such as `Door`'s `Opened`) to a method of a component on another entity, or the same one (`Door.open` on the gate). It's made as the game starts, after every component is on its entity, exactly as `link` written in the component's code makes one, so the method runs each time the event is sent, with what it carries.

- The method must take exactly what the event carries: `Entered` carries an `Entity`, so the door's method is `method open(Entity who)`.
- A link that can't be made (an entity deleted, a component removed, an event or method renamed, or a method taking something else) isn't dropped: Problems says what broke and how to fix it, and at Play the Console says it wasn't made, and the game goes on without it.
- They're made and seen in the Links tab, beside Properties: + Link, then the event, the entity it goes to (from a list, or by dragging the form's link handle onto it in the view) and one of its components' methods, only those taking what the event carries being offered. A level keeps them as `[[entity.sends]]` (crates/game/src/level.rs says how).

## Input

Read by the game's own action names, brought in with `import Action from "game";`. A new game has two, Move (an axis) and Jump (a button); File › Project settings › Input adds more, renames them and gives them keys, mouse buttons and gamepad buttons, each set by pressing it. They're kept in the project file, and `Action` follows at once. Renaming an action leaves the code using its old name with a mistake to fix, in Problems:

```
import Input, Action from "game";

module Gun {
    update {
        is Input.isHeld(Action.Fire)? then {
            shoot();                       -- full auto: every tick it's held
        }
    }
}
```

- **In the editor, the game hears the mouse and keys only while its Game tab is in front** (Play brings it forward). **Shift + Esc** lets go: the game runs on, and the level comes forward to pick and move things while it does; click the Game tab to play again. Plain Esc is the game's own.
- **`Input.isPressed(action)`**: `true` on the one tick the action starts (a jump, a single projectile).
- **`Input.isHeld(action)`**: `true` on every tick it's down (charging, running, full-auto fire).
- **`Input.isReleased(action)`**: `true` on the one tick it's let go (letting a charged jump go).
- **`Input.axis(action)`**: a `Vector2`, each part from -1 to 1 (a stick, or keys for moving).
- **`Input.vector(left, right, up, down)`**: a `Vector2` made from four actions, as moving with four keys or buttons is set up: `Input.vector(Action.Left, Action.Right, Action.Up, Action.Down)`. Up and right are positive. Each action counts all the way while it's held (an axis action by how far it's pushed), and the direction is never longer than 1, so walking on a slant is no faster, and a stick's small tilt still walks slowly. Cascade's code page shows the game's actions in purple.
- **`Input.pointer()`**: where the mouse points in the world, a `Vector2`, through the game's camera: for aiming (`entity.aimBone(Bone.Soldier.Gun, Input.pointer())`). It keeps the last place the mouse was over the game, and is `[0, 0]` until then. Playing from the command line, a script's `point` lines move it (docs/command-line.md).
- **`Input.pointer()` and the left button make clicking and dragging:** see "The mouse on game things" below, and a screen's buttons under Screens.
- **One key can be in two actions,** such as W in both Move and Jump: pressing it sets off both, the same tick. The Input page notes it under the table, in case it's a slip, but it's never a mistake.
- A misspelt action is a mistake before the game runs, since `Action` holds only the game's own actions.
- **An action's name must be one Cas can use:** letters, digits and `_`, starting with a letter, and not one of Cas's own words (`end`, `is`, `wait` and the rest). One that isn't is left out of `Action`, with a note saying so; the others still work.

### The mouse on game things

An entity can be clicked and dragged through its trigger zone, or else its box collider: a coin to pick up, a villager to talk to, a card to drag. It hears:

- **`PointerEntered`** and **`PointerLeft`** as the mouse comes onto it and goes off it: to light it up, say.
- **`Clicked`** when the left button goes down and comes up on it.
- **`DragStarted`** when the button goes down on it and the mouse moves 3 game pixels or more, and **`DragEnded`** when it's let go, wherever that is. Between the two, follow `Input.pointer()`.

```
import Input from "game";

module Card {
    bool held: false;
    link entity.DragStarted: pickUp;
    link entity.DragEnded: drop;
    method pickUp() { held: true; }
    method drop() { held: false; }
    update {
        is held? then { entity.position: Input.pointer(); }
    }
}
end
```

- **Of several things under the mouse, the smallest is pointed at,** since a small thing on a big one (a coin in a room's zone) is the one meant. Hidden things, tiles and lines are never pointed at.
- **A screen's panel, button or pop-up takes the mouse:** while it's on one, nothing in the world is pointed at.

## Looks: tint, flash, piece and hiding

An entity's look can be coloured, flashed, cut to another piece of its picture, or hidden from game code:

```
import Piece from "game";

module Soldier {
    float flashing: 0;
    method hurt() {
        flashing: 0.1;
        entity.flash: [1, 1, 1, 0.8];     -- nearly white
    }
    update {
        is flashing > 0? then {
            flashing -: delta;
            is flashing <= 0? then { entity.flash: nothing; }
        }
    }
    method die() {
        entity.visible: false;            -- its gun and health bar hide with it
    }
    method pickUp() {
        entity.piece: Piece.Rifle;
    }
}
```

- **`entity.tint`** (a `Colour`) is multiplied with each pixel: it colours or darkens a picture (`[1, 0.5, 0]` for orange, `[1, 1, 1, 0.5]` for half see-through), but can't make one lighter. `nothing` is untinted.
- **`entity.flash`** (a `Colour`) is laid over each pixel after the tint, by its own see-through: `[1, 1, 1, 0.8]` turns a picture nearly white, as a hit's flash does, keeping its outline. `[1, 1, 1, 0]` or `nothing` is no flash.
- **`entity.piece`** is the piece of its picture it shows, from the state `Piece`: every piece the project's pictures are cut into, by name (brought in with `import Piece from "game";`). `nothing` shows the whole picture. Setting it also takes away a shape cut out in the sprite's Atlas, so the piece is what shows. A piece its picture doesn't have shows the placeholder slime, as a missing picture does. A look that plays clips shows its clip's frames instead, whatever its piece.
- **`entity.stretch`** (a `Vector2`) stretches its picture across and up from the middle of its feet, on top of its size: `[1, 1]` as made, set on the Look card's Stretch row too. Only the picture stretches: its collider and children keep the entity's size. **A bar in the world** (a crop growing, a health bar over an enemy) is a child with a plain picture, its stretch set from code as it fills: `bar.stretch: [grown / ripe, 1];`. Stretched 0 to 1000 times either way.
- **`entity.visible`** (`true` as made, unless Visible is unticked on its Look card, for something hidden as the game starts, such as a secret door): `false` hides the entity and all its children. They're still there: they move, block and hear events as before, and only aren't drawn. Reading it gives the entity's own setting, not its parent's.
- An entity with no picture (no look) has no tint, flash or piece: reading gives `nothing`, and setting changes nothing.
- All four are kept in saved games, and put back when the game stops, as everything it does is.

## Draw order

What's drawn in front of what. The project has **draw layers**, back to front, in File › Project settings › Rendering › Draw layers: a new project has Background, Default and Foreground. A higher layer is always in front of a lower one. A layer is either **sorted by where things stand** (whoever stands lower on screen is in front, so a character walks behind a tree and in front of it again; Default is) or keeps things in order (Background and Foreground). Layers are added, renamed, moved and deleted there; one is the default.

Each entity's **Draw order** card in Properties has:

- **Layer**: one of the project's, or *The default layer* (*Same as its parent* for a child). A child that doesn't choose is drawn with its parent, just in front of it.
- **Order**: a higher order is in front on its layer, before where things stand counts. Right-click an entity for Bring to front, Bring forward, Send backward and Send to back.
- **Sort point** (on a layer sorted by where things stand): how far above its feet, in units, the line is that it's sorted by. A house sorted by its front wall, a unit or two up, has people walk behind it above that line and in front of it below. The line shows dashed in the view while it's picked.

A tile map that doesn't choose a layer is ground: behind everything else on its layer. One that chooses a layer sorted by where things stand sorts cell by cell, so walls drawn with tiles stand in front of what's above them and behind what's below. A parallax layer that doesn't choose one is drawn behind (or, with In front, over) every layer, as before; one that does is drawn on it. An effect is drawn on its entity's layer, in front of what stands beside it. Text in the world and screens are drawn over the game.

Game code reads and sets the same, with the project's layers in the state `DrawLayer`:

```
import DrawLayer from "game";

module Ghost {
    method fade() {
        entity.drawLayer: DrawLayer.Foreground;   -- over everything
        entity.drawOrder: 10;                     -- in front of the rest there
    }
    method settle() {
        entity.drawLayer: nothing;                -- back to its parent's, or the default
        entity.drawOrder: 0;
        entity.sortPoint: 0.5;                    -- sorted half a unit above its feet
    }
}
```

- **`entity.drawLayer`** (a `DrawLayer`): `nothing` is its parent's, or the default.
- **`entity.drawOrder`** (an `int`, -9999 to 9999) and **`entity.sortPoint`** (a `float`, in units, up to 1000 either way).
- A layer an entity names that the project hasn't is drawn as the default one, and Problems says so.

## Clips

An entity whose look plays clips (chosen in Properties) is steered by its own clips' names, brought in with `import Clip, Look, FrameEvent, Facing from "game";`:

```
import Input, Action, Clip, FrameEvent from "game";

module Walker {
    link entity.Frame: onFrame;           -- hears its own entity's frame events
    update {
        Vector2 move: Input.axis(Action.Move);
        is move == [0, 0]? then {
            entity.clip: Clip.Idle;
        } or {
            entity.clip: Clip.Walk;
        }
    }
    method onFrame(FrameEvent which) {
        is which == FrameEvent.Step? then {
            print("step");                 -- a foot landed
        }
    }
}
```

- **`entity.clip`**: the clip its look plays. Setting another starts it from its first frame; setting the one playing carries on, so it can be set every tick.
- **`entity.look`**: the clips' look it's shown in (`Look.Red`); `nothing` for the clips' own picture.
- **`entity.clips`**: the clips file its look plays, from the state `ClipsFile` (the project's clips files, by name). Setting another swaps every clip at once, such as a soldier changing class as they respawn: `entity.clips: ClipsFile.Medic;`. The clip, look and way it faces carry on by their names, so give each class's file the same clip names (`Run`, `Idle`). On an entity whose look plays no clips, it stops the code saying to choose its clips in Properties first.
- **`entity.facing`**: the way it faces (`Facing.Right`, `Facing.Down`, `Facing.UpLeft` and the rest), for clips made to face four or eight ways; the nearest way the clip has is shown.
- **`entity.Frame`**: an event the entity sends as a frame with a frame event comes to show (a foot landing, a sword's swing hitting), once each time, carrying which (`FrameEvent which`). Hear it with Cas's own `link`, written in the module (`link entity.Frame: onFrame;`), to a method taking a `FrameEvent`. It's heard at the start of the tick the frame comes in, before `update`, so `update` sees what it changed. A frame event whose name Cas can't use isn't sent.
- **`entity.ClipEnded`**: an event the entity sends as a clip played once (not looping) comes to its end, its last frame's time up, carrying which clip (`Clip clip`): a swing done, back to standing. Heard like `Frame`, at the start of that tick, after the clip's last frame events. A clip that loops never ends; setting a clip again starts it over, so it ends again.
- **A frame held longer:** on the Clips page, a frame's right-click menu sets how long it shows, 1 to 4 steps of the clip's speed (a wind-up held for 3, say). The strip shows it as `2 ×3`. Its frame event comes once, as it starts, and a clip played once ends when its last frame's time is up.

```
link entity.ClipEnded: swung;
method swung(Clip clip) {
    entity.clip: Clip.Idle;               -- the swing is done
}
```
- `Clip`, `Look` and `FrameEvent` hold the names in the game's own clips files, so a misspelt one is a mistake before the game runs, as with `Action`. A name Cas can't use is left out, with a note saying so.
- An entity whose look plays no clips has no clip: reading gives `nothing`, and setting changes nothing. A clip that isn't in the entity's own clips file shows the placeholder slime.


### Hitboxes

A clip can have **hitboxes**: boxes on chosen frames that strike what they overlap, so a sword's hit lands on the right frame. Each has a name (game code's `Hitbox` state), a size and offset (upright, mirroring with the entity), the frames it's on, and the layers whose colliders it strikes.

```
import Entity, Hitbox from "game";

module Knight {
    link entity.Struck: struck;
    method struck(Entity what, Hitbox with) {
        Health health: what.get(Health);
        is health != nothing? then { health.hurt(1); }
    }
}
```

- **`entity.Struck(Entity what, Hitbox with)`**: sent by the one whose hitbox struck, carrying what it struck and the hitbox; **`entity.StruckBy(Entity attacker, Hitbox with)`**: sent by what was struck.
- **Once a swing:** a hitbox strikes each thing once from when it comes on until it goes off, however many frames it's on; on again (the clip looping), it's a new swing.
- It strikes box colliders on its layers overlapping it by more than touching, never its own family's (its parents and children, as zones). Heard at the start of a tick with the clips' frame events.
- **Making one:** on the Clips page, **+ Hitbox** adds one to the clip shown, on the frame shown. Drag its edges on the frame (it's placed from where its entity stands, the middle of the picture's bottom), and click its strip under the frames to turn it on or off for each. Its card sets its name, size, offset and the layers it hits. A clips file keeps them as `[[clip.hitbox]]`.
## Tiles

An entity with a tile map reads and paints its cells by the game's own tile names, brought in with `import Tile from "game";`:

```
import Input, Action, Tile from "game";

module Hoe {
    update {
        is Input.isPressed(Action.Jump)? then {
            Vector2 cell: entity.cellAt([3.5, 0.5]);
            is entity.tileAt(cell) == Tile.Grass? then {
                entity.setTile(cell, Tile.Soil);  -- dug, ready for seeds
            } or {
                entity.setTile(cell, nothing);    -- anything else is cleared
            }
        }
    }
}
```

- **A cell is a `Vector2` of whole numbers,** across and up from the map's place: `[0, 0]` is the cell at its place, `[-1, 0]` the one to its left. A cell given in fractions is the one they fall in.
- **`entity.tileAt(cell)`**: the tile the cell shows, or `nothing` for an empty cell, and for a tile `Tile` doesn't hold (a name Cas can't use, or one no longer a piece of the level's tile maps' pictures).
- **`entity.setTile(cell, tile)`**: paints the cell with a tile, or empties it with `nothing`. A tile that joins a set (set on its tile map's page) becomes the tile of its set that fits its neighbours, and so do they, as painting in the editor does.
- **`entity.cellAt(point)`**: the cell a point in the world is in, however the map is moved, turned or sized: the cell under a player's feet, or where the mouse points. Asked of an entity with no tile map, it's a mistake that says so.
- **`entity.cellMiddle(cell)`**: the middle of a cell, in the world, as `cellAt` finds it: where to put a seed, a crop or a cursor on a cell.
- **`entity.cellSize()`**: a cell's size, across and up, in units.
- **Code on a tile map:** a tile map's page has a Code card in Properties. The modules put there go on every entity showing the tile map as the game starts, as if put on each with + Code: a field's crops growing, written once for every field. Their `entity` is the tile map's entity.
- **A cell's values:** the values a tile map's page sets up (Properties › Cell values: yes or no, a number, or words), each cell keeping its own, saved with the level and in a saved game. `entity.cellFlag(cell, CellFlag.Tilled)` reads a yes or no (`false` until set), `entity.cellNumber(cell, CellNumber.Days)` a number (`0` until set) and `entity.cellWord(cell, CellWord.Crop)` words (`""` until set); `setCellFlag`, `setCellNumber` and `setCellWord` set them: `entity.setCellFlag(cell, CellFlag.Watered, true);`. Brought in with `import CellFlag, CellNumber, CellWord from "game";`.
- **`entity.tileHasTag(cell, tag)`**: whether the tile a cell shows has the tag its tile map's page gave it (`entity.tileHasTag(cell, Tag.Farmable)`), `false` for an empty cell or one with no tag. The tags are the project's own (File › Project settings › Tags).
- **`entity.paintedCells()`**: every painted cell, row by row from the bottom, as an `Array(Vector2)`: a tile map's size, or every cell to water at once. A map of over 100,000 painted cells is too big to list: ask by cell instead.
- **What's at a cell:** `World.within(entity.cellMiddle(cell), 0.5, Tag.Crop)` finds what stands on it (Other entities).
- `Tile` holds the names of the tiles of the level's tile maps, as their pages name them (an older map's are its picture's pieces), so a game can paint a tile no cell shows yet. A misspelt one is a mistake before the game runs, and a name Cas can't use is left out, with a note saying so, as with `Clip`. The Atlas window (right-click a picture › Atlas…) names a picture's pieces so game code can use them (`Grass1`, `Grass2`…, starting with what Names start with says), and a click on a piece renames it; a picture cut before that, whose names game code can't use, has Rename them for code there. A renamed piece is renamed wherever it's shown: looks, tile maps, clips and bones, in every level and file. A tile renamed on its tile map's page is renamed wherever a level paints it, as the tile map is saved.
- An entity with no tile map has no tiles: `tileAt` gives `nothing`, and `setTile` changes nothing. What the game paints is put back when it stops, as everything it does is.

## Colliders

Game code asks what blocks at a point in the world, brought in with `import Collider, Colliders from "game";`:

```
import Collider, Colliders from "game";

module Patrol {
    float way: 1;                      -- 1 walking right, -1 left
    update {
        Vector2 ahead: entity.position + [way * 0.5, -0.25];
        is Colliders.at(ahead) == nothing? then {
            way: -way;                     -- no ground ahead: turn round
        }
        entity.position +: [way * 2, 0] * delta;
    }
}
```

- **`Colliders.at(point)`**: `Collider.Solid` if anything solid is at that point, `Collider.OneWay` if only one-way colliders are (solid only from above, like a platform to jump up through), `nothing` if nothing blocks there. It sees colliders on every layer.
- Colliders are made in the editor (Properties' Collider card): a box, a tile map's painted cells, or a line. A collider of tiles can name tiles that are walked over, a floor (+ Floor tile on its card): those never block and every other painted tile does, so one tile map holds a room's floor and its walls. A box stays upright however its entity is turned. With the entity picked alone, its collider can be shaped in the view too: drag a box's edge handles to size it, or a line's points to move them; a + between two points adds one, and `Delete` takes the picked point away.
- **A line** is ground drawn from point to point, for hills and slopes: it's always stood on from above, like a one-way platform. `Colliders.at` gives `Collider.OneWay` on it, and nothing just under or over it.
- **Layers:** each collider is on one or more of 16 layers (layer 1 as made), ticked in the Collider card. Two things block each other only if they share a layer: put the ground on layers 1 and 2, the player on layer 1 and enemies on layer 2, and both stand on the ground while the player and enemies pass through each other. Name the layers in File › Project settings › Layers (Ground, Player, Enemies): pointing at a layer square on a card says its name.
- **`Layer.Enemies`**: a layer's number by its name (`import Layer from "game";`), so names and numbers can be used alike, anywhere a layer goes: `entity.layers: [Layer.Ground, 2]`, `hitsLayers: [Layer.Enemies]`, `onLayers: [Layer.Ground]`. It's a plain number (`Layer.Enemies == 3` when layer 3 is called Enemies), so what's read back is numbers. A name game code can't use (with a space, say) or one an earlier layer has already isn't there; the Layers tab says so under it. Renaming a layer changes its name in code too, as renaming a tag does.
- **`entity.layers`**: the layers its collider is on, as a list of layer numbers, 1 to 16, the numbers the Collider card and the level file use. Set it like its position, and read it like any list:

```
entity.layers: [1, 2];                    -- on layers 1 and 2
is entity.layers.has(value: 2)? then {
    print("on layer 2");
}
```

  It's a plain list, its layers from lowest to highest: `[1, 2]` has the keys 0 and 1, so ask about a layer with `has(value: …)`. Changing the list it gave (`entity.layers.add(3)`) changes only that copy: set the whole list again. An entity with no collider has no layers, and asking or setting them is a mistake that says how to give it one.
- **`entity.colliderSize`** and **`entity.colliderOffset`** (`Vector2`s, in units): a box collider's size, across and up, and where its middle is from the entity's place, as the Collider card has them. Set them to change the box while playing, such as a smaller hitbox while crouching: `entity.colliderSize: [1, 0.6]; entity.colliderOffset: [0, 0.3];` keeps its bottom on the ground. Growing a box where there's no room (into a ceiling) leaves it stuck in what's there, so check first with `Colliders.at`. They're for a box: on a tile map's or a line's collider, or an entity with none, the code stops saying so.
- Asking is cheap: colliders are found through a grid of what's where, so a thousand units can each ask every tick.

## Moving against colliders

An entity moves by an amount and stops against what blocks it, instead of passing through:

```
import Input, Action from "game";

lock float WALK: 5;                       -- units a second
lock float JUMP: 9;                       -- units a second, leaving the ground
lock float FALL: 30;                      -- units a second, each second

module Runner {
    float rising: 0;
    update {
        rising -: FALL * delta;
        is entity.isOnGround() && Input.isPressed(Action.Jump)? then {
            rising: JUMP;
        }
        Vector2 move: Input.axis(Action.Move);
        entity.move([move.x * WALK, rising] * delta);
        is entity.isOnGround() || entity.hitCeiling()? then {
            rising: 0;                     -- landed, or bumped its head
        }
    }
}
end
```

- **`entity.move(distance)`**: moves it by `distance` in the world (a `Vector2`, so multiply by `delta` for a speed), as far as colliders let it. It goes across first, then up or down, so it slides along a wall or the ground. However fast it goes, it doesn't skip through anything thin.
- **`entity.isOnGround()`**: `true` if, after its last move, it stands on something: solid or one-way, right under any part of it, so it's still on the ground half off a ledge.
- **`entity.hitWall()`**: `true` if something stopped its last move going across.
- **`entity.hitCeiling()`**: `true` if something stopped its last move going up.
- The three say what the entity's last `move` found, and stay so until its next one; before its first, all three are `false`. So move every tick, even with nothing to add but falling: that's how it knows it's still on the ground.
- **`entity.Landed`** and **`entity.HitWall`**: events the entity sends as a `move` comes down onto the ground after a move in the air, and as a move starts touching a wall going across (not again while it keeps pushing into it). Hear them with `link`, for a landing's dust or a bump's sound: `link entity.Landed: landed;` to `method landed() { … }`. They're heard when the code that moved it ends, as Cas's own `send` is. Its first move only finds where it stands, so standing on the ground from the start isn't landing.
- **What moves is its collider's box,** upright on its place however the entity is turned, so leaning into a walk doesn't sink it into the ground. An entity with no box moves as a point at its place. It's blocked only by colliders sharing one of its layers (a point is on layer 1), and never by its family: its own, its parents', grandparents' and so on up, or its children's, grandchildren's and so on down. So a sword's box under a character doesn't hold it up, and a sailor walks on a ship's deck without the ship's own box holding it. Brothers and sisters (children of the same parent) still block each other.
- **One-way colliders block only from above:** it lands on one coming down onto it, and jumps up through it from below. Walking into its side doesn't stop it.
- **`entity.dropDown()`**: the one-way platforms it stands on stop holding it until it has fallen clear of them, so it drops through. Solid ground under it still holds it. Which key does it is the game's choice; Down and Jump together, say:

```
is entity.isOnGround() && Input.isPressed(Action.Jump)? then {
    is move.y < 0? then {
        entity.dropDown();                -- Down and Jump: through the platform
    } or {
        rising: JUMP;
    }
}
```
- **Moving platforms:** a collider with "Carries what stands on it" ticked (Properties' Collider card) takes along whatever ends its `move` standing on it, by however far the platform moved this tick, however it was moved: by its own code setting `entity.position`, by its parent, or by hand. The carrying happens at the start of the carried one's next `move`, before its own distance, so move every tick, as above. Walls still stop it while carried. Being pushed from the side by a moving platform comes later.
- **Something it's already inside doesn't hold it,** so it can always get out (after being moved by hand, say).
- **Lines (hills and slopes):** a line is met by the middle of the entity's feet. It walks along a line up and down slopes as steep as the game's **Steepest slope** (File › Project settings, 50° as made), staying on the ground, so `isOnGround()` stays `true` going downhill. A steeper slope stops it like a wall while it walks (`hitWall()`); from the air it lands on any slope. Like a one-way platform, a line lets it jump up through from below, and `dropDown()` drops through it.

## The ready-made character

A character (+ Component › Character) walks, jumps and falls by itself, the way a platformer's hero does, so a game doesn't have to write the code above. Its card sets how it feels:

- **Seen from the side or from above.** From the side (as made) it runs across, jumps and falls, as below. From above it walks every way with its axis, never faster on a slant, with no jumping or falling: a game seen from overhead, a farm or a town. Walking into something sends **`entity.HitWall()`**, whichever side it meets; the Jumping settings are greyed. The Library's Top-down player template is one.

- **Run speed**, and how long it takes to **speed up** to it and **slow down** from it.
- **Jump height** and **time up** (how long it takes to reach the top). How hard it falls is worked out from them, so the jump always reaches its height.
- **Lower jump when let go:** letting go of jump early makes a lower jump.
- **Grace after an edge:** a jump pressed a moment after running off a ledge still jumps.
- **Early press:** a jump pressed a moment before landing jumps as it lands.
- **Fastest fall.**
- **Its actions:** it runs with an axis (Move, as a new project has it), jumps with a button (Jump), and drops through a one-way platform with down and jump together.

It moves each tick before game code, so code sees where it got to.

```
module Hero {
    link entity.Jumped: jumped;
    link entity.Landed: landed;
    method jumped() {
        print("hup");                     -- a jump's sound
    }
    method landed() {
        print("thud");                    -- a landing's dust
    }
    method ride() {
        entity.characterOn: false;        -- stops, for code to move it
    }
}
end
```

- **`entity.Jumped()`** is sent as it jumps; **`entity.Landed()`** and **`entity.HitWall()`** as its own moves land or start touching a wall, as code's `move` sends them.
- **`entity.isOnGround()`**, **`hitWall()`** and **`hitCeiling()`** say what its own last move touched while it's on.
- **`entity.push(speed)`** pushes it, as a hit knocks it back: `speed` is units a second across and up (`entity.push([-8, 6]);`). Across, the push slows by 40 units a second each second on top of its own walking, and a wall ends it; up, it leaves the ground at once and falls as after a jump. A top-down character's push slows both ways. Up to 1000 either way.
- **`entity.characterOn`** turns it off (`false`: it stops where it is, for code to move it, on a ladder, say) and on again. Turned on again, it finds where it stands afresh, so it can't jump from mid-air. Asked of an entity with no character, it's a mistake that says how to give it one.
- **Seeing its jump:** while a character is picked, the view draws its jump the way it faces: how high, how far across at full run, and the grace after an edge, so a level is built to fit it.

## Line traces

A line trace follows a line from one point to another and gives back the first collider it meets, brought in with `import Colliders, Hit, TraceOneWay from "game";`:

```
import Hit from "game";

module Patrol {
    float way: 1;
    update {
        Vector2 middle: entity.position + [0, 0.5];
        Vector2 front: middle + [way * 0.6, 0];
        Hit ground: entity.lineTrace(front, front + [0, -0.75]);
        Hit wall: entity.lineTrace(middle, front);
        is ground == nothing || wall != nothing? then {
            way: -way;                    -- the edge of a platform, or a wall
        }
        entity.move([way * 2, -1] * delta);
    }
}
end
```

- **`entity.lineTrace(from, to)`**: the first collider on the line from `from` to `to` (two points in the world), as a `Hit`, or `nothing` if the way is clear. It never meets the entity's own family (itself, its parents and children), and sees the layers the entity is on.
- **`Colliders.lineTrace(from, to)`**: the same from anywhere, seeing every layer.
- **A `Hit`** says `hit.point` (where, in the world), `hit.normal` (which way the surface there faces, a unit long, back towards `from`: `[0, 1]` for the top of the ground), `hit.distance` (how far from `from`) and `hit.entity` (whose collider it was).
- **Colliders it starts inside are passed through,** so a trace from inside the entity's own box, or anything else, gets out.
- **Three settings, each left out unless wanted, in this order:**
  - `onLayers`: the layers it sees, as a list (`[1, 2]`), instead of the entity's own (or every layer, for `Colliders`).
  - `oneWay`: how it meets one-way platforms and lines of ground: `TraceOneWay.FromAbove` (as made: only coming down onto them, as characters do, so a projectile up passes through), `TraceOneWay.Always` (from every side) or `TraceOneWay.Never` (straight through them).
  - `infinite`: `true` to carry on past `to`, the same way, until it meets something or is past every collider in the level, so `to` only gives the way.

```
Hit projectile: entity.lineTrace(gun, gun + [1, 0], [2], TraceOneWay.Never, true);
```
- **Seeing them:** while the game plays, the view's **Show › Line traces** draws every trace game code makes, for a quarter of a second each, fading: green to its end when it hit nothing, red to where it hit, with a dot there and a short orange line the way the surface faces. Ground checks, aim and sight lines can be checked by eye.

## Trigger zones

A zone is a place that blocks nothing and only notices: an entity with a Zone (Properties' + Component › Zone), a box, a circle or a freeform outline drawn teal in the view, on one or more of the 16 layers colliders use. Whatever comes in or goes out is told as events, heard through `link`:

```
import Entity from "game";

module Door {
    link entity.Entered: opened;          -- on the zone's entity
    link entity.Exited: closed;
    method opened(Entity who) {
        print("someone's at the door");
    }
    method closed(Entity who) {
        is entity.inside().count() == 0? then {
            print("the door shuts");      -- everyone has gone
        }
    }
}

module Player {
    link entity.EnteredZone: entered;     -- on whatever walks in
    method entered(Entity zone) {
        print("in a zone at {zone.position}");
    }
}
end
```

- **What it notices:** another entity's box collider sharing one of its layers and overlapping it by more than touching. Never its own family (its parents, grandparents and so on up, or its children and theirs), so a zone under an enemy, as its range, doesn't notice the enemy. Tile maps and lines of ground never count.
- **`entity.Entered(Entity who)`** and **`entity.Exited(Entity who)`**: the zone's own events, as something comes in and goes out, carrying it.
- **`entity.EnteredZone(Entity zone)`** and **`entity.LeftZone(Entity zone)`**: the same moments, sent by what came in or went out, carrying the zone. So one module on a player hears every zone it walks into, without each zone needing code of its own.
- **When:** at the start of a tick, before `update`, from where everything was when the last tick ended. Something already inside as the game starts has just come in, so it's told on the first tick. Something that goes in and out within one tick isn't told.
- **In what order:** zone by zone, in the order of the entities' numbers, and within a zone what came in or went out in the order of theirs; for each, the zone's event first, then the other's.
- **`entity.inside()`**: what's inside the zone, as this tick began, as an array of entities in the order of their numbers. Asked of an entity with no zone, it's a mistake that says how to give it one.
- **Its shape, on its card:** a Box (Size and Offset, upright however the entity is turned, as a box collider), a Circle (Radius and Offset, growing with the entity), or Freeform: an outline of points that moves, turns, grows and mirrors with the entity, as a line collider does, and may bend inward but never cross itself, drawn in the view a click a point (the first point clicked closes it) and edited there: points dragged, added on an edge and deleted, the whole shape moved, scaled or deleted to draw again. And the Layers it notices. Drawn teal in the view, solid when picked and dashed when not, while stopped and while playing.
- Something removed while inside, or a zone removed, says nothing.
- **While playing,** a zone's card says what's **inside now**, by name, as `entity.inside()` would.

## The camera

The game looks through its active camera: an entity with a Camera (Create › Camera), whose place is the middle of the game's picture. Its card in Properties says what it follows, its dead zone, where what it follows sits from the middle (Player at: `-3` across keeps the player left of the middle, seeing more ahead), its smoothing, and a tile map it stays inside, so following needs no code. Game code shakes it, brought in with `import Camera from "game";`:

```
import Camera from "game";

module Crate {
    update {
        is entity.isOnGround() && entity.position.y < -10? then {
            Camera.shake(0.3, 0.5);
        }
    }
}
end
```

- **`Camera.shake(intensity, seconds)`**: shakes the active camera by up to `intensity` units, dying away over `seconds`. Shakes add up. It moves only what's seen, never the camera's place, and is the same every Play.
- **`Camera.shake(intensity, seconds, camera)`**: shakes that camera entity instead, if it has a Camera.
- **To feel the numbers,** pick the camera while playing: its card has **Try a shake**, a strength and seconds with a Shake button that does the same.
- With no camera to shake, it's a problem that says how to make one.

### Camera areas

A platformer's rooms: each a **camera area** (a box on its own entity), and a camera with **stays inside them** following the player. The camera stays inside the area the player is in, and when the player crosses into another, it slides there (over the area's slide time) or cuts (a slide of 0). An area smaller than the view one way has the camera in its middle that way. A player in no area keeps the camera in the last.

```
import Entity from "game";

module RoomMusic {
    link entity.CameraAreaChanged: entered;   -- on the camera
    method entered(Entity area) {
        print("into the room at {area.position}");
    }
}
```

- **`entity.CameraAreaChanged(Entity area)`** is sent by the camera as it comes into another area, carrying it, on the tick after (cameras move after game code). The first area, as the game starts, is told too.
- **In the editor:** + Component › Camera area on an entity makes it a room, an orange box in the view; drag the squares on its edges to size it, or type its size and offset on its card, and choose whether the camera slides in (over how long) or cuts. The active camera's card shows under it: tick **Stays inside its camera areas** there, or on the Camera card. A click on an area's edge picks it.

## Data tables

A game's data (items with their prices, crops with their days to grow, enemies with their health) is kept in data tables: rows and typed columns in a table file (`items.ctable`), made with the Library's right-click › New table and edited on its own tab like a spreadsheet. Game code reads a row's value by name, brought in with `import Item from "game";`, where `Item` is what each row of the table is:

```
import Item, Clip from "game";

export single module Shopkeeper {
    int gold: 200;
    method sell(Item which) {
        is gold >= which.price? then {
            gold -: which.price;
            print("Sold: {which.name}");
        }
    }
    init {
        sell(Item.IronSword);
        loop (Item item in Item) {           -- every row, in the table's order
            is item.price > 100? then {
                print("{item.name}: {item.price} gold");
            }
        }
    }
}
end
```

- **`Item.IronSword.price`**: the value in the row `IronSword`, column `price`. A variable holding a row reads it the same way: `which.price`.
- **The rows' IDs are a state** named after what each row is (the table's "Each row is a", `Item`), so a row can be kept in a variable or a field (`Item stock: Item.Apple;`), compared, gone through with `check`, and every row is gone through in the table's order with `loop (Item item in Item)`.
- **The columns are a data block attached to that state** (`ItemRow`), Cas's own `attach` (its rulebook's section 13), so a misspelt row (`Item.IronSwrod`) or column (`.prise`) is a mistake before the game runs.
- **Tables are fixed while the game plays:** `Item.IronSword.price: 3;` is a mistake. They're the game's design, not what happens in it: what changes (the player's gold, what's in their bag) lives in modules. A value copied out (`int price: Item.Apple.price;`) can be changed like any copy.
- **What each column gives:** a whole number an `int`, a number a `float`, words a `string`, and a clip a `Clip` (`Item.Apple.icon == Clip.Walk`), or `nothing` for a clip cell left empty or naming a clip no clips file has (the Console says which).
- **A table with no rows** still has its state, with one option standing in (`Item.NoItemsYet`), so code naming it still reads.
- **Every table in the project is there,** each named by what its rows are. One whose name another table, or the engine's library (`Clip`, `Entity`, `Input` and the rest), already has is left out, and the Console says so before the game runs, as it does for a table file that can't be read.

## Ticks

The game moves in ticks: `update`, timers and waiting code run once a tick, not once a drawn frame, so a game plays the same however fast the screen draws. **60 ticks a second unless the game's settings (File › Project settings › General) say otherwise,** for a particular feel. `delta` is always one tick's length.

## Tags

Tags are labels on entities, such as Enemy or Pickup, made in File › Project settings › Tags, or by typing a new name in + Tag under an entity's name in Properties, which puts it on too. Game code brings them in as the state `Tag`, so a misspelt one is a mistake before the game runs:

```
import Entity, Tag, World from "game";

module Turret {
    method aimAt(Vector2 at) {
        print("aiming at {at}");
    }

    update {
        Entity target: World.nearest(entity.position, Tag.Enemy);
        is target != nothing? then {
            aimAt(target.position);
        }
        loop (Entity e in World.within(entity.position, 3, Tag.Pickup)) {
            e.removeTag(Tag.Pickup);
        }
    }
}
```

- **`entity.hasTag(tag)`**, **`addTag(tag)`** and **`removeTag(tag)`**: tags change while playing too, and a change made while playing shows in the review list as any other.
- **`World.tagged(tag)`**: every entity with the tag, in the level's order.
- **`World.within(at, distance, tag)`**: those with the tag within `distance` world units of the place `at`, nearest first.
- **`World.nearest(at, tag)`**: the nearest with the tag, or `nothing` when none has it.
- Places are where entities are in the world, their parents' moves included. A tag the project's list lacks, still on an entity, is a warning in Problems.

## Other entities

Game code makes entities from the project's saved entity files (`.centity`, and sprites' `.csprite` files, which are saved entities too, made with the Level list's Save as entity file, or with New entity, which can start from a template: a platformer or top-down player, a walking enemy, a coin, a trigger, a moving platform or a checkpoint, each with its code built in), brought in as the state `EntityFile`, and reads the components on any entity by their module's name:

```
import Entity, EntityFile, World from "game";

module Gun {
    method fire() {
        Entity projectile: World.make(EntityFile.Bullet, entity.position);
        Bullet b: projectile.get(Bullet);
        b.speed: 12;                      -- its components are on it at once
    }
}
```

- **`World.make(file, at)`** makes a copy of the saved entity with its top at `at`, its children too, every component on them put on at once with the values chosen in the editor, their `init` run. It gives the new entity, or `nothing` for a file the game can't read.
- **`entity.remove()`** takes it away with its children: the modules on them are destroyed as Cas's `destroy` does (`exit` runs, timers stop), and everything holding it now holds `nothing`, so `is projectile != nothing?` asks whether it's still there.
- **`entity.get(Health)`** gives its Health (or one built on Health with `like`), or `nothing`; **`has(Health)`** says whether it has one; **`all(Health)`** gives every one.
- **`World.having(Health)`**: every entity with a Health, in the level's order.

## Text in the world

An entity with a Text (+ Component › Text) has words drawn in the world, centred on its place: a name over a villager, a damage number over a soldier. Its card has the same rows as a screen's text: Words, Text size (the letters' height in the game's pixels) and Colour. The text moves, turns and grows with its entity, is multiplied by its look's tint, and hides with it. It's drawn over the game's pictures, never behind them.

```
import Entity, EntityFile, World from "game";

module Hurt {
    method hit(int damage) {
        Entity number: World.make(EntityFile.DamageNumber, entity.position + [0, 2]);
        number.text: "{damage}";
    }
}

module DamageNumber {
    float age: 0;
    update {
        age +: delta;
        entity.position +: [0, 1.5] * delta;        -- floats up
        is age > 0.8? then { entity.remove(); }
    }
}
```

- **`entity.text`** (`string`), **`entity.textSize`** (`float`, 1 to 1000) and **`entity.textColour`** (`Colour`) read and set its words, size and colour. An entity with no Text stops the code saying to give it one.
- A damage number is a saved entity with a Text and a module like DamageNumber above: made where the hit lands, given its words, floating up and removing itself. That's a recipe for a game to write, not something the engine does by itself.

## Sound

Game code plays the project's sound files (`.wav` and `.ogg` in the Library, where a double-click plays one) by the state `SoundFile`, and music through the same module:

```
import Sound, SoundFile, Input, Action from "game";

module Gun {
    init {
        Sound.playMusic(SoundFile.Battle, 0.6);
    }
    update {
        is Input.isPressed(Action.Fire)? then {
            Sound.playAt(SoundFile.Shot, entity.position);
        }
    }
}
```

- **`Sound.play(sound, volume)`** plays a sound once, heard the same everywhere: a menu's click, a pickup. The volume is 1 as the file is unless given, 0 silent, and up to 2, twice as loud.
- **`Sound.playAt(sound, at, volume)`** plays it at a place in the world. It's heard from the middle of the game's view: loudest there, fading evenly to nothing a view's width away, and to the left or right as it is. A sound too far away isn't played at all.
- **A level's own music** is set on its Level card (Properties, with nothing picked): Music and Volume. It starts as the level does, at Play and when game code changes to it, as `Sound.playMusic` would; music its code starts straight away plays instead. A level with no music leaves what's playing alone.
- **`Sound.playMusic(music, volume)`** loops a sound as the game's music. Another piece of music fades in as the one playing fades out; the same one again carries on at its new volume. **`Sound.setMusicVolume(volume)`** and **`Sound.stopMusic()`** change and end it.
- Sounds and music pause with the game and fade out on Stop. At most 64 sounds play at once; past that, a new one isn't started. A sound whose file can't be read is a warning in the Console, and the game goes on.
- **A game runs the same with no sound card:** game code only asks for sounds, and the editor plays them. Played from the command line, nothing is heard.
- File names start with a capital, as for levels: `shot.wav` is `SoundFile.Shot`.

## Effects

Effects (particles, each made on its own tab: New effect in the Library, or a double-click on an effect file) are decoration: they never change the game. An entity plays one where it stands with its Effect component (+ Component › Effect), starting as the game does and again as each round ends: a torch, smoke from a chimney. Game code plays one once at a place, by the state `EffectFile`:

```
import Effects, EffectFile from "game";

module Bullet {
    link entity.HitWall: hit;
    method hit() {
        Effects.play(EffectFile.Sparks, entity.position);
        entity.remove();
    }
}
```

- **`Effects.play(effect, at)`** plays an effect once at a place in the world. Its particles go once they've all lived out their lives; one that bursts again and again keeps going until the game stops.
- Effects pause with the game and are gone on Stop. A hidden entity's effect isn't drawn.
- An effect whose file can't be read isn't played (Problems says why). One asked for by a name the project no longer has is a warning in the Console, and the game goes on.
- File names start with a capital, as for sounds: `sparks.ceffect` is `EffectFile.Sparks`.
- **Each play is new:** an effect's particles come from new random numbers each time it plays, and each round an entity's effect plays again, so sparks never fly the same way twice. Tick **Baked** in its Effect card (Properties, with the effect open) to keep the play its preview shows: a baked effect plays exactly that way every time.
- **Adds light** shows in an effect's preview; in the game, particles are drawn normally for now.

## Paths

A path is a line of points on its own entity; another entity follows it at a speed, back and forth, round and round, or once, waiting a moment at each point if asked: a moving platform, a patrol. Following is set on the follower (+ Component › Follows a path): which path, its speed, how it goes, where it starts (0 to 1 of the way) and how long it waits at each point. It moves before game code each tick, so code sees where it's got to. A platform on a path carries what stands on it if its collider carries.

```
import Entity from "game";

module Lift {
    link entity.PathEnded: arrived;       -- a path it goes along once
    method arrived() {
        print("top floor");
    }
    method stop() {
        entity.pathPaused: true;          -- stays where it is
    }
    method back() {
        entity.pathAt: 0;                 -- jumps to the start
        entity.pathPaused: false;
    }
}
```

- **`entity.pathPaused`** stops (`true`) or starts it where it is.
- **`entity.pathAt`** is how far along it is, 0 (the start) to 1 (the end); set it to jump there. A follower that went once and ended can go again after a jump.
- **`entity.pathSpeed`** is how fast it goes, in units a second (0 to 1000); set it to speed up or slow down.
- **`entity.pathLength`** is the length of the path it follows, in units, to read.
- **`entity.PathEnded()`** is sent once by a follower going once, as it comes to the end.
- Asked of an entity following no path, any of these is a mistake that says how to give it one.
- **`entity.follow(path)`** gives an entity a path to follow, as + Component › Follows a path does: an entity made by code (`World.make`) can follow one of the level's paths. `path` is the entity the path is on; the follower starts at its start, keeping its speed, how it goes and its wait if it followed one before (3 units a second, back and forth, if not).

```
Entity cart: World.make(EntityFile.Cart, [0, 0]);
cart.follow(World.tagged(Tag.Track)[0]);
cart.pathSpeed: 5;
```

- **A saved game keeps where each follower is,** paused or not, so a lift that went up once is still at the top when the game is loaded.
- **A follower can't follow its own path, or a child's:** the path would move with it and carry it away for ever. Put the path on another entity (a brother or sister is fine); a level file that does it says so as it's opened.
- **Making a path:** Create › Path (or + Component › Path on an entity), then click its points in the view; `Enter` ends it, clicking the first point ends it going round. Drag a point to move it, click the + between two to add one, and `Delete` takes the picked one away. Its card sets it open or round.
- **Following it:** + Component › Follows a path on the platform or patrol, then pick the path on its card. While stopped, a ring in the view shows where it starts; while playing, how far along it is.

## Projectiles

A projectile is an entity with a Projectile (+ Component › Projectile): it flies the way it faces, at its speed, every tick, and says what it hits. A gun fires one by making a saved projectile and turning it:

```
import Entity, EntityFile, World from "game";

module Gun {
    method fire(float turn) {
        Entity projectile: World.make(EntityFile.Bullet, entity.position);
        projectile.turn: turn;                  -- 0 is to the right, counting up anticlockwise
    }
}

import Tag from "game";

module Bullet {
    link entity.Hit: struck;
    method struck(Entity what) {
        what.removeTag(Tag.Alive);
    }
}
```

- **Its card:** Speed (units a second), Goes at most (units; 0 for no limit), and Stops on walls (tile maps and lines of ground) and what it hits. One that doesn't stop on what it hits goes through, telling each thing once. **Hits layers** says which collision layers it meets (every layer as made), so a side's bullets can pass through their own side; **One-way** says how it meets one-way platforms: it stops it (as made), stops it only coming down, or lets it through, so a shot up passes a girder.
- **`entity.hitsLayers`** (`Array(int)`) reads and sets the layers a projectile hits, as numbers from 1 to 16. Set it straight after making one, for a team:

```
Entity projectile: World.make(EntityFile.Bullet, entity.position);
projectile.hitsLayers: [3];                 -- the other team's layer alone
```

  On an entity that isn't a projectile, it stops the code saying so.
- **`Hit(Entity what)`** is sent by the projectile; **`HitBy(Entity projectile)`** by what it hit, both before the tick's `update`.
- **A projectile that stops, or has gone as far as it may, is taken away** once its events are heard, its modules destroyed. It ignores what it starts inside, such as the gun that made it.

## Changing levels

Game code goes to another of the project's levels, brought in as the state `LevelFile`:

```
import Entity, LevelFile, World from "game";

export single module Score {
    int coins: 0;                     -- kept from one level to the next
}

module Exit {
    link entity.Entered: leave;
    method leave(Entity who) {
        World.changeLevel(LevelFile.Cave);
    }
}
```

- **File names start with a capital in game code,** whatever the file is called: `cave.clevel` is `LevelFile.Cave`, as `bullet.centity` is `EntityFile.Bullet` and `medic.cclips` is `ClipsFile.Medic`. Two files of a kind that come out the same (`arena.clevel` and `Arena.clevel` in another folder) are a warning in Problems: code reaches only the first, so rename one. A file whose name Cas can't use (`2nd level.clevel`) is left out.
- **The level changes once this tick's code has run.** Every module on the level left ends as Cas's `destroy` ends it (`exit` runs); the new level's entities get their components, `init` and links, as at Play.
- **A `single module` is code for the whole game:** it isn't on an entity, so it's kept, with its values, from one level to the next. Keep the score, the player's health between levels and the like there. With nothing picked, Properties lists them under **Code for the whole game**, a click opening one; **+ Code for the whole game** asks a name and makes a file with a new `export single module`, its comment giving the `import` line other files use.
- **Built-in code** is code kept inside a saved entity's own file (`Slime.centity`) instead of a `.cas` file of its own, so it goes wherever the entity goes and every copy of it runs it. With the entity open on its tab and its top entity picked, + Code › Built-in code writes a module named after the file into it, puts it on the entity and opens it on its own code page, where every change is saved into the file at once and its mistakes are listed under it (a click goes to the line). It's one of the game's files like any other, named after its entity file (`Slime.centity.cas` in Problems), and a component card's Open code opens it on the code page. Unlike a `.cas` file, it has no Open elsewhere: it lives inside the entity's file.
- **Code in this level** is a plain `module` put on the level itself rather than an entity: a day and night, the level's own rules. With nothing picked, Properties shows it under Code in this level, with **+ Code for the level** and a card for each, its fields set there as an entity's are; it's saved in the level file. As the level starts playing it's put on an entity of its own called *Level code*, so it runs, is saved in saved games and ends with the level like any other component; pick that entity while playing to see its values.
- **In the editor,** the game goes on in the other level, and nothing done there is kept, by the game or by hand; the Changes tab and the status bar say so. Stop comes back to the level you pressed Play in, as it was. To change the other level, open it.

## Bones

An entity wearing a skeleton (+ Component › Skeleton) has bones game code can turn, by the state `Bone`: each skeleton's bones, by the skeleton's file's name, `Bone.Soldier.Gun`. A bone's turn is in degrees from its parent's way, as on the Skeleton page; turning a bone turns everything hanging from it, pictures and all. Turns are in the skeleton's own way, so a mirrored entity mirrors them with no change to the code.

```
import Bone, Input from "game";

module Soldier {
    update {
        entity.aimBone(Bone.Soldier.Gun, Input.pointer());   -- the gun follows the mouse
        is Input.isPressed(Action.Fire)? then {
            World.make(EntityFile.Bullet, entity.boneEnd(Bone.Soldier.Gun));
        }
    }
}
```

- **`entity.turnBone(bone, degrees)`** turns a bone, from its parent's way; **`entity.boneTurn(bone)`** reads its turn (the skeleton file's until code turns it).
- **`entity.aimBone(bone, point)`** turns a bone to point at a place in the world, however the entity stands, turned or mirrored.
- **`entity.boneAt(bone)`** and **`entity.boneEnd(bone)`**: where a bone starts (its joint) and ends, in the world: where a bullet leaves a gun.
- **`entity.setBonePiece(bone, piece)`** changes the piece of its picture a bone shows, from the state `Piece` (every piece the project's pictures are cut into): cut the guns into one picture, hang it on the gun bone, and swap guns with `entity.setBonePiece(Bone.Soldier.Gun, Piece.Rifle);`. `nothing` shows the whole picture. **`entity.bonePiece(bone)`** reads it (the Skeleton page's piece until code sets one). A piece the bone's picture doesn't have isn't drawn, as on the Skeleton page.
- **A bone of another skeleton is a mistake** that names the skeleton the entity wears, with one of its bones; so is a bone on an entity with no skeleton. A skeleton whose name Cas can't use is left out of `Bone`, as is a bone's.
- **Arms that reach follow on their own.** A bone set on the Skeleton page to reach for another (a hand for the gun's grip) turns with its parent to hold the grip after code's turns: aim the gun, and the arms follow. Turning a reaching bone or its parent from code changes nothing; turn what it holds.
- **`entity.boneClip`**: the skeleton's clip it plays, from the state `BoneClip` (each skeleton's clips, by the skeleton's file's name, `BoneClip.Soldier.Walk`). Setting another starts it from its start; setting the one playing carries on, so it can be set every tick; `nothing` stops it, the bones standing as the file has them. The Skeleton card in Properties chooses the clip it starts with.
- A bone clip played once stays on its last pose. There's no event yet as it ends (as `ClipEnded` is for a look's clips): it comes when a game needs one.
- **A bone code turns stays where code put it** while the clip moves the rest: a soldier walks with the walk clip while `aimBone` points the gun. **`entity.releaseBone(bone)`** hands it back: the clip moves it again (or, with no clip, it stands as the skeleton file has it). Put the gun down when the soldier stops aiming:

```
import Bone, BoneClip, Input, Action from "game";

module Soldier {
    update {
        entity.boneClip: BoneClip.Soldier.Walk;
        is Input.isHeld(Action.Aim)? then {
            entity.aimBone(Bone.Soldier.Gun, Input.pointer());
        } else {
            entity.releaseBone(Bone.Soldier.Gun);     -- the walk swings it again
        }
    }
}
```
- Turns and pieces set by code last until the game stops; they aren't kept in saved games yet.

## Screens

A screen is what's drawn over the game: a HUD, a pause screen, a shop. Make one with the Library's New screen, and lay it out on its page from its parts:

- **Text, pictures and bars**, which show the game.
- **Panels**, boxes to put other parts in.
- **Buttons**, words on a panel, lighter when the pointer is over them. Each can name what game code hears when it's pressed.
- **Lists**, whose parts repeat once for each item game code gives them. A text or button in a list shows `{item}` as each item's words.
- **Pop-ups**, panels that start hidden until game code shows them, drawn over everything else.

A part sits in the screen, or in a panel, list or pop-up picked when it's added (or chosen in its card's Sits in). Each part is pinned to a corner, an edge or the middle of what it sits in, so it keeps its place at any size.

**Design size:** a screen can have its own design size (the Screen card, with nothing picked), such as 640 by 360. It's laid out on that size and scaled to fit the game's picture, so it looks the same however big the window is. Without one, it's laid out on the game's picture, pixel for pixel. A level shows the screens listed on its Level card (Properties, with nothing picked) as it starts.

**Where an element goes:** its pin picks one of nine places on the game's picture (a corner, the middle of an edge, or the middle), and its offset moves it from there, in the game's pixels:

- **From an edge, an offset counts inward.** An element pinned bottom-right with an offset of 16, 8 sits 16 pixels in from the right edge and 8 up from the bottom. A negative offset pushes it out past the edge, off the picture.
- **The element's own corner lines up with its pin.** Pinned bottom-right, its bottom-right corner is what's placed, so the element grows up and to the left from there and never hangs off the edge. Pinned to the top-left, its top-left corner is placed.
- **From the middle, an offset is as written:** across to the right, and down (the picture counts down from its top). A middle element is centred on its place.
- **Words:** a text's or button's words can be in one of the project's fonts: put a `.ttf` or `.otf` file in the project and pick it in the part's Font. A font with a bold beside it, named `<Name>-Bold`, uses it for bold. Inside the words, `[b]…[/b]` makes them bold, `[colour=#e05050]…[/colour]` colours them (`#rrggbbaa` for see-through ones too) and `[wave]…[/wave]` makes their letters bob up and down; they can go inside each other. `[icon=Coin]` puts a picture among the words, as big as a letter, by the picture's name (`[icon=Ui.Coin]` for the piece Coin of the picture Ui), and `[pause 0.5]` waits half a second there while the words type out (at most 10). `[[` is a plain `[`. Anything else in brackets is shown as written.
- **Typing out:** give a text a **Typing** speed (letters a second) and, if you like, a **Typing sound**, and while the game runs its words type out a letter at a time, starting again whenever they change: a line of dialogue appearing as it's said. The sound plays on each tick a new letter comes out (but a space), `[pause 0.5]` waits there, and a picture among the words counts as one letter. Every letter keeps its place as it comes out, so words never jump to the next line. Typing goes on while the game is held. Game code hears **`TypingFinished(part)`** once all are out, can ask **`Screens.isTyping(part)`**, and **`Screens.finishTyping(part)`** shows the rest at once (a press to skip ahead); `TypingFinished` is heard then too, on the next tick. A text in a list doesn't type out.
- **To fit:** a text is on one line as made, its box as big as its words. Set To fit, and its box is its Size: **Wrap** breaks its lines at its width, **Shrink** breaks them and makes the letters smaller until they all fit, and **End with …** breaks them and ends with "…" where the box runs out. Line up puts the lines against its left, in its middle or against its right.
- **Shares of what it sits in:** an offset and a size can each add a share of the parent, as a percentage. A size of 100 % and −16 px fills the parent but for 8 pixels each side, however big the parent is.

A text's words are Cas text, and a bar's value and most are Cas numbers, read from the game every tick, with their names checked like the rest of the game's code: `Gold {Score.coins}`, a bar of `Player.hp` out of `Player.maxHp`, where `Score` and `Player` are exported single modules. Game code's library is there by name too, with no import (`{Language.text(Text.Shop.Welcome)}`, a bar of `Settings.volume()`), and a text's line breaks show in the game as on the screen page. A misspelt name is a mistake in Problems, naming the screen and the element.

Game code shows, hides and sets them, by the states `ScreenFile` and `ScreenPart`:

```
import Screens, ScreenFile, ScreenPart from "game";

export single module Pause {
    method open() {
        Screens.show(ScreenFile.Paused);
        Screens.setText(ScreenPart.Paused.Title, "Paused");
    }
    method close() {
        Screens.hide(ScreenFile.Paused);
    }
}
```

- **`Screens.show(screen)`**, **`hide(screen)`** and **`isShown(screen)`**.
- **A level change hides every screen** but those with **Stays when the level changes** ticked (in Properties, with no part picked on the Screen page) and the dialogue box while a conversation goes on, whoever showed them, then shows the new level's own, as listed on its Level card. Tick it for a screen wanted in every level, such as a HUD.
- **`Screens.setText(part, words)`** sets a text's words; **`setBar(part, value, most)`** a bar's. A text or bar that reads the game sets itself every tick, so set the others.
- **`Screens.showPart(part)`** and **`hidePart(part)`** show and hide one part, and everything in it: a pop-up, say.
- **A button is heard as the event its Pressed names** (`BuyPressed`), game-wide, when the left button goes down and comes up on it. The event carries the item of the button's list (from 0; 0 for a button not in a list) and its words as shown, so one link hears every item:

```
import BuyPressed from "game";

export single module Shop {
    link BuyPressed: buy;
    method buy(int item, string words) {
        print("bought item {item}: {words}");
    }
}
```

- **`Screens.look(part)`** gives the part's `ScreenLook`: its `offset` (pixels it's moved by, across and down), `fade` (how solid, 1 down to 0) and `scale` (how big, about its middle, 1 as made). Set them, or slide them with Cas's `tween`, and the part moves, fades or grows with everything in it, on the game's clock:

```
import Screens, ScreenPart, ScreenLook from "game";

export single module Messages {
    ScreenLook box: nothing;
    method open() {
        box: Screens.look(ScreenPart.Talk.Box);
        Screens.showPart(ScreenPart.Talk.Box);
        box.fade: 0;
        box.offset: [0, 20];
        tween box.fade: 1 over 0.25;               -- fades in
        tween box.offset: [0, 0] over 0.25 ease Ease.Out;  -- rising into place
    }
}
```

- **A part faded right out takes no clicks,** though it's still shown: hide it once it has faded, if nothing should be there.
- **`Screens.setItems(list, items)`** gives a list its items, as words: `Screens.setItems(ScreenPart.Shop.Goods, ["Sword", "Shield"]);` shows its parts twice. A list shows at most 200.

## Translations

A game's words can be in several languages. Each language has a lines file, `text/<code>.ctext` (`text/en.ctext`, `text/nb.ctext`), with a line for each key:

```
format = 1

[lines]
"Shop.Welcome" = "Welcome, {name}! You have {gold} gold."
"Shop.Bye" = "See you soon."
```

Add languages in **File › Project settings › Languages** (+ Language): each shows how much of it is translated, and its ⋯ menu makes it the main one, shows it in Translations or removes it (its file stays). **Open the Translations tab** shows every key with the main language's line and another language's beside it, a missing line marked: click a cell to type in it, Enter to keep it. **+ Key** adds a line, clicking a key renames it in every language, and a row's bin deletes it. **Export spreadsheet** writes every line to `translations.csv` in the project's folder, a column a language, for someone to translate elsewhere; **Import** reads it back.

The first of the game's languages is its **main** language, the one you write in (English as a game starts): its keys are game code's `Text`, so a misspelt key is a mistake before the game runs.

```
import Language, Text, Lang from "game";

export single module Shop {
    method greet(string who, int gold) {
        print(Language.text(Text.Shop.Welcome, ["name": who, "gold": gold]));
    }
}
```

- **`Language.text(line, values)`** gives the line in the player's language, with each `{name}` filled from `values` (a keyed array; leave it out for a line with none). **Where the player's language has no line yet, the main language's is used**, so a game works before it's translated.
- **`Language.use(Lang.Nb)`** changes the player's language, and **`Language.current()`** says which it is: the main one as the game starts.
- **On a screen,** a text's words can read a line like any value: `{Language.text(Text.Shop.Welcome)}`. Subtitles are lines like any other, in the player's language.
- A key is parts of letters, digits and `_`, each starting with a letter, joined by dots. A key that's the start of another (`Shop` beside `Shop.Welcome`) is left out of `Text`, since game code couldn't tell them apart.

## Conversations

A conversation is a file, `<name>.cconv` (`talk/Gardener.cconv`), of nodes linked by their IDs: **lines** (who says them, and the words), **choices** (options for the player, each leading somewhere), **branches** (the first route whose condition is met, a route with no condition always met, or `otherwise`) and **ends**. Each node can have **effects**, and each option effects of its own. Conditions and effects are lines of game code, checked with the rest of the game's code: a misspelt name is a mistake of the conversation's before the game runs, naming the place (`check.route1.if`). **Open it from the Library** (New › New conversation makes one) to edit it on its page: nodes on a graph, each showing all its words and growing to hold them, each way out its own labelled dot, dragged to the node it leads to (let go on nothing, a search offers a new node or one already there to join; a wire dragged back from a node's input finds what leads into it); the picked node's words, options, conditions and effects in Properties; the project's conversations and speakers down the left. The file it saves reads like this:

```
format = 1
start = "hello"

[[node]]
id = "hello"
kind = "line"
speaker = "Mira"
text = "Oh! A new face in the village."
effects = ["Farm.met: true;"]
next = "menu"

[[node]]
id = "menu"
kind = "choice"
[[node.option]]
text = "I brought your seeds."
condition = "Quest.hasSeeds"
locked = true
to = "thanks"
```

Speakers are made on the Conversation page (+ Speaker), each with a portrait, and kept in the project file. Their names are game code's `Speaker`, and the conversations' are `Conversation`.

```
import Dialogue, Conversation, Speaker, LineShown from "game";

export single module Gardener {
    link LineShown: said;
    method talk() {
        Dialogue.start(Conversation.Gardener);
    }
    method said(Speaker who, string words) {
        print("{who}: {words}");
    }
}
```

- **One conversation runs at a time:** `Dialogue.start` ends the one running. **While it runs, the game is held** (`World.hold("Dialogue")`), unless its file says `holds_game = false`.
- **The dialogue box shows it to the player:** a box along the bottom with the speaker's portrait, name and words typing out, and the choices above it on the right, a locked one greyed (in every language alike), each choice's words made smaller where they'd run out of its button. The player moves it on with the game's **Accept** action, or **Jump** in a game without one (Space or the pad's A as made), or a click on the box: the first press finishes the words typing, the next moves on. **Move** up and down goes between choices, and Accept or a click takes one. The press that starts a conversation never also moves it on, and the press that ends one never also starts it again (a villager whose Accept starts their conversation).
- **To restyle the box,** make a screen called `Dialogue` with parts named `Box`, `Portrait`, `Name`, `Words` and `Choices`, and in `Choices` a button whose words are `{item}`, heard as `DialogueChose`: the engine fills yours instead. **To draw a box of your own** in game code, call `Dialogue.useBox(false)` and use the calls below.
- **`Dialogue.next()`** moves on from a line, **`Dialogue.choose(n)`** takes the nth option shown (counting from 1) and **`Dialogue.close()`** ends it. `isRunning()`, `current()`, `speaker()`, `words()`, `options()` and `isOpen(n)` say where it is.
- **What happens is heard as game-wide events** at the start of the next tick: `DialogueStarted(Conversation)`, `LineShown(Speaker, string)`, `ChoicesShown()` and `DialogueEnded(Conversation)`.
- **A locked option** is shown, but can't be chosen while its condition says no; any other option whose condition says no isn't shown.
- **A line's words are in the player's language:** the lines files' `Gardener.hello` (an option's `Gardener.menu.option1`), or the conversation's own words where there's none yet.
- **A condition or effect that goes wrong counts as no,** and is said in the Console naming the conversation and the place. A walk that goes round more than 1,000 nodes without the player, or leads to a node that isn't there, ends the conversation and says why.
- Inventories, quests and shops are the game's own code: a conversation's conditions and effects call it.

## Holding the game still

A conversation, a shop or a menu can hold the game still while it runs: the world's things stand where they are, while code for the whole game, the screens and what you choose go on, so the box can type out and the player can answer.

```
import World from "game";

export single module Shop {
    method open() {
        World.hold("Shop");
    }
    method close() {
        World.release("Shop");
    }
}
```

- **`World.hold(why)`** holds the game still; **`World.release(why)`** lets go of that hold; **`World.isHeld()`** says whether anything holds it. Each hold has its reason, so a conversation and a pause menu each hold and let go without undoing the other's: the game runs again once every reason has let go.
- **What stands still:** every entity that doesn't keep running. Its modules' `update` doesn't run, and their timers (`after`, `every`), `wait`s and tweens stand still; its clips stay on their frame; it doesn't move by its ready-made character, its path or as a projectile. Let go, each carries on from exactly where it stopped, as if no time had passed for it.
- **What goes on:** code for the whole game (`single module`s), the screens and their tweens, sound and effects, and every entity whose **`entity.keepsRunning`** is `true` (and its children): the person talking, say, so their clip and code carry on. Held modules still hear events and their methods still run when called.
- **A hold starts on the next tick:** code that holds the game in its `update` finishes that tick as it is.
- Cas's cooldowns count the game's own clock, which goes on, so a held module's cooldown can be ready when it's let go. A saved game doesn't keep holds: hold again after loading, as your code knows why.

## The player's settings

The player's language, how fast words type out and how loud the game is are **kept between runs**, in `settings.toml` in the game's saves folder (while playing in the editor, the project's `.saves` folder). A game's options menu sets them; the next time the game starts, they're as the player left them.

```
import Settings, Language, Lang from "game";

export single module Options {
    method quieter() {
        Settings.setVolume(Settings.volume() - 0.1);
    }
    method fasterWords() {
        Settings.setTextSpeed(2);
    }
    method norsk() {
        Language.use(Lang.Nb);
    }
}
```

- **`Settings.volume()`** and **`setVolume(loudness)`**: how loud everything is, from 0 (silent) to 1 (as made). Every sound and the music follow it, the music at once.
- **`Settings.textSpeed()`** and **`setTextSpeed(speed)`**: how fast words type out, 1 as each text was made, 2 twice as fast, from 0.25 to 10.
- **`Language.use(…)`** is kept too, so a game starts in the language the player chose last.
- A number out of range is brought in, and a settings file that can't be read is set aside for the settings as made.

## Saving and loading

```
import World from "game";

export single module Menu {
    method save() {
        World.saveGame("Slot 1");
        Save.write("score", Score);       -- code for the whole game saves itself
    }
    method load() {
        is World.hasSave("Slot 1")? then {
            World.loadGame("Slot 1");
        }
    }
}
```

- **`World.saveGame(name)`** keeps the level as it is: its entities, where they are, their parts, and every module on them with its fields and state. It's written once the tick's code has run.
- **`World.loadGame(name)`** puts it all back once the tick's code has run, as going to another level does: the modules now on entities end, and the saved ones are put on again, `init` run, then their saved values put back.
- **`World.hasSave(name)`** says whether there's one. A name is letters, digits, spaces, `_` and `-`.
- **Single modules aren't on entities,** so they save themselves with Cas's own `Save.write` and `Save.read`, kept in the same folder. A field holding another module is saved as `nothing`, as Cas's `Save` does.
- **While playing in the editor,** saves go in the project's `.saves` folder, hidden from the Library; loading one keeps nothing done in it, as with going to another level.

## States and timers

Cas's own states and timers run on the game's ticks, so they behave the same at any frame rate and at any ticks a second:

```
state Phase = [Patrol, Chase];

module Guard {
    state: Phase.Patrol;
    update Patrol {
        is stateTime > 2? then {
            state: Phase.Chase;            -- exit Patrol runs, then enter Chase
        }
    }
    enter Chase {
        after 0.5 {
            print("Halt!");
        }
    }
}
```

- **`stateTime`** counts the game's time in the current option. In a tick's `update` it's the time before that tick, so it's 0 in the first one and passes 0.5 in the 31st at 60 ticks a second.
- **`after` and `every`** count ticks too: `after 1` runs on the 60th tick at 60 ticks a second and on the 30th at 30; `every 0.25` four times a second either way.
- **Paused, nothing counts:** the game gets no ticks, so timers and `stateTime` wait, and Step moves them on by one tick.
- **New code put in while the game runs keeps them:** a module stays in its option (no `enter` again) and its running timers keep counting.

## Tweens and springs

Cas's own tweens and springs (since Cas 0.26) work on the engine's values like any other, on the game's clock, so they pause, step and stop with the game:

```
tween entity.position: [4, 0] over 1 ease Ease.InOut;       -- a door sliding open
tween entity.position.y: 0.2 over 0.8 back and forth forever; -- a pickup bobbing
```

A `Spring` (`Spring cam: 0.3;`, then `at: cam.follow(at, target, delta);`) follows a moving target smoothly. A field holding a `Spring` or a `Tween` shows as words among a component's live values while playing.

## Random numbers

`Random` uses the engine's seeded numbers. A new project takes a new seed each Play, so a shuffle deals a new board every time; the Console says which seed, so a run worth seeing again can be played again: tick **The same each Play** in File › Project settings and type it in as **Random seed**. With it ticked, the game plays the same every run.
