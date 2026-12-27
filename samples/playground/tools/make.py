"""Makes the level, the ball and the bomb: python tools/make.py, from the sample's folder."""

import math

out = ["format = 2\n", 'screens = ["Aim"]\n\n']
count = 0
# What new things go in, if anything.
within = None


def entity(name, at, parts, parent=None):
    global count
    parent = within if parent is None else parent
    under = "" if parent is None else f"parent = {parent}\n"
    # What it's joined to and its tags are the entity's own, so they go before its parts.
    lines = parts.split("\n")
    for line in [line for line in lines if line.startswith(("joined_to", "tags"))]:
        under += line + "\n"
        lines.remove(line)
    parts = "\n".join(lines)
    out.append(f'[[entity]]\nname = "{name}"\n{under}[entity.in3d]\nposition = {[round(v, 3) for v in at]}\n{parts}')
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


def block(name, at, size, colour, turn=(0, 0, 0), kind=None, more="", parent=None, solid=""):
    parts = turned(*turn) + shape(size, colour, kind) + "[entity.in3d.collider]\n" + solid
    return entity(name, at, parts + more, parent)


def loose(name, at, size, colour, heavy, turn=(0, 0, 0), kind=None, more="", solid="", body=""):
    parts = 'tags = ["Loose"]\n' + turned(*turn) + shape(size, colour, kind)
    parts += f"[entity.in3d.collider]\nheavy = {heavy}\n{solid}[entity.in3d.body]\n{body}"
    return entity(name, at, parts + more)


def joint(kind, at, to=None, own="", **settings):
    """A joint `at` a place on its entity, `own` being what it has of its own in 3D."""
    said = "" if to is None else f"joined_to = {to}\n"
    said += f'[entity.joint]\nis = "{kind}"\n'
    for name, value in settings.items():
        said += f"{name} = {value}\n"
    return said + f"[entity.joint.solid]\nat = {at}\n{own}"


def breaks(bits, hard, near=0.0, inside=None, lasts=12.0, again=False):
    said = f"[entity.breaks]\nbits = {bits}\nhard = {hard}\nlasts = {lasts}\nnear = {near}\n"
    said += "again = true\n" if again else ""
    return said + (f"inside = {inside}\n" if inside else "")


def module(name, values=""):
    return f'[[entity.code]]\nmodule = "{name}"\n' + (f"values = {{ {values} }}\n" if values else "")


GROUND = [0.35, 0.39, 0.34]
STONE = [0.47, 0.48, 0.51]
PALE = [0.66, 0.65, 0.62]
WARM = [0.62, 0.46, 0.3]
WOOD = [0.5, 0.36, 0.22]
RED = [0.64, 0.27, 0.2]
BLUE = [0.3, 0.42, 0.55]
YELLOW = [0.85, 0.66, 0.2]
GREEN = [0.35, 0.55, 0.35]
DARK = [0.13, 0.14, 0.16]
GLASS = [0.62, 0.78, 0.82]

entity("Sun", [-4.0, 9.0, -4.0], turned(48.0, 35.0, 0.0) + "[entity.in3d.sun]\nfog = 110.0\n")
hero = entity(
    "Hero",
    [0.0, 0.0, 0.0],
    'tags = ["Player"]\n[entity.in3d.character]\n' + module("Arms"),
)
camera = entity(
    "Camera",
    [0.0, 1.65, 0.0],
    "[entity.in3d.camera]\nangle = 65.0\n[entity.in3d.camera.round]\nhigh = 1.65\nfar = 0.0\n",
    hero,
)
entity("Launcher", [0.22, -0.2, 0.5], turned(86.0, -5.0, 0.0) + shape([0.055, 0.3, 0.055], DARK, "cylinder"), camera)


group("Ground")
# A square with a hole in it for the pool: POOL is its middle, WIDE its side.
SIDE, POOL, WIDE, DEEP = 45.0, (-17.0, 8.0), 14.0, 3.0
x, z = POOL
h = WIDE / 2
for name, x0, x1, z0, z1 in [
    ("Near", -SIDE, SIDE, -SIDE, z - h),
    ("Far", -SIDE, SIDE, z + h, SIDE),
    ("Left", -SIDE, x - h, z - h, z + h),
    ("Right", x + h, SIDE, z - h, z + h),
]:
    block(name, [(x0 + x1) / 2, -DEEP, (z0 + z1) / 2], [x1 - x0, DEEP, z1 - z0], GROUND)
block("Bed", [x, -DEEP - 1.0, z], [WIDE, 1.0, WIDE], PALE)
block("PoolSteps", [x + h - 1.5, -DEEP, z - h + 1.5], [3.0, DEEP, 3.0], PALE, (0, 90, 0), "stairs")

group("Pool")
entity(
    "Water",
    [x, -DEEP, z],
    f'[entity.in3d.area]\ndoes = "water"\nsize = [{WIDE}, {DEEP - 0.35}, {WIDE}]\nwaves = 0.08\nlong = 5.0\n',
)
loose("Raft", [x, 0.0, z], [3.2, 0.35, 3.2], WOOD, 0.4)
for n in range(5):
    loose(f"Barrel{n + 1}", [x - 4.5 + 2.2 * n, 0.4, z + 4.0 - (n % 2)], [0.7, 1.0, 0.7], [RED, BLUE][n % 2], 0.35, (0, 0, 80), "cylinder")
for n in range(3):
    loose(f"Float{n + 1}", [x - 4.0, 0.3, z - 3.0 + 1.4 * n], [0.6] * 3, WARM, [0.2, 0.6, 1.6][n])

group("Bricks")
ROWS, ACROSS = 9, 8
for row in range(ROWS):
    halves = row % 2 == 1
    for n in range(ACROSS + halves):
        across, long = float(n), 1.0
        if halves:
            across = n - 0.5
            if n in (0, ACROSS):
                across, long = (-0.25, 0.5) if n == 0 else (ACROSS - 0.75, 0.5)
        colour = [round(c * (0.9 + 0.06 * ((3 * row + 5 * n) % 4)), 3) for c in RED]
        loose(f"Brick{row}x{n}", [-3.5 + across, 0.4 * row, 15.0], [long - 0.01, 0.4, 0.5], colour, 1.2)

group("House")
# Walls and a floor that come apart where they're hit, on four posts that break.
HX, HZ = 10.0, 16.0
wall = breaks(22, 5.0, 1.1, STONE)
for name, px, pz, size in [
    ("Back", 0.0, 2.85, [6.0, 3.0, 0.3]),
    ("West", -2.85, 0.0, [0.3, 3.0, 5.4]),
    ("East", 2.85, 0.0, [0.3, 3.0, 5.4]),
]:
    block(f"{name}Wall", [HX + px, 0.0, HZ + pz], size, PALE, more=wall)
for n, px in enumerate([-2.0, 2.0]):
    block(f"Front{n + 1}", [HX + px, 0.0, HZ - 2.85], [2.0, 3.0, 0.3], PALE, more=wall)
loose("Roof", [HX, 3.0, HZ], [6.4, 0.25, 6.4], WARM, 0.6, more=breaks(20, 9.0, 0.0, WOOD))
shut = joint("pin", [-0.95, 1.0, 0.0], springs=[0.4, 0.7], limits=[-110.0, 110.0])
loose("Door", [HX, 0.03, HZ - 2.85], [1.9, 2.3, 0.08], WOOD, 0.4, more=breaks(10, 3.0) + shut)

group("Glass")
for n in range(3):
    # Panes hang in frames of two posts.
    px = 19.0 + 3.0 * n
    block(f"Pane{n + 1}", [px, 0.1, 11.0], [2.7, 2.4, 0.06], GLASS, more=breaks(26, 0.6, 0.0, None, 8.0))
for n in range(4):
    block(f"Post{n + 1}", [17.5 + 3.0 * n, 0.0, 11.0], [0.2, 2.8, 0.2], DARK)

group("Range")
block("Shelf", [22.0, 0.0, 16.0], [7.0, 1.2, 0.8], WOOD)
for n in range(7):
    loose(f"Tin{n + 1}", [19.3 + 0.9 * n, 1.2, 16.0], [0.3, 0.45, 0.3], [YELLOW, GREEN, BLUE][n % 3], 0.3, kind="cylinder")
for row in range(4):
    for n in range(4 - row):
        at = [20.8 + 0.8 * n + 0.4 * row, 0.7 * row, 20.0]
        loose(f"Crate{row}x{n}", at, [0.7] * 3, WARM, 0.35, more=breaks(8, 3.0, 0.0, WOOD))

group("Dominoes")

for n in range(34):
    # Round a half ring, each facing along it.
    angle = math.pi * n / 33
    at = [16.0 + 5.5 * math.cos(angle), 0.0, -2.0 - 5.5 * math.sin(angle)]
    loose(f"Tile{n + 1}", at, [0.6, 1.1, 0.14], [PALE, DARK][n % 2], 0.6, (0, round(-math.degrees(angle), 2), 0))

group("Playthings")
block("Trestle", [4.0, 0.0, -9.0], [0.3, 0.6, 1.2], DARK)
hinge = joint("pin", [0.0, 0.05, 0.0], None, 'about = "z"\n')
loose("Seesaw", [4.0, 0.65, -9.0], [5.0, 0.1, 1.0], WOOD, 0.6, more=hinge)
loose("Weight", [5.9, 0.75, -9.0], [0.8] * 3, DARK, 1.2)
# A mast with a ball on a chain, and a tower for it to knock down.
block("Mast", [-3.5, 0.0, -12.0], [0.4, 6.0, 0.4], DARK)
block("Boom", [-5.4, 6.0, -12.0], [4.2, 0.3, 0.4], DARK)
last = None
for n in range(7):
    ball = joint("ball", [0.0, 0.5, 0.0], last)
    last = loose(f"Link{n + 1}", [-7.0, 5.5 - 0.5 * n, -12.0], [0.12, 0.46, 0.12], PALE, 7.0, more=ball)
loose("Wrecker", [-7.0, 1.5, -12.0], [1.0] * 3, DARK, 2.0, kind="ball", more=joint("ball", [0.0, 1.0, 0.0], last))
for row in range(5):
    for n in range(4):
        dx, dz = [(-0.4, -0.4), (0.4, -0.4), (-0.4, 0.4), (0.4, 0.4)][n]
        loose(f"Stack{row}x{n}", [-9.6 + dx, 0.8 * row, -12.0 + dz], [0.8] * 3, WARM, 0.3, more=breaks(8, 4.0, 0.0, WOOD))
# Air blowing up, with balls dancing in it.
block("Fan", [-15.0, 0.0, -10.0], [3.0, 0.2, 3.0], DARK, kind="cylinder")
entity("Blows", [-15.0, 0.2, -10.0], '[entity.in3d.area]\ndoes = "wind"\nsize = [3.0, 6.0, 3.0]\nway = [0.0, 9.0, 0.0]\nstrength = 4.0\n')
for n in range(5):
    loose(f"Dancer{n + 1}", [-15.6 + 0.3 * n, 1.0 + 0.7 * n, -10.3 + 0.2 * (n % 3)], [0.5] * 3, [YELLOW, RED, BLUE, GREEN, PALE][n], 0.06, kind="ball")
# Logs held back by a board that breaks.
block("Ramp", [-24.0, 0.0, -14.0], [4.0, 2.4, 8.0], STONE, (0, 180, 0), "ramp")
for n in range(4):
    loose(f"Log{n + 1}", [-24.0, 2.05 - 0.22 * n, -16.9 + 0.75 * n], [0.6, 3.0, 0.6], WOOD, 0.6, (0, 0, 90), "cylinder")
block("Stop", [-24.0, 1.0, -13.9], [4.0, 1.4, 0.15], RED, more=breaks(12, 2.0, 0.0))

group("Bridge")
HIGH, LONG, PLANKS = 2.4, 0.6, 14
bx, bz = 27.0, -14.0
block("NearBank", [bx, 0.0, bz], [3.0, HIGH, 3.0], STONE)
block("FarBank", [bx, 0.0, bz + 3.0 + PLANKS * LONG], [3.0, HIGH, 3.0], STONE)
block("Stairs", [bx, 0.0, bz - 4.0], [3.0, HIGH, 5.0], PALE, kind="stairs")
last = None
for n in range(PLANKS):
    pin = joint("pin", [0.0, 0.05, -LONG / 2], last, 'about = "x"\n')
    at = [bx, HIGH - 0.1, bz + 1.5 + LONG * (n + 0.5)]
    last = loose(f"Plank{n + 1}", at, [2.0, 0.1, LONG - 0.04], WOOD, 0.6, more=pin)
entity("BridgeEnd", [0.0, 0.05, LONG / 2], joint("pin", [0.0, 0.0, 0.0], None, 'about = "x"\n'), last)

group("Sacks")
# To hit: each on a cord of links from a rail.
RAIL = 3.2
for n, side in enumerate([-1.6, 1.6]):
    block(f"RailPost{n + 1}", [30.0, 0.0, 5.0 + 1.7 * side], [0.3, RAIL, 0.3], DARK)
block("Rail", [30.0, RAIL, 5.0], [0.3, 0.3, 6.0], DARK)
for n in range(3):
    sz, last = 3.2 + 1.8 * n, None
    for link in range(3):
        held = joint("ball", [0.0, 0.3, 0.0], last)
        at = [30.0, RAIL - 0.3 * (link + 1), sz]
        last = loose(f"Cord{n + 1}x{link + 1}", at, [0.06, 0.28, 0.06], PALE, 7.0, more=held)
    held = joint("ball", [0.0, 1.3, 0.0], last)
    loose(f"Sack{n + 1}", [30.0, RAIL - 2.2, sz], [0.6, 1.3, 0.6], [RED, YELLOW, BLUE][n], 0.3, kind="cylinder", more=held)


def write(path, text):
    with open(path, "w", encoding="utf-8", newline="\n") as file:
        file.write(text)


write("main.clevel", "\n".join(out))
for name, size, colour, heavy, more in [
    ("Ball", 0.3, DARK, 25.0, module("Ball")),
    ("Bomb", 0.36, RED, 1.0, module("Bomb")),
]:
    out = ["format = 2\n"]
    within = None
    loose(name, [0.0, 0.0, 0.0], [size] * 3, colour, heavy, kind="ball", more=more, body="fast = true\n")
    write(f"{name}.centity", "\n".join(out))
