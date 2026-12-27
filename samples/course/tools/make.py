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


def solid(grip=None):
    return "[entity.in3d.collider]\n" + ("" if grip is None else f"grip = {grip}\n")


def block(name, at, size, colour, turn=(0, 0, 0), kind=None, grip=None):
    entity(name, at, turned(*turn) + shape(size, colour, kind) + solid(grip))


def loose(name, at, size, colour, heavy, turn=(0, 0, 0), kind=None):
    parts = turned(*turn) + shape(size, colour, kind)
    entity(name, at, parts + f"[entity.in3d.collider]\nheavy = {heavy}\n[entity.in3d.body]\n")


GROUND = [0.34, 0.37, 0.35]
STONE = [0.46, 0.47, 0.5]
PALE = [0.62, 0.62, 0.6]
WARM = [0.62, 0.46, 0.3]
WOOD = [0.5, 0.36, 0.22]
ICE = [0.72, 0.84, 0.92]
RED = [0.62, 0.26, 0.2]
BLUE = [0.3, 0.42, 0.55]
DARK = [0.12, 0.13, 0.15]

entity("Sun", [-4.0, 9.0, -4.0], turned(45.25, 45.0, 0.0) + "[entity.in3d.sun]\nfog = 70.0\n")

hero = entity(
    "Hero",
    [0.0, 0.0, 0.0],
    shape([0.5, 1.35, 0.5], BLUE, "cylinder") + "[entity.in3d.character]\n",
)
head = entity("Head", [0.0, 1.38, 0.0], shape([0.42, 0.42, 0.42], BLUE, "ball"), hero)
entity("Visor", [0.0, 0.2, 0.17], shape([0.3, 0.1, 0.12], DARK), head)
entity(
    "Camera",
    [0.0, 2.665, -4.347],
    turned(15.0, 0.0, 0.0) + "[entity.in3d.camera]\nangle = 55.0\n[entity.in3d.camera.round]\n",
    hero,
)

group("Ground")
# The ground, with a hole for the pool on the right.
block("GroundLeft", [-14.0, -4.0, 14.0], [44.0, 4.0, 48.0], GROUND)
block("GroundNear", [18.0, -4.0, 0.0], [20.0, 4.0, 20.0], GROUND)
block("GroundFar", [18.0, -4.0, 30.0], [20.0, 4.0, 16.0], GROUND)
block("PoolFloor", [18.0, -4.0, 16.0], [20.0, 0.5, 12.0], STONE)
block("PoolSide", [28.5, -4.0, 16.0], [1.0, 4.2, 44.0], STONE)

group("Stairs")
# Stairs of three heights side by side, up to one landing 2.4 high, and a slope
# down behind it.
for n, (high, name) in enumerate([(0.15, "Low"), (0.24, "Middle"), (0.4, "High")]):
    steps = round(2.4 / high)
    deep = [0.32, 0.32, 0.4][n]
    for k in range(steps):
        up = high * (k + 1)
        far = 12.0 - deep * (steps - k - 0.5)
        block(f"{name}Stair{k + 1}", [-4.0 + 3.0 * n, 0.0, far], [2.8, round(up, 3), deep], PALE)
block("Landing", [-1.0, 0.0, 14.0], [9.0, 2.4, 4.0], STONE)
block("SlopeDown", [-1.0, 0.0, 19.0], [9.0, 2.4, 6.0], WARM, (0, 180, 0), "ramp")

group("Slopes")
# Slopes: one easy, one as steep as he manages, one too steep.
for n, (deep, name) in enumerate([(7.0, "Easy"), (2.9, "Steep"), (1.6, "TooSteep")]):
    block(f"{name}Slope", [-9.0 - 3.2 * n, 0.0, 12.0 - 0.5 * deep], [3.0, 2.6, deep], WARM, (0, 0, 0), "ramp")
block("SlopeTop", [-12.2, 0.0, 14.0], [9.4, 2.6, 4.0], STONE)

group("Jumps")
# From the landing, over a beam and three posts to jump between, to the top of
# the slopes.
block("Beam", [-6.5, 2.35, 13.0], [2.2, 0.15, 0.2], WOOD)
for n in range(3):
    block(f"Post{n + 1}", [-12.0 - 2.4 * n, 0.0, 18.5 + 1.2 * n], [0.7, 2.8 + 0.5 * n, 0.7], STONE, kind="cylinder")
block("Lookout", [-20.5, 0.0, 22.0], [4.0, 4.2, 4.0], STONE)

group("ToPush")
# To push: from nothing to too heavy.
for n, (size, heavy, colour) in enumerate(
    [(0.6, 0.3, WARM), (0.8, 0.6, WOOD), (1.0, 0.6, WOOD), (1.0, 1.2, STONE), (1.4, 2.4, DARK)]
):
    loose(f"Crate{n + 1}", [6.5 + 1.8 * n, 0.0, 5.0], [size] * 3, colour, heavy)
loose("Ball", [4.5, 0.0, 6.0], [1.0, 1.0, 1.0], RED, 0.2, kind="ball")
loose("Barrel", [4.0, 0.7, 3.0], [0.7, 1.0, 0.7], RED, 0.4, (0, 0, 90), "cylinder")
for n in range(10):
    row = 0 if n < 4 else 1 if n < 7 else 2 if n < 9 else 3
    along = n - [0, 4, 7, 9][row] + 0.5 * row
    loose(f"Tin{n + 1}", [-9.0 + 0.55 * along, 0.5 * row, 1.5], [0.5, 0.5, 0.5], PALE, 0.15)

group("Walls")
# What moves by itself: a lift to the lookout, one that goes across, and a
# turntable.
def moved(name, at, size, colour, code, kind=None):
    parts = shape(size, colour, kind) + '[entity.in3d.collider]\n[entity.in3d.body]\nmoves = "by hand"\n'
    entity(name, at, parts + code)


def module(name, values):
    return f'[[entity.code]]\nmodule = "{name}"\nvalues = {{ {values} }}\n'


group("Moving")
moved("Lift", [-20.5, -0.02, 18.6], [2.6, 0.2, 2.6], RED, module("Lift", "up = 4.02, seconds = 5.0"))
moved("Ferry", [-8.0, 0.05, -3.0], [2.4, 0.25, 2.4], RED, module("Lift", "up = 0.0, across = 10.0, seconds = 5.0"))
moved("Turntable", [9.0, 0.05, -5.5], [3.6, 0.2, 3.6], BLUE, module("Turntable", "speed = 40.0"), "cylinder")

# Ice, and a wall and an inner corner to slide along.
block("Ice", [-14.0, 0.0, -4.0], [8.0, 0.04, 8.0], ICE, grip=0.03)
block("WallA", [-4.0, 0.0, -7.0], [8.0, 2.5, 0.5], STONE)
block("WallB", [2.3, 0.0, -5.4], [6.0, 2.5, 0.5], STONE, (0, -35, 0))
# Low enough that he bumps his head jumping.
block("Roof", [-14.0, 2.1, 4.5], [5.0, 0.2, 3.0], WOOD)
for x in (-16.4, -11.6):
    block("RoofPost" + ("A" if x < -14 else "B"), [x, 0.0, 4.5], [0.2, 2.1, 0.2], WOOD)

# Too low to walk under: he crouches.
block("LowRoof", [14.0, 1.15, -2.0], [2.4, 0.2, 4.5], WOOD)
for x in (12.9, 15.1):
    block("LowWall" + ("A" if x < 14 else "B"), [x, 0.0, -2.0], [0.2, 1.15, 4.5], STONE)
# A block that goes to and fro, and presses him on the wall it meets.
moved("Presser", [18.0, 0.02, -6.0], [0.8, 2.5, 2.0], DARK, module("Lift", "up = 0.0, across = 3.2, seconds = 3.0"))
block("PressWall", [22.2, 0.0, -6.0], [0.8, 2.5, 3.0], STONE)

group("Pool")
# The pool: a slope into it, a bank to climb out on, and things afloat.
entity(
    "Water",
    [18.0, -3.5, 16.0],
    '[entity.in3d.area]\ndoes = "water"\nsize = [20.0, 3.2, 12.0]\n',
)
block("SlopeIn", [10.5, -3.5, 14.0], [5.0, 3.5, 8.0], WARM, (0, 180, 0), "ramp")
block("Sunken", [22.0, -3.5, 18.0], [2.0, 2.4, 2.0], STONE)
loose("Raft", [18.0, 0.2, 14.0], [3.0, 0.4, 3.0], WOOD, 0.35)
loose("Buoy", [24.0, 0.5, 13.0], [0.9, 0.9, 0.9], RED, 0.2, kind="ball")

group("RoughGround")
# Rough ground, each stone a little off.
for i in range(7):
    for j in range(7):
        mix = (i * 37 + j * 91) % 17 / 17.0
        tilt = ((i * 53 + j * 29) % 13 - 6) * 1.6
        block(
            f"Stone{i * 7 + j + 1}",
            [-30.0 + i * 1.1, -0.45 + 0.3 * mix, 4.0 + j * 1.1],
            [1.15, 0.6, 1.15],
            [0.4 + 0.1 * mix] * 3,
            (round(tilt, 1), round(mix * 40, 1), round(-tilt * 0.7, 1)),
        )
with open("main.clevel", "w", encoding="utf-8", newline="\n") as file:
    file.write("\n".join(out))
