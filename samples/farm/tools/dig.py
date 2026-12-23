"""Writes the way through the mine's ten floors as `mine.txt`.

Run from the sample's folder: `python3 tools/dig.py <the engine's program>`.
It plays a copy of the sample that says where everything is, looks, presses
the next few keys, and plays again from the start: a few minutes in all.
"""
import heapq, os, shutil, subprocess, sys, tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ENGINE = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else "cascade-engine"
WAYS = {"D": (1, 0), "A": (-1, 0), "W": (0, 1), "S": (0, -1)}
WATCH = '''import Entity, World, Tile from "game";
import Me from "code/me";
import Floor, Ladder, Slime, Gem from "code/mine";
single module Watch {
    int tick: 0;
    update {
        tick +: 1;
        is tick != LOOK? then { return; }
        Entity me: Me.farmer().entity;
        print("SEE at {me.position.x} {me.position.y} {Me.miner().health} {Me.miner().floor} {Me.day().day} {Me.day().hour} {Me.farmer().gems}");
        loop (Entity one in World.having(Slime)) { print("SEE slime {one.position.x} {one.position.y}"); }
        loop (Entity one in World.having(Gem)) { print("SEE gem {one.position.x} {one.position.y}"); }
        loop (Entity one in World.having(Ladder)) {
            is one.get(Ladder).down? then { print("SEE ladder {one.position.x} {one.position.y}"); }
        }
        loop (Entity one in World.having(Floor)) {
            loop (int y in 0..15) {
                string row: "";
                loop (int x in 0..23) { row: "{row}{either one.tileAt([x, y]) == nothing? "." or either one.tileAt([x, y]) == Tile.Ore? "o" or "#"}"; }
                print("SEE row {row}");
            }
        }
    }
}
end
'''


class Player:
    def __init__(self):
        self.lines, self.tick, self.log = [], 1, []
        self.copy = os.path.join(tempfile.mkdtemp(), "farm")
        shutil.copytree(ROOT, self.copy, ignore=shutil.ignore_patterns(".*"))
        mine = os.path.join(self.copy, "code", "mine.cas")
        with open(mine) as f:
            text = f.read()
        with open(mine, "w") as f:
            f.write(text.replace("\nmodule Ladder", "\nexport module Ladder").replace("\nmodule Gem", "\nexport module Gem"))

    def hold(self, key, ticks, after=3):
        self.lines += ["%d press %s" % (self.tick, key), "%d release %s" % (self.tick + ticks, key)]
        self.tick += ticks + after

    def say(self, words):
        self.lines.append("# " + words)

    def look(self):
        """Plays it all so far, and where everything is at the end."""
        with open(os.path.join(self.copy, "code", "watch.cas"), "w") as f:
            f.write(WATCH.replace("LOOK", str(self.tick)))
        inputs = os.path.join(self.copy, "now.txt")
        with open(inputs, "w") as f:
            f.write("\n".join(self.lines + ["%d press F9" % (self.tick + 1)]) + "\n")
        shutil.rmtree(os.path.join(self.copy, ".saves"), ignore_errors=True)
        ran = subprocess.run([ENGINE, "--play", self.copy, "--inputs", inputs], capture_output=True, text=True)
        self.log = ran.stdout.splitlines()
        seen = [line.split("SEE ", 1)[1].split() for line in self.log if "SEE " in line]
        if not seen:
            sys.exit(ran.stdout + ran.stderr)
        see = {"slimes": [], "loose": [], "rows": [], "ladder": None}
        for kind, *rest in seen:
            if kind == "at":
                x, y, health, floor, day, hour, gems = map(float, rest)
                see.update(at=(x, y), health=int(health), floor=int(floor), day=int(day), hour=hour, gems=int(gems))
            elif kind == "row":
                see["rows"].append(rest[0])
            elif kind == "slime":
                see["slimes"].append(tuple(map(float, rest)))
            elif kind == "gem":
                see["loose"].append(tuple(map(float, rest)))
            else:
                see["ladder"] = tuple(map(float, rest))
        return see


def way(rows, start, goal):
    """The cheapest cells from `start` to `goal`, digging where it's worth it."""
    best, todo, came = {start: 0}, [(0, start)], {}
    while todo:
        cost, at = heapq.heappop(todo)
        if at == goal:
            break
        for dx, dy in WAYS.values():
            to = (at[0] + dx, at[1] + dy)
            if not (0 <= to[0] < 24 and 0 <= to[1] < 16):
                continue
            more = cost + (1 if rows[to[1]][to[0]] == "." else 2.6)
            if more < best.get(to, 1e9):
                best[to], came[to] = more, at
                heapq.heappush(todo, (more, to))
    cells = [goal]
    while cells[-1] != start:
        cells.append(came[cells[-1]])
    return cells[::-1]


def step_along(play, see, goal):
    """The next few keys on the way to a cell: a slime near is fought first."""
    x, y = see["at"]
    for sx, sy in see["slimes"]:
        dx, dy = sx - x, sy - y
        if max(abs(dx), abs(dy)) < 1.7:
            key = ("D" if dx > 0 else "A") if abs(dx) >= abs(dy) else ("W" if dy > 0 else "S")
            play.hold(key, 2, 2)
            play.hold("E", 2, 16)
            return
    cell = (int(x // 1), int((y + 0.3) // 1))
    cells = way(see["rows"], cell, goal)
    if len(cells) < 2:
        cells = [cell, cell]
    step = (cells[1][0] - cell[0], cells[1][1] - cell[1])
    # In line with the way first, so no corner is caught.
    off = (cell[1] + 0.25 - y) if step[0] else (cell[0] + 0.5 - x)
    if abs(off) > 0.12 and step != (0, 0):
        key = ("W" if off > 0 else "S") if step[0] else ("D" if off > 0 else "A")
        play.hold(key, max(1, round(abs(off) * 15)))
        return
    if step == (0, 0):
        play.hold("S" if y > cell[1] + 0.5 else "W", 4)
        return
    key = next(k for k, v in WAYS.items() if v == step)
    if see["rows"][cells[1][1]][cells[1][0]] != ".":
        play.hold(key, 2, 2)
        play.hold("E", 2, 18)
        return
    # Short steps with a slime about.
    most = 1 if any(max(abs(a - x), abs(b - y)) < 7 for a, b in see["slimes"]) else 4
    run = 1
    while run + 1 < len(cells) and run < most and (cells[run + 1][0] - cells[run][0], cells[run + 1][1] - cells[run][1]) == step \
            and see["rows"][cells[run + 1][1]][cells[run + 1][0]] == ".":
        run += 1
    middle = (cell[0] + 0.5 + step[0] * run - x) * step[0] + (cell[1] + 0.25 + step[1] * run - y) * step[1]
    play.hold(key, max(2, round(middle * 15)))


def walk_to(play, x=None, y=None):
    at = play.look()["at"]
    far, keys = (x - at[0], "DA") if x is not None else (y - at[1], "WS")
    if abs(far) > 0.05:
        play.hold(keys[far < 0], max(1, round(abs(far) * 15)))


def to_town(play):
    walk_to(play, y=0.3)
    walk_to(play, x=16.2)


def main():
    play = Player()
    play.say("Through the town, and into the mine.")
    to_town(play)
    walk_to(play, x=24.5)
    walk_to(play, y=8.3)
    floor, gem = 0, None
    while True:
        see = play.look()
        if see["day"] > 1:
            sys.exit("the day ran out, or the farmer fainted, on floor %d" % see["floor"])
        if see["floor"] != floor:
            floor, gem = see["floor"], None
            play.say("Floor %d." % floor)
            print("floor", floor, "tick", play.tick, "health", see["health"], "hour %.1f" % see["hour"], "gems", see["gems"], flush=True)
        # The last floor's hoard lies free; the other gems are in the rock.
        hoard = [(int(x), int(y + 0.5)) for x, y in see["loose"]]
        hoard = [(x, y) for x, y in hoard if see["rows"][y][x] == "."]
        if floor == 10 and not hoard:
            break
        goal = hoard[0] if floor == 10 else (int(see["ladder"][0]), int(see["ladder"][1]))
        # On some floors, the nearest gem first.
        ores = [(x, y) for y, row in enumerate(see["rows"]) for x, c in enumerate(row) if c == "o"]
        x, y = see["at"]
        if floor == 1 and ores and gem is None:
            gem = min(ores, key=lambda o: abs(o[0] - x) + abs(o[1] - y))
        if gem == (int(x // 1), int((y + 0.3) // 1)):
            gem = goal
        goal = gem or goal
        step_along(play, see, goal)
        if play.tick > 7150:
            sys.exit("stuck on floor %d: %s" % (floor, see["at"]))
    play.say("The day out on the last floor, home asleep, and to the shop.")
    print("hour", see["hour"])
    play.tick += round((24 - see["hour"]) / 0.15 * 60) + 100
    to_town(play)
    walk_to(play, x=21)
    see = play.look()
    play.tick += max(0, round((9.1 - see["hour"]) / 0.15 * 60))
    walk_to(play, y=9.9)
    walk_to(play, y=2.4)
    play.hold("E", 2, 16)
    play.hold("E", 2, 16)
    play.hold("E", 2, 16)
    play.hold("E", 2, 30)
    play.say("Goodbye, and down the rope to where they were.")
    for key in ("E", "E", "S", "E"):
        play.hold(key, 2, 10)
    walk_to(play, y=-1)
    play.tick += 20
    walk_to(play, y=7.2)
    walk_to(play, x=24.5)
    walk_to(play, y=8.3)
    play.tick += 20
    play.look()
    print("\n".join(line for line in play.log if "SEE" not in line))
    print(play.look())
    head = ["# Down the sample farm's mine, ten floors: run with",
            "#   cascade-engine --play samples/farm --inputs samples/farm/mine.txt",
            "# Written by tools/dig.py.", ""]
    with open(os.path.join(ROOT, "mine.txt"), "w") as f:
        f.write("\n".join(head + play.lines) + "\n")


if __name__ == "__main__":
    main()
