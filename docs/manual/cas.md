# Cas in ten minutes

> Enough of the Cas language to read every example in this guide and write your own.

## When to use it
Read it beside [Game code: the basics](game-code-basics.md). If you've programmed before, look out for four things: `:` gives a value, `is … ?` asks a question, every statement ends with `;`, and nothing is called `if`.

## Values and names
```cas part
int lives: 3;                      -- a whole number
float speed: 4.5;                  -- a number with a point
bool open: false;                  -- true or false
string name: "Mira";               -- text
Vector2 place: [3, 1.5];           -- across and up
Colour red: "#E05050";
```

`:` **gives** a value, both when a name is made and later. `=` on its own isn't used, and `==` **compares**.

```cas part
int coins: 10;
coins: 12;                         -- now it's 12
coins +: 5;                        -- 5 more: 17
coins -: 1;                        -- one less: 16
print("You have {coins} coins");   -- values inside text go in braces
```

`--` starts a comment, for people to read. Cas skips it.

## Questions
```cas part
int hp: 3;
is hp <= 0? then {
    print("out");
} or is hp == 1? then {
    print("careful!");
} or {
    print("fine");
}
```

- Compare with `==`, `!=` (not the same), `<`, `<=`, `>` and `>=`.
- Put questions together with `&&` (and), `||` (or) and `not`.
- `either` picks one of two values: `float way: either hp > 1? 1 or -1;`

## Nothing
A name for an entity or a module can hold `nothing`: there's none. Ask before you use it.

```cas part
Entity enemy: World.nearest(entity.position, Tag.Enemy);
is enemy != nothing? then {
    print("one at {enemy.position}");
}
```

## Lists and loops
```cas part
Array(string) bag: ["apple", "rope"];
bag.add("lamp");
print(bag.count());                -- 3
print(bag[0]);                     -- apple: counting starts at 0
is bag.has(value: "rope")? then {
    print("we can climb");
}
loop (string thing in bag) {
    print(thing);
}
loop (int i in 1..5) {             -- 1, 2, 3, 4 and 5
    print(i);
}
```

`stop;` leaves a loop, and `skip;` goes on to its next round. A list can have names for its places too: `Array(int) prices: ["sword": 10, "apple": 2];` and then `prices["apple"]`.

## Modules and methods
A module holds values (**fields**) and what can be done with them (**methods**).

```cas
module Chest {
    int gold: 50;
    bool open: false;
    method int take(int most) {
        int taken: Maths.min(gold, most);
        gold -: taken;
        return taken;
    }
    method close() {
        open: false;
    }
}
end
```

`method int take(int most)` gives back an `int`, with `return`. `method close()` gives nothing back.

## States
A state is a list of options, for something that's always exactly one of them. It's often clearer than several `bool`s.

```cas
state Mood = [Asleep, Curious, Angry];

module Bear {
    Mood mood: Mood.Asleep;
    method poke() {
        check mood {
            when Asleep => mood: Curious;
            when Curious => mood: Angry;
            when Angry => print("run!");
        }
    }
}
end
```

`check` must answer every option, so when you add one, Cas shows you each place that needs to know.

A module can have a state of its own, with an `update` for each option. That's how [an enemy that thinks](enemies.md#an-enemy-that-thinks) is written.

## Time
```cas
module Lamp {
    init {
        after 2 {
            print("two seconds later");
        }
        every 0.5 {
            entity.visible: not entity.visible;
        }
        tween entity.position: [0, 3] over 1;
    }
}
end
```

`after` does something once, `every` does it again and again, and `tween` slides a value to a new one over some seconds.

## Useful tools
| Write | It gives |
|---|---|
| `Maths.clamp(x, 0, 10)` | `x`, but never under 0 or over 10. |
| `Maths.min(a, b)`, `Maths.max(a, b)` | The smaller, the bigger. |
| `Maths.lerp(a, b, 0.5)` | Halfway between. |
| `Random.int(1, 6)` | A roll of a dice. |
| `Random.chance(0.25)` | `true` one time in four. |
| `Random.pick(bag)` | Something from a list. |
| `place.distanceTo(other)` | How far apart two places are. |
| `"{gold:000}"` | A number with zeros in front: `007`. |

## Tips and common problems
- **Problem:** "The file doesn't end with `end`". **Fix:** write `end` on the last line, after the last `}`.
- **Problem:** a message you don't understand. **Fix:** read it to the end. It nearly always shows what to write instead.

## Related
- [Writing code](code-page.md)
- The whole language is in [Cas's rulebook](https://github.com/Rhyslos/Cas/blob/main/RULEBOOK.md).
