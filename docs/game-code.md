# Game code's library

What Cas code can use in Cascade Engine. The Cas language itself stays apart from the engine (its rulebook's section 18, "Running inside a host"): everything here is the engine's own library, added like an API, never new words in the language.

The manual (`docs/manual`, the program's **Documentation**) teaches these a part at a time; this is the whole list, in one place. Ready-made game code for what every platformer writes (health, hazards, checkpoints, things to collect, doors and keys) is in [recipes.md](recipes.md).

## A module's entity

A module put on an entity reaches it through `entity`, a field the engine fills:

```cas
module Walker {
    update {
        entity.position +: [1, 0] * delta;
    }
}
end
```

- **Its parts are fields, changed with `:`** like any other value: `entity.position` (a `Vector2`), `entity.turn` (degrees, anticlockwise), `entity.size` (1 as made) and `entity.mirrored` (`true` or `false`). A child's are relative to its parent.
- **Its family:** `entity.parent` is the entity it's a child of (`nothing` for none), and `entity.children()` an `Array(Entity)` of its children, in the order they were given it. A soldier reaches its own gun and health bar through them, rather than looking across the whole level:

```cas
import Entity, Tag from "game";

module Soldier {
    update {
        loop (Entity child in entity.children()) {
            is child.hasTag(Tag.Gun)? then { child.turn: 45; }
        }
    }
}
end
```

  Setting `entity.parent` moves it to another parent, or to none with `nothing`. It keeps its place, turn and size relative to its parent, so it jumps along with it: set its `position` after to place it in the new parent's hand. A parent can't be the entity itself or one of its own children; the code stops saying so. What the game changes is put back when it stops.
- **Turns are in degrees,** as every rotation in Cas is; the engine keeps its own measure underneath.
- **A module put on entities is a plain `module`,** a template: the engine makes one for each entity it's on. Code that lives on its own, with no entity (a score keeper, a shop), is a `single module`, made once as the game starts and used by its name. Others use it once it's exported (`export single module Score`): screens and conversations then use it by its name, and another `.cas` file brings it in first (`import Score from "Score";`, the file's path without `.cas`); importing one that isn't exported is a mistake naming the file to add `export` to. Putting a single module on an entity stops the game with a message saying so.
- **Written in Cas 0.47.** A game file can't be named `game.cas`, the library's own name. A module names itself `self` (`send Died(self);`, `destroy self;`). A state's option can be written without the state's name where Cas knows the state (`mood: Busy;`). A game can keep Cas libraries in a `libraries` folder in its project, each a folder with its own `main.cas`, used by name (`import Button from "cas-kit";`).
- **`Json.write(value)` and `Json.read(text)`** turn values into JSON text and back. `Json.read` given text that doesn't fit gives `nothing` and a warning in the Console, naming the file and line; it stops no code.
- **Turned values:** a rotation may print as another way of writing the same turn, so compare rotations with `==`, never by their printed words.
- **Slices** take where to start and where to stop, the stop included, for text and lists: `"blåbær".slice(2, 3)` is `åb`.
- **While the game plays,** Properties shows an entity a field holds by its name, and the Level card's Code for the whole game shows each single module's values live, to watch and to try (`Game.money`).

## Components: settings in Properties

A plain `module` in any of the game's `.cas` files is a **component**: + Code in Properties puts it on the entity picked, as does dragging its file from the Library onto an entity or onto Properties. + Code's New code file… asks a name, makes the file with a module of that name and puts it on the entity at once. Its fields are its settings there, chosen for each entity and saved with it, in the level or the `.centity` file. The file is named after the entity (`Knight.cas`, or `Game.cas` for the whole game's code) and goes in the project's `code` folder if it has one, otherwise its top folder; the window says where. Code opens on the editor's own code page, on a tab of its own: `Ctrl + S` saves it, and then its mistakes are listed under it (a click goes to the line). Open elsewhere, at its top, opens the file in the computer's own program for `.cas` files instead.

```cas
import Animation from "game";

module Walker {
    group "Moving";
    float speed: 5 (0..10, "How fast it walks, in units a second");
    int lives: 3;
    group "Looks";
    Colour tint: "#59A1E0";
    Animation idle: Animation.Idle;
    private float rising: 0;          -- not a setting: the walker's own
    init {
        print("{speed}");                 -- the value chosen for this entity
    }
}
end
```

- **Every `.cas` file in the project's folder is the game's code,** loaded together, so a component needn't be exported. Two files exporting the same name can't be loaded together: Problems says so, and taking `export` off one is the fix.
- **The values chosen are given before `init` runs,** so `init` sees them. A field no value was chosen for starts as its code says.
- **What Properties shows:** a whole number or a number as a box (with a slider for a range), `bool` as a check box, `string` as words, `Vector2` as X and Y, `Colour` as a colour, and one of a state's options (the game's own, or `Animation`, `Look`, `Action` and the rest) as a dropdown. Other types (arrays, modules, entities…) are set in code, and Properties says so.
- **Hints** (Cas's own, its rulebook's section 13): a range keeps the slider (and what's typed) inside it, though code may set any value; a tip is written under the field, with the range; `group "…";` puts the fields after it under a heading. Private fields aren't settings.
- **A field renamed, removed or changed in code keeps the value saved for it,** unused, until it comes back or is forgotten on the card (Forget it); Problems says which. A component whose module is gone from the code is kept too, and isn't put on its entity while playing.
- **An entity has one of each module.** The game's mistakes show in Problems before Play, and Play doesn't start while there are any.
- **A `single module`** isn't a component: it's made once as the game starts.
- **A mistake found while the game runs** (asking a bone of an entity with no skeleton, a cell of one with no tile map) stops that module's code there, and the game goes on: the Console says it in red, with the file and line, and so does the status bar. A player that stops moving has its reason there.
- **While the game plays,** picking an entity shows each component on it as a live card (marked ● Live): every field, private ones too, with its value now, changing as the game runs. A number, a tickbox, words or a `Vector2` can be typed in to try it, as game code would set it; a value that doesn't fit changes nothing and the status bar says why. Like everything the game does, it's put back on Stop. Other values (modules, timers…) are shown as words, and a list, a grid or a data block opens with a click to show what's in it.
- **A `.cas` file saved while playing goes into the running game** within a second or so, between two ticks: every module keeps its values, new fields get their starting values, and the top of the file doesn't run again. The Console says what changed. New code with mistakes changes nothing, and the game goes on with the code it had.

## Events

Game code hears what happened through Cas's own events (its rulebook's section 14, "Events"), never by asking every tick. A module links an event to one of its methods with `link`, and the method runs when the event is sent:

```cas
import Camera, Animation, FrameEvent from "game";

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
| `entity.Frame(FrameEvent frameEvent)` | a frame with a frame event comes to show | Animations |
| `entity.AnimationEnded(Animation animation)` | an animation played once comes to its end | Animations |
| `entity.Struck(Entity what, Hitbox with)` | one of its hitboxes strikes something | Animations |
| `entity.StruckBy(Entity attacker, Hitbox with)` | another's hitbox strikes it | Animations |
| `entity.Landed()` | a `move` comes down onto the ground after one in the air | Moving against colliders |
| `entity.HitWall()` | a `move` starts touching a wall going across | Moving against colliders |
| `entity.Touched(Entity other)`, `Parted(Entity other)` | it touches something, and no longer does | Bodies |
| `entity.Bumped(Entity other, Bump how)` | it comes together with something at speed | Bodies |
| `entity.Rested()`, `Woke()` | its body comes to rest, and wakes | Bodies |
| `entity.Crushed(Entity by)` | something pressed it with nowhere to go | Bodies |
| `entity.JointBroke()` | its joint is pulled too hard | Joints and carrying |
| `entity.Dropped(Entity what)` | what it carries is left behind | Joints and carrying |
| `entity.Broken()` | a hit breaks it | Breaking |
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

An animation's events, the zones' and the mouse's are heard at the start of a tick, before `update` (the animations' first, entity by entity, then the zones', then the mouse's); a move's are heard when the code that moved ends.

**The game's own events** are Cas's, as its rulebook has them:
- **A game-wide event** (`event Scored(int points);` at the top of a file, `export`ed to share it) is sent by anyone (`send Scored(5);`) and heard by every link to it, whichever entity the module is on: a coin sends it, the score and the crowd hear it.
- **A module's own event** (`event Opened();` inside it) is sent only by that module, and heard by links to that very module.
- **Another entity's events** are linked through an `Entity` that names it, such as a line trace's `hit.entity`: `link watched.Landed: sawLanding;`, and `unlink` to stop.

```cas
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
- Another entity's modules are reached with `other.get(Door)` ("Other entities" below), and their own events linked through what it gives.

### Links made in the editor

A link can also be kept with the level instead of written in code: one entity's event (its own, such as a zone's `Entered`, or one of its components', such as `Door`'s `Opened`) to a method of a component on another entity, or the same one (`Door.open` on the gate). It's made as the game starts, after every component is on its entity, exactly as `link` written in the component's code makes one, so the method runs each time the event is sent, with what it carries.

- The method must take exactly what the event carries: `Entered` carries an `Entity`, so the door's method is `method open(Entity who)`.
- A link that can't be made (an entity deleted, a component removed, an event or method renamed, or a method taking something else) isn't dropped: Problems says what broke and how to fix it, and at Play the Console says it wasn't made, and the game goes on without it.
- They're made and seen in the Links tab, beside Properties: + Link, then the event, the entity it goes to (from a list, or by dragging the form's link handle onto it in the view) and one of its components' methods, only those taking what the event carries being offered. A level keeps them as `[[entity.sends]]` (crates/game/src/level.rs says how).

## Input

Read by the game's own action names, brought in with `import Action from "game";`. A new game has two, Move (an axis) and Jump (a button); File › Project settings › Actions adds more, renames them and gives them keys, mouse buttons and gamepad buttons, each set by pressing it. They're kept in the project file, and `Action` follows at once. Renaming an action leaves the code using its old name with a mistake to fix, in Problems:

```cas
import Input, Action from "game";

module Gun {
    update {
        is Input.isHeld(Action.Fire)? then {
            shoot();                       -- full auto: every tick it's held
        }
    }
    method shoot() {
        print("bang");
    }
}
end
```

- **In the editor, the game hears the mouse and keys only while its Game tab is in front** (Play brings it forward). **Shift + Esc** lets go: the game runs on, and the level comes forward to pick and move things while it does; click the Game tab to play again. Plain Esc is the game's own.
- **`Input.isPressed(action)`**: `true` on the one tick the action starts (a jump, a single projectile).
- **`Input.isHeld(action)`**: `true` on every tick it's down (charging, running, full-auto fire).
- **`Input.isReleased(action)`**: `true` on the one tick it's let go (letting a charged jump go).
- **`Input.axis(action)`**: a `Vector2`, each part from -1 to 1 (a stick, or keys for moving).
- **`Input.vector(left, right, up, down)`**: a `Vector2` made from four actions, as moving with four keys or buttons is set up: `Input.vector(Action.Left, Action.Right, Action.Up, Action.Down)`. Up and right are positive. Each action counts all the way while it's held (an axis action by how far it's pushed), and the direction is never longer than 1, so walking on a slant is no faster, and a stick's small tilt still walks slowly. Cascade's code page shows the game's actions in purple.
- **`Input.pointer()`**: where the mouse points in the world, a `Vector2`, through the game's camera: for aiming (`entity.aimBone(Bone.Soldier.Gun, Input.pointer())`). It keeps the last place the mouse was over the game, and is `[0, 0]` until then. Playing from the command line, a script's `point` lines move it (docs/command-line.md).
- **`Input.isOnScreen()`**: whether the mouse is on a screen's button, panel or pop-up rather than on the world. While it's on a screen that shows something to click, the mouse's buttons don't start actions, so a click on a hotbar isn't a swing too; one held since before goes on being held.
- **`Input.pointer()` and the left button make clicking and dragging:** see "The mouse on game things" below, and a screen's buttons under Screens.
- **One key can be in two actions,** such as W in both Move and Jump: pressing it sets off both, the same tick. The Input page notes it under the table, in case it's a slip, but it's never a mistake.
- A misspelt action is a mistake before the game runs, since `Action` holds only the game's own actions.
- **An action's name must be one Cas can use:** letters, digits and `_`, starting with a letter, and not one of Cas's own words (`end`, `is`, `wait` and the rest). One that isn't is left out of `Action`, with a note saying so; the others still work.
- **`Input.rumble(strength, seconds)`** rumbles the gamepad, from 0 to 1, dying away.

### The mouse on game things

An entity can be clicked and dragged through its trigger zone, or else its box collider: a coin to pick up, a villager to talk to, a card to drag. It hears:

- **`PointerEntered`** and **`PointerLeft`** as the mouse comes onto it and goes off it: to light it up, say.
- **`Clicked`** when the left button goes down and comes up on it.
- **`DragStarted`** when the button goes down on it and the mouse moves 3 game pixels or more, and **`DragEnded`** when it's let go, wherever that is. Between the two, follow `Input.pointer()`.

```cas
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

```cas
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
end
```

- **`entity.tint`** (a `Colour`) is multiplied with each pixel: it colours or darkens a picture (`[1, 0.5, 0]` for orange, `[1, 1, 1, 0.5]` for half see-through), but can't make one lighter. `nothing` is untinted.
- **`entity.flash`** (a `Colour`) is laid over each pixel after the tint, by its own see-through: `[1, 1, 1, 0.8]` turns a picture nearly white, as a hit's flash does, keeping its outline. `[1, 1, 1, 0]` or `nothing` is no flash.
- **`entity.piece`** is the piece of its picture it shows, from the state `Piece`: every piece the project's pictures are cut into, by name (brought in with `import Piece from "game";`). `nothing` shows the whole picture. Setting it also takes away a shape cut out in the sprite's Atlas, so the piece is what shows. A piece its picture doesn't have shows the placeholder slime, as a missing picture does. A look that plays animations shows its animation's frames instead, whatever its piece.
- **`entity.stretch`** (a `Vector2`) stretches its picture across and up from the middle of its feet, on top of its size: `[1, 1]` as made, set on the Look card's Stretch row too. Only the picture stretches: its collider and children keep the entity's size. **A bar in the world** (a crop growing, a health bar over an enemy) is a child with a plain picture, its stretch set from code as it fills: `bar.stretch: [grown / ripe, 1];`. Stretched 0 to 1000 times either way.
- **`entity.visible`** (`true` as made, unless Visible is unticked on its Look card, for something hidden as the game starts, such as a secret door): `false` hides the entity and all its children. They're still there: they move, block and hear events as before, and only aren't drawn. Reading it gives the entity's own setting, not its parent's.
- An entity with no picture (no look) has no tint, flash or piece: reading gives `nothing`, and setting changes nothing.
- All of these are kept in saved games, and put back when the game stops, as everything it does is.
- **`entity.palette`** is the palette its picture is drawn in, from the state `Palette` (File › Project settings › Palettes), or `nothing` for its own colours.
- **`World.setLook(Look.Winter)`** shows everything whose sprite sheet or animations have a look by that name in it, and `World.setLook(nothing)` each one's own picture. **`World.look()`** reads it.

## Light

A Light (+ Component › Light) shows where the level is dark. `World.setLight(colour)` says how dark: the whole picture is multiplied by the colour, `[1, 1, 1]` for daylight, `[0.35, 0.4, 0.6]` for a blue evening. **`World.light()`** reads it. It stays from one level to the next, and is kept in saved games.

- **`entity.lightOn`** (`bool`), **`entity.lightReach`** (`float`, in units) and **`entity.lightColour`** (`Colour`) read and set an entity's light.

## Trails

- **`entity.trailOn`** (`bool`) turns a Trail (+ Component › Trail) on and off: copies behind a dash, or a ribbon behind a sword. It starts off. Turned off, what's there fades away. An animation can turn it on by its frames instead, on the Animations page.

## Draw order

What's drawn in front of what. The project has **draw layers**, back to front, in File › Project settings › Rendering › Draw layers: a new project has Background, Default and Foreground. A higher layer is always in front of a lower one. A layer is either **sorted by where things stand** (whoever stands lower on screen is in front, so a character walks behind a tree and in front of it again; Default is) or keeps things in order (Background and Foreground). Layers are added, renamed, moved and deleted there; one is the default.

Each entity's **Draw order** card in Properties has:

- **Layer**: one of the project's, or *The default layer* (*Same as its parent* for a child). A child that doesn't choose is drawn with its parent, just in front of it.
- **Order**: a higher order is in front on its layer, before where things stand counts. Right-click an entity for Bring to front, Bring forward, Send backward and Send to back.
- **Sort point** (on a layer sorted by where things stand): how far above its feet, in units, the line is that it's sorted by. A house sorted by its front wall, a unit or two up, has people walk behind it above that line and in front of it below. The line shows dashed in the view while it's picked.

A tile map that doesn't choose a layer is ground: behind everything else on its layer, but for tiles whose sprite sheet piece has **Stands up** ticked (a tree, a house), which are in front of whoever stands above their pivot and behind whoever stands below. One that chooses a layer sorted by where things stand sorts cell by cell, so walls drawn with tiles stand in front of what's above them and behind what's below. A parallax layer that doesn't choose one is drawn behind (or, with In front, over) every layer, as before; one that does is drawn on it. An effect is drawn on its entity's layer, in front of what stands beside it. Text in the world and screens are drawn over the game.

Game code reads and sets the same, with the project's layers in the state `DrawLayer`:

```cas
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
end
```

- **`entity.drawLayer`** (a `DrawLayer`): `nothing` is its parent's, or the default.
- **`entity.drawOrder`** (an `int`, -9999 to 9999) and **`entity.sortPoint`** (a `float`, in units, up to 1000 either way).
- A layer an entity names that the project hasn't is drawn as the default one, and Problems says so.

## Animations

An entity whose look plays animations (chosen in Properties) is steered by its own animations' names, brought in with `import Animation, Look, FrameEvent, Facing from "game";`:

```cas
import Input, Action, Animation, FrameEvent from "game";

module Walker {
    link entity.Frame: onFrame;           -- hears its own entity's frame events
    update {
        Vector2 move: Input.axis(Action.Move);
        is move == [0, 0]? then {
            entity.animation: Animation.Idle;
        } or {
            entity.animation: Animation.Walk;
        }
    }
    method onFrame(FrameEvent which) {
        is which == FrameEvent.Step? then {
            print("step");                 -- a foot landed
        }
    }
}
end
```

- **`entity.animation`**: the animation its look plays. Setting another starts it from its first frame; setting the one playing carries on, so it can be set every tick.
- **`entity.look`**: the animations' look it's shown in (`Look.Red`); `nothing` for the animations' own picture.
- **`entity.animations`**: the animations file its look plays, from the state `AnimationsFile` (the project's animations files, by name). Setting another swaps every animation at once, such as a soldier changing class as they respawn: `entity.animations: AnimationsFile.Medic;`. The animation, look and way it faces carry on by their names, so give each class's file the same animation names (`Run`, `Idle`). On an entity whose look plays no animations, it stops the code saying to choose its animations in Properties first.
- **`entity.facing`**: the way it faces (`Facing.Right`, `Facing.Down`, `Facing.UpLeft` and the rest), for animations made to face four or eight ways; the nearest way the animation has is shown.
- **`entity.Frame`**: an event the entity sends as a frame with a frame event comes to show (a foot landing, a sword's swing hitting), once each time, carrying which (`FrameEvent which`). Hear it with Cas's own `link`, written in the module (`link entity.Frame: onFrame;`), to a method taking a `FrameEvent`. It's heard at the start of the tick the frame comes in, before `update`, so `update` sees what it changed. A frame event whose name Cas can't use isn't sent.
- **`entity.AnimationEnded`**: an event the entity sends as an animation played once (not looping) comes to its end, its last frame's time up, carrying which animation (`Animation animation`): a swing done, back to standing. Heard like `Frame`, at the start of that tick, after the animation's last frame events. An animation that loops never ends. Setting the animation that's already on changes nothing, even after it has ended: to play it again, set another one first (`entity.animation: Animation.Idle;`), then set it again.
- **A frame held longer:** on the Animations page, a frame's right-click menu sets how long it shows, 1 to 4 steps of the animation's speed (a wind-up held for 3, say). The strip shows it as `2 ×3`. Its frame event comes once, as it starts, and an animation played once ends when its last frame's time is up.

```cas part
link entity.AnimationEnded: swung;
method swung(Animation animation) {
    entity.animation: Animation.Idle;               -- the swing is done
}
```
- `Animation`, `Look` and `FrameEvent` hold the names in the game's own animations files, so a misspelt one is a mistake before the game runs, as with `Action`. A name Cas can't use is left out, with a note saying so.
- An entity whose look plays no animations has no animation: reading gives `nothing`, and setting changes nothing. An animation that isn't in the entity's own animations file shows the placeholder slime.


### Hitboxes

An animation can have **hitboxes**: boxes on chosen frames that strike what they overlap, so a sword's hit lands on the right frame. Each has a name (game code's `Hitbox` state), a size and offset (upright, mirroring with the entity), the frames it's on, and the layers whose colliders it strikes.

```cas
import Entity, Hitbox from "game";
import Health from "Health";

module Knight {
    link entity.Struck: struck;
    method struck(Entity what, Hitbox with) {
        Health health: what.get(Health);
        is health != nothing? then { health.hurt(1); }
    }
}
end
```

- **`entity.Struck(Entity what, Hitbox with)`**: sent by the one whose hitbox struck, carrying what it struck and the hitbox; **`entity.StruckBy(Entity attacker, Hitbox with)`**: sent by what was struck.
- **Once a swing:** a hitbox strikes each thing once from when it comes on until it goes off, however many frames it's on; on again (the animation looping), it's a new swing.
- It strikes box colliders on its layers overlapping it by more than touching, never its own family's (its parents and children, as zones). Heard at the start of a tick with the animations' frame events.
- **Making one:** on the Animations page, **+ Hitbox** adds one to the animation shown, on the frame shown. Drag its edges on the frame (it's placed from where its entity stands, the middle of the picture's bottom), and click its strip under the frames to turn it on or off for each. Its card sets its name, size, offset and the layers it hits. An animations file keeps them as `[[clip.hitbox]]`.
## Tiles

An entity with a tile map reads and paints its cells by the game's own tile names, brought in with `import Tile from "game";`:

```cas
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
end
```

- **A cell is a `Vector2` of whole numbers,** across and up from the map's place: `[0, 0]` is the cell at its place, `[-1, 0]` the one to its left. A cell given in fractions is the one they fall in.
- **`entity.tileAt(cell)`**: the tile the cell shows, or `nothing` for an empty cell, and for a tile `Tile` doesn't hold (a name Cas can't use, or one no longer a piece of the level's tile maps' pictures).
- **`entity.setTile(cell, tile)`**: paints the cell with a tile, or empties it with `nothing`. A tile that joins a set (set on its sprite sheet's page) becomes the tile of its set that fits its neighbours, and so do they, as painting in the editor does.
- **`entity.cellAt(point)`**: the cell a point in the world is in, however the map is moved, turned or sized: the cell under a player's feet, or where the mouse points. Asked of an entity with no tile map, it's a mistake that says so.
- **`entity.cellMiddle(cell)`**: the middle of a cell, in the world, as `cellAt` finds it: where to put a seed, a crop or a cursor on a cell.
- **`entity.cellSize()`**: a cell's size, across and up, in units.
- **Code on a tile map:** a sprite sheet's page has a Code card in Properties. The modules put there go on every entity whose tile map is painted with the sheet as the game starts, as if put on each with + Code: a field's crops growing, written once for every field. Their `entity` is the tile map's entity.
- **A cell's values:** the values a sprite sheet's page sets up (Properties › Cell values: yes or no, a number, or words), each cell keeping its own, saved with the level and in a saved game. `entity.cellFlag(cell, CellFlag.Tilled)` reads a yes or no (`false` until set), `entity.cellNumber(cell, CellNumber.Days)` a number (`0` until set) and `entity.cellWord(cell, CellWord.Crop)` words (`""` until set); `setCellFlag`, `setCellNumber` and `setCellWord` set them: `entity.setCellFlag(cell, CellFlag.Watered, true);`. Brought in with `import CellFlag, CellNumber, CellWord from "game";`.
- **`entity.tileHasTag(cell, tag)`**: whether the tile a cell shows has the tag its sprite sheet's page gave it (`entity.tileHasTag(cell, Tag.Farmable)`), `false` for an empty cell or one with no tag. The tags are the project's own (File › Project settings › Tags).
- **`entity.paintedCells()`**: every painted cell, row by row from the bottom, as an `Array(Vector2)`: a tile map's size, or every cell to water at once. A map of over 100,000 painted cells is too big to list: ask by cell instead.
- **What's at a cell:** `World.within(entity.cellMiddle(cell), 0.5, Tag.Crop)` finds what stands on it (Other entities).
- `Tile` holds the names of the tiles of the level's tile maps, as their pages name them (an older map's are its picture's pieces), so a game can paint a tile no cell shows yet. A misspelt one is a mistake before the game runs, and a name Cas can't use is left out, with a note saying so, as with `Animation`. The Atlas window (right-click a picture › Atlas…) names a picture's pieces so game code can use them (`Grass1`, `Grass2`…, starting with what Names start with says), and a click on a piece renames it; a picture cut before that, whose names game code can't use, has Rename them for code there. A renamed piece is renamed wherever it's shown: looks, tile maps, animations and bones, in every level and file. A tile renamed on its tile map's page is renamed wherever a level paints it, as the tile map is saved.
- An entity with no tile map has no tiles: `tileAt` gives `nothing`, and `setTile` changes nothing. What the game paints is put back when it stops, as everything it does is.
- **`entity.fillTiles(from, to, tile)`** paints every cell from one corner to the other, or empties them with `nothing`: quicker than one by one, for a level made by code.

## Colliders

Game code asks what blocks at a point in the world, brought in with `import Collider, Colliders from "game";`:

```cas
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
end
```

- **`Colliders.at(point)`**: `Collider.Solid` if anything solid is at that point, `Collider.OneWay` if only one-way colliders are (solid only from above, like a platform to jump up through), `nothing` if nothing blocks there. It sees colliders on every layer.
- Colliders are made in the editor (Properties' Collider card): a box, a circle, a pill, a freeform shape (with holes if it needs them), a tile map's painted cells, or a line. A collider of tiles can name tiles that are walked over, a floor (+ Floor tile on its card): those never block and every other painted tile does, so one tile map holds a room's floor and its walls. A shape stays upright however its entity is turned, unless **Turns with its entity** is ticked on its card or it has a [body](#bodies). With the entity picked alone, its collider can be shaped in the view too: drag a box's edge handles to size it, or a line's or freeform shape's points to move them; a + between two points adds one, and `Delete` takes the picked point away.
- **A line** is ground drawn from point to point, for hills and slopes: it's always stood on from above, like a one-way platform. `Colliders.at` gives `Collider.OneWay` on it, and nothing just under or over it.
- **Layers:** each collider is on one or more of 16 layers (layer 1 as made), ticked in the Collider card. Two things block each other only if they share a layer: put the ground on layers 1 and 2, the player on layer 1 and enemies on layer 2, and both stand on the ground while the player and enemies pass through each other. Name the layers in File › Project settings › Layers (Ground, Player, Enemies): pointing at a layer square on a card says its name.
- **`Layer.Enemies`**: a layer's number by its name (`import Layer from "game";`), so names and numbers can be used alike, anywhere a layer goes: `entity.layers: [Layer.Ground, 2]`, `hitsLayers: [Layer.Enemies]`, `onLayers: [Layer.Ground]`. It's a plain number (`Layer.Enemies == 3` when layer 3 is called Enemies), so what's read back is numbers. A name game code can't use (with a space, say) or one an earlier layer has already isn't there; the Layers tab says so under it. Renaming a layer changes its name in code too, as renaming a tag does.
- **`entity.layers`**: the layers its collider is on, as a list of layer numbers, 1 to 16, the numbers the Collider card and the level file use. Set it like its position, and read it like any list:

```cas part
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

```cas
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
- **What moves is its collider's shape,** upright on its place however the entity is turned (unless its collider turns with it), so leaning into a walk doesn't sink it into the ground. On **Full** movement (File › Project settings › Physics; new projects have it) it meets every shape as it is, turned boxes and round ones too, stands on [bodies](#bodies), rides them and pushes them; on **Legacy** it's a box, and meets only upright boxes, tiles and lines, as before there were bodies. An entity with no box moves as a point at its place. It's blocked only by colliders sharing one of its layers (a point is on layer 1), and never by its family: its own, its parents', grandparents' and so on up, or its children's, grandchildren's and so on down. So a sword's box under a character doesn't hold it up, and a sailor walks on a ship's deck without the ship's own box holding it. Brothers and sisters (children of the same parent) still block each other.
- **One-way colliders block only from above:** it lands on one coming down onto it, and jumps up through it from below. Walking into its side doesn't stop it.
- **`entity.dropDown()`**: the one-way platforms it stands on stop holding it until it has fallen clear of them, so it drops through. Solid ground under it still holds it. Which key does it is the game's choice; Down and Jump together, say:

```cas part
float rising: 0;
Vector2 move: Input.axis(Action.Move);
is entity.isOnGround() && Input.isPressed(Action.Jump)? then {
    is move.y < 0? then {
        entity.dropDown();                -- Down and Jump: through the platform
    } or {
        rising: 9;
    }
}
```
- **Moving platforms:** a collider with "Carries what stands on it" ticked (Properties' Collider card) takes along whatever ends its `move` standing on it, by however far the platform moved this tick, however it was moved: by its own code setting `entity.position`, by its parent, or by hand. The carrying happens at the start of the carried one's next `move`, before its own distance, so move every tick, as above. Walls still stop it while carried. On **Full** movement a moving platform pushes it from the side too, and it's `Crushed` when it has nowhere to go: it passes through that platform then, until it's clear of it, and can stand on it again. On **Legacy** it isn't pushed.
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

```cas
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
- **Among bodies** (on Full movement): it pushes what weighs no more than its card's **Pushes**, climbs steps as high as its **Climbs** and any lip two pixels high, is shoved by what's heavy unless it **Stands firm**, slides on what grips under 0.4, and swims in water. `Crushed` is sent when a lift or a press has it with nowhere to go.
- **Seeing its jump:** while a character is picked, the view draws its jump the way it faces: how high, how far across at full run, and the grace after an edge, so a level is built to fit it.

## Line traces

A line trace follows a line from one point to another and gives back the first collider it meets, brought in with `import Colliders, Hit, TraceOneWay from "game";`:

```cas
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

```cas part
Vector2 gun: entity.position + [0, 1];
Hit aim: entity.lineTrace(gun, gun + [1, 0], [2], TraceOneWay.Never, true);
```
- **Seeing them:** while the game plays, the view's **Show › Line traces** draws every trace game code makes, for a quarter of a second each, fading: green to its end when it hit nothing, red to where it hit, with a dot there and a short orange line the way the surface faces. Ground checks, aim and sight lines can be checked by eye.

## Bodies

An entity with a **Body** (+ Component › Body) and a collider falls, stacks, rolls and is pushed about by Cascade's own physics; one without a body that has a collider stands still. How it's set up is in the manual ([Physics](manual/physics.md)); this is what game code can do with it. Everything runs on the game's ticks and goes the same way every time.

```cas
import Entity, Bump, Material from "game";

module Barrel {
    link entity.Bumped: bumped;
    link entity.Rested: rested;
    init {
        entity.moving: [8, 4];                    -- thrown as the game starts
        entity.spinning: 180;
    }
    method bumped(Entity other, Bump how) {
        is how.speed > 10 && how.material == Material.Stone? then {
            entity.breakApart();
        }
    }
    method rested() {
        print("lying still at {entity.position.x}");
    }
}
end
```

**To read and to set:**

- **`entity.moving`**: how fast it goes, a `Vector2` in units a second. **`entity.spinning`**: how fast it spins, in degrees a second, anticlockwise.
- **`entity.weight`** (`nothing` for what its size makes it) and **`entity.gravity`**, its share of the world's: 0 floats, under 0 rises.
- **`entity.grip`**, **`entity.bounce`** and **`entity.material`** (`Material.Ice`, by the project's materials' names, or `nothing`): what its collider is like to touch.
- **`entity.frozen`** holds its body still, and it goes on as it was once it's let go. **`entity.bodyOn`** and **`entity.colliderOn`** take it out of the physics and put it back.

**To move it:**

- **`entity.knock(strength)`** pushes it once, as a hit does: a strength of 6 gives a weight of 1 a speed of 6, and a weight of 2 a speed of 3. With a place (`entity.knock([6, 0], hit.point)`) it spins it too. **`entity.knockRound(strength)`** only spins it.
- **`entity.pushOn(strength)`** and **`entity.twist(strength)`** push and twist it for this tick, as an engine does: use them in `update`. A weight of 1 needs 50 to hold it up against the world's gravity.
- Both take a third value, `true` for a strength in the body's own way round: a rocket pushes the way it points.
- **`entity.glideTo(place)`** sends one moved **By hand** to a place over the next tick, pushing what's in its way and carrying what stands on it. A second value is how it's turned there, in degrees. Setting `entity.position` instead puts it there at once, whatever is in the way; set a little on every tick, a body that falls is taken along at that speed instead, and stopped by walls.
- **`entity.rest()`** puts it to rest until something wakes it, **`entity.wake()`** wakes it, and **`entity.isResting()`** says which.

**What it touches:**

- **`entity.touching()`**: every entity it touches now. **`entity.touches(other)`**: whether it touches this one.
- **`entity.contacts()`**: each place it's touched, as a `Contact`: `contact.entity` (what's touched there, the child whose collider it is for a part of something bigger), `point`, `normal` and `push`, how hard they press. Something resting presses with 50 for each weight.
- **`entity.standsOn()`**, **`entity.groundNormal()`**, **`entity.groundMaterial()`** (for footsteps) and **`entity.wallNormal()`**: what holds it up and what it went against, for a body and for a character alike. `nothing` when there's none.
- **`entity.isPushing()`**: the body a character pushes, or `nothing`.
- **`entity.speedAt(point)`**: how fast that place on it goes. A wheel's rim goes faster than its middle.

**Its events:**

- **`entity.Touched(Entity other)`** and **`entity.Parted(Entity other)`**: once as they touch, and once as they no longer do.
- **`entity.Bumped(Entity other, Bump how)`**: they came together with some speed. `how.speed`, `how.strength` (the weight stopped, times how fast), `how.point`, `how.normal` and `how.material`.
- **`entity.Rested()`** and **`entity.Woke()`**: it came to rest, and something woke it.
- **`entity.Crushed(Entity by)`**: a character was pressed with nowhere to go. It passes through what pressed it from then on, so the game decides what that means.

**What meets what:**

- **`entity.passThrough(other)`** has two pass through each other, and `entity.passThrough(other, false)` meet again.
- **`entity.holdOnto(other)`** has a character go where something goes, as on a moving wall, until it stands on something else or **`entity.letGo()`**.
- **`entity.oneWay`** makes its collider solid only from above.
- **`entity.setShape(points)`** gives its collider a new shape, going round places from its own place; **`entity.cutHole(points)`** cuts a hole in it, and **`entity.shape()`** reads it.
- **`entity.whyApart(other)`** says in words why two don't touch, to print while making the game.

**The world's gravity** is `World.gravity()`, `[0, -50]` as made, and `World.setGravity([0, 0])` changes it for everything with a body.

## Asking the world

Beside [line traces](#line-traces), `Colliders` answers what's in a place, or in the way:

```cas
import Entity, Colliders, Tag from "game";

module Mine {
    float reach: 3;
    update {
        loop (Entity near in Colliders.inCircle(entity.position, reach)) {
            is near.hasTag(Tag.Player)? then {
                print("boom");
                entity.remove();
                return;
            }
        }
    }
}
end
```

- **`Colliders.inCircle(middle, radius)`**, **`inBox(middle, size, turn)`** and **`allAt(point)`**: every entity whose collider is there.
- **`Colliders.sweepCircle(from, to, radius)`** and **`sweepBox(from, to, size, turn)`**: the first thing that shape meets on its way, as a `Hit`: whether something wide fits where a line would slip through. **`entity.sweep(distance)`** asks it for the entity's own collider.
- **`Colliders.lineTraceAll(from, to)`**: everything along a line, the nearest first, for a shot that goes through people.
- **`Colliders.nearest(point, distance)`**: the nearest place on any collider, as a `Hit`.
- **`Colliders.freePlace(near, size, distance)`**: the nearest place where a box that size has room, or `nothing`: where to put a monster down.
- **`entity.distanceTo(other)`**: how far apart two colliders are, 0 when they touch.
- **`World.throwPath(from, speed)`**: the places something thrown goes through, one a tick, until it meets something: to draw a throw before it's made.
- After those, each takes the layers it sees (`onLayers`, every one as made) and the entities it ignores (`but`); those that give a list see zones too with `zones`, their last value.
- **The Trace part** (+ Component › Trace) is a line kept on an entity and seen in the view: **`entity.trace()`** is what it meets now, **`entity.traceTo`** where it ends, and **`entity.traceOn`** switches it.

## Joints and carrying

A **Joint** (+ Component › Joint) ties an entity's body to another's, or to a place in the world. [The manual](manual/joints.md) has the kinds. In code, by the state `JointKind`:

```cas
import Entity, World, Tag, JointKind from "game";

module Grapple {
    link entity.JointBroke: broke;
    method hook() {
        Entity ledge: World.nearest(entity.position, Tag.Ledge);
        is ledge != nothing? then {
            entity.joinTo(ledge, JointKind.Rope, [0, 1]);
            entity.setJointBreaks(400);
        }
    }
    method broke() {
        print("snap");
    }
}
end
```

- **`entity.joinTo(other, kind, at)`** joins it as the two stand, held at a place from its own; `nothing` for `other` joins it to the world. An entity has one joint, so this replaces it. **`entity.unjoin()`** takes it away.
- **`entity.jointOn`** switches it, and **`entity.jointTo`** is what it's joined to.
- **`entity.motorSpeed`** (degrees a second for one that turns, units for one that slides) and **`entity.motorStrength`** drive it.
- **`entity.setJointLimits(least, most)`**, **`entity.setJointSpring(often, stops)`** and **`entity.setJointBreaks(pull)`** change it while playing.
- **`entity.jointAngle()`** (whole turns counted), **`jointLength()`**, **`jointPull()`** and **`jointAtLimit()`** read it.
- **`entity.JointBroke()`** is sent as it breaks. A broken joint is switched off, not gone: `entity.jointOn: true;` joins the two again where they are.

**Carrying** is for whatever holds something, a character or not:

- **`entity.carry(what, at)`** carries something whose body falls, held at a place from its own (`[0, 1]` as made). It's pulled there, so walls still stop it; the two pass through each other. One thing at a time. What weighs more than a character's Pushes hangs lower and drags behind.
- **`entity.carried()`** is what it carries, and **`entity.carriedBy()`** who carries it, or `nothing`.
- **`entity.drop()`** lets go, and **`entity.toss(speed)`** lets go at a speed. `World.throwPath` shows the way it will go.
- **`entity.Dropped(Entity what)`** is sent as what it carries is left too far behind, and let go of.
- **`entity.pullTo(place, grip)`** pulls a body to a place for this tick, as the mouse drags something: use it in `update`. `grip` is where on it it's held.

## Areas, water and blasts

An **Area** is a zone that does something to what's in it: wind, gravity, a pull, thick air or water ([the manual](manual/areas.md)).

```cas
import Entity from "game";

module Fan {
    float turnsUp: 2;
    init {
        entity.areaStrength: 0;
    }
    update {
        is entity.areaStrength < 1? then {
            entity.areaStrength +: delta / turnsUp;
        }
    }
}
end
```

- **`entity.areaOn`** switches its area, **`entity.areaStrength`** makes it stronger or weaker (1 as made, 2 twice), and **`entity.areaWay`** is its wind, current or gravity, across and up.
- **`entity.feltGravity()`** is the gravity where it is, areas counted; **`entity.underwater()`** how much of it is under water, 0 to 1.
- **`World.blast(at, radius, strength)`** pushes every body and character near away, harder the nearer, breaks whatever that's hard enough to, and gives back those it reached. Walls shelter what's behind them, unless its fourth value is `false`.

## Breaking

What has **Breaks** (+ Component › Breaks) breaks when it's hit hard enough. Code can break anything with a collider:

- **`entity.breakApart(bits, at)`** breaks it into bits, more of them near a place, and takes it away. It gives back the bits, each an entity with a body.
- **`entity.slice(at, along)`** cuts it along a line through a place, going a way, and gives back the parts: an empty list if the line misses it.
- **`World.breakTiles(at, radius, strength)`** breaks the tiles near a place that have a strength (their sheet's Collision tab), and gives back how many. Without a strength, whatever theirs is.
- **`entity.Broken()`** is sent as a hit breaks it, just before it's gone.

## Trigger zones

A zone is a place that blocks nothing and only notices: an entity with a Zone (Properties' + Component › Zone), a box, a circle or a freeform outline drawn teal in the view, on one or more of the 16 layers colliders use. Whatever comes in or goes out is told as events, heard through `link`:

```cas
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

```cas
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
- **`Camera.pan(to, seconds)`** slides what's seen to a place and stays there, the camera going on following underneath; **`Camera.panBack(seconds)`** slides back. A pan may leave the room the camera is kept in.
- **`Camera.zoom(times, seconds)`**: 2 is twice as close, 1 as made. It stays. **`Camera.isMoving()`** says whether a pan or a zoom is still on its way, and **`Camera.position()`** the middle of what's seen.
- **`Camera.flash(seconds, colour)`** lays a colour over the level, under its screens, dying away: white, unless told.
- **`Camera.fadeOut(seconds, colour)`** takes everything to a colour, screens and all, and stays there: black, unless told. **`Camera.fadeIn(seconds)`** brings it back.
- These count the game's seconds, so they're slower in slow motion.

## Moments

A moment (File › New moment…) is a shake, a flash, a freeze, sparks and a sound made together. Game code plays one by the state `Moment`:

```cas
import Entity, Hitbox, Moment, Moments from "game";

module Struck {
    link entity.StruckBy: struck;
    method struck(Entity attacker, Hitbox with) {
        Moments.playOn(Moment.SwordHit, entity, attacker.position);
    }
}
end
```

- **`Moments.play(moment, at, strength)`** plays it at a place, on nobody.
- **`Moments.playOn(moment, who, from, strength)`** plays it on an entity, which flashes and is squashed, and is pushed away from the place `from`, if there's one.
- A strength of 2 is twice as strong, 1 unless given.
- **`World.slow(speed, seconds)`** runs the whole game at a share of its speed, and **`World.freeze(seconds)`** stops it. Both count the player's seconds. A freeze in the middle of slow motion waits before the rest of it.

### Camera areas

A platformer's rooms: each a **camera area** (a box on its own entity), and a camera with **stays inside them** following the player. The camera stays inside the area the player is in, and when the player crosses into another, it slides there (over the area's slide time) or cuts (a slide of 0). An area smaller than the view one way has the camera in its middle that way. A player in no area keeps the camera in the last.

```cas
import Entity from "game";

module RoomMusic {
    link entity.CameraAreaChanged: entered;   -- on the camera
    method entered(Entity area) {
        print("into the room at {area.position}");
    }
}
end
```

- **`entity.CameraAreaChanged(Entity area)`** is sent by the camera as it comes into another area, carrying it, on the tick after (cameras move after game code). The first area, as the game starts, is told too.
- **In the editor:** + Component › Camera area on an entity makes it a room, an orange box in the view; drag the squares on its edges to size it, or type its size and offset on its card, and choose whether the camera slides in (over how long) or cuts. The active camera's card shows under it: tick **Stays inside its camera areas** there, or on the Camera card. A click on an area's edge picks it.

## Data tables

A game's data (items with their prices, crops with their days to grow, enemies with their health) is kept in data tables: rows and typed columns in a table file (`items.ctable`), made with the Library's right-click › New table and edited on its own tab like a spreadsheet. Game code reads a row's value by name, brought in with `import Item from "game";`, where `Item` is what each row of the table is:

```cas
import Item, Animation from "game";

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
- **A row named by words** (in a cell, a file or typed by a player) is found with **`Item.from(name)`**: `Item.from("IronSword")` is `Item.IronSword`, and it's `nothing` if there's no such row, so ask first or give one to fall back on: `Item.from(name) ?? Item.Apple`. It works for every state, the game's own too.
- **The columns are a data block attached to that state** (`ItemRow`), Cas's own `attach` (its rulebook's section 13), so a misspelt row (`Item.IronSwrod`) or column (`.prise`) is a mistake before the game runs.
- **Tables are fixed while the game plays:** `Item.IronSword.price: 3;` is a mistake. They're the game's design, not what happens in it: what changes (the player's gold, what's in their bag) lives in modules. A value copied out (`int price: Item.Apple.price;`) can be changed like any copy.
- **What each column gives:** a whole number an `int`, a number a `float`, words a `string`, yes or no a `bool`, a row of a table that table's own state (`Crop.Turnip.gives` is an `Item`, so `Crop.Turnip.gives.price` is its price), an animation an `Animation`, a tile a `Tile`, a picture a `Piece`, a sound a `SoundFile`, a saved entity an `EntityFile` (`World.make(Seed.Turnip.makes, place)`) and a tag a `Tag`. A cell left empty is `nothing`, and so is one naming something that's gone, which Problems says. Renaming what a cell names, in the editor, renames it in the tables too.
- **A table with no rows** still has its state, with one option standing in (`Item.NoItemsYet`), so code naming it still reads.
- **Every table in the project is there,** each named by what its rows are. One whose name another table, or the engine's library (`Animation`, `Entity`, `Input` and the rest), already has is left out, and the Console says so before the game runs, as it does for a table file that can't be read.

## Ticks

The game moves in ticks: `update`, timers and waiting code run once a tick, not once a drawn frame, so a game plays the same however fast the screen draws. **60 ticks a second unless the game's settings (File › Project settings › Time) say otherwise,** for a particular feel. `delta` is always one tick's length.

## Tags

Tags are labels on entities, such as Enemy or Pickup, made in File › Project settings › Tags, or by typing a new name in + Tag under an entity's name in Properties, which puts it on too. Game code brings them in as the state `Tag`, so a misspelt one is a mistake before the game runs:

```cas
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
end
```

- **`entity.hasTag(tag)`**, **`addTag(tag)`** and **`removeTag(tag)`**: tags change while playing too, and a change made while playing shows in the review list as any other.
- **`World.tagged(tag)`**: every entity with the tag, in the level's order.
- **`World.within(at, distance, tag)`**: those with the tag within `distance` world units of the place `at`, nearest first.
- **`World.nearest(at, tag)`**: the nearest with the tag, or `nothing` when none has it.
- Places are where entities are in the world, their parents' moves included. A tag the project's list lacks, still on an entity, is a warning in Problems.

## Other entities

Game code makes entities from the project's saved entity files (`.centity`, and sprites' `.csprite` files, which are saved entities too, made with the Level list's Save as entity file, or with New entity, which can start from a template: a platformer or top-down player, a walking enemy, a coin, a trigger, a moving platform or a checkpoint, each with its code built in), brought in as the state `EntityFile`, and reads the components on any entity by their module's name:

```cas
import Entity, EntityFile, World from "game";

module Gun {
    method fire() {
        Entity projectile: World.make(EntityFile.Bullet, entity.position);
        Bullet b: projectile.get(Bullet);
        b.speed: 12;                      -- its components are on it at once
    }
}

module Bullet {
    float speed: 8;
}
end
```

- **`World.make(file, at)`** makes a copy of the saved entity with its top at `at`, its children too, every component on them put on at once with the values chosen in the editor, their `init` run. It gives the new entity, or `nothing` for a file the game can't read.
- **`entity.remove()`** takes it away with its children: the modules on them are destroyed as Cas's `destroy` does (`exit` runs, with `entity` still there; timers stop), and everything holding it now holds `nothing`, so `is projectile != nothing?` asks whether it's still there.
- **`entity.get(Health)`** gives its Health (or one built on Health with `like`), or `nothing`; **`has(Health)`** says whether it has one; **`all(Health)`** gives every one.
- **`World.tileMap()`**: the level's first tile map, or `nothing` when it has none.
- **`World.having(Health)`**: every entity with a Health, in the level's order.
- **`entity.walkTo(to, speed)`** sends it walking to a place, round what blocks, over the tile map it stands on, and gives whether there's a way. It goes at its character's run speed unless given one. **`entity.Arrived`** is sent as it comes there, **`entity.isWalking()`** says whether it's on its way, and **`entity.stopWalking()`** stops it.

## Text in the world

An entity with a Text (+ Component › Text) has words drawn in the world, centred on its place: a name over a villager, a damage number over a soldier. Its card has the same rows as a screen's text: Words, Text size (the letters' height in the game's pixels) and Colour. The text moves, turns and grows with its entity, is multiplied by its look's tint, and hides with it. It's drawn over the game's pictures, never behind them.

```cas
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
end
```

- **`entity.text`** (`string`), **`entity.textSize`** (`float`, 1 to 1000) and **`entity.textColour`** (`Colour`) read and set its words, size and colour. An entity with no Text stops the code saying to give it one.
- A damage number is a saved entity with a Text and a module like DamageNumber above: made where the hit lands, given its words, floating up and removing itself. That's a recipe for a game to write, not something the engine does by itself.

## Sound

Game code plays the project's sounds (`.wav` and `.ogg` files, and those made on a page of their own, `.csound`) by the state `SoundFile`, and music through the same module:

```cas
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
end
```

- **`Sound.play(sound, volume)`** plays a sound once, heard the same everywhere: a menu's click, a pickup. The volume is 1 as the file is unless given, 0 silent, and up to 2, twice as loud.
- **`Sound.playAt(sound, at, volume)`** plays it at a place in the world. It's heard from the middle of the game's view: loudest there, fading evenly to nothing a view's width away (or as far as Project settings › Sound says), and to the left or right as it is. A sound too far away isn't played at all.
- **A level's own music** is set on its Level card (Properties, with nothing picked): Music and Volume. It starts as the level does, at Play and when game code changes to it, as `Sound.playMusic` would; music its code starts straight away plays instead. A level with no music leaves what's playing alone.
- **`Sound.stopSound(sound, fade)`** stops every one playing of a sound, fading over so many seconds, or at once. A sound with **Goes on until it's stopped** ticked on its page plays until then, or until the game goes to another level. It doesn't stop one placed on an entity.
- **`entity.soundOn`** (`bool`) turns the sound placed on an entity (+ Component › Sound) on and off.
- **`Sound.playMusic(music, volume, fade)`** loops a sound as the game's music. Another piece of music fades in as the one playing fades out; the same one again carries on at its new volume. **`Sound.setMusicVolume(volume)`** and **`Sound.stopMusic(fade)`** change and end it. Fades are half a second unless given.
- Sounds and music pause with the game and fade out on Stop. At most 64 sounds play at once; past that, a louder one takes the place of the quietest. A sound whose file can't be read is a warning in the Console, and the game goes on.
- **A game runs the same with no sound card:** game code only asks for sounds, and the editor plays them. Played from the command line, nothing is heard.
- File names start with a capital, as for levels: `shot.wav` is `SoundFile.Shot`.

## Effects

Effects (particles, each made on its own tab: New effect in the Library, or a double-click on an effect file) are decoration: they never change the game. An entity plays one where it stands with its Effect component (+ Component › Effect), starting as the game does and again as each round ends: a torch, smoke from a chimney. Game code plays one once at a place, by the state `EffectFile`:

```cas
import Effects, EffectFile from "game";

module Bullet {
    link entity.HitWall: hit;
    method hit() {
        Effects.play(EffectFile.Sparks, entity.position);
        entity.remove();
    }
}
end
```

- **`Effects.play(effect, at)`** plays an effect once at a place in the world. Its particles go once they've all lived out their lives; one that bursts again and again keeps going until the game stops, goes to another level or loads a saved game.
- Effects pause with the game and are gone on Stop. A hidden entity's effect isn't drawn.
- An effect whose file can't be read isn't played (Problems says why). One asked for by a name the project no longer has is a warning in the Console, and the game goes on.
- File names start with a capital, as for sounds: `sparks.ceffect` is `EffectFile.Sparks`.
- **Each play is new:** an effect's particles come from new random numbers each time it plays, and each round an entity's effect plays again, so sparks never fly the same way twice. Tick **Baked** in its Effect card (Properties, with the effect open) to keep the play its preview shows: a baked effect plays exactly that way every time.
- **Adds light** makes particles brighten what's behind them, in the game as in the effect's preview. In a dark level they're dimmed with everything else: give a torch a Light too.
- **`entity.effectOn`** (`bool`) starts and stops the effect on an entity. Untick **Plays from the start** on its card for one that waits.

## Paths

A path is a line of points on its own entity; another entity follows it at a speed, back and forth, round and round, or once, waiting a moment at each point if asked: a moving platform, a patrol. Following is set on the follower (+ Component › Follows a path): which path, its speed, how it goes, where it starts (0 to 1 of the way) and how long it waits at each point. It moves before game code each tick, so code sees where it's got to. A platform on a path carries what stands on it if its collider carries.

```cas
import Entity from "game";

module Lift {
    link entity.PathEnded: arrived;       -- a path it goes along once
    method arrived() {
        print("top floor");
    }
    method halt() {
        entity.pathPaused: true;          -- stays where it is
    }
    method back() {
        entity.pathAt: 0;                 -- jumps to the start
        entity.pathPaused: false;
    }
}
end
```

- **`entity.pathPaused`** stops (`true`) or starts it where it is.
- **`entity.pathAt`** is how far along it is, 0 (the start) to 1 (the end); set it to jump there. A follower that went once and ended can go again after a jump.
- **`entity.pathSpeed`** is how fast it goes, in units a second (0 to 1000); set it to speed up or slow down.
- **`entity.pathLength`** is the length of the path it follows, in units, to read.
- **`entity.PathEnded()`** is sent once by a follower going once, as it comes to the end.
- Asked of an entity following no path, any of these is a mistake that says how to give it one.
- **`entity.follow(path)`** gives an entity a path to follow, as + Component › Follows a path does: an entity made by code (`World.make`) can follow one of the level's paths. `path` is the entity the path is on; the follower starts at its start, keeping its speed, how it goes and its wait if it followed one before (3 units a second, back and forth, if not).

```cas part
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

```cas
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
end
```

- **Its card:** Speed (units a second), Goes at most (units; 0 for no limit), and Stops on walls (tile maps and lines of ground) and what it hits. One that doesn't stop on what it hits goes through, telling each thing once. **Hits layers** says which collision layers it meets (every layer as made), so a side's bullets can pass through their own side; **One-way** says how it meets one-way platforms: it stops it (as made), stops it only coming down, or lets it through, so a shot up passes a girder.
- **`entity.hitsLayers`** (`Array(int)`) reads and sets the layers a projectile hits, as numbers from 1 to 16. Set it straight after making one, for a team:

```cas part
Entity projectile: World.make(EntityFile.Bullet, entity.position);
projectile.hitsLayers: [3];                 -- the other team's layer alone
```

  On an entity that isn't a projectile, it stops the code saying so.
- **`Hit(Entity what)`** is sent by the projectile; **`HitBy(Entity projectile)`** by what it hit, both before the tick's `update`.
- **A projectile that stops, or has gone as far as it may, is taken away** once its events are heard, its modules destroyed. It ignores what it starts inside, such as the gun that made it.

## Changing levels

Game code goes to another of the project's levels, brought in as the state `LevelFile`:

```cas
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
end
```

- **File names start with a capital in game code,** whatever the file is called: `cave.clevel` is `LevelFile.Cave`, as `bullet.centity` is `EntityFile.Bullet` and `medic.canim` is `AnimationsFile.Medic`. Two files of a kind that come out the same (`arena.clevel` and `Arena.clevel` in another folder) are a warning in Problems: code reaches only the first, so rename one. A file whose name Cas can't use (`2nd level.clevel`) is left out.
- **The level changes once this tick's code has run.** Every module on the level left ends as Cas's `destroy` ends it (`exit` runs, with `entity` still there); the new level's entities get their components, `init` and links, as at Play.
- **A `single module` is code for the whole game:** it isn't on an entity, so it's kept, with its values, from one level to the next. Keep the score, the player's health between levels and the like there. With nothing picked, Properties lists them under **Code for the whole game**, a click opening one; **+ Code for the whole game** asks a name and makes a file with a new `export single module`, its comment giving the `import` line other files use.
- **Built-in code** is code kept inside a saved entity's own file (`Slime.centity`) instead of a `.cas` file of its own, so it goes wherever the entity goes and every copy of it runs it. With the entity open on its tab and its top entity picked, + Code › Built-in code writes a module named after the file into it, puts it on the entity and opens it on its own code page, where `Ctrl + S` saves it into the file and its mistakes are listed under it (a click goes to the line). It's one of the game's files like any other, named after its entity file (`Slime.centity.cas` in Problems), and a component card's Open code opens it on the code page. Unlike a `.cas` file, it has no Open elsewhere: it lives inside the entity's file.
- **Code in this level** is a plain `module` put on the level itself rather than an entity: a day and night, the level's own rules. With nothing picked, Properties shows it under Code in this level, with **+ Code for the level** and a card for each, its fields set there as an entity's are; it's saved in the level file. As the level starts playing it's put on an entity of its own called *Level code*, so it runs, is saved in saved games and ends with the level like any other component; pick that entity while playing to see its values.
- **In the editor,** the game goes on in the other level, and nothing done there is kept, by the game or by hand; the Changes tab and the status bar say so. Stop comes back to the level you pressed Play in, as it was. To change the other level, open it.
- **`World.changeLevel(level, fade)`** can take seconds to fade: the picture goes black first, the game held still, then comes back.
- **`World.visit(level, who, at, fresh)`** takes an entity to another level and keeps this one as it is, to come back to. It stands where it last stood there, or on the entity with the tag `at`. With `fresh` as `true` the level starts over, the same one again too: the next floor of a mine. Going anywhere with `changeLevel` forgets the levels kept. No `exit` runs in a level that's kept, nor for whoever goes: they're still in the state they were in.
- **A level that's left stands still, and catches up when it's come back to:** `CameBack(level, seconds)` is sent game-wide before anything else happens there, with how many of the game's seconds it was left (counted through a saved game too). It isn't sent the first time, or when the level starts fresh.

```cas
import CameBack, LevelFile from "game";

export single module Clock {
    int day: 1;
}

module Field {
    int slept: Clock.day;
    link CameBack: catchUp;

    method catchUp(LevelFile level, float seconds) {
        loop (slept < Clock.day) {
            slept +: 1;
            grow();
        }
    }

    method grow() { print("a night's growing"); }
}
end
```
- **`quit;`** closes the finished game. In the editor it's as pressing Stop.
- **`Build.has(Feature.Demo)`** says whether this export of the game has a feature (File › Export…, Words your code can ask for). While playing in the editor, none do.

## Bones

An entity wearing a skeleton (+ Component › Skeleton) has bones game code can turn, by the state `Bone`: each skeleton's bones, by the skeleton's file's name, `Bone.Soldier.Gun`. A bone's turn is in degrees from its parent's way, as on the Skeleton page; turning a bone turns everything hanging from it, pictures and all. Turns are in the skeleton's own way, so a mirrored entity mirrors them with no change to the code.

```cas
import Action, Bone, EntityFile, Input, World from "game";

module Soldier {
    update {
        entity.aimBone(Bone.Soldier.Gun, Input.pointer());   -- the gun follows the mouse
        is Input.isPressed(Action.Fire)? then {
            World.make(EntityFile.Bullet, entity.boneEnd(Bone.Soldier.Gun));
        }
    }
}
end
```

- **`entity.turnBone(bone, degrees)`** turns a bone, from its parent's way; **`entity.boneTurn(bone)`** reads its turn (the skeleton file's until code turns it).
- **`entity.aimBone(bone, point)`** turns a bone to point at a place in the world, however the entity stands, turned or mirrored.
- **`entity.boneAt(bone)`** and **`entity.boneEnd(bone)`**: where a bone starts (its joint) and ends, in the world: where a bullet leaves a gun.
- **`entity.setBonePiece(bone, piece)`** changes the piece of its picture a bone shows, from the state `Piece` (every piece the project's pictures are cut into): cut the guns into one picture, hang it on the gun bone, and swap guns with `entity.setBonePiece(Bone.Soldier.Gun, Piece.Rifle);`. `nothing` shows the whole picture. **`entity.bonePiece(bone)`** reads it (the Skeleton page's piece until code sets one). A piece the bone's picture doesn't have isn't drawn, as on the Skeleton page.
- **A bone of another skeleton is a mistake** that names the skeleton the entity wears, with one of its bones; so is a bone on an entity with no skeleton. A skeleton whose name Cas can't use is left out of `Bone`, as is a bone's.
- **Arms that reach follow on their own.** A bone set on the Skeleton page to reach for another (a hand for the gun's grip) turns with its parent to hold the grip after code's turns: aim the gun, and the arms follow. Turning a reaching bone or its parent from code changes nothing; turn what it holds.
- **`entity.boneAnimation`**: the skeleton's animation it plays, from the state `BoneAnimation` (each skeleton's animations, by the skeleton's file's name, `BoneAnimation.Soldier.Walk`). Setting another starts it from its start; setting the one playing carries on, so it can be set every tick; `nothing` stops it, the bones standing as the file has them. The Skeleton card in Properties chooses the animation it starts with.
- A bone animation played once stays on its last pose. There's no event yet as it ends (as `AnimationEnded` is for a look's animations): it comes when a game needs one.
- **A bone code turns stays where code put it** while the animation moves the rest: a soldier walks with the walk animation while `aimBone` points the gun. **`entity.releaseBone(bone)`** hands it back: the animation moves it again (or, with no animation, it stands as the skeleton file has it). Put the gun down when the soldier stops aiming:

```cas
import Bone, BoneAnimation, Input, Action from "game";

module Soldier {
    update {
        entity.boneAnimation: BoneAnimation.Soldier.Walk;
        is Input.isHeld(Action.Aim)? then {
            entity.aimBone(Bone.Soldier.Gun, Input.pointer());
        } or {
            entity.releaseBone(Bone.Soldier.Gun);     -- the walk swings it again
        }
    }
}
end
```
- **Falling limp:** **`entity.goLimp(stiff)`** gives all its bones over to the physics, from the pose and the speed it has. `stiff`, 0 to 1, is how much it pulls back towards its animation. Its character and collider are off until it gets up. **`entity.getUp(seconds)`** brings the bones back to the animation over so long (0.5 as made), standing where it lies, and **`entity.isLimp()`** asks.
- **`entity.loosen(bone, stiff)`** has one bone and what hangs from it go limp while the rest goes on: a hurt arm. **`entity.stagger(bone, blow, seconds)`** knocks a bone back, as a hit does, and it comes back by itself.
- **`entity.limb(bone)`** is a limp bone's body, to `knock` or to hold it by, or `nothing` while it isn't limp:

```cas
import Bone, Entity, Hitbox from "game";

module Guard {
    int health: 3;
    link entity.StruckBy: struck;
    method struck(Entity attacker, Hitbox with) {
        health -: 1;
        is health > 0? then {
            entity.stagger(Bone.Soldier.Body, [-5, 2]);
            return;
        }
        entity.goLimp();
        entity.limb(Bone.Soldier.Body).knock([-6, 4]);
    }
}
end
```
- Turns and pieces set by code last until the game stops, and are kept in saved games.

## Screens

A screen is what's drawn over the game: a HUD, a pause screen, a shop. Make one with the Library's New screen, and lay it out on its page from its parts:

- **Text, pictures and bars**, which show the game.
- **Panels**, boxes to put other parts in.
- **Buttons**, words on a panel, lighter when the pointer is over them. Each can name what game code hears when it's pressed.
- **Lists**, whose parts repeat once for each of their items, across, down or in a grid. **Items** in Properties is a list one of the game's single modules keeps (`Bag.slots`), or a table's rows (`Item`), read every tick: `item` in its parts' words is each one, with all it has (`{item.count}`, `[icon={item.kind.icon}]`), checked before the game runs. An item that's `nothing` shows no words that read it. A part in the list can also be **Shown while** something is so of its own item, and take its **Colour** from it: a count shown while `item.count > 1`, a frame shown while `number == Bag.held`, `number` being the item's place from 0. A part tied to `item` isn't shown where the item is `nothing`. From code it's `Screens.setItemsShown(part, shown)` and `Screens.setItemColours(part, colours)`, one for each item. What the items are (their data block or module) must be exported. With Items empty, game code gives them as words, and `{item}` shows each.
- **Pop-ups**, panels that start hidden until game code shows them, drawn over everything else.

A part sits in the screen, or in a panel, list or pop-up picked when it's added (or chosen in its card's Sits in). Each part is pinned to a corner, an edge or the middle of what it sits in, so it keeps its place at any size.

**Design size:** a screen can have its own design size (the Screen card, with nothing picked), such as 640 by 360. It's laid out on that size and scaled to fit the game's picture, so it looks the same however big the window is. Without one, it's laid out on the game's picture, pixel for pixel. A level shows the screens listed on its Level card (Properties, with nothing picked) as it starts.

**Where an element goes:** its pin picks one of nine places on the game's picture (a corner, the middle of an edge, or the middle), and its offset moves it from there, in the game's pixels:

- **From an edge, an offset counts inward.** An element pinned bottom-right with an offset of 16, 8 sits 16 pixels in from the right edge and 8 up from the bottom. A negative offset pushes it out past the edge, off the picture.
- **The element's own corner lines up with its pin.** Pinned bottom-right, its bottom-right corner is what's placed, so the element grows up and to the left from there and never hangs off the edge. Pinned to the top-left, its top-left corner is placed.
- **From the middle, an offset is as written:** across to the right, and down (the picture counts down from its top). A middle element is centred on its place.
- **Words:** a text's or button's words can be in one of the project's fonts: put a `.ttf` or `.otf` file in the project and pick it in the part's Font. A font with a bold beside it, named `<Name>-Bold`, uses it for bold. Inside the words, `[b]…[/b]` makes them bold, `[colour=#e05050]…[/colour]` colours them (`#rrggbbaa` for see-through ones too) and `[wave]…[/wave]` makes their letters bob up and down; they can go inside each other. `[icon=Coin]` puts a picture among the words, as big as a letter, by the picture's name (`[icon=Ui.Coin]` for the piece Coin of the picture Ui), and `[pause 0.5]` waits half a second there while the words type out (at most 10). `[[` is a plain `[`. Anything else in brackets is shown as written.
- **Typing out:** give a text a **Typing** speed (letters a second) and, if you like, a **Typing sound**, and while the game runs its words type out a letter at a time, starting again whenever they change: a line of dialogue appearing as it's said. The sound plays on each tick a new letter comes out (but a space), `[pause 0.5]` waits there, and a picture among the words counts as one letter. Every letter keeps its place as it comes out, so words never jump to the next line. Typing goes on while the game is held. Game code hears **`TypingFinished(part)`** once all are out, can ask **`Screens.isTyping(part)`**, and **`Screens.finishTyping(part)`** shows the rest at once (a press to skip ahead); `TypingFinished` is heard then too, on the next tick. A text in a list doesn't type out.
- **To fit:** a text is on one line as made, its box as big as its words. Set To fit, and its box is its Width and Height: **Wrap** breaks its lines at its width, **Shrink** breaks them and makes the letters smaller until they all fit, and **End with …** breaks them and ends with "…" where the box runs out. Line up puts the lines against its left, in its middle or against its right.
- **Shares of what it sits in:** its place and its size can each add a share of the parent, as a percentage, on the card As shares of what it's in. A size of 100 % and −16 px fills the parent but for 8 pixels each side, however big the parent is.

A text's words are Cas text, and a bar's value and most are Cas numbers, read from the game every tick, with their names checked like the rest of the game's code: `Gold {Score.coins}`, a bar of `Player.hp` out of `Player.maxHp`, where `Score` and `Player` are exported single modules. Game code's library is there by name too, with no import (`{Language.text(Text.Shop.Welcome)}`, a bar of `Settings.volume()`), and a text's line breaks show in the game as on the screen page. A misspelt name is a mistake in Problems, naming the screen and the element.

**Tied to the game:** any part can be **Shown while** a yes or no is so (`Bag.isFull()`), and take its **Colour** from one the game has (`Clock.sky`): its fill, or a text's words. Both are read every tick, over what code sets by hand.

Game code shows, hides and sets them, by the states `ScreenFile` and `ScreenPart`:

```cas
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
end
```

- **`Screens.show(screen)`**, **`hide(screen)`** and **`isShown(screen)`**.
- **A level change hides every screen** but those with **Stays when the level changes** ticked (in Properties, with no part picked on the Screen page) and the dialogue box while a conversation goes on, whoever showed them, then shows the new level's own, as listed on its Level card. Tick it for a screen wanted in every level, such as a HUD.
- **`Screens.setText(part, words)`** sets a text's words; **`setBar(part, value, most)`** a bar's. A text or bar that reads the game sets itself every tick, so set the others.
- **`Screens.showPart(part)`** and **`hidePart(part)`** show and hide one part, and everything in it: a pop-up, say. `Screens.showPart(part, Bag.isFull())` does either.
- **`Screens.setColour(part, colour)`** gives a part another colour while the game runs: a panel's, a button's or a bar's fill, or a text's words.
- **A button, or any part with a name to send, is heard as the event it Sends** (`BuyPressed`), game-wide, when the left button goes down and comes up on it. The event carries the item of the button's list (from 0; 0 for a button not in a list) and its words as shown, so one link hears every item. `item` is a place in what the list shows: `Bag.slots[item]` for a list the game keeps, and `Recipe.from(item)` for a table's rows (`Recipe`), a `Recipe` like any other:

```cas
import BuyPressed from "game";

export single module Shop {
    link BuyPressed: buy;
    method buy(int item, string words) {
        print("bought item {item}: {words}");
    }
}
end
```

- **Text boxes** (+ › Text box) take words the player types, one line, up to the letters its **Longest** says. A click on it or Accept starts, Enter keeps, Esc puts back what was there, and Tab keeps and goes to the next part. Going on to click elsewhere keeps too. With a gamepad, Accept brings up a keyboard on the screen, in the box's colours and with the letters of the player's language: A types, X deletes, Y is a space, B puts back and Start keeps. A second click on the box brings it up for the mouse. While a player types, the game hears none of the keys. Kept, the words are heard as the event under **When kept** (`FarmNamed`), and **`Screens.wordsIn(part)`** is what's in it at any time. `Screens.setText` puts words in it, and `Screens.setHint` changes what it says while it's empty:

```cas
import FarmNamed from "game";

export single module Farm {
    string name: "";
    link FarmNamed: named;
    method named(string words) {
        name: words;
    }
}
end
```

- **`Screens.look(part)`** gives the part's `ScreenLook`: its `offset` (pixels it's moved by, across and down), `fade` (how solid, 1 down to 0) and `scale` (how big, about its middle, 1 as made). Set them, or slide them with Cas's `tween`, and the part moves, fades or grows with everything in it, on the game's clock:

```cas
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
end
```

- **A part faded right out takes no clicks,** though it's still shown: hide it once it has faded, if nothing should be there.
- **`Screens.setItems(list, items)`** gives a list its items, as words: `Screens.setItems(ScreenPart.Shop.Goods, ["Sword", "Shield"]);` shows its parts twice. A list shows at most 200. **`Screens.setItemWords(part, words)`** gives one text or button in it its own words for each item, so a name and a price can differ in one list.
- **By keys and gamepad:** while the game is held still, Move goes between a shown screen's buttons and Accept (Jump without one) presses one, heard as a click is. **Keys** on the screen itself changes when: **Always** (a title screen) or **Never** (a hotbar, for the mouse alone).
- **`Screens.pointedAt()`** is the button the player is on, by keys, gamepad or mouse, as a `ScreenPart` (`nothing` when they're on none), and **`Screens.pointedItem()`** the item of its list, from 0: for describing what's about to be bought (`Recipe.from(Screens.pointedItem())`). **`Screens.pointAt(button, item)`** sends the keys to a button, such as the one a menu should start on; the item can be left out.
- **`Screens.setSavePicture(part, name)`** shows the picture of the game saved under a name in a picture part, and **`Screens.setSavePictures(part, names)`** one for each item of a list.

## Translations

A game's words can be in several languages. Each language has a lines file, `text/<code>.ctext` (`text/en.ctext`, `text/nb.ctext`), with a line for each key:

```toml
format = 1

[lines]
"Shop.Welcome" = "Welcome, {name}! You have {gold} gold."
"Shop.Bye" = "See you soon."
```

Add languages in **File › Project settings › Languages** (+ Language): each shows how much of it is translated, and its ⋯ menu makes it the main one, shows it in Translations or removes it (its file stays). **Open the Translations tab** shows every key with the main language's line and another language's beside it, a missing line marked: click a cell to type in it, Enter to keep it. **+ Key** adds a line, clicking a key renames it in every language, and a row's bin deletes it. **Export spreadsheet** writes every line to `translations.csv` in the project's folder, a column a language, for someone to translate elsewhere; **Import** reads it back.

The first of the game's languages is its **main** language, the one you write in (English as a game starts): its keys are game code's `Text`, so a misspelt key is a mistake before the game runs.

```cas
import Language, Text, Lang from "game";

export single module Shop {
    method greet(string who, int gold) {
        print(Language.text(Text.Shop.Welcome, ["name": who, "gold": gold]));
    }
}
end
```

- **`Language.text(line, values)`** gives the line in the player's language, with each `{name}` filled from `values` (a keyed array; leave it out for a line with none). **Where the player's language has no line yet, the main language's is used**, so a game works before it's translated.
- **`Language.use(Lang.Nb)`** changes the player's language, and **`Language.current()`** says which it is: the main one as the game starts.
- **On a screen,** a text's words can read a line like any value: `{Language.text(Text.Shop.Welcome)}`. Subtitles are lines like any other, in the player's language.
- A key is parts of letters, digits and `_`, each starting with a letter, joined by dots. A key that's the start of another (`Shop` beside `Shop.Welcome`) is left out of `Text`, since game code couldn't tell them apart.

## Conversations

A conversation is a file, `<name>.cconv` (`talk/Gardener.cconv`), of nodes linked by their IDs: **lines** (who says them, and the words), **choices** (options for the player, each leading somewhere), **branches** (the first route whose condition is met, a route with no condition always met, or `otherwise`) and **ends**. Each node can have **effects**, and each option effects of its own. Conditions and effects are lines of game code, checked with the rest of the game's code: a misspelt name is a mistake of the conversation's before the game runs, naming the place (`check.route1.if`). **Open it from the Library** (New › New conversation makes one) to edit it on its page: nodes on a graph, each showing all its words and growing to hold them, each way out its own labelled dot, dragged to the node it leads to (let go on nothing, a search offers a new node or one already there to join; a wire dragged back from a node's input finds what leads into it); the picked node's words, options, conditions and effects in Properties; the project's conversations and speakers down the left. The file it saves reads like this:

```toml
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

```cas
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
end
```

- **One conversation runs at a time:** `Dialogue.start` ends the one running. **While it runs, the game is held** (`World.hold("Dialogue")`), unless its file says `holds_game = false`.
- **The dialogue box shows it to the player:** a box along the bottom with the speaker's portrait, name and words typing out, and the choices above it on the right, a locked one greyed (in every language alike), each choice's words made smaller where they'd run out of its button. The player moves it on with the game's **Accept** action, or **Jump** in a game without one (Space or the pad's A as made), or a click on the box: the first press finishes the words typing, the next moves on. **Move** up and down goes between choices, and Accept or a click takes one. The press that starts a conversation never also moves it on, and the press that ends one never also starts it again (a villager whose Accept starts their conversation).
- **To restyle the box,** make a screen called `Dialogue` with parts named `Box`, `Portrait`, `Name`, `Words` and `Choices`, and in `Choices` a button whose words are `{item}`, heard as `DialogueChose`: the engine fills yours instead. **To draw a box of your own** in game code, call `Dialogue.useBox(false)` and use the calls below.
- **`Dialogue.next()`** moves on from a line, **`Dialogue.choose(n)`** takes the nth option shown (counting from 1) and **`Dialogue.close()`** ends it. `isRunning()`, `current()`, `speaker()`, `words()`, `options()` and `isOpen(n)` say where it is.
- **What happens is heard as game-wide events** at the start of the next tick: `DialogueStarted(Conversation)`, `LineShown(Speaker, string)`, `ChoicesShown()` and `DialogueEnded(Conversation)`.
- **A locked option** is shown, but can't be chosen while its condition says no; any other option whose condition says no isn't shown.
- **A line's words are in the player's language:** the lines files' `Gardener.hello` (an option's `Gardener.menu.option1`), or the conversation's own words where there's none yet.
- **Words can hold values,** in lines and options alike: `That's {Bag.gold} gold.` It's game code as in a screen's text, checked before the game runs (a mistake names the place: `offer.words1`), and worked out as the line is reached, so it doesn't change while it's read. A translation uses the same braces, in any order; one the line's own words don't have is shown as written.
- **A condition or effect that goes wrong counts as no,** and is said in the Console naming the conversation and the place. A walk that goes round more than 1,000 nodes without the player, or leads to a node that isn't there, ends the conversation and says why.
- Inventories, quests and shops are the game's own code: a conversation's conditions and effects call it.

## Holding the game still

A conversation, a shop or a menu can hold the game still while it runs: the world's things stand where they are, while code for the whole game, the screens and what you choose go on, so the box can type out and the player can answer.

```cas
import World from "game";

export single module Shop {
    method open() {
        World.hold("Shop");
    }
    method close() {
        World.release("Shop");
    }
}
end
```

- **`World.hold(why)`** holds the game still; **`World.release(why)`** lets go of that hold; **`World.isHeld()`** says whether anything holds it. Each hold has its reason, so a conversation and a pause menu each hold and let go without undoing the other's: the game runs again once every reason has let go.
- **What stands still:** every entity that doesn't keep running. Its modules' `update` doesn't run, and their timers (`after`, `every`), `wait`s and tweens stand still; its animations stay on their frame; it doesn't move by its ready-made character, its path or as a projectile. Let go, each carries on from exactly where it stopped, as if no time had passed for it.
- **What goes on:** code for the whole game (`single module`s), the screens and their tweens, sound and effects, and every entity whose **`entity.keepsRunning`** is `true` (and its children): the person talking, say, so their animation and code carry on. Held modules still hear events and their methods still run when called.
- **A hold starts on the next tick:** code that holds the game in its `update` finishes that tick as it is.
- Cas's cooldowns count the game's own clock, which goes on, so a held module's cooldown can be ready when it's let go. A saved game doesn't keep holds: hold again after loading, as your code knows why.

## The player's settings

The player's language, how fast words type out and how loud the game is are **kept between runs**, in `settings.toml` in the game's saves folder (while playing in the editor, the project's `.saves` folder). A game's options menu sets them; the next time the game starts, they're as the player left them.

```cas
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
end
```

- **`Settings.volume()`** and **`setVolume(loudness)`**: how loud everything is, from 0 (silent) to 1 (as made). Every sound and the music follow it at once.
- **`Settings.textSpeed()`** and **`setTextSpeed(speed)`**: how fast words type out, 1 as each text was made, 2 twice as fast, from 0.25 to 10.
- **`Settings.textSize()`** and **`setTextSize(size)`**, **`screenSize()`** and **`setScreenSize(size)`**: how big words on screens are, and whole screens, 1 as made. Each screen says how small and big its own may be, under **For the player** on its page. A button grows taller for bigger words, long ones on more lines, clear of a text or picture at its other end; in a list, those after it move down, or up in a list pinned to the bottom.
- **`Language.use(…)`** is kept too, so a game starts in the language the player chose last.
- A number out of range is brought in, and a settings file that can't be read is set aside for the settings as made.
- **`Settings.musicVolume()`**, **`setMusicVolume(loudness)`**, **`soundsVolume()`** and **`setSoundsVolume(loudness)`**: the same for the music and for the rest, under `volume`.
- **`Settings.shaking()`**, **`setShaking(on)`**, **`flashes()`**, **`setFlashes(on)`**, **`rumble()`** and **`setRumble(on)`**: whether the picture shakes, the whole of it flashes, and the gamepad rumbles. Everything in the game follows them.
- **In a finished game:** **`Settings.fullScreen()`** and **`setFullScreen(on)`**; **`verticalSync()`** and **`setVerticalSync(on)`**; **`mostFrames()`** and **`setMostFrames(frames)`**, 0 for no limit; **`graphicsMode()`** and **`setGraphicsMode(mode)`** (`GraphicsMode.Automatic`, `DirectX12`, `Vulkan`, `OpenGL` or `Compatibility`), which counts from the next start.
- **Make the screen,** in File › Project settings › Sound, makes an options screen with all of these but the text speed and the language: `OptionsScreen.open()` shows it.

## Saving and loading

```cas
import World from "game";

export single module Menu {
    method save() {
        World.saveGame("Slot 1");
    }
    method load() {
        is World.hasSave("Slot 1")? then {
            World.loadGame("Slot 1");
        }
    }
}
end
```

- **`World.saveGame(name, about)`** keeps the level as it is: its entities, where they are, their parts, and every module on them with its fields and state. It's written once the tick's code has run. `about` is a line saying what's in it, at most 500 letters, and can be left out: `World.saveGame("Slot 1", "{Clock.season} {Clock.day}")`.
- **`World.loadGame(name)`** puts it all back once the tick's code has run, as going to another level does: the modules now on entities end, and the saved ones are put on again, `init` run, then their saved values put back.
- **`World.hasSave(name)`** says whether there's one. A name is up to 64 letters, digits, spaces, `_` and `-`, in any language, and `Save.write` takes the same ones, so one name does for both (`"Day 3"`, `"Åses gård"`).
- **Single modules are kept too,** each with its fields and state, but for those unticked in File › Project settings › Saved games. They're put back before the level's code starts, so an `init` can read them. A field holding an entity holds the same one after loading, one holding another module and a `lock` with its value written out are left as they are, and a module the save doesn't have goes on as it was. What a game wants kept apart from its saves, such as the best score ever, it saves with Cas's own `Save.write`.
- **While playing in the editor,** saves go in the project's `.saves` folder, hidden from the Library; loading one keeps nothing done in it, as with going to another level.
- **`World.savedGames()`** gives the names of the games saved, the latest first; **`World.savedOn(name)`** when one was saved, like `2026-05-31 14:05`; **`World.savedAbout(name)`** what it was saved with to say what's in it, without loading it; **`World.deleteSave(name)`** deletes one.

## States and timers

Cas's own states and timers run on the game's ticks, so they behave the same at any frame rate and at any ticks a second:

```cas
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
end
```

- **`stateTime`** counts the game's time in the current option. In a tick's `update` it's the time before that tick, so it's 0 in the first one and passes 0.5 in the 31st at 60 ticks a second.
- **`after` and `every`** count ticks too: `after 1` runs on the 60th tick at 60 ticks a second and on the 30th at 30; `every 0.25` four times a second either way.
- **Paused, nothing counts:** the game gets no ticks, so timers and `stateTime` wait, and Step moves them on by one tick.
- **New code put in while the game runs keeps them:** a module stays in its option (no `enter` again) and its running timers keep counting.

## Tweens and springs

Cas's own tweens and springs (since Cas 0.26) work on the engine's values like any other, on the game's clock, so they pause, step and stop with the game:

```cas part
tween entity.position: [4, 0] over 1 ease Ease.InOut;       -- a door sliding open
tween entity.position.y: 0.2 over 0.8 back and forth forever; -- a pickup bobbing
```

A `Spring` (`Spring cam: 0.3;`, then `at: cam.follow(at, target, delta);`) follows a moving target smoothly. A field holding a `Spring` or a `Tween` shows as words among a component's live values while playing.

## Random numbers

`Random` uses the engine's seeded numbers. A new project takes a new seed each Play, so a shuffle deals a new board every time; the Console says which seed, so a run worth seeing again can be played again: tick **The same each Play** in File › Project settings and type it in as **Random seed**. With it ticked, the game plays the same every run.
