"""Makes main.clevel: python tools/make.py, from the sample's folder."""

out = ["format = 2\n"]
count = 0
# What new things go in, if anything.
within = None


def entity(name, at, parts, parent=None):
    global count
    parent = within if parent is None else parent
    under = "" if parent is None else f"parent = {parent}\n"
    out.append(
        f'[[entity]]\nname = "{name}"\n{under}[entity.in3d]\nposition = {[round(v, 3) for v in at]}\n{parts}'
    )
    count += 1
    return count - 1


def group(name):
    """What's made from here on goes in an entity called `name`."""
    global within
    within = None
    within = entity(name, [0.0, 0.0, 0.0], "")


def turned(x, y, z):
    return f"turn = [{x}, {y}, {z}]\n"


def shape(size, colour, kind=None):
    is_ = f'is = "{kind}"\n' if kind else ""
    return f"[entity.in3d.shape]\n{is_}size = {size}\ncolour = {colour}\n"


def block(name, at, size, colour, turn=(0, 0, 0), kind=None, more="", parent=None, heavy=1.0):
    weighs = "" if heavy == 1.0 else f"heavy = {heavy}\n"
    parts = turned(*turn) + shape(size, colour, kind) + "[entity.in3d.collider]\n" + weighs
    return entity(name, at, parts + more, parent)


def loose(name, at, size, colour, heavy, turn=(0, 0, 0), kind=None, more="", grip=0.6):
    parts = turned(*turn) + shape(size, colour, kind)
    solid = f"[entity.in3d.collider]\nheavy = {heavy}\ngrip = {grip}\n[entity.in3d.body]\n"
    return entity(name, at, parts + solid + more)


def module(name, values):
    return f'[[entity.code]]\nmodule = "{name}"\n' + (f"values = {{ {values} }}\n" if values else "")


def tank(size, full, more=""):
    """Water that holds only so much, a share of it full."""
    return f'[entity.in3d.area]\ndoes = "water"\nsize = {size}\nfull = {full}\n{more}'


def opening(name, at, size, turn, more="", parent=None):
    parts = turned(*turn) + f'[entity.in3d.area]\ndoes = "opening"\nsize = {size}\n'
    return entity(name, at, parts + more, parent)


STONE = [0.46, 0.47, 0.5]
PALE = [0.62, 0.62, 0.6]
WARM = [0.62, 0.46, 0.3]
WOOD = [0.5, 0.36, 0.22]
RED = [0.62, 0.26, 0.2]
BLUE = [0.3, 0.42, 0.55]
DARK = [0.12, 0.13, 0.15]
# How high the quay is over the sea, which is at 0.
QUAY = 1.3

entity("Sun", [-4.0, 9.0, -4.0], turned(45.25, 45.0, 0.0) + "[entity.in3d.sun]\nfog = 90.0\n")
entity(
    "Sea",
    [0.0, -12.0, 0.0],
    '[entity.in3d.area]\ndoes = "water"\nsize = [120.0, 12.0, 120.0]\nwaves = 0.12\nlong = 9.0\nheading = 60.0\n',
)
block("Bed", [0.0, -13.0, 0.0], [120.0, 1.0, 120.0], [0.3, 0.32, 0.3])
hero = entity(
    "Hero",
    [0.0, QUAY, -9.0],
    shape([0.5, 1.35, 0.5], BLUE, "cylinder") + "[entity.in3d.character]\n",
)
head = entity("Head", [0.0, 1.38, 0.0], shape([0.42, 0.42, 0.42], BLUE, "ball"), hero)
entity("Visor", [0.0, 0.2, 0.17], shape([0.3, 0.1, 0.12], DARK), head)
entity(
    "Camera",
    [0.0, 2.665, -4.347],
    turned(15.0, 0.0, 0.0) + "[entity.in3d.camera]\nangle = 60.0\n[entity.in3d.camera.round]\nfar = 7.0\n",
    hero,
)

group("Quay")
block("Stones", [0.0, -12.0, -10.0], [40.0, 12.0 + QUAY, 14.0], STONE)
block("Gangway", [0.0, QUAY - 0.1, -2.75], [1.4, 0.1, 1.7], WOOD)
# Out of the water again.
block("Steps", [-8.0, -2.5, -1.0], [3.0, 2.5 + QUAY, 5.0], PALE, (0, 180, 0), "stairs")

group("Tower")
for n, (x, z) in enumerate([(-1.3, -1.3), (1.3, -1.3), (-1.3, 1.3), (1.3, 1.3)]):
    block(f"Post{n + 1}", [9.0 + x, QUAY, -9.0 + z], [0.25, 2.6, 0.25], DARK)


def basin(name, at, size, full, colour):
    """A tank with a floor and four walls, `size` big inside."""
    x, y, z = at
    w, h, d = size
    block(f"{name}Floor", [x, y - 0.2, z], [w + 0.4, 0.2, d + 0.4], colour)
    for side, by in [("Left", -1), ("Right", 1)]:
        block(f"{name}{side}", [x + by * (w / 2 + 0.1), y, z], [0.2, h, d + 0.4], colour)
    for side, by in [("Back", -1), ("Front", 1)]:
        block(f"{name}{side}", [x, y, z + by * (d / 2 + 0.1)], [w, h, 0.2], colour)
    entity(name, at, tank(size, full, "colour = [0.2, 0.5, 0.6]\n"))


basin("Cistern", [9.0, QUAY + 2.8, -9.0], [2.6, 1.4, 2.6], 0.95, RED)
basin("Trough", [9.0, QUAY + 0.2, -5.9], [2.6, 1.0, 2.6], 0.0, PALE)
# From the foot of one, past its wall, down into the other.
opening("Tap", [9.0, QUAY + 2.81, -7.6], [0.5, 0.35, 1.2], (0, 0, 0), module("Valve", "every_so_often = 9.0"))
for n in range(3):
    loose(f"Duck{n + 1}", [8.3 + 0.7 * n, QUAY + 0.3, -5.9], [0.35, 0.25, 0.45], [0.9, 0.75, 0.2], 0.3)

group("Afloat")
# 4 wide, 2.4 high and 9 long, and weighing what has it lie 1 deep.
WIDE, HIGH, LONG, THICK = 4.0, 2.4, 9.0, 0.2
ship = entity(
    "Ship",
    [0.0, -1.0, 2.75],
    shape([WIDE, THICK, LONG], WOOD) + "[entity.in3d.collider]\n[entity.in3d.body]\nweight = 36.0\n",
)
for side, by in [("Port", -1), ("Starboard", 1)]:
    block(side, [by * (WIDE - THICK) / 2, THICK, 0.0], [THICK, HIGH - THICK, LONG], WARM, parent=ship)
for side, by in [("Stern", -1), ("Bow", 1)]:
    block(side, [0.0, THICK, by * (LONG - THICK) / 2], [WIDE - 2 * THICK, HIGH - THICK, THICK], WARM, parent=ship)
# Two holds, a wall between them with a doorway.
IN = WIDE - 2 * THICK
for side, by in [("Left", -1), ("Right", 1)]:
    block(f"{side}Wall", [by * 1.2, THICK, 0.0], [1.2, HIGH - THICK - 0.2, THICK], WOOD, parent=ship)
block("Deck", [0.0, HIGH - 0.2, -3.6], [IN, 0.2, 1.4], WOOD, parent=ship, heavy=0.2)
block("Ladder", [0.0, THICK, -1.65], [1.2, HIGH - THICK - 0.05, 2.5], WOOD, (0, 180, 0), "stairs", parent=ship, heavy=0.1)
for side, by in [("Aft", -1), ("Fore", 1)]:
    long = (LONG - 3 * THICK) / 2
    entity(
        f"{side}Hold",
        [0.0, THICK, by * (long + THICK) / 2],
        tank([IN, HIGH - THICK, long], 0.0) + module("Pump", ""),
        ship,
    )
opening("Doorway", [0.0, THICK, 0.0], [1.2, 2.0, 0.4], (0, 0, 0), parent=ship)
opening(
    "Leak",
    [WIDE / 2 - THICK / 2, 0.35, 3.0],
    [0.6, 0.4, 0.5],
    (0, -90, 0),
    "off = true\n" + module("Valve", ""),
    ship,
)
for n in range(3):
    loose(f"Cargo{n + 1}", [-1.2 + 0.9 * n, -0.8, 5.4], [0.7, 0.7, 0.7], RED, 0.35)
for n in range(4):
    loose(f"Barrel{n + 1}", [5.0 + 1.6 * n, 0.5, 4.0 + (n % 2)], [0.7, 1.0, 0.7], WARM, 0.4, (0, 0, 80), "cylinder")

with open("main.clevel", "w", encoding="utf-8", newline="\n") as file:
    file.write("\n".join(out))
