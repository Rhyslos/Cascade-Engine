"""Writes the way through a year on the farm as `year.txt`.

Run from the sample's folder: `python3 tools/year.py <the engine's program>`.
The farm's and the town's days are `play.py`'s; the morning down the mine is
found by playing, as `dig.py` does.
"""
import os, sys

sys.dont_write_bytecode = True               # no caches left in the sample

import dig, play
from play import each_cell, pick_and_trade, plant, say, tap, to_bed, to_field, wait, water

DAYS = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]


def weekday(day):
    return "Day %d, a %s" % (day, DAYS[(day - 1) % 7])


def rest(day, why):
    say("%s: %s" % (weekday(day), why))
    tap("E")
    wait(90)


def down_the_mine(day):
    """One floor of the mine for its nearest gem, up again, and the gem sold."""
    say("%s: down the mine for a gem, and to the shop." % weekday(day))
    player = dig.Player()
    player.lines, player.tick = play.lines, play.tick
    dig.to_town(player)
    dig.walk_to(player, x=24.5)
    dig.walk_to(player, y=8.3)
    gem = None
    while True:
        see = player.look()
        if not see["rows"]:
            break
        x, y = see["at"]
        ores = [(x, y) for y, row in enumerate(see["rows"]) for x, c in enumerate(row) if c == "o"]
        gem = gem or min(ores, key=lambda o: abs(o[0] - x) + abs(o[1] - y))
        # The gem, then the ladder up.
        dig.step_along(player, see, gem if see["gems"] == 0 else (3, 12))
    dig.walk_to(player, y=7.2)
    dig.walk_to(player, x=21)
    see = player.look()
    player.tick += max(0, round((9.1 - see["hour"]) / 0.15 * 60))
    dig.walk_to(player, y=9.9)
    dig.walk_to(player, y=2.4)
    for key, after in (("E", 16), ("E", 16), ("E", 16), ("E", 16), ("E", 10), ("E", 10), ("S", 10), ("E", 20)):
        player.hold(key, 2, after)
    dig.walk_to(player, y=-1)
    player.tick += 20
    dig.walk_to(player, y=7.2)
    dig.walk_to(player, x=0)
    player.tick += 20
    dig.walk_to(player, x=-2.5)
    dig.walk_to(player, y=1.5)
    player.hold("E", 2, 90)
    play.tick = player.tick


def main():
    play.week()
    # Four days from planting to picking, round and round until the winter.
    for day in range(8, 21, 4):
        pick_and_trade(weekday(day))
        plant(weekday(day + 1)) if day < 20 else rest(day + 1, "a day off.")
        if day < 20:
            water(weekday(day + 2))
            water(weekday(day + 3), "")
    say("The winter: nothing grows.")
    plant(weekday(22))
    for day in range(23, 29):
        if day == 25:
            down_the_mine(day)
        else:
            rest(day, "a day in.")
    say("A year on, it's spring again, and what was planted in the winter grows.")
    water(weekday(29))
    water(weekday(30), "")
    water(weekday(31), "")
    say("%s: pick them." % weekday(32))
    to_field()
    each_cell("E")
    player = dig.Player()
    player.lines, player.tick = play.lines, play.tick
    player.look()
    print("\n".join(line for line in player.log if "SEE" not in line and "slime" not in line))
    head = ["# A year on the sample farm: run with",
            "#   cascade-engine --play samples/farm --inputs samples/farm/year.txt",
            "# Written by tools/year.py.", ""]
    with open(os.path.join(play.ROOT, "year.txt"), "w") as f:
        f.write("\n".join(head + play.lines[4:]) + "\n")


if __name__ == "__main__":
    main()
