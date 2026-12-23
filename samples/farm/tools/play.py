"""Writes the way through a week on the farm as `playthrough.txt`.

Run from the sample's folder: `python3 tools/play.py`. Keys are held for as
many ticks as a walk takes: 15 a unit, at 4 units a second.
"""
import os

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
lines = ["# A week on the sample farm: run with",
         "#   cascade-engine --play samples/farm --inputs samples/farm/playthrough.txt",
         "# Written by tools/play.py.", ""]
tick = 1


def say(words):
    lines.append("# " + words)


def wait(ticks):
    global tick
    tick += ticks


def walk(key, units):
    lines.append("%d press %s" % (tick, key))
    wait(round(units * 15))
    lines.append("%d release %s" % (tick, key))
    wait(8)


def tap(keys, apart=4):
    for key in keys:
        lines.append("%d press %s" % (tick, key))
        wait(2)
        lines.append("%d release %s" % (tick, key))
        wait(apart)


def each_cell(keys):
    """Along the three cells, from the first, and back to it."""
    for n in range(3):
        if n:
            walk("D", 1)
        tap(keys)
    walk("A", 2)


def talk(chosen):
    """Starts talking, hears the first line, and takes options: how far down
    from the one lit each is."""
    tap("EEE", 8)
    for n, down in enumerate(chosen):
        tap("S" * down, 8)
        tap("E", 8)
        if n + 1 < len(chosen):
            tap("EE", 8)                     # the answer, then the options again


def to_field(far=5):
    """From the bed to the first cell."""
    walk("D", far)


def to_bed():
    walk("A", 5)
    tap("E")
    wait(90)


def to_town(again=True):
    """From the field to beside the flower bed: a little further when they
    come in where they last went out, at the very edge."""
    walk("S", 0.7)
    walk("D", 13)
    walk("D", 9.2 if again else 8.6)


def to_shop():
    walk("D", 10.5)
    walk("W", 2)


def home():
    """From the flower bed to the field."""
    walk("A", 10)
    walk("A", 12.2)
    walk("W", 0.7)


def pick_and_trade(first="Thursday"):
    """Pick them, give Mira one, sell the rest and buy seeds."""
    say("%s: pick them, give Mira one, sell the rest and buy seeds." % first)
    to_field()
    each_cell("E")
    to_town()
    talk([0])
    tap("EE", 8)
    say("The shop isn't open yet.")
    to_shop()
    walk("S", 1)
    wait(420)
    walk("W", 1.6)
    walk("W", 3)
    say("Sell, buy, and goodbye.")
    talk([0, 0, 1])
    walk("S", 3.2)
    walk("S", 2)
    walk("A", 10.5)
    home()
    to_bed()


def plant(day):
    say("%s: plant again." % day)
    to_field()
    tap("QQ")
    each_cell("EQEQQ")
    to_bed()


def water(day, take="Q"):
    say("%s: water them." % day)
    to_field()
    tap(take)
    each_cell("E")
    to_bed()


def week():
    say("Monday: dig, plant and water three cells, and to bed.")
    to_field(4)
    each_cell("EQEQEQ")
    to_bed()
    say("Tuesday: water them, and meet Mira in the town.")
    to_field()
    tap("QQ")
    each_cell("E")
    to_town(again=False)
    talk([0])
    home()
    to_bed()
    say("Wednesday: water them.")
    to_field()
    each_cell("E")
    to_bed()
    pick_and_trade()
    plant("Friday")
    water("Saturday")
    say("Sunday: water them. The shop is closed, and Tom sits by it.")
    to_field()
    each_cell("E")
    to_town()
    to_shop()
    walk("S", 2)
    walk("A", 5.5)
    walk("W", 1.8)
    tap("EEE", 8)
    walk("S", 1.8)
    walk("A", 5)
    home()
    to_bed()


def main():
    week()
    say("Monday again: pick them, and the morning loaded, pick them again.")
    to_field()
    each_cell("E")
    tap("L")
    wait(5)
    to_field()
    each_cell("E")
    open(os.path.join(ROOT, "playthrough.txt"), "w").write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
