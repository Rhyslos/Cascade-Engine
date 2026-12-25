# Recipes for a farming game

What every farming and life game writes for itself, written once in Cas for a game to copy: a calendar, crops, an inventory, a shop, friendships, and villagers who keep a schedule. They're game code, not engine features: copy a recipe's file into the project's folder and change it to suit the game.

Each block is a whole file, named on its first line, and they go together: the shop fills the bag, and the crops grow as the calendar's day ends. [game-code.md](game-code.md) says how each part of the engine they use works, and the other [recipes](recipes.md) have health, doors and the rest.

**They're checked:** a test loads every file here together, as a game would, and plays a few days with them (`crates/game/src/recipes_tests.rs`). The sample farm (`samples/farm`) has all of these grown into a whole game, played through a year.

To try them, give the player the tag **Player** (Project settings › Tags), and put **Calendar**, **Bag** and **Friends** on it. What's on the player goes with it from level to level (`World.visit`) and is in every saved game (`World.saveGame`), so nothing here has to save itself.

## The calendar

A clock, days, seasons and years, and the light of the day. It sends the game-wide `NewDay` as each day begins, and whoever cares hears it.

```cas
-- calendar.cas
import World from "game";

export state Season = [Springtime, Summer, Autumn, Winter];
export event NewDay(int day);

lock Array(string) weekdays: ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

export module Calendar {
    float hoursASecond: 0.02 (0.001..5, "How fast the day goes by");
    int daysASeason: 28 (1..100, "Days in each season");
    float wakes: 6 (0..23, "The hour a day begins");
    int day: 1;
    float hour: 6;
    update {
        hour +: hoursASecond * delta;
        World.setLight(light());
        is hour >= 24? then {
            nextDay();
        }
    }
    -- The night over: call it from a bed too.
    method nextDay() {
        day +: 1;
        hour: wakes;
        send NewDay(day);
    }
    method string weekday() {
        return weekdays[(day - 1) % 7];
    }
    method int year() {
        return ((day - 1) / (daysASeason * 4)).floor() + 1;
    }
    method Season season() {
        int n: ((day - 1) / daysASeason).floor() % 4;
        return either n == 0? Season.Springtime or either n == 1? Season.Summer or either n == 2? Season.Autumn or Season.Winter;
    }
    -- White by day, orange in the evening, then blue.
    private method Colour light() {
        is hour < 17? then {
            return [1, 1, 1];
        }
        Vector3 noon: [1, 1, 1];
        Vector3 dusk: [1, 0.72, 0.5];
        Vector3 night: [0.35, 0.4, 0.7];
        Vector3 now: either hour < 19? noon.lerp(dusk, (hour - 17) / 2) or dusk.lerp(night, Maths.min((hour - 19) / 2, 1));
        return [now.x, now.y, now.z];
    }
}

-- The calendar, wherever the player is.
export single module Today {
    method Calendar calendar() {
        return World.having(Calendar)[0].get(Calendar);
    }
}
end
```

- **On a screen:** `Screens.setText(ScreenPart.Hud.Time, "{Today.calendar().weekday()} {Today.calendar().hour.floor():00}:00");`.
- **The seasons' look:** give each sprite sheet a picture for each season in its **Looks** card, and call `World.setLook(Look.Winter);` as the season comes. `World.setLook(nothing);` goes back to its own picture, the first season's.
- **Spring is one of Cas's own words,** so a season can't be called that in code: `Springtime` can.
- **Going to bed:** a zone at the bed, and Use while the player stands in it, calls `Today.calendar().nextDay();` and then `World.saveGame("Day {Today.calendar().day}");`.

## Crops

The field is a tile map, and each cell keeps its own values: whether it's tilled and watered, how many days its crop has grown, and which crop it is. The crops themselves are a data table, so a new one is a new row, not new code.

- **Cell values** (the sprite sheet's page): `Tilled` and `Watered`, yes or no; `Days`, a number; `Crop`, words.
- **The table:** each row is a `Crop`, with the columns `days` (a whole number: how long it takes) and `item` (words: the `Item` it gives).

```cas
-- crops.cas
import Entity, CellFlag, CellNumber, CellWord, Crop from "game";
import NewDay, Today, Season from "calendar";

export module Field {
    link NewDay: night;
    -- Digs a cell: whether it could.
    method bool till(Vector2 cell) {
        is entity.tileAt(cell) == nothing || entity.cellFlag(cell, CellFlag.Tilled)? then {
            return false;
        }
        entity.setCellFlag(cell, CellFlag.Tilled, true);
        return true;
    }
    method bool plant(Vector2 cell, Crop crop) {
        is not entity.cellFlag(cell, CellFlag.Tilled) || planted(cell) != nothing? then {
            return false;
        }
        entity.setCellWord(cell, CellWord.Crop, "{crop}");
        entity.setCellNumber(cell, CellNumber.Days, 0);
        return true;
    }
    method water(Vector2 cell) {
        entity.setCellFlag(cell, CellFlag.Watered, entity.cellFlag(cell, CellFlag.Tilled));
    }
    -- Picks what's ripe in a cell: what it was, or nothing.
    method Crop pick(Vector2 cell) {
        Crop crop: planted(cell);
        is crop == nothing || entity.cellNumber(cell, CellNumber.Days) < crop.days? then {
            return nothing;
        }
        entity.setCellWord(cell, CellWord.Crop, "");
        return crop;
    }
    -- The crop in a cell, by the name the cell keeps.
    method Crop planted(Vector2 cell) {
        string name: entity.cellWord(cell, CellWord.Crop);
        loop (Crop each in Crop) {
            is "{each}" == name? then {
                return each;
            }
        }
        return nothing;
    }
    -- What was watered grows a day, but in the winter, and the soil dries.
    private method night(int day) {
        bool grows: Today.calendar().season() != Season.Winter;
        loop (Vector2 cell in entity.paintedCells()) {
            is entity.cellFlag(cell, CellFlag.Watered)? then {
                entity.setCellFlag(cell, CellFlag.Watered, false);
                is grows && planted(cell) != nothing? then {
                    entity.setCellNumber(cell, CellNumber.Days, entity.cellNumber(cell, CellNumber.Days) + 1);
                }
            }
        }
    }
}
end
```

- **The cell in front of the player:** `field.cellAt(entity.position + [1, 0])` for one facing right.
- **Showing it:** paint the soil with `entity.setTile(cell, Tile.Soil);`, and each crop, as grown as it is, on a second tile map over the field. The sample's `code/field.cas` does both.
- **Away for a while:** the field only hears `NewDay` in the level that's open. For a farm the player leaves for some days, keep the last day it saw, and run the night once for each since, as the sample does.
- **A rainy day** waters every tilled cell in the morning. Rain itself is an effect whose **Where** is the whole view, turned on with `entity.effectOn`.

## An inventory

A bag of so many slots, each a kind of item and how many of it. What an item is (its name, its price, how many fit a slot) is a data table; what's in the bag is the game's.

- **The table:** each row is an `Item`, with the columns `name` (words), `price` and `stack` (whole numbers).

```cas
-- inventory.cas
import World, Item from "game";

export module Bag {
    int slots: 12 (1..200, "How many kinds and stacks it holds");
    int gold: 0;
    private Array(int) held: [];          -- how many, by the item
    -- Puts some in: whether they fit.
    method bool add(Item item, int many) {
        int now: held.get(item, 0);
        is used() - slotsFor(item, now) + slotsFor(item, now + many) > slots? then {
            return false;
        }
        held[item]: now + many;
        return true;
    }
    -- Takes some out: whether there were so many.
    method bool take(Item item, int many) {
        int now: held.get(item, 0);
        is now < many? then {
            return false;
        }
        held[item]: now - many;
        is now == many? then {
            held.remove(key: item);
        }
        return true;
    }
    method int count(Item item) {
        return held.get(item, 0);
    }
    -- A line for each kind held, in the table's order, for a list on a screen.
    method Array(string) lines() {
        Array(string) found: [];
        loop (Item item in Item) {
            is count(item) > 0? then {
                found.add("{item.name} x{count(item)}");
            }
        }
        return found;
    }
    private method int used() {
        int all: 0;
        loop (Item item in Item) {
            all +: slotsFor(item, count(item));
        }
        return all;
    }
    private method int slotsFor(Item item, int many) {
        return (many / item.stack).ceil();
    }
}

-- The player's bag, wherever the player is.
export single module Mine {
    method Bag bag() {
        return World.having(Bag)[0].get(Bag);
    }
}
end
```

- **On a screen:** `Screens.setItems(ScreenPart.Bag.List, Mine.bag().lines());` fills a list, one line for each kind.
- **Items lying about** are a zone each, with code that calls `add` as the player comes in and `entity.remove()` if it fitted.

## A shop

What a shop sells, when it's open, and buying and selling through the bag.

```cas
-- shop.cas
import Item from "game";
import Bag, Mine from "inventory";
import Today from "calendar";

export module Shop {
    float opens: 9 (0..24, "The hour it opens");
    float closes: 17 (0..24, "The hour it closes");
    float pays: 0.5 (0..1, "The share of an item's price it pays for one");
    method bool isOpen() {
        float hour: Today.calendar().hour;
        return Today.calendar().weekday() != "Sunday" && hour >= opens && hour < closes;
    }
    -- Sells the player some: whether it was open, and they could pay and carry them.
    method bool buy(Item item, int many) {
        Bag bag: Mine.bag();
        int cost: item.price * many;
        is not isOpen() || bag.gold < cost || not bag.add(item, many)? then {
            return false;
        }
        bag.gold -: cost;
        return true;
    }
    method bool sell(Item item, int many) {
        is not isOpen() || not Mine.bag().take(item, many)? then {
            return false;
        }
        Mine.bag().gold +: (item.price * many * pays).round();
        return true;
    }
}
end
```

- **In a conversation:** an option's **Condition** can be `Mine.bag().gold >= 15`, and its **Effect** `World.having(Shop)[0].get(Shop).buy(Item.Seeds, 3);`.
- **As a page of goods:** a list on a screen, its button heard by a link, as in [Screens](game-code.md#screens): the item's number is its place in the lines you gave the list.

## Friendships

How fond each villager is of the player, by name: a little for a chat, once a day, and more for a present they like.

```cas
-- friends.cas
import World, Item from "game";
import Today from "calendar";
import Mine from "inventory";

export module Friends {
    int most: 10 (1..100, "Hearts a friendship can reach");
    private Array(int) points: [];        -- 100 to a heart, by the villager's name
    private Array(int) talked: [];        -- the day each was last talked to
    private Array(int) given: [];         -- and last given something
    method int hearts(string who) {
        return Maths.min((points.get(who, 0) / 100).floor(), most);
    }
    -- A chat: worth something once a day.
    method talk(string who) {
        is talked.get(who, 0) != today()? then {
            talked[who]: today();
            grow(who, 20);
        }
    }
    -- A present, once a day: whether they took it.
    method bool give(string who, Item item, bool liked) {
        is given.get(who, 0) == today() || not Mine.bag().take(item, 1)? then {
            return false;
        }
        given[who]: today();
        grow(who, either liked? 80 or 30);
        return true;
    }
    private method grow(string who, int much) {
        points[who]: points.get(who, 0) + much;
    }
    private method int today() {
        return Today.calendar().day;
    }
}

-- The player's friendships, wherever the player is.
export single module Fond {
    method Friends friends() {
        return World.having(Friends)[0].get(Friends);
    }
}
end
```

- **What they say to a friend:** an option's or a line's **Condition**, such as `Fond.friends().hearts("Mira") >= 3`.
- **What each likes** fits a table: a row for each villager, with a column naming the item.

## Schedules

Where each villager is at each hour, as a table anyone can read and change. They walk there by a way they find themselves (`entity.walkTo`), round whatever blocks.

- **The table:** each row is a `Stop`, with the columns `who` and `place` (words) and `hour` (a whole number: from when they're there). List each villager's stops in the order of the day, the first at hour 0.
- **The places:** an entity at each, with `Place` on it and its name in **Called**.

```cas
-- schedule.cas
import Entity, World, Stop from "game";
import Today from "calendar";

export module Place {
    string called: "";
}

export module Villager {
    string called: "";                    -- their name in the table
    private string place: "";             -- where they are, or are on their way to
    update {
        string next: wanted();
        is next == place? then {
            return;
        }
        Entity spot: find(next);
        is spot == nothing? then {
            return;
        }
        -- The first time, they're there already.
        is place == "" || not entity.walkTo(spot.position)? then {
            entity.position: spot.position;
        }
        place: next;
    }
    -- The last stop of theirs begun today.
    private method string wanted() {
        string found: "";
        loop (Stop each in Stop) {
            is each.who == called && each.hour <= Today.calendar().hour? then {
                found: each.place;
            }
        }
        return found;
    }
    private method Entity find(string name) {
        loop (Entity one in World.having(Place)) {
            is one.get(Place).called == name? then {
                return one;
            }
        }
        return nothing;
    }
}
end
```

- **Give each villager** a box collider and a **Character** seen from above. In **Moves with**, pick an axis no key moves (make one in Project settings › Actions and leave it empty), or the villagers walk with the player's keys. They still play their walking animation, and never block each other.
- **Days of their own:** a `day` column, and the sample's `code/villager.cas`, which looks for a stop on this weekday first.
- **Tiles to keep off:** untick **Walk on it** for a flower bed on its sprite sheet, and villagers go round it.
- **Many setting off at once** each look for a way in the same tick. With dozens, spread their hours in the table by a few minutes each (an `hour` kind of number takes 9.1).
