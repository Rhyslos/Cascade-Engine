# Recipes

What every platformer writes for itself, written once in Cas for a game to copy: health and hazards, checkpoints, things to collect, doors with keys, platforms that crumble, going back to the last landing, a camera that only rises, and hits and landings that feel strong. They're game code, not engine features: copy a recipe's file into the project's folder and change it to suit the game.

The recipes use the engine's trigger zones (+ Component › Zone), tags (Project settings › Tags) and events; [game-code.md](game-code.md) says how each works. Each block is a whole file, named on its first line, and they go together: hazards hurt a `Health`, and a checkpoint is where a `Player` with a `Health` comes back. A file using another's module or event brings it in by the other file's name (`import Health, Died from "health";`), and the other file `export`s it.

**They're checked:** a test loads every file here together, as a game would, and plays a level that uses them all (`crates/game/src/recipes_tests.rs`). A recipe that stops working with a change to the engine fails the checks.

To try them, give the player the tag **Player** (Project settings › Tags) and a box collider, and put **Health** and **Player** on it.

## Health

Health a thing can lose and get back, safe for a moment after each hit so one touch isn't many. Anything can have it: the player, an enemy, a crate. At none left it sends the game-wide `Died`, and whoever cares hears it.

```cas
-- health.cas
import Entity from "game";

export event Died(Entity who);

export module Health {
    int most: 3 (1..20, "How much it can take");
    float safeFor: 1 (0..5, "Seconds it can't be hurt after a hit");
    private int left: 0;
    private float safe: 0;
    init {
        left: most;
    }
    update {
        is safe > 0? then {
            safe -: delta;
        }
    }
    method hurt(int amount) {
        is safe > 0 || left <= 0? then {
            return;
        }
        left -: amount;
        safe: safeFor;
        is left <= 0? then {
            send Died(entity);
        }
    }
    method heal() {
        left: most;
        safe: safeFor;                    -- a moment's safety, as after a hit
    }
    method int remaining() {
        return left;
    }
}
end
```

## Hazards

Spikes, lava, a saw: a zone that hurts whatever is in it with a `Health`, every tick it's there. The `Health`'s safe moment keeps standing in it from hurting every tick.

```cas
-- hazard.cas
import Entity from "game";
import Health from "health";

module Hazard {
    int damage: 1 (1..10, "How much it hurts each time");
    update {
        loop (Entity who in entity.inside()) {
            Health health: who.get(Health);
            is health != nothing? then {
                health.hurt(damage);
            }
        }
    }
}
end
```

Give the hazard a Zone the size of the spikes, on the player's layer. Enemies with a `Health` are hurt too; to spare them, put the zone on a layer they aren't on.

## Checkpoints

Where the player comes back after dying: the last checkpoint it walked through, or where it started.

```cas
-- checkpoint.cas
import Entity, Tag from "game";
import Health, Died from "health";

single module Respawn {
    Vector2 point: [0, 0];
}

module Checkpoint {
    link entity.Entered: reached;
    method reached(Entity who) {
        is who.hasTag(Tag.Player)? then {
            Respawn.point: entity.position;
        }
    }
}

module Player {
    link Died: died;
    init {
        Respawn.point: entity.position;   -- where it started, until a checkpoint
    }
    method died(Entity who) {
        is who == entity? then {
            entity.position: Respawn.point;
            entity.get(Health).heal();
        }
    }
}
end
```

A checkpoint is a Zone with nothing else: a flag's picture can be its child. To keep checkpoints in a saved game, save `Respawn` with `Save.write("respawn", Respawn)` (Saving and loading, in game-code.md). From another file, write `export` before `single module Respawn` first, and import it.

## Things to collect

Coins, gems, hearts: gone when the player touches them, telling the game what they were worth. Anything can listen for `Collected`: a purse counting, a sound, a screen showing the count.

```cas
-- coin.cas
import Entity, Tag from "game";

export event Collected(int worth);

module Coin {
    int worth: 1 (1..100, "What it's worth");
    link entity.Entered: touched;
    method touched(Entity who) {
        is who.hasTag(Tag.Player)? then {
            send Collected(worth);
            entity.remove();
        }
    }
}

export single module Purse {
    int coins: 0;
    link Collected: add;
    method add(int worth) {
        coins +: worth;
    }
}
end
```

Show the count on a screen by reading `Purse.coins`. For a sparkle as it's taken, `Effects.play(EffectFile.Sparkle, entity.position);` before `entity.remove();`.

## Doors and keys

Keys of colours the player picks up, and doors that open (go) when the player comes to them holding a key of their colour.

```cas
-- door.cas
import Entity, Tag from "game";

export state KeyColour = [Red, Blue, Gold];

single module Keyring {
    Array(KeyColour) held: [];
}

module Key {
    KeyColour colour: KeyColour.Red;
    link entity.Entered: touched;
    method touched(Entity who) {
        is who.hasTag(Tag.Player)? then {
            Keyring.held.add(colour);
            entity.remove();
        }
    }
}

module Door {
    KeyColour needs: KeyColour.Red;
    link entity.Entered: knocked;
    method knocked(Entity who) {
        is who.hasTag(Tag.Player) && Keyring.held.has(value: needs)? then {
            entity.remove();
        }
    }
}
end
```

The door has a box Collider, which stops the player, and a **Zone a little wider** than it: the player only ever touches the collider, and a zone notices what overlaps it by more than touching. Its picture can be its own Look or a child's. A door that opens with an animation instead of going: play the animation, then set `entity.layers: []` so it blocks nothing.

## Platforms that crumble

A platform that shakes for a moment once the player lands on it, then falls away, and comes back a little later.

```cas
-- crumble.cas
import Entity, Tag from "game";

module Crumble {
    float shakes: 0.5 (0..3, "Seconds it shakes before it falls");
    float comesBack: 3 (0..30, "Seconds until it's back");
    private Array(int) solid: [];
    private bool falling: false;
    link entity.Entered: stepped;
    method stepped(Entity who) {
        is falling || not who.hasTag(Tag.Player)? then {
            return;
        }
        falling: true;
        entity.flash: [1, 1, 1, 0.4];
        after shakes {
            solid: entity.layers;
            entity.layers: [16];          -- a layer nothing else is on
            entity.visible: false;
            after comesBack {
                entity.layers: solid;
                entity.visible: true;
                entity.flash: [1, 1, 1, 0];
                falling: false;
            }
        }
    }
}
end
```

Give the platform a box collider and a Zone a little taller than it, so standing on it is coming into the zone. Keep layer 16 free of everything else (Project settings › Layers), so a fallen platform blocks nothing.

## Going back to the last landing

Falling off the level puts the player back where it last landed, rather than at a checkpoint: for short gaps that cost a moment, not a life.

```cas
-- landing.cas
import Entity from "game";

module SafeLanding {
    float lowest: -20;                    -- below this, it's fallen out
    private Vector2 last: [0, 0];
    link entity.Landed: landed;
    init {
        last: entity.position;
    }
    method landed() {
        last: entity.position;
    }
    update {
        is entity.position.y < lowest? then {
            entity.position: last;
        }
    }
}
end
```

Put it on the player beside its character (or its own `move` code): both send `Landed`. To land a step back from the edge, keep the place from a moment before instead.

## A camera that only rises

A climbing game's camera: it follows the player across and up, but never back down, so falling leaves the player behind.

```cas
-- rising.cas
import Entity, Tag, World from "game";

module RisingCamera {
    private float highest: 0;
    init {
        highest: entity.position.y;
    }
    update {
        Array(Entity) players: World.tagged(Tag.Player);
        is players.count() == 0? then {
            return;
        }
        Vector2 at: players[0].position;
        is at.y > highest? then {
            highest: at.y;
        }
        entity.position: [at.x, highest];
    }
}
end
```

Put it on the active camera with Follows left empty on its card, so the code places it. To end the game when the player falls out of sight, compare its height with `highest`.

## Hits and landings that feel strong

A hit that flashes the thing white and stops the whole game for a moment, and a landing that squashes. `HitStop` is one for the whole game, so any code can stop it: `HitStop.holdFor(0.06);`.

```cas
-- feel.cas
import Entity, Hitbox, World from "game";

export single module HitStop {
    private int stops: 0;
    method holdFor(float seconds) {
        stops +: 1;
        int mine: stops;
        World.hold("Hit");
        after seconds {
            is mine == stops? then {      -- a newer hit lets go itself
                World.release("Hit");
            }
        }
    }
}

export module Feel {
    float stopFor: 0.06 (0..0.5, "Seconds the game stops on a hit");
    float flashFor: 0.1 (0..1, "Seconds it's white after that");
    float squash: 0.3 (0..0.8, "How flat it lands");
    link entity.StruckBy: struck;
    link entity.Landed: landed;
    method struck(Entity attacker, Hitbox with) {
        hit();
    }
    method hit() {
        entity.flash: [1, 1, 1, 1];
        after flashFor { entity.flash: nothing; }
        HitStop.holdFor(stopFor);
    }
    method landed() {
        entity.stretch: [1 + squash, 1 - squash];
        tween entity.stretch: [1, 1] over 0.2 ease Ease.Out;
    }
}
end
```

Put `Feel` on whatever can be hit or lands: a hitbox striking it or its character landing is enough, and other code can call its `hit()`. The game's own code, the screens and the sound go on through the stop; to keep something else moving, set its `entity.keepsRunning`. For a jump that stretches, set `entity.stretch` tall as it jumps and slide it back the same way.
